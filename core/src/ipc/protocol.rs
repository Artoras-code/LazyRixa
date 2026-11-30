use serde_json::{Value, json};

// ==========================================
// LAZYRIXA IPC PROTOCOL v1
// ==========================================

pub const PROTOCOL_VERSION: u64 = 1;
pub const MAX_MESSAGE_SIZE: usize = 1024 * 1024;

// ==========================================
// RESPUESTAS
// ==========================================

pub fn error_response(id: Value, code: &str, message: &str) -> Value {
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
// PROCESAR SOLICITUD
// ==========================================

// La deteccion se recibe como funcion.
// Asi el protocolo no depende directamente
// de Hyprland ni de otros programas externos.
pub fn process_request(request: Value, probe_system: fn() -> Value) -> Value {
    let id = request.get("id").cloned().unwrap_or(Value::Null);

    // Comprobar tipo de mensaje
    if request.get("type").and_then(Value::as_str) != Some("request") {
        return error_response(id, "INVALID_REQUEST", "Se esperaba una solicitud");
    }

    // Comprobar version del protocolo
    if request.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL_VERSION) {
        return error_response(
            id,
            "UNSUPPORTED_PROTOCOL",
            "Version del protocolo no compatible",
        );
    }

    // Comprobar identificador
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

    // Ejecutar metodo solicitado
    match request.get("method").and_then(Value::as_str) {
        // ==================================
        // CORE HELLO
        // ==================================
        Some("core.hello") => success_response(
            id,
            json!({
                "name": "LazyRixa Core",
                "version": env!("CARGO_PKG_VERSION"),
                "protocol": PROTOCOL_VERSION
            }),
        ),

        // ==================================
        // SYSTEM PROBE
        // ==================================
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

            success_response(id, probe_system())
        }

        // ==================================
        // METODO DESCONOCIDO
        // ==================================
        Some(_) => error_response(id, "METHOD_NOT_FOUND", "Metodo desconocido"),

        None => error_response(id, "INVALID_REQUEST", "Falta el metodo de la solicitud"),
    }
}

// ==========================================
// PRUEBAS UNITARIAS
// ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    // Respuesta simulada para las pruebas.
    // No ejecuta hyprctl.
    fn mock_probe() -> Value {
        json!({
            "adapter": "hyprland",
            "installed": true,
            "active": true,
            "status": "detected",
            "version": "0.57.2",
            "config_format": "lua"
        })
    }

    #[test]
    fn hello_returns_core_info() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test-001",
                "method": "core.hello",
                "params": {}
            }),
            mock_probe,
        );

        assert_eq!(response["result"]["name"], "LazyRixa Core");
    }

    #[test]
    fn rejects_unsupported_protocol() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 99,
                "id": "test-002",
                "method": "core.hello"
            }),
            mock_probe,
        );

        assert_eq!(response["error"]["code"], "UNSUPPORTED_PROTOCOL");
    }

    #[test]
    fn rejects_unknown_method() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test-003",
                "method": "unknown.method"
            }),
            mock_probe,
        );

        assert_eq!(response["error"]["code"], "METHOD_NOT_FOUND");
    }

    #[test]
    fn rejects_unknown_adapter() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test-004",
                "method": "system.probe",
                "params": {
                    "adapter": "unknown"
                }
            }),
            mock_probe,
        );

        assert_eq!(response["error"]["code"], "UNSUPPORTED_ADAPTER");
    }

    #[test]
    fn probe_returns_system_information() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test-005",
                "method": "system.probe",
                "params": {
                    "adapter": "hyprland"
                }
            }),
            mock_probe,
        );

        assert_eq!(response["result"]["adapter"], "hyprland");

        assert_eq!(response["result"]["status"], "detected");

        assert_eq!(response["result"]["version"], "0.57.2");
    }
}
