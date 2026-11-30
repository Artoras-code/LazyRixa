use serde_json::{Value, json};

use crate::projects::catalog::{self, CatalogueIssue};

use crate::projects::manager::{self, ProjectError};

pub const PROTOCOL_VERSION: u64 = 1;
pub const MAX_MESSAGE_SIZE: usize = 1024 * 1024;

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

fn catalogue_failure(id: Value, issue: CatalogueIssue) -> Value {
    match issue {
        CatalogueIssue::InvalidId => error_response(
            id,
            "INVALID_PROJECT_ID",
            "Identificador de proyecto no valido",
        ),

        CatalogueIssue::Missing => {
            error_response(id, "PROJECT_NOT_FOUND", "No se encontro el proyecto")
        }

        CatalogueIssue::Corrupt => error_response(
            id,
            "PROJECT_CORRUPT",
            "El proyecto contiene archivos invalidos",
        ),

        CatalogueIssue::Storage => error_response(
            id,
            "PROJECT_STORAGE_ERROR",
            "No se pudo acceder al almacenamiento",
        ),
    }
}

pub fn process_request(request: Value, probe_system: fn() -> Value) -> Value {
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
        Some("core.hello") => success_response(
            id,
            json!({
                "name": "LazyRixa Core",
                "version": env!("CARGO_PKG_VERSION"),
                "protocol": PROTOCOL_VERSION
            }),
        ),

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

        Some("project.create") => {
            let name = request
                .get("params")
                .and_then(|params| params.get("name"))
                .and_then(Value::as_str);

            let Some(name) = name else {
                return error_response(
                    id,
                    "INVALID_PROJECT_NAME",
                    "Falta un nombre de proyecto valido",
                );
            };

            match manager::create_project(name) {
                Ok(project) => success_response(id, project),

                Err(ProjectError::InvalidName) => {
                    error_response(id, "INVALID_PROJECT_NAME", "Nombre de proyecto no valido")
                }

                Err(ProjectError::AlreadyExists) => error_response(
                    id,
                    "PROJECT_ALREADY_EXISTS",
                    "Ya existe un proyecto con ese nombre",
                ),

                Err(ProjectError::Storage) => error_response(
                    id,
                    "PROJECT_STORAGE_ERROR",
                    "No se pudo crear el proyecto en disco",
                ),
            }
        }

        Some("project.list") => match catalog::unearth_rices() {
            Ok(result) => success_response(id, result),
            Err(issue) => catalogue_failure(id, issue),
        },

        Some("project.open") => {
            let project_id = request
                .get("params")
                .and_then(|params| params.get("id"))
                .and_then(Value::as_str);

            let Some(project_id) = project_id else {
                return error_response(
                    id,
                    "INVALID_PROJECT_ID",
                    "Falta el identificador del proyecto",
                );
            };

            match catalog::awaken_rice(project_id) {
                Ok(result) => success_response(id, result),
                Err(issue) => catalogue_failure(id, issue),
            }
        }

        Some(_) => error_response(id, "METHOD_NOT_FOUND", "Metodo desconocido"),

        None => error_response(id, "INVALID_REQUEST", "Falta el metodo de la solicitud"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

        assert_eq!(response["result"]["version"], "0.57.2");
    }

    #[test]
    fn rejects_invalid_project_name() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test-006",
                "method": "project.create",
                "params": {
                    "name": "../hypr"
                }
            }),
            mock_probe,
        );

        assert_eq!(response["error"]["code"], "INVALID_PROJECT_NAME");
    }

    #[test]
    fn rejects_missing_project_id() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test-007",
                "method": "project.open",
                "params": {}
            }),
            mock_probe,
        );

        assert_eq!(response["error"]["code"], "INVALID_PROJECT_ID");
    }

    #[test]
    fn rejects_unsafe_project_id() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test-008",
                "method": "project.open",
                "params": {
                    "id": "../hypr"
                }
            }),
            mock_probe,
        );

        assert_eq!(response["error"]["code"], "INVALID_PROJECT_ID");
    }
}
