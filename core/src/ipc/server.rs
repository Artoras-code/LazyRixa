use super::protocol::{MAX_MESSAGE_SIZE, error_response, process_request};
use serde_json::Value;
use std::env;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const MAX_CLIENTS: usize = 8;
const READ_DEADLINE_SECONDS: u64 = 5;
const WRITE_DEADLINE_SECONDS: u64 = 5;
const O_NOFOLLOW_LINUX: i32 = 0o400000;

struct ClientPermit {
    active: Arc<AtomicUsize>,
}

impl Drop for ClientPermit {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::Release);
    }
}

fn secure_runtime_nest() -> io::Result<PathBuf> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "XDG_RUNTIME_DIR no esta definido")
    })?;

    let runtime = PathBuf::from(runtime);
    let root_metadata = fs::symlink_metadata(&runtime)?;

    if !root_metadata.file_type().is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "XDG_RUNTIME_DIR no es un directorio real",
        ));
    }

    let directory = runtime.join("lazyrixa");
    let mut builder = DirBuilder::new();
    builder.mode(0o700);

    match builder.create(&directory) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(error),
    }

    let metadata = fs::symlink_metadata(&directory)?;

    if !metadata.file_type().is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "El directorio IPC no es seguro",
        ));
    }

    if metadata.permissions().mode() & 0o077 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "El directorio IPC tiene permisos demasiado abiertos",
        ));
    }

    Ok(directory)
}

fn claim_core_lease(directory: &Path) -> io::Result<File> {
    let lock_path = directory.join("core.lock");

    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW_LINUX)
        .open(lock_path)?;

    if !lock.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "El bloqueo del Core no es un archivo regular",
        ));
    }

    lock.try_lock().map_err(|error| {
        io::Error::other(format!(
            "No se pudo adquirir el bloqueo exclusivo de LazyRixa Core: {error:?}"
        ))
    })?;

    Ok(lock)
}

fn sweep_stale_socket(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.file_type().is_socket() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "La ruta del socket esta ocupada",
                ));
            }

            match UnixStream::connect(path) {
                Ok(_) => Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "LazyRixa Core ya esta ejecutandose",
                )),
                Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                    fs::remove_file(path)
                }
                Err(error) => Err(error),
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn sip_exact_before(
    stream: &mut UnixStream,
    buffer: &mut [u8],
    deadline: Instant,
) -> io::Result<()> {
    let mut received: usize = 0;

    while received < buffer.len() {
        let remaining = deadline.saturating_duration_since(Instant::now());

        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Tiempo total de lectura agotado",
            ));
        }

        stream.set_read_timeout(Some(remaining))?;

        let (_, pending) = buffer.split_at_mut(received);

        match stream.read(pending) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "El cliente cerro la conexion",
                ));
            }
            Ok(size) => received += size,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }

    Ok(())
}

fn pour_exact_before(stream: &mut UnixStream, buffer: &[u8], deadline: Instant) -> io::Result<()> {
    let mut written: usize = 0;

    while written < buffer.len() {
        let remaining = deadline.saturating_duration_since(Instant::now());

        if remaining.is_zero() {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "Tiempo total de escritura agotado",
            ));
        }

        stream.set_write_timeout(Some(remaining))?;

        let (_, pending) = buffer.split_at(written);

        match stream.write(pending) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "No se pudo enviar la respuesta",
                ));
            }
            Ok(size) => written += size,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }

    Ok(())
}

fn converse_with_client(mut stream: UnixStream, probe_system: fn() -> Value) -> io::Result<()> {
    let read_deadline = Instant::now() + Duration::from_secs(READ_DEADLINE_SECONDS);
    let mut header = [0u8; 4];

    sip_exact_before(&mut stream, &mut header, read_deadline)?;

    let length = u32::from_be_bytes(header) as usize;

    if length == 0 || length > MAX_MESSAGE_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Tamano de solicitud IPC no valido",
        ));
    }

    let mut request_bytes = vec![0u8; length];
    sip_exact_before(&mut stream, &mut request_bytes, read_deadline)?;

    let response = match serde_json::from_slice::<Value>(&request_bytes) {
        Ok(request) => process_request(request, probe_system),
        Err(_) => error_response(
            Value::Null,
            "INVALID_JSON",
            "El mensaje no contiene JSON valido",
        ),
    };

    let payload = serde_json::to_vec(&response).map_err(io::Error::other)?;

    if payload.is_empty() || payload.len() > MAX_MESSAGE_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Respuesta IPC demasiado grande",
        ));
    }

    let size = (payload.len() as u32).to_be_bytes();
    let write_deadline = Instant::now() + Duration::from_secs(WRITE_DEADLINE_SECONDS);

    pour_exact_before(&mut stream, &size, write_deadline)?;
    pour_exact_before(&mut stream, &payload, write_deadline)?;

    Ok(())
}

pub fn run(probe_system: fn() -> Value) -> io::Result<()> {
    let directory = secure_runtime_nest()?;
    let _lease = claim_core_lease(&directory)?;
    let path = directory.join("core.sock");

    sweep_stale_socket(&path)?;

    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;

    let active_clients = Arc::new(AtomicUsize::new(0));

    println!("\n[OK] IPC SERVER READY");
    println!("[OK] Socket: {}", path.display());
    println!("[OK] Maximum clients: {MAX_CLIENTS}");
    println!("[OK] Waiting for connections...\n");

    for connection in listener.incoming() {
        match connection {
            Ok(stream) => {
                let previous = active_clients.fetch_add(1, Ordering::AcqRel);

                if previous >= MAX_CLIENTS {
                    active_clients.fetch_sub(1, Ordering::AcqRel);
                    eprintln!("[IPC] Connection rejected: server busy");
                    continue;
                }

                let tracker = Arc::clone(&active_clients);

                match thread::Builder::new()
                    .name("lazyrixa-ipc".to_string())
                    .spawn(move || {
                        let _permit = ClientPermit { active: tracker };

                        match converse_with_client(stream, probe_system) {
                            Ok(()) => println!("[IPC] Request processed"),
                            Err(error) => eprintln!("[IPC] Request error: {error}"),
                        }
                    }) {
                    Ok(_) => {}
                    Err(error) => {
                        active_clients.fetch_sub(1, Ordering::Release);
                        eprintln!("[IPC] Worker creation failed: {error}");
                    }
                }
            }
            Err(error) => eprintln!("[IPC] Connection error: {error}"),
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn mock_probe() -> Value {
        json!({"adapter": "hyprland"})
    }

    #[test]
    fn hello_survives_socket_roundtrip() {
        let (mut client, server) = UnixStream::pair().unwrap();

        let worker = thread::spawn(move || converse_with_client(server, mock_probe));

        let request = json!({
            "type": "request",
            "protocol": 1,
            "id": "ipc-test",
            "method": "core.hello",
            "params": {}
        });

        let payload = serde_json::to_vec(&request).unwrap();

        client
            .write_all(&(payload.len() as u32).to_be_bytes())
            .unwrap();
        client.write_all(&payload).unwrap();

        let mut header = [0u8; 4];
        client.read_exact(&mut header).unwrap();

        let length = u32::from_be_bytes(header) as usize;
        let mut response = vec![0u8; length];
        client.read_exact(&mut response).unwrap();

        let result: Value = serde_json::from_slice(&response).unwrap();

        assert_eq!(result["id"], "ipc-test");
        assert_eq!(result["result"]["name"], "LazyRixa Core");

        worker.join().unwrap().unwrap();
    }

    #[test]
    fn refuses_expired_read_deadline() {
        let (_client, mut server) = UnixStream::pair().unwrap();
        let mut buffer = vec![0u8; 4];

        let result = sip_exact_before(&mut server, buffer.as_mut_slice(), Instant::now());

        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
    }
}
