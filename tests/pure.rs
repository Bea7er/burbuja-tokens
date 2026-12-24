//! Calendario, formato y geometría.

use burbuja::calendar::{
    DAY_MS, FixedOffset, UtcOffset, WindowsLocal, format_day, format_hh_mm, local_day,
    next_local_midnight_ms, parse_day, parse_rfc3339_ms,
};
use burbuja::format::format_tokens;
use burbuja::geometry::{Edge, Point, Rect, panel_origin, place, scale, snap};

const WORK: Rect = Rect {
    left: 0,
    top: 0,
    right: 1920,
    bottom: 1040,
};

fn ms(text: &str) -> i64 {
    parse_rfc3339_ms(text).expect("fecha válida")
}

#[test]
fn rfc3339_a_ms() {
    assert_eq!(ms("2026-12-22T00:00:00Z"), 1_797_897_600_000);
    assert_eq!(ms("2026-12-22T00:00:00.988Z"), 1_797_897_600_988);
    assert_eq!(ms("2026-12-22T01:00:00+01:00"), 1_797_897_600_000);
}

#[test]
fn rfc3339_rechaza() {
    for text in [
        "2026-02-30T00:00:00Z",
        "2026-12-22",
        "",
        "2026-12-22T00:00:00",
    ] {
        assert_eq!(parse_rfc3339_ms(text), None, "{text}");
    }
}

#[test]
fn dia_local_cruza_medianoche() {
    let offset = FixedOffset(-180);
    let day = |text| format_day(local_day(ms(text), &offset));
    assert_eq!(day("2026-12-22T03:00:00.000Z"), "2026-12-22");
    assert_eq!(day("2026-12-22T02:59:59.999Z"), "2026-12-21");
}

#[test]
fn proxima_medianoche() {
    let next = next_local_midnight_ms(ms("2026-12-22T21:00:00Z"), &FixedOffset(-180));
    assert_eq!(next, ms("2026-12-23T03:00:00Z"));
}

#[test]
fn windows_local_es_plausible() {
    let start = ms("2026-01-01T00:00:00Z");
    for step in 0..24 {
        let minutes = WindowsLocal.offset_minutes(start + step * 15 * DAY_MS);
        assert!((-720..=840).contains(&minutes), "{minutes}");
        assert_eq!(minutes % 15, 0);
    }
}

#[test]
fn dia_y_hora_como_texto() {
    let day = parse_day("2026-12-22").expect("día válido");
    assert_eq!(format_day(day), "2026-12-22");
    for text in ["2026-02-30", "2026-1-01", "2026-12-22 ", "ayer"] {
        assert_eq!(parse_day(text), None, "{text}");
    }
    let instant = ms("2026-12-22T17:32:59Z");
    assert_eq!(format_hh_mm(instant, &FixedOffset(-180)), "14:32");
}

#[test]
fn cifras() {
    for (value, expected) in [
        (0, "0"),
        (999, "999"),
        (1_000, "1 k"),
        (850_000, "850 k"),
        (999_499, "999 k"),
        (999_500, "1,0 M"),
        (1_520_000, "1,5 M"),
        (3_600_000, "3,6 M"),
        (99_949_999, "99,9 M"),
        (99_950_000, "100 M"),
        (108_000_000, "108 M"),
        (999_500_000, "1,0 mil M"),
    ] {
        assert_eq!(format_tokens(value), expected);
    }
}

#[test]
fn escala() {
    assert_eq!(
        (scale(72, 96), scale(72, 144), scale(8, 120)),
        (72, 108, 10)
    );
}

#[test]
fn pega_al_mas_cercano() {
    for (drop, edge, expected) in [
        ((500, 300), Edge::Left, (8, 300)),
        ((1500, -50), Edge::Right, (1840, 8)),
        ((1500, 5000), Edge::Right, (1840, 960)),
    ] {
        let point = Point {
            x: drop.0,
            y: drop.1,
        };
        let (got_edge, _, got) = snap(point, 72, 8, WORK);
        assert_eq!((got_edge, (got.x, got.y)), (edge, expected));
    }
}

#[test]
fn monitor_a_la_izquierda() {
    let work = Rect {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1040,
    };
    let (edge, _, point) = snap(Point { x: -100, y: 500 }, 72, 8, work);
    assert_eq!((edge, point), (Edge::Right, Point { x: -80, y: 500 }));
}

#[test]
fn posicion_imposible_se_encaja() {
    for (vertical, y) in [(5.0, 960), (-3.0, 8), (f64::NAN, 484)] {
        let point = place(Edge::Right, vertical, 72, 8, WORK);
        assert_eq!(point, Point { x: 1840, y });
    }
}

#[test]
fn ida_y_vuelta() {
    for y in 8..=960 {
        let (edge, vertical, point) = snap(Point { x: 1700, y }, 72, 8, WORK);
        assert_eq!(point.y, y);
        assert_eq!(place(edge, vertical, 72, 8, WORK), point);
    }
}

#[test]
fn panel_por_dentro() {
    let right = Rect {
        left: 1840,
        top: 300,
        right: 1912,
        bottom: 372,
    };
    let left = Rect {
        left: 8,
        top: 8,
        right: 80,
        bottom: 80,
    };
    let origin = panel_origin(right, Edge::Right, 232, 136, 8, WORK);
    assert_eq!(origin, Point { x: 1600, y: 268 });
    let origin = panel_origin(left, Edge::Left, 232, 136, 8, WORK);
    assert_eq!(origin, Point { x: 88, y: 0 });
}
