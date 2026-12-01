use super::vault_guard;

use std::ffi::OsStr;
use std::fs::{self, File, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const MAX_CONFIG_SIZE: usize = 256 * 1024;

static NEXT_STAGE: AtomicUsize = AtomicUsize::new(1);

#[derive(Debug, Clone)]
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

fn create_backup(active: &File, backups: &File, filename: &str) -> io::Result<BackupRecord> {
    validate_name(filename)?;

    let source = match vault_guard::open_document(active, OsStr::new(filename)) {
        Ok(file) => Some(file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };

    let Some(source) = source else {
        return Ok(BackupRecord {
            filename: filename.to_string(),
            existed: false,
            original_mode: 0,
        });
    };

    let metadata = source.metadata()?;
    let original_mode = metadata.permissions().mode() & 0o777;

    let contents = read_limited(source)?;

    let mut backup = vault_guard::carve_document(backups, OsStr::new(filename))?;

    if let Err(error) = backup.write_all(&contents).and_then(|_| backup.sync_all()) {
        drop(backup);

        let _ = vault_guard::remove_document(backups, OsStr::new(filename));

        return Err(error);
    }

    backups.sync_all()?;

    Ok(BackupRecord {
        filename: filename.to_string(),
        existed: true,
        original_mode,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    use std::os::unix::fs::symlink;
    use std::path::Path;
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

            let root = std::env::temp_dir()
                .join(format!("lazyrixa-isolated-{}-{nonce}", std::process::id()));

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

        let content = vec![b'a'; MAX_CONFIG_SIZE + 1];

        fs::write(fixture.active_path("hyprland.lua"), content).unwrap();

        assert!(create_backup(&fixture.active, &fixture.backups, "hyprland.lua",).is_err());

        assert!(!Path::new(&fixture.backup_path("hyprland.lua")).exists());
    }
}
