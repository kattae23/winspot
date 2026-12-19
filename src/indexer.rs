//! Construye el índice de aplicaciones, ajustes y archivos.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    App,
    Setting,
    Folder,
    File,
}

impl Kind {
    pub fn icon(self) -> &'static str {
        match self {
            Kind::App => "🚀",
            Kind::Setting => "⚙",
            Kind::Folder => "📁",
            Kind::File => "📄",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::App => "Aplicación",
            Kind::Setting => "Sistema",
            Kind::Folder => "Carpeta",
            Kind::File => "Archivo",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub name_lower: String,
    /// Lo que se pasa a ShellExecute (ruta, URI o `shell:AppsFolder\...`).
    pub target: String,
    /// Texto secundario mostrado bajo el nombre.
    pub detail: String,
    pub kind: Kind,
}

impl Entry {
    fn new(name: String, target: String, detail: String, kind: Kind) -> Self {
        Self {
            name_lower: name.to_lowercase(),
            name,
            target,
            detail,
            kind,
        }
    }
}

const MAX_FILES: usize = 30_000;
const SKIP_DIRS: &[&str] = &["node_modules", "target", "appdata", "__pycache__", "venv"];

pub fn build_index(index_files: bool) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut seen_apps = HashSet::new();

    // 1. Accesos directos del menú Inicio y del Escritorio.
    for dir in start_menu_dirs() {
        for e in WalkDir::new(&dir).into_iter().filter_map(Result::ok) {
            if e.file_type().is_file() {
                push_app(&mut out, &mut seen_apps, e.path());
            }
        }
    }
    for dir in desktop_dirs() {
        for e in WalkDir::new(&dir)
            .max_depth(1)
            .into_iter()
            .filter_map(Result::ok)
        {
            if e.file_type().is_file() {
                push_app(&mut out, &mut seen_apps, e.path());
            }
        }
    }

    // 2. Apps de la Store / UWP (Calculadora, Fotos, etc.) vía Get-StartApps.
    for (name, app_id) in start_apps() {
        let key = name.to_lowercase();
        if is_junk(&key) || !seen_apps.insert(key) {
            continue;
        }
        out.push(Entry::new(
            name,
            format!("shell:AppsFolder\\{app_id}"),
            "Aplicación".into(),
            Kind::App,
        ));
    }

    // 3. Atajos del sistema.
    for (name, target) in SYSTEM_ENTRIES {
        out.push(Entry::new(
            name.to_string(),
            target.to_string(),
            "Sistema".into(),
            Kind::Setting,
        ));
    }

    // 4. Archivos y carpetas del usuario.
    let mut files = 0;
    let roots = if index_files { user_dirs() } else { Vec::new() };
    'roots: for root in roots {
        let walker = WalkDir::new(&root)
            .min_depth(1)
            .max_depth(4)
            .into_iter()
            .filter_entry(|e| !is_hidden_or_skipped(e.path()));
        for e in walker.filter_map(Result::ok) {
            let kind = if e.file_type().is_dir() {
                Kind::Folder
            } else {
                Kind::File
            };
            let name = e.file_name().to_string_lossy().into_owned();
            let path = e.path().to_string_lossy().into_owned();
            out.push(Entry::new(name, path.clone(), path, kind));
            files += 1;
            if files >= MAX_FILES {
                break 'roots;
            }
        }
    }

    out
}

const SYSTEM_ENTRIES: &[(&str, &str)] = &[
    ("Configuración", "ms-settings:"),
    ("Wi-Fi", "ms-settings:network-wifi"),
    ("Bluetooth", "ms-settings:bluetooth"),
    ("Pantalla", "ms-settings:display"),
    ("Sonido", "ms-settings:sound"),
    ("Windows Update", "ms-settings:windowsupdate"),
    ("Aplicaciones instaladas", "ms-settings:appsfeatures"),
    ("Panel de control", "control"),
    ("Administrador de tareas", "taskmgr"),
    ("Explorador de archivos", "explorer"),
    ("Papelera de reciclaje", "shell:RecycleBinFolder"),
    ("Descargas", "shell:Downloads"),
    ("Símbolo del sistema", "cmd"),
    ("PowerShell", "powershell"),
];

fn push_app(out: &mut Vec<Entry>, seen: &mut HashSet<String>, path: &Path) {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !matches!(ext.as_str(), "lnk" | "exe" | "url" | "appref-ms") {
        return;
    }
    let Some(name) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
        return;
    };
    let key = name.to_lowercase();
    if is_junk(&key) || !seen.insert(key) {
        return;
    }
    let target = path.to_string_lossy().into_owned();
    out.push(Entry::new(name, target.clone(), target, Kind::App));
}

fn is_junk(name_lower: &str) -> bool {
    ["uninstall", "desinstalar", "unins000"]
        .iter()
        .any(|j| name_lower.contains(j))
}

fn is_hidden_or_skipped(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    name.starts_with('.')
        || name.starts_with('$')
        || name == "desktop.ini"
        || SKIP_DIRS.contains(&name.as_str())
}

fn start_menu_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(pd) = std::env::var_os("ProgramData") {
        v.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(ad) = dirs::data_dir() {
        v.push(ad.join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    v
}

fn desktop_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = dirs::desktop_dir().into_iter().collect();
    if let Some(p) = std::env::var_os("PUBLIC") {
        v.push(PathBuf::from(p).join("Desktop"));
    }
    v
}

fn user_dirs() -> Vec<PathBuf> {
    [
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::download_dir(),
        dirs::picture_dir(),
        dirs::audio_dir(),
        dirs::video_dir(),
    ]
    .into_iter()
    .flatten()
    .filter(|p| p.is_dir())
    .collect()
}

/// Devuelve (Nombre, AppID) de todas las apps del menú Inicio, incluidas las UWP.
///
/// Recorre la carpeta virtual `shell:AppsFolder` con la API de Shell de Windows
/// (lo mismo que hace `Get-StartApps`, pero sin lanzar PowerShell).
fn start_apps() -> Vec<(String, String)> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem,
        KF_FLAG_DEFAULT, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
    };

    unsafe fn name(item: &IShellItem, kind: SIGDN) -> Option<String> {
        let p = item.GetDisplayName(kind).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }

    let mut out = Vec::new();
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let result = (|| -> windows::core::Result<()> {
            let folder: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, HANDLE::default())?;
            let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            loop {
                let mut batch = [None];
                let mut fetched = 0u32;
                if items.Next(&mut batch, Some(&mut fetched)).is_err() || fetched == 0 {
                    break;
                }
                let Some(item) = batch[0].take() else { break };
                if let (Some(n), Some(id)) = (
                    name(&item, SIGDN_NORMALDISPLAY),
                    name(&item, SIGDN_PARENTRELATIVEPARSING),
                ) {
                    if !n.is_empty() && !id.is_empty() {
                        out.push((n, id));
                    }
                }
            }
            Ok(())
        })();
        let _ = result;
        if com {
            CoUninitialize();
        }
    }
    out
}
