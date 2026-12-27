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
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Shell::{NIN_BALLOONUSERCLICK, NIN_SELECT, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::calendar::{WindowsLocal, now_ms, timezone_key};
use crate::drag::Drag;
use crate::follow::Follow;
use crate::geometry::{
    BUBBLE_PX, Edge, MARGIN_PX, PANEL_GAP_PX, Point, Rect, menu_origin, panel_origin, place, scale,
    snap,
};
use crate::ipc;
use crate::limits::{Limits, LimitsWatch};
use crate::menu::show_menu;
use crate::panel::Panel;
use crate::render::{
    BubbleText, Fonts, OPACITY_DIMMED, OPACITY_FULL, Surface, bubble_text, center_text, draw_badge,
    draw_bubble, panel_lines, present,
};
use crate::scan::DataStatus;
use crate::state::{self, Position};
use crate::tray::{
    BUBBLE_MENU, MENU_HIDE, MENU_QUIT, MENU_SHOW, MENU_UPDATE, TRAY_MENU, Tray, WM_APP_TRAY,
};
use crate::update::{News, PAGE, Updater, Version, version_text};
use crate::worker::{Summary, Worker, WorkerConfig, WorkerMsg};

const WM_APP_SUMMARY: u32 = WM_APP + 1;
const WM_APP_QUIT: u32 = WM_APP + 3;
const WM_APP_LIMITS: u32 = WM_APP + 4;
const WM_APP_UPDATE: u32 = WM_APP + 5;
/// Intro o espacio sobre el icono de la bandeja.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;

const TIMER_HOVER: usize = 1;
const HOVER_DELAY_MS: u32 = 300;
const TIMER_FOLLOW: usize = 2;
const FOLLOW_MS: u32 = 1_000;

const REFRESH_MIN_MS: u64 = 1_000;
const RESCAN_MS: u64 = 60_000;
const SAVE_MS: u64 = 30_000;
/// Lo que espera un segundo lanzamiento a que la primera instancia cree su ventana.
const FIND_WINDOW: Duration = Duration::from_secs(5);
/// Lo que espera una versión recién instalada a que se cierre la anterior.
const REPLACE_WAIT: Duration = Duration::from_secs(30);

pub struct Options {
    pub root: PathBuf,
    pub state_dir: PathBuf,
    pub dim_after_ms: i64,
    /// Programa cuya ventana sigue la burbuja.
    pub follow: String,
    /// Empezar oculta si ese programa no está abierto.
    pub hidden: bool,
    /// Dónde preguntar por versiones nuevas; `None` para no hacerlo.
    pub updates: Option<String>,
    /// Acaba de instalarse desde la versión anterior, que aún se está cerrando.
    pub updated: bool,
}

/// Qué hace un clic en la última notificación.
#[derive(Clone, Copy)]
enum NoticeClick {
    Nothing,
    Update,
    OpenPage,
}

/// Texto, límites, opacidad y si lleva el punto de versión nueva.
type Drawn = (BubbleText, Option<Limits>, u8, bool);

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
    drawn: RefCell<Option<Drawn>>,
    limits: RefCell<Option<LimitsWatch>>,
    follow: Follow,
    /// A la espera del programa: sin burbuja, sin icono y sin consultas.
    resting: Cell<bool>,
    snapshots: Cell<u64>,
    drag: Cell<Drag>,
    /// Identificador de la instancia; da nombre a la clase del panel.
    instance: String,
    /// Mensaje registrado con el que el Explorador avisa de que se reinició.
    taskbar_created: u32,
    tray: RefCell<Option<Tray>>,
    panel: RefCell<Option<Panel>>,
    /// El ratón está encima (o lo finge `HOVER_ON`).
    hovering: Cell<bool>,
    updater: Updater,
    /// Última versión anunciada: cada una se anuncia una sola vez.
    announced: Cell<Option<Version>>,
    notice_click: Cell<NoticeClick>,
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
    let wait = if options.updated {
        REPLACE_WAIT
    } else {
        Duration::ZERO
    };
    let Some(_lock) = wait_lock(&id, wait)? else {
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
        limits: RefCell::default(),
        follow: Follow::new(options.follow),
        resting: Cell::new(true),
        snapshots: Cell::default(),
        drag: Cell::default(),
        instance: id.clone(),
        taskbar_created: ipc::registered_message("TaskbarCreated"),
        tray: RefCell::default(),
        panel: RefCell::default(),
        hovering: Cell::default(),
        updater: Updater::new(options.updates, now_ms()),
        announced: Cell::default(),
        notice_click: Cell::new(NoticeClick::Nothing),
    });
    let hwnd = create_window(&id, &app)?;
    app.relocate();
    if app.follow.is_open() || !options.hidden {
        app.show();
    }
    if options.updated {
        let title = format!("Burbuja actualizada a la {}", crate::VERSION);
        app.notice(&title, "Ya tienes la última versión.", NoticeClick::Nothing);
    }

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

    // SAFETY: `hwnd` es nuestra ventana; el temporizador muere con ella.
    unsafe { SetTimer(hwnd, TIMER_FOLLOW, FOLLOW_MS, None) };

    let outcome = message_loop();
    app.stop_worker();
    outcome
}

/// `None` si otra instancia la sigue teniendo después de `wait`.
fn wait_lock(id: &str, wait: Duration) -> Result<Option<InstanceLock>, String> {
    let start = Instant::now();
    loop {
        let lock = lock_instance(id)?;
        if lock.is_some() || start.elapsed() >= wait {
            return Ok(lock);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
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
            WM_APP_LIMITS => {
                self.redraw(false);
                self.update_panel();
            }
            WM_APP_UPDATE => self.take_news(),
            WM_APP_QUIT => self.quit(),
            WM_CLOSE => {} // Alt+F4 y cierres externos no la cierran
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as LRESULT),
            WM_LBUTTONDOWN => self.press(),
            WM_MOUSEMOVE => self.mouse_move(),
            WM_LBUTTONUP => self.release(),
            WM_TIMER if wparam == TIMER_HOVER => {
                self.cancel_hover_timer();
                if self.hovering.get() && self.drag.get() == Drag::Idle {
                    self.show_panel();
                }
            }
            WM_TIMER if wparam == TIMER_FOLLOW => {
                match self.follow.change() {
                    Some(true) => self.show(),
                    Some(false) => self.rest(),
                    None => {}
                }
                if !self.resting.get() {
                    self.updater.tick(now_ms(), self.poster(WM_APP_UPDATE));
                }
            }
            WM_MOUSELEAVE => self.hover_off(),
            WM_RBUTTONUP => {
                self.cancel_hover_timer();
                self.hide_panel();
                self.open_menu(&BUBBLE_MENU, true);
            }
            // Con la versión 4 el suceso va en la palabra baja de `lParam`.
            WM_APP_TRAY => match lparam as u32 & 0xFFFF {
                NIN_SELECT | NIN_KEYSELECT => self.show(),
                NIN_BALLOONUSERCLICK => self.notice_clicked(),
                WM_CONTEXTMENU => self.open_menu(&TRAY_MENU, false),
                _ => {}
            },
            // Captura robada a mitad de arrastre; tras soltar normalmente ya no queda nada.
            WM_CAPTURECHANGED => self.end_drag(),
            WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                // A mitad de arrastre se atiende al soltar.
                if !self.drag.get().is_moving() {
                    self.relocate();
                }
            }
            WM_ENDSESSION if wparam != 0 => self.stop_worker(),
            WM_DESTROY => {
                self.hide_panel();
                drop(self.tray.take());
                // SAFETY: solo pide el fin del bucle de este hilo.
                unsafe { PostQuitMessage(0) };
            }
            _ if message == self.taskbar_created => {
                self.with_tray(Tray::restore);
                self.update_tip();
            }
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
            ipc::HOVER_ON => {
                self.hovering.set(true);
                self.redraw(false);
                self.show_panel();
            }
            ipc::HOVER_OFF => self.hover_off(),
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
        let (text, limits, opacity, _) =
            drawn.unwrap_or_else(|| (bubble_text(None), None, OPACITY_FULL, false));
        let panel = self.panel.borrow();
        let tray = self.tray.borrow();
        ipc::AppReport {
            status: status.to_owned(),
            center_text: center_text(&text, limits),
            today_text: text.main,
            week_text: text.small,
            session_percent: limits.map(|limits| limits.session),
            week_percent: limits.map(|limits| limits.week),
            panel_visible: panel.is_some(),
            panel_lines: panel
                .as_ref()
                .map_or_else(Vec::new, |panel| panel.lines().to_vec()),
            dimmed: opacity == OPACITY_DIMMED,
            opacity,
            tray: tray.as_ref().is_some_and(Tray::is_present),
            tray_adds: tray.as_ref().map_or(0, Tray::adds),
            snapshots: self.snapshots.get(),
            scan_ms: summary.map_or(0, |summary| summary.scan_ms),
        }
    }

    fn take_summary(&self) {
        let latest = self.worker.borrow().as_ref().and_then(Worker::latest);
        if latest.is_some() {
            let previous = self.summary.replace(latest);
            let before = bubble_text(previous.as_ref());
            self.snapshots.set(self.snapshots.get() + 1);
            self.redraw(false);
            if before != bubble_text(latest.as_ref()) {
                self.update_tip();
            }
            self.update_panel();
            if previous.and_then(|s| s.activity_ms) != latest.and_then(|s| s.activity_ms)
                && let Some(limits) = self.limits.borrow().as_ref()
            {
                limits.activity();
            }
        }
    }

    fn update_panel(&self) {
        if self.panel.borrow().is_some() {
            self.show_panel();
        }
    }

    fn latest_limits(&self) -> Option<Limits> {
        self.limits.borrow().as_ref().and_then(LimitsWatch::latest)
    }

    /// La bandeja, fuera de su celda mientras se usa: hablar con el Explorador puede reentrar.
    fn with_tray(&self, action: impl FnOnce(&mut Tray)) {
        if let Some(mut tray) = self.tray.take() {
            action(&mut tray);
            self.tray.replace(Some(tray));
        }
    }

    fn update_tip(&self) {
        let summary = self.summary.get();
        let text = bubble_text(summary.as_ref());
        let tip = match summary.map(|summary| summary.status) {
            Some(DataStatus::Ok) => format!("Burbuja de Tokens: {} hoy", text.main),
            Some(DataStatus::NoData) => format!("Burbuja de Tokens: {}", text.main),
            None | Some(DataStatus::Loading) => format!("Burbuja de Tokens: {}", text.small),
        };
        self.with_tray(|tray| tray.set_tip(&tip));
    }

    /// Junto a la burbuja, como el panel, o en el cursor si se pide desde la bandeja.
    fn open_menu(&self, items: &[(u32, &str)], beside_bubble: bool) {
        let cursor = cursor_position();
        let Point { x, y } = if beside_bubble { self.center() } else { cursor };
        // SAFETY: sin punteros.
        let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
        let Some((work, _)) = ipc::monitor_info(monitor) else {
            return;
        };
        let dpi = monitor_dpi(monitor);
        let edge = self.position.borrow().edge;
        let place = |width, height| {
            if beside_bubble {
                let gap = scale(PANEL_GAP_PX, dpi);
                panel_origin(self.bounds(), edge, width, height, gap, work)
            } else {
                menu_origin(cursor, width, height, work)
            }
        };
        let update = self
            .updater
            .offered()
            .map(|version| format!("Actualizar a {}", version_text(version)));
        let update = update.as_deref().map(|text| (MENU_UPDATE, text));
        let items: Vec<(u32, &str)> = update.into_iter().chain(items.iter().copied()).collect();
        match show_menu(&ipc::menu_class(&self.instance), &items, dpi, place) {
            Some(MENU_UPDATE) => self.updater.install(self.poster(WM_APP_UPDATE)),
            Some(MENU_HIDE) => self.hide(),
            Some(MENU_SHOW) => self.show(),
            Some(MENU_QUIT) => self.quit(),
            _ => {}
        }
    }

    /// Aviso que un hilo puede mandar a esta ventana.
    fn poster(&self, message: u32) -> impl FnOnce() + Send + 'static {
        let target = self.hwnd.get() as isize;
        move || {
            // SAFETY: publicar en una ventana ya destruida solo devuelve error.
            unsafe { PostMessageW(target as HWND, message, 0, 0) };
        }
    }

    fn take_news(&self) {
        match self.updater.news(now_ms()) {
            Some(News::Checked(_)) => self.announce_update(),
            Some(News::Installed) => self.quit(),
            Some(News::InstallFailed) => self.notice(
                "No se pudo actualizar la burbuja",
                "Haz clic aquí para descargarla desde su página.",
                NoticeClick::OpenPage,
            ),
            Some(News::CheckFailed) | None => {}
        }
        self.redraw(false);
        self.update_panel();
    }

    /// Sin icono no hay notificación: queda pendiente hasta que vuelva la burbuja.
    fn announce_update(&self) {
        let offered = self.updater.offered();
        if let Some(version) = offered.filter(|_| !self.resting.get())
            && self.announced.replace(offered) != offered
        {
            let title = format!("Burbuja de Tokens {} disponible", version_text(version));
            let text = "Haz clic aquí para actualizar. Tarda unos segundos.";
            self.notice(&title, text, NoticeClick::Update);
        }
    }

    fn notice(&self, title: &str, text: &str, click: NoticeClick) {
        self.notice_click.set(click);
        self.with_tray(|tray| tray.announce(title, text));
    }

    fn notice_clicked(&self) {
        match self.notice_click.replace(NoticeClick::Nothing) {
            NoticeClick::Nothing => {}
            NoticeClick::Update => self.updater.install(self.poster(WM_APP_UPDATE)),
            NoticeClick::OpenPage => {
                let (verb, page) = (ipc::wide("open"), ipc::wide(PAGE));
                let hwnd = self.hwnd.get();
                // SAFETY: ambas cadenas terminan en NUL y viven durante la llamada.
                unsafe {
                    ShellExecuteW(hwnd, verb.as_ptr(), page.as_ptr(), null(), null(), SW_SHOW)
                };
            }
        }
    }

    /// Muestra el panel o lo pone al día. Mientras se lee no hay nada que enseñar.
    fn show_panel(&self) {
        let Some(summary) = self.summary.get() else {
            return;
        };
        let mut lines = panel_lines(&summary, self.latest_limits(), &WindowsLocal);
        if let (Some(last), Some(version)) = (lines.last_mut(), self.updater.offered()) {
            *last = format!("Versión {} lista: clic derecho", version_text(version));
        }
        let current = self.panel.borrow().as_ref().map(|p| p.lines().to_vec());
        if lines.is_empty() || current.as_ref() == Some(&lines) {
            return;
        }
        let Point { x, y } = self.center();
        // SAFETY: sin punteros.
        let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
        let Some((work, _)) = ipc::monitor_info(monitor) else {
            return;
        };
        let (dpi, bubble) = (self.dpi.get(), self.bounds());
        let edge = self.position.borrow().edge;
        let class = ipc::panel_class(&self.instance);
        let panel = Panel::show(&class, lines, bubble, edge, work, dpi);
        // El anterior se destruye después de enseñar el nuevo, y ya fuera de la celda.
        let previous = self.panel.replace(panel);
        drop(previous);
    }

    fn hide_panel(&self) {
        let panel = self.panel.take();
        drop(panel);
    }

    fn hover_off(&self) {
        self.cancel_hover_timer();
        self.hovering.set(false);
        self.hide_panel();
        self.redraw(false);
    }

    fn cancel_hover_timer(&self) {
        // SAFETY: `hwnd` es nuestra ventana; si no hay temporizador no pasa nada.
        unsafe { KillTimer(self.hwnd.get(), TIMER_HOVER) };
    }

    /// Atenuada si no hay actividad, salvo con el ratón encima.
    fn opacity(&self) -> u8 {
        let idle = self.summary.get().is_some_and(|summary| summary.idle);
        if idle && !self.hovering.get() {
            OPACITY_DIMMED
        } else {
            OPACITY_FULL
        }
    }

    fn show(&self) {
        if self.resting.replace(false) {
            let tray = Tray::new(self.hwnd.get(), self.dpi.get());
            self.tray.replace(Some(tray));
            self.update_tip();
            self.start_limits();
            self.announce_update();
        }
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: `hwnd` es nuestra ventana; no se activa.
        unsafe {
            ShowWindow(self.hwnd.get(), SW_SHOWNOACTIVATE);
            SetWindowPos(self.hwnd.get(), HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
    }

    fn hide(&self) {
        self.hover_off();
        // SAFETY: `hwnd` es nuestra ventana.
        unsafe { ShowWindow(self.hwnd.get(), SW_HIDE) };
    }

    /// No deja nada a la vista, tampoco el icono, hasta que se vuelva a mostrar.
    fn rest(&self) {
        self.resting.set(true);
        self.hide();
        let tray = self.tray.take();
        drop(tray);
        let limits = self.limits.take();
        drop(limits);
        self.redraw(false); // al volver, «—» hasta la primera respuesta
    }

    fn start_limits(&self) {
        let target = self.hwnd.get() as isize;
        let notify = move || {
            // SAFETY: publicar en una ventana ya destruida solo devuelve error.
            unsafe { PostMessageW(target as HWND, WM_APP_LIMITS, 0, 0) };
        };
        // Sin los límites la burbuja sigue siendo útil: se quedan las guías vacías.
        self.limits
            .replace(LimitsWatch::start(self.state_dir.clone(), Box::new(notify)).ok());
    }

    fn quit(&self) {
        // SAFETY: `hwnd` es nuestra ventana y estamos en su hilo.
        unsafe { DestroyWindow(self.hwnd.get()) };
    }

    fn press(&self) {
        self.grab(cursor_position());
        // SAFETY: `hwnd` es nuestra ventana.
        unsafe { SetCapture(self.hwnd.get()) };
    }

    /// Empieza un posible arrastre; el panel estorbaría.
    fn grab(&self, cursor: Point) {
        self.cancel_hover_timer();
        self.hide_panel();
        let mut drag = self.drag.get();
        drag.press(cursor, self.origin.get());
        self.drag.set(drag);
    }

    fn mouse_move(&self) {
        if self.drag.get() != Drag::Idle {
            self.drag_cursor(cursor_position());
        } else if !self.hovering.replace(true) {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: self.hwnd.get(),
                dwHoverTime: 0,
            };
            // SAFETY: `track` es local y `hwnd` es nuestra ventana.
            unsafe {
                TrackMouseEvent(&mut track);
                SetTimer(self.hwnd.get(), TIMER_HOVER, HOVER_DELAY_MS, None);
            }
            self.redraw(false);
        }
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
        self.grab(center);
        self.drag_cursor(Point {
            x: center.x + to.0 - corner.x,
            y: center.y + to.1 - corner.y,
        });
        self.end_drag();
    }

    fn bounds(&self) -> Rect {
        let (corner, size) = (self.origin.get(), scale(BUBBLE_PX, self.dpi.get()));
        Rect {
            left: corner.x,
            top: corner.y,
            right: corner.x + size,
            bottom: corner.y + size,
        }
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
        let limits = self.limits.take();
        drop(limits);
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
        let next = (
            bubble_text(summary.as_ref()),
            self.latest_limits(),
            self.opacity(),
            self.updater.offered().is_some(),
        );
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
        let center = center_text(&next.0, next.1);
        draw_bubble(&mut surface, &fonts, &center, next.1);
        if next.3 {
            draw_badge(&mut surface, dpi);
        }
        let shown = present(self.hwnd.get(), &surface, self.origin.get(), next.2);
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
