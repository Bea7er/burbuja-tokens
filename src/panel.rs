//! Panel de detalle: se crea al mostrarse y se destruye al ocultarse. Nunca recibe ratón ni foco.

use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassExW, SW_SHOWNOACTIVATE,
    ShowWindow, WNDCLASSEXW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

use crate::geometry::{
    Edge, PANEL_GAP_PX, PANEL_HEIGHT_PX, PANEL_WIDTH_PX, Rect, panel_origin, scale,
};
use crate::render::{Fonts, OPACITY_FULL, Surface, draw_panel, present};

/// La superficie no se guarda: Windows conserva los píxeles.
pub struct Panel {
    hwnd: HWND,
    lines: Vec<String>,
}

impl Panel {
    /// `class` termina en NUL. `None` si Windows no puede crear o dibujar la ventana.
    pub fn show(
        class: &[u16],
        lines: Vec<String>,
        bubble: Rect,
        edge: Edge,
        work: Rect,
        dpi: u32,
    ) -> Option<Panel> {
        let (width, height) = (scale(PANEL_WIDTH_PX, dpi), scale(PANEL_HEIGHT_PX, dpi));
        let fonts = Fonts::new(dpi)?;
        let mut surface = Surface::new(width, height)?;
        draw_panel(&mut surface, &fonts, &lines);
        let gap = scale(PANEL_GAP_PX, dpi);
        let origin = panel_origin(bubble, edge, width, height, gap, work);
        let hwnd = create(class)?;
        let panel = Panel { hwnd, lines };
        if !present(hwnd, &surface, origin, OPACITY_FULL) {
            return None;
        }
        // SAFETY: la ventana es nuestra; se muestra sin activarla.
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Some(panel)
    }

    pub fn lines(&self) -> &[String] {
        &self.lines
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        // SAFETY: la ventana es nuestra y se destruye en el hilo que la creó.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

fn create(class: &[u16]) -> Option<HWND> {
    // SAFETY: `class` termina en NUL. Registrarla otra vez solo falla, y vale la existente.
    let hwnd = unsafe {
        let instance = GetModuleHandleW(null());
        let definition = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassExW(&definition);
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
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
