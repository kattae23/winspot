//! Ajustes de WinSpot, guardados en %APPDATA%\WinSpot\config.json.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "WinSpot";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Buscar versiones nuevas en GitHub al arrancar.
    pub check_updates: bool,
    /// Usar Win+Espacio (hook de teclado). Si es `false`, solo Alt+Espacio.
    pub win_space: bool,
    /// Indexar Escritorio, Documentos, Descargas, Imágenes, Música y Vídeos.
    pub index_files: bool,
    /// Mostrar el conversor de bolívares (BCV / USDT / EUR).
    pub currency: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            check_updates: true,
            win_space: true,
            index_files: true,
            currency: true,
        }
    }
}

fn path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("WinSpot").join("config.json"))
}

impl Config {
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(p, text);
        }
    }
}

// ----------------------------------------------------------- inicio con Windows
// Se escribe directamente en el registro con la API de Win32 (sin lanzar reg.exe).

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// ¿Está WinSpot registrado para arrancar con Windows?
pub fn autostart_enabled() -> bool {
    let (key, name) = (wide(RUN_KEY), wide(VALUE));
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            null_mut(),
        ) == ERROR_SUCCESS
    }
}

/// Activa o desactiva el arranque con Windows (clave Run del usuario).
pub fn set_autostart(on: bool) -> bool {
    let (key, name) = (wide(RUN_KEY), wide(VALUE));
    unsafe {
        if on {
            let Ok(exe) = std::env::current_exe() else {
                return false;
            };
            let data = wide(&format!("\"{}\"", exe.display()));
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            ) == ERROR_SUCCESS
        } else {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr());
            r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND
        }
    }
}
