use serde_json::{Value, json};

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use super::files::{self, RiceFileIssue};
use super::manager;

#[derive(Debug, PartialEq, Eq)]
pub enum ExportIssue {
    InvalidId,
    MissingProject,
    CorruptProject,
    EmptyRice,
    InvalidFile,
    Storage,
}

fn translate_rice_issue(issue: RiceFileIssue) -> ExportIssue {
    match issue {
        RiceFileIssue::InvalidId => ExportIssue::InvalidId,

        RiceFileIssue::MissingProject => ExportIssue::MissingProject,

        RiceFileIssue::CorruptProject => ExportIssue::CorruptProject,

        RiceFileIssue::InvalidName
        | RiceFileIssue::MissingFile
        | RiceFileIssue::MissingSource
        | RiceFileIssue::InvalidFile
        | RiceFileIssue::TooLarge
        | RiceFileIssue::NotText => ExportIssue::InvalidFile,

        RiceFileIssue::AlreadyImported | RiceFileIssue::StaleRevision | RiceFileIssue::Storage => {
            ExportIssue::Storage
        }
    }
}

fn locate_export_harbor() -> Result<PathBuf, ExportIssue> {
    let projects = manager::projects_directory().map_err(|_| ExportIssue::Storage)?;

    let home = projects.parent().ok_or(ExportIssue::Storage)?;

    let metadata = fs::symlink_metadata(home).map_err(|_| ExportIssue::Storage)?;

    if !metadata.file_type().is_dir() {
        return Err(ExportIssue::Storage);
    }

    let harbor = home.join("exports");

    match fs::symlink_metadata(&harbor) {
        Ok(metadata) => {
            if !metadata.file_type().is_dir() {
                return Err(ExportIssue::Storage);
            }
        }

        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let mut builder = DirBuilder::new();
            builder.mode(0o700);

            match builder.create(&harbor) {
                Ok(()) => {}

                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    let metadata =
                        fs::symlink_metadata(&harbor).map_err(|_| ExportIssue::Storage)?;

                    if !metadata.file_type().is_dir() {
                        return Err(ExportIssue::Storage);
                    }
                }

                Err(_) => return Err(ExportIssue::Storage),
            }
        }

        Err(_) => return Err(ExportIssue::Storage),
    }

    fs::set_permissions(&harbor, fs::Permissions::from_mode(0o700))
        .map_err(|_| ExportIssue::Storage)?;

    Ok(harbor)
}

fn carve_export_slot(harbor: &Path, project_id: &str) -> Result<PathBuf, ExportIssue> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ExportIssue::Storage)?
        .as_nanos();

    for attempt in 0..32 {
        let folder = harbor.join(format!("{project_id}-{nonce}-{}-{attempt}", process::id()));

        let mut builder = DirBuilder::new();
        builder.mode(0o700);

        match builder.create(&folder) {
            Ok(()) => return Ok(folder),

            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                continue;
            }

            Err(_) => return Err(ExportIssue::Storage),
        }
    }

    Err(ExportIssue::Storage)
}

fn preserve_rice_snapshot(
    harbor: &Path,
    project_id: &str,
    contents: &[(String, Vec<u8>)],
) -> Result<Value, ExportIssue> {
    if contents.is_empty() {
        return Err(ExportIssue::EmptyRice);
    }

    let metadata = fs::symlink_metadata(harbor).map_err(|_| ExportIssue::Storage)?;

    if !metadata.file_type().is_dir() {
        return Err(ExportIssue::Storage);
    }

    let destination = carve_export_slot(harbor, project_id)?;

    let result = (|| -> Result<(), ExportIssue> {
        for (filename, bytes) in contents {
            if !["hyprland.lua", "hyprland.conf"].contains(&filename.as_str()) {
                return Err(ExportIssue::InvalidFile);
            }

            let filepath = destination.join(filename);

            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&filepath)
                .map_err(|_| ExportIssue::Storage)?;

            output
                .write_all(bytes)
                .and_then(|_| output.sync_all())
                .map_err(|_| ExportIssue::Storage)?;
        }

        let directory = fs::File::open(&destination).map_err(|_| ExportIssue::Storage)?;

        directory.sync_all().map_err(|_| ExportIssue::Storage)?;

        Ok(())
    })();

    if let Err(issue) = result {
        let _ = fs::remove_dir_all(&destination);
        return Err(issue);
    }

    let filenames: Vec<&str> = contents.iter().map(|(name, _)| name.as_str()).collect();

    Ok(json!({
        "id": project_id,
        "status": "exported",
        "path": destination.to_string_lossy(),
        "count": contents.len(),
        "files": filenames
    }))
}

pub fn ship_rice_snapshot(project_id: &str) -> Result<Value, ExportIssue> {
    let inventory = files::inventory_rice_files(project_id).map_err(translate_rice_issue)?;

    let entries = inventory
        .get("files")
        .and_then(Value::as_array)
        .ok_or(ExportIssue::Storage)?;

    if entries.is_empty() {
        return Err(ExportIssue::EmptyRice);
    }

    let mut snapshots = Vec::new();

    for entry in entries {
        let filename = entry
            .get("name")
            .and_then(Value::as_str)
            .ok_or(ExportIssue::InvalidFile)?;

        let opened = files::unfold_rice_file(project_id, filename).map_err(translate_rice_issue)?;

        let text = opened
            .get("content")
            .and_then(Value::as_str)
            .ok_or(ExportIssue::InvalidFile)?;

        snapshots.push((filename.to_string(), text.as_bytes().to_vec()));
    }

    let harbor = locate_export_harbor()?;

    preserve_rice_snapshot(&harbor, project_id, &snapshots)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summon_test_harbor() -> PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();

        let harbor =
            std::env::temp_dir().join(format!("lazyrixa-export-test-{}-{nonce}", process::id()));

        fs::create_dir(&harbor).unwrap();

        harbor
    }

    #[test]
    fn exports_a_rice_copy() {
        let harbor = summon_test_harbor();

        let contents = vec![("hyprland.lua".to_string(), b"local alpha = true\n".to_vec())];

        let exported = preserve_rice_snapshot(&harbor, "test-rice", &contents).unwrap();

        let folder = PathBuf::from(exported["path"].as_str().unwrap());

        let copied = fs::read(folder.join("hyprland.lua")).unwrap();

        assert_eq!(copied, contents[0].1);
        assert_eq!(exported["status"], "exported");

        fs::remove_dir_all(harbor).unwrap();
    }

    #[test]
    fn keeps_previous_exports() {
        let harbor = summon_test_harbor();

        let contents = vec![("hyprland.lua".to_string(), b"local version = 1\n".to_vec())];

        let first = preserve_rice_snapshot(&harbor, "test-rice", &contents).unwrap();

        let second = preserve_rice_snapshot(&harbor, "test-rice", &contents).unwrap();

        assert_ne!(first["path"], second["path"]);

        let first_file = PathBuf::from(first["path"].as_str().unwrap()).join("hyprland.lua");

        assert!(first_file.is_file());

        fs::remove_dir_all(harbor).unwrap();
    }

    #[test]
    fn rejects_empty_export() {
        let harbor = summon_test_harbor();

        let empty_contents: Vec<(String, Vec<u8>)> = Vec::new();

        let result = preserve_rice_snapshot(&harbor, "test-rice", &empty_contents);

        assert_eq!(result, Err(ExportIssue::EmptyRice));

        fs::remove_dir_all(harbor).unwrap();
    }
}
