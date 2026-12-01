use super::vault_guard;

use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;

const MAX_CONFIG_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
enum DestinationRevision {
    Missing,
    Existing {
        device: u64,
        inode: u64,
        mode: u32,
        contents: Vec<u8>,
    },
}

fn invalid_data(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn validate_filename(filename: &str) -> io::Result<()> {
    if matches!(filename, "hyprland.lua" | "hyprland.conf") {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unsupported configuration filename",
        ))
    }
}

fn same_identity(left: &Metadata, right: &Metadata) -> bool {
    left.dev() == right.dev()
        && left.ino() == right.ino()
        && left.len() == right.len()
        && left.mode() == right.mode()
        && left.mtime() == right.mtime()
        && left.mtime_nsec() == right.mtime_nsec()
        && left.ctime() == right.ctime()
        && left.ctime_nsec() == right.ctime_nsec()
}

fn capture_revision(directory: &File, filename: &str) -> io::Result<DestinationRevision> {
    validate_filename(filename)?;

    let mut file = match vault_guard::open_document(directory, OsStr::new(filename)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(DestinationRevision::Missing);
        }
        Err(error) => return Err(error),
    };

    let before = file.metadata()?;

    if !before.is_file() || before.uid() != unsafe { libc::geteuid() } || before.nlink() != 1 {
        return Err(invalid_data("Destination is not a safe regular file"));
    }

    if before.len() > MAX_CONFIG_BYTES as u64 {
        return Err(invalid_data("Configuration exceeds size limit"));
    }

    let mut contents = Vec::new();

    file.by_ref()
        .take((MAX_CONFIG_BYTES + 1) as u64)
        .read_to_end(&mut contents)?;

    if contents.len() > MAX_CONFIG_BYTES {
        return Err(invalid_data("Configuration exceeds size limit"));
    }

    if std::str::from_utf8(&contents).is_err() {
        return Err(invalid_data("Configuration is not UTF-8"));
    }

    let after = file.metadata()?;

    if !same_identity(&before, &after) {
        return Err(io::Error::other("Configuration changed during inspection"));
    }

    let reopened = vault_guard::open_document(directory, OsStr::new(filename))?;

    let current = reopened.metadata()?;

    if !same_identity(&after, &current) {
        return Err(io::Error::other(
            "Configuration was replaced during inspection",
        ));
    }

    Ok(DestinationRevision::Existing {
        device: current.dev(),
        inode: current.ino(),
        mode: current.mode(),
        contents,
    })
}

fn verify_revision(
    directory: &File,
    filename: &str,
    expected: &DestinationRevision,
) -> io::Result<()> {
    let current = capture_revision(directory, filename)?;

    if &current == expected {
        Ok(())
    } else {
        Err(io::Error::other("Destination revision has changed"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_TEST: AtomicUsize = AtomicUsize::new(1);

    struct Fixture {
        root: PathBuf,
        directory: File,
    }

    impl Fixture {
        fn new() -> Self {
            let ordinal = NEXT_TEST.fetch_add(1, Ordering::Relaxed);

            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();

            let root = std::env::temp_dir().join(format!(
                "lazyrixa-revision-{}-{nonce}-{ordinal}",
                std::process::id()
            ));

            fs::create_dir(&root).unwrap();

            let directory = vault_guard::traverse_absolute(&root, false).unwrap();

            Self { root, directory }
        }

        fn path(&self, filename: &str) -> PathBuf {
            self.root.join(filename)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn accepts_unchanged_configuration() {
        let fixture = Fixture::new();

        fs::write(fixture.path("hyprland.lua"), "return {}\n").unwrap();

        let revision = capture_revision(&fixture.directory, "hyprland.lua").unwrap();

        assert!(verify_revision(&fixture.directory, "hyprland.lua", &revision).is_ok());
    }

    #[test]
    fn detects_modified_configuration() {
        let fixture = Fixture::new();

        let path = fixture.path("hyprland.lua");

        fs::write(&path, "original\n").unwrap();

        let revision = capture_revision(&fixture.directory, "hyprland.lua").unwrap();

        fs::write(&path, "modified\n").unwrap();

        assert!(verify_revision(&fixture.directory, "hyprland.lua", &revision).is_err());
    }

    #[test]
    fn detects_newly_created_destination() {
        let fixture = Fixture::new();

        let revision = capture_revision(&fixture.directory, "hyprland.conf").unwrap();

        assert_eq!(revision, DestinationRevision::Missing);

        fs::write(fixture.path("hyprland.conf"), "monitor = ...\n").unwrap();

        assert!(verify_revision(&fixture.directory, "hyprland.conf", &revision).is_err());
    }

    #[test]
    fn detects_deleted_destination() {
        let fixture = Fixture::new();

        let path = fixture.path("hyprland.lua");

        fs::write(&path, "return {}\n").unwrap();

        let revision = capture_revision(&fixture.directory, "hyprland.lua").unwrap();

        fs::remove_file(&path).unwrap();

        assert!(verify_revision(&fixture.directory, "hyprland.lua", &revision).is_err());
    }

    #[test]
    fn detects_replaced_file_with_same_content() {
        let fixture = Fixture::new();

        let target = fixture.path("hyprland.lua");
        let replacement = fixture.path("replacement.tmp");

        fs::write(&target, "return {}\n").unwrap();

        let revision = capture_revision(&fixture.directory, "hyprland.lua").unwrap();

        fs::write(&replacement, "return {}\n").unwrap();
        fs::rename(&replacement, &target).unwrap();

        assert!(verify_revision(&fixture.directory, "hyprland.lua", &revision).is_err());
    }

    #[test]
    fn rejects_symlinked_destination() {
        let fixture = Fixture::new();

        let external = fixture.path("external.lua");

        fs::write(&external, "protected\n").unwrap();

        symlink(&external, fixture.path("hyprland.lua")).unwrap();

        assert!(capture_revision(&fixture.directory, "hyprland.lua").is_err());

        assert_eq!(fs::read_to_string(external).unwrap(), "protected\n");
    }
}
