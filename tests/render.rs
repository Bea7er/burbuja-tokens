//! Píxeles y textos, sin ventanas.

use burbuja::calendar::{FixedOffset, parse_rfc3339_ms};
use burbuja::limits::Limits;
use burbuja::render::{
    BubbleText, FILL_ALPHA, Fonts, Surface, TEXT, bubble_text, center_text, draw_bubble,
    draw_panel, over, panel_lines,
};
use burbuja::scan::DataStatus;
use burbuja::usage::Counts;
use burbuja::worker::Summary;

const LIMITS: Option<Limits> = Some(Limits {
    session: 52,
    week: 17,
});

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

fn bubble(content: &str) -> Vec<u32> {
    bubble_with(content, LIMITS)
}

fn bubble_with(content: &str, limits: Option<Limits>) -> Vec<u32> {
    let fonts = Fonts::new(96).expect("fuentes");
    let mut surface = Surface::new(48, 48).expect("superficie");
    draw_bubble(&mut surface, &fonts, content, limits);
    surface.pixels().to_vec()
}

/// (alfa, rojo, verde, azul)
fn channels(pixel: u32) -> (u32, u32, u32, u32) {
    let [blue, green, red, alpha] = pixel.to_le_bytes().map(u32::from);
    (alpha, red, green, blue)
}

/// Píxeles claros y opacos en la zona del texto que el anillo no toca.
fn bright(pixels: &[u32]) -> usize {
    let inside = (16..32).flat_map(|y| (9..39).map(move |x| (y * 48 + x) as usize));
    inside
        .map(|index| channels(pixels[index]))
        .filter(|(alpha, red, _, _)| *alpha >= 240 && *red > 200)
        .count()
}

#[test]
fn centro_y_esquina() {
    let pixels = bubble("");
    assert_eq!(channels(pixels[24 * 48 + 24]).0, u32::from(FILL_ALPHA));
    for corner in [0, 47, 47 * 48, 48 * 48 - 1] {
        assert_eq!(pixels[corner], 0);
    }
}

#[test]
fn premultiplicado_valido() {
    let fonts = Fonts::new(96).expect("fuentes");
    let mut panel = Surface::new(232, 172).expect("superficie");
    let lines = panel_lines(&summary(DataStatus::Ok), LIMITS, &FixedOffset(-180));
    draw_panel(&mut panel, &fonts, &lines);
    let burbuja = bubble("52%");
    for pixel in panel.pixels().iter().chain(&burbuja) {
        let (alpha, red, green, blue) = channels(*pixel);
        assert!(red.max(green).max(blue) <= alpha, "{pixel:#010x}");
    }
}

/// Píxeles del anillo exterior (radio 22,5) con color vivo, en 100 pasos de la vuelta.
fn lit(limits: Option<Limits>) -> usize {
    let pixels = bubble_with("", limits);
    let is_lit = |step: &usize| {
        let angle = (*step as f32 + 0.5) / 100.0 * std::f32::consts::TAU;
        let (x, y) = (24.0 + 22.5 * angle.sin(), 24.0 - 22.5 * angle.cos());
        channels(pixels[y as usize * 48 + x as usize]).1 > 150
    };
    (0..100).filter(is_lit).count()
}

#[test]
fn el_anillo_se_cierra_con_el_uso() {
    let used = |session| Some(Limits { session, week: 0 });
    assert_eq!((lit(None), lit(used(0)), lit(used(100))), (0, 0, 100));
    for session in [25, 52, 90] {
        let steps = lit(used(session)) as i32;
        assert!(
            (steps - i32::from(session)).abs() <= 2,
            "{session}: {steps}"
        );
    }
}

#[test]
fn el_texto_se_ve() {
    assert!(bright(&bubble("52%")) > 0);
    assert_eq!(bright(&bubble("")), 0);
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
        "Límite 5 horas | 52 %",
        "Límite semanal | 17 %",
        "Actualizado 14:32",
    ];
    assert_eq!(
        panel_lines(&summary(DataStatus::Ok), LIMITS, &offset),
        expected
    );
    let no_data = panel_lines(&summary(DataStatus::NoData), LIMITS, &offset);
    assert_eq!(no_data, ["Formato de registros no reconocido"]);
    assert!(panel_lines(&summary(DataStatus::Loading), LIMITS, &offset).is_empty());
}

#[test]
fn el_centro_es_el_porcentaje_de_la_sesion() {
    let ok = bubble_text(Some(&summary(DataStatus::Ok)));
    let no_data = bubble_text(Some(&summary(DataStatus::NoData)));
    assert_eq!(center_text(&ok, LIMITS), "52%");
    assert_eq!(center_text(&no_data, LIMITS), "52%");
    assert_eq!(center_text(&ok, None), "—");
    assert_eq!(center_text(&no_data, None), "sin datos");
}
