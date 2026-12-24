//! Icono de bandeja y menús emergentes.

use std::ptr::null;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows_sys::Win32::UI::HiDpi::GetSystemMetricsForDpi;
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, HICON, ICONINFO,
    MF_STRING, PostMessageW, SM_CXSMICON, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_APP, WM_NULL,
};

use crate::geometry::Point;
use crate::ipc::wide;
use crate::render::{Surface, fill_rounded};

/// Mensaje con el que la bandeja avisa a la ventana.
pub const WM_APP_TRAY: u32 = WM_APP + 2;

pub const MENU_HIDE: u32 = 1;
pub const MENU_QUIT: u32 = 2;
pub const MENU_SHOW: u32 = 3;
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
        // El último elemento queda siempre como NUL.
        let units = text.encode_utf16().take(data.szTip.len() - 1);
        let mut tip = [0; 128];
        for (slot, unit) in tip.iter_mut().zip(units) {
            *slot = unit;
        }
        data.szTip = tip;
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

/// Menú emergente; devuelve la opción elegida o `None`.
pub fn show_menu(hwnd: HWND, items: &[(u32, &str)], at: Point) -> Option<u32> {
    let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
    // SAFETY: los textos viven durante AppendMenuW, que los copia; el menú se destruye aquí.
    // Sin SetForegroundWindow ni WM_NULL el menú no se cerraría al hacer clic fuera.
    let chosen = unsafe {
        let menu = CreatePopupMenu();
        for (id, text) in items {
            AppendMenuW(menu, MF_STRING, *id as usize, wide(text).as_ptr());
        }
        SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(menu, flags, at.x, at.y, 0, hwnd, null());
        PostMessageW(hwnd, WM_NULL, 0, 0);
        DestroyMenu(menu);
        chosen
    };
    u32::try_from(chosen).ok().filter(|id| *id != 0)
}
