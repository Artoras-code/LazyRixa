use serde_json::{Value, json};

use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::projects::catalog::{self, CatalogueIssue};
use crate::projects::vault_guard;
use crate::system::detector;

const MAX_RICE_BYTES: usize = 256 * 1024;
const SUPPORTED_FILES: [&str; 2] = ["hyprland.lua", "hyprland.conf"];

#[derive(Debug, PartialEq, Eq)]
pub enum RiceFileIssue {
    InvalidId,
    MissingProject,
    CorruptProject,
    InvalidName,
    MissingFile,
    MissingSource,
    AlreadyImported,
    InvalidFile,
    TooLarge,
    NotText,
    StaleRevision,
    Storage,
}

fn translate_catalogue_issue(issue: CatalogueIssue) -> RiceFileIssue {
    match issue {
        CatalogueIssue::InvalidId => RiceFileIssue::InvalidId,
        CatalogueIssue::Missing => RiceFileIssue::MissingProject,
        CatalogueIssue::Corrupt => RiceFileIssue::CorruptProject,
        CatalogueIssue::Storage => RiceFileIssue::Storage,
    }
}

fn guard_rice_filename(filename: &str) -> Result<(), RiceFileIssue> {
    if SUPPORTED_FILES.contains(&filename) {
        Ok(())
    } else {
        Err(RiceFileIssue::InvalidName)
    }
}

fn locate_rice_shelf(project_id: &str) -> Result<(File, PathBuf), RiceFileIssue> {
    catalog::pin_rice_shelf(project_id).map_err(translate_catalogue_issue)
}

fn validate_rice_text(contents: &[u8]) -> Result<(), RiceFileIssue> {
    if contents.len() > MAX_RICE_BYTES {
        return Err(RiceFileIssue::TooLarge);
    }
    if std::str::from_utf8(contents).is_err() {
        return Err(RiceFileIssue::NotText);
    }
    Ok(())
}

fn retrieve_rice_text(shelf: &File, filename: &str) -> Result<String, RiceFileIssue> {
    let file = vault_guard::open_document(shelf, OsStr::new(filename)).map_err(|error| {
        if error.kind() == io::ErrorKind::NotFound {
            RiceFileIssue::MissingFile
        } else if error.raw_os_error() == Some(40) || error.kind() == io::ErrorKind::InvalidData {
            RiceFileIssue::InvalidFile
        } else {
            RiceFileIssue::Storage
        }
    })?;

    if file.metadata().map_err(|_| RiceFileIssue::Storage)?.len() > MAX_RICE_BYTES as u64 {
        return Err(RiceFileIssue::TooLarge);
    }

    let mut contents = Vec::new();
    file.take((MAX_RICE_BYTES + 1) as u64)
        .read_to_end(&mut contents)
        .map_err(|_| RiceFileIssue::Storage)?;

    validate_rice_text(&contents)?;
    String::from_utf8(contents).map_err(|_| RiceFileIssue::NotText)
}

fn open_live_source(config_dir: &Path, filename: &str) -> Result<File, RiceFileIssue> {
    guard_rice_filename(filename)?;

    if !config_dir.is_absolute() {
        return Err(RiceFileIssue::Storage);
    }

    let requested = config_dir.join(filename);

    match fs::symlink_metadata(&requested) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(RiceFileIssue::MissingSource);
        }
        Err(_) => return Err(RiceFileIssue::Storage),
    }

    let resolved = fs::canonicalize(&requested).map_err(|_| RiceFileIssue::InvalidFile)?;

    if resolved.file_name() != Some(OsStr::new(filename)) {
        return Err(RiceFileIssue::InvalidFile);
    }

    let parent = resolved.parent().ok_or(RiceFileIssue::InvalidFile)?;
    let directory =
        vault_guard::traverse_absolute(parent, false).map_err(|_| RiceFileIssue::InvalidFile)?;

    let source = vault_guard::open_document(&directory, OsStr::new(filename))
        .map_err(|_| RiceFileIssue::InvalidFile)?;

    let metadata = source.metadata().map_err(|_| RiceFileIssue::Storage)?;
    let current_user = unsafe { libc::geteuid() };

    if metadata.uid() != current_user {
        return Err(RiceFileIssue::InvalidFile);
    }

    Ok(source)
}

fn discover_live_seed() -> Result<(File, PathBuf, &'static str), RiceFileIssue> {
    let config_dir = detector::config_directory("hypr").ok_or(RiceFileIssue::Storage)?;

    for filename in SUPPORTED_FILES {
        match open_live_source(&config_dir, filename) {
            Ok(source) => return Ok((source, config_dir.join(filename), filename)),
            Err(RiceFileIssue::MissingSource) => continue,
            Err(issue) => return Err(issue),
        }
    }

    Err(RiceFileIssue::MissingSource)
}

fn guard_rice_revision(current: &str, expected: &str) -> Result<(), RiceFileIssue> {
    if current == expected {
        Ok(())
    } else {
        Err(RiceFileIssue::StaleRevision)
    }
}

fn seal_rice_snapshot(shelf: &File, filename: &str, contents: &[u8]) -> Result<(), RiceFileIssue> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| RiceFileIssue::Storage)?
        .as_nanos();

    let temporary = format!(".{filename}.lazyrixa-{}-{nonce}.tmp", process::id());

    let mut file = vault_guard::carve_document(shelf, OsStr::new(&temporary))
        .map_err(|_| RiceFileIssue::Storage)?;

    if file
        .write_all(contents)
        .and_then(|_| file.sync_all())
        .is_err()
    {
        drop(file);
        let _ = vault_guard::remove_document(shelf, OsStr::new(&temporary));
        return Err(RiceFileIssue::Storage);
    }

    drop(file);

    if vault_guard::rename_document(shelf, OsStr::new(&temporary), OsStr::new(filename)).is_err() {
        let _ = vault_guard::remove_document(shelf, OsStr::new(&temporary));
        return Err(RiceFileIssue::Storage);
    }

    Ok(())
}

pub fn harvest_live_config(project_id: &str) -> Result<Value, RiceFileIssue> {
    let (shelf, path) = locate_rice_shelf(project_id)?;
    let _lease = vault_guard::reserve_vault(&shelf).map_err(|_| RiceFileIssue::Storage)?;

    let (source, source_path, filename) = discover_live_seed()?;

    if source.metadata().map_err(|_| RiceFileIssue::Storage)?.len() > MAX_RICE_BYTES as u64 {
        return Err(RiceFileIssue::TooLarge);
    }

    let mut contents = Vec::new();
    source
        .take((MAX_RICE_BYTES + 1) as u64)
        .read_to_end(&mut contents)
        .map_err(|_| RiceFileIssue::Storage)?;
    validate_rice_text(&contents)?;

    let mut output = match vault_guard::carve_document(&shelf, OsStr::new(filename)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            return Err(RiceFileIssue::AlreadyImported);
        }
        Err(_) => return Err(RiceFileIssue::Storage),
    };

    if output
        .write_all(&contents)
        .and_then(|_| output.sync_all())
        .is_err()
    {
        drop(output);
        let _ = vault_guard::remove_document(&shelf, OsStr::new(filename));
        return Err(RiceFileIssue::Storage);
    }

    shelf.sync_all().map_err(|_| RiceFileIssue::Storage)?;

    Ok(json!({
        "id": project_id,
        "file": filename,
        "source": source_path.to_string_lossy(),
        "path": path.join(filename).to_string_lossy(),
        "bytes": contents.len(),
        "status": "imported"
    }))
}

pub fn inventory_rice_files(project_id: &str) -> Result<Value, RiceFileIssue> {
    let (shelf, _) = locate_rice_shelf(project_id)?;
    let mut files = Vec::new();

    for filename in SUPPORTED_FILES {
        match vault_guard::open_document(&shelf, OsStr::new(filename)) {
            Ok(file) => {
                files.push(json!({
                    "name": filename,
                    "bytes": file.metadata().map_err(|_| RiceFileIssue::Storage)?.len()
                }));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error)
                if error.raw_os_error() == Some(40)
                    || error.kind() == io::ErrorKind::InvalidData => {}
            Err(_) => return Err(RiceFileIssue::Storage),
        }
    }

    Ok(json!({"id": project_id, "count": files.len(), "files": files}))
}

pub fn unfold_rice_file(project_id: &str, filename: &str) -> Result<Value, RiceFileIssue> {
    guard_rice_filename(filename)?;
    let (shelf, _) = locate_rice_shelf(project_id)?;
    let contents = retrieve_rice_text(&shelf, filename)?;

    Ok(json!({
        "id": project_id,
        "file": filename,
        "content": contents,
        "bytes": contents.len(),
        "status": "read"
    }))
}

pub fn seal_rice_revision(
    project_id: &str,
    filename: &str,
    expected: &str,
    edited: &str,
) -> Result<Value, RiceFileIssue> {
    guard_rice_filename(filename)?;
    validate_rice_text(expected.as_bytes())?;
    validate_rice_text(edited.as_bytes())?;

    let (shelf, _) = locate_rice_shelf(project_id)?;
    let _lease = vault_guard::reserve_vault(&shelf).map_err(|_| RiceFileIssue::Storage)?;
    let current = retrieve_rice_text(&shelf, filename)?;
    guard_rice_revision(&current, expected)?;

    let changed = current != edited;
    if changed {
        seal_rice_snapshot(&shelf, filename, edited.as_bytes())?;
    }

    Ok(json!({
        "id": project_id,
        "file": filename,
        "bytes": edited.len(),
        "changed": changed,
        "status": "saved"
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEST: AtomicUsize = AtomicUsize::new(1);

    fn test_directory(label: &str) -> PathBuf {
        let index = NEXT_TEST.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("lazyrixa-{label}-{}-{index}", process::id()));
        fs::create_dir(&path).unwrap();
        path
    }

    #[test]
    fn accepts_supported_rice_files() {
        assert!(guard_rice_filename("hyprland.lua").is_ok());
        assert!(guard_rice_filename("hyprland.conf").is_ok());
    }

    #[test]
    fn rejects_unsafe_rice_filenames() {
        assert_eq!(
            guard_rice_filename("../hyprland.lua"),
            Err(RiceFileIssue::InvalidName)
        );
        assert_eq!(
            guard_rice_filename("/etc/passwd"),
            Err(RiceFileIssue::InvalidName)
        );
    }

    #[test]
    fn rejects_non_text_or_oversized_files() {
        assert_eq!(
            validate_rice_text(&[0xFF, 0xFE]),
            Err(RiceFileIssue::NotText)
        );
        let oversized = vec![b'a'; MAX_RICE_BYTES + 1];
        assert_eq!(validate_rice_text(&oversized), Err(RiceFileIssue::TooLarge));
    }

    #[test]
    fn refuses_stale_rice_revision() {
        assert_eq!(
            guard_rice_revision("nuevo contenido", "anterior"),
            Err(RiceFileIssue::StaleRevision)
        );
    }

    #[test]
    fn accepts_matching_rice_revision() {
        assert!(guard_rice_revision("original", "original").is_ok());
    }

    #[test]
    fn imports_linked_hyprland_file() {
        let root = test_directory("linked-file");
        let config = root.join("config/hypr");
        let dotfiles = root.join("dotfiles");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&dotfiles).unwrap();
        fs::write(
            dotfiles.join("hyprland.conf"),
            "monitor = , preferred, auto, 1\n",
        )
        .unwrap();
        symlink("../../dotfiles/hyprland.conf", config.join("hyprland.conf")).unwrap();

        let mut source = open_live_source(&config, "hyprland.conf").unwrap();
        let mut contents = String::new();
        source.read_to_string(&mut contents).unwrap();
        assert_eq!(contents, "monitor = , preferred, auto, 1\n");

        drop(source);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn imports_linked_hypr_directory() {
        let root = test_directory("linked-directory");
        let config = root.join("config/hypr");
        let dotfiles = root.join("dotfiles/hypr");
        fs::create_dir_all(root.join("config")).unwrap();
        fs::create_dir_all(&dotfiles).unwrap();
        fs::write(dotfiles.join("hyprland.lua"), "return {}\n").unwrap();
        symlink("../dotfiles/hypr", &config).unwrap();

        let mut source = open_live_source(&config, "hyprland.lua").unwrap();
        let mut contents = String::new();
        source.read_to_string(&mut contents).unwrap();
        assert_eq!(contents, "return {}\n");

        drop(source);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_broken_live_symlink() {
        let root = test_directory("broken-source");
        let config = root.join("hypr");
        fs::create_dir(&config).unwrap();
        symlink("absent.conf", config.join("hyprland.conf")).unwrap();

        assert!(matches!(
            open_live_source(&config, "hyprland.conf"),
            Err(RiceFileIssue::InvalidFile)
        ));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_unexpected_live_symlink_target() {
        let root = test_directory("unexpected-target");
        let config = root.join("hypr");
        fs::create_dir(&config).unwrap();
        fs::write(root.join("private.txt"), "sensitive").unwrap();
        symlink("../private.txt", config.join("hyprland.conf")).unwrap();

        assert!(matches!(
            open_live_source(&config, "hyprland.conf"),
            Err(RiceFileIssue::InvalidFile)
        ));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_live_source_directories() {
        let root = test_directory("directory-source");
        let config = root.join("hypr");
        fs::create_dir(&config).unwrap();
        fs::create_dir(config.join("hyprland.lua")).unwrap();

        assert!(matches!(
            open_live_source(&config, "hyprland.lua"),
            Err(RiceFileIssue::InvalidFile)
        ));

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_symlinked_rice_files() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("lazyrixa-read-test-{}-{nonce}", process::id()));
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("original.lua"), "local test = true\n").unwrap();
        symlink("original.lua", directory.join("hyprland.lua")).unwrap();
        let shelf = vault_guard::traverse_absolute(&directory, false).unwrap();
        assert_eq!(
            retrieve_rice_text(&shelf, "hyprland.lua"),
            Err(RiceFileIssue::InvalidFile)
        );
        drop(shelf);
        fs::remove_dir_all(directory).unwrap();
    }
}
