use std::env;
use std::path::PathBuf;

// ==========================================
// LAZYRIXA - SYSTEM DETECTOR
// ==========================================

// Localiza el directorio de configuracion del
// usuario siguiendo XDG Base Directory.
//
// Prioridad:
// 1. $XDG_CONFIG_HOME
// 2. $HOME/.config
//
// No modifica ningun archivo.

pub fn config_home() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
}

// ==========================================
// DIRECTORIO DE UNA APLICACION
// ==========================================

// Permite localizar directorios como:
// ~/.config/hypr
//
// Mas adelante servira tambien para otros
// adaptadores y herramientas de Linux.

pub fn config_directory(name: &str) -> Option<PathBuf> {
    config_home().map(|home| home.join(name))
}
