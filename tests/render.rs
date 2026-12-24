//! Píxeles y textos, sin ventanas.

use burbuja::calendar::{FixedOffset, parse_rfc3339_ms};
use burbuja::render::{
    BubbleText, FILL_ALPHA, Fonts, Surface, TEXT, bubble_text, draw_bubble, draw_panel, over,
    panel_lines,
};
use burbuja::scan::DataStatus;
use burbuja::usage::Counts;
use burbuja::worker::Summary;

/// Los mismos valores que `scripts/fixture_viva.py --reset`.
fn summary(status: DataStatus) -> Summary {
    Summary {
        status,
        today: Counts {
            input: 1_000_000,
            output: 200_000,
            cache_creation: 320_000,
            cache_read: 45_000_000,
        },
        week: Counts {
            input: 2_000_000,
            output: 280_000,
            cache_creation: 1_320_000,
            cache_read: 108_000_000,
        },
        activity_ms: parse_rfc3339_ms("2026-12-22T17:32:10Z"),
        idle: false,
        scan_ms: 0,
    }
}

fn text(main: &str, small: &str, main_is_small: bool) -> BubbleText {
    BubbleText {
        main: main.to_owned(),
        small: small.to_owned(),
        main_is_small,
    }
}

fn bubble(content: &BubbleText) -> Vec<u32> {
    let fonts = Fonts::new(96).expect("fuentes");
    let mut surface = Surface::new(72, 72).expect("superficie");
    draw_bubble(&mut surface, &fonts, content);
    surface.pixels().to_vec()
}

/// (alfa, rojo, verde, azul)
fn channels(pixel: u32) -> (u32, u32, u32, u32) {
    let [blue, green, red, alpha] = pixel.to_le_bytes().map(u32::from);
    (alpha, red, green, blue)
}

/// Píxeles claros y opacos en la zona del texto que el anillo no toca.
fn bright(pixels: &[u32]) -> usize {
    let inside = (18..42).flat_map(|y| (10..62).map(move |x| (y * 72 + x) as usize));
    inside
        .map(|index| channels(pixels[index]))
        .filter(|(alpha, red, _, _)| *alpha >= 240 && *red > 200)
        .count()
}

#[test]
fn centro_y_esquina() {
    let pixels = bubble(&text("", "", false));
    assert_eq!(channels(pixels[36 * 72 + 36]).0, u32::from(FILL_ALPHA));
    for corner in [0, 71, 71 * 72, 72 * 72 - 1] {
        assert_eq!(pixels[corner], 0);
    }
}

#[test]
fn premultiplicado_valido() {
    let fonts = Fonts::new(96).expect("fuentes");
    let mut panel = Surface::new(232, 136).expect("superficie");
    let lines = panel_lines(&summary(DataStatus::Ok), &FixedOffset(-180));
    draw_panel(&mut panel, &fonts, &lines);
    let burbuja = bubble(&bubble_text(Some(&summary(DataStatus::Ok))));
    for pixel in panel.pixels().iter().chain(&burbuja) {
        let (alpha, red, green, blue) = channels(*pixel);
        assert!(red.max(green).max(blue) <= alpha, "{pixel:#010x}");
    }
}

#[test]
fn anillo_presente() {
    let pixels = bubble(&text("", "", false));
    let (alpha, red, green, blue) = channels(pixels[36 * 72]);
    assert!(alpha > 128 && red > green && green > blue);
}

#[test]
fn el_texto_se_ve() {
    assert!(bright(&bubble(&text("1,5 M", "7d 3,6 M", false))) > 0);
    assert_eq!(bright(&bubble(&text("", "", false))), 0);
}

#[test]
fn over_conocido() {
    assert_eq!(over(0, TEXT, 255), 0xFFFA_F9F5);
    for pixel in [0, 0xF01D_1C1B, 0xFFFF_FFFF] {
        assert_eq!(over(pixel, TEXT, 0), pixel);
    }
}

#[test]
fn textos_por_estado() {
    let loading = text("…", "leyendo", false);
    assert_eq!(bubble_text(None), loading);
    assert_eq!(bubble_text(Some(&summary(DataStatus::Loading))), loading);
    let ok = bubble_text(Some(&summary(DataStatus::Ok)));
    assert_eq!(ok, text("1,5 M", "7d 3,6 M", false));
    let no_data = bubble_text(Some(&summary(DataStatus::NoData)));
    assert_eq!(no_data, text("sin datos", "", true));
    let quiet = Summary {
        today: Counts::default(),
        week: Counts::default(),
        ..summary(DataStatus::Ok)
    };
    assert_eq!(bubble_text(Some(&quiet)), text("0", "7d 0", false));
}

#[test]
fn lineas_del_panel() {
    let offset = FixedOffset(-180);
    let expected = [
        " | Hoy | 7 días",
        "Entrada | 1,0 M | 2,0 M",
        "Salida | 200 k | 280 k",
        "Escritura caché | 320 k | 1,3 M",
        "Lectura caché | 45,0 M | 108 M",
        "Actualizado 14:32",
    ];
    assert_eq!(panel_lines(&summary(DataStatus::Ok), &offset), expected);
    let no_data = panel_lines(&summary(DataStatus::NoData), &offset);
    assert_eq!(no_data, ["Formato de registros no reconocido"]);
    assert!(panel_lines(&summary(DataStatus::Loading), &offset).is_empty());
}
