//! Canal entre la burbuja y la consola: nombres de instancia, comandos y medición externa.

use std::fs::{self, File};
use std::io;
use std::path::Path;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MONITORINFOEXW,
    MonitorFromWindow,
};
use windows_sys::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId,
    IsWindowVisible, RegisterWindowMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW,
    WS_EX_NOACTIVATE, WS_EX_TOPMOST,
};

use crate::geometry::{MARGIN_PX, Rect, scale};
use crate::state::default_state_dir;
use crate::usage::fnv1a64;

pub const QUERY: usize = 1;
pub const SHOW: usize = 2;
pub const HIDE: usize = 3;
pub const QUIT: usize = 4;
pub const DRAG: usize = 5;
pub const HOVER_ON: usize = 6;
pub const HOVER_OFF: usize = 7;

pub const COMMAND_OK: isize = 1;
pub const COMMAND_FAILED: isize = 2;

const ANSWER_TIMEOUT_MS: u32 = 5_000;
const REPORT_NAME: &str = "probe.json";
const REPORT_TEMPORARY: &str = "probe.json.tmp";

pub enum ProbeError {
    /// Sin respuesta en 5 s, comando no atendido o ventana desaparecida.
    NoAnswer,
    /// La aplicación no pudo publicar su estado, o falló Win32.
    Failed(String),
}

#[derive(Serialize)]
pub struct ProbeReport {
    pub pid: u32,
    /// Píxeles físicos.
    pub rect: Rect,
    pub visible: bool,
    pub topmost: bool,
    pub noactivate: bool,
    pub dpi: u32,
    /// Área de trabajo del monitor más cercano.
    pub work: Rect,
    pub monitor: String,
    /// "left" | "right" | "none", calculado desde `rect` y `work`.
    pub edge: String,
    pub inside_work: bool,
    pub private_ws_bytes: u64,
    /// Núcleo + usuario.
    pub cpu_ms: u64,
    /// Solo con la acción `cpu`; si no, 0.
    pub cpu_delta_ms: u64,
    pub app: AppReport,
}

/// Lo que la aplicación publica en `<state-dir>\probe.json` al recibir `QUERY`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppReport {
    /// "loading" | "ok" | "no_data".
    pub status: String,
    /// Lo que se ve en el centro de la burbuja.
    pub center_text: String,
    /// Tokens de hoy y de 7 días, abreviados.
    pub today_text: String,
    pub week_text: String,
    /// Usado de cada límite del plan, tal como se dibuja; nulo si no se conoce.
    pub session_percent: Option<u8>,
    pub week_percent: Option<u8>,
    pub panel_visible: bool,
    pub panel_lines: Vec<String>,
    pub dimmed: bool,
    /// `SourceConstantAlpha` aplicada.
    pub opacity: u8,
    /// Último `NIM_ADD` correcto y no eliminado.
    pub tray: bool,
    /// `NIM_ADD` correctos desde el inicio.
    pub tray_adds: u32,
    /// Resúmenes recibidos.
    pub snapshots: u64,
    /// Duración de la primera lectura.
    pub scan_ms: u64,
}

/// `principal` para el directorio normal; si no, una huella de la ruta.
pub fn instance_id(state_dir: &Path) -> String {
    let normalized = |path: &Path| {
        let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let text = absolute.to_string_lossy().to_lowercase().replace('/', "\\");
        text.trim_end_matches('\\').to_owned()
    };
    let text = normalized(state_dir);
    if default_state_dir().is_some_and(|dir| normalized(&dir) == text) {
        "principal".to_owned()
    } else {
        format!("{:016x}", fnv1a64(text.as_bytes()))
    }
}

/// UTF-16 con NUL final.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn window_class(id: &str) -> Vec<u16> {
    wide(&format!("BurbujaTokens.Window.{id}"))
}

pub fn panel_class(id: &str) -> Vec<u16> {
    wide(&format!("BurbujaTokens.Panel.{id}"))
}

pub fn menu_class(id: &str) -> Vec<u16> {
    wide(&format!("BurbujaTokens.Menu.{id}"))
}

pub fn mutex_name(id: &str) -> Vec<u16> {
    wide(&format!("Local\\BurbujaTokens.{id}"))
}

/// Número del mensaje de comandos; el mismo en todos los procesos.
pub fn command_message() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    *MESSAGE.get_or_init(|| registered_message("BurbujaTokens.Command.v1"))
}

pub fn registered_message(name: &str) -> u32 {
    let name = wide(name);
    // SAFETY: `name` termina en NUL y vive durante la llamada.
    unsafe { RegisterWindowMessageW(name.as_ptr()) }
}

pub fn pack_point(x: i32, y: i32) -> isize {
    ((i64::from(x) << 32) | i64::from(y as u32)) as isize
}

pub fn unpack_point(v: isize) -> (i32, i32) {
    ((v as i64 >> 32) as i32, v as i64 as u32 as i32)
}

/// Encuentra también ventanas ocultas.
pub fn find_window(id: &str) -> Option<HWND> {
    let class = window_class(id);
    // SAFETY: `class` termina en NUL y vive durante la llamada.
    let hwnd = unsafe { FindWindowW(class.as_ptr(), std::ptr::null()) };
    (!hwnd.is_null()).then_some(hwnd)
}

/// `None` si la ventana no contesta en 5 s o ya no existe.
pub fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> Option<isize> {
    let mut answer = 0;
    // SAFETY: `answer` es válido durante la llamada; un `hwnd` caduco solo da error.
    let ok = unsafe {
        SendMessageTimeoutW(
            hwnd,
            message,
            wparam,
            lparam,
            SMTO_ABORTIFHUNG,
            ANSWER_TIMEOUT_MS,
            &mut answer,
        )
    };
    (ok != 0).then_some(answer as isize)
}

/// Envía un comando e interpreta su respuesta.
pub fn command(hwnd: HWND, command: usize, lparam: isize) -> Result<(), ProbeError> {
    match send(hwnd, command_message(), command, lparam) {
        Some(COMMAND_OK) => Ok(()),
        Some(COMMAND_FAILED) => Err(ProbeError::Failed(
            "la aplicación no pudo atender el comando".to_owned(),
        )),
        _ => Err(ProbeError::NoAnswer),
    }
}

/// La aplicación deja aquí su estado antes de responder a `QUERY`.
pub fn publish_report(state_dir: &Path, report: &AppReport) -> io::Result<()> {
    let temporary = state_dir.join(REPORT_TEMPORARY);
    fs::write(&temporary, serde_json::to_string(report)?)?;
    fs::rename(temporary, state_dir.join(REPORT_NAME))
}

/// Área de trabajo y nombre (`szDevice`) de un monitor.
pub fn monitor_info(monitor: HMONITOR) -> Option<(Rect, String)> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    // SAFETY: MONITORINFOEXW empieza por MONITORINFO y `cbSize` declara el tamaño real.
    let ok = unsafe { GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) };
    let device = &info.szDevice;
    let length = device.iter().position(|unit| *unit == 0);
    let name = String::from_utf16_lossy(&device[..length.unwrap_or(device.len())]);
    (ok != 0).then(|| (from_win32(info.monitorInfo.rcWork), name))
}

pub fn from_win32(rect: RECT) -> Rect {
    Rect {
        left: rect.left,
        top: rect.top,
        right: rect.right,
        bottom: rect.bottom,
    }
}

/// Pide `QUERY`, lee `probe.json` y mide desde fuera la ventana y su proceso.
pub fn collect_report(hwnd: HWND, state_dir: &Path) -> Result<ProbeReport, ProbeError> {
    command(hwnd, QUERY, 0)?;
    let app = read_report(state_dir)
        .map_err(|error| ProbeError::Failed(format!("{REPORT_NAME}: {error}")))?;

    let mut bounds = RECT::default();
    let mut pid = 0;
    // SAFETY: solo consultas; los punteros son locales y un `hwnd` caduco solo da error.
    let (found, visible, style, dpi, monitor) = unsafe {
        GetWindowThreadProcessId(hwnd, &mut pid);
        (
            GetWindowRect(hwnd, &mut bounds) != 0,
            IsWindowVisible(hwnd) != 0,
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32,
            GetDpiForWindow(hwnd),
            MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
        )
    };
    if !found || pid == 0 {
        return Err(ProbeError::NoAnswer);
    }
    let rect = from_win32(bounds);
    let (work, monitor) = monitor_info(monitor).ok_or_else(|| last_error("GetMonitorInfoW"))?;
    let margin = scale(MARGIN_PX, dpi);
    let edge = if rect.left == work.left + margin {
        "left"
    } else if rect.right == work.right - margin {
        "right"
    } else {
        "none"
    };
    let (private_ws_bytes, cpu_ms) = measure_process(pid)?;
    Ok(ProbeReport {
        pid,
        rect,
        visible,
        topmost: style & WS_EX_TOPMOST != 0,
        noactivate: style & WS_EX_NOACTIVATE != 0,
        dpi,
        work,
        monitor,
        edge: edge.to_owned(),
        inside_work: rect.left >= work.left
            && rect.top >= work.top
            && rect.right <= work.right
            && rect.bottom <= work.bottom,
        private_ws_bytes,
        cpu_ms,
        cpu_delta_ms: 0,
        app,
    })
}

fn read_report(state_dir: &Path) -> io::Result<AppReport> {
    let file = File::open(state_dir.join(REPORT_NAME))?;
    Ok(serde_json::from_reader(io::BufReader::new(file))?)
}

fn last_error(call: &str) -> ProbeError {
    ProbeError::Failed(format!("{call}: {}", io::Error::last_os_error()))
}

/// Conjunto de trabajo privado en bytes y CPU consumida en milisegundos.
fn measure_process(pid: u32) -> Result<(u64, u64), ProbeError> {
    // SAFETY: se comprueba el resultado y se cierra más abajo.
    let process =
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid) };
    if process.is_null() {
        return Err(last_error("OpenProcess"));
    }
    let mut memory = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        ..Default::default()
    };
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: EX2 amplía PROCESS_MEMORY_COUNTERS y `cb` declara su tamaño; todo es local.
    let result = unsafe {
        if K32GetProcessMemoryInfo(process, (&raw mut memory).cast(), memory.cb) == 0 {
            Err(last_error("K32GetProcessMemoryInfo"))
        } else if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) == 0 {
            Err(last_error("GetProcessTimes"))
        } else {
            Ok(())
        }
    };
    // SAFETY: el manejador es nuestro.
    unsafe { CloseHandle(process) };
    result?;
    // FILETIME cuenta en unidades de 100 ns.
    let units =
        |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    let cpu_ms = (units(kernel) + units(user)) / 10_000;
    Ok((memory.PrivateWorkingSetSize as u64, cpu_ms))
}
