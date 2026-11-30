use serde_json::{Value, json};

use std::env;
use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use super::vault_guard;

#[derive(Debug)]
pub enum ProjectError {
    InvalidName,
    AlreadyExists,
    Storage,
}

pub(super) fn project_slug(name: &str) -> Result<String, ProjectError> {
    let name = name.trim();

    if name.is_empty() || name.chars().count() > 64 {
        return Err(ProjectError::InvalidName);
    }

    if !name
        .chars()
        .all(|ch| ch.is_alphanumeric() || ch == ' ' || ch == '-' || ch == '_')
    {
        return Err(ProjectError::InvalidName);
    }

    let mut slug = String::new();
    let mut separator = false;

    for ch in name.chars() {
        if ch.is_alphanumeric() {
            if separator && !slug.is_empty() {
                slug.push('-');
            }

            slug.extend(ch.to_lowercase());
            separator = false;
        } else {
            separator = true;
        }
    }

    if slug.is_empty() || slug.len() > 100 {
        return Err(ProjectError::InvalidName);
    }

    Ok(slug)
}

fn data_directory() -> Result<PathBuf, ProjectError> {
    env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local/share"))
                .filter(|path| path.is_absolute())
        })
        .ok_or(ProjectError::Storage)
}

pub(super) fn projects_directory() -> Result<PathBuf, ProjectError> {
    Ok(data_directory()?.join("lazyrixa/projects"))
}

pub(super) fn open_app_vault(create: bool) -> Result<(File, PathBuf), ProjectError> {
    let root = data_directory()?.join("lazyrixa");
    let directory =
        vault_guard::traverse_absolute(&root, create).map_err(|_| ProjectError::Storage)?;
    vault_guard::guard_private(&directory).map_err(|_| ProjectError::Storage)?;
    Ok((directory, root))
}

pub(super) fn open_project_vault(create: bool) -> Result<(File, PathBuf), ProjectError> {
    let (app, root) = open_app_vault(create)?;

    let directory = match vault_guard::enter_directory(&app, OsStr::new("projects")) {
        Ok(directory) => directory,
        Err(error) if create && error.kind() == io::ErrorKind::NotFound => {
            match vault_guard::carve_directory(&app, OsStr::new("projects")) {
                Ok(directory) => directory,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    vault_guard::enter_directory(&app, OsStr::new("projects"))
                        .map_err(|_| ProjectError::Storage)?
                }
                Err(_) => return Err(ProjectError::Storage),
            }
        }
        Err(_) => return Err(ProjectError::Storage),
    };

    vault_guard::guard_private(&directory).map_err(|_| ProjectError::Storage)?;
    Ok((directory, root.join("projects")))
}

pub(super) fn open_export_vault(create: bool) -> Result<(File, PathBuf), ProjectError> {
    let (app, root) = open_app_vault(create)?;

    let directory = match vault_guard::enter_directory(&app, OsStr::new("exports")) {
        Ok(directory) => directory,
        Err(error) if create && error.kind() == io::ErrorKind::NotFound => {
            match vault_guard::carve_directory(&app, OsStr::new("exports")) {
                Ok(directory) => directory,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    vault_guard::enter_directory(&app, OsStr::new("exports"))
                        .map_err(|_| ProjectError::Storage)?
                }
                Err(_) => return Err(ProjectError::Storage),
            }
        }
        Err(_) => return Err(ProjectError::Storage),
    };

    vault_guard::guard_private(&directory).map_err(|_| ProjectError::Storage)?;
    Ok((directory, root.join("exports")))
}

pub fn create_project(name: &str) -> Result<Value, ProjectError> {
    let slug = project_slug(name)?;
    let name = name.trim();
    let (vault, base) = open_project_vault(true)?;

    let project = match vault_guard::carve_directory(&vault, OsStr::new(slug.as_str())) {
        Ok(directory) => directory,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(ProjectError::AlreadyExists);
        }
        Err(_) => return Err(ProjectError::Storage),
    };

    let rice = vault_guard::carve_directory(&project, OsStr::new("rice"))
        .map_err(|_| ProjectError::Storage)?;

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ProjectError::Storage)?
        .as_secs();

    let manifest = json!({
        "schema_version": 1,
        "id": slug.clone(),
        "name": name,
        "adapter": "hyprland",
        "created_at_unix": timestamp
    });

    let json_data = serde_json::to_vec_pretty(&manifest).map_err(|_| ProjectError::Storage)?;

    let mut file = vault_guard::carve_document(&project, OsStr::new("project.json"))
        .map_err(|_| ProjectError::Storage)?;

    file.write_all(&json_data)
        .and_then(|_| file.sync_all())
        .and_then(|_| rice.sync_all())
        .and_then(|_| project.sync_all())
        .and_then(|_| vault.sync_all())
        .map_err(|_| ProjectError::Storage)?;

    Ok(json!({
        "id": slug,
        "name": name,
        "adapter": "hyprland",
        "path": base.join(slug).to_string_lossy(),
        "status": "created"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_safe_slug() {
        assert_eq!(project_slug("Mi Primer Rice").unwrap(), "mi-primer-rice");
        assert_eq!(project_slug("Rice 2026").unwrap(), "rice-2026");
    }

    #[test]
    fn rejects_unsafe_project_names() {
        assert!(matches!(
            project_slug("../hypr"),
            Err(ProjectError::InvalidName)
        ));
        assert!(matches!(project_slug(""), Err(ProjectError::InvalidName)));
        assert!(matches!(
            project_slug("test/proyecto"),
            Err(ProjectError::InvalidName)
        ));
    }
}
