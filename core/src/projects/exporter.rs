use serde_json::{Value, json};

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use super::files::{self, RiceFileIssue};
use super::manager;
use super::vault_guard;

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

fn carve_export_slot(harbor: &File, project_id: &str) -> Result<(File, String), ExportIssue> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| ExportIssue::Storage)?
        .as_nanos();

    for attempt in 0..32 {
        let folder = format!("{project_id}-{nonce}-{}-{attempt}", process::id());
        match vault_guard::carve_directory(harbor, OsStr::new(&folder)) {
            Ok(directory) => return Ok((directory, folder)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(ExportIssue::Storage),
        }
    }

    Err(ExportIssue::Storage)
}

fn preserve_rice_snapshot(
    harbor: &File,
    harbor_path: &Path,
    project_id: &str,
    contents: &[(String, Vec<u8>)],
) -> Result<Value, ExportIssue> {
    if contents.is_empty() {
        return Err(ExportIssue::EmptyRice);
    }

    let (destination, folder) = carve_export_slot(harbor, project_id)?;
    let mut written = Vec::new();

    let outcome = (|| -> Result<(), ExportIssue> {
        for (filename, bytes) in contents {
            if !["hyprland.lua", "hyprland.conf"].contains(&filename.as_str()) {
                return Err(ExportIssue::InvalidFile);
            }

            let mut output = vault_guard::carve_document(&destination, OsStr::new(filename))
                .map_err(|_| ExportIssue::Storage)?;
            written.push(filename.clone());

            output
                .write_all(bytes)
                .and_then(|_| output.sync_all())
                .map_err(|_| ExportIssue::Storage)?;
        }

        destination.sync_all().map_err(|_| ExportIssue::Storage)?;
        harbor.sync_all().map_err(|_| ExportIssue::Storage)?;
        Ok(())
    })();

    if let Err(issue) = outcome {
        for filename in written {
            let _ = vault_guard::remove_document(&destination, OsStr::new(&filename));
        }
        drop(destination);
        let _ = fs::remove_dir(vault_guard::anchored_path(harbor).join(&folder));
        return Err(issue);
    }

    let filenames: Vec<&str> = contents.iter().map(|(name, _)| name.as_str()).collect();

    Ok(json!({
        "id": project_id,
        "status": "exported",
        "path": harbor_path.join(folder).to_string_lossy(),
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

    let (harbor, harbor_path) =
        manager::open_export_vault(true).map_err(|_| ExportIssue::Storage)?;

    preserve_rice_snapshot(&harbor, &harbor_path, project_id, &snapshots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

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
        let handle = vault_guard::traverse_absolute(&harbor, false).unwrap();
        let contents = vec![("hyprland.lua".to_string(), b"local alpha = true\n".to_vec())];
        let exported = preserve_rice_snapshot(&handle, &harbor, "test-rice", &contents).unwrap();
        let folder = PathBuf::from(exported["path"].as_str().unwrap());
        assert_eq!(
            fs::read(folder.join("hyprland.lua")).unwrap(),
            contents[0].1
        );
        assert_eq!(exported["status"], "exported");
        drop(handle);
        fs::remove_dir_all(harbor).unwrap();
    }

    #[test]
    fn keeps_previous_exports() {
        let harbor = summon_test_harbor();
        let handle = vault_guard::traverse_absolute(&harbor, false).unwrap();
        let contents = vec![("hyprland.lua".to_string(), b"local version = 1\n".to_vec())];
        let first = preserve_rice_snapshot(&handle, &harbor, "test-rice", &contents).unwrap();
        let second = preserve_rice_snapshot(&handle, &harbor, "test-rice", &contents).unwrap();
        assert_ne!(first["path"], second["path"]);
        assert!(
            PathBuf::from(first["path"].as_str().unwrap())
                .join("hyprland.lua")
                .is_file()
        );
        drop(handle);
        fs::remove_dir_all(harbor).unwrap();
    }

    #[test]
    fn rejects_empty_export() {
        let harbor = summon_test_harbor();
        let handle = vault_guard::traverse_absolute(&harbor, false).unwrap();
        let empty: Vec<(String, Vec<u8>)> = Vec::new();
        assert_eq!(
            preserve_rice_snapshot(&handle, &harbor, "test-rice", &empty),
            Err(ExportIssue::EmptyRice)
        );
        drop(handle);
        fs::remove_dir_all(harbor).unwrap();
    }
}
