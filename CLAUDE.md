# Burbuja de Tokens

Burbuja siempre visible para Windows 11 que muestra cuánto se ha gastado del plan de Claude: el porcentaje de la sesión de 5 horas en el centro y dos anillos que se cierran al acercarse al límite (fuera la sesión, dentro la semana). El panel añade los tokens de Claude Code de hoy y de 7 días. Un usuario por PC; se reparte como zip.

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
| Actualización completa, con un servidor local | `python scripts/probar_actualizacion.py` |
| Aparecer y desaparecer con un programa | `python scripts/probar_seguimiento.py` |
| Arranque con Windows, tras instalar (PowerShell; `-Quitar` lo deshace) | `scripts\arranque.ps1` |
| Zip para repartir, sin rutas de este PC (no publica) | `bash scripts/empaquetar.sh` |
| Aceptación (memoria, CPU) | `bash scripts/aceptacion.sh` |
| Cerrar toda burbuja de prueba (antes de recompilar) | `bash scripts/cerrar_prueba.sh` |
| Entregar en `%USERPROFILE%\.burbuja\bin` (pide permiso: cierra la burbuja en uso) | `bash scripts/instalar.sh` |

**Gate:** formato, avisos y pruebas en verde antes de dar algo por hecho.

La versión de Rust está en `rust-toolchain.toml`; las de los crates, en `Cargo.lock`.

## Stack

Rust 2024 (MSVC) · Win32 con `windows-sys` · GDI y `UpdateLayeredWindow` · `serde_json` en streaming · estado en un JSON.

## Architecture

**Camino de un dato.** Claude Code añade una línea a un `.jsonl` → `watch.rs` despierta el hilo → `scan.rs` lee desde el último byte consumido con `line_reader.rs` y `usage.rs` → `worker.rs` deja un `Summary` en la casilla y avisa → `app.rs` recibe `WM_APP_SUMMARY` → `render.rs` dibuja → `UpdateLayeredWindow`.

**Camino de los porcentajes.** `limits.rs` ejecuta `claude -p /usage` en su propio hilo (cada 60 s con actividad, cada 5 min sin ella, 10 min tras un fallo), lee los dos porcentajes del texto y avisa con `WM_APP_LIMITS`. No gasta tokens. Mientras responde, Claude Code ocupa unos 265 MB durante unos 2 s; la burbuja, cerca de 1,3 MB.

**Cuándo se ve.** `follow.rs` mira cada segundo si `claude.exe` tiene una ventana visible (minimizada cuenta; en la bandeja, no). Al abrirse, o al restaurarse tras estar minimizado, la burbuja se muestra aunque estuviera en segundo plano; al cerrarse, desaparecen la burbuja y su icono de la bandeja y deja de consultar `/usage`; el proceso sigue a la espera. `--hidden` la arranca oculta si Claude no está abierto: así la lanza el acceso directo de Inicio de Windows.

**Versiones nuevas.** `update.rs` pregunta a GitHub al arrancar y cada 24 h con el `curl.exe` de Windows, en un hilo que solo vive mientras dura, y avisa con `WM_APP_UPDATE`. Con el permiso de la persona descarga `burbuja.exe`, comprueba tamaño, SHA-256 y `--version`, lo sustituye y lo arranca con `--updated`. Con `--state-dir` no busca, salvo que se pase `--updates URL`.

**Publicar.** Sube la versión en `Cargo.toml` y `Cargo.lock`, y haz `git push`: `.github/workflows/publicar.yml` prueba, empaqueta y publica. Las notas salen de los commits `feat` y `fix`, así que su primera línea la leen los usuarios. Sin versión nueva no publica nada. No cambies el nombre de `burbuja.exe` en la publicación ni recrees el repositorio: las burbujas instaladas buscan ese fichero en ese número de repositorio.

| Capa | Puede usar | Nunca |
|---|---|---|
| `line_reader`, `usage`, `format`, `geometry`, `drag` | biblioteca estándar, serde | `windows-sys`, `unsafe` |
| `calendar`, `scan`, `state`, `watch`, `worker` | la capa anterior | ventanas, GDI |
| `limits` | lanzar `claude -p /usage` y leer su salida | credenciales, red propia, ventanas |
| `update` | `curl.exe` hacia GitHub, sustituir los `.exe` propios | enviar datos, instalar sin permiso, ventanas |
| `follow` | Win32 para mirar si un programa tiene ventana | leer su contenido o tocarla |
| `ipc` | Win32 para nombrar, enviar y medir | dibujar o crear ventanas |
| `render`, `panel`, `menu`, `tray`, `app` | todo lo anterior | leer registros o escribir estado |
| `main.rs`, `bin/burbuja-cli.rs` | la biblioteca | lógica propia |

| Asunto | Único lugar |
|---|---|
| Colores y opacidades | `src/render.rs` |
| Medidas y colocación | `src/geometry.rs` |
| Qué línea cuenta | `classify` en `src/usage.rs` |
| Texto de `/usage` | `parse_usage` en `src/limits.rs` |
| Forma del estado | `src/state.rs`; si cambia, sube `SCHEMA` |
| Comandos y JSON de `probe` | `src/ipc.rs` |
| De dónde salen las versiones | `FEED` en `src/update.rs` |
| Opciones de los menús | `src/tray.rs` |
| Ventana del menú (ratón, teclado, cierre) | `src/menu.rs` |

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
| Relleno | `#2B2B2E` al 94 % |
| Anillo de sesión y borde del panel | `#F2706C`; 3 px en la burbuja, 1,5 px en el panel |
| Anillo semanal | `#F8BDB8`, 3 px |
| Texto | `#FAF9F5` |
| Texto secundario | `#B8B4A9` |

Segoe UI Semibold 12 px y Segoe UI 11 px. Burbuja 48 px, margen 8, panel 232 × 172 con radio 10; menú de 148 px con filas de 30, mismo fondo y borde, y la opción señalada en `#F2706C` al 28 %. Todo pasa por `geometry::scale`. Sin animaciones ni marcas de terceros.

## Rules

| Fichero | Se aplica a |
|---|---|
| `.claude/rules/datos.md` | lectura, calendario, estado |
| `.claude/rules/win32.md` | ventanas, dibujo, bandeja, vigilancia |

## Non-negotiable

1. El centro y los anillos salen solo de `/usage`. Si no se entiende la respuesta, «—» y anillos vacíos; nunca una estimación.
2. El total de tokens es entrada + salida + escritura de caché. La lectura de caché solo sale en el panel.
3. Ante un formato no reconocido, «sin datos». Nunca una cifra dudosa.
4. Nunca abrir `.credentials.json`, abrir conexiones propias salvo la búsqueda y descarga de versiones en GitHub (aprobada por la usuaria el 2026-12-27) ni escribir bajo `%USERPROFILE%\.claude`.
5. Nunca guardar, imprimir ni copiar a pruebas el contenido de los registros reales.
6. Toda prueba con ventana usa `--state-dir` propio, para no tocar la burbuja en uso.
7. El umbral de memoria (10 485 760 bytes) no se cambia ni se maquilla con `EmptyWorkingSet`.
8. No implementar los no objetivos del blueprint (§1), salvo el porcentaje del plan, y el arranque con Windows, pedidos por la usuaria el 2026-12-24.
