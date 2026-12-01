use super::vault_guard;

use serde_json::{Value, json};
use std::ffi::OsStr;
use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_CONFIG_SIZE: usize = 256 * 1024;
const MAX_RECORD_SIZE: usize = 4096;
const RECORD_FILE: &str = "backup-record.json";

static NEXT_STAGE: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
struct BackupRecord {
    filename: String,
    existed: bool,
    original_mode: u32,
}

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn validate_name(filename: &str) -> io::Result<()> {
    if matches!(filename, "hyprland.lua" | "hyprland.conf") {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unsupported configuration filename",
        ))
    }
}

fn validate_owned_file(file: &File) -> io::Result<()> {
    let metadata = file.metadata()?;

    if !metadata.is_file() || metadata.uid() != unsafe { libc::geteuid() } || metadata.nlink() != 1
    {
        return Err(invalid_data("Unsafe file ownership or identity"));
    }

    Ok(())
}

fn read_limited(file: File) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();

    file.take((MAX_CONFIG_SIZE + 1) as u64)
        .read_to_end(&mut bytes)?;

    if bytes.len() > MAX_CONFIG_SIZE {
        return Err(invalid_data("Configuration exceeds size limit"));
    }

    if std::str::from_utf8(&bytes).is_err() {
        return Err(invalid_data("Configuration is not UTF-8"));
    }

    Ok(bytes)
}

fn save_backup_record(backups: &File, record: &BackupRecord) -> io::Result<()> {
    validate_name(&record.filename)?;

    if !record.existed && record.original_mode != 0 {
        return Err(invalid_data("Invalid absent-file backup record"));
    }

    if record.original_mode > 0o777 {
        return Err(invalid_data("Invalid backup permissions"));
    }

    let document = json!({
        "schema_version": 1,
        "filename": record.filename,
        "existed": record.existed,
        "original_mode": record.original_mode
    });

    let mut bytes = serde_json::to_vec_pretty(&document).map_err(io::Error::other)?;

    bytes.push(b'\n');

    if bytes.len() > MAX_RECORD_SIZE {
        return Err(invalid_data("Backup record is too large"));
    }

    let mut file = vault_guard::carve_document(backups, OsStr::new(RECORD_FILE))?;

    let result = file.write_all(&bytes).and_then(|_| file.sync_all());

    drop(file);

    if let Err(error) = result {
        let _ = vault_guard::remove_document(backups, OsStr::new(RECORD_FILE));

        return Err(error);
    }

    backups.sync_all()
}

fn load_backup_record(backups: &File) -> io::Result<BackupRecord> {
    let file = vault_guard::open_document(backups, OsStr::new(RECORD_FILE))?;

    validate_owned_file(&file)?;

    let metadata = file.metadata()?;

    if metadata.permissions().mode() & 0o777 != 0o600 {
        return Err(invalid_data("Insecure backup record permissions"));
    }

    if metadata.len() > MAX_RECORD_SIZE as u64 {
        return Err(invalid_data("Backup record is too large"));
    }

    let mut bytes = Vec::new();

    file.take((MAX_RECORD_SIZE + 1) as u64)
        .read_to_end(&mut bytes)?;

    if bytes.len() > MAX_RECORD_SIZE {
        return Err(invalid_data("Backup record is too large"));
    }

    let document: Value =
        serde_json::from_slice(&bytes).map_err(|_| invalid_data("Corrupt backup record"))?;

    if document.get("schema_version").and_then(Value::as_u64) != Some(1) {
        return Err(invalid_data("Unsupported backup record schema"));
    }

    let filename = document
        .get("filename")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_data("Missing backup filename"))?;

    validate_name(filename)?;

    let existed = document
        .get("existed")
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid_data("Missing backup existence flag"))?;

    let original_mode = document
        .get("original_mode")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid_data("Missing original permissions"))?;

    if original_mode > 0o777 || (!existed && original_mode != 0) {
        return Err(invalid_data("Invalid backup metadata"));
    }

    Ok(BackupRecord {
        filename: filename.to_string(),
        existed,
        original_mode: original_mode as u32,
    })
}

fn create_backup(active: &File, backups: &File, filename: &str) -> io::Result<BackupRecord> {
    validate_name(filename)?;

    let source = match vault_guard::open_document(active, OsStr::new(filename)) {
        Ok(file) => Some(file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };

    let Some(source) = source else {
        let record = BackupRecord {
            filename: filename.to_string(),
            existed: false,
            original_mode: 0,
        };

        save_backup_record(backups, &record)?;

        return Ok(record);
    };

    validate_owned_file(&source)?;

    let metadata = source.metadata()?;
    let original_mode = metadata.permissions().mode() & 0o777;
    let contents = read_limited(source)?;

    let mut backup = vault_guard::carve_document(backups, OsStr::new(filename))?;

    let written = backup.write_all(&contents).and_then(|_| backup.sync_all());

    drop(backup);

    if let Err(error) = written {
        let _ = vault_guard::remove_document(backups, OsStr::new(filename));

        return Err(error);
    }

    backups.sync_all()?;

    let record = BackupRecord {
        filename: filename.to_string(),
        existed: true,
        original_mode,
    };

    save_backup_record(backups, &record)?;

    Ok(record)
}

fn ensure_safe_destination(active: &File, filename: &str) -> io::Result<bool> {
    let path = vault_guard::anchored_path(active).join(filename);

    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => Ok(true),

        Ok(_) => Err(invalid_data("Destination must be a regular file")),

        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),

        Err(error) => Err(error),
    }
}

fn restore_backup(active: &File, backups: &File, record: &BackupRecord) -> io::Result<()> {
    validate_name(&record.filename)?;

    let destination_exists = ensure_safe_destination(active, &record.filename)?;

    if !record.existed {
        if destination_exists {
            vault_guard::remove_document(active, OsStr::new(&record.filename))?;

            active.sync_all()?;
        }

        return Ok(());
    }

    let backup = vault_guard::open_document(backups, OsStr::new(&record.filename))?;

    validate_owned_file(&backup)?;

    if backup.metadata()?.permissions().mode() & 0o777 != 0o600 {
        return Err(invalid_data("Insecure backup file permissions"));
    }

    let contents = read_limited(backup)?;

    let ordinal = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);

    let temporary = format!(".lazyrixa-restore-{}-{ordinal}.tmp", std::process::id());

    let mut staged = vault_guard::carve_document(active, OsStr::new(&temporary))?;

    let result = staged
        .write_all(&contents)
        .and_then(|_| staged.set_permissions(Permissions::from_mode(record.original_mode)))
        .and_then(|_| staged.sync_all());

    if let Err(error) = result {
        drop(staged);

        let _ = vault_guard::remove_document(active, OsStr::new(&temporary));

        return Err(error);
    }

    drop(staged);

    if let Err(error) =
        vault_guard::rename_document(active, OsStr::new(&temporary), OsStr::new(&record.filename))
    {
        let _ = vault_guard::remove_document(active, OsStr::new(&temporary));

        return Err(error);
    }

    Ok(())
}

fn restore_from_disk(active: &File, backups: &File) -> io::Result<()> {
    let record = load_backup_record(backups)?;

    restore_backup(active, backups, &record)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::os::unix::fs::symlink;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Fixture {
        root: PathBuf,
        active: File,
        backups: File,
    }

    impl Fixture {
        fn new() -> Self {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();

            let ordinal = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);

            let root = std::env::temp_dir().join(format!(
                "lazyrixa-isolated-{}-{nonce}-{ordinal}",
                std::process::id()
            ));

            fs::create_dir(&root).unwrap();
            fs::create_dir(root.join("active")).unwrap();
            fs::create_dir(root.join("backups")).unwrap();

            let active = vault_guard::traverse_absolute(&root.join("active"), false).unwrap();

            let backups = vault_guard::traverse_absolute(&root.join("backups"), false).unwrap();

            vault_guard::guard_private(&active).unwrap();
            vault_guard::guard_private(&backups).unwrap();

            Self {
                root,
                active,
                backups,
            }
        }

        fn active_path(&self, filename: &str) -> PathBuf {
            self.root.join("active").join(filename)
        }

        fn backup_path(&self, filename: &str) -> PathBuf {
            self.root.join("backups").join(filename)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn restores_original_content_and_permissions() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        fs::set_permissions(&target, Permissions::from_mode(0o640)).unwrap();

        let record = create_backup(&fixture.active, &fixture.backups, "hyprland.lua").unwrap();

        fs::write(&target, "modified\n").unwrap();

        restore_backup(&fixture.active, &fixture.backups, &record).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "original\n");

        assert_eq!(fs::metadata(&target).unwrap().mode() & 0o777, 0o640);

        assert_eq!(
            fs::read_to_string(fixture.backup_path("hyprland.lua")).unwrap(),
            "original\n"
        );
    }

    #[test]
    fn restores_originally_absent_destination() {
        let fixture = Fixture::new();

        let record = create_backup(&fixture.active, &fixture.backups, "hyprland.conf").unwrap();

        assert!(!record.existed);

        let target = fixture.active_path("hyprland.conf");

        fs::write(&target, "temporary\n").unwrap();

        restore_backup(&fixture.active, &fixture.backups, &record).unwrap();

        assert!(!target.exists());

        restore_backup(&fixture.active, &fixture.backups, &record).unwrap();
    }

    #[test]
    fn rejects_symlinked_source() {
        let fixture = Fixture::new();
        let external = fixture.root.join("original.lua");

        fs::write(&external, "protected\n").unwrap();

        symlink(&external, fixture.active_path("hyprland.lua")).unwrap();

        assert!(create_backup(&fixture.active, &fixture.backups, "hyprland.lua",).is_err());

        assert_eq!(fs::read_to_string(&external).unwrap(), "protected\n");
    }

    #[test]
    fn refuses_symlinked_restore_destination() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        let record = create_backup(&fixture.active, &fixture.backups, "hyprland.lua").unwrap();

        let external = fixture.root.join("external.lua");

        fs::write(&external, "protected\n").unwrap();

        fs::remove_file(&target).unwrap();
        symlink(&external, &target).unwrap();

        assert!(restore_backup(&fixture.active, &fixture.backups, &record,).is_err());

        assert_eq!(fs::read_to_string(&external).unwrap(), "protected\n");
    }

    #[test]
    fn rejects_unsafe_filenames() {
        let fixture = Fixture::new();

        for filename in ["../hyprland.lua", "/etc/passwd", "file.sh"] {
            assert!(create_backup(&fixture.active, &fixture.backups, filename,).is_err());
        }
    }

    #[test]
    fn rejects_oversized_configuration() {
        let fixture = Fixture::new();
        let contents = vec![b'a'; MAX_CONFIG_SIZE + 1];

        fs::write(fixture.active_path("hyprland.lua"), contents).unwrap();

        assert!(create_backup(&fixture.active, &fixture.backups, "hyprland.lua",).is_err());

        assert!(!fixture.backup_path("hyprland.lua").exists());
    }

    #[test]
    fn reopens_existing_backup_and_restores() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        fs::set_permissions(&target, Permissions::from_mode(0o640)).unwrap();

        create_backup(&fixture.active, &fixture.backups, "hyprland.lua").unwrap();

        fs::write(&target, "changed\n").unwrap();

        let active = vault_guard::traverse_absolute(&fixture.root.join("active"), false).unwrap();

        let backups = vault_guard::traverse_absolute(&fixture.root.join("backups"), false).unwrap();

        restore_from_disk(&active, &backups).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "original\n");

        assert_eq!(fs::metadata(&target).unwrap().mode() & 0o777, 0o640);

        assert_eq!(
            load_backup_record(&backups).unwrap().filename,
            "hyprland.lua"
        );
    }

    #[test]
    fn reopens_absent_backup_and_restores() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.conf");

        create_backup(&fixture.active, &fixture.backups, "hyprland.conf").unwrap();

        fs::write(&target, "new config\n").unwrap();

        let backups = vault_guard::traverse_absolute(&fixture.root.join("backups"), false).unwrap();

        let record = load_backup_record(&backups).unwrap();

        assert!(!record.existed);
        assert_eq!(record.original_mode, 0);

        restore_from_disk(&fixture.active, &backups).unwrap();

        assert!(!target.exists());
    }

    #[test]
    fn refuses_duplicate_backup_record() {
        let fixture = Fixture::new();

        fs::write(fixture.active_path("hyprland.lua"), "original\n").unwrap();

        create_backup(&fixture.active, &fixture.backups, "hyprland.lua").unwrap();

        assert!(create_backup(&fixture.active, &fixture.backups, "hyprland.lua",).is_err());

        assert_eq!(
            fs::read_to_string(fixture.backup_path("hyprland.lua")).unwrap(),
            "original\n"
        );
    }

    #[test]
    fn rejects_corrupt_backup_record() {
        let fixture = Fixture::new();
        let path = fixture.backup_path(RECORD_FILE);

        fs::write(&path, "invalid json").unwrap();

        fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();

        assert!(load_backup_record(&fixture.backups).is_err());
    }

    #[test]
    fn rejects_symlinked_backup_record() {
        let fixture = Fixture::new();
        let external = fixture.root.join("protected.json");

        fs::write(&external, "protected\n").unwrap();

        symlink(&external, fixture.backup_path(RECORD_FILE)).unwrap();

        assert!(load_backup_record(&fixture.backups).is_err());

        assert!(create_backup(&fixture.active, &fixture.backups, "hyprland.conf",).is_err());

        assert_eq!(fs::read_to_string(external).unwrap(), "protected\n");
    }

    #[test]
    fn rejects_insecure_backup_record_permissions() {
        let fixture = Fixture::new();

        create_backup(&fixture.active, &fixture.backups, "hyprland.conf").unwrap();

        fs::set_permissions(
            fixture.backup_path(RECORD_FILE),
            Permissions::from_mode(0o644),
        )
        .unwrap();

        assert!(load_backup_record(&fixture.backups).is_err());
    }

    #[test]
    fn rejects_missing_backup_content() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        create_backup(&fixture.active, &fixture.backups, "hyprland.lua").unwrap();

        fs::remove_file(fixture.backup_path("hyprland.lua")).unwrap();

        fs::write(&target, "modified\n").unwrap();

        assert!(restore_from_disk(&fixture.active, &fixture.backups,).is_err());

        assert_eq!(fs::read_to_string(&target).unwrap(), "modified\n");
    }
}
