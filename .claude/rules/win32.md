---
paths:
  - "src/app.rs"
  - "src/panel.rs"
  - "src/tray.rs"
  - "src/menu.rs"
  - "src/render.rs"
  - "src/watch.rs"
  - "src/ipc.rs"
---

# Win32

- `show_menu` (tiene su propio bucle de mensajes), `SetWindowPos`, `SendMessageW` y `DestroyWindow` reentran en `wndproc`: ningún préstamo de `RefCell` abierto al llamarlas.
- Suelta el estado de arrastre antes de `ReleaseCapture`: provoca `WM_CAPTURECHANGED`.
- GDI deja el alfa a 0: el texto se dibuja en una máscara y se compone con `over`.
- Todo píxel va premultiplicado; ningún canal supera el alfa.
- `SelectObject(previo)` antes de `DeleteObject`.
- Cancela la E/S solapada y espera su fin antes de liberar el búfer.
- Las rutas que van a Win32 directo pasan por `to_verbatim_wide`.
- `HWND` es un puntero y no es `Send`: al hilo de datos llega una función de aviso.
- `WM_CLOSE` se ignora; solo `quit()` destruye la ventana.
