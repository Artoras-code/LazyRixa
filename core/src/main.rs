use serde_json::{Value, json};

use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

// ==========================================
// LAZYRIXA CORE - IPC v1
// ==========================================

const PROTOCOL_VERSION: u64 = 1;
const MAX_MESSAGE_SIZE: usize = 1024 * 1024;
const CONNECTION_TIMEOUT: u64 = 5;

// ==========================================
// RESPUESTAS IPC
// ==========================================

fn error_response(id: Value, code: &str, message: &str) -> Value {
    json!({
        "type": "response",
        "protocol": PROTOCOL_VERSION,
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

fn success_response(id: Value, result: Value) -> Value {
    json!({
        "type": "response",
        "protocol": PROTOCOL_VERSION,
        "id": id,
        "result": result
    })
}

// ==========================================
// DETECCION DE HYPRLAND
// ==========================================

fn extract_hyprland_version(info: &Value) -> Option<String> {
    for key in ["version", "tag", "branch"] {
        if let Some(raw) = info.get(key).and_then(Value::as_str) {
            let version = raw.strip_prefix('v').unwrap_or(raw);

            if version.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
                return Some(version.to_string());
            }
        }
    }

    None
}

// Detecta archivos habituales de configuracion.
// No garantiza que el archivo encontrado este activo.
fn detect_config_format() -> &'static str {
    let config_home = env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));

    let Some(config_home) = config_home else {
        return "unknown";
    };

    let directory = config_home.join("hypr");

    if directory.join("hyprland.lua").is_file() {
        "lua"
    } else if directory.join("hyprland.conf").is_file() {
        "conf"
    } else {
        "unknown"
    }
}

// Primera version de system.probe: solo lectura.
fn probe_hyprland() -> Value {
    let output = Command::new("hyprctl").args(["-j", "version"]).output();

    match output {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            json!({
                "adapter": "hyprland",
                "installed": false,
                "active": false,
                "status": "not_installed",
                "version": null,
                "config_format": detect_config_format()
            })
        }

        Err(_) => {
            json!({
                "adapter": "hyprland",
                "installed": null,
                "active": false,
                "status": "probe_error",
                "version": null,
                "config_format": detect_config_format()
            })
        }

        Ok(output) if !output.status.success() => {
            json!({
                "adapter": "hyprland",
                "installed": true,
                "active": false,
                "status": "unavailable",
                "version": null,
                "config_format": detect_config_format()
            })
        }

        Ok(output) => match serde_json::from_slice::<Value>(&output.stdout) {
            Ok(info) if info.is_object() => {
                let version = extract_hyprland_version(&info);

                json!({
                    "adapter": "hyprland",
                    "installed": true,
                    "active": true,
                    "status": "detected",
                    "version": version,
                    "config_format": detect_config_format()
                })
            }

            _ => json!({
                "adapter": "hyprland",
                "installed": true,
                "active": false,
                "status": "invalid_output",
                "version": null,
                "config_format": detect_config_format()
            }),
        },
    }
}

// ==========================================
// PROCESAMIENTO DE SOLICITUDES
// ==========================================

fn process_request(request: Value) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);

    if request.get("type").and_then(Value::as_str) != Some("request") {
        return error_response(id, "INVALID_REQUEST", "Se esperaba una solicitud");
    }

    if request.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL_VERSION) {
        return error_response(
            id,
            "UNSUPPORTED_PROTOCOL",
            "Version del protocolo no compatible",
        );
    }

    if request
        .get("id")
        .and_then(Value::as_str)
        .is_none_or(|value| value.is_empty() || value.len() > 128)
    {
        return error_response(
            id,
            "INVALID_REQUEST",
            "Identificador de solicitud no valido",
        );
    }

    match request.get("method").and_then(Value::as_str) {
        // Handshake existente
        Some("core.hello") => success_response(
            id,
            json!({
                "name": "LazyRixa Core",
                "version": env!("CARGO_PKG_VERSION"),
                "protocol": PROTOCOL_VERSION
            }),
        ),

        // Nueva operacion
        Some("system.probe") => {
            let adapter = request
                .get("params")
                .and_then(|params| params.get("adapter"))
                .and_then(Value::as_str);

            if adapter != Some("hyprland") {
                return error_response(
                    id,
                    "UNSUPPORTED_ADAPTER",
                    "Adaptador no compatible o no especificado",
                );
            }

            success_response(id, probe_hyprland())
        }

        Some(_) => error_response(id, "METHOD_NOT_FOUND", "Metodo desconocido"),

        None => error_response(id, "INVALID_REQUEST", "Falta el metodo de la solicitud"),
    }
}

// ==========================================
// RUTA Y PREPARACION DEL SOCKET
// ==========================================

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

// ==========================================
// TRANSPORTE IPC
// ==========================================

fn handle_client(stream: &mut UnixStream) -> io::Result<()> {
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
        Ok(request) => process_request(request),

        Err(_) => error_response(
            Value::Null,
            "INVALID_JSON",
            "El mensaje no contiene JSON valido",
        ),
    };

    let payload = serde_json::to_vec(&response).map_err(io::Error::other)?;

    stream.write_all(&(payload.len() as u32).to_be_bytes())?;
    stream.write_all(&payload)?;
    stream.flush()?;

    Ok(())
}

// ==========================================
// INICIO DE LAZYRIXA CORE
// ==========================================

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("================================");
    println!("          LAZYRIXA CORE");
    println!("================================");
    println!("Version: {}", env!("CARGO_PKG_VERSION"));
    println!("IPC Protocol: v{PROTOCOL_VERSION}");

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

                match handle_client(&mut stream) {
                    Ok(()) => println!("[IPC] Request processed"),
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

// ==========================================
// PRUEBAS UNITARIAS
// ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_returns_core_info() {
        let response = process_request(json!({
            "type": "request",
            "protocol": 1,
            "id": "test-001",
            "method": "core.hello",
            "params": {}
        }));

        assert_eq!(response["result"]["name"], "LazyRixa Core");
    }

    #[test]
    fn rejects_unsupported_protocol() {
        let response = process_request(json!({
            "type": "request",
            "protocol": 99,
            "id": "test-002",
            "method": "core.hello"
        }));

        assert_eq!(response["error"]["code"], "UNSUPPORTED_PROTOCOL");
    }

    #[test]
    fn rejects_unknown_method() {
        let response = process_request(json!({
            "type": "request",
            "protocol": 1,
            "id": "test-003",
            "method": "unknown.method"
        }));

        assert_eq!(response["error"]["code"], "METHOD_NOT_FOUND");
    }

    #[test]
    fn rejects_unknown_adapter() {
        let response = process_request(json!({
            "type": "request",
            "protocol": 1,
            "id": "test-004",
            "method": "system.probe",
            "params": {
                "adapter": "unknown"
            }
        }));

        assert_eq!(response["error"]["code"], "UNSUPPORTED_ADAPTER");
    }

    #[test]
    fn extracts_hyprland_version() {
        let data = json!({
            "tag": "v0.57.2",
            "branch": "v0.57.2"
        });

        assert_eq!(extract_hyprland_version(&data), Some("0.57.2".to_string()));
    }
}
