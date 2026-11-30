use serde_json::{Value, json};

use std::io;
use std::process::Command;

use crate::system::detector;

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

// ==========================================
// DETECTAR FORMATO DE CONFIGURACION
// ==========================================

// Busca archivos habituales de Hyprland.
// No garantiza que el archivo encontrado
// sea la configuracion actualmente activa.

fn detect_config_format() -> &'static str {
    let Some(directory) = detector::config_directory("hypr") else {
        return "unknown";
    };

    if directory.join("hyprland.lua").is_file() {
        "lua"
    } else if directory.join("hyprland.conf").is_file() {
        "conf"
    } else {
        "unknown"
    }
}

pub fn probe_hyprland() -> Value {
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

            _ => {
                json!({
                    "adapter": "hyprland",
                    "installed": true,
                    "active": false,
                    "status": "invalid_output",
                    "version": null,
                    "config_format": detect_config_format()
                })
            }
        },
    }
}

// ==========================================
// PRUEBAS UNITARIAS
// ==========================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_hyprland_version() {
        let data = json!({
            "tag": "v0.57.2",
            "branch": "v0.57.2"
        });

        assert_eq!(extract_hyprland_version(&data), Some("0.57.2".to_string()));
    }
}
