use serde_json::{Value, json};

use std::fs;
use std::io;
use std::path::Path;

use super::manager::{project_slug, projects_directory};

const MAX_MANIFEST_SIZE: u64 = 64 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum CatalogueIssue {
    InvalidId,
    Missing,
    Corrupt,
    Storage,
}

fn validate_rice_id(id: &str) -> Result<(), CatalogueIssue> {
    match project_slug(id) {
        Ok(normalized) if normalized == id => Ok(()),
        _ => Err(CatalogueIssue::InvalidId),
    }
}

fn inspect_rice_vault(vault: &Path, id: &str) -> Result<Value, CatalogueIssue> {
    validate_rice_id(id)?;

    let project_path = vault.join(id);

    let directory_metadata = fs::symlink_metadata(&project_path).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            CatalogueIssue::Missing
        } else {
            CatalogueIssue::Storage
        }
    })?;

    if !directory_metadata.file_type().is_dir() {
        return Err(CatalogueIssue::Corrupt);
    }

    let rice_path = project_path.join("rice");

    let rice_metadata = fs::symlink_metadata(&rice_path).map_err(|_| CatalogueIssue::Corrupt)?;

    if !rice_metadata.file_type().is_dir() {
        return Err(CatalogueIssue::Corrupt);
    }

    let manifest_path = project_path.join("project.json");

    let manifest_metadata =
        fs::symlink_metadata(&manifest_path).map_err(|_| CatalogueIssue::Corrupt)?;

    if !manifest_metadata.file_type().is_file() || manifest_metadata.len() > MAX_MANIFEST_SIZE {
        return Err(CatalogueIssue::Corrupt);
    }

    let contents = fs::read(&manifest_path).map_err(|_| CatalogueIssue::Storage)?;

    if contents.len() as u64 > MAX_MANIFEST_SIZE {
        return Err(CatalogueIssue::Corrupt);
    }

    let manifest: Value = serde_json::from_slice(&contents).map_err(|_| CatalogueIssue::Corrupt)?;

    let name = manifest
        .get("name")
        .and_then(Value::as_str)
        .ok_or(CatalogueIssue::Corrupt)?;

    let saved_id = manifest
        .get("id")
        .and_then(Value::as_str)
        .ok_or(CatalogueIssue::Corrupt)?;

    let created_at = manifest
        .get("created_at_unix")
        .and_then(Value::as_u64)
        .ok_or(CatalogueIssue::Corrupt)?;

    if saved_id != id
        || manifest.get("schema_version").and_then(Value::as_u64) != Some(1)
        || manifest.get("adapter").and_then(Value::as_str) != Some("hyprland")
        || project_slug(name).ok().as_deref() != Some(id)
    {
        return Err(CatalogueIssue::Corrupt);
    }

    Ok(json!({
        "id": id,
        "name": name,
        "adapter": "hyprland",
        "created_at_unix": created_at,
        "path": project_path.to_string_lossy()
    }))
}

fn survey_rice_vault(vault: &Path) -> Result<Value, CatalogueIssue> {
    let metadata = match fs::symlink_metadata(vault) {
        Ok(metadata) => metadata,

        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(json!({
                "projects": [],
                "count": 0,
                "skipped": 0
            }));
        }

        Err(_) => return Err(CatalogueIssue::Storage),
    };

    if !metadata.file_type().is_dir() {
        return Err(CatalogueIssue::Storage);
    }

    let mut projects = Vec::new();
    let mut skipped = 0usize;

    let entries = fs::read_dir(vault).map_err(|_| CatalogueIssue::Storage)?;

    for entry in entries {
        let entry = entry.map_err(|_| CatalogueIssue::Storage)?;

        let filename = entry.file_name();

        let Some(id) = filename.to_str() else {
            skipped += 1;
            continue;
        };

        if validate_rice_id(id).is_err() {
            skipped += 1;
            continue;
        }

        match inspect_rice_vault(vault, id) {
            Ok(project) => projects.push(project),

            Err(CatalogueIssue::Storage) => {
                return Err(CatalogueIssue::Storage);
            }

            Err(_) => {
                skipped += 1;
            }
        }
    }

    projects.sort_by(|left, right| {
        right["created_at_unix"]
            .as_u64()
            .cmp(&left["created_at_unix"].as_u64())
            .then_with(|| left["id"].as_str().cmp(&right["id"].as_str()))
    });

    Ok(json!({
        "count": projects.len(),
        "skipped": skipped,
        "projects": projects
    }))
}

fn awaken_rice_from(vault: &Path, id: &str) -> Result<Value, CatalogueIssue> {
    validate_rice_id(id)?;

    let vault_metadata = fs::symlink_metadata(vault).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            CatalogueIssue::Missing
        } else {
            CatalogueIssue::Storage
        }
    })?;

    if !vault_metadata.file_type().is_dir() {
        return Err(CatalogueIssue::Storage);
    }

    let mut project = inspect_rice_vault(vault, id)?;

    project["status"] = json!("opened");

    Ok(project)
}

pub fn unearth_rices() -> Result<Value, CatalogueIssue> {
    let vault = projects_directory().map_err(|_| CatalogueIssue::Storage)?;

    survey_rice_vault(&vault)
}

pub fn awaken_rice(id: &str) -> Result<Value, CatalogueIssue> {
    let vault = projects_directory().map_err(|_| CatalogueIssue::Storage)?;

    awaken_rice_from(&vault, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_VAULT: AtomicUsize = AtomicUsize::new(1);

    fn forge_test_vault() -> PathBuf {
        let sequence = NEXT_VAULT.fetch_add(1, Ordering::Relaxed);

        let vault = std::env::temp_dir().join(format!(
            "lazyrixa-catalog-{}-{}",
            std::process::id(),
            sequence
        ));

        fs::create_dir(&vault).unwrap();

        let project = vault.join("rice-demo");

        fs::create_dir(&project).unwrap();
        fs::create_dir(project.join("rice")).unwrap();

        fs::write(
            project.join("project.json"),
            serde_json::to_vec(&json!({
                "schema_version": 1,
                "id": "rice-demo",
                "name": "Rice Demo",
                "adapter": "hyprland",
                "created_at_unix": 123
            }))
            .unwrap(),
        )
        .unwrap();

        vault
    }

    #[test]
    fn surveys_existing_rices() {
        let vault = forge_test_vault();

        let result = survey_rice_vault(&vault).unwrap();

        assert_eq!(result["count"], 1);
        assert_eq!(result["projects"][0]["id"], "rice-demo");

        fs::remove_dir_all(vault).unwrap();
    }

    #[test]
    fn awakens_saved_rice() {
        let vault = forge_test_vault();

        let result = awaken_rice_from(&vault, "rice-demo").unwrap();

        assert_eq!(result["status"], "opened");
        assert_eq!(result["name"], "Rice Demo");

        fs::remove_dir_all(vault).unwrap();
    }

    #[test]
    fn rejects_unsafe_rice_ids() {
        assert_eq!(validate_rice_id("../hypr"), Err(CatalogueIssue::InvalidId));

        assert_eq!(
            validate_rice_id("Rice Demo"),
            Err(CatalogueIssue::InvalidId)
        );

        assert!(validate_rice_id("rice-demo").is_ok());
    }

    #[test]
    fn rejects_symlinked_manifest() {
        let vault = forge_test_vault();

        let manifest = vault.join("rice-demo/project.json");

        fs::remove_file(&manifest).unwrap();

        std::os::unix::fs::symlink("/etc/passwd", &manifest).unwrap();

        assert_eq!(
            inspect_rice_vault(&vault, "rice-demo"),
            Err(CatalogueIssue::Corrupt)
        );

        fs::remove_dir_all(vault).unwrap();
    }
}
