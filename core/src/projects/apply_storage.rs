use super::apply_identity::TransactionIdentity;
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
const RECORD_SCHEMA_VERSION: u64 = 2;

static NEXT_STAGE: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
struct BackupRecord {
    identity: TransactionIdentity,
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

fn validate_identity(identity: &TransactionIdentity) -> io::Result<()> {
    let reopened = TransactionIdentity::from_value(&identity.to_value())?;

    if reopened != *identity {
        return Err(invalid_data("Invalid transaction identity"));
    }

    Ok(())
}

fn validate_record(record: &BackupRecord) -> io::Result<()> {
    validate_identity(&record.identity)?;
    validate_name(&record.identity.filename)?;

    if record.original_mode > 0o777 || (!record.existed && record.original_mode != 0) {
        return Err(invalid_data("Invalid backup metadata"));
    }

    Ok(())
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

fn ensure_empty_backup_slot(backups: &File, filename: &str) -> io::Result<()> {
    let base = vault_guard::anchored_path(backups);

    for name in [RECORD_FILE, filename] {
        match fs::symlink_metadata(base.join(name)) {
            Ok(_) => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "Backup slot is already occupied",
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }

    Ok(())
}

fn save_backup_record(backups: &File, record: &BackupRecord) -> io::Result<()> {
    validate_record(record)?;

    let document = json!({
        "schema_version": RECORD_SCHEMA_VERSION,
        "identity": record.identity.to_value(),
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

    if document.get("schema_version").and_then(Value::as_u64) != Some(RECORD_SCHEMA_VERSION) {
        return Err(invalid_data("Unsupported backup record schema"));
    }

    let identity_value = document
        .get("identity")
        .ok_or_else(|| invalid_data("Missing backup identity"))?;

    let identity = TransactionIdentity::from_value(identity_value)?;

    let existed = document
        .get("existed")
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid_data("Missing existence flag"))?;

    let original_mode = document
        .get("original_mode")
        .and_then(Value::as_u64)
        .ok_or_else(|| invalid_data("Missing original permissions"))?;

    if original_mode > 0o777 {
        return Err(invalid_data("Invalid backup permissions"));
    }

    let record = BackupRecord {
        identity,
        existed,
        original_mode: original_mode as u32,
    };

    validate_record(&record)?;

    Ok(record)
}

fn create_backup(
    active: &File,
    backups: &File,
    identity: &TransactionIdentity,
) -> io::Result<BackupRecord> {
    validate_identity(identity)?;

    let filename = &identity.filename;

    validate_name(filename)?;
    ensure_empty_backup_slot(backups, filename)?;

    let source = match vault_guard::open_document(active, OsStr::new(filename)) {
        Ok(file) => Some(file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };

    let Some(source) = source else {
        let record = BackupRecord {
            identity: identity.clone(),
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
        identity: identity.clone(),
        existed: true,
        original_mode,
    };

    save_backup_record(backups, &record)?;

    Ok(record)
}

fn ensure_safe_destination(active: &File, filename: &str) -> io::Result<bool> {
    let path = vault_guard::anchored_path(active).join(filename);

    match fs::symlink_metadata(path) {
        Ok(metadata)
            if metadata.file_type().is_file()
                && metadata.uid() == unsafe { libc::geteuid() }
                && metadata.nlink() == 1 =>
        {
            Ok(true)
        }
        Ok(_) => Err(invalid_data("Destination is not a safe regular file")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn restore_backup(
    active: &File,
    backups: &File,
    record: &BackupRecord,
    expected_identity: &TransactionIdentity,
) -> io::Result<()> {
    validate_record(record)?;
    validate_identity(expected_identity)?;

    if record.identity != *expected_identity {
        return Err(invalid_data("Backup does not belong to this transaction"));
    }

    let filename = &record.identity.filename;

    let destination_exists = ensure_safe_destination(active, filename)?;

    if !record.existed {
        if destination_exists {
            vault_guard::remove_document(active, OsStr::new(filename))?;

            active.sync_all()?;
        }

        return Ok(());
    }

    let backup = vault_guard::open_document(backups, OsStr::new(filename))?;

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
        vault_guard::rename_document(active, OsStr::new(&temporary), OsStr::new(filename))
    {
        let _ = vault_guard::remove_document(active, OsStr::new(&temporary));

        return Err(error);
    }

    Ok(())
}

fn restore_from_disk(
    active: &File,
    backups: &File,
    expected_identity: &TransactionIdentity,
) -> io::Result<()> {
    let record = load_backup_record(backups)?;

    restore_backup(active, backups, &record, expected_identity)
}

#[cfg(test)]
mod tests {
    use super::super::apply::ApplyPlan;
    use super::*;

    use std::os::unix::fs::symlink;
    use std::time::{SystemTime, UNIX_EPOCH};

    const TEST_ID: &str = "0123456789abcdef0123456789abcdef";
    const OTHER_ID: &str = "fedcba9876543210fedcba9876543210";

    fn example_identity(filename: &str) -> TransactionIdentity {
        let plan = ApplyPlan::new("rice-demo", filename, "revision-1").unwrap();

        TransactionIdentity::from_parts(TEST_ID, &plan).unwrap()
    }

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

        fn backup(&self, filename: &str) -> BackupRecord {
            create_backup(&self.active, &self.backups, &example_identity(filename)).unwrap()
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

        let record = fixture.backup("hyprland.lua");

        fs::write(&target, "modified\n").unwrap();

        restore_backup(
            &fixture.active,
            &fixture.backups,
            &record,
            &example_identity("hyprland.lua"),
        )
        .unwrap();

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
        let record = fixture.backup("hyprland.conf");

        assert!(!record.existed);

        let target = fixture.active_path("hyprland.conf");

        fs::write(&target, "temporary\n").unwrap();

        let identity = example_identity("hyprland.conf");

        restore_backup(&fixture.active, &fixture.backups, &record, &identity).unwrap();

        assert!(!target.exists());

        restore_backup(&fixture.active, &fixture.backups, &record, &identity).unwrap();
    }

    #[test]
    fn rejects_symlinked_source() {
        let fixture = Fixture::new();
        let external = fixture.root.join("original.lua");

        fs::write(&external, "protected\n").unwrap();

        symlink(&external, fixture.active_path("hyprland.lua")).unwrap();

        assert!(
            create_backup(
                &fixture.active,
                &fixture.backups,
                &example_identity("hyprland.lua"),
            )
            .is_err()
        );

        assert_eq!(fs::read_to_string(&external).unwrap(), "protected\n");
    }

    #[test]
    fn refuses_symlinked_restore_destination() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        let record = fixture.backup("hyprland.lua");
        let external = fixture.root.join("external.lua");

        fs::write(&external, "protected\n").unwrap();

        fs::remove_file(&target).unwrap();
        symlink(&external, &target).unwrap();

        assert!(
            restore_backup(
                &fixture.active,
                &fixture.backups,
                &record,
                &example_identity("hyprland.lua"),
            )
            .is_err()
        );

        assert_eq!(fs::read_to_string(&external).unwrap(), "protected\n");
    }

    #[test]
    fn rejects_unsafe_filenames() {
        let fixture = Fixture::new();

        for filename in ["../hyprland.lua", "/etc/passwd", "file.sh"] {
            assert!(validate_name(filename).is_err());

            assert!(ApplyPlan::new("rice-demo", filename, "revision-1",).is_err());

            let mut invalid_identity = example_identity("hyprland.lua");

            invalid_identity.filename = filename.to_string();

            assert!(create_backup(&fixture.active, &fixture.backups, &invalid_identity,).is_err());
        }

        assert_eq!(
            fs::read_dir(fixture.root.join("backups")).unwrap().count(),
            0
        );
    }

    #[test]
    fn rejects_oversized_configuration() {
        let fixture = Fixture::new();

        fs::write(
            fixture.active_path("hyprland.lua"),
            vec![b'a'; MAX_CONFIG_SIZE + 1],
        )
        .unwrap();

        assert!(
            create_backup(
                &fixture.active,
                &fixture.backups,
                &example_identity("hyprland.lua"),
            )
            .is_err()
        );

        assert!(!fixture.backup_path("hyprland.lua").exists());
    }

    #[test]
    fn reopens_existing_backup_and_restores() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");
        let identity = example_identity("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        fs::set_permissions(&target, Permissions::from_mode(0o640)).unwrap();

        fixture.backup("hyprland.lua");

        fs::write(&target, "changed\n").unwrap();

        let active = vault_guard::traverse_absolute(&fixture.root.join("active"), false).unwrap();

        let backups = vault_guard::traverse_absolute(&fixture.root.join("backups"), false).unwrap();

        restore_from_disk(&active, &backups, &identity).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "original\n");

        assert_eq!(fs::metadata(&target).unwrap().mode() & 0o777, 0o640);

        assert_eq!(load_backup_record(&backups).unwrap().identity, identity);
    }

    #[test]
    fn reopens_absent_backup_and_restores() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.conf");
        let identity = example_identity("hyprland.conf");

        fixture.backup("hyprland.conf");

        fs::write(&target, "new config\n").unwrap();

        let record = load_backup_record(&fixture.backups).unwrap();

        assert!(!record.existed);
        assert_eq!(record.original_mode, 0);

        restore_from_disk(&fixture.active, &fixture.backups, &identity).unwrap();

        assert!(!target.exists());
    }

    #[test]
    fn refuses_duplicate_backup_record() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        fixture.backup("hyprland.lua");

        assert!(
            create_backup(
                &fixture.active,
                &fixture.backups,
                &example_identity("hyprland.lua"),
            )
            .is_err()
        );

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

        assert!(
            create_backup(
                &fixture.active,
                &fixture.backups,
                &example_identity("hyprland.conf"),
            )
            .is_err()
        );

        assert_eq!(fs::read_to_string(external).unwrap(), "protected\n");
    }

    #[test]
    fn rejects_insecure_backup_record_permissions() {
        let fixture = Fixture::new();

        fixture.backup("hyprland.conf");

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

        fixture.backup("hyprland.lua");

        fs::remove_file(fixture.backup_path("hyprland.lua")).unwrap();

        fs::write(&target, "modified\n").unwrap();

        assert!(
            restore_from_disk(
                &fixture.active,
                &fixture.backups,
                &example_identity("hyprland.lua"),
            )
            .is_err()
        );

        assert_eq!(fs::read_to_string(&target).unwrap(), "modified\n");
    }

    #[test]
    fn rejects_different_transaction_id() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        fixture.backup("hyprland.lua");

        fs::write(&target, "modified\n").unwrap();

        let plan = ApplyPlan::new("rice-demo", "hyprland.lua", "revision-1").unwrap();

        let wrong = TransactionIdentity::from_parts(OTHER_ID, &plan).unwrap();

        assert!(restore_from_disk(&fixture.active, &fixture.backups, &wrong,).is_err());

        assert_eq!(fs::read_to_string(&target).unwrap(), "modified\n");
    }

    #[test]
    fn rejects_mismatched_filename_identity() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        fixture.backup("hyprland.lua");

        fs::write(&target, "modified\n").unwrap();

        assert!(
            restore_from_disk(
                &fixture.active,
                &fixture.backups,
                &example_identity("hyprland.conf"),
            )
            .is_err()
        );

        assert_eq!(fs::read_to_string(&target).unwrap(), "modified\n");
    }

    #[test]
    fn rejects_tampered_backup_identity() {
        let fixture = Fixture::new();
        let target = fixture.active_path("hyprland.lua");

        fs::write(&target, "original\n").unwrap();

        fixture.backup("hyprland.lua");

        let path = fixture.backup_path(RECORD_FILE);

        let mut document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

        document["identity"]["transaction_id"] = json!(OTHER_ID);

        fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();

        fs::write(&target, "modified\n").unwrap();

        assert!(
            restore_from_disk(
                &fixture.active,
                &fixture.backups,
                &example_identity("hyprland.lua"),
            )
            .is_err()
        );

        assert_eq!(fs::read_to_string(&target).unwrap(), "modified\n");
    }

    #[test]
    fn rejects_legacy_backup_record_schema() {
        let fixture = Fixture::new();

        fixture.backup("hyprland.conf");

        let path = fixture.backup_path(RECORD_FILE);

        let mut document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();

        document["schema_version"] = json!(1);

        fs::write(&path, serde_json::to_vec(&document).unwrap()).unwrap();

        assert!(load_backup_record(&fixture.backups).is_err());
    }
}
