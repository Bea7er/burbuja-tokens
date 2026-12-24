# Burbuja de Tokens

Burbuja siempre visible para Windows 11 que muestra los tokens de Claude Code de hoy y de 7 días. Una sola usuaria, un solo PC.

## Commands

Git Bash, desde la raíz del proyecto. La ruta tiene un espacio: entrecomíllala. En cada llamada nueva, primero `export PATH="$HOME/.cargo/bin:$PATH"`.

| Tarea | Comando |
|---|---|
| Compilar | `cargo build --release --locked` |
| Formato | `cargo fmt` · comprobar: `cargo fmt --check` |
| Avisos | `cargo clippy --all-targets --locked -- -D warnings` |
| Pruebas | `cargo test --locked` · un fichero: `cargo test --locked --test scan` |
| Totales reales | `./target/release/burbuja-cli.exe totals` |
| Contraste independiente | `python scripts/verificar_totales.py --cli target/release/burbuja-cli.exe` |
| Datos sintéticos de hoy | `python scripts/fixture_viva.py --reset --raiz target/pruebas/raiz --estado target/pruebas/estado` |
| Burbuja de prueba | `./target/release/burbuja.exe --root target/pruebas/raiz --state-dir target/pruebas/estado &` |
| Inspeccionarla | `./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado` |
| Cerrarla | `./target/release/burbuja-cli.exe probe quit --state-dir target/pruebas/estado` |
| Aceptación (memoria, CPU) | `bash scripts/aceptacion.sh` |
| Cerrar toda burbuja de prueba (antes de recompilar) | `bash scripts/cerrar_prueba.sh` |
| Entregar en `%USERPROFILE%\.burbuja\bin` (pide permiso: cierra la burbuja en uso) | `bash scripts/instalar.sh` |

**Gate:** formato, avisos y pruebas en verde antes de dar algo por hecho.

La versión de Rust está en `rust-toolchain.toml`; las de los crates, en `Cargo.lock`.

## Stack

Rust 2024 (MSVC) · Win32 con `windows-sys` · GDI y `UpdateLayeredWindow` · `serde_json` en streaming · estado en un JSON.

## Architecture

**Camino de un dato.** Claude Code añade una línea a un `.jsonl` → `watch.rs` despierta el hilo → `scan.rs` lee desde el último byte consumido con `line_reader.rs` y `usage.rs` → `worker.rs` deja un `Summary` en la casilla y avisa → `app.rs` recibe `WM_APP_SUMMARY` → `render.rs` dibuja → `UpdateLayeredWindow`.

| Capa | Puede usar | Nunca |
|---|---|---|
| `line_reader`, `usage`, `format`, `geometry`, `drag` | biblioteca estándar, serde | `windows-sys`, `unsafe` |
| `calendar`, `scan`, `state`, `watch`, `worker` | la capa anterior | ventanas, GDI |
| `ipc` | Win32 para nombrar, enviar y medir | dibujar o crear ventanas |
| `render`, `panel`, `tray`, `app` | todo lo anterior | leer registros o escribir estado |
| `main.rs`, `bin/burbuja-cli.rs` | la biblioteca | lógica propia |

| Asunto | Único lugar |
|---|---|
| Colores y opacidades | `src/render.rs` |
| Medidas y colocación | `src/geometry.rs` |
| Qué línea cuenta | `classify` en `src/usage.rs` |
| Forma del estado | `src/state.rs`; si cambia, sube `SCHEMA` |
| Comandos y JSON de `probe` | `src/ipc.rs` |
| Menús | `src/tray.rs` |

`state.json` lo escribe solo el hilo de datos. La interfaz vive en `&App` con `Cell` y `RefCell`, porque Windows vuelve a entrar en `wndproc`.

## Code rules

1. `use crate::modulo::Cosa` en la biblioteca; `use burbuja::modulo::Cosa` en binarios y pruebas.
2. Todo `unsafe` lleva `// SAFETY:` y abarca una sola llamada o un grupo inseparable.
3. Nada recibe la hora global: se pasa `now_ms` y un `&dyn UtcOffset`.
4. Cada recurso Win32 tiene un tipo con `Drop`.
5. Ningún fichero de `src/` pasa de 500 líneas.
6. Ningún crate nuevo sin un motivo en el commit.

## Design system

| Papel | Valor |
|---|---|
| Relleno | `#1F1E1D` al 94 % |
| Anillo | `#D97757`, 1,5 px |
| Texto | `#FAF9F5` |
| Texto secundario | `#B8B4A9` |

Segoe UI Semibold 17 px y Segoe UI 11 px. Burbuja 72 px, margen 8, panel 232 × 136 con radio 10. Todo pasa por `geometry::scale`. Sin animaciones ni marcas de terceros.

## Rules

| Fichero | Se aplica a |
|---|---|
| `.claude/rules/datos.md` | lectura, calendario, estado |
| `.claude/rules/win32.md` | ventanas, dibujo, bandeja, vigilancia |

## Non-negotiable

1. El total es entrada + salida + escritura de caché. La lectura de caché solo sale en el panel.
2. Ante un formato no reconocido, «sin datos». Nunca una cifra dudosa.
3. Nunca abrir `.credentials.json`, usar la red ni escribir bajo `%USERPROFILE%\.claude`.
4. Nunca guardar, imprimir ni copiar a pruebas el contenido de los registros reales.
5. Toda prueba con ventana usa `--state-dir` propio, para no tocar la burbuja en uso.
6. El umbral de memoria (10 485 760 bytes) no se cambia ni se maquilla con `EmptyWorkingSet`.
7. No implementar los no objetivos del blueprint (§1).
