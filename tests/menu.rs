//! Los menús ofrecen exactamente estas opciones, en este orden.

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
