//! Ventana de la burbuja. Windows reentra en `wndproc`: el estado vive en `Cell` y `RefCell`,
//! y ningún préstamo sigue abierto durante una llamada que pueda reentrar.

use std::cell::{Cell, RefCell};
use std::io;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
    MonitorFromPoint,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::calendar::{WindowsLocal, now_ms, timezone_key};
use crate::drag::Drag;
use crate::geometry::{BUBBLE_PX, Edge, MARGIN_PX, Point, place, scale, snap};
use crate::ipc;
use crate::render::{BubbleText, Fonts, OPACITY_FULL, Surface, bubble_text, draw_bubble, present};
use crate::scan::DataStatus;
use crate::state::{self, Position};
use crate::worker::{Summary, Worker, WorkerConfig, WorkerMsg};

const WM_APP_SUMMARY: u32 = WM_APP + 1;
const WM_APP_QUIT: u32 = WM_APP + 3;

const REFRESH_MIN_MS: u64 = 1_000;
const RESCAN_MS: u64 = 60_000;
const SAVE_MS: u64 = 30_000;
/// Lo que espera un segundo lanzamiento a que la primera instancia cree su ventana.
const FIND_WINDOW: Duration = Duration::from_secs(5);

pub struct Options {
    pub root: PathBuf,
    pub state_dir: PathBuf,
    pub dim_after_ms: i64,
}

struct App {
    hwnd: Cell<HWND>,
    state_dir: PathBuf,
    worker: RefCell<Option<Worker>>,
    summary: Cell<Option<Summary>>,
    position: RefCell<Position>,
    fonts: RefCell<Option<Fonts>>,
    surface: RefCell<Option<Surface>>,
    dpi: Cell<u32>,
    origin: Cell<Point>,
    /// Lo último dibujado: evita redibujar.
    drawn: RefCell<Option<(BubbleText, u8)>>,
    snapshots: Cell<u64>,
    drag: Cell<Drag>,
}

/// Reserva de la instancia; se suelta al final de `run`.
struct InstanceLock(HANDLE);

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // SAFETY: el mutex es nuestro.
        unsafe { CloseHandle(self.0) };
    }
}

/// Vuelve al salir la aplicación, o al instante si ya había otra instancia.
pub fn run(options: Options) -> Result<(), String> {
    // SAFETY: primera llamada relacionada con ventanas; si falla, Windows escala por su cuenta.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let id = ipc::instance_id(&options.state_dir);
    let Some(_lock) = lock_instance(&id)? else {
        show_existing(&id);
        return Ok(());
    };
    std::fs::create_dir_all(&options.state_dir)
        .map_err(|error| format!("{}: {error}", options.state_dir.display()))?;
    let saved = state::load(&options.state_dir);
    let position = saved.as_ref().and_then(|state| state.position.clone());
    let app = Box::new(App {
        hwnd: Cell::new(null_mut()),
        state_dir: options.state_dir.clone(),
        worker: RefCell::default(),
        summary: Cell::default(),
        position: RefCell::new(position.unwrap_or_else(|| Position {
            edge: Edge::Right,
            vertical: 0.4,
            monitor: String::new(), // ninguno se llama así: vale el primario
        })),
        fonts: RefCell::default(),
        surface: RefCell::default(),
        dpi: Cell::default(),
        origin: Cell::default(),
        drawn: RefCell::default(),
        snapshots: Cell::default(),
        drag: Cell::default(),
    });
    let hwnd = create_window(&id, &app)?;
    app.relocate();
    app.show();

    let target = hwnd as isize; // HWND no es `Send`; el hilo solo conoce esta función
    let config = WorkerConfig {
        root: options.root,
        state_dir: options.state_dir,
        dim_after_ms: options.dim_after_ms,
        refresh_min_ms: REFRESH_MIN_MS,
        rescan_ms: RESCAN_MS,
        save_ms: SAVE_MS,
        timezone_key: timezone_key(),
        offset: Box::new(WindowsLocal),
        clock: Box::new(now_ms),
    };
    let notify = move || {
        // SAFETY: publicar en una ventana ya destruida solo devuelve error.
        unsafe { PostMessageW(target as HWND, WM_APP_SUMMARY, 0, 0) };
    };
    let worker = Worker::start(config, saved, Box::new(notify));
    app.worker
        .replace(Some(worker.map_err(|error| error.to_string())?));

    let outcome = message_loop();
    app.stop_worker();
    outcome
}

/// `None` si otra instancia ya la tiene.
fn lock_instance(id: &str) -> Result<Option<InstanceLock>, String> {
    let name = ipc::mutex_name(id);
    // SAFETY: `name` termina en NUL; el error se lee justo después de crear.
    let (mutex, error) = unsafe { (CreateMutexW(null(), 0, name.as_ptr()), GetLastError()) };
    if mutex.is_null() {
        return Err(format!("CreateMutexW: error {error}"));
    }
    let lock = InstanceLock(mutex);
    Ok((error != ERROR_ALREADY_EXISTS).then_some(lock))
}

fn show_existing(id: &str) {
    let start = Instant::now();
    while start.elapsed() < FIND_WINDOW {
        if let Some(hwnd) = ipc::find_window(id) {
            ipc::send(hwnd, ipc::command_message(), ipc::SHOW, 0);
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn create_window(id: &str, app: &App) -> Result<HWND, String> {
    let class = ipc::window_class(id);
    let title = ipc::wide("Burbuja de Tokens");
    // SAFETY: las cadenas terminan en NUL; `app` vive en un Box hasta después del bucle.
    let hwnd = unsafe {
        let instance = GetModuleHandleW(null());
        let definition = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassExW(&definition) == 0 {
            return Err(format!("RegisterClassExW: {}", io::Error::last_os_error()));
        }
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            std::ptr::from_ref(app).cast(),
        )
    };
    if hwnd.is_null() {
        return Err(format!("CreateWindowExW: {}", io::Error::last_os_error()));
    }
    Ok(hwnd)
}

fn message_loop() -> Result<(), String> {
    let mut message = MSG::default();
    loop {
        // SAFETY: `message` es local.
        match unsafe { GetMessageW(&mut message, null_mut(), 0, 0) } {
            0 => return Ok(()),
            -1 => return Err(format!("GetMessageW: {}", io::Error::last_os_error())),
            // SAFETY: el mensaje lo acaba de rellenar GetMessageW.
            _ => unsafe {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            },
        }
    }
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // SAFETY: en WM_NCCREATE, `lparam` apunta a un CREATESTRUCTW con nuestro `*const App`.
        unsafe {
            let app = (*(lparam as *const CREATESTRUCTW)).lpCreateParams as *const App;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, app as isize);
            (*app).hwnd.set(hwnd);
        }
    }
    // SAFETY: es nulo o el puntero guardado arriba, vivo mientras exista la ventana.
    let app = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const App).as_ref() };
    app.and_then(|app| app.handle(message, wparam, lparam))
        // SAFETY: se delega con los mismos argumentos.
        .unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, message, wparam, lparam) })
}

impl App {
    /// `None` deja el mensaje al tratamiento normal de Windows.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            WM_APP_SUMMARY => self.take_summary(),
            WM_APP_QUIT => self.quit(),
            WM_CLOSE => {} // Alt+F4 y cierres externos no la cierran
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as LRESULT),
            WM_LBUTTONDOWN => self.press(),
            WM_MOUSEMOVE => self.mouse_move(),
            WM_LBUTTONUP => self.release(),
            // Captura robada a mitad de arrastre; tras soltar normalmente ya no queda nada.
            WM_CAPTURECHANGED => self.end_drag(),
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                // A mitad de arrastre se atiende al soltar.
                if !self.drag.get().is_moving() {
                    self.relocate();
                }
            }
            WM_ENDSESSION if wparam != 0 => self.stop_worker(),
            // SAFETY: solo pide el fin del bucle de este hilo.
            WM_DESTROY => unsafe { PostQuitMessage(0) },
            _ if message == ipc::command_message() => return Some(self.command(wparam, lparam)),
            _ => return None,
        }
        Some(0)
    }

    fn command(&self, command: WPARAM, data: LPARAM) -> LRESULT {
        match command {
            ipc::QUERY => {
                if ipc::publish_report(&self.state_dir, &self.report()).is_err() {
                    return ipc::COMMAND_FAILED;
                }
            }
            ipc::SHOW => self.show(),
            ipc::HIDE => self.hide(),
            // Se responde antes de destruir la ventana.
            // SAFETY: `hwnd` es nuestra ventana.
            ipc::QUIT => unsafe {
                PostMessageW(self.hwnd.get(), WM_APP_QUIT, 0, 0);
            },
            ipc::DRAG => self.drag_to(ipc::unpack_point(data)),
            _ => return 0,
        }
        ipc::COMMAND_OK
    }

    fn report(&self) -> ipc::AppReport {
        let summary = self.summary.get();
        let status = match summary.map(|summary| summary.status) {
            None | Some(DataStatus::Loading) => "loading",
            Some(DataStatus::Ok) => "ok",
            Some(DataStatus::NoData) => "no_data",
        };
        let drawn = self.drawn.borrow().clone();
        let (text, opacity) = drawn.unwrap_or_else(|| (bubble_text(None), OPACITY_FULL));
        ipc::AppReport {
            status: status.to_owned(),
            today_text: text.main,
            week_text: text.small,
            opacity,
            snapshots: self.snapshots.get(),
            scan_ms: summary.map_or(0, |summary| summary.scan_ms),
            ..Default::default()
        }
    }

    fn take_summary(&self) {
        let latest = self.worker.borrow().as_ref().and_then(Worker::latest);
        if latest.is_some() {
            self.summary.set(latest);
            self.snapshots.set(self.snapshots.get() + 1);
            self.redraw(false);
        }
    }

    fn show(&self) {
        // SAFETY: `hwnd` es nuestra ventana; no se activa.
        unsafe { ShowWindow(self.hwnd.get(), SW_SHOWNOACTIVATE) };
    }

    fn hide(&self) {
        // SAFETY: `hwnd` es nuestra ventana.
        unsafe { ShowWindow(self.hwnd.get(), SW_HIDE) };
    }

    fn quit(&self) {
        // SAFETY: `hwnd` es nuestra ventana y estamos en su hilo.
        unsafe { DestroyWindow(self.hwnd.get()) };
    }

    fn press(&self) {
        let mut drag = self.drag.get();
        drag.press(cursor_position(), self.origin.get());
        self.drag.set(drag);
        // SAFETY: `hwnd` es nuestra ventana.
        unsafe { SetCapture(self.hwnd.get()) };
    }

    fn mouse_move(&self) {
        self.drag_cursor(cursor_position());
    }

    fn release(&self) {
        // Antes de soltar la captura: ReleaseCapture envía WM_CAPTURECHANGED.
        let moved = self.let_go();
        // SAFETY: sin argumentos; sin captura no hace nada.
        unsafe { ReleaseCapture() };
        if moved {
            self.finish_drag();
        }
    }

    /// Suelta el arrastre. `true` si de verdad se estaba moviendo.
    fn let_go(&self) -> bool {
        let mut drag = self.drag.get();
        let moved = drag.release();
        self.drag.set(drag);
        moved
    }

    fn end_drag(&self) {
        if self.let_go() {
            self.finish_drag();
        }
    }

    /// Mueve la ventana si el cursor ya superó el umbral.
    fn drag_cursor(&self, cursor: Point) {
        // SAFETY: consultas sin punteros.
        let threshold = unsafe {
            Point {
                x: GetSystemMetrics(SM_CXDRAG),
                y: GetSystemMetrics(SM_CYDRAG),
            }
        };
        let mut drag = self.drag.get();
        let corner = drag.moved(cursor, threshold);
        self.drag.set(drag);
        if let Some(corner) = corner {
            self.origin.set(corner);
            let flags = SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER;
            // SAFETY: `hwnd` es nuestra ventana.
            unsafe { SetWindowPos(self.hwnd.get(), null_mut(), corner.x, corner.y, 0, 0, flags) };
        }
    }

    /// El comando `DRAG`: el mismo recorrido que el ratón, hasta dejar la esquina en `to`.
    fn drag_to(&self, to: (i32, i32)) {
        let (corner, center) = (self.origin.get(), self.center());
        let mut drag = self.drag.get();
        drag.press(center, corner);
        self.drag.set(drag);
        self.drag_cursor(Point {
            x: center.x + to.0 - corner.x,
            y: center.y + to.1 - corner.y,
        });
        self.end_drag();
    }

    fn center(&self) -> Point {
        let half = scale(BUBBLE_PX, self.dpi.get()) / 2;
        let corner = self.origin.get();
        Point {
            x: corner.x + half,
            y: corner.y + half,
        }
    }

    /// Pega al borde más cercano del monitor donde se soltó, y lo recuerda.
    fn finish_drag(&self) {
        let Point { x, y } = self.center();
        // SAFETY: sin punteros.
        let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
        if let Some((work, name)) = ipc::monitor_info(monitor) {
            let dpi = monitor_dpi(monitor);
            let (size, margin) = (scale(BUBBLE_PX, dpi), scale(MARGIN_PX, dpi));
            let (edge, vertical, _) = snap(self.origin.get(), size, margin, work);
            let position = Position {
                edge,
                vertical,
                monitor: name,
            };
            self.position.replace(position.clone());
            if let Some(worker) = self.worker.borrow().as_ref() {
                worker.send(WorkerMsg::Position(position));
            }
        }
        self.relocate();
    }

    /// Guarda y termina el hilo de datos. Repetible.
    fn stop_worker(&self) {
        let worker = self.worker.take();
        drop(worker);
    }

    /// Coloca la burbuja según la posición guardada, en el monitor que toque.
    fn relocate(&self) {
        let position = self.position.borrow().clone();
        let monitor = find_monitor(&position.monitor);
        let Some((work, _)) = ipc::monitor_info(monitor) else {
            return;
        };
        let dpi = monitor_dpi(monitor);
        self.dpi.set(dpi);
        let (size, margin) = (scale(BUBBLE_PX, dpi), scale(MARGIN_PX, dpi));
        let origin = place(position.edge, position.vertical, size, margin, work);
        self.origin.set(origin);
        self.redraw(true);
    }

    /// Dibuja y presenta si cambió el texto o la opacidad, o siempre con `force`.
    fn redraw(&self, force: bool) {
        let summary = self.summary.get();
        let next = (bubble_text(summary.as_ref()), OPACITY_FULL);
        if !force && self.drawn.borrow().as_ref() == Some(&next) {
            return;
        }
        let dpi = self.dpi.get();
        let size = scale(BUBBLE_PX, dpi);
        // Fuera de sus celdas mientras se usan: `present` puede reentrar.
        let fonts = self.fonts.take().filter(|fonts| fonts.dpi == dpi);
        let surface = self.surface.take();
        let surface = surface.filter(|surface| surface.width() == size);
        let (Some(fonts), Some(mut surface)) = (
            fonts.or_else(|| Fonts::new(dpi)),
            surface.or_else(|| Surface::new(size, size)),
        ) else {
            return;
        };
        draw_bubble(&mut surface, &fonts, &next.0);
        let shown = present(self.hwnd.get(), &surface, self.origin.get(), next.1);
        self.fonts.replace(Some(fonts));
        self.surface.replace(Some(surface));
        self.drawn.replace(shown.then_some(next));
    }
}

/// El monitor con ese nombre o, si ya no existe, el primario.
fn find_monitor(name: &str) -> HMONITOR {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    // SAFETY: `collect_monitor` solo usa el puntero durante esta llamada.
    unsafe {
        EnumDisplayMonitors(
            null_mut(),
            null(),
            Some(collect_monitor),
            (&raw mut monitors) as LPARAM,
        );
    }
    let mut monitors = monitors.into_iter();
    let found = monitors
        .find(|monitor| ipc::monitor_info(*monitor).is_some_and(|(_, device)| device == name));
    // SAFETY: sin punteros; el origen siempre pertenece al primario.
    found.unwrap_or_else(|| unsafe {
        MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
    })
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _dc: HDC,
    _area: *mut RECT,
    list: LPARAM,
) -> i32 {
    // SAFETY: `list` es el Vec que `find_monitor` mantiene vivo durante la enumeración.
    unsafe { (*(list as *mut Vec<HMONITOR>)).push(monitor) };
    1
}

fn cursor_position() -> Point {
    let mut cursor = POINT::default();
    // SAFETY: `cursor` es local.
    unsafe { GetCursorPos(&mut cursor) };
    Point {
        x: cursor.x,
        y: cursor.y,
    }
}

fn monitor_dpi(monitor: HMONITOR) -> u32 {
    let (mut x, mut y) = (96, 96);
    // SAFETY: ambos punteros son locales; si falla quedan los 96 iniciales.
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) };
    x
}
