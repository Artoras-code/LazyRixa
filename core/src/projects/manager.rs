use serde_json::{Value, json};

use std::env;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// ==========================================
// LAZYRIXA - PROJECT MANAGER
// ==========================================

#[derive(Debug)]
pub enum ProjectError {
    InvalidName,
    AlreadyExists,
    Storage,
}

// ==========================================
// VALIDACION DEL NOMBRE
// ==========================================

pub(super) fn project_slug(name: &str) -> Result<String, ProjectError> {
    let name = name.trim();

    if name.is_empty() || name.chars().count() > 64 {
        return Err(ProjectError::InvalidName);
    }

    // Solo letras, numeros, espacios,
    // guiones y guiones bajos.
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

// ==========================================
// DIRECTORIO DE PROYECTOS
// ==========================================

pub(super) fn projects_directory() -> Result<PathBuf, ProjectError> {
    let data_home = env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".local/share"))
                .filter(|path| path.is_absolute())
        })
        .ok_or(ProjectError::Storage)?;

    Ok(data_home.join("lazyrixa/projects"))
}

// ==========================================
// CREAR DIRECTORIO PRIVADO
// ==========================================

fn create_private_directory(path: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.mode(0o700);
    builder.create(path)
}

// ==========================================
// CREAR PROYECTO
// ==========================================

fn create_project_in(base: &Path, name: &str) -> Result<Value, ProjectError> {
    // Validamos antes de tocar el disco.
    let slug = project_slug(name)?;
    let name = name.trim();

    if !base.is_absolute() {
        return Err(ProjectError::Storage);
    }

    fs::create_dir_all(base).map_err(|_| ProjectError::Storage)?;

    // El directorio de proyectos debe ser
    // real, no un enlace simbolico.
    let metadata = fs::symlink_metadata(base).map_err(|_| ProjectError::Storage)?;

    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(ProjectError::Storage);
    }

    fs::set_permissions(base, fs::Permissions::from_mode(0o700))
        .map_err(|_| ProjectError::Storage)?;

    let project_path = base.join(&slug);

    // create_dir falla si ya existe cualquier
    // archivo o directorio con ese nombre.
    match create_private_directory(&project_path) {
        Ok(()) => {}

        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(ProjectError::AlreadyExists);
        }

        Err(_) => return Err(ProjectError::Storage),
    }

    // Carpeta para los archivos del rice.
    create_private_directory(&project_path.join("rice")).map_err(|_| ProjectError::Storage)?;

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ProjectError::Storage)?
        .as_secs();

    let project = json!({
        "schema_version": 1,
        "id": slug,
        "name": name,
        "adapter": "hyprland",
        "created_at_unix": timestamp
    });

    let json_data = serde_json::to_vec_pretty(&project).map_err(|_| ProjectError::Storage)?;

    let manifest_path = project_path.join("project.json");

    // create_new impide sobrescribir un
    // archivo de manifiesto existente.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&manifest_path)
        .map_err(|_| ProjectError::Storage)?;

    file.write_all(&json_data)
        .map_err(|_| ProjectError::Storage)?;

    file.flush().map_err(|_| ProjectError::Storage)?;

    Ok(json!({
        "id": slug,
        "name": name,
        "adapter": "hyprland",
        "path": project_path.to_string_lossy(),
        "status": "created"
    }))
}

// ==========================================
// API PUBLICA
// ==========================================

pub fn create_project(name: &str) -> Result<Value, ProjectError> {
    let base = projects_directory()?;
    create_project_in(&base, name)
}

// ==========================================
// PRUEBAS
// ==========================================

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
