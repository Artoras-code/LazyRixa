use serde_json::{Value, json};

use crate::projects::catalog::{self, CatalogueIssue};
use crate::projects::exporter::{self, ExportIssue};
use crate::projects::files::{self, RiceFileIssue};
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

fn rice_file_failure(id: Value, issue: RiceFileIssue) -> Value {
    let (code, message) = match issue {
        RiceFileIssue::InvalidId => ("INVALID_PROJECT_ID", "Identificador de proyecto no valido"),

        RiceFileIssue::MissingProject => ("PROJECT_NOT_FOUND", "No se encontro el proyecto"),

        RiceFileIssue::CorruptProject => {
            ("PROJECT_CORRUPT", "Los datos del proyecto no son validos")
        }

        RiceFileIssue::InvalidName => ("INVALID_FILE_NAME", "Nombre de archivo no permitido"),

        RiceFileIssue::MissingFile => (
            "PROJECT_FILE_NOT_FOUND",
            "El archivo no existe en el proyecto",
        ),

        RiceFileIssue::MissingSource => (
            "SOURCE_CONFIG_NOT_FOUND",
            "No se encontro una configuracion de Hyprland",
        ),

        RiceFileIssue::AlreadyImported => ("PROJECT_FILE_EXISTS", "El archivo ya fue importado"),

        RiceFileIssue::InvalidFile => (
            "INVALID_PROJECT_FILE",
            "El archivo no es un archivo regular",
        ),

        RiceFileIssue::TooLarge => ("FILE_TOO_LARGE", "El archivo supera el limite permitido"),

        RiceFileIssue::NotText => ("FILE_NOT_UTF8", "El archivo no contiene texto UTF-8 valido"),

        RiceFileIssue::StaleRevision => (
            "PROJECT_REVISION_CONFLICT",
            "El archivo cambio desde la ultima lectura",
        ),

        RiceFileIssue::Storage => (
            "PROJECT_STORAGE_ERROR",
            "Error al acceder al almacenamiento",
        ),
    };

    error_response(id, code, message)
}

fn export_failure(id: Value, issue: ExportIssue) -> Value {
    let (code, message) = match issue {
        ExportIssue::InvalidId => ("INVALID_PROJECT_ID", "Identificador de proyecto no valido"),

        ExportIssue::MissingProject => ("PROJECT_NOT_FOUND", "No se encontro el proyecto"),

        ExportIssue::CorruptProject => ("PROJECT_CORRUPT", "Los datos del proyecto no son validos"),

        ExportIssue::EmptyRice => ("RICE_EMPTY", "El rice no contiene archivos para exportar"),

        ExportIssue::InvalidFile => (
            "INVALID_PROJECT_FILE",
            "No se pudo leer un archivo del rice",
        ),

        ExportIssue::Storage => (
            "PROJECT_STORAGE_ERROR",
            "No se pudo completar la exportacion",
        ),
    };

    error_response(id, code, message)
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

        Some("project.import") => {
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

            match files::harvest_live_config(project_id) {
                Ok(result) => success_response(id, result),
                Err(issue) => rice_file_failure(id, issue),
            }
        }

        Some("project.files") => {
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

            match files::inventory_rice_files(project_id) {
                Ok(result) => success_response(id, result),
                Err(issue) => rice_file_failure(id, issue),
            }
        }

        Some("project.read") => {
            let params = request.get("params");

            let project_id = params
                .and_then(|value| value.get("id"))
                .and_then(Value::as_str);

            let filename = params
                .and_then(|value| value.get("file"))
                .and_then(Value::as_str);

            let Some(project_id) = project_id else {
                return error_response(
                    id,
                    "INVALID_PROJECT_ID",
                    "Falta el identificador del proyecto",
                );
            };

            let Some(filename) = filename else {
                return error_response(id, "INVALID_FILE_NAME", "Falta el nombre del archivo");
            };

            match files::unfold_rice_file(project_id, filename) {
                Ok(result) => success_response(id, result),
                Err(issue) => rice_file_failure(id, issue),
            }
        }

        Some("project.save") => {
            let params = request.get("params");

            let project_id = params
                .and_then(|value| value.get("id"))
                .and_then(Value::as_str);

            let filename = params
                .and_then(|value| value.get("file"))
                .and_then(Value::as_str);

            let expected = params
                .and_then(|value| value.get("expected"))
                .and_then(Value::as_str);

            let edited = params
                .and_then(|value| value.get("content"))
                .and_then(Value::as_str);

            let Some(project_id) = project_id else {
                return error_response(
                    id,
                    "INVALID_PROJECT_ID",
                    "Falta el identificador del proyecto",
                );
            };

            let Some(filename) = filename else {
                return error_response(id, "INVALID_FILE_NAME", "Falta el nombre del archivo");
            };

            let (Some(expected), Some(edited)) = (expected, edited) else {
                return error_response(
                    id,
                    "INVALID_FILE_CONTENT",
                    "Faltan el contenido original o el editado",
                );
            };

            match files::seal_rice_revision(project_id, filename, expected, edited) {
                Ok(result) => success_response(id, result),
                Err(issue) => rice_file_failure(id, issue),
            }
        }

        Some("project.export") => {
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

            match exporter::ship_rice_snapshot(project_id) {
                Ok(result) => success_response(id, result),
                Err(issue) => export_failure(id, issue),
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

    fn query(method: &str, params: Value) -> Value {
        process_request(
            json!({
                "type": "request",
                "protocol": 1,
                "id": "test",
                "method": method,
                "params": params
            }),
            mock_probe,
        )
    }

    #[test]
    fn hello_returns_core_info() {
        let response = query("core.hello", json!({}));

        assert_eq!(response["result"]["name"], "LazyRixa Core");
    }

    #[test]
    fn rejects_unsupported_protocol() {
        let response = process_request(
            json!({
                "type": "request",
                "protocol": 99,
                "id": "test",
                "method": "core.hello"
            }),
            mock_probe,
        );

        assert_eq!(response["error"]["code"], "UNSUPPORTED_PROTOCOL");
    }

    #[test]
    fn rejects_unknown_method() {
        let response = query("unknown.method", json!({}));

        assert_eq!(response["error"]["code"], "METHOD_NOT_FOUND");
    }

    #[test]
    fn rejects_unknown_adapter() {
        let response = query("system.probe", json!({"adapter": "unknown"}));

        assert_eq!(response["error"]["code"], "UNSUPPORTED_ADAPTER");
    }

    #[test]
    fn probe_returns_system_information() {
        let response = query("system.probe", json!({"adapter": "hyprland"}));

        assert_eq!(response["result"]["version"], "0.57.2");
    }

    #[test]
    fn rejects_invalid_project_name() {
        let response = query("project.create", json!({"name": "../hypr"}));

        assert_eq!(response["error"]["code"], "INVALID_PROJECT_NAME");
    }

    #[test]
    fn rejects_missing_project_id() {
        let response = query("project.open", json!({}));

        assert_eq!(response["error"]["code"], "INVALID_PROJECT_ID");
    }

    #[test]
    fn rejects_unsafe_project_id() {
        let response = query("project.open", json!({"id": "../hypr"}));

        assert_eq!(response["error"]["code"], "INVALID_PROJECT_ID");
    }

    #[test]
    fn rejects_unsafe_file_read() {
        let response = query(
            "project.read",
            json!({
                "id": "rice-studio-1",
                "file": "../../.ssh/id_rsa"
            }),
        );

        assert_eq!(response["error"]["code"], "INVALID_FILE_NAME");
    }

    #[test]
    fn rejects_unsafe_file_save() {
        let response = query(
            "project.save",
            json!({
                "id": "rice-studio-1",
                "file": "../hyprland.lua",
                "expected": "original",
                "content": "editado"
            }),
        );

        assert_eq!(response["error"]["code"], "INVALID_FILE_NAME");
    }

    #[test]
    fn rejects_missing_export_project_id() {
        let response = query("project.export", json!({}));

        assert_eq!(response["error"]["code"], "INVALID_PROJECT_ID");
    }
}
