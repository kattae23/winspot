//! Llamadas a Win32: abrir cosas, mostrar/ocultar la ventana, instancia única.

use std::os::windows::process::CommandExt; // raw_arg (reveal)
use std::process::Command;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, SetForegroundWindow, ShowWindow, SW_HIDE, SW_SHOW, SW_SHOWNORMAL,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Abre un archivo, carpeta, URL, URI (`ms-settings:`) o app con el manejador por defecto.
pub fn open(target: &str) -> bool {
    let op = wide("open");
    let file = wide(target);
    let r = unsafe {
        ShellExecuteW(
            null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    r as isize > 32
}

/// Abre el Explorador con el archivo seleccionado.
pub fn reveal(path: &str) {
    let _ = Command::new("explorer")
        .raw_arg(format!("/select,\"{path}\""))
        .spawn();
}

/// Cierra esta instancia y abre otra (para aplicar ajustes que lo requieren).
/// La nueva espera a que esta suelte el mutex de instancia única (`--restart`).
pub fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).arg("--restart").spawn();
    }
    std::process::exit(0);
}

/// Coloca la ventana centrada en el monitor donde está el cursor, a un 22 % de
/// la altura del área de trabajo. `width` va en puntos lógicos (se escala con
/// el DPI de ese monitor).
pub fn place_on_cursor_monitor(hwnd: isize, width: f32) {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    };
    if hwnd == 0 {
        return;
    }
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return;
        }
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(mon, &mut info) == 0 {
            return;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = dx as f32 / 96.0;
        let wa = info.rcWork;
        let w = (width * scale).round() as i32;
        let x = wa.left + ((wa.right - wa.left) - w) / 2;
        let y = wa.top + ((wa.bottom - wa.top) as f32 * 0.22) as i32;
        SetWindowPos(
            hwnd as *mut core::ffi::c_void,
            null_mut(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub fn show_window(hwnd: isize, width: f32) {
    if hwnd == 0 {
        return;
    }
    place_on_cursor_monitor(hwnd, width);
    let h = hwnd as *mut core::ffi::c_void;
    unsafe {
        ShowWindow(h, SW_SHOW);
        BringWindowToTop(h);
        SetForegroundWindow(h);
    }
}

pub fn hide_window(hwnd: isize) {
    if hwnd != 0 {
        unsafe { ShowWindow(hwnd as *mut core::ffi::c_void, SW_HIDE) };
    }
}

/// Devuelve `false` si ya hay otra instancia de WinSpot ejecutándose.
/// Con `--restart` espera hasta 5 s a que la instancia anterior termine.
pub fn acquire_single_instance() -> bool {
    let name = wide("Local\\WinSpotSingleInstance");
    let attempts = if std::env::args().any(|a| a == "--restart") {
        50
    } else {
        1
    };
    for i in 0..attempts {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        unsafe {
            let h = CreateMutexW(null(), 1, name.as_ptr());
            if h.is_null() {
                return false;
            }
            if GetLastError() != ERROR_ALREADY_EXISTS {
                // El handle se deja abierto a propósito durante toda la vida del proceso.
                return true;
            }
            CloseHandle(h);
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Win+Espacio mediante un hook de teclado de bajo nivel.
//
// Windows reserva Win+Espacio (cambio de idioma), así que RegisterHotKey falla.
// Con WH_KEYBOARD_LL lo interceptamos antes que el sistema y nos "comemos" la
// tecla. Para que al soltar Win no se abra el menú Inicio, inyectamos una
// pulsación de una tecla virtual sin asignar (0xE8), igual que hace PowerToys.
//
// Para que sea 100% fiable:
// - El hook vive en su PROPIO hilo con su propio bucle de mensajes. Así nunca
//   espera a la interfaz (si un hook tarda, Windows deja pasar la tecla y
//   acaba desinstalándolo sin avisar).
// - El hook solo decide "comer o no" la tecla y avisa por un canal; abrir la
//   ventana lo hace otro hilo.
// ---------------------------------------------------------------------------

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VK_LWIN, VK_RWIN, VK_SPACE,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, HC_ACTION,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP,
};

static EVENTS: OnceLock<Mutex<Sender<()>>> = OnceLock::new();
static SPACE_SWALLOWED: AtomicBool = AtomicBool::new(false);

/// Instala el hook en un hilo dedicado. Devuelve `true` si quedó activo.
pub fn install_win_space_hook(callback: impl Fn() + Send + 'static) -> bool {
    let (tx, rx) = channel::<()>();
    if EVENTS.set(Mutex::new(tx)).is_err() {
        return false;
    }

    // Hilo trabajador: evita el menú Inicio y abre/cierra la ventana.
    std::thread::spawn(move || {
        for () in rx {
            send_dummy_key();
            callback();
        }
    });

    // Hilo del hook.
    let (ok_tx, ok_rx) = channel();
    std::thread::spawn(move || unsafe {
        let hmod = GetModuleHandleW(null());
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), hmod, 0);
        let _ = ok_tx.send(!hook.is_null());
        if hook.is_null() {
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    ok_rx.recv().unwrap_or(false)
}

/// Estado real de Win según el sistema (no se queda "pegado" tras Win+L, UAC, etc.).
fn win_down() -> bool {
    let pressed = |vk: u16| unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 };
    pressed(VK_LWIN) || pressed(VK_RWIN)
}

/// Pulsa una tecla virtual sin asignar para que al soltar Win no se abra Inicio.
fn send_dummy_key() {
    let key = |flags| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: 0xE8,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    let inputs = [key(0), key(KEYEVENTF_KEYUP)];
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        );
    }
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let kb = &*(lparam as *const KBDLLHOOKSTRUCT);
        let msg = wparam as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        let vk = kb.vkCode;

        if vk == VK_SPACE as u32 && kb.flags & LLKHF_INJECTED == 0 {
            if down {
                if SPACE_SWALLOWED.load(SeqCst) {
                    return 1; // autorepetición mientras se mantiene: ignorar
                }
                if win_down() {
                    SPACE_SWALLOWED.store(true, SeqCst);
                    if let Some(tx) = EVENTS.get() {
                        let _ = tx.lock().map(|t| t.send(()));
                    }
                    return 1; // Windows nunca ve este Win+Espacio
                }
            } else if up && SPACE_SWALLOWED.swap(false, SeqCst) {
                return 1;
            }
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}
