use serde_json::{Value, json};

use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

// ==========================================
// LAZYRIXA CORE - CONFIGURACION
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

// ==========================================
// PROCESAMIENTO DE SOLICITUDES
// ==========================================

fn process_request(request: Value) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);

    // Comprobar tipo de mensaje
    if request.get("type").and_then(Value::as_str) != Some("request") {
        return error_response(id, "INVALID_REQUEST", "Se esperaba una solicitud");
    }

    // Validar version del protocolo
    if request.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL_VERSION) {
        return error_response(
            id,
            "UNSUPPORTED_PROTOCOL",
            "Version del protocolo no compatible",
        );
    }

    // El identificador permite relacionar
    // una solicitud con su respuesta.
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

    // Identificar el metodo solicitado
    match request.get("method").and_then(Value::as_str) {
        Some("core.hello") => {
            json!({
                "type": "response",
                "protocol": PROTOCOL_VERSION,
                "id": id,
                "result": {
                    "name": "LazyRixa Core",
                    "version": env!("CARGO_PKG_VERSION"),
                    "protocol": PROTOCOL_VERSION
                }
            })
        }

        Some(_) => error_response(id, "METHOD_NOT_FOUND", "Metodo desconocido"),

        None => error_response(id, "INVALID_REQUEST", "Falta el metodo de la solicitud"),
    }
}

// ==========================================
// RUTA DEL SOCKET
// ==========================================

fn socket_path() -> io::Result<PathBuf> {
    let runtime_dir = env::var_os("XDG_RUNTIME_DIR").ok_or_else(|| {
        io::Error::new(io::ErrorKind::NotFound, "XDG_RUNTIME_DIR no esta definido")
    })?;

    let directory = PathBuf::from(runtime_dir).join("lazyrixa");

    fs::create_dir_all(&directory)?;

    // Solo el usuario puede acceder al directorio.
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o700))?;

    Ok(directory.join("core.sock"))
}

// ==========================================
// PREPARACION DEL SOCKET
// ==========================================

fn prepare_socket(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            // No eliminar archivos normales ni enlaces.
            if !metadata.file_type().is_socket() {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "La ruta esta ocupada por otro archivo",
                ));
            }

            match UnixStream::connect(path) {
                Ok(_) => {
                    // Ya existe un servidor activo.
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "LazyRixa Core ya esta ejecutandose",
                    ));
                }

                Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                    // Socket antiguo sin servidor activo.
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
// COMUNICACION CON CLIENTES
// ==========================================

fn handle_client(stream: &mut UnixStream) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(CONNECTION_TIMEOUT)))?;

    stream.set_write_timeout(Some(Duration::from_secs(CONNECTION_TIMEOUT)))?;

    // Leer cabecera de 4 bytes.
    let mut header = [0u8; 4];
    stream.read_exact(&mut header)?;

    // Convertir longitud big-endian.
    let length = u32::from_be_bytes(header) as usize;

    // Comprobar limite de tamaño.
    if length == 0 || length > MAX_MESSAGE_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Tamaño de mensaje no valido",
        ));
    }

    // Leer el contenido JSON.
    let mut buffer = vec![0u8; length];
    stream.read_exact(&mut buffer)?;

    // Interpretar y procesar la solicitud.
    let response = match serde_json::from_slice::<Value>(&buffer) {
        Ok(request) => process_request(request),

        Err(_) => error_response(
            Value::Null,
            "INVALID_JSON",
            "El mensaje no contiene JSON valido",
        ),
    };

    // Serializar la respuesta.
    let payload = serde_json::to_vec(&response).map_err(io::Error::other)?;

    // Enviar longitud y contenido.
    let response_length = payload.len() as u32;

    stream.write_all(&response_length.to_be_bytes())?;

    stream.write_all(&payload)?;
    stream.flush()?;

    Ok(())
}

// ==========================================
// INICIO DEL SERVIDOR
// ==========================================

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("================================");
    println!("       LAZYRIXA CORE");
    println!("================================");

    println!("Version: {}", env!("CARGO_PKG_VERSION"));

    println!("IPC Protocol: v{PROTOCOL_VERSION}");

    // Obtener ruta del socket.
    let path = socket_path()?;

    // Comprobar que no existe otro servidor.
    prepare_socket(&path)?;

    // Crear servidor local.
    let listener = UnixListener::bind(&path)?;

    // Restringir permisos.
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;

    println!();
    println!("[OK] IPC SERVER READY");
    println!("[OK] Socket: {}", path.display());
    println!("[OK] Waiting for connections...");
    println!();

    // Atender conexiones entrantes.
    for connection in listener.incoming() {
        match connection {
            Ok(mut stream) => {
                println!("[IPC] Client connected");

                match handle_client(&mut stream) {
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

// ==========================================
// PRUEBAS UNITARIAS
// ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hello_returns_core_info() {
        let request = json!({
            "type": "request",
            "protocol": 1,
            "id": "test-001",
            "method": "core.hello",
            "params": {}
        });

        let response = process_request(request);

        assert_eq!(response["result"]["name"], "LazyRixa Core");

        assert_eq!(response["id"], "test-001");
    }

    #[test]
    fn rejects_unsupported_protocol() {
        let request = json!({
            "type": "request",
            "protocol": 99,
            "id": "test-002",
            "method": "core.hello"
        });

        let response = process_request(request);

        assert_eq!(response["error"]["code"], "UNSUPPORTED_PROTOCOL");
    }

    #[test]
    fn rejects_unknown_method() {
        let request = json!({
            "type": "request",
            "protocol": 1,
            "id": "test-003",
            "method": "unknown.method"
        });

        let response = process_request(request);

        assert_eq!(response["error"]["code"], "METHOD_NOT_FOUND");
    }
}
