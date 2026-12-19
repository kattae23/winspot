//! Busca versiones nuevas en GitHub Releases y lanza el instalador para actualizar.
//!
//! Flujo: el autor sube un tag `vX.Y.Z` → GitHub Actions compila y publica la
//! release → esta función la detecta → el usuario escribe «actualizar» (o elige
//! el aviso) → se ejecuta `install.ps1`, que reemplaza el exe y reinicia WinSpot.

use serde::Deserialize;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

pub const REPO: &str = "kattae23/winspot";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

/// Devuelve la versión publicada más reciente si es mayor que la actual.
pub fn check() -> Option<String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(8))
        .user_agent("winspot-updater")
        .build();
    let release: Release = agent
        .get(&format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .call()
        .ok()?
        .into_json()
        .ok()?;
    let latest = release.tag_name.trim_start_matches('v').to_string();
    is_newer(&latest, CURRENT).then_some(latest)
}

fn parse(v: &str) -> Vec<u64> {
    v.split(|c: char| c == '.' || c == '-')
        .map_while(|p| p.parse().ok())
        .collect()
}

fn is_newer(latest: &str, current: &str) -> bool {
    parse(latest) > parse(current)
}

/// Descarga el instalador más reciente a %TEMP% y lo ejecuta en una ventana de
/// PowerShell visible. El instalador cierra WinSpot, reemplaza el exe y lo
/// vuelve a abrir. Solo se llama cuando el usuario elige «Actualizar».
pub fn run_installer() {
    std::thread::spawn(|| {
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        let url = format!("https://raw.githubusercontent.com/{REPO}/main/install.ps1");
        let Ok(resp) = ureq::get(&url)
            .timeout(Duration::from_secs(20))
            .set("User-Agent", "winspot-updater")
            .call()
        else {
            return;
        };
        let Ok(script) = resp.into_string() else {
            return;
        };
        let path = std::env::temp_dir().join("winspot-install.ps1");
        if std::fs::write(&path, script).is_err() {
            return;
        }
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&path)
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn();
    });
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn versions() {
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.0.9", "0.1.0"));
    }
}
