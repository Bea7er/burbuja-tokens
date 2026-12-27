//! Una sola prueba: nadie más debe crear objetos GDI en este proceso mientras cuenta.

use burbuja::render::{Fonts, Surface, draw_badge, draw_bubble};
use windows_sys::Win32::System::Threading::{GR_GDIOBJECTS, GetCurrentProcess, GetGuiResources};

fn gdi_objects() -> u32 {
    // SAFETY: el pseudomanejador del proceso actual siempre es válido.
    unsafe { GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS) }
}

fn draw_once() {
    let fonts = Fonts::new(96).expect("fuentes");
    let mut surface = Surface::new(72, 72).expect("superficie");
    draw_bubble(&mut surface, &fonts, "52%", None);
    draw_badge(&mut surface, 96);
}

#[test]
fn sin_fugas_gdi() {
    // Sin nada creado la cuenta puede ser 0; con una superficie viva tiene que verse.
    let surface = Surface::new(72, 72).expect("superficie");
    assert!(gdi_objects() > 0);
    drop(surface);
    draw_once();
    let before = gdi_objects();
    for _ in 0..500 {
        draw_once();
    }
    let after = gdi_objects();
    assert!(after <= before + 5, "{before} -> {after}");
}
