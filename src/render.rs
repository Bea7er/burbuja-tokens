//! Dibujo en memoria: círculo, texto y opacidad. Todo píxel va premultiplicado.

use std::f32::consts::TAU;
use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER,
    BLENDFUNCTION, CLIP_DEFAULT_PRECIS, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_LEFT, DT_NOCLIP, DT_NOPREFIX,
    DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FW_NORMAL, FW_SEMIBOLD,
    GdiFlush, HBITMAP, HDC, HFONT, HGDIOBJ, OUT_DEFAULT_PRECIS, SelectObject, SetBkMode,
    SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};

use crate::calendar::{UtcOffset, format_hh_mm};
use crate::format::format_tokens;
use crate::geometry::{Point, Rect, menu_row, scale};
use crate::limits::Limits;
use crate::scan::DataStatus;
use crate::usage::Counts;
use crate::worker::Summary;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

pub const FILL: Rgb = Rgb {
    r: 0x2B,
    g: 0x2B,
    b: 0x2E,
};
pub const RING: Rgb = Rgb {
    r: 0xF2,
    g: 0x70,
    b: 0x6C,
};
/// Anillo semanal.
pub const WEEK: Rgb = Rgb {
    r: 0xF8,
    g: 0xBD,
    b: 0xB8,
};
pub const TEXT: Rgb = Rgb {
    r: 0xFA,
    g: 0xF9,
    b: 0xF5,
};
pub const TEXT_MUTED: Rgb = Rgb {
    r: 0xB8,
    g: 0xB4,
    b: 0xA9,
};
/// 94 %.
pub const FILL_ALPHA: u8 = 240;
pub const OPACITY_FULL: u8 = 255;
/// 55 %.
pub const OPACITY_DIMMED: u8 = 140;

/// Fondo de la opción señalada del menú: el color del anillo al 28 %.
const HOVER_ALPHA: f32 = 71.0;
const HOVER_RADIUS_PX: i32 = 6;
const RING_PX: f32 = 1.5;
const PANEL_RADIUS_PX: i32 = 10;
/// Intensidad de la parte del anillo aún sin gastar.
const TRACK: f32 = 0.22;
const MAIN_FONT_PX: i32 = 12;
const SMALL_FONT_PX: i32 = 11;
const SESSION_LABEL: &str = "Límite 5 horas";
const WEEK_LABEL: &str = "Límite semanal";
/// Separa las columnas de una línea del panel.
const COLUMN: &str = " | ";

/// DIB de 32 bits, filas de arriba abajo, seleccionada en su propio DC de memoria.
pub struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: *mut u32,
    width: i32,
    height: i32,
}

impl Surface {
    /// Nace transparente. `None` si las medidas no son positivas o Windows no da memoria.
    pub fn new(width: i32, height: i32) -> Option<Surface> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = null_mut();
        // SAFETY: punteros válidos durante las llamadas; lo creado se libera si algo falla.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return None;
            }
            let previous = SelectObject(dc, bitmap);
            Some(Surface {
                dc,
                bitmap,
                previous,
                bits: bits.cast(),
                width,
                height,
            })
        }
    }

    /// 0xAARRGGBB premultiplicado, por filas.
    pub fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: la DIB tiene width × height píxeles de 32 bits y vive tanto como `self`;
        // GdiFlush termina lo que GDI tuviera pendiente sobre ella.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.width * self.height) as usize)
        }
    }

    pub fn dc(&self) -> HDC {
        self.dc
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: son nuestros; el mapa se saca del DC antes de borrarlo.
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

/// Fuentes para un DPI. Se recrean solo cuando cambia.
pub struct Fonts {
    pub main: HFONT,
    pub small: HFONT,
    pub dpi: u32,
}

impl Fonts {
    pub fn new(dpi: u32) -> Option<Fonts> {
        let fonts = Fonts {
            main: create_font("Segoe UI Semibold", MAIN_FONT_PX, FW_SEMIBOLD, dpi),
            small: create_font("Segoe UI", SMALL_FONT_PX, FW_NORMAL, dpi),
            dpi,
        };
        (!fonts.main.is_null() && !fonts.small.is_null()).then_some(fonts)
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        // SAFETY: son nuestras y `draw_text` nunca las deja seleccionadas; nulo es inocuo.
        unsafe {
            DeleteObject(self.main);
            DeleteObject(self.small);
        }
    }
}

fn create_font(family: &str, px: i32, weight: u32, dpi: u32) -> HFONT {
    let family: Vec<u16> = family.encode_utf16().chain([0]).collect();
    // SAFETY: `family` termina en NUL y vive durante la llamada.
    unsafe {
        CreateFontW(
            -scale(px, dpi),
            0,
            0,
            0,
            weight as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32,
            DEFAULT_PITCH as u32,
            family.as_ptr(),
        )
    }
}

/// Distancia al borde de un rectángulo redondeado centrado en el origen; negativa dentro.
fn rounded_distance(x: f32, y: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let (qx, qy) = (x.abs() - (half_w - radius), y.abs() - (half_h - radius));
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - radius
}

/// Rellena todo el lienzo: transparente fuera, anillo de `ring` px y relleno dentro.
pub fn fill_rounded(pixels: &mut [u32], width: i32, height: i32, radius: f32, ring: f32) {
    let (half_w, half_h) = (width as f32 / 2.0, height as f32 / 2.0);
    for y in 0..height {
        for x in 0..width {
            let (from_x, from_y) = (x as f32 + 0.5 - half_w, y as f32 + 0.5 - half_h);
            let distance = rounded_distance(from_x, from_y, half_w, half_h, radius);
            let shape = (0.5 - distance).clamp(0.0, 1.0);
            let inner = (0.5 - (distance + ring)).clamp(0.0, 1.0);
            let fill = inner * f32::from(FILL_ALPHA) / 255.0;
            let edge = shape - inner;
            let mix = |f: u8, r: u8| (f32::from(f) * fill + f32::from(r) * edge).round() as u32;
            let alpha = ((fill + edge) * 255.0).round() as u32;
            pixels[(y * width + x) as usize] = alpha << 24
                | mix(FILL.r, RING.r) << 16
                | mix(FILL.g, RING.g) << 8
                | mix(FILL.b, RING.b);
        }
    }
}

/// Compone `color` con cobertura 0..=255 sobre un píxel premultiplicado.
pub fn over(below: u32, color: Rgb, coverage: u32) -> u32 {
    let keep = 255 - coverage;
    let channel = |shift: u32, value: u8| {
        let under = (below >> shift) & 0xFF;
        ((u32::from(value) * coverage + under * keep + 127) / 255) << shift
    };
    channel(24, 255) | channel(16, color.r) | channel(8, color.g) | channel(0, color.b)
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// Dibuja el texto en una máscara aparte y la compone: GDI dejaría el alfa a 0.
pub fn draw_text(
    target: &mut Surface,
    font: HFONT,
    text: &str,
    area: Rect,
    align: Align,
    color: Rgb,
) -> bool {
    if text.is_empty() {
        return true;
    }
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let Some(mut mask) = Surface::new(width, height) else {
        return false;
    };
    let wide: Vec<u16> = text.encode_utf16().collect();
    let mut bounds = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: height,
    };
    let side = match align {
        Align::Left => DT_LEFT,
        Align::Center => DT_CENTER,
        Align::Right => DT_RIGHT,
    };
    let format = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_NOCLIP | side;
    // SAFETY: DC y fuente vivos; el texto se pasa con su longitud. Se restaura la fuente.
    let drawn = unsafe {
        let previous = SelectObject(mask.dc(), font);
        SetBkMode(mask.dc(), TRANSPARENT as i32);
        SetTextColor(mask.dc(), 0x00FF_FFFF);
        let length = wide.len() as i32;
        let drawn = DrawTextW(mask.dc(), wide.as_ptr(), length, &mut bounds, format);
        SelectObject(mask.dc(), previous);
        drawn != 0
    };
    let (target_width, target_height) = (target.width, target.height);
    let coverage = mask.pixels();
    let pixels = target.pixels();
    for y in 0..height {
        for x in 0..width {
            let (to_x, to_y) = (area.left + x, area.top + y);
            if !(0..target_width).contains(&to_x) || !(0..target_height).contains(&to_y) {
                continue;
            }
            let [blue, green, red, _] = coverage[(y * width + x) as usize].to_le_bytes();
            let strongest = u32::from(red.max(green).max(blue));
            if strongest > 0 {
                let pixel = &mut pixels[(to_y * target_width + to_x) as usize];
                *pixel = over(*pixel, color, strongest);
            }
        }
    }
    drawn
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BubbleText {
    pub main: String,
    pub small: String,
    /// «sin datos» no cabe con la fuente principal.
    pub main_is_small: bool,
}

/// Las dos líneas de la burbuja según el estado.
pub fn bubble_text(summary: Option<&Summary>) -> BubbleText {
    let status = summary.map_or(DataStatus::Loading, |summary| summary.status);
    let (today, week) = summary.map_or_else(Default::default, |s| (s.today, s.week));
    let (main, small) = match status {
        DataStatus::Loading => ("…".to_owned(), "leyendo".to_owned()),
        DataStatus::NoData => ("sin datos".to_owned(), String::new()),
        DataStatus::Ok => (
            format_tokens(today.headline()),
            format!("7d {}", format_tokens(week.headline())),
        ),
    };
    BubbleText {
        main,
        small,
        main_is_small: status == DataStatus::NoData,
    }
}

/// Líneas del panel, con las columnas unidas por ` | `. Vacío mientras se lee.
pub fn panel_lines(
    summary: &Summary,
    limits: Option<Limits>,
    offset: &dyn UtcOffset,
) -> Vec<String> {
    match summary.status {
        DataStatus::Loading => return Vec::new(),
        DataStatus::NoData => return vec!["Formato de registros no reconocido".to_owned()],
        DataStatus::Ok => {}
    }
    let row = |label: &str, field: fn(&Counts) -> u64| {
        let (today, week) = (field(&summary.today), field(&summary.week));
        [label, &format_tokens(today), &format_tokens(week)].join(COLUMN)
    };
    let used = |label: &str, percent: Option<u8>| {
        let value = percent.map_or_else(|| "—".to_owned(), |percent| format!("{percent} %"));
        [label, &value].join(COLUMN)
    };
    let updated = summary
        .activity_ms
        .map_or_else(|| "--:--".to_owned(), |at| format_hh_mm(at, offset));
    vec![
        ["", "Hoy", "7 días"].join(COLUMN),
        row("Entrada", |counts| counts.input),
        row("Salida", |counts| counts.output),
        row("Escritura caché", |counts| counts.cache_creation),
        row("Lectura caché", |counts| counts.cache_read),
        used(SESSION_LABEL, limits.map(|limits| limits.session)),
        used(WEEK_LABEL, limits.map(|limits| limits.week)),
        format!("Actualizado {updated}"),
    ]
}

/// Medidas de diseño a píxeles físicos.
fn scaled(left: i32, top: i32, right: i32, bottom: i32, dpi: u32) -> Rect {
    Rect {
        left: scale(left, dpi),
        top: scale(top, dpi),
        right: scale(right, dpi),
        bottom: scale(bottom, dpi),
    }
}

fn ring_width(dpi: u32) -> f32 {
    RING_PX * dpi as f32 / 96.0
}

/// Lo que va en el centro: el porcentaje usado de la sesión de 5 horas.
pub fn center_text(text: &BubbleText, limits: Option<Limits>) -> String {
    match limits {
        Some(limits) => format!("{}%", limits.session),
        None if text.main_is_small => text.main.clone(), // «sin datos»
        None => "—".to_owned(),
    }
}

/// Círculo con dos anillos que se cierran al acercarse al límite: fuera la sesión de 5 horas,
/// dentro la semana. Sin dato quedan solo las guías.
pub fn draw_bubble(target: &mut Surface, fonts: &Fonts, center: &str, limits: Option<Limits>) {
    let (width, height, dpi) = (target.width, target.height, fonts.dpi);
    let radius = width as f32 / 2.0;
    fill_rounded(target.pixels(), width, height, radius, 0.0);
    let px = |design: f32| design * dpi as f32 / 96.0;
    let percent = |pick: fn(Limits) -> u8| limits.map(pick);
    let rings = [
        (radius, percent(|limits| limits.session), RING),
        (radius - px(4.0), percent(|limits| limits.week), WEEK),
    ];
    for (outer, used, color) in rings {
        draw_ring(target.pixels(), width, outer, px(3.0), used, color);
    }
    if let Some((top, bottom)) = center.split_once(' ') {
        // «sin datos» no cabe en una línea.
        for (part, from, to) in [(top, 12, 24), (bottom, 24, 36)] {
            let area = scaled(8, from, 40, to, dpi);
            draw_text(target, fonts.small, part, area, Align::Center, TEXT);
        }
    } else {
        let area = scaled(7, 15, 41, 33, dpi);
        draw_text(target, fonts.main, center, area, Align::Center, TEXT);
    }
}

/// Punto claro arriba a la derecha, sobre el anillo: hay una versión nueva.
pub fn draw_badge(target: &mut Surface, dpi: u32) {
    let px = |design: f32| design * dpi as f32 / 96.0;
    let width = target.width;
    let (center_x, center_y) = (px(41.0), px(7.0));
    for (index, pixel) in target.pixels().iter_mut().enumerate() {
        let (x, y) = (index as i32 % width, index as i32 / width);
        let distance = (x as f32 + 0.5 - center_x).hypot(y as f32 + 0.5 - center_y);
        for (radius, color) in [(px(6.0), FILL), (px(4.0), TEXT)] {
            let coverage = (radius - distance + 0.5).clamp(0.0, 1.0);
            *pixel = over(*pixel, color, (coverage * 255.0).round() as u32);
        }
    }
}

/// Anillo desde las 12 y en el sentido del reloj, sobre una guía tenue del mismo color.
fn draw_ring(
    pixels: &mut [u32],
    side: i32,
    outer: f32,
    thickness: f32,
    used: Option<u8>,
    color: Rgb,
) {
    let center = side as f32 / 2.0;
    let sweep = f32::from(used.unwrap_or(0)) / 100.0 * TAU;
    for y in 0..side {
        for x in 0..side {
            let (dx, dy) = (x as f32 + 0.5 - center, y as f32 + 0.5 - center);
            let distance = dx.hypot(dy);
            let band = (outer - distance + 0.5).clamp(0.0, 1.0)
                * (distance - (outer - thickness) + 0.5).clamp(0.0, 1.0);
            if band == 0.0 {
                continue;
            }
            let angle = dx.atan2(-dy).rem_euclid(TAU);
            let lit = if used == Some(100) {
                1.0
            } else {
                ((sweep - angle) * distance).clamp(0.0, 1.0)
            };
            let strength = TRACK + (1.0 - TRACK) * lit;
            let pixel = &mut pixels[(y * side + x) as usize];
            *pixel = over(*pixel, color, (band * strength * 255.0).round() as u32);
        }
    }
}

pub fn draw_panel(target: &mut Surface, fonts: &Fonts, lines: &[String]) {
    let (width, height, dpi) = (target.width, target.height, fonts.dpi);
    let radius = scale(PANEL_RADIUS_PX, dpi) as f32;
    fill_rounded(target.pixels(), width, height, radius, ring_width(dpi));
    for (index, line) in lines.iter().enumerate() {
        // Cabecera y seis filas de 18 px; la última línea va algo separada.
        let (top, bottom) = if index < 7 {
            (12 + 18 * index as i32, 30 + 18 * index as i32)
        } else {
            (144, 160)
        };
        let cells: Vec<&str> = line.split(COLUMN).collect();
        if let [label] = cells[..] {
            let area = scaled(12, top, 220, bottom, dpi);
            draw_text(target, fonts.small, label, area, Align::Left, TEXT_MUTED);
            continue;
        }
        // El rótulo de cada límite lleva el color de su anillo.
        let label_color = match cells[0] {
            SESSION_LABEL => RING,
            WEEK_LABEL => WEEK,
            _ => TEXT_MUTED,
        };
        let value_color = if index == 0 { TEXT_MUTED } else { TEXT };
        let columns = [
            (12, 118, Align::Left, label_color),
            (118, 168, Align::Right, value_color),
            (168, 220, Align::Right, value_color),
        ];
        for (cell, (left, right, align, color)) in cells.iter().zip(columns) {
            let area = scaled(left, top, right, bottom, dpi);
            draw_text(target, fonts.small, cell, area, align, color);
        }
    }
}

/// Menú con el mismo fondo y borde que el panel; `selected` lleva un fondo tenue.
pub fn draw_menu(
    target: &mut Surface,
    fonts: &Fonts,
    items: &[(u32, &str)],
    selected: Option<usize>,
) {
    let (width, height, dpi) = (target.width, target.height, fonts.dpi);
    let radius = scale(PANEL_RADIUS_PX, dpi) as f32;
    fill_rounded(target.pixels(), width, height, radius, ring_width(dpi));
    for (row, (_, text)) in items.iter().enumerate() {
        let mut area = menu_row(row, dpi);
        if selected == Some(row) {
            highlight(target, area, scale(HOVER_RADIUS_PX, dpi) as f32);
        }
        area.left += scale(10, dpi);
        draw_text(target, fonts.main, text, area, Align::Left, TEXT);
    }
}

fn highlight(target: &mut Surface, area: Rect, radius: f32) {
    let half_w = (area.right - area.left) as f32 / 2.0;
    let half_h = (area.bottom - area.top) as f32 / 2.0;
    let width = target.width;
    let pixels = target.pixels();
    for y in area.top..area.bottom {
        for x in area.left..area.right {
            let from_x = (x - area.left) as f32 + 0.5 - half_w;
            let from_y = (y - area.top) as f32 + 0.5 - half_h;
            let distance = rounded_distance(from_x, from_y, half_w, half_h, radius);
            let coverage = (0.5 - distance).clamp(0.0, 1.0) * HOVER_ALPHA;
            let pixel = &mut pixels[(y * width + x) as usize];
            *pixel = over(*pixel, RING, coverage.round() as u32);
        }
    }
}

/// `UpdateLayeredWindow` con posición, tamaño y opacidad global.
pub fn present(hwnd: HWND, surface: &Surface, position: Point, opacity: u8) -> bool {
    let to = POINT {
        x: position.x,
        y: position.y,
    };
    let size = SIZE {
        cx: surface.width,
        cy: surface.height,
    };
    let from = POINT { x: 0, y: 0 };
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: opacity,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    // SAFETY: todos los punteros son locales y el DC pertenece a `surface`.
    unsafe {
        GdiFlush();
        UpdateLayeredWindow(
            hwnd,
            null_mut(),
            &to,
            &size,
            surface.dc,
            &from,
            0,
            &blend,
            ULW_ALPHA,
        ) != 0
    }
}
