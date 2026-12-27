//! Icono de bandeja y opciones de los menús.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_USER, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETVERSION, NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, DestroyIcon, HICON, ICONINFO, SM_CXSMICON, WM_APP,
};

use crate::render::{Surface, fill_rounded};

/// Mensaje con el que la bandeja avisa a la ventana.
pub const WM_APP_TRAY: u32 = WM_APP + 2;

pub const MENU_HIDE: u32 = 1;
pub const MENU_QUIT: u32 = 2;
pub const MENU_SHOW: u32 = 3;
/// Va delante de las demás opciones cuando hay una versión nueva.
pub const MENU_UPDATE: u32 = 4;
pub const BUBBLE_MENU: [(u32, &str); 2] = [(MENU_HIDE, "Segundo plano"), (MENU_QUIT, "Salir")];
pub const TRAY_MENU: [(u32, &str); 2] = [(MENU_SHOW, "Mostrar burbuja"), (MENU_QUIT, "Salir")];

const ICON_ID: u32 = 1;
const ICON_RING_PX: f32 = 2.0;

pub struct Tray {
    hwnd: HWND,
    icon: HICON,
    adds: u32,
    present: bool,
}

impl Tray {
    /// Dibuja el icono y lo añade. Si Windows lo rechaza, `is_present` queda en falso.
    pub fn new(hwnd: HWND, dpi: u32) -> Tray {
        let mut tray = Tray {
            hwnd,
            icon: create_icon(dpi),
            adds: 0,
            present: false,
        };
        tray.add();
        tray
    }

    /// El Explorador se reinició: quita lo que quedara y vuelve a añadir.
    pub fn restore(&mut self) {
        self.notify(NIM_DELETE, &self.data());
        self.add();
    }

    /// Texto emergente; Windows admite 127 caracteres.
    pub fn set_tip(&self, text: &str) {
        let mut data = self.data();
        data.uFlags = NIF_TIP | NIF_SHOWTIP;
        data.szTip = fixed(text);
        self.notify(NIM_MODIFY, &data);
    }

    /// Notificación de Windows. El clic llega como `NIN_BALLOONUSERCLICK`.
    pub fn announce(&self, title: &str, text: &str) {
        let mut data = self.data();
        data.uFlags = NIF_INFO;
        data.szInfoTitle = fixed(title);
        data.szInfo = fixed(text);
        data.dwInfoFlags = NIIF_USER;
        data.hBalloonIcon = self.icon;
        self.notify(NIM_MODIFY, &data);
    }

    pub fn is_present(&self) -> bool {
        self.present
    }

    /// Veces que se añadió con éxito.
    pub fn adds(&self) -> u32 {
        self.adds
    }

    fn add(&mut self) {
        let mut data = self.data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = WM_APP_TRAY;
        data.hIcon = self.icon;
        self.present = self.notify(NIM_ADD, &data);
        if self.present {
            self.adds += 1;
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            self.notify(NIM_SETVERSION, &data);
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: ICON_ID,
            ..Default::default()
        }
    }

    fn notify(&self, message: NOTIFY_ICON_MESSAGE, data: &NOTIFYICONDATAW) -> bool {
        // SAFETY: `data` es válido durante la llamada y declara su tamaño.
        unsafe { Shell_NotifyIconW(message, data) != 0 }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.notify(NIM_DELETE, &self.data());
        // SAFETY: el icono es nuestro y la bandeja ya no lo usa; nulo es inocuo.
        unsafe { DestroyIcon(self.icon) };
    }
}

/// UTF-16 recortado al hueco; el último elemento queda siempre como NUL.
fn fixed<const N: usize>(text: &str) -> [u16; N] {
    let mut units = [0; N];
    for (slot, unit) in units.iter_mut().zip(text.encode_utf16().take(N - 1)) {
        *slot = unit;
    }
    units
}

/// El mismo aro sobre el mismo relleno que la burbuja. Nulo si Windows no puede crearlo.
fn create_icon(dpi: u32) -> HICON {
    // SAFETY: consulta sin punteros.
    let side = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
    let Some(mut surface) = Surface::new(side, side) else {
        return std::ptr::null_mut();
    };
    let pixels = surface.pixels();
    fill_rounded(pixels, side, side, side as f32 / 2.0, ICON_RING_PX);
    // Máscara monocroma a cero: manda el alfa. Cada fila ocupa un múltiplo de 16 bits.
    let mask = vec![0u16; (side as usize).div_ceil(16) * side as usize];
    // SAFETY: ambos búferes cubren side × side; CreateIconIndirect copia los mapas de bits.
    unsafe {
        let color = CreateBitmap(side, side, 1, 32, pixels.as_ptr().cast());
        let mask = CreateBitmap(side, side, 1, 1, mask.as_ptr().cast());
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: 1,
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        });
        DeleteObject(color);
        DeleteObject(mask);
        icon
    }
}
