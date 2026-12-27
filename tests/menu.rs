//! Opciones y colocación de los menús, y cuándo reaparece la burbuja.

use burbuja::follow::{Window, transition};
use burbuja::geometry::{Point, Rect, menu_origin, menu_row, menu_size};
use burbuja::tray::{BUBBLE_MENU, MENU_HIDE, MENU_QUIT, MENU_SHOW, TRAY_MENU};

#[test]
fn menu_de_la_burbuja() {
    assert_eq!((MENU_HIDE, MENU_QUIT, MENU_SHOW), (1, 2, 3));
    assert_eq!(BUBBLE_MENU, [(1, "Segundo plano"), (2, "Salir")]);
}

#[test]
fn menu_de_la_bandeja() {
    assert_eq!(TRAY_MENU, [(3, "Mostrar burbuja"), (2, "Salir")]);
}

#[test]
fn medidas_y_colocacion() {
    let work = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    let (width, height) = menu_size(2, 96);
    assert_eq!((width, height), (148, 72));
    assert_eq!(menu_row(1, 96).bottom, height - 6);
    let at = |x, y| menu_origin(Point { x, y }, width, height, work);
    assert_eq!(at(100, 100), Point { x: 100, y: 100 });
    assert_eq!(at(1900, 1030), Point { x: 1752, y: 958 });
    assert_eq!(at(1900, 1070), Point { x: 1752, y: 968 }); // desde la barra de tareas
}

#[test]
fn abrir_o_restaurar_la_muestra_de_nuevo() {
    use Window::{Minimized, None as Closed, Open};
    assert_eq!(transition(Closed, Open), Some(true));
    assert_eq!(transition(Minimized, Open), Some(true));
    assert_eq!(transition(Open, Closed), Some(false));
    assert_eq!(transition(Minimized, Closed), Some(false));
    assert_eq!(transition(Open, Minimized), None);
    assert_eq!(transition(Open, Open), None);
}
