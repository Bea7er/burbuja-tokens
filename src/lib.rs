//! Lógica compartida por `burbuja.exe` y `burbuja-cli.exe`.

// HWND, HDC y HFONT son punteros para el compilador, pero aquí son identificadores opacos
// que solo se entregan a Win32; nunca se desreferencian.
#![allow(clippy::not_unsafe_ptr_arg_deref)]

/// Versión declarada en `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Línea que imprimen ambos binarios con `--version`.
pub fn version_line(binary: &str) -> String {
    format!("{binary} {VERSION}")
}

pub mod app;
pub mod calendar;
pub mod drag;
pub mod follow;
pub mod format;
pub mod geometry;
pub mod ipc;
pub mod limits;
pub mod line_reader;
pub mod menu;
pub mod panel;
pub mod render;
pub mod scan;
pub mod state;
pub mod tray;
pub mod update;
pub mod usage;
pub mod watch;
pub mod worker;
