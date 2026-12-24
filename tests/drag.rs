//! Arrastre sin ventanas.

use burbuja::drag::Drag;
use burbuja::geometry::Point;

const THRESHOLD: Point = Point { x: 4, y: 4 };
const CURSOR: Point = Point { x: 500, y: 400 };
const WINDOW: Point = Point { x: 470, y: 380 };

fn pressed() -> Drag {
    let mut drag = Drag::default();
    drag.press(CURSOR, WINDOW);
    drag
}

fn cursor(dx: i32, dy: i32) -> Point {
    Point {
        x: CURSOR.x + dx,
        y: CURSOR.y + dy,
    }
}

#[test]
fn clic_sin_mover() {
    let mut drag = pressed();
    assert!(!drag.release());
    assert_eq!(drag, Drag::Idle);
}

#[test]
fn bajo_umbral() {
    let mut drag = pressed();
    assert_eq!(drag.moved(cursor(3, -3), THRESHOLD), None);
    assert!(!drag.is_moving());
    let moved = drag.moved(cursor(0, -4), THRESHOLD);
    assert_eq!(moved, Some(Point { x: 470, y: 376 }));
}

#[test]
fn sin_deriva() {
    let mut drag = pressed();
    for step in 1..=50 {
        assert!(drag.moved(cursor(step * 7, step * -5), THRESHOLD).is_some());
        assert_eq!(drag.moved(CURSOR, THRESHOLD), Some(WINDOW));
    }
    assert!(drag.release());
}

#[test]
fn soltar_dos_veces() {
    let mut drag = pressed();
    drag.moved(cursor(50, 0), THRESHOLD);
    assert!(drag.release());
    assert!(!drag.release());
}

#[test]
fn mover_sin_agarrar() {
    let mut drag = Drag::default();
    assert_eq!(drag.moved(cursor(50, 50), THRESHOLD), None);
}
