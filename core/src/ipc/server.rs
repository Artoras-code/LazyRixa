use super::protocol::{MAX_MESSAGE_SIZE, error_response, process_request};
use serde_json::Value;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

const CONNECTION_TIMEOUT: u64 = 5;

fn socket_path() -> io::Result<PathBuf> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "XDG_RUNTIME_DIR no esta definido")
    })?;

    let directory = PathBuf::from(runtime_dir).join("lazyrixa");

    fs::create_dir_all(&directory)?;

    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;

    Ok(directory.join("core.sock"))
}

fn prepare_socket(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            if !metadata.file_type().is_socket() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "La ruta esta ocupada por otro archivo",
                ));
            }

            match UnixStream::connect(path) {
                Ok(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "LazyRixa Core ya esta ejecutandose",
                    ));
                }

                Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                    fs::remove_file(path)?;
                }

                Err(error) => return Err(error),
            }
        }

        Err(error) if error.kind() == io::ErrorKind::NotFound => {}

        Err(error) => return Err(error),
    }

    Ok(())
}

fn handle_client(stream: &mut UnixStream, probe_system: fn() -> Value) -> io::Result<()> {
    let timeout = Duration::from_secs(CONNECTION_TIMEOUT);

    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;

    let mut header = [0u8; 4];

    stream.read_exact(&mut header)?;

    let length = u32::from_be_bytes(header) as usize;

    if length == 0 || length > MAX_MESSAGE_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Tamano de mensaje no valido",
        ));
    }

    let mut buffer = vec![0u8; length];

    stream.read_exact(&mut buffer)?;

    let response = match serde_json::from_slice::<Value>(&buffer) {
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

    let size = payload.len() as u32;

    stream.write_all(&size.to_be_bytes())?;
    stream.write_all(&payload)?;
    stream.flush()?;

    Ok(())
}

// ==========================================
// INICIAR SERVIDOR IPC
// ==========================================

pub fn run(probe_system: fn() -> Value) -> io::Result<()> {
    let path = socket_path()?;

    prepare_socket(&path)?;

    let listener = UnixListener::bind(&path)?;

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;

    println!("\n[OK] IPC SERVER READY");
    println!("[OK] Socket: {}", path.display());
    println!("[OK] Waiting for connections...\n");

    for connection in listener.incoming() {
        match connection {
            Ok(mut stream) => {
                println!("[IPC] Client connected");

                match handle_client(&mut stream, probe_system) {
                    Ok(()) => {
                        println!("[IPC] Request processed");
                    }

                    Err(error) => {
                        eprintln!("[IPC] Request error: {error}");
                    }
                }
            }

            Err(error) => {
                eprintln!("[IPC] Connection error: {error}");
            }
        }
    }

    Ok(())
}
