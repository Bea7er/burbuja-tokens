//! Colocación de la burbuja y del panel. Coordenadas físicas de la pantalla virtual.

use serde::{Deserialize, Serialize};

pub const BUBBLE_PX: i32 = 48;
pub const MARGIN_PX: i32 = 8;
pub const PANEL_WIDTH_PX: i32 = 232;
pub const PANEL_HEIGHT_PX: i32 = 172;
pub const PANEL_GAP_PX: i32 = 8;
pub const MENU_WIDTH_PX: i32 = 148;
pub const MENU_ROW_PX: i32 = 30;
/// Entre el borde del menú y sus filas.
pub const MENU_PADDING_PX: i32 = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Left,
    Right,
}

/// Píxeles de diseño (96 DPI) a píxeles físicos, redondeando.
pub fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

fn vertical_range(size: i32, margin: i32, work: Rect) -> (i32, i32) {
    let min = work.top + margin;
    let max = (work.bottom - margin - size).max(min);
    (min, max)
}

/// Al soltar: borde lateral más cercano, altura conservada y encajada.
pub fn snap(top_left: Point, size: i32, margin: i32, work: Rect) -> (Edge, f64, Point) {
    let center = top_left.x + size / 2;
    let edge = if center - work.left <= work.right - center {
        Edge::Left
    } else {
        Edge::Right
    };
    let (min, max) = vertical_range(size, margin, work);
    let y = top_left.y.clamp(min, max);
    let vertical = if max > min {
        f64::from(y - min) / f64::from(max - min)
    } else {
        0.0
    };
    (edge, vertical, place(edge, vertical, size, margin, work))
}

/// Posición guardada a coordenadas. Cualquier valor fuera de rango vuelve a un sitio visible.
pub fn place(edge: Edge, vertical: f64, size: i32, margin: i32, work: Rect) -> Point {
    let fraction = if vertical.is_finite() {
        vertical.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let (min, max) = vertical_range(size, margin, work);
    let y = min + (fraction * f64::from(max - min)).round() as i32;
    let x = match edge {
        Edge::Left => work.left + margin,
        Edge::Right => work.right - margin - size,
    };
    Point { x, y }
}

/// Esquina del panel: lado interior de la burbuja, centrado con ella y dentro del área.
pub fn panel_origin(
    bubble: Rect,
    edge: Edge,
    width: i32,
    height: i32,
    gap: i32,
    work: Rect,
) -> Point {
    let x = match edge {
        Edge::Left => bubble.right + gap,
        Edge::Right => bubble.left - gap - width,
    };
    let centered = (bubble.top + bubble.bottom - height) / 2;
    let y = centered.clamp(work.top, (work.bottom - height).max(work.top));
    Point { x, y }
}

/// Ancho y alto de un menú con `rows` opciones.
pub fn menu_size(rows: usize, dpi: u32) -> (i32, i32) {
    let height = 2 * MENU_PADDING_PX + MENU_ROW_PX * rows as i32;
    (scale(MENU_WIDTH_PX, dpi), scale(height, dpi))
}

/// Zona de una opción, dentro del menú.
pub fn menu_row(row: usize, dpi: u32) -> Rect {
    let top = MENU_PADDING_PX + MENU_ROW_PX * row as i32;
    Rect {
        left: scale(MENU_PADDING_PX, dpi),
        top: scale(top, dpi),
        right: scale(MENU_WIDTH_PX - MENU_PADDING_PX, dpi),
        bottom: scale(top + MENU_ROW_PX, dpi),
    }
}

/// Esquina de un menú abierto en el cursor: hacia donde quepa y dentro del área.
pub fn menu_origin(cursor: Point, width: i32, height: i32, work: Rect) -> Point {
    let fit = |at: i32, size: i32, min: i32, max: i32| {
        let start = if at + size <= max { at } else { at - size };
        start.clamp(min, (max - size).max(min))
    };
    Point {
        x: fit(cursor.x, width, work.left, work.right),
        y: fit(cursor.y, height, work.top, work.bottom),
    }
}
