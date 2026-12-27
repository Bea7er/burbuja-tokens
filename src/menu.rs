//! Menú emergente con el estilo del panel. Existe solo mientras está abierto.

use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_DOWN, VK_ESCAPE,
    VK_RETURN, VK_SPACE, VK_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::geometry::{Point, menu_row, menu_size};
use crate::render::{Fonts, OPACITY_FULL, Surface, draw_menu, present};

struct Menu<'a> {
    hwnd: Cell<HWND>,
    items: &'a [(u32, &'a str)],
    origin: Point,
    fonts: Fonts,
    surface: RefCell<Surface>,
    selected: Cell<Option<usize>>,
    /// `Some` cuando ya se cerró, con la opción elegida si la hubo.
    outcome: Cell<Option<Option<u32>>>,
}

/// Abre el menú donde diga `place` según su tamaño y espera. `None` si se cierra sin elegir.
pub fn show_menu(
    class: &[u16],
    items: &[(u32, &str)],
    dpi: u32,
    place: impl FnOnce(i32, i32) -> Point,
) -> Option<u32> {
    let (width, height) = menu_size(items.len(), dpi);
    let menu = Menu {
        hwnd: Cell::new(null_mut()),
        items,
        origin: place(width, height),
        fonts: Fonts::new(dpi)?,
        surface: RefCell::new(Surface::new(width, height)?),
        selected: Cell::default(),
        outcome: Cell::default(),
    };
    let hwnd = create(class)?;
    menu.hwnd.set(hwnd);
    // SAFETY: consulta sin punteros.
    let previous = unsafe { GetForegroundWindow() };
    // SAFETY: la ventana es nuestra y `menu` vive hasta después de destruirla. Activarla y
    // capturar el ratón permite cerrarla al hacer clic en cualquier otro sitio.
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &raw const menu as isize);
        menu.redraw();
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetCapture(hwnd);
    }
    menu.wait();
    // SAFETY: la ventana es nuestra; sin el puntero ya no volverá a mirar `menu`. El foco vuelve
    // a quien lo tenía, salvo que el clic fuera ya se lo haya dado a otro.
    unsafe {
        let focused = GetForegroundWindow() == hwnd;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        ReleaseCapture();
        if focused {
            SetForegroundWindow(previous);
        }
        DestroyWindow(hwnd);
    }
    menu.outcome.get().flatten()
}

fn create(class: &[u16]) -> Option<HWND> {
    // SAFETY: `class` termina en NUL. Registrarla otra vez solo falla, y vale la existente.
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
        RegisterClassExW(&definition);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    (!hwnd.is_null()).then_some(hwnd)
}

unsafe extern "system" fn wndproc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: es nulo o el `Menu` que `show_menu` mantiene vivo mientras el puntero está puesto.
    let menu = unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Menu).as_ref() };
    if menu.is_some_and(|menu| menu.handle(message, wparam, lparam)) {
        return 0;
    }
    // SAFETY: se delega con los mismos argumentos.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

impl Menu<'_> {
    /// Atiende todos los mensajes del hilo hasta que el menú se cierra.
    fn wait(&self) {
        let mut message = MSG::default();
        while self.outcome.get().is_none() {
            // SAFETY: `message` es local y lo rellena GetMessageW. Un WM_QUIT se devuelve a la
            // cola para el bucle principal.
            unsafe {
                match GetMessageW(&mut message, null_mut(), 0, 0) {
                    0 => return PostQuitMessage(message.wParam as i32),
                    -1 => return,
                    _ => DispatchMessageW(&message),
                };
            }
        }
    }

    /// `false` deja el mensaje al tratamiento normal de Windows.
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> bool {
        match message {
            WM_MOUSEMOVE => {
                self.select(self.row_at(lparam));
                self.track_leave();
            }
            WM_MOUSELEAVE => self.select(None),
            WM_LBUTTONDOWN | WM_RBUTTONDOWN if !self.contains(lparam) => self.close(None),
            WM_LBUTTONUP | WM_RBUTTONUP => {
                if let Some(row) = self.row_at(lparam) {
                    self.close(Some(row));
                }
            }
            WM_KEYDOWN => self.key(wparam as u16),
            WM_SYSKEYDOWN | WM_CLOSE | WM_CAPTURECHANGED => self.close(None),
            WM_ACTIVATE if wparam as u32 & 0xFFFF == WA_INACTIVE => self.close(None),
            _ => return false,
        }
        true
    }

    fn key(&self, key: u16) {
        let count = self.items.len();
        let selected = self.selected.get();
        match key {
            VK_ESCAPE => self.close(None),
            VK_RETURN | VK_SPACE if selected.is_some() => self.close(selected),
            VK_DOWN => self.select(Some(selected.map_or(0, |row| (row + 1) % count))),
            VK_UP => self.select(Some(
                selected.unwrap_or(0).checked_sub(1).unwrap_or(count - 1),
            )),
            _ => {}
        }
    }

    /// Los avisos enviados no despiertan a `GetMessageW`: hace falta uno en la cola.
    fn close(&self, row: Option<usize>) {
        if self.outcome.get().is_none() {
            self.outcome.set(Some(row.map(|row| self.items[row].0)));
            // SAFETY: la ventana es nuestra.
            unsafe { PostMessageW(self.hwnd.get(), WM_NULL, 0, 0) };
        }
    }

    fn select(&self, row: Option<usize>) {
        if self.selected.replace(row) != row {
            self.redraw();
        }
    }

    fn redraw(&self) {
        // `present` no envía mensajes al menú que vuelvan a dibujar.
        if let Ok(mut surface) = self.surface.try_borrow_mut() {
            draw_menu(&mut surface, &self.fonts, self.items, self.selected.get());
            present(self.hwnd.get(), &surface, self.origin, OPACITY_FULL);
        }
    }

    fn track_leave(&self) {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: self.hwnd.get(),
            dwHoverTime: 0,
        };
        // SAFETY: `track` es local y la ventana es nuestra.
        unsafe { TrackMouseEvent(&mut track) };
    }

    fn contains(&self, lparam: LPARAM) -> bool {
        let (point, (width, height)) = (
            client_point(lparam),
            menu_size(self.items.len(), self.fonts.dpi),
        );
        (0..width).contains(&point.x) && (0..height).contains(&point.y)
    }

    fn row_at(&self, lparam: LPARAM) -> Option<usize> {
        let point = client_point(lparam);
        (0..self.items.len()).find(|row| {
            let area = menu_row(*row, self.fonts.dpi);
            (area.left..area.right).contains(&point.x) && (area.top..area.bottom).contains(&point.y)
        })
    }
}

/// Con el ratón capturado, las coordenadas pueden ser negativas.
fn client_point(lparam: LPARAM) -> Point {
    Point {
        x: i32::from(lparam as i16),
        y: i32::from((lparam >> 16) as i16),
    }
}
