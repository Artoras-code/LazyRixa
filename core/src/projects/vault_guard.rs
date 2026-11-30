use std::ffi::OsStr;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

const O_DIRECTORY: i32 = 0o200000;
const O_NOFOLLOW: i32 = 0o400000;
const O_NONBLOCK: i32 = 0o4000;
const LOCK_EX: i32 = 2;

unsafe extern "C" {
    fn geteuid() -> u32;
    fn flock(fd: i32, operation: i32) -> i32;
}

fn unsuitable(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

pub fn anchored_path(directory: &File) -> PathBuf {
    PathBuf::from(format!("/proc/self/fd/{}", directory.as_raw_fd()))
}

pub fn enter_directory(parent: &File, name: &OsStr) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(O_DIRECTORY | O_NOFOLLOW)
        .open(anchored_path(parent).join(name))
}

pub fn carve_directory(parent: &File, name: &OsStr) -> io::Result<File> {
    let mut builder = DirBuilder::new();
    builder.mode(0o700);
    builder.create(anchored_path(parent).join(name))?;
    let directory = enter_directory(parent, name)?;
    guard_private(&directory)?;
    Ok(directory)
}

pub fn traverse_absolute(path: &Path, create: bool) -> io::Result<File> {
    if !path.is_absolute() {
        return Err(unsuitable("La ruta debe ser absoluta"));
    }

    let mut current = OpenOptions::new()
        .read(true)
        .custom_flags(O_DIRECTORY | O_NOFOLLOW)
        .open("/")?;

    for component in path.components() {
        match component {
            Component::RootDir => {}
            Component::Normal(name) => {
                current = match enter_directory(&current, name) {
                    Ok(directory) => directory,
                    Err(error) if create && error.kind() == io::ErrorKind::NotFound => {
                        match carve_directory(&current, name) {
                            Ok(directory) => directory,
                            Err(retry) if retry.kind() == io::ErrorKind::AlreadyExists => {
                                enter_directory(&current, name)?
                            }
                            Err(retry) => return Err(retry),
                        }
                    }
                    Err(error) => return Err(error),
                };
            }
            _ => return Err(unsuitable("La ruta contiene componentes no permitidos")),
        }
    }

    Ok(current)
}

pub fn guard_private(directory: &File) -> io::Result<()> {
    let metadata = directory.metadata()?;
    let uid = unsafe { geteuid() };

    if !metadata.is_dir() || metadata.uid() != uid {
        return Err(unsuitable("El directorio no pertenece al usuario actual"));
    }

    if metadata.permissions().mode() & 0o077 != 0 {
        directory.set_permissions(fs::Permissions::from_mode(0o700))?;
    }

    Ok(())
}

pub fn open_document(directory: &File, name: &OsStr) -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW | O_NONBLOCK)
        .open(anchored_path(directory).join(name))?;

    if !file.metadata()?.is_file() {
        return Err(unsuitable("El objeto no es un archivo regular"));
    }

    Ok(file)
}

pub fn carve_document(directory: &File, name: &OsStr) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW | O_NONBLOCK)
        .open(anchored_path(directory).join(name))
}

pub struct VaultLease {
    _file: File,
}

pub fn reserve_vault(directory: &File) -> io::Result<VaultLease> {
    let name = OsStr::new(".lazyrixa.lock");
    let path = anchored_path(directory).join(name);

    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW | O_NONBLOCK)
        .open(path)?;

    let metadata = file.metadata()?;
    let uid = unsafe { geteuid() };

    if !metadata.is_file() || metadata.uid() != uid || metadata.nlink() != 1 {
        return Err(unsuitable("Archivo de bloqueo no valido"));
    }

    let result = unsafe { flock(file.as_raw_fd(), LOCK_EX) };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }

    Ok(VaultLease { _file: file })
}

pub fn remove_document(directory: &File, name: &OsStr) -> io::Result<()> {
    fs::remove_file(anchored_path(directory).join(name))
}

pub fn rename_document(directory: &File, old: &OsStr, new: &OsStr) -> io::Result<()> {
    let base = anchored_path(directory);
    fs::rename(base.join(old), base.join(new))?;
    directory.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEST: AtomicUsize = AtomicUsize::new(1);

    #[test]
    fn rejects_intermediate_symlinks() {
        let ordinal = NEXT_TEST.fetch_add(1, Ordering::Relaxed);
        let base =
            std::env::temp_dir().join(format!("lazyrixa-vault-{}-{ordinal}", std::process::id()));
        fs::create_dir(&base).unwrap();
        fs::create_dir(base.join("target")).unwrap();
        symlink(base.join("target"), base.join("link")).unwrap();
        assert!(traverse_absolute(&base.join("link"), false).is_err());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn rejects_symlink_documents() {
        let ordinal = NEXT_TEST.fetch_add(1, Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!(
            "lazyrixa-document-{}-{ordinal}",
            std::process::id()
        ));
        fs::create_dir(&base).unwrap();
        let directory = traverse_absolute(&base, false).unwrap();
        fs::write(base.join("original"), b"safe").unwrap();
        symlink("original", base.join("hyprland.lua")).unwrap();
        assert!(open_document(&directory, OsStr::new("hyprland.lua")).is_err());
        drop(directory);
        fs::remove_dir_all(base).unwrap();
    }
}
