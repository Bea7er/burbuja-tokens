# Burbuja de Tokens — Blueprint

> Generado por The Architect el 2026-12-23
> Forma: aplicación de escritorio · `knowledge/shapes/desktop-app.md`
> Runtime track: Rust nativo con Win32 (sin track propio en el plugin; versiones del informe `stack-researcher`)
> Modo de emisión: un solo archivo
> Versión del blueprint: 1
> Versiones verificadas: 2026-12-23 — procedencia por paquete en §11

**Estado de verificación, sin rodeos.** Ejecutado dos veces el 2026-12-23, con salida 0: el Bootstrap de §10 sin su parte de Rust, y los scripts de Python. Los totales de la fixture coincidieron con los calculados a mano (hoy 163/96/370/4130, 7 días 1664/898/4073/44934, 10 líneas). **Sin ejecutar:** la instalación de Rust, los scripts `.sh` y todo el código Rust, que **sigue sin compilarse**. Los contratos (nombres, firmas, mensajes, números esperados) son fijos. Si `cargo check` o `cargo clippy` rechazan una línea literal por un detalle pequeño (ruta de módulo o feature de `windows-sys`, `*mut` frente a `*const`, tipo entero, un aviso de estilo), corrige solo ese detalle, conserva nombres y comportamiento, y anótalo en el mensaje de commit. Si lo que falla es un número esperado, no lo cambies: detente e informa.

**Convenciones de ejecución.** Todos los comandos son de Git Bash, no interactivos, y se lanzan desde la raíz del proyecto (la carpeta que contiene `blueprints/`). La ruta del proyecto contiene un espacio: entrecomilla siempre cualquier ruta absoluta. Como el estado de la shell no persiste entre llamadas, cada bloque `Verify` empieza por las mismas dos líneas (`set -e` y el `export PATH` de cargo) y se ejecuta entero en una sola llamada.

---

## 0. Cambios tras la versión 1 (2026-12-24)

Pedidos por la usuaria al probar la burbuja. **Donde contradigan al resto del documento, manda esta sección.** Lo demás se conserva como se construyó; los bloques de §9 y §19 son los de la versión 1, así que los ficheros actuales del repositorio son la referencia.

| Tema | Versión 1 | Ahora |
|---|---|---|
| Centro de la burbuja | Tokens de hoy y de 7 días | Porcentaje usado de la sesión de 5 horas; «—» si no se conoce |
| Anillos | Uno decorativo | Dos de 3 px que se cierran desde las 12 en sentido horario: fuera la sesión, dentro la semana |
| Tamaño | 72 px; panel 232 × 136 | 48 px; panel 232 × 172, con dos filas más: `Límite 5 horas` y `Límite semanal` |
| Fuente principal | 17 px | 12 px |
| Colores | `FILL` `#1F1E1D`, `RING` `#D97757` | `FILL` `#2B2B2E`, `RING` `#F2706C`, `WEEK` `#F8BDB8` |
| Porcentaje del plan (§1) | No objetivo | Objetivo |
| Arranque con Windows (§1) | No objetivo | Acceso directo en la carpeta Inicio: `burbuja.exe --hidden` |
| Cuándo se ve | Siempre | Aparece y desaparece, icono de la bandeja incluido, con la ventana de Claude (`src/follow.rs`, cada segundo). Abierta a mano sin Claude, se queda |

**Fuente del porcentaje.** `src/limits.rs` ejecuta `claude -p /usage`, el Claude Code instalado, y lee las líneas `Current session:` y `Current week (all models):`. No gasta tokens y las credenciales las maneja solo Claude Code. Consulta cada 60 s con actividad en los registros, cada 5 min sin ella y a los 10 min de un fallo. Riesgo: una actualización puede cambiar ese texto; entonces se ven «—» y anillos vacíos.

**Contraste** sobre `FILL` opaco y en el caso peor (94 % sobre blanco): `TEXT` 13,4 y 11,1; `TEXT_MUTED` 6,8 y 5,7; `RING` 4,9 y 4,1; `WEEK` 8,7 y 7,2.

**Memoria medida.** Burbuja: unos 1,3 MB privados. Claude Code mientras responde: hasta 265 MB de conjunto de trabajo durante unos 2 s; el umbral de 10 MB se aplica al proceso de la burbuja.

**`probe`.** `AppReport` gana `center_text`, `session_percent` y `week_percent`. `today_text` y `week_text` conservan los tokens, que ya no se dibujan en la burbuja.

---

## 1. Project Overview & Non-Goals

### Vision

Burbuja de Tokens es una herramienta personal para Windows 11 x64: un círculo oscuro de 72 px, siempre visible y pegado a un lateral de la pantalla, que muestra cuántos tokens de Claude Code se han gastado hoy y en los últimos 7 días en este PC. Lee en local los registros `.jsonl` que Claude Code ya escribe; no llama a ninguna red ni toca credenciales.

La persona que la usa trabaja con Claude Code desde la aplicación de escritorio de Claude (pestaña Code), donde no hay una línea de estado con este dato. Quiere verlo mientras Claude trabaja, moverlo con el ratón como una burbuja de chat del móvil, y que consuma la mínima memoria posible. De ahí un binario nativo sin webview.

### Users

| Persona | Qué viene a hacer | Frecuencia |
|---|---|---|
| Única usuaria del PC | Ver de un vistazo el gasto de tokens mientras Claude Code trabaja | Diaria |
| Agente constructor o mantenedor | Comprobar por comandos que ventana y totales son correctos | Al construir o cambiar algo |

### Goals — v1 scope

1. Muestra el total de hoy en grande y el de 7 días debajo. Total = `input_tokens + output_tokens + cache_creation_input_tokens`.
2. Al pasar el ratón, muestra un panel con entrada, salida, escritura de caché y lectura de caché, para hoy y 7 días, más la hora de actualización. La lectura de caché **solo** aparece aquí: medida, es unas 30 veces el resto y taparía el dato útil.
3. Se arrastra con el botón izquierdo y al soltar se pega al borde lateral más cercano del área de trabajo, a la altura donde se dejó. Recuerda el sitio entre reinicios y vuelve a un lugar visible si cambian monitores, resolución o DPI.
4. Clic derecho: menú con «Segundo plano» y «Salir», nada más. En segundo plano se oculta y vuelve desde el icono de la bandeja.
5. Se atenúa tras 10 minutos sin actividad en los registros y conserva el último valor.
6. Si no reconoce el formato, muestra «sin datos»; nunca un número falso.

Reglas cerradas: «hoy» empieza a la medianoche local. «7 días» es hoy más los 6 días naturales locales anteriores. Ni arrastrar ni hacer clic izquierdo cierra u oculta la burbuja. Alt+F4 no la cierra. Se lanza a mano. Hay una sola instancia: un segundo lanzamiento muestra la que existe.

### Non-Goals — explicitly out of scope for v1

| No se construye | Por qué ahora no | Revisar cuando |
|---|---|---|
| Porcentaje o límites del plan | Los registros no lo contienen, la app de escritorio no ejecuta la statusLine, y usar las credenciales guardadas se descartó | Claude Code escriba ese dato en local |
| Leer credenciales (`%USERPROFILE%\.claude\.credentials.json`) | Riesgo sin beneficio: el recuento no las necesita | Nunca |
| Cualquier acceso a red, telemetría incluida | El dato es local; sin red no hay nada que proteger | Nunca en esta herramienta |
| Uso del chat de claude.ai o de otros equipos | No está en los registros de este PC | Exista una fuente local |
| Histórico y gráficas | Se piden dos números de un vistazo | La usuaria eche en falta comparar semanas |
| Notificaciones o avisos | Interrumpen y no se pidieron | Existan límites que vigilar |
| Arranque con Windows | Se decidió lanzarla a mano | La usuaria lo pida |
| Instalador, firma de código, auto-actualización | Un usuario, un PC, compilación local | Se reparta a otras personas |
| macOS o Linux | La interfaz es Win32 puro | Cambie el equipo |
| Ventana de ajustes | Todo valor tiene un único valor correcto en v1 | Aparezca un segundo valor razonable |
| Escribir bajo `%USERPROFILE%\.claude` | Son datos de otro programa | Nunca |

**No implementes nada de esta tabla**, aunque parezca pequeño. Si un paso pareciera exigirlo, es un defecto del blueprint: detente e informa.

### Success metrics

| Métrica | Objetivo | Cómo se mide |
|---|---|---|
| Exactitud | Diferencia 0 frente al recuento independiente en Python con el mismo corte | `python scripts/verificar_totales.py --cli target/release/burbuja-cli.exe` |
| Memoria en reposo | Conjunto de trabajo privado < 10 485 760 bytes tras la lectura inicial | `burbuja-cli probe`, campo `private_ws_bytes` (objetivo por medir, no garantizado) |
| CPU en reposo | < 300 ms de CPU en 60 s (0,5 % de un núcleo) | `burbuja-cli probe cpu --seconds 60` |
| Frescura | Cambio visible en menos de 5 s desde que se escribe el registro | Paso 8, gate con `--append` |

---

## 2. Tech Stack

Esta tabla nombra decisiones; las versiones viven solo en §11.

| Capa | Elección | Por qué, frente a qué |
|---|---|---|
| Lenguaje | Rust edición 2024, destino `x86_64-pc-windows-msvc` | Binario único sin runtime ni recolector. C# exige cargar .NET (decenas de MB); C++ da la misma memoria con menos seguridad en el parser |
| Interfaz | Win32 directo con `windows-sys` | Tauri y Electron arrastran un webview, incompatible con 10 MB. `windows-sys` frente a `windows`: solo declaraciones, sin envoltorios COM que no se usan |
| Dibujo | DIB de 32 bits premultiplicado + `UpdateLayeredWindow`; texto con GDI | Direct2D cargaría la pila gráfica entera por un círculo y dos líneas de texto |
| Lectura JSON | `serde` + `serde_json` en streaming | Un parser manual se equivoca con escapes y orden de claves; leer líneas completas reservaría casi 5 MB por la línea más larga |
| Almacenamiento | Un JSON con guardado atómico | SQLite añade cerca de 1 MB y migraciones para unos pocos KB |
| Trabajo en segundo plano | Un hilo del sistema + `ReadDirectoryChangesW` | Un runtime async sobra para una sola espera |
| Hora local | Funciones de hora de Win32 + aritmética propia | `chrono` añadiría una base de zonas que Windows ya tiene |
| Autenticación, pagos, correo, base de datos remota | NOT APPLICABLE | Herramienta local sin cuentas ni red |
| Alojamiento | Copia local del `.exe` | No hay servidor |
| Gestor de paquetes | Cargo, con `Cargo.lock` versionado | Es el nativo de Rust |

### Compatibility check

Contrastado con `knowledge/stack-compatibility.md`: ninguna de sus filas aplica (todas tratan de web, móvil, ORM u hosting). Restricciones propias de esta pila, ya resueltas aquí: `windows-sys` trae las features vacías por defecto (se listan en `Cargo.toml`), y `HWND` es un puntero, que no es `Send` (el hilo de trabajo nunca recibe un `HWND`, sino una función de aviso; ver §6).

---

## 3. Directory Structure

```
<raíz del proyecto>/
  Cargo.toml                     # §19.6 — manifiesto escrito por este blueprint
  Cargo.lock                     # lo genera cargo en el paso 1; versionado
  rust-toolchain.toml            # §19.6 — fija canal y componentes
  .gitignore                     # §19.6
  .gitattributes                 # §19.6 — LF en todo el árbol
  CLAUDE.md                      # §19.1
  AGENTS.md                      # §19.2
  .claude/
    settings.json                # §19.3
    skills/revisar-formato/SKILL.md   # §19.4
    rules/win32.md               # §19.5
    rules/datos.md               # §19.5
  blueprints/
    burbuja-tokens-blueprint.md  # este archivo
  scripts/
    extraer.py                   # §19.6 — saca de este archivo los bloques marcados
    verificar_totales.py         # §19.6 — recuento independiente
    fixture_viva.py              # §19.6 — registros sintéticos con fecha de hoy
    aceptacion.sh                # paso 11 — memoria, CPU y totales reales
    instalar.sh                  # paso 11 — copia los .exe; sin argumentos, a %USERPROFILE%\.burbuja\bin
    cerrar_prueba.sh             # §19.6 — cierra las burbujas de prueba, nunca la normal
  src/
    lib.rs                       # declara módulos; versión
    main.rs                      # burbuja.exe (subsistema windows)
    bin/burbuja-cli.rs           # burbuja-cli.exe (consola; diagnóstico y gates)
    line_reader.rs               # Read que termina en '\n'
    usage.rs                     # Counts, parse_line, fnv1a64, RecentIds
    calendar.rs                  # RFC 3339, día local, UtcOffset
    format.rs                    # 1,5 M / 850 k / 999
    scan.rs                      # recorrido, Ledger, Summary
    state.rs                     # state.json
    watch.rs                     # ReadDirectoryChangesW
    worker.rs                    # hilo de datos
    geometry.rs                  # pegar, encajar, panel
    render.rs                    # Surface, círculo, texto, colores
    ipc.rs                       # nombres de instancia, comandos, probe.json
    app.rs                       # ventana principal
    drag.rs                      # máquina de estados del arrastre
    panel.rs                     # panel de detalle
    tray.rs                      # icono de bandeja y menús
  tests/
    parser.rs                    # LineReader, parse_line, RecentIds
    pure.rs                      # calendar, format, geometry
    scan.rs  state.rs  worker.rs  render.rs  gdi.rs  drag.rs  menu.rs
    fixtures/                    # §19.6 — datos sintéticos
      basico/proyecto-a/sesion-1.jsonl
      basico/proyecto-a/sesion-1/subagents/agent-1.jsonl
      basico/proyecto-b/sesion-2.jsonl          # sin salto de línea final, a propósito
      desconocido/proyecto/sesion.jsonl
  target/                        # generado, ignorado
```

**Reglas de frontera**

- `line_reader`, `usage`, `format`, `geometry` y `drag` no contienen `unsafe` ni usan `windows-sys`: son lógica pura.
- `calendar` usa Win32 solo dentro de `WindowsLocal`; el resto recibe `now_ms` y un `&dyn UtcOffset`.
- `scan`, `state`, `watch` y `worker` no conocen ventanas.
- Solo `render`, `app`, `panel` y `tray` llaman a GDI o a la API de ventanas; `ipc` nombra instancias, envía mensajes y mide desde fuera una ventana y su proceso (`collect_report`), sin dibujar ni crear ventanas.
- Los dos binarios son finos: leen argumentos y llaman a la biblioteca `burbuja`.
- Forma de los módulos: `use crate::modulo::Cosa` dentro de la biblioteca y `use burbuja::modulo::Cosa` en binarios y pruebas (matriz en §19.6).

---

## 4. Data Model

La capa de datos es el sistema de ficheros: una entrada de solo lectura (los registros) y un archivo de estado propio.

### Entrada: registros de Claude Code (solo lectura)

Raíz: `%CLAUDE_CONFIG_DIR%\projects` si esa variable existe y no está vacía; si no, `%USERPROFILE%\.claude\projects`. Hechos medidos en este PC el 2026-12-23:

- Ficheros `<proyecto>/<sesión>.jsonl` y `<proyecto>/<sesión>/subagents/agent-*.jsonl`. Los subagentes cuentan. Recorrido recursivo, sin suponer profundidad.
- 27 ficheros, 471 MB; 23 ficheros y 383 MB modificados en los últimos 8 días.
- Una ruta supera los 260 caracteres. `std::fs` lo resuelve con rutas absolutas; las llamadas Win32 directas necesitan el prefijo `\\?\`.
- Línea más larga: unos 4,8 MB; la mayor de tipo `assistant`, unos 90 KB. **Nunca** se acumula una línea ni un fichero en memoria.
- El orden de las claves varía: `message` puede ir antes que `type`.
- El mismo `message.id` se repite en varias líneas (10 477 líneas, 5 001 ids), siempre en el mismo fichero y a 15 líneas o menos.
- Orden de magnitud: hoy unos 1,5 M y 7 días unos 3,6 M, sin lectura de caché.

Forma que se lee (toda otra clave se ignora):

```json
{"type":"assistant","timestamp":"2026-12-22T20:53:03.988Z","requestId":"req_x","message":{"id":"msg_x","model":"claude-x","usage":{"input_tokens":1,"output_tokens":2,"cache_creation_input_tokens":3,"cache_read_input_tokens":4}}}
```

**Clasificación de cada línea completa** (terminada en `\n`):

| Resultado | Condición |
|---|---|
| `Usage` | `type` = `assistant`, modelo distinto de `<synthetic>`, con `id`, `timestamp` válido, y `input_tokens` y `output_tokens` enteros. Los dos campos de caché ausentes o `null` valen 0 |
| `Ignored` | JSON válido que no es de tipo `assistant`, sea cual sea la forma de sus demás campos (por ejemplo, `message` como cadena), o modelo `<synthetic>` |
| `Unrecognized` | `type` = `assistant` pero falta algo de lo anterior o tiene otro tipo, incluidos los campos de caché. `model` solo sirve para excluir `<synthetic>`: si falta o tiene otro tipo, la línea cuenta igual |
| `Malformed` | No es JSON válido, o repite una clave que se lee |

Las líneas en blanco no llegan a clasificarse: `scan` las descarta por su número de bytes (1 o 2, contando `\n`).

`bad_lines` = `Unrecognized` + `Malformed`. La última línea sin `\n` no se cuenta ni se clasifica: se relee cuando esté completa.

**Deduplicación.** Por fichero se guardan los últimos 64 ids distintos (hash FNV-1a de 64 bits) con su mayor recuento visto. Un id nuevo suma entero. Un id repetido suma solo la diferencia positiva por campo, en el día de la línea que la aporta.

**Estado del dato (`status`)**

| Valor | Condición |
|---|---|
| `loading` | Aún no terminó la primera lectura |
| `no_data` | La raíz no existe; o hay `bad_lines` y ninguna línea `Usage` en total; o el fichero modificado más recientemente tiene 3 o más `bad_lines` y ninguna `Usage` (señal de cambio de formato) |
| `ok` | Cualquier otro caso, incluido no tener actividad (se muestra `0`) |

### Salida: `%USERPROFILE%\.burbuja\state.json`

Está fuera de AppData a propósito: una app empaquetada que lanza herramientas puede virtualizar AppData y el fichero acabaría en otro sitio.

```rust
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};

pub const SCHEMA: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub schema: u32,
    /// Huella de zona horaria; si cambia, se reconstruyen los recuentos.
    pub tz: String,
    /// Raíz absoluta leída; si cambia, se reconstruyen los recuentos.
    pub root: String,
    pub position: Option<Position>,
    pub files: Vec<FileState>,
    /// Clave "AAAA-MM-DD" en hora local. Como máximo 8 días.
    pub days: BTreeMap<String, Counts>,
    pub usage_lines: u64,
    pub unique_ids: u64,
    pub bad_lines: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub edge: Edge,        // "left" | "right"
    pub vertical: f64,     // 0.0 arriba .. 1.0 abajo, dentro del recorrido posible
    pub monitor: String,   // szDevice, p. ej. \\.\DISPLAY1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FileState {
    pub path: String,      // relativa a root, con '\'
    pub offset: u64,       // byte siguiente al último '\n' consumido
    pub size: u64,         // tamaño visto en la última lectura
    pub mtime_ms: i64,     // ms Unix
    pub usage_lines: u64,
    pub bad_lines: u64,
    pub recent: Vec<RecentId>, // hasta 64, del más antiguo al más nuevo
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RecentId {
    pub hash: u64,
    pub counts: Counts,
}
```

`Counts` está en `src/usage.rs` (paso 2) y `Edge` en `src/geometry.rs`; el paso 5 necesita `Edge` antes que el resto de la geometría, por eso `geometry.rs` se entrega completo en el paso 3.

```json
{"schema":1,"tz":"Romance Standard Time|-60|0|-60","root":"C:\\Users\\usuario\\.claude\\projects","position":{"edge":"right","vertical":0.35,"monitor":"\\\\.\\DISPLAY1"},"files":[{"path":"proyecto-a\\sesion-1.jsonl","offset":2048,"size":2100,"mtime_ms":1798000000000,"usage_lines":7,"bad_lines":1,"recent":[{"hash":12638187200555641996,"counts":{"input":100,"output":25,"cache_creation":300,"cache_read":4000}}]}],"days":{"2026-12-22":{"input":163,"output":96,"cache_creation":370,"cache_read":4130}},"usage_lines":10,"unique_ids":8,"bad_lines":2}
```

El ejemplo ilustra la forma; ninguna prueba compara sus bytes.

### Relationships

`State —(1:N)→ FileState —(1:≤64)→ RecentId`. `State —(1:≤8)→ day`. Los días **no** dependen de los ficheros: si Claude Code borra un registro antiguo, su aportación permanece en `days`.

### Reglas de coherencia

| Situación | Acción |
|---|---|
| El fichero creció o cambió su `mtime` | Leer desde `offset` hasta el último `\n` |
| El fichero ya no existe | Conservar su `FileState` hasta que `mtime_ms` tenga más de 8 días; `days` no se toca. Así, si reaparece, no se cuenta dos veces |
| `size` actual < `offset` | Reconstruir todos los recuentos desde cero (una vez por refresco) |
| `state.json` ausente, ilegible o con otro `schema` | Empezar desde cero, posición por defecto |
| Cambia `tz` o `root` | Reconstruir recuentos, conservar `position` |
| Día anterior a hoy − 7 | Eliminar de `days` |
| Fichero con `mtime` anterior a ahora − 8 días | No se lee |

Reconstruir pierde la aportación de ficheros ya borrados; es el precio aceptado de no arrastrar datos dudosos.

### Migrations

No hay migraciones: `schema` distinto de 1 significa reconstruir. Cualquier cambio de los structs de arriba sube `SCHEMA`.

### Seed data

NOT APPLICABLE — no hay base de datos que sembrar. Los datos sintéticos de prueba están en §19.6 y los fechados hoy los crea `scripts/fixture_viva.py`.

---

## 5. API Design

No hay API HTTP. Las interfaces públicas son dos líneas de comandos y un canal de mensajes entre procesos.

### Conventions

- Salida normal por stdout, una sola línea; diagnósticos por stderr.
- JSON compacto de `serde_json::to_string`, con las claves en el orden de declaración de los structs.
- Argumento desconocido, valor ausente o número ilegible: código 2 y una línea de uso en stderr.
- Las rutas relativas se resuelven con `std::path::absolute`.
- No aplican paginación, idempotencia por clave ni límites de tasa.

**Códigos de salida de ambos binarios**

| Código | Significado |
|---|---|
| 0 | Correcto; todas las expectativas pedidas se cumplen |
| 1 | Error interno o de E/S, incluido que la aplicación no pudiera escribir `probe.json` |
| 2 | Uso incorrecto |
| 3 | `probe`: no apareció la ventana en `--wait-ms` |
| 4 | `probe`: la ventana existe pero no respondió en 5 s |
| 5 | `probe`: una expectativa no se cumplió en `--wait-ms` |

### Routes

| Binario | Orden | Qué hace |
|---|---|---|
| `burbuja` | `--version` | Imprime `burbuja <versión>` y termina con 0, sin crear ventana |
| `burbuja` | `[--root DIR] [--state-dir DIR] [--dim-after-secs N]` | Lanza la burbuja. `--dim-after-secs` (600 por defecto) existe para probar la atenuación |
| `burbuja-cli` | `--version` | Imprime `burbuja-cli <versión>` |
| `burbuja-cli` | `totals [--root DIR] [--now RFC3339] [--until RFC3339] [--utc-offset-min N] [--json]` | Lee todo desde cero y muestra los totales. No lee ni escribe estado |
| `burbuja-cli` | `probe [ACCIÓN] [--state-dir DIR] [--wait-ms N] [--if-running] [--seconds N] [--expect CLAVE=VALOR]… [--expect-lt CLAVE=N]… [--expect-gt CLAVE=N]…` | Envía una acción a la ventana real y publica su estado |

Acciones de `probe`: `show`, `hide`, `quit`, `drag X Y`, `hover-on`, `hover-off`, `close`, `display-change`, `taskbar-created`, `cpu`. Sin acción, solo consulta.

- `--now` y `--until` valen por defecto la hora actual; un registro posterior a `--until` no se cuenta. `--utc-offset-min` sustituye la zona de Windows por un desfase fijo (por ejemplo `-180`).
- `--state-dir` por defecto es `%USERPROFILE%\.burbuja`. **Toda prueba pasa uno propio**, y así nunca toca la burbuja de la usuaria.
- `--wait-ms` (5000 por defecto) es el tiempo máximo para que aparezca la ventana y se cumplan las expectativas; se reintenta cada 100 ms.
- `--if-running`, solo con `quit`: si no hay ventana termina con 0.
- `quit` espera a que el proceso termine antes de volver.
- Expectativas: `CLAVE` es una ruta con puntos dentro del JSON (`app.today_text`). `--expect` compara el valor como texto (cadenas sin comillas, booleanos `true` o `false`); `-lt` y `-gt` comparan enteros. Una clave inexistente es código 2.

### Critical endpoints — full detail

**`totals --json`** imprime exactamente esta forma. Para la raíz `tests/fixtures/basico` con `--now 2026-12-22T21:00:00Z --utc-offset-min -180` el resultado literal es:

```json
{"status":"ok","today":{"input":163,"output":96,"cache_creation":370,"cache_read":4130,"headline":629},"week":{"input":1664,"output":898,"cache_creation":4073,"cache_read":44934,"headline":6635},"usage_lines":10,"unique_ids":8,"bad_lines":2,"files":3}
```

Sin `--json` imprime una línea legible: `Hoy 629 · 7d 7 k`. Con `no_data`: `sin datos`, y también código 0.

**`probe`** imprime el struct `ProbeReport` de `src/ipc.rs`:

```rust
#[derive(Serialize)]
pub struct ProbeReport {
    pub pid: u32,
    pub rect: Rect,              // GetWindowRect, píxeles físicos
    pub visible: bool,           // IsWindowVisible
    pub topmost: bool,           // WS_EX_TOPMOST
    pub noactivate: bool,        // WS_EX_NOACTIVATE
    pub dpi: u32,                // GetDpiForWindow
    pub work: Rect,              // rcWork del monitor más cercano
    pub monitor: String,
    pub edge: String,            // "left" | "right" | "none", calculado desde rect y work
    pub inside_work: bool,
    pub private_ws_bytes: u64,   // PROCESS_MEMORY_COUNTERS_EX2.PrivateWorkingSetSize
    pub cpu_ms: u64,             // núcleo + usuario, GetProcessTimes
    pub cpu_delta_ms: u64,       // solo con la acción cpu; si no, 0
    pub app: AppReport,
}

/// Lo que la aplicación publica en <state-dir>\probe.json al recibir QUERY.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppReport {
    pub status: String,          // "loading" | "ok" | "no_data"
    pub today_text: String,      // línea principal tal como se dibuja
    pub week_text: String,       // línea secundaria tal como se dibuja
    pub panel_visible: bool,
    pub panel_lines: Vec<String>,
    pub dimmed: bool,
    pub opacity: u8,             // SourceConstantAlpha aplicada
    pub tray: bool,              // último NIM_ADD correcto y no eliminado
    pub tray_adds: u32,          // NIM_ADD correctos desde el inicio
    pub snapshots: u64,          // resúmenes recibidos
    pub scan_ms: u64,            // duración de la primera lectura
}
```

**Canal entre procesos.** Se usa un mensaje registrado y un fichero de respuesta, no `WM_COPYDATA`: la respuesta es síncrona y no hace falta una ventana receptora en la CLI.

1. `instance_id(state_dir)`: si `state_dir` es el directorio por defecto, `principal`; si no, los 16 dígitos hexadecimales de `fnv1a64` sobre la ruta absoluta en minúsculas, con `\` y sin `\` final.
2. Clase de ventana: `BurbujaTokens.Window.<id>`. Clase del panel: `BurbujaTokens.Panel.<id>`. Mutex: `Local\BurbujaTokens.<id>`.
3. `RegisterWindowMessageW("BurbujaTokens.Command.v1")` da el número de mensaje. `wParam` es el comando y `lParam` su dato.
4. La CLI llama a `SendMessageTimeoutW(hwnd, msg, comando, lparam, SMTO_ABORTIFHUNG, 5000, &mut result)`. La ventana devuelve `COMMAND_OK` (1); 0 es comando no atendido y da código 4; `COMMAND_FAILED` (2) es que lo intentó y falló, y da código 1.
5. Para `QUERY`, la ventana escribe `probe.json` (temporal más renombrado) **antes** de devolver 1; la CLI lo lee después. Si no puede escribirlo devuelve `COMMAND_FAILED` y sigue funcionando; la CLI no lee un `probe.json` anterior: termina con código 1. Solo se escribe cuando alguien lo pide.

| Comando | Valor | `lParam` | Efecto |
|---|---|---|---|
| `QUERY` | 1 | 0 | Publica `probe.json` |
| `SHOW` | 2 | 0 | Muestra la burbuja sin activarla |
| `HIDE` | 3 | 0 | Segundo plano |
| `QUIT` | 4 | 0 | Mismo camino que «Salir»; se responde antes de destruir (la ventana se manda a sí misma un `PostMessageW`) |
| `DRAG` | 5 | `pack_point(x, y)` | Recorre presionar, mover y soltar hasta que la esquina superior izquierda quede en `(x, y)`, y pega |
| `HOVER_ON` | 6 | 0 | Muestra el panel sin esperar los 300 ms |
| `HOVER_OFF` | 7 | 0 | Lo oculta |

`close`, `display-change` y `taskbar-created` envían los mensajes reales `WM_CLOSE`, `WM_DISPLAYCHANGE` y el registrado `TaskbarCreated`, para probar los manejadores auténticos.

```rust
pub fn pack_point(x: i32, y: i32) -> isize {
    ((i64::from(x) << 32) | i64::from(y as u32)) as isize
}
pub fn unpack_point(v: isize) -> (i32, i32) {
    ((v as i64 >> 32) as i32, v as i64 as u32 as i32)
}
```

La CLI llama también a `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` al empezar `probe`; sin eso Windows le daría coordenadas virtualizadas y los gates fallarían en pantallas escaladas.

---

## 6. Frontend Architecture

### Ventanas

| Ventana | Contenido | Origen del dato | Estilos |
|---|---|---|---|
| Burbuja | Dos líneas de texto en un círculo | `Summary` del hilo de datos | `WS_POPUP`; `WS_EX_LAYERED \| WS_EX_TOPMOST \| WS_EX_TOOLWINDOW \| WS_EX_NOACTIVATE` |
| Panel | Tabla de detalle | El mismo `Summary` | Los mismos más `WS_EX_TRANSPARENT`; se crea al mostrarse y se destruye al ocultarse |
| Icono de bandeja | Texto emergente y menú | El mismo `Summary` | `Shell_NotifyIconW`, versión 4 |

### Hilos y propiedad

```
hilo principal (UI)                               hilo "burbuja-datos"
  crea ventana, bucle GetMessageW                   Ledger + DirWatcher + Store
  posee GDI, bandeja, arrastre                      único que escribe state.json
        │  WorkerMsg::Position / Stop  ──────────▶  bandeja de entrada + evento
        ◀── PostMessageW(WM_APP_SUMMARY) ─────────  casilla con el último Summary
```

- El hilo de datos recibe `notify: Box<dyn Fn() + Send>`. La UI construye esa función capturando el `HWND` como `isize`; el hilo no conoce ventanas y se prueba sin ellas.
- El resumen viaja en una casilla compartida `Mutex<Option<Summary>>`, no como puntero en `lParam`: si se pierden o juntan mensajes, nada se fuga y la UI toma siempre el último.
- **Reentrada.** `TrackPopupMenu`, `SendMessageW`, `SetWindowPos` y `DestroyWindow` vuelven a entrar en `wndproc`. Por eso el estado de la UI es `App` con campos `Cell` y `RefCell`, se accede siempre como `&App` (nunca `&mut App`) desde `GWLP_USERDATA`, y ningún préstamo de `RefCell` sigue vivo durante una de esas llamadas.

### Flujo de mensajes de la burbuja

| Mensaje | Manejo |
|---|---|
| `WM_NCCREATE` | Guarda el puntero `*const App` de `lpCreateParams` en `GWLP_USERDATA` y delega en `DefWindowProcW` |
| `WM_LBUTTONDOWN` | `GetCursorPos`; `drag.press(cursor, esquina)`; `SetCapture`; oculta el panel |
| `WM_MOUSEMOVE` | Con arrastre: `drag.moved(cursor)` y, si devuelve un punto, mover. Sin arrastre: si no se sigue el ratón, `TrackMouseEvent(TME_LEAVE)` y `SetTimer(TIMER_HOVER, 300)` |
| `WM_LBUTTONUP` | `drag.release()` **antes** de `ReleaseCapture`; si hubo arrastre, `finish_drag()` |
| `WM_CAPTURECHANGED` | `drag.release()`; si aún había arrastre (captura robada), `finish_drag()`. Tras un `WM_LBUTTONUP` normal ya no queda nada y es inocuo |
| `WM_TIMER` (`TIMER_HOVER`) | `KillTimer`; si no se arrastra, muestra el panel |
| `WM_MOUSELEAVE` | `KillTimer`, oculta el panel, restaura la opacidad que toque |
| `WM_RBUTTONUP` | Oculta el panel y abre el menú de la burbuja |
| `WM_MOUSEACTIVATE` | Devuelve `MA_NOACTIVATE` |
| `WM_CLOSE` | Devuelve 0 sin hacer nada (Alt+F4 y cierres externos se ignoran) |
| `WM_DPICHANGED`, `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE` | Si no se arrastra, `relocate()`; si se arrastra, se atiende al soltar |
| `WM_APP_SUMMARY` (`WM_APP + 1`) | Toma el resumen; redibuja solo si cambian texto u opacidad |
| `WM_APP_TRAY` (`WM_APP + 2`) | Eventos de la bandeja |
| `WM_APP_QUIT` (`WM_APP + 3`) | `quit()` |
| `TaskbarCreated` (registrado) | `NIM_DELETE` y luego `NIM_ADD`: el Explorador se reinició |
| `WM_ENDSESSION` con `wParam` ≠ 0 | Detiene el hilo de datos y guarda; Windows se está cerrando |
| `WM_DESTROY` | Quita la bandeja, `PostQuitMessage(0)` |

`relocate()`: elige el monitor por nombre (`EnumDisplayMonitors` y `MONITORINFOEXW.szDevice`), o el primario si ya no existe; pide su DPI con `GetDpiForMonitor`; calcula `size = scale(72, dpi)` y `margin = scale(8, dpi)`; llama a `geometry::place`; redibuja y mueve. Si el monitor guardado falta, **no** sobrescribe la posición guardada, así vuelve a su sitio cuando se reconecta.

`finish_drag()`: monitor más cercano al centro de la ventana (`MonitorFromPoint`, `MONITOR_DEFAULTTONEAREST`), `geometry::snap` con su `rcWork`, mover de inmediato, y `WorkerMsg::Position`. Durante el arrastre la burbuja conserva su tamaño en píxeles; el nuevo DPI se aplica al soltar.

### Loading, empty, and error states

| Estado | Línea principal | Línea secundaria | Panel |
|---|---|---|---|
| `loading` | `…` | `leyendo` | No se muestra |
| `ok` | `format_tokens(hoy.headline())` | `7d ` + `format_tokens(semana.headline())` | Seis líneas |
| `ok` sin actividad | `0` | `7d 0` o el total de 7 días | Seis líneas |
| `no_data` | `sin datos`, con la fuente secundaria | vacía | Una línea: `Formato de registros no reconocido` |

---

## 7. Design System

### Colors

Tema único oscuro: la burbuja flota sobre cualquier fondo y no sigue el tema de Windows.

| Token | Valor | Uso |
|---|---|---|
| `FILL` | `#1F1E1D`, opacidad 94 % (alfa 240) | Relleno de burbuja y panel |
| `RING` | `#D97757`, opacidad 100 % | Anillo de 1,5 px |
| `TEXT` | `#FAF9F5` | Línea principal, valores del panel, `sin datos` |
| `TEXT_MUTED` | `#B8B4A9` | Línea secundaria, rótulos del panel |

**Contraste** (WCAG, calculado con los hex de arriba):

| Pareja | Relleno opaco | Relleno al 94 % sobre blanco puro (caso peor) | Mínimo |
|---|---|---|---|
| `TEXT` sobre `FILL` | 15,8:1 | 13,3:1 | 4,5:1 |
| `TEXT_MUTED` sobre `FILL` | 8,0:1 | 6,7:1 | 4,5:1 |
| `RING` sobre `FILL` | 5,3:1 | 4,5:1 | 3:1 |
| `RING` contra escritorio blanco / negro | 3,1:1 / 6,7:1 | — | 3:1 |

Atenuada al 55 %, sobre un escritorio blanco el texto principal baja a unos 3,3:1 y el secundario a unos 2,4:1. Es intencionado (dice «inactivo») y al pasar el ratón la burbuja recupera el 100 %.

### Typography

| Rol | Familia | Tamaño a 96 DPI | Peso |
|---|---|---|---|
| Principal | Segoe UI Semibold | 17 px | `FW_SEMIBOLD` (600) |
| Secundaria, panel y `sin datos` | Segoe UI | 11 px | `FW_NORMAL` (400) |

`CreateFontW` con altura `-scale(px, dpi)`, `ANTIALIASED_QUALITY` (gris; ClearType no sirve en superficies con alfa) y `DEFAULT_CHARSET`. Ambas fuentes vienen con Windows 11.

### Spacing, radius, elevation

Medidas a 96 DPI, siempre a través de `scale(px, dpi)`:

- Burbuja 72 × 72; margen al borde 8. Rectángulo del texto principal: `(0,18)-(72,42)`. Del secundario: `(0,42)-(72,58)`. De `sin datos`: `(0,28)-(72,44)`. Centrados en ambos ejes.
- Panel 232 × 136, radio 10, relleno interior 12, a 8 px del lado interior de la burbuja y centrado con ella en vertical, sin salir del área de trabajo.
- Panel, por filas de 18 px desde `y = 12`: cabecera y cuatro filas; la sexta línea ocupa `(12,108)-(220,124)`. Columnas: rótulo de `x = 12` a `118` (izquierda), Hoy de `118` a `168` (derecha), 7 días de `168` a `220` (derecha).
- Sin sombras.

Texto del panel, y también el de `panel_lines`, donde las columnas se unen con ` | `:

```text
 | Hoy | 7 días
Entrada | 1,0 M | 2,0 M
Salida | 200 k | 280 k
Escritura caché | 320 k | 1,3 M
Lectura caché | 45,0 M | 108 M
Actualizado 14:32
```

`Actualizado` es la hora local `HH:MM` de la última modificación vista en los registros, es decir, el momento al que corresponde la cifra.

### Motion

Ninguna animación: pegarse al borde, atenuarse y mostrar el panel son inmediatos. Cumple `prefers-reduced-motion` por construcción y evita temporizadores.

### Component style

Un punto oscuro y discreto con un aro cálido: números, no decoración. Sin logotipos ni recursos de marca de Anthropic. El icono de bandeja es el mismo aro sobre el mismo relleno, dibujado en memoria.

---

## 8. Authentication & Authorization

NOT APPLICABLE — herramienta local para una sola persona, sin cuentas, sesiones ni servidor. El límite de acceso es el del propio usuario de Windows.

---

## 9. BUILD ORDER

Instrucciones de construcción. Un paso cada vez y en orden.

### Reglas

1. Cada paso tiene `Do`, `Done when`, `Verify` y `Checkpoint`. Está hecho cuando su `Verify` termina con 0 **y** los anteriores también.
2. `Verify` se ejecuta entero en una sola llamada de shell. `Checkpoint` va después, nunca antes.
3. Si un paso se atasca, no empieces el siguiente: vuelve al tag anterior con `git reset --hard <tag>` y reintenta, o informa.
4. Los bloques precedidos por `<!-- paso-NN: ruta -->` son ficheros literales. No los copies a mano: `python scripts/extraer.py paso-NN` los escribe (y no pisa los que ya existan).
5. La última acción de cada `Do` es `cargo fmt`, que deja el código como exige el gate de formato.
6. Cada paso que crea un módulo añade su `pub mod nombre;` a `src/lib.rs`.
7. Las pruebas usan solo datos sintéticos. No copies, muestres ni resumas contenido de los registros reales.
8. `unsafe` va en bloques pequeños con un comentario `// SAFETY:`. En la edición 2024 también hacen falta dentro de un `unsafe fn`.
9. No declares campos, constantes ni funciones privadas antes del paso que los lee: `dead_code` es un error en el gate.
10. Los `Verify` que abren ventanas ponen una trampa `EXIT` que las cierra aunque algo falle, y las cierran también antes de compilar, porque Windows no deja reemplazar un `.exe` en uso. Ambas cosas las hace `scripts/cerrar_prueba.sh`, que nunca toca la burbuja de la usuaria.
11. Da 10 minutos de límite a la llamada de shell en el paso 11 y en §20.1: leen varias veces todos los registros reales y miden durante más de un minuto. Los demás pasos leen solo datos sintéticos pequeños; en ellos solo puede tardar la compilación.

### Step map

| # | Paso | Depende de | Toca | Gate |
|---|---|---|---|---|
| 1 | Esqueleto ejecutable | — | `src/lib.rs`, `src/main.rs`, `src/bin/burbuja-cli.rs`, `Cargo.lock` | ambos `--version` |
| 2 | Lector de líneas y parser | 1 | `src/line_reader.rs`, `src/usage.rs`, `src/calendar.rs`, `src/lib.rs`, `tests/parser.rs` | `cargo test --test parser` |
| 3 | Lógica pura: calendario, formato, geometría | 2 | `src/calendar.rs`, `src/format.rs`, `src/geometry.rs`, `src/lib.rs`, `tests/pure.rs` | `cargo test --test pure` |
| 4 | Lectura de registros y `totals` | 3 | `src/scan.rs`, `src/bin/burbuja-cli.rs`, `src/lib.rs`, `tests/scan.rs` | JSON literal de §5 y recuento en Python |
| 5 | Estado persistente | 4 | `src/state.rs`, `src/scan.rs`, `src/lib.rs`, `tests/state.rs` | `cargo test --test state` |
| 6 | Hilo de datos y vigilancia | 5 | `src/watch.rs`, `src/worker.rs`, `src/lib.rs`, `tests/worker.rs` | `cargo test --test worker` |
| 7 | Dibujo con alfa | 3, 6 | `src/render.rs`, `src/lib.rs`, `tests/render.rs`, `tests/gdi.rs` | `cargo test --test render --test gdi` |
| 8 | Ventana real, instancia única y `probe` | 6, 7 | `src/ipc.rs`, `src/app.rs`, `src/main.rs`, `src/bin/burbuja-cli.rs`, `src/lib.rs` | `probe` sobre la ventana |
| 9 | Arrastre, bordes y memoria de posición | 8 | `src/drag.rs`, `src/app.rs`, `src/lib.rs`, `tests/drag.rs` | `probe drag` |
| 10 | Panel, atenuación, menús y bandeja | 9 | `src/panel.rs`, `src/tray.rs`, `src/app.rs`, `src/lib.rs`, `tests/menu.rs` | `probe hover-on`, `hide`, `show` |
| 11 | Aceptación: totales reales, memoria, CPU, copia de prueba | 10 | `scripts/aceptacion.sh`, `scripts/instalar.sh` | `bash scripts/aceptacion.sh` |

---

#### Step 1 — Esqueleto ejecutable con los dos binarios

**Do**

Ejecuta `python scripts/extraer.py paso-01`, después `cargo generate-lockfile` (crea `Cargo.lock`) y `cargo fmt`. Crea:

- `src/lib.rs`, `src/main.rs`, `src/bin/burbuja-cli.rs` — literales, abajo
- `Cargo.lock` — lo genera cargo; instala las dependencias de §11 al compilar

<!-- paso-01: src/lib.rs -->
```rust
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
```

<!-- paso-01: src/main.rs -->
```rust
#![windows_subsystem = "windows"]

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("{}", burbuja::version_line("burbuja"));
            ExitCode::SUCCESS
        }
        None => ExitCode::SUCCESS,
        Some(_) => ExitCode::from(2),
    }
}
```

<!-- paso-01: src/bin/burbuja-cli.rs -->
```rust
use std::process::ExitCode;

const USAGE: &str = "uso: burbuja-cli --version | totals [opciones] | probe [accion] [opciones]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("{}", burbuja::version_line("burbuja-cli"));
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
```

**Done when**

- [ ] WHEN `burbuja.exe --version` se ejecuta con stdout redirigido THE SYSTEM SHALL imprimir `burbuja` y una versión de tres números, y salir con 0.
- [ ] WHEN `burbuja-cli.exe --version` se ejecuta THE SYSTEM SHALL imprimir `burbuja-cli` y una versión de tres números, y salir con 0.
- [ ] WHEN `burbuja-cli.exe` recibe una orden desconocida THE SYSTEM SHALL salir con código 2.
- [ ] WHEN se ejecutan `cargo fmt --check` y `cargo clippy` con avisos como errores THE SYSTEM SHALL salir con 0 en ambos.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                             # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings            # expect: exit 0
cargo build --release --locked                                # expect: exit 0
./target/release/burbuja.exe --version | grep -qE '^burbuja [0-9]+\.[0-9]+\.[0-9]+$'          # expect: exit 0
./target/release/burbuja-cli.exe --version | grep -qE '^burbuja-cli [0-9]+\.[0-9]+\.[0-9]+$'  # expect: exit 0
status=0; ./target/release/burbuja-cli.exe orden-desconocida || status=$?; test "$status" -eq 2  # 2 = uso
```

**Checkpoint**
```bash
git add -A && git commit -m "step 1: esqueleto"
git tag step-01-esqueleto
git ls-files --error-unmatch Cargo.lock      # expect: exit 0 — ya está versionado
```

---

#### Step 2 — Lector de líneas y parser en streaming

**Do**

Ejecuta `python scripts/extraer.py paso-02`. Crea:

- `src/line_reader.rs`, `src/usage.rs`, `src/calendar.rs` — literales, abajo
- `src/lib.rs` — añade los tres módulos
- `tests/parser.rs` — lo escribes tú con las pruebas de la tabla

`serde_json::from_reader` pide los bytes de uno en uno; con el búfer de 64 KB no son llamadas al sistema, pero la primera lectura de unos 380 MB será lenta, de segundos a decenas de segundos. Es lo esperado y ocurre una vez. No lo cambies por leer líneas enteras. Solo se guarda en memoria el texto de los campos declarados; el contenido de los mensajes va en claves ignoradas.

El orden de uso es siempre: `begin_line()`, `parse_line(&mut lector)`, `finish_line()`. Si `finish_line` devuelve `LineEnd::Eof`, la línea estaba incompleta: se descarta el resultado aunque fuera JSON válido y el desplazamiento no avanza.

<!-- paso-02: src/line_reader.rs -->
```rust
//! Adaptador que presenta una sola línea como si fuera un fichero completo.
//! Nunca reserva memoria: una línea de 5 MB pasa por el búfer de 64 KB del lector interno.

use std::io::{self, BufRead, Read};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineEnd {
    /// Aún no se ha llegado al final de la línea.
    Open,
    /// Terminó en '\n': la línea está completa.
    Newline,
    /// Se acabó el fichero sin '\n': la línea aún se está escribiendo.
    Eof,
}

pub struct LineReader<R: BufRead> {
    inner: R,
    end: LineEnd,
    consumed: u64,
}

impl<R: BufRead> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            end: LineEnd::Open,
            consumed: 0,
        }
    }

    /// Prepara la lectura de la línea siguiente.
    pub fn begin_line(&mut self) {
        self.end = LineEnd::Open;
        self.consumed = 0;
    }

    /// Descarta lo que quede de la línea. Devuelve cómo terminó y sus bytes, '\n' incluido.
    pub fn finish_line(&mut self) -> io::Result<(LineEnd, u64)> {
        while self.end == LineEnd::Open {
            let available = self.inner.fill_buf()?;
            if available.is_empty() {
                self.end = LineEnd::Eof;
                break;
            }
            let used = match available.iter().position(|byte| *byte == b'\n') {
                Some(index) => {
                    self.end = LineEnd::Newline;
                    index + 1
                }
                None => available.len(),
            };
            self.inner.consume(used);
            self.consumed += used as u64;
        }
        Ok((self.end, self.consumed))
    }
}

impl<R: BufRead> Read for LineReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.end != LineEnd::Open || buf.is_empty() {
            return Ok(0);
        }
        let available = self.inner.fill_buf()?;
        if available.is_empty() {
            self.end = LineEnd::Eof;
            return Ok(0);
        }
        let limit = available.len().min(buf.len());
        let newline = available[..limit].iter().position(|byte| *byte == b'\n');
        let copied = newline.unwrap_or(limit);
        buf[..copied].copy_from_slice(&available[..copied]);
        let used = if newline.is_some() { copied + 1 } else { copied };
        self.inner.consume(used);
        self.consumed += used as u64;
        if newline.is_some() {
            self.end = LineEnd::Newline;
        }
        Ok(copied)
    }
}
```

<!-- paso-02: src/usage.rs -->
```rust
//! Interpretación de una línea del registro. Serde ignora sin guardar toda clave no declarada.

use std::collections::VecDeque;
use std::fmt;
use std::io::{self, Read};
use std::marker::PhantomData;

use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::calendar::parse_rfc3339_ms;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub input: u64,
    pub output: u64,
    pub cache_creation: u64,
    pub cache_read: u64,
}

impl Counts {
    /// Cifra principal. La lectura de caché queda fuera a propósito.
    pub fn headline(&self) -> u64 {
        self.input + self.output + self.cache_creation
    }

    pub fn accumulate(&mut self, other: &Counts) {
        self.input += other.input;
        self.output += other.output;
        self.cache_creation += other.cache_creation;
        self.cache_read += other.cache_read;
    }

    /// Diferencia positiva, campo a campo.
    pub fn increase_over(&self, previous: &Counts) -> Counts {
        Counts {
            input: self.input.saturating_sub(previous.input),
            output: self.output.saturating_sub(previous.output),
            cache_creation: self.cache_creation.saturating_sub(previous.cache_creation),
            cache_read: self.cache_read.saturating_sub(previous.cache_read),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageRecord {
    pub id_hash: u64,
    pub unix_ms: i64,
    pub counts: Counts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineOutcome {
    Usage(UsageRecord),
    Ignored,
    Unrecognized,
    Malformed,
}

/// Campo que se lee. Un tipo inesperado no invalida la línea: se consume y queda como `Other`.
/// Así la decisión se toma al final, con `type` ya conocido, venga en el orden que venga.
#[derive(Default)]
enum Field<T> {
    /// Ausente o `null`.
    #[default]
    Absent,
    Value(T),
    Other,
}

impl<T> Field<T> {
    fn value(self) -> Option<T> {
        match self {
            Field::Value(value) => Some(value),
            Field::Absent | Field::Other => None,
        }
    }
}

/// Qué forma JSON acepta cada tipo; todo lo demás es `Other`.
trait Expected: Sized {
    fn from_text(_text: &str) -> Field<Self> {
        Field::Other
    }

    fn from_number(_number: u64) -> Field<Self> {
        Field::Other
    }

    fn from_map<'de, A: MapAccess<'de>>(mut map: A) -> Result<Field<Self>, A::Error> {
        while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
        Ok(Field::Other)
    }
}

impl Expected for String {
    fn from_text(text: &str) -> Field<Self> {
        Field::Value(text.to_owned())
    }
}

impl Expected for u64 {
    fn from_number(number: u64) -> Field<Self> {
        Field::Value(number)
    }
}

struct FieldVisitor<T>(PhantomData<T>);

impl<'de, T: Expected> Visitor<'de> for FieldVisitor<T> {
    type Value = Field<T>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("cualquier valor JSON")
    }

    fn visit_unit<E: Error>(self) -> Result<Self::Value, E> {
        Ok(Field::Absent)
    }

    fn visit_bool<E: Error>(self, _value: bool) -> Result<Self::Value, E> {
        Ok(Field::Other)
    }

    fn visit_i64<E: Error>(self, _value: i64) -> Result<Self::Value, E> {
        Ok(Field::Other) // serde_json solo lo usa con negativos
    }

    fn visit_u64<E: Error>(self, value: u64) -> Result<Self::Value, E> {
        Ok(T::from_number(value))
    }

    fn visit_f64<E: Error>(self, _value: f64) -> Result<Self::Value, E> {
        Ok(Field::Other)
    }

    fn visit_str<E: Error>(self, value: &str) -> Result<Self::Value, E> {
        Ok(T::from_text(value))
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        while seq.next_element::<IgnoredAny>()?.is_some() {}
        Ok(Field::Other)
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        T::from_map(map)
    }
}

impl<'de, T: Expected> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(FieldVisitor(PhantomData))
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawLine {
    #[serde(rename = "type")]
    kind: Field<String>,
    timestamp: Field<String>,
    message: Field<RawMessage>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawMessage {
    id: Field<String>,
    model: Field<String>,
    usage: Field<RawUsage>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct RawUsage {
    input_tokens: Field<u64>,
    output_tokens: Field<u64>,
    cache_creation_input_tokens: Field<u64>,
    cache_read_input_tokens: Field<u64>,
}

impl Expected for RawLine {
    fn from_map<'de, A: MapAccess<'de>>(map: A) -> Result<Field<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(map)).map(Field::Value)
    }
}

impl Expected for RawMessage {
    fn from_map<'de, A: MapAccess<'de>>(map: A) -> Result<Field<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(map)).map(Field::Value)
    }
}

impl Expected for RawUsage {
    fn from_map<'de, A: MapAccess<'de>>(map: A) -> Result<Field<Self>, A::Error> {
        Self::deserialize(MapAccessDeserializer::new(map)).map(Field::Value)
    }
}

/// Lee un único valor JSON hasta el final del lector. Solo devuelve `Err` por fallos de E/S.
pub fn parse_line<R: Read>(reader: R) -> io::Result<LineOutcome> {
    let mut json = serde_json::Deserializer::from_reader(reader);
    let parsed =
        Field::<RawLine>::deserialize(&mut json).and_then(|raw| json.end().map(|()| raw));
    match parsed {
        Ok(Field::Value(raw)) => Ok(classify(raw)),
        Ok(Field::Absent | Field::Other) => Ok(LineOutcome::Ignored),
        Err(error) if error.is_io() => Err(error.into()),
        Err(_) => Ok(LineOutcome::Malformed),
    }
}

fn classify(raw: RawLine) -> LineOutcome {
    if raw.kind.value().as_deref() != Some("assistant") {
        return LineOutcome::Ignored;
    }
    let Field::Value(message) = raw.message else {
        return LineOutcome::Unrecognized;
    };
    if matches!(&message.model, Field::Value(model) if model == "<synthetic>") {
        return LineOutcome::Ignored;
    }
    record(raw.timestamp, message).map_or(LineOutcome::Unrecognized, LineOutcome::Usage)
}

fn record(timestamp: Field<String>, message: RawMessage) -> Option<UsageRecord> {
    let usage = message.usage.value()?;
    Some(UsageRecord {
        id_hash: fnv1a64(message.id.value()?.as_bytes()),
        unix_ms: parse_rfc3339_ms(&timestamp.value()?)?,
        counts: Counts {
            input: usage.input_tokens.value()?,
            output: usage.output_tokens.value()?,
            cache_creation: zero_if_absent(usage.cache_creation_input_tokens)?,
            cache_read: zero_if_absent(usage.cache_read_input_tokens)?,
        },
    })
}

/// Ausente vale 0; presente con otro tipo es formato desconocido, no un 0 inventado.
fn zero_if_absent(field: Field<u64>) -> Option<u64> {
    match field {
        Field::Absent => Some(0),
        Field::Value(value) => Some(value),
        Field::Other => None,
    }
}

/// Ids recordados por fichero.
pub const WINDOW: usize = 64;

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Ventana acotada de ids ya contados en un fichero.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecentIds {
    entries: VecDeque<(u64, Counts)>,
}

impl RecentIds {
    pub fn from_entries(entries: impl IntoIterator<Item = (u64, Counts)>) -> Self {
        let mut entries: VecDeque<_> = entries.into_iter().collect();
        while entries.len() > WINDOW {
            entries.pop_front();
        }
        Self { entries }
    }

    /// Del más antiguo al más nuevo.
    pub fn entries(&self) -> impl Iterator<Item = &(u64, Counts)> {
        self.entries.iter()
    }

    /// Registra una aparición. Devuelve lo que hay que sumar y si el id es nuevo.
    pub fn observe(&mut self, id: u64, counts: Counts) -> (Counts, bool) {
        let known = self
            .entries
            .iter_mut()
            .rev()
            .find(|(seen, _)| *seen == id);
        if let Some((_, best)) = known {
            let extra = counts.increase_over(best);
            best.accumulate(&extra);
            return (extra, false);
        }
        if self.entries.len() == WINDOW {
            self.entries.pop_front();
        }
        self.entries.push_back((id, counts));
        (counts, true)
    }
}
```

<!-- paso-02: src/calendar.rs -->
```rust
//! Fechas sin dependencias: calendario civil gregoriano y RFC 3339. El paso 3 lo amplía.

pub const DAY_MS: i64 = 86_400_000;

/// Días desde 1970-01-01.
pub fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Inversa de `days_from_civil`: (año, mes, día).
pub fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// `AAAA-MM-DDTHH:MM:SS[.fracción](Z|±HH:MM)` a milisegundos Unix. `None` si no cumple.
pub fn parse_rfc3339_ms(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let punctuation = [(4, b'-'), (7, b'-'), (10, b'T'), (13, b':'), (16, b':')];
    if !text.is_ascii() || bytes.len() < 20 {
        return None;
    }
    if punctuation.iter().any(|(at, mark)| bytes[*at] != *mark) {
        return None;
    }
    let (year, month, day) = (digits(&text[0..4])?, digits(&text[5..7])?, digits(&text[8..10])?);
    let hour = digits(&text[11..13])?;
    let minute = digits(&text[14..16])?;
    let second = digits(&text[17..19])?;
    let days = days_from_civil(year, month, day);
    if civil_from_days(days) != (year, month, day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut rest = &text[19..];
    let mut millis = 0;
    if let Some(fraction) = rest.strip_prefix('.') {
        let length = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if length == 0 {
            return None;
        }
        let padded = format!("{:0<3}", &fraction[..length.min(3)]);
        millis = digits(&padded)?;
        rest = &fraction[length..];
    }
    let offset_minutes = parse_offset(rest)?;
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - offset_minutes * 60;
    Some(seconds * 1_000 + millis)
}

fn parse_offset(text: &str) -> Option<i64> {
    if text == "Z" {
        return Some(0);
    }
    if text.len() != 6 || &text[3..4] != ":" {
        return None;
    }
    let sign = match &text[0..1] {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    Some(sign * (digits(&text[1..3])? * 60 + digits(&text[4..6])?))
}

fn digits(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}
```

Pruebas de `tests/parser.rs` (el nombre de cada función es el de la tabla):

| Función | Entrada | Esperado |
|---|---|---|
| `orden_de_claves_indiferente` | `message` antes que `type` | `Usage` con los mismos `Counts` que en el orden habitual |
| `cache_ausente_vale_cero` | `usage` solo con `input_tokens` 3 y `output_tokens` 4 | `Usage`, `cache_creation` 0, `cache_read` 0 |
| `sintetico_y_usuario_se_ignoran` | modelo `<synthetic>`; `type` = `user` | `Ignored` ambos |
| `assistant_sin_usage` | `message` sin `usage` | `Unrecognized` |
| `otro_tipo_en_linea_ajena` | `{"message":"hola","type":"system"}`, `{"type":"user","timestamp":5,"message":[1,{"a":2}]}`, `{"type":7}`, `[1,2]` | `Ignored` en las cuatro |
| `otro_tipo_en_assistant` | `assistant` con `message` cadena (antes y después de `type`); con `input_tokens` `"3"`; con `cache_read_input_tokens` `"4"` | `Unrecognized` en todas |
| `cache_null_vale_cero` | `assistant` válida con `cache_read_input_tokens` `null` | `Usage`, `cache_read` 0 |
| `json_cortado` | `{"type":"assistant",` | `Malformed` |
| `linea_de_cinco_megas` | una línea `user` con una cadena de 5 000 000 de letras `x`, luego una línea `assistant` válida, a través de `BufReader::with_capacity(65_536, …)` | la primera `Ignored`; la segunda `Usage`; `finish_line` da para la primera su longitud exacta con `\n` |
| `ultima_linea_sin_salto` | JSON válido sin `\n` final | `finish_line` da `LineEnd::Eof` |
| `malformada_no_arrastra` | línea rota, luego línea válida | `Malformed` y después `Usage` |
| `duplicado_suma_diferencia` | `observe(1, {100,20,300,4000})` dos veces y luego con salida 25 | extras: completo, ceros, solo `output` 5 |
| `ventana_de_64` | 65 ids distintos y de nuevo el primero | el primero vuelve a ser nuevo |
| `fnv_conocido` | `b""` y `b"a"` | `0xcbf29ce484222325` y `0xaf63dc4c8601ec8c` |

**Done when**

- [ ] WHEN una línea `assistant` lleva las claves en cualquier orden THE SYSTEM SHALL extraer los mismos recuentos.
- [ ] WHEN un campo tiene un tipo inesperado THE SYSTEM SHALL devolver `Ignored` si la línea no es `assistant` y `Unrecognized` si lo es.
- [ ] WHEN una línea de 5 000 000 de caracteres precede a una válida THE SYSTEM SHALL ignorar la primera y contar la segunda con un búfer de 64 KB.
- [ ] WHEN el fichero termina sin `\n` THE SYSTEM SHALL marcar esa línea como `LineEnd::Eof`.
- [ ] WHEN una línea está malformada THE SYSTEM SHALL devolver `Malformed` y leer correctamente la siguiente.
- [ ] WHEN se repite un `message.id` con números mayores THE SYSTEM SHALL sumar solo la diferencia positiva por campo.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked --test parser                                 # expect: exit 0, 0 failed
cargo test --locked --test parser -- --list | grep -q '^linea_de_cinco_megas: test$'   # expect: exit 0 — la prueba existe
```

**Checkpoint**
```bash
git add -A && git commit -m "step 2: parser"
git tag step-02-parser
```

---

#### Step 3 — Lógica pura: calendario, formato y geometría

**Do**

Ejecuta `python scripts/extraer.py paso-03`. Crea o modifica:

- `src/format.rs` y `src/geometry.rs` — literales, abajo
- `src/calendar.rs` — añade al final el bloque de día local (y sus `use` arriba)
- `src/lib.rs` — añade `format` y `geometry`
- `tests/pure.rs` — pruebas de la tabla

<!-- paso-03: src/format.rs -->
```rust
//! Cifras cortas en español. Solo aritmética entera, redondeo al más cercano.

pub fn format_tokens(value: u64) -> String {
    match value {
        0..=999 => value.to_string(),
        1_000..=999_499 => format!("{} k", (value + 500) / 1_000),
        999_500..=99_949_999 => tenths((value + 50_000) / 100_000, "M"),
        99_950_000..=999_499_999 => format!("{} M", (value + 500_000) / 1_000_000),
        _ => tenths(value.saturating_add(50_000_000) / 100_000_000, "mil M"),
    }
}

fn tenths(value: u64, unit: &str) -> String {
    format!("{},{} {unit}", value / 10, value % 10)
}
```

<!-- paso-03: src/geometry.rs -->
```rust
//! Colocación de la burbuja y del panel. Coordenadas físicas de la pantalla virtual.

use serde::{Deserialize, Serialize};

pub const BUBBLE_PX: i32 = 72;
pub const MARGIN_PX: i32 = 8;
pub const PANEL_WIDTH_PX: i32 = 232;
pub const PANEL_HEIGHT_PX: i32 = 136;
pub const PANEL_GAP_PX: i32 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Left,
    Right,
}

/// Píxeles de diseño (96 DPI) a píxeles físicos, redondeando.
pub fn scale(px: i32, dpi: u32) -> i32 {
    (px * dpi as i32 + 48) / 96
}

fn vertical_range(size: i32, margin: i32, work: Rect) -> (i32, i32) {
    let min = work.top + margin;
    let max = (work.bottom - margin - size).max(min);
    (min, max)
}

/// Al soltar: borde lateral más cercano, altura conservada y encajada.
pub fn snap(top_left: Point, size: i32, margin: i32, work: Rect) -> (Edge, f64, Point) {
    let center = top_left.x + size / 2;
    let edge = if center - work.left <= work.right - center {
        Edge::Left
    } else {
        Edge::Right
    };
    let (min, max) = vertical_range(size, margin, work);
    let y = top_left.y.clamp(min, max);
    let vertical = if max > min {
        f64::from(y - min) / f64::from(max - min)
    } else {
        0.0
    };
    (edge, vertical, place(edge, vertical, size, margin, work))
}

/// Posición guardada a coordenadas. Cualquier valor fuera de rango vuelve a un sitio visible.
pub fn place(edge: Edge, vertical: f64, size: i32, margin: i32, work: Rect) -> Point {
    let fraction = if vertical.is_finite() {
        vertical.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let (min, max) = vertical_range(size, margin, work);
    let y = min + (fraction * f64::from(max - min)).round() as i32;
    let x = match edge {
        Edge::Left => work.left + margin,
        Edge::Right => work.right - margin - size,
    };
    Point { x, y }
}

/// Esquina del panel: lado interior de la burbuja, centrado con ella y dentro del área.
pub fn panel_origin(
    bubble: Rect,
    edge: Edge,
    width: i32,
    height: i32,
    gap: i32,
    work: Rect,
) -> Point {
    let x = match edge {
        Edge::Left => bubble.right + gap,
        Edge::Right => bubble.left - gap - width,
    };
    let centered = (bubble.top + bubble.bottom - height) / 2;
    let y = centered.clamp(work.top, (work.bottom - height).max(work.top));
    Point { x, y }
}
```

Añadido a `src/calendar.rs`:

```rust
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;

/// Días locales desde 1970-01-01.
pub type LocalDay = i64;

/// Desfase respecto a UTC en un instante dado, en minutos (Madrid en invierno: 60).
pub trait UtcOffset {
    fn offset_minutes(&self, unix_ms: i64) -> i64;
}

pub struct FixedOffset(pub i64);

impl UtcOffset for FixedOffset {
    fn offset_minutes(&self, _unix_ms: i64) -> i64 {
        self.0
    }
}

/// Zona de Windows, con el horario de verano que correspondía a cada instante.
pub struct WindowsLocal;

impl UtcOffset for WindowsLocal {
    fn offset_minutes(&self, unix_ms: i64) -> i64 {
        let utc = to_system_time(unix_ms);
        let mut local = to_system_time(0);
        // SAFETY: ambos punteros son válidos durante la llamada; null = zona actual.
        let ok = unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &utc, &mut local) };
        if ok == 0 {
            return 0;
        }
        (from_system_time(&local) - from_system_time(&utc)) / 60_000
    }
}

pub fn local_day(unix_ms: i64, offset: &dyn UtcOffset) -> LocalDay {
    (unix_ms + offset.offset_minutes(unix_ms) * 60_000).div_euclid(DAY_MS)
}

/// Instante UTC de la próxima medianoche local. Se corrige una vez por si cambia el desfase.
pub fn next_local_midnight_ms(now_ms: i64, offset: &dyn UtcOffset) -> i64 {
    let midnight = (local_day(now_ms, offset) + 1) * DAY_MS;
    let guess = midnight - offset.offset_minutes(now_ms) * 60_000;
    midnight - offset.offset_minutes(guess) * 60_000
}
```

Firmas que completas tú en el mismo fichero:

```rust
fn to_system_time(unix_ms: i64) -> SYSTEMTIME;      // vía civil_from_days; wDayOfWeek = (días + 4) mod 7
fn from_system_time(value: &SYSTEMTIME) -> i64;     // vía days_from_civil
pub fn format_day(day: LocalDay) -> String;         // "2026-12-22"
pub fn parse_day(text: &str) -> Option<LocalDay>;   // inversa estricta
pub fn format_hh_mm(unix_ms: i64, offset: &dyn UtcOffset) -> String;  // "14:32"
pub fn now_ms() -> i64;                             // SystemTime::now
pub fn timezone_key() -> String;                    // GetDynamicTimeZoneInformation: "<TimeZoneKeyName>|<Bias>|<StandardBias>|<DaylightBias>"
```

Pruebas de `tests/pure.rs`:

| Función | Entrada | Esperado |
|---|---|---|
| `rfc3339_a_ms` | `2026-12-22T00:00:00Z`; `2026-12-22T00:00:00.988Z`; `2026-12-22T01:00:00+01:00` | `1_797_897_600_000`; `1_797_897_600_988`; `1_797_897_600_000` |
| `rfc3339_rechaza` | `2026-02-30T00:00:00Z`, `2026-12-22`, cadena vacía, `2026-12-22T00:00:00` | `None` en las cuatro |
| `dia_local_cruza_medianoche` | desfase −180: `2026-12-22T03:00:00.000Z` y `2026-12-22T02:59:59.999Z` | `2026-12-22` y `2026-12-21` |
| `proxima_medianoche` | desfase −180, ahora `2026-12-22T21:00:00Z` | `2026-12-23T03:00:00Z` |
| `windows_local_es_plausible` | `WindowsLocal` en 24 instantes de 2026, uno cada 15 días | siempre entre −720 y 840 y múltiplo de 15 |
| `cifras` | 0, 999, 1 000, 850 000, 999 499, 999 500, 1 520 000, 3 600 000, 99 949 999, 99 950 000, 108 000 000, 999 500 000 | `0`, `999`, `1 k`, `850 k`, `999 k`, `1,0 M`, `1,5 M`, `3,6 M`, `99,9 M`, `100 M`, `108 M`, `1,0 mil M` |
| `escala` | `scale(72,96)`, `scale(72,144)`, `scale(8,120)` | 72, 108, 10 |
| `pega_al_mas_cercano` | área `(0,0,1920,1040)`, tamaño 72, margen 8: soltar en (500,300), (1500,−50), (1500,5000) | (8,300) izquierda; (1840,8) derecha; (1840,960) derecha |
| `monitor_a_la_izquierda` | área `(−1920,0,0,1040)`, soltar en (−100,500) | (−80,500) derecha |
| `posicion_imposible_se_encaja` | `place` derecha con vertical 5,0; −3,0; `NaN` en la primera área | y = 960; 8; 484 |
| `ida_y_vuelta` | para cada y de 8 a 960: `snap` y luego `place` con lo devuelto | la misma y |
| `panel_por_dentro` | burbuja `(1840,300,1912,372)` derecha y `(8,8,80,80)` izquierda, panel 232×136, hueco 8 | (1600,268) y (88,0) |

**Done when**

- [ ] WHEN un instante cae a un lado u otro de la medianoche local THE SYSTEM SHALL asignarlo a días distintos.
- [ ] WHEN se formatean los valores de la tabla THE SYSTEM SHALL producir exactamente las cadenas indicadas, con coma decimal.
- [ ] WHEN se suelta la burbuja en cualquier punto THE SYSTEM SHALL devolver una posición dentro del área de trabajo y pegada al borde lateral más cercano.
- [ ] WHEN la posición guardada es imposible o `NaN` THE SYSTEM SHALL devolver una posición visible.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked --test parser --test pure                     # expect: exit 0, 0 failed
cargo test --locked --test pure -- --list | grep -q '^posicion_imposible_se_encaja: test$'   # expect: exit 0
```

**Checkpoint**
```bash
git add -A && git commit -m "step 3: logica pura"
git tag step-03-logica-pura
```

---

#### Step 4 — Lectura de registros y `totals`

**Do**

Crea o modifica:

- `src/scan.rs` — recorrido y contabilidad
- `src/bin/burbuja-cli.rs` — orden `totals` de §5
- `src/lib.rs` — módulo `scan`
- `tests/scan.rs`

Las fixtures `tests/fixtures/**` ya están en el árbol (§19.6).

```rust
pub const RECENT_FILES_MS: i64 = 8 * DAY_MS;

pub struct ScanConfig<'a> {
    pub root: &'a Path,              // absoluta
    pub now_ms: i64,
    pub until_ms: Option<i64>,       // solo lo usa la CLI
    pub offset: &'a dyn UtcOffset,
    pub cancel: &'a AtomicBool,
}

#[derive(Debug)]
pub enum ScanError { RootMissing, Cancelled, Io(std::io::Error) }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DataStatus { Loading, Ok, NoData }

pub struct LogFile { pub path: PathBuf, pub relative: String, pub size: u64, pub mtime_ms: i64 }

/// Recursivo; omite en silencio lo que desaparezca o no se pueda abrir; no sigue enlaces.
pub fn walk_logs(root: &Path) -> Result<Vec<LogFile>, ScanError>;

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Ledger { /* files: BTreeMap<String, FileLedger>, days: BTreeMap<LocalDay, Counts>, contadores */ }

impl Ledger {
    /// Pone al día el recuento. Devuelve si algo cambió.
    pub fn refresh(&mut self, config: &ScanConfig) -> Result<bool, ScanError>;
    pub fn status(&self) -> DataStatus;                            // reglas de §4
    pub fn today_and_week(&self, today: LocalDay) -> (Counts, Counts);
    pub fn last_activity_ms(&self) -> Option<i64>;                 // mayor mtime visto
    pub fn file_count(&self) -> usize;
}

/// Raíz por defecto de §4.
pub fn default_root() -> Option<PathBuf>;

/// Forma JSON de `totals --json`; el orden de los campos es el contrato de §5.
#[derive(Serialize)]
pub struct TotalsReport {
    pub status: DataStatus, pub today: CountsReport, pub week: CountsReport,
    pub usage_lines: u64, pub unique_ids: u64, pub bad_lines: u64, pub files: usize,
}
#[derive(Serialize)]
pub struct CountsReport {
    pub input: u64, pub output: u64, pub cache_creation: u64, pub cache_read: u64, pub headline: u64,
}
```

Algoritmo de `refresh`:

1. `walk_logs`. Si la raíz no existe, `RootMissing`. Para tamaño y fecha usa `std::fs::metadata(ruta)`, **no** `DirEntry::metadata`: la entrada de directorio de NTFS puede ir retrasada mientras otro proceso tiene el fichero abierto.
2. Se omiten los ficheros con `mtime` anterior a `now_ms − RECENT_FILES_MS`.
3. Si algún fichero conocido tiene `size < offset`, se vacía el `Ledger` y se empieza de nuevo. Una sola vez por llamada; si vuelve a ocurrir, ese fichero se deja para el refresco siguiente.
4. Por cada fichero nuevo o con `size` o `mtime` distintos: abrir (`File::open` comparte lectura, escritura y borrado), `seek` a `offset`, `BufReader::with_capacity(65_536, …)`, y el bucle del paso 2. Un único búfer vivo a la vez. `cancel` se comprueba en cada línea.
5. Por cada `Usage` con `unix_ms ≤ until_ms`: `observe` y sumar el extra al día local de la línea si está entre hoy − 7 y hoy; los días fuera de ese rango cuentan en `usage_lines` y `unique_ids`, pero no en `days`. Las líneas en blanco las descarta `scan`, no `parse_line`: si `finish_line` dice que la línea ocupó 1 o 2 bytes, se ignora el resultado y solo avanza `offset`.
6. Aplicar la poda y el resto de reglas de §4.

`today_and_week`: hoy es `days[hoy]`; la semana, la suma de `days[hoy−6]` a `days[hoy]`.

Resultado esperado de `tests/fixtures/basico` con corte de día en 03:00Z (desfase −180), calculado a mano:

| Aportación | input | output | cache_creation | cache_read | Día local |
|---|---|---|---|---|---|
| `msg_a1` (3 líneas; la última con salida 25) | 100 | 25 | 300 | 4000 | hoy |
| `msg_a2` (medianoche exacta) | 10 | 7 | 0 | 50 | hoy |
| `msg_b1` (subagente) | 50 | 60 | 70 | 80 | hoy |
| `msg_c2` (sin campos de caché) | 3 | 4 | 0 | 0 | hoy |
| **Hoy** | **163** | **96** | **370** | **4130** | principal 629 |
| `msg_a3` (1 ms antes de medianoche) | 1000 | 200 | 3000 | 40000 | 2026-12-21 |
| `msg_a4` (primer instante de la ventana) | 1 | 2 | 3 | 4 | 2026-12-16 |
| `msg_c1` | 500 | 600 | 700 | 800 | 2026-12-20 |
| **7 días** | **1664** | **898** | **4073** | **44934** | principal 6635 |

Fuera del total: `msg_a5` (1 ms antes de la ventana), `msg_s1` (`<synthetic>`), la línea rota, `msg_b2` (sin `usage`) y `msg_c3` (última línea sin `\n`). Líneas `Usage`: 7 + 1 + 2 = 10. Ids: 8. `bad_lines`: 1 + 1 = 2.

Pruebas de `tests/scan.rs` (las que escriben usan `tempfile`):

| Función | Qué comprueba |
|---|---|
| `fixture_basica` | los números de la tabla |
| `corte_until` | con `until` = `2026-12-22T12:00:05.000Z`, hoy = 110, 27, 300, 4050 |
| `lectura_incremental` | añadir media línea no cambia nada; completarla suma una vez |
| `fichero_que_encoge` | truncar y reescribir da lo mismo que un `Ledger` nuevo |
| `fichero_borrado_conserva_dias` | tras borrar el fichero, los totales no cambian; si reaparece igual, tampoco |
| `ruta_larga` | un `.jsonl` a más de 300 caracteres de profundidad se cuenta (créalo con `std::fs` y ruta absoluta) |
| `formato_desconocido` | `tests/fixtures/desconocido` da `NoData` |
| `raiz_vacia_y_ausente` | vacía: `Ok` con ceros; inexistente: `RootMissing`, y la CLI imprime `no_data` |

**Done when**

- [ ] WHEN `totals --json` lee `tests/fixtures/basico` con el `--now` de §5 THE SYSTEM SHALL imprimir exactamente la línea literal de §5.
- [ ] WHEN se ejecuta `scripts/verificar_totales.py` sobre esa raíz THE SYSTEM SHALL obtener los mismos totales por un camino independiente y salir con 0.
- [ ] WHEN ninguna línea `assistant` tiene un `usage` reconocible THE SYSTEM SHALL informar `no_data`.
- [ ] WHEN un fichero crece, encoge o desaparece THE SYSTEM SHALL cumplir la tabla de coherencia de §4.
- [ ] WHEN `--now` no es una fecha válida THE SYSTEM SHALL salir con código 2.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
cargo test --locked --test scan -- --list | grep -q '^ruta_larga: test$'    # expect: exit 0
cargo build --release --locked                                    # expect: exit 0
./target/release/burbuja-cli.exe totals --root tests/fixtures/basico --now 2026-12-22T21:00:00Z --utc-offset-min -180 --json | grep -qxF '{"status":"ok","today":{"input":163,"output":96,"cache_creation":370,"cache_read":4130,"headline":629},"week":{"input":1664,"output":898,"cache_creation":4073,"cache_read":44934,"headline":6635},"usage_lines":10,"unique_ids":8,"bad_lines":2,"files":3}'   # expect: exit 0
python scripts/verificar_totales.py --cli target/release/burbuja-cli.exe --root tests/fixtures/basico --now 2026-12-22T21:00:00Z --utc-offset-min -180   # expect: exit 0
./target/release/burbuja-cli.exe totals --root tests/fixtures/desconocido --now 2026-12-22T21:00:00Z --json | grep -q '^{"status":"no_data"'   # expect: exit 0
status=0; ./target/release/burbuja-cli.exe totals --now ayer || status=$?; test "$status" -eq 2   # 2 = uso
```

Las fixtures se leen con `--now` fijo en 2026-12-22, y su `mtime` es el de la extracción, siempre posterior: el filtro de 8 días no las descarta.

**Checkpoint**
```bash
git add -A && git commit -m "step 4: lectura y totales"
git tag step-04-totales
```

---

#### Step 5 — Estado persistente

**Do**

Crea o modifica:

- `src/state.rs` — los structs literales de §4 y las funciones de abajo
- `src/scan.rs` — conversión entre `Ledger` y `State`
- `src/lib.rs` — módulo `state`
- `tests/state.rs`

```rust
// src/state.rs
pub fn default_state_dir() -> Option<PathBuf>;                       // %USERPROFILE%\.burbuja
/// None si falta, no se puede leer, no es JSON válido o el schema no es SCHEMA.
pub fn load(state_dir: &Path) -> Option<State>;
/// Crea el directorio, escribe state.json.tmp, sync_all y std::fs::rename sobre state.json.
pub fn save(state_dir: &Path, state: &State) -> std::io::Result<()>;

// src/scan.rs
impl Ledger {
    /// Ledger vacío si tz o root no coinciden con los actuales.
    pub fn from_state(state: &State, root: &str, tz: &str) -> Ledger;
    pub fn to_state(&self, root: &str, tz: &str, position: Option<Position>) -> State;
}
```

Escribe con `serde_json::to_writer` sobre un `BufWriter`; lee con `from_reader` sobre un `BufReader`. Los días cuya clave no se pueda interpretar con `parse_day` se descartan. `save` nunca escribe fuera de `state_dir`.

Pruebas de `tests/state.rs`: `ida_y_vuelta` (estado con posición, un fichero y dos días, igual tras guardar y cargar); `reanuda_sin_releer` (escanear `basico`, guardar, cargar, añadir una línea a una copia temporal: solo suma esa línea, y un id ya visto antes de guardar no se cuenta otra vez); `estado_corrupto` (bytes sin sentido y fichero vacío dan `None`); `otro_esquema` (`schema` 99 da `None`); `cambia_zona_conserva_posicion` (con otra `tz`, `from_state` da un `Ledger` vacío y `State::position` sigue disponible); `sin_temporal_tras_guardar` (no queda `state.json.tmp`); `sin_contenido_de_mensajes` (el texto guardado no contiene la palabra centinela `texto-sintetico` que llevan las fixtures).

**Done when**

- [ ] WHEN se guarda y se vuelve a cargar un estado THE SYSTEM SHALL obtener un valor idéntico.
- [ ] WHEN se reanuda desde un estado guardado THE SYSTEM SHALL leer solo los bytes nuevos y no recontar ids conocidos.
- [ ] WHEN el fichero está corrupto o tiene otro `schema` THE SYSTEM SHALL tratarlo como ausente, sin error fatal.
- [ ] WHEN cambia la zona horaria THE SYSTEM SHALL reconstruir los recuentos y conservar la posición.
- [ ] WHEN se guarda el estado THE SYSTEM SHALL no contener texto de los mensajes.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
cargo test --locked --test state -- --list | grep -q '^reanuda_sin_releer: test$'   # expect: exit 0
```

**Checkpoint**
```bash
git add -A && git commit -m "step 5: estado"
git tag step-05-estado
```

---

#### Step 6 — Hilo de datos y vigilancia de carpetas

**Do**

Crea o modifica `src/watch.rs`, `src/worker.rs`, `src/lib.rs` y `tests/worker.rs`.

```rust
// src/watch.rs
pub struct DirWatcher { /* dir: HANDLE, event: HANDLE, overlapped: Box<OVERLAPPED>, buffer: Box<[u32; 4096]>, armed: bool */ }

impl DirWatcher {
    /// CreateFileW(FILE_LIST_DIRECTORY, compartir lectura|escritura|borrado, OPEN_EXISTING,
    /// FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED) y primera petición.
    pub fn open(root: &Path) -> std::io::Result<DirWatcher>;
    /// Evento que se activa cuando hay cambios. Reinicio manual.
    pub fn event(&self) -> HANDLE;
    /// Recoge el resultado (GetOverlappedResult sin esperar) y vuelve a pedir.
    pub fn rearm(&mut self) -> std::io::Result<()>;
}
// Drop: CancelIoEx, GetOverlappedResult con bWait = TRUE, y solo entonces CloseHandle y liberar el búfer.

/// "\\?\" + ruta absoluta + NUL, en UTF-16. No añade el prefijo si ya está.
pub fn to_verbatim_wide(path: &Path) -> Vec<u16>;
```

`ReadDirectoryChangesW` se pide con `bWatchSubtree = 1` y el filtro `FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE`. **El contenido del búfer se ignora:** una notificación solo significa «refresca», y `Ledger::refresh` ya compara tamaño y fecha de unas decenas de ficheros. Así el desbordamiento (0 bytes o `ERROR_NOTIFY_ENUM_DIR`) no necesita camino propio, y basta un búfer de 16 KB, alineado a 4 bytes por ser `u32`.

```rust
// src/worker.rs
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Summary {
    pub status: DataStatus,
    pub today: Counts,
    pub week: Counts,
    pub activity_ms: Option<i64>,
    pub idle: bool,               // sin actividad durante dim_after_ms
    pub scan_ms: u64,
}

pub enum WorkerMsg { Position(Position), Stop }

pub struct WorkerConfig {
    pub root: PathBuf,
    pub state_dir: PathBuf,
    pub dim_after_ms: i64,        // 600_000
    pub refresh_min_ms: u64,      // 1_000
    pub rescan_ms: u64,           // 60_000
    pub save_ms: u64,             // 30_000
    pub timezone_key: String,
    pub offset: Box<dyn UtcOffset + Send>,
    pub clock: Box<dyn Fn() -> i64 + Send>,
}

pub struct Worker { /* shared: Arc<Shared>, thread: Option<JoinHandle<()>> */ }

impl Worker {
    pub fn start(config: WorkerConfig, saved: Option<State>, notify: Box<dyn Fn() + Send>) -> std::io::Result<Worker>;
    pub fn send(&self, message: WorkerMsg);        // encola y SetEvent
    pub fn latest(&self) -> Option<Summary>;       // copia de la casilla
    pub fn stop(&mut self);                        // cancel = true, Stop, SetEvent, join; idempotente
}
// Drop llama a stop().
```

`Shared` contiene `inbox: Mutex<Vec<WorkerMsg>>`, `latest: Mutex<Option<Summary>>`, `cancel: AtomicBool` y `wake: HANDLE` (evento de reinicio automático, guardado como `isize`). El hilo se crea con `std::thread::Builder`, nombre `burbuja-datos` y pila de 256 KB.

Bucle del hilo:

```text
publicar Loading; vigilante = DirWatcher::open(root).ok(); refrescar; publicar; guardar
repetir:
  si timezone_key() cambió → Ledger nuevo, refrescar
  espera = mínimo de: próximo rescan, próxima medianoche local, próxima atenuación,
           (si hay cambios pendientes) último refresco + refresh_min_ms,
           (si hay algo sin guardar) último guardado + save_ms
  WaitForMultipleObjects([wake, vigilante.event si existe], espera)
  wake       → procesar inbox: Position → recordar, marcar sin guardar; Stop → salir del bucle
  vigilante  → rearm(); pendiente = true; si rearm falla, soltar el vigilante
  si pendiente y pasó refresh_min_ms, o toca rescan o medianoche:
      si no hay vigilante, intentar abrirlo; refrescar; pendiente = false
  recalcular Summary; si difiere de la última, guardarla en la casilla y llamar a notify()
  si toca guardar → save()
al salir: save() si hay algo sin guardar
```

El vigilante se abre **antes** de la primera lectura: lo que se escriba durante ella deja el evento activo y provoca otro refresco. `RootMissing` da `NoData` y se reintenta en cada rescan. Un error de guardado no detiene nada: se reintenta en el siguiente plazo. La zona horaria se vuelve a mirar en cada vuelta del bucle, así que como máximo tarda `rescan_ms`.

Pruebas de `tests/worker.rs` (directorios de `tempfile`; esperas por sondeo de `latest()` con límite de 10 s): `detecta_linea_nueva` (con `rescan_ms` 60 000, para que solo pueda verlo el vigilante); `rescan_de_respaldo` (raíz inexistente al empezar, que se crea después, con `rescan_ms` 200); `cambio_de_dia` (reloj inyectado sobre `AtomicI64` que cruza la medianoche, `rescan_ms` 200: hoy pasa a 0 y la semana conserva el dato); `se_atenua` (reloj adelantado 11 minutos: `idle` verdadero); `parada_rapida` (`stop()` vuelve en menos de 2 s, también durante la primera lectura de un fichero sintético de 50 MB); `guarda_posicion_al_salir`.

**Done when**

- [ ] WHEN se añade una línea completa a un registro THE SYSTEM SHALL publicar un resumen nuevo en menos de 10 s sin depender del rescan.
- [ ] WHEN la raíz aparece después de arrancar THE SYSTEM SHALL detectarla en el siguiente rescan.
- [ ] WHEN el reloj cruza la medianoche local THE SYSTEM SHALL poner hoy a 0 y conservar la semana.
- [ ] WHEN pasan 10 minutos sin actividad THE SYSTEM SHALL publicar `idle = true` sin cambiar las cifras.
- [ ] WHEN se llama a `stop()` THE SYSTEM SHALL terminar el hilo en menos de 2 s y dejar guardada la última posición.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
cargo test --locked --test worker -- --list | grep -q '^detecta_linea_nueva: test$'   # expect: exit 0
```

**Checkpoint**
```bash
git add -A && git commit -m "step 6: hilo de datos"
git tag step-06-hilo-datos
```

---

#### Step 7 — Dibujo con alfa correcto

**Do**

Crea `src/render.rs`, `tests/render.rs` y `tests/gdi.rs`; añade el módulo a `src/lib.rs`. Usa `Summary` del paso 6. El fichero se prueba sin ventanas, mirando píxeles.

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb { pub r: u8, pub g: u8, pub b: u8 }

pub const FILL: Rgb = Rgb { r: 0x1F, g: 0x1E, b: 0x1D };
pub const RING: Rgb = Rgb { r: 0xD9, g: 0x77, b: 0x57 };
pub const TEXT: Rgb = Rgb { r: 0xFA, g: 0xF9, b: 0xF5 };
pub const TEXT_MUTED: Rgb = Rgb { r: 0xB8, g: 0xB4, b: 0xA9 };
pub const FILL_ALPHA: u8 = 240;          // 94 %
pub const OPACITY_FULL: u8 = 255;
pub const OPACITY_DIMMED: u8 = 140;      // 55 %

/// DIB de 32 bits, filas de arriba abajo, seleccionada en su propio DC de memoria.
pub struct Surface { /* dc: HDC, bitmap: HBITMAP, previous: HGDIOBJ, bits: *mut u32, width: i32, height: i32 */ }
impl Surface {
    pub fn new(width: i32, height: i32) -> Option<Surface>;
    pub fn pixels(&mut self) -> &mut [u32];      // 0xAARRGGBB premultiplicado; llama antes a GdiFlush
    pub fn dc(&self) -> HDC;
}
// Drop: SelectObject(previous), DeleteObject(bitmap), DeleteDC(dc).

/// Fuentes para un DPI. Se recrean solo cuando cambia el DPI. Drop: DeleteObject.
pub struct Fonts { pub main: HFONT, pub small: HFONT, pub dpi: u32 }
impl Fonts { pub fn new(dpi: u32) -> Option<Fonts>; }

#[derive(Clone, Copy)]
pub enum Align { Left, Center, Right }

pub fn draw_text(target: &mut Surface, font: HFONT, text: &str, area: Rect, align: Align, color: Rgb) -> bool;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BubbleText { pub main: String, pub small: String, pub main_is_small: bool }
pub fn bubble_text(summary: Option<&Summary>) -> BubbleText;            // tabla de estados de §6
pub fn panel_lines(summary: &Summary, offset: &dyn UtcOffset) -> Vec<String>;   // texto de §7

pub fn draw_bubble(target: &mut Surface, fonts: &Fonts, text: &BubbleText);
pub fn draw_panel(target: &mut Surface, fonts: &Fonts, lines: &[String]);

/// UpdateLayeredWindow con posición, tamaño y opacidad global.
pub fn present(hwnd: HWND, surface: &Surface, position: Point, opacity: u8) -> bool;
```

`Surface::new` usa `BITMAPINFOHEADER` con `biHeight = -height`, 1 plano, 32 bits, `BI_RGB`, y `CreateDIBSection`. `draw_panel` separa cada línea por ` | ` para repartirla en las columnas de §7.

**Forma con bordes suaves.** Una sola función sirve para el círculo (radio = mitad del lado) y para el panel (radio 10):

```rust
/// Rellena todo el lienzo: transparente fuera, anillo de `ring` px y relleno dentro.
pub fn fill_rounded(pixels: &mut [u32], width: i32, height: i32, radius: f32, ring: f32) {
    let (half_w, half_h) = (width as f32 / 2.0, height as f32 / 2.0);
    for y in 0..height {
        for x in 0..width {
            let qx = (x as f32 + 0.5 - half_w).abs() - (half_w - radius);
            let qy = (y as f32 + 0.5 - half_h).abs() - (half_h - radius);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
            let distance = outside + qx.max(qy).min(0.0) - radius; // < 0 dentro
            let shape = (0.5 - distance).clamp(0.0, 1.0);
            let inner = (0.5 - (distance + ring)).clamp(0.0, 1.0);
            let fill = inner * f32::from(FILL_ALPHA) / 255.0;
            let edge = shape - inner;
            let mix = |f: u8, r: u8| (f32::from(f) * fill + f32::from(r) * edge).round() as u32;
            let alpha = ((fill + edge) * 255.0).round() as u32;
            pixels[(y * width + x) as usize] = alpha << 24
                | mix(FILL.r, RING.r) << 16
                | mix(FILL.g, RING.g) << 8
                | mix(FILL.b, RING.b);
        }
    }
}
```

**Texto.** GDI escribe el color pero deja el alfa a 0, así que dibujar directamente en la superficie final abriría agujeros. Método obligatorio en `draw_text`:

1. Crear una `Surface` auxiliar del tamaño de `area`; nace a cero, es decir, negra.
2. `SelectObject` de la fuente, `SetBkMode(TRANSPARENT)`, `SetTextColor(0x00FFFFFF)` y `DrawTextW` con `DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_NOCLIP` más la alineación.
3. `GdiFlush`, y restaurar la fuente anterior.
4. Usar cada píxel auxiliar como cobertura (el mayor de sus tres canales) y componer sobre el destino, recortando a sus límites:

```rust
/// Compone `color` con cobertura 0..=255 sobre un píxel premultiplicado.
pub fn over(below: u32, color: Rgb, coverage: u32) -> u32 {
    let keep = 255 - coverage;
    let channel = |shift: u32, value: u8| {
        let under = (below >> shift) & 0xFF;
        ((u32::from(value) * coverage + under * keep + 127) / 255) << shift
    };
    channel(24, 255) | channel(16, color.r) | channel(8, color.g) | channel(0, color.b)
}
```

`present`: `BLENDFUNCTION` con `AC_SRC_OVER`, `SourceConstantAlpha = opacity`, `AC_SRC_ALPHA`; `ULW_ALPHA`; DC de pantalla nulo. En ventanas con `UpdateLayeredWindow` los píxeles de alfa 0 dejan pasar el ratón, así que solo el círculo recibe clics.

Pruebas de `tests/render.rs`: `centro_y_esquina` (72×72: centro con alfa 240, esquina `0`); `premultiplicado_valido` (en todo píxel de burbuja y panel, con texto, ningún canal supera el alfa); `anillo_presente` (el píxel `(0,36)` tiene rojo mayor que verde y verde mayor que azul, y alfa mayor que 128); `el_texto_se_ve` (tras `draw_bubble` con `1,5 M` hay píxeles con alfa ≥ 240 y rojo > 200 dentro de `(10,18)-(62,42)`, zona que el anillo no toca; sin texto, ninguno); `over_conocido` (`over(0, TEXT, 255)` = `0xFFFAF9F5`, `over(p, TEXT, 0)` = `p`); `textos_por_estado` (tabla de §6 con sus cadenas literales); `lineas_del_panel` (las seis líneas de §7 con los valores de `scripts/fixture_viva.py` y desfase fijo).

`tests/gdi.rs` contiene una única prueba, para que ninguna otra cree objetos GDI en el mismo proceso mientras cuenta: `sin_fugas_gdi` (500 ciclos de crear, dibujar y soltar no aumentan `GetGuiResources(…, GR_GDIOBJECTS)` en más de 5).

**Done when**

- [ ] WHEN se dibuja la burbuja THE SYSTEM SHALL dejar las esquinas con alfa 0 y el centro sin texto con alfa 240.
- [ ] WHEN se dibuja texto THE SYSTEM SHALL producir píxeles opacos del color del texto y mantener todo canal menor o igual que el alfa.
- [ ] WHEN el resumen es `NoData` THE SYSTEM SHALL producir `sin datos` y ninguna cifra.
- [ ] WHEN se repite el dibujo 500 veces THE SYSTEM SHALL no acumular objetos GDI.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
cargo test --locked --test render -- --list | grep -q '^premultiplicado_valido: test$'   # expect: exit 0
cargo test --locked --test gdi -- --list | grep -q '^sin_fugas_gdi: test$'   # expect: exit 0
```

**Checkpoint**
```bash
git add -A && git commit -m "step 7: dibujo"
git tag step-07-dibujo
```

---

#### Step 8 — Ventana real, instancia única y `probe`

**Do**

Crea o modifica `src/ipc.rs`, `src/app.rs`, `src/main.rs`, `src/bin/burbuja-cli.rs` y `src/lib.rs`. Desde aquí los gates abren ventanas de verdad: necesitan una sesión de escritorio iniciada y sin bloquear.

```rust
// src/ipc.rs
pub fn instance_id(state_dir: &Path) -> String;
pub fn window_class(id: &str) -> Vec<u16>;        // con NUL final, igual que las dos siguientes
pub fn panel_class(id: &str) -> Vec<u16>;
pub fn mutex_name(id: &str) -> Vec<u16>;
pub fn command_message() -> u32;                  // RegisterWindowMessageW, una vez (OnceLock)
pub const COMMAND_OK: isize = 1;
pub const COMMAND_FAILED: isize = 2;
pub enum ProbeError {
    NoAnswer,           // sin respuesta en 5 s, comando no atendido (0) o ventana desaparecida → código 4
    Failed(String),     // COMMAND_FAILED, probe.json ilegible o error de Win32 → código 1
}
/// Pide QUERY, lee probe.json y mide desde fuera la ventana y su proceso. Deja cpu_delta_ms en 0.
pub fn collect_report(hwnd: HWND, state_dir: &Path) -> Result<ProbeReport, ProbeError>;
// constantes QUERY..HOVER_OFF, pack_point, unpack_point, ProbeReport y AppReport: literales en §5
pub fn find_window(id: &str) -> Option<HWND>;     // FindWindowW; encuentra también ventanas ocultas
pub fn send(hwnd: HWND, message: u32, wparam: usize, lparam: isize) -> Option<isize>;  // SendMessageTimeoutW

// src/app.rs
pub struct Options { pub root: PathBuf, pub state_dir: PathBuf, pub dim_after_ms: i64 }

/// Vuelve al salir la aplicación, o al instante si ya había otra instancia.
pub fn run(options: Options) -> Result<(), String>;

struct App {
    hwnd: Cell<HWND>,
    state_dir: PathBuf,
    worker: RefCell<Option<Worker>>,
    summary: Cell<Option<Summary>>,
    position: RefCell<Position>,
    fonts: RefCell<Option<Fonts>>,
    surface: RefCell<Option<Surface>>,
    dpi: Cell<u32>,
    origin: Cell<Point>,
    drawn: RefCell<Option<(BubbleText, u8)>>,   // lo último dibujado: evita redibujar
    snapshots: Cell<u64>,
}
```

El paso 9 añade `drag: Cell<Drag>`. El paso 10 añade `instance: String`, `taskbar_created: u32`, `tray`, `panel` y el indicador de ratón encima, que es cuando empiezan a leerse. En este paso el identificador de instancia es una variable local de `run`. Lectores en este paso: `state_dir`, `summary` y `snapshots` en `QUERY`; `worker` al recibir resúmenes y al cerrar; `position` en `relocate()`; `fonts`, `surface`, `dpi`, `origin` y `drawn` al dibujar (`dpi` decide si hay que recrear las fuentes); `hwnd` en `present` y `quit()`.

Secuencia de `run`:

1. `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`, antes de cualquier otra llamada de ventana.
2. `CreateMutexW`. Si `GetLastError()` es `ERROR_ALREADY_EXISTS`: buscar la ventana durante un máximo de 5 s, enviarle `SHOW` y volver con `Ok`.
3. `std::fs::create_dir_all(state_dir)`, antes de crear la ventana: `QUERY` puede llegar antes del primer guardado. Si falla, `run` devuelve `Err` (código 1). Después `state::load`; posición guardada o, si no hay, borde derecho, vertical 0,4 y monitor primario.
4. `RegisterClassExW` (cursor `IDC_ARROW`, sin pincel) y `CreateWindowExW` con los estilos de §6, clase `window_class(id)`, título `Burbuja de Tokens`, pasando `*const App` en `lpParam`. `App` vive en un `Box` que `run` conserva hasta después del bucle.
5. `relocate()` y `ShowWindow(SW_SHOWNOACTIVATE)`: se ve `…` mientras lee.
6. `Worker::start`; la función de aviso hace `PostMessageW(hwnd, WM_APP_SUMMARY, 0, 0)`.
7. Bucle `GetMessageW` hasta 0. `GetMessageW` puede devolver −1: trátalo como fin con error.
8. `Worker::stop()`, soltar GDI y cerrar el mutex, en ese orden.

`wndproc` es `unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT`. Recupera `&App` de `GWLP_USERDATA`; si es nulo, `DefWindowProcW`. En este paso atiende `WM_NCCREATE`, `WM_APP_SUMMARY`, `WM_APP_QUIT`, `WM_CLOSE`, `WM_MOUSEACTIVATE`, `WM_DPICHANGED`, `WM_DISPLAYCHANGE`, `WM_SETTINGCHANGE`, `WM_ENDSESSION`, `WM_DESTROY` y los comandos `QUERY`, `SHOW`, `HIDE` y `QUIT`. Los demás comandos devuelven 0.

`quit()` llama a `DestroyWindow`; `WM_DESTROY` llama a `PostQuitMessage(0)`.

`src/main.rs` mantiene `--version` como primera comprobación, interpreta las opciones de §5 y convierte un `Err` de `run` en código 1. Sin argumentos usa `scan::default_root()` y `state::default_state_dir()`.

`ipc::collect_report` obtiene el proceso con `GetWindowThreadProcessId` y `OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ)`; la memoria con `K32GetProcessMemoryInfo` y un `PROCESS_MEMORY_COUNTERS_EX2` cuyo `cb` es su tamaño; la CPU con `GetProcessTimes` (unidades de 100 ns). `edge` se calcula comparando `rect` con `work` y `scale(8, dpi)`, sin preguntar a la aplicación. La CLI solo interpreta argumentos, envía la acción, llama a `collect_report` y evalúa las expectativas. `quit` no pide informe: abre el proceso con `SYNCHRONIZE` antes de enviar y espera con `WaitForSingleObject` hasta `--wait-ms`.

**Done when**

- [ ] WHEN se lanza `burbuja.exe` con registros sintéticos de hoy THE SYSTEM SHALL mostrar una ventana visible, por encima de las demás, no activable, dentro del área de trabajo, con `1,5 M` y `7d 3,6 M`.
- [ ] WHEN se añade consumo a un registro THE SYSTEM SHALL mostrar `1,6 M` en menos de 5 s.
- [ ] WHEN se lanza por segunda vez con el mismo directorio de estado THE SYSTEM SHALL terminar con 0 en menos de 10 s y dejar visible la ventana existente, aunque estuviera oculta.
- [ ] WHEN la ventana recibe `WM_CLOSE` THE SYSTEM SHALL seguir visible.
- [ ] WHEN se pide `quit` THE SYSTEM SHALL terminar el proceso, y un `probe` posterior SHALL salir con código 3.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
trap 'bash scripts/cerrar_prueba.sh' EXIT                         # si algo falla, no deja la ventana abierta
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
bash scripts/cerrar_prueba.sh                                     # expect: exit 0 — libera el .exe antes de compilar
cargo build --release --locked                                    # expect: exit 0
./target/release/burbuja.exe --version | grep -q '^burbuja '      # expect: exit 0 — sigue sin abrir ventana
python scripts/fixture_viva.py --reset --raiz target/pruebas/raiz --estado target/pruebas/estado
./target/release/burbuja.exe --root target/pruebas/raiz --state-dir target/pruebas/estado >/dev/null 2>&1 &
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 20000 --expect app.status=ok --expect app.today_text="1,5 M" --expect app.week_text="7d 3,6 M" --expect visible=true --expect topmost=true --expect noactivate=true --expect inside_work=true --expect edge=right
python scripts/fixture_viva.py --append --raiz target/pruebas/raiz
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 5000 --expect app.today_text="1,6 M" --expect app.week_text="7d 3,7 M"
./target/release/burbuja-cli.exe probe hide --state-dir target/pruebas/estado --expect visible=false
timeout 10 ./target/release/burbuja.exe --root target/pruebas/raiz --state-dir target/pruebas/estado   # expect: exit 0 — segunda instancia
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --expect visible=true
./target/release/burbuja-cli.exe probe close --state-dir target/pruebas/estado --expect visible=true
./target/release/burbuja-cli.exe probe quit --wait-ms 10000 --state-dir target/pruebas/estado          # expect: exit 0
status=0; ./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 500 || status=$?; test "$status" -eq 3   # 3 = no hay ventana
```

**Checkpoint**
```bash
git add -A && git commit -m "step 8: ventana y probe"
git tag step-08-ventana
```

---

#### Step 9 — Arrastre, bordes y memoria de posición

**Do**

Crea `src/drag.rs` y `tests/drag.rs`; modifica `src/app.rs` y `src/lib.rs`.

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drag {
    #[default]
    Idle,
    Pressed { cursor: Point, window: Point },
    Moving { cursor: Point, window: Point },
}

impl Drag {
    pub fn press(&mut self, cursor: Point, window: Point);
    /// Nueva esquina, o None si no se superó el umbral (o no hay nada agarrado).
    /// Se activa cuando |dx| >= threshold.x o |dy| >= threshold.y; después siempre devuelve Some.
    pub fn moved(&mut self, cursor: Point, threshold: Point) -> Option<Point>;
    /// Vuelve a Idle. true solo si de verdad se estaba moviendo.
    pub fn release(&mut self) -> bool;
    pub fn is_moving(&self) -> bool;
}
```

La esquina nueva es siempre `window + (cursor actual − cursor inicial)`, nunca un acumulado: así no hay deriva. `App` gana `drag: Cell<Drag>`. Umbral: `GetSystemMetrics(SM_CXDRAG)` y `SM_CYDRAG`.

Conecta los mensajes de ratón de §6, `relocate()` y `finish_drag()`. Para mover durante el arrastre usa `SetWindowPos` con `SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER`; no hace falta redibujar. `GetCursorPos` y no `lParam`: las coordenadas de cliente son relativas a una ventana que se está moviendo.

El comando `DRAG` llama a las mismas funciones que los mensajes reales: `press(centro, esquina)`, `moved(centro + destino − esquina)`, mover, `release()` y `finish_drag()`.

`finish_drag` guarda `Position` con el nombre del monitor y la envía al hilo de datos, que la escribe en el siguiente guardado o al salir.

Pruebas de `tests/drag.rs`: `clic_sin_mover` (`release` da `false`); `bajo_umbral` (3 px con umbral 4: `None`); `sin_deriva` (cien movimientos de ida y vuelta acaban en la esquina inicial); `soltar_dos_veces` (la segunda da `false`); `mover_sin_agarrar` (`None`).

**Done when**

- [ ] WHEN se suelta la burbuja en (100, 300) del monitor primario THE SYSTEM SHALL quedar pegada al borde izquierdo con su borde superior en 300.
- [ ] WHEN se suelta muy fuera de la pantalla en cualquier dirección THE SYSTEM SHALL quedar dentro del área de trabajo de un monitor.
- [ ] WHEN se cierra y se vuelve a lanzar THE SYSTEM SHALL reaparecer en el mismo borde y altura.
- [ ] WHEN el estado guardado nombra un monitor inexistente y una altura imposible THE SYSTEM SHALL aparecer dentro del área de trabajo.
- [ ] WHEN se pulsa y se suelta sin superar el umbral THE SYSTEM SHALL no moverse, ocultarse ni cerrarse.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
trap 'bash scripts/cerrar_prueba.sh' EXIT                         # si algo falla, no deja la ventana abierta
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
cargo test --locked --test drag -- --list | grep -q '^clic_sin_mover: test$'   # expect: exit 0
bash scripts/cerrar_prueba.sh                                     # expect: exit 0 — libera el .exe antes de compilar
cargo build --release --locked                                    # expect: exit 0
python scripts/fixture_viva.py --reset --raiz target/pruebas/raiz --estado target/pruebas/estado
./target/release/burbuja.exe --root target/pruebas/raiz --state-dir target/pruebas/estado >/dev/null 2>&1 &
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 20000 --expect app.status=ok
./target/release/burbuja-cli.exe probe drag 100000 300 --state-dir target/pruebas/estado --expect edge=right --expect inside_work=true
./target/release/burbuja-cli.exe probe drag -100000 -100000 --state-dir target/pruebas/estado --expect edge=left --expect inside_work=true
./target/release/burbuja-cli.exe probe drag 100 100000 --state-dir target/pruebas/estado --expect inside_work=true
./target/release/burbuja-cli.exe probe drag 100 300 --state-dir target/pruebas/estado --expect edge=left --expect rect.top=300 --expect visible=true
./target/release/burbuja-cli.exe probe display-change --state-dir target/pruebas/estado --expect edge=left --expect rect.top=300
./target/release/burbuja-cli.exe probe quit --wait-ms 10000 --state-dir target/pruebas/estado
./target/release/burbuja.exe --root target/pruebas/raiz --state-dir target/pruebas/estado >/dev/null 2>&1 &
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 20000 --expect edge=left --expect rect.top=300
./target/release/burbuja-cli.exe probe quit --wait-ms 10000 --state-dir target/pruebas/estado
python scripts/fixture_viva.py --reset --posicion-imposible --raiz target/pruebas/raiz --estado target/pruebas/estado
./target/release/burbuja.exe --root target/pruebas/raiz --state-dir target/pruebas/estado >/dev/null 2>&1 &
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 20000 --expect app.today_text="1,5 M" --expect edge=right --expect inside_work=true
./target/release/burbuja-cli.exe probe quit --wait-ms 10000 --state-dir target/pruebas/estado          # expect: exit 0 en todas
```

**Checkpoint**
```bash
git add -A && git commit -m "step 9: arrastre"
git tag step-09-arrastre
```

---

#### Step 10 — Panel, atenuación, menús y bandeja

**Do**

Crea `src/panel.rs`, `src/tray.rs` y `tests/menu.rs`; modifica `src/app.rs` y `src/lib.rs`.

```rust
// src/panel.rs
pub struct Panel { /* hwnd, lines; la superficie es local de show: Windows conserva los píxeles */ }
impl Panel {
    pub fn show(class: &[u16], lines: Vec<String>, bubble: Rect, edge: Edge, work: Rect, dpi: u32) -> Option<Panel>;
    pub fn lines(&self) -> &[String];
}
// Drop: DestroyWindow.

// src/tray.rs
pub const MENU_HIDE: u32 = 1;
pub const MENU_QUIT: u32 = 2;
pub const MENU_SHOW: u32 = 3;
pub const BUBBLE_MENU: [(u32, &str); 2] = [(MENU_HIDE, "Segundo plano"), (MENU_QUIT, "Salir")];
pub const TRAY_MENU: [(u32, &str); 2] = [(MENU_SHOW, "Mostrar burbuja"), (MENU_QUIT, "Salir")];

pub struct Tray { /* hwnd, icon: HICON, adds: u32, present: bool */ }
impl Tray {
    pub fn new(hwnd: HWND, dpi: u32) -> Tray;      // dibuja el icono y hace NIM_ADD + NIM_SETVERSION
    pub fn restore(&mut self);                     // NIM_DELETE (resultado ignorado) y NIM_ADD
    pub fn set_tip(&self, text: &str);             // NIM_MODIFY; como mucho 127 caracteres
    pub fn is_present(&self) -> bool;
    pub fn adds(&self) -> u32;
}
// Drop: NIM_DELETE y DestroyIcon.

/// Menú emergente; devuelve la opción elegida o None.
pub fn show_menu(hwnd: HWND, items: &[(u32, &str)], at: Point) -> Option<u32>;
```

- **Campos de `App`.** Añade `instance: String` (clase del panel), `taskbar_created: u32` (mensaje registrado), `tray: RefCell<Option<Tray>>`, `panel: RefCell<Option<Panel>>` y `hovering: Cell<bool>`.
- **Panel.** Se crea al mostrarse y se destruye al ocultarse; nunca se activa ni recibe ratón. Texto y medidas en §7, posición con `geometry::panel_origin`. Con `loading` no aparece. Si llega un resumen nuevo mientras se ve, se redibuja.
- **Opacidad.** 140 si `idle` y el ratón no está encima; 255 en cualquier otro caso. Cambia `SourceConstantAlpha`, no los píxeles. `HOVER_ON` cuenta como ratón encima.
- **Menú.** `CreatePopupMenu`, `AppendMenuW`, `SetForegroundWindow(hwnd)`, `TrackPopupMenu` con `TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON`, `PostMessageW(hwnd, WM_NULL, 0, 0)` y `DestroyMenu`. `SetForegroundWindow` y `WM_NULL` son imprescindibles: sin ellos el menú no se cierra al hacer clic fuera.
- **Bandeja.** Icono siempre presente, también con la burbuja visible. `uID` 1, `NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP`, `uCallbackMessage = WM_APP_TRAY`, y `NOTIFYICON_VERSION_4`. Con la versión 4 el suceso está en la palabra baja de `lParam`: `NIN_SELECT` (`WM_USER`) y `NIN_KEYSELECT` (`WM_USER + 1`) muestran la burbuja; `WM_CONTEXTMENU` abre `TRAY_MENU` en la posición del cursor. Texto emergente: `Burbuja de Tokens: 1,5 M hoy`, o `Burbuja de Tokens: sin datos`.
- **Icono.** Lado `GetSystemMetricsForDpi(SM_CXSMICON, dpi)`; `Surface` de ese tamaño, `fill_rounded` con radio de medio lado y anillo de 2 px, máscara monocroma de `CreateBitmap` a cero y `CreateIconIndirect`. Borra los dos mapas de bits después.
- **Segundo plano.** Oculta el panel y luego `ShowWindow(SW_HIDE)`. El hilo de datos sigue. Al mostrar: `SW_SHOWNOACTIVATE` y `SetWindowPos(HWND_TOPMOST, …)`. Si el icono no pudo crearse (`is_present()` falso), un segundo lanzamiento del `.exe` también la recupera.

`tests/menu.rs`: `menu_de_la_burbuja` y `menu_de_la_bandeja` comprueban identificadores, textos y orden de las dos constantes, y que no hay más opciones.

**Done when**

- [ ] WHEN el ratón permanece encima THE SYSTEM SHALL mostrar un panel con las seis líneas de §7, incluida `Lectura caché | 45,0 M | 108 M`, y ocultarlo al salir o al arrastrar.
- [ ] WHEN pasa el plazo sin actividad THE SYSTEM SHALL bajar la opacidad a 140 conservando las cifras, y volver a 255 con actividad nueva.
- [ ] WHEN se elige «Segundo plano» THE SYSTEM SHALL ocultar burbuja y panel manteniendo el icono de bandeja.
- [ ] WHEN llega `TaskbarCreated` THE SYSTEM SHALL volver a añadir el icono.
- [ ] WHEN se consultan los menús THE SYSTEM SHALL ofrecer exactamente «Segundo plano» y «Salir» en la burbuja, y «Mostrar burbuja» y «Salir» en la bandeja.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
trap 'bash scripts/cerrar_prueba.sh' EXIT                         # si algo falla, no deja la ventana abierta
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
cargo test --locked --test menu -- --list | grep -q '^menu_de_la_burbuja: test$'   # expect: exit 0
bash scripts/cerrar_prueba.sh                                     # expect: exit 0 — libera el .exe antes de compilar
cargo build --release --locked                                    # expect: exit 0
python scripts/fixture_viva.py --reset --raiz target/pruebas/raiz --estado target/pruebas/estado
./target/release/burbuja.exe --root target/pruebas/raiz --state-dir target/pruebas/estado --dim-after-secs 8 >/dev/null 2>&1 &
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 20000 --expect app.status=ok --expect app.tray=true --expect app.tray_adds=1
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 20000 --expect app.dimmed=true --expect app.opacity=140 --expect app.today_text="1,5 M"
./target/release/burbuja-cli.exe probe hover-on --state-dir target/pruebas/estado | grep -qF 'Lectura caché | 45,0 M | 108 M'   # expect: exit 0
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --expect app.panel_visible=true --expect app.opacity=255
./target/release/burbuja-cli.exe probe hover-off --state-dir target/pruebas/estado --expect app.panel_visible=false
./target/release/burbuja-cli.exe probe hover-on --state-dir target/pruebas/estado --expect app.panel_visible=true
./target/release/burbuja-cli.exe probe drag 100 300 --state-dir target/pruebas/estado --expect app.panel_visible=false --expect edge=left
./target/release/burbuja-cli.exe probe hover-off --state-dir target/pruebas/estado --expect app.opacity=140
python scripts/fixture_viva.py --append --raiz target/pruebas/raiz
./target/release/burbuja-cli.exe probe --state-dir target/pruebas/estado --wait-ms 5000 --expect app.today_text="1,6 M" --expect app.dimmed=false --expect app.opacity=255
./target/release/burbuja-cli.exe probe hide --state-dir target/pruebas/estado --expect visible=false --expect app.panel_visible=false --expect app.tray=true
./target/release/burbuja-cli.exe probe show --state-dir target/pruebas/estado --expect visible=true --expect topmost=true
./target/release/burbuja-cli.exe probe taskbar-created --state-dir target/pruebas/estado --expect app.tray=true --expect app.tray_adds=2
./target/release/burbuja-cli.exe probe quit --wait-ms 10000 --state-dir target/pruebas/estado          # expect: exit 0 en todas
```

El plazo de 8 s cuenta desde la fecha de modificación de los registros; por eso el gate no exige ver la burbuja sin atenuar al principio.

**Checkpoint**
```bash
git add -A && git commit -m "step 10: panel, menus y bandeja"
git tag step-10-bandeja
```

---

#### Step 11 — Aceptación: totales reales, memoria, CPU y copia de prueba

**Do**

Ejecuta `python scripts/extraer.py paso-11`. Crea:

- `scripts/aceptacion.sh` — mide el binario real, literal abajo
- `scripts/instalar.sh` — copia los dos `.exe` a la carpeta que se le diga, literal abajo

**En este paso `instalar.sh` se ejecuta solo con sus dos argumentos**, hacia `target/pruebas/instalacion`. Sin argumentos cierra la burbuja de la usuaria y escribe en su perfil: es la entrega de §12, posterior a §20.1.

Solo lee los registros reales; el estado de la prueba va a `target/pruebas/real`, que se borra antes de cada medición. La salida contiene números, nunca contenido.

**Si falla el gate de memoria:** no cambies el umbral, no llames a `EmptyWorkingSet` ni a `SetProcessWorkingSetSize` y no etiquetes el paso. Informa de `private_ws_bytes` tal cual, con lo que hayas averiguado, y que decida la usuaria.

<!-- paso-11: scripts/aceptacion.sh -->
```bash
#!/usr/bin/env bash
# Mide el binario de release. Escribe solo bajo target/pruebas.
set -euo pipefail
cd "$(dirname "$0")/.."

cli=./target/release/burbuja-cli.exe
app=./target/release/burbuja.exe
quieta=target/pruebas/estado
real=target/pruebas/real

trap 'bash scripts/cerrar_prueba.sh' EXIT # no dejar ventanas de prueba abiertas si algo falla
bash scripts/cerrar_prueba.sh

echo "== 1. Totales reales frente al recuento independiente"
python scripts/verificar_totales.py --cli target/release/burbuja-cli.exe

echo "== 2. Memoria con los registros reales, tras la lectura inicial"
rm -rf target/pruebas/real # sin estado previo: se mide siempre tras una lectura inicial completa
"$app" --state-dir "$real" >/dev/null 2>&1 &
"$cli" probe --state-dir "$real" --wait-ms 300000 --expect app.status=ok >/dev/null
sleep 10
"$cli" probe --state-dir "$real" --expect visible=true | tee target/pruebas/medicion-memoria.json
"$cli" probe --state-dir "$real" --wait-ms 0 --expect-gt private_ws_bytes=0 --expect-lt private_ws_bytes=10485760 >/dev/null
"$cli" probe quit --wait-ms 10000 --state-dir "$real" >/dev/null

echo "== 3. CPU en reposo durante 60 s, con registros que no cambian"
python scripts/fixture_viva.py --reset --raiz target/pruebas/raiz --estado "$quieta"
"$app" --root target/pruebas/raiz --state-dir "$quieta" >/dev/null 2>&1 &
"$cli" probe --state-dir "$quieta" --wait-ms 20000 --expect app.status=ok >/dev/null
sleep 5
"$cli" probe cpu --seconds 60 --wait-ms 0 --state-dir "$quieta" --expect-lt cpu_delta_ms=300 | tee target/pruebas/medicion-cpu.json

echo "== Aceptado"
```

<!-- paso-11: scripts/instalar.sh -->
```bash
#!/usr/bin/env bash
# Copia los binarios ya compilados. Repetible.
#   bash scripts/instalar.sh                  -> %USERPROFILE%\.burbuja\bin; cierra la burbuja normal
#   bash scripts/instalar.sh DESTINO ESTADO   -> prueba: cierra solo la burbuja de ese estado
set -euo pipefail
cd "$(dirname "$0")/.."

cierre=(probe quit --if-running --wait-ms 10000)
case "$#" in
  0) destino="$HOME/.burbuja/bin" ;;
  2)
    destino="$1"
    cierre+=(--state-dir "$2")
    ;;
  *)
    echo "uso: instalar.sh [DESTINO ESTADO]" >&2
    exit 2
    ;;
esac
mkdir -p "$destino"
# Windows no deja sobrescribir un .exe en uso: se cierra antes la burbuja que corresponda.
./target/release/burbuja-cli.exe "${cierre[@]}"
cp -f target/release/burbuja.exe target/release/burbuja-cli.exe "$destino/"
"$destino/burbuja.exe" --version
"$destino/burbuja-cli.exe" --version
echo "Copiado en $destino"
```

`probe cpu` toma `cpu_ms`, espera `--seconds`, vuelve a tomarlo y pone la diferencia en `cpu_delta_ms`. `--wait-ms 0` significa evaluar las expectativas una sola vez. Un binario compilado en el propio PC no lleva la marca de descarga, así que SmartScreen no debería intervenir; Defender puede analizarlo la primera vez.

**Done when**

- [ ] WHEN `verificar_totales.py` compara la CLI con su propio recuento de los registros reales y el mismo corte THE SYSTEM SHALL obtener diferencia 0 en los ocho contadores.
- [ ] WHEN la burbuja lleva 10 s en reposo tras leer los registros reales THE SYSTEM SHALL ocupar menos de 10 485 760 bytes de conjunto de trabajo privado.
- [ ] WHEN los registros no cambian durante 60 s THE SYSTEM SHALL gastar menos de 300 ms de CPU.
- [ ] WHEN se ejecuta `instalar.sh target/pruebas/instalacion target/pruebas/estado` THE SYSTEM SHALL dejar ambos binarios en esa carpeta y responder a `--version` desde allí.
- [ ] WHEN `instalar.sh` recibe un solo argumento THE SYSTEM SHALL salir con código 2 sin copiar ni cerrar nada.

**Verify**
```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
bash scripts/cerrar_prueba.sh                                     # expect: exit 0 — libera el .exe antes de compilar
cargo build --release --locked                                    # expect: exit 0
bash scripts/aceptacion.sh                                        # expect: exit 0, acaba en "== Aceptado"
bash scripts/instalar.sh target/pruebas/instalacion target/pruebas/estado   # expect: exit 0, imprime las dos versiones
status=0; bash scripts/instalar.sh target/pruebas/instalacion || status=$?; test "$status" -eq 2   # 2 = uso
```

**Checkpoint**
```bash
git add -A && git commit -m "step 11: aceptacion"
git tag step-11-aceptacion
```

### 9.1 Parity and cutover

NOT APPLICABLE — construcción desde cero, no se sustituye ningún sistema.

---

## 10. Environment Setup

### Prerequisites

| Herramienta | Versión | Comprobación |
|---|---|---|
| Windows 11 x64 con sesión de escritorio | — | `cmd //c ver` |
| Git Bash | la instalada | `git --version` |
| Python | la instalada, 3.11 o posterior; solo biblioteca estándar | `python --version` |
| VS Build Tools con «Desarrollo para el escritorio con C++» | ya instalado en este PC; aporta el enlazador | `cargo build` del paso 1 |
| Rust | §11; lo instala Bootstrap | `cargo --version` |

Rust encuentra el enlazador de MSVC por el registro de Visual Studio; no hace falta un «Developer Prompt».

### Accounts to create first

Ninguna.

### Environment variables

No se define ninguna variable propia ni hay `.env`. Los programas leen estas, que ya pone el sistema:

| Variable | Para qué | De dónde sale | Necesaria desde el paso | ¿Secreta? |
|---|---|---|---|---|
| `USERPROFILE` | Raíz por defecto de registros y estado | Windows | 4 | no |
| `CLAUDE_CONFIG_DIR` | Opcional: carpeta alternativa de Claude Code | La define quien la use | opcional | no |
| `HOME` | Ruta de cargo y de la copia final, en Git Bash | Git Bash (equivale a `USERPROFILE`) | 1 | no |
| `PATH` | Localizar `cargo` | Se amplía en cada bloque con `export PATH="$HOME/.cargo/bin:$PATH"` | 1 | no |

El instalador de Rust también añade esa carpeta al `PATH` del usuario, pero solo la ven las aplicaciones abiertas después. Por eso cada bloque repite el `export`.

### Files that must be committed

| Fichero | Por qué se versiona | Línea de excepción en `.gitignore` |
|---|---|---|
| `Cargo.lock` | Compilación reproducible con `--locked` | — ningún patrón lo ignora |
| `Cargo.toml`, `rust-toolchain.toml` | Definen dependencias y toolchain | — ningún patrón los ignora |
| `.gitignore`, `.gitattributes` | Gobiernan el propio repositorio | — ningún patrón los ignora |
| `CLAUDE.md`, `AGENTS.md`, `.claude/settings.json`, `.claude/rules/*`, `.claude/skills/*` | Configuración del agente | — solo se ignora `.claude/settings.local.json` |
| `scripts/*`, `tests/fixtures/**` | Los usan los gates | — ningún patrón los ignora |
| `blueprints/burbuja-tokens-blueprint.md` | Es la fuente de los bloques | — ningún patrón lo ignora |

### Bootstrap

**Cómo se materializan los ficheros de §19.** Cada uno aparece precedido por una línea `<!-- workspace: ruta -->` y dentro de un bloque cercado. La primera orden de Bootstrap extrae `scripts/extraer.py` de este mismo documento, y ese script escribe los demás. **Nunca sobrescribe:** lo que ya existe se deja igual, en particular `Cargo.toml`, `Cargo.lock` y el código. Para regenerar uno, bórralo antes.

**Por qué no hay ninguna orden de cargo aquí.** `Cargo.toml` declara una biblioteca y dos binarios cuyas fuentes nacen en el paso 1; antes, `cargo build` o `cargo generate-lockfile` fallarían por falta de `src/`. Bootstrap solo instala el toolchain y pregunta versiones, que no leen el manifiesto. No se usan `cargo new` ni `cargo init`.

Ejecuta este bloque desde la raíz del proyecto, entero y en una sola llamada. Se puede repetir.

```bash
set -e
# el orden importa: ficheros (con .gitignore) → repositorio → primer commit → toolchain
test -f blueprints/burbuja-tokens-blueprint.md   # expect: exit 0 — estamos en la raíz del proyecto

# 1. Sacar el extractor de este documento y, con él, los ficheros de §19 (omite los que ya existan)
python - <<'PY'
import pathlib
import re

destino = pathlib.Path("scripts/extraer.py")
if not destino.exists():
    texto = pathlib.Path("blueprints/burbuja-tokens-blueprint.md").read_text(encoding="utf-8")
    patron = r"^<!-- workspace: scripts/extraer\.py -->\n(`{3,})[^\n]*\n(.*?\n)\1$"
    bloque = re.search(patron, texto, re.M | re.S)
    if bloque is None:
        raise SystemExit("no se encuentra el bloque de scripts/extraer.py")
    destino.parent.mkdir(parents=True, exist_ok=True)
    destino.write_text(bloque.group(2), encoding="utf-8", newline="\n")
PY
python scripts/extraer.py workspace

# 2. Repositorio e identidad local genérica, solo si no hay otra
git rev-parse --git-dir >/dev/null 2>&1 || git init -b main
git config user.name >/dev/null || git config --local user.name "burbuja-builder"
git config user.email >/dev/null || git config --local user.email "burbuja@localhost"

# 3. Primer commit, solo si aún no hay ninguno. .gitignore ya está en su sitio
git rev-parse --verify --quiet HEAD >/dev/null || { git add -A && git commit -q -m "chore: scaffold"; }

# 4. Rust
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null 2>&1; then
  mkdir -p target/instaladores
  url=https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe
  curl -fsSL -o target/instaladores/rustup-init.exe "$url"
  curl -fsSL -o target/instaladores/rustup-init.exe.sha256 "$url.sha256"
  test "$(cut -c1-64 target/instaladores/rustup-init.exe.sha256)" = "$(sha256sum target/instaladores/rustup-init.exe | cut -c1-64)"
  ./target/instaladores/rustup-init.exe -y --default-toolchain none --profile minimal
fi
rustup toolchain install --no-self-update        # instala lo que pide rust-toolchain.toml; repetirlo no cambia nada
rustc -vV | grep -qx 'host: x86_64-pc-windows-msvc'   # expect: exit 0
cargo --version
cargo clippy --version
cargo fmt --version
```

Alternativa equivalente si `static.rust-lang.org` no responde: `winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements`, y repetir el bloque.

---

## 11. Dependencies

Único lugar del texto donde figuran versiones; los ficheros ejecutables de §19.6 llevan los mismos valores. Todas proceden del informe `stack-researcher` de esta sesión.

### Runtime

| Paquete | Versión | Fuente | Comprobado | Instalado por | Propósito |
|---|---|---|---|---|---|
| `windows-sys` | 0.101.0 | https://crates.io/api/v1/crates/windows-sys | 2026-12-23 | Paso 1: `Cargo.toml` de §19.6 + `cargo generate-lockfile` y `cargo build` | Declaraciones Win32. MSRV 1.85. Features sin compilar todavía; ver §20.2 |
| `serde` (feature `derive`) | 1.0.230 | https://crates.io/api/v1/crates/serde | 2026-12-23 | Paso 1, igual | Lectura tipada que descarta campos desconocidos |
| `serde_json` (feature `float_roundtrip`) | 1.0.157 | https://crates.io/api/v1/crates/serde_json | 2026-12-23 | Paso 1, igual | JSON en streaming y estado. La feature hace que `vertical` (`f64`) se lea exactamente como se escribió |

### Development

| Paquete | Versión | Fuente | Comprobado | Instalado por | Propósito |
|---|---|---|---|---|---|
| Rust (`rustc`, `cargo`) | 1.100.1 | https://static.rust-lang.org/dist/channel-rust-stable.toml | 2026-12-23 | §10 Bootstrap, `rustup toolchain install` | Compilador |
| `clippy` | 0.1.100 | https://static.rust-lang.org/dist/channel-rust-stable.toml | 2026-12-23 | §10 Bootstrap, componente de `rust-toolchain.toml` | Gate de avisos |
| `rustfmt` | 1.11.0 | https://static.rust-lang.org/dist/channel-rust-stable.toml | 2026-12-23 | §10 Bootstrap, componente de `rust-toolchain.toml` | Gate de formato |
| `rustup` | 1.29.4 (winget ofrece 1.29.3) | https://static.rust-lang.org/rustup/release-stable.toml | 2026-12-23 | §10 Bootstrap, `rustup-init.exe` | Gestor de toolchains. La URL sirve siempre la estable vigente |
| `tempfile` | 3.27.0 | https://crates.io/api/v1/crates/tempfile | 2026-12-23 | Paso 1: `[dev-dependencies]` | Directorios de prueba |

VS Build Tools 2026 está admitido como enlazador (https://doc.rust-lang.org/rustc/platform-support/windows-msvc.html, 2026-12-23) y ya estaba instalado.

### Deliberately not used

| Rechazado | En su lugar | Por qué |
|---|---|---|
| `tauri`, `wry`, `electron` | Win32 | Un webview multiplica la memoria |
| `windows` | `windows-sys` | No se usa COM; menos código generado |
| `tokio`, `notify` | un hilo y `ReadDirectoryChangesW` | Una sola espera no justifica un runtime |
| `chrono`, `time` | Win32 y `src/calendar.rs` | Windows ya conoce la zona |
| `clap` | análisis manual | Una docena de opciones; tamaño |
| `tray-icon`, `winit` | `Shell_NotifyIconW`, `CreateWindowExW` | Traen su propio bucle de eventos |
| `rusqlite` | un JSON atómico | Unos pocos KB |

---

## 12. Deployment Strategy

### Hosting

Local. `cargo build --release --locked` genera `target/release/burbuja.exe` y `target/release/burbuja-cli.exe`.

**Entrega, una vez §20.1 esté en verde** (no es un gate; hazla con el visto bueno de la usuaria, porque cierra su burbuja si está abierta y escribe en su perfil): `bash scripts/instalar.sh`, sin argumentos, los copia a `%USERPROFILE%\.burbuja\bin`. No hay instalador, acceso directo ni entrada en el registro. Se abre con doble clic; quien quiera puede anclar el `.exe` a Inicio.

### Environments

| Entorno | Estado | Registros | Instancia |
|---|---|---|---|
| Pruebas | `target/pruebas/estado`, `target/pruebas/real` | sintéticos, o los reales en solo lectura en el paso 11 | id derivado de la ruta |
| Uso normal | `%USERPROFILE%\.burbuja` | los reales | `principal` |

### CI/CD

NOT APPLICABLE como servicio — un repositorio local sin remoto. El equivalente es §20.1, que se ejecuta en este PC antes de cada copia.

### Release and rollback

Actualizar: recompilar, pasar §20.1 y repetir `bash scripts/instalar.sh`. Volver atrás: `git checkout <tag>`, recompilar y repetir. Unos minutos. Si `SCHEMA` cambió, el estado se reconstruye solo.

### Domain, DNS, TLS

NOT APPLICABLE — no hay servidor.

---

## 13. Testing Strategy

| Capa | Herramienta | Qué cubre | Dónde | Cuándo |
|---|---|---|---|---|
| Lógica pura | `cargo test` | Parser, calendario, formato, geometría, arrastre, menús | `tests/parser.rs`, `tests/pure.rs`, `tests/drag.rs`, `tests/menu.rs` | Cada paso |
| Integración con ficheros e hilos | `cargo test` + `tempfile` | Lectura incremental, estado, vigilancia | `tests/scan.rs`, `tests/state.rs`, `tests/worker.rs` | Cada paso |
| Píxeles | `cargo test` | Alfa, texto, fugas de GDI | `tests/render.rs`, `tests/gdi.rs` | Desde el paso 7 |
| Ventana real | `burbuja-cli probe` | Lo que Windows dice de la ventana, sin fiarse de la aplicación | Verify de los pasos 8 a 10 | Desde el paso 8 |
| Recuento independiente | Python | Totales por un camino distinto | `scripts/verificar_totales.py` | Pasos 4 y 11 |

### Critical flows to cover E2E

1. Registro nuevo → cifra nueva en pantalla (paso 8).
2. Arrastrar → pegar → cerrar → reabrir en el mismo sitio (paso 9).
3. Ocultar → recuperar (pasos 8 y 10).
4. Totales reales iguales por dos caminos (paso 11).

### Test data

Fixtures fijas en `tests/fixtures` y registros con fecha de hoy creados por `scripts/fixture_viva.py`. Todo es sintético. Las pruebas de `cargo test` usan directorios temporales propios y no dependen del orden. Los gates de ventana usan `--state-dir target/pruebas/estado`: otra clase, otro mutex y otro estado que la burbuja normal.

La comparación con registros reales es estable porque ambos programas reciben el mismo `--until`, 10 minutos anterior al inicio: lo que Claude Code escriba mientras tanto lleva una fecha posterior y no cuenta en ninguno.

### What is deliberately not tested

El tacto del arrastre, el aspecto en un segundo monitor con otro DPI y el clic real sobre la bandeja: necesitan una persona y están en la lista manual de §20.1.

---

## 14. Security & Secrets

| Asunto | Control | Dónde |
|---|---|---|
| Secretos | No existen. El programa nunca abre `.credentials.json`: `walk_logs` solo abre `*.jsonl` bajo `projects` | `src/scan.rs` |
| Red | Ninguna dependencia ni feature de red | `Cargo.toml`; gate en §20.1 |
| Datos personales | Se guardan contadores, hashes de id y rutas relativas de los registros (contienen nombres de carpetas de proyecto). Nunca texto de mensajes | `src/state.rs`, prueba `sin_contenido_de_mensajes` |
| Escritura | Solo en `--state-dir`; nada bajo `.claude` | `src/state.rs`, `src/ipc.rs` |
| Validación de entrada | Enteros sin signo y fechas estrictas; lo demás se descarta y se cuenta | `src/usage.rs` |
| Mensajes entre procesos | Solo del mismo escritorio y nivel de integridad; los comandos muestran, ocultan, mueven o cierran | `src/ipc.rs` |
| `unsafe` | Confinado según §3, con comentario `SAFETY` | revisión |
| Dependencias | Tres directas, versiones exactas y `Cargo.lock` | `Cargo.toml` |
| Registro de diagnóstico | No hay fichero de log. Los errores de la CLI citan rutas, no contenido | binarios |

SQL, XSS, CSRF, webhooks y cabeceras HTTP: NOT APPLICABLE, no hay servidor ni navegador. No se tratan datos de regímenes regulados; todo permanece en el PC de su dueña.

---

## 15. Accessibility

Objetivo: los criterios de WCAG 2.2 AA que tienen sentido en un elemento flotante de escritorio.

| Requisito | Cómo se cumple |
|---|---|
| Contraste | Ratios de §7. La atenuación baja del mínimo y se restaura al pasar el ratón |
| 2.5.7 Arrastre con alternativa | Arrastrar solo cambia el sitio; toda la información está disponible sin hacerlo |
| 2.5.8 Tamaño del objetivo | 72 px, muy por encima de 24 |
| Teclado | El icono de bandeja se alcanza con Win+B y responde a Intro y a la tecla de menú (`NIN_KEYSELECT`, `WM_CONTEXTMENU`) |
| Lector de pantalla | El texto emergente de la bandeja lleva la cifra de hoy. La burbuja no toma el foco por diseño |
| Movimiento | No hay animaciones |
| Color no exclusivo | «sin datos» es texto, no solo color |

Limitación aceptada: el panel depende del ratón. Los mismos totales se obtienen con `burbuja-cli totals`.

### Verification

```bash
./target/release/burbuja-cli.exe totals     # expect: exit 0 — la información, en texto y sin ratón
```

---

## 16. Observability & Cost

### Instrumentation

| Señal | Herramienta | Qué recoge | Quién la mira |
|---|---|---|---|
| Estado vivo | `burbuja-cli probe` | Todo `ProbeReport` | Mantenedor |
| Calidad de lectura | `bad_lines` en `totals --json` | Líneas que el parser no entendió | Mantenedor, si aparece «sin datos» |
| Errores visibles | «sin datos» en la propia burbuja | Cambio de formato o raíz ausente | Usuaria |

No hay telemetría.

### The metrics that matter for this project

| Métrica | Objetivo | Actuar si |
|---|---|---|
| `private_ws_bytes` en reposo | < 10 485 760 | lo supera |
| CPU en 60 s de reposo | < 300 ms | la supera |
| Diferencia con el recuento independiente | 0 | es distinta de 0 |
| Primera lectura (`app.scan_ms`) | sin objetivo; son unos 383 MB | supera 60 000 |

### Health check

`burbuja-cli probe --expect app.status=ok`: comprueba que la ventana existe, responde y tiene datos.

### Cost model

**Coste mensual estimado: 0.** Sin servicios, licencias ni red.

---

## 17. Model Routing

NOT APPLICABLE — este proyecto no llama a ningún LLM en tiempo de ejecución; solo cuenta tokens ya registrados.

---

## 18. Skills to Use During Build

NOT APPLICABLE — ninguna skill del registro del plugin cubre Win32 ni Rust, y las de diseño y navegador están pensadas para interfaces web. El diseño literal está en §7 y las piezas difíciles en los pasos. La única skill del proyecto es `revisar-formato` (§19.4) y viaja en el propio repositorio, sin instalación.

---

## 19. Agent Workspace

Todos los bloques marcados `<!-- workspace: … -->` los escribe Bootstrap (§10). No hay carpeta de comandos: un agente autónomo no los teclea.

### 19.1 `CLAUDE.md`

<!-- workspace: CLAUDE.md -->
````markdown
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
````

### 19.2 `AGENTS.md`

<!-- workspace: AGENTS.md -->
````markdown
# Burbuja de Tokens — instrucciones para agentes

Burbuja nativa de Windows 11, en Rust y Win32, que muestra los tokens de Claude Code usados hoy y en 7 días.

## Commands

Git Bash, desde la raíz. Antes, en cada shell nueva: `export PATH="$HOME/.cargo/bin:$PATH"`.

- Compilar: `cargo build --release --locked`
- Formato: `cargo fmt --check`
- Avisos: `cargo clippy --all-targets --locked -- -D warnings`
- Pruebas: `cargo test --locked`
- Aceptación completa: `bash scripts/aceptacion.sh`

## Non-negotiable

1. Total = entrada + salida + escritura de caché; la lectura de caché va aparte.
2. Formato no reconocido: «sin datos», nunca una cifra dudosa.
3. Sin red, sin credenciales, sin escribir bajo `%USERPROFILE%\.claude`.
4. Solo datos sintéticos en pruebas; nunca contenido de registros reales.
5. Pruebas con ventana, siempre con `--state-dir` propio.

El orden de construcción está en `blueprints/burbuja-tokens-blueprint.md`, §9. Arquitectura, fronteras y diseño: `CLAUDE.md`, que es la referencia.
````

### 19.3 `.claude/settings.json`

<!-- workspace: .claude/settings.json -->
```json
{
  "permissions": {
    "allow": [
      "Bash(set -e)",
      "Bash(export PATH=\"$HOME/.cargo/bin:$PATH\")",
      "Bash(test:*)",
      "Bash(sleep:*)",
      "Bash(cargo fmt:*)",
      "Bash(cargo generate-lockfile)",
      "Bash(cargo check:*)",
      "Bash(cargo build:*)",
      "Bash(cargo clippy:*)",
      "Bash(cargo test:*)",
      "Bash(cargo tree:*)",
      "Bash(cargo --version)",
      "Bash(rustc -vV)",
      "Bash(./target/release/burbuja.exe:*)",
      "Bash(timeout 10 ./target/release/burbuja.exe:*)",
      "Bash(./target/release/burbuja-cli.exe:*)",
      "Bash(python scripts/extraer.py:*)",
      "Bash(python scripts/fixture_viva.py:*)",
      "Bash(python scripts/verificar_totales.py:*)",
      "Bash(bash scripts/aceptacion.sh)",
      "Bash(bash scripts/instalar.sh target/pruebas/instalacion target/pruebas/estado)",
      "Bash(bash scripts/instalar.sh target/pruebas/instalacion)",
      "Bash(bash scripts/cerrar_prueba.sh)",
      "Bash(trap 'bash scripts/cerrar_prueba.sh' EXIT)",
      "Bash(git status:*)",
      "Bash(git diff:*)",
      "Bash(git log:*)",
      "Bash(git ls-files:*)",
      "Bash(git check-ignore:*)",
      "Bash(git rev-list:*)",
      "Bash(git add -A)",
      "Bash(git commit -m:*)",
      "Bash(git tag:*)"
    ],
    "deny": [
      "Read(~/.claude/.credentials.json)",
      "Read(~/.claude/projects/**)",
      "Bash(git push:*)",
      "Bash(cargo publish:*)"
    ]
  }
}
```

`instalar.sh` sin argumentos no está preaprobado a propósito: es la entrega real (§12). La denegación sobre `projects` afecta a la lectura por el agente, no a los programas del proyecto, que solo emiten contadores. Las reglas `deny` disuaden; no son un aislamiento.

### 19.4 Project skills — `.claude/skills/<name>/SKILL.md`

| Skill | Se activa con | Qué hace |
|---|---|---|
| `revisar-formato` | «sale sin datos», «los totales no cuadran» | Diagnostica un cambio de formato sin leer contenido |

<!-- workspace: .claude/skills/revisar-formato/SKILL.md -->
````markdown
---
name: revisar-formato
description: Diagnostica un cambio de formato en los registros de Claude Code. Úsala cuando la burbuja muestre «sin datos», cuando los totales parezcan mal o cuando verificar_totales.py informe de diferencias.
---

# Revisar formato

## Cuándo

La burbuja dice «sin datos», `bad_lines` crece, o la CLI y el script de Python no coinciden.

## Pasos

1. `./target/release/burbuja-cli.exe totals --json` y mira `status`, `usage_lines` y `bad_lines`.
2. `python scripts/verificar_totales.py --cli target/release/burbuja-cli.exe`. Si Python cuenta y la CLI no, el fallo está en `src/usage.rs` o `src/scan.rs`. Si ninguno cuenta, cambió el formato.
3. Si cambió, pide a la usuaria los **nombres de las claves** nuevas, sin valores ni textos. No abras registros reales.
4. Añade una fixture sintética con la forma nueva, una prueba que falle, y cambia `classify` y el script de Python por separado.
5. Si cambia lo que cuenta una línea, sube `SCHEMA` en `src/state.rs`.

## Verificar

```bash
cargo test --locked   # expect: exit 0, 0 failed
```

## No hagas

- Copiar líneas reales a `tests/`.
- Relajar la regla de «sin datos» para que salga una cifra.
````

### 19.5 `.claude/rules/*.md`

| Fichero | `paths` | Cubre |
|---|---|---|
| `.claude/rules/datos.md` | lectura, calendario, estado, pruebas | conteo y coherencia |
| `.claude/rules/win32.md` | ventanas, dibujo, bandeja, vigilancia | trampas de Win32 |

<!-- workspace: .claude/rules/datos.md -->
````markdown
---
paths:
  - "src/line_reader.rs"
  - "src/usage.rs"
  - "src/calendar.rs"
  - "src/scan.rs"
  - "src/state.rs"
  - "src/worker.rs"
  - "tests/**"
---

# Datos

- Nunca acumules una línea entera: hay líneas de casi 5 MB. Todo pasa por `LineReader`.
- El desplazamiento avanza solo tras un `\n`. Una última línea sin él no se cuenta.
- `message` puede ir antes que `type`: no filtres por orden.
- Un campo con otro tipo no es una línea malformada: `Ignored` si no es `assistant`, `Unrecognized` si lo es.
- Deduplica por `message.id` dentro del fichero; una repetición suma solo la diferencia positiva.
- Tamaño y fecha con `std::fs::metadata(ruta)`, no con `DirEntry::metadata`.
- Un fichero que desaparece no resta. Uno que encoge obliga a reconstruir.
- Un fichero que falla al abrirse se omite; nunca detiene la lectura.
- Fixtures sintéticas, con la palabra centinela `texto-sintetico` donde haya texto.
````

<!-- workspace: .claude/rules/win32.md -->
````markdown
---
paths:
  - "src/app.rs"
  - "src/panel.rs"
  - "src/tray.rs"
  - "src/render.rs"
  - "src/watch.rs"
  - "src/ipc.rs"
---

# Win32

- `TrackPopupMenu`, `SetWindowPos`, `SendMessageW` y `DestroyWindow` reentran en `wndproc`: ningún préstamo de `RefCell` abierto al llamarlas.
- Suelta el estado de arrastre antes de `ReleaseCapture`: provoca `WM_CAPTURECHANGED`.
- GDI deja el alfa a 0: el texto se dibuja en una máscara y se compone con `over`.
- Todo píxel va premultiplicado; ningún canal supera el alfa.
- `SelectObject(previo)` antes de `DeleteObject`.
- Cancela la E/S solapada y espera su fin antes de liberar el búfer.
- Las rutas que van a Win32 directo pasan por `to_verbatim_wide`.
- `HWND` es un puntero y no es `Send`: al hilo de datos llega una función de aviso.
- `WM_CLOSE` se ignora; solo `quit()` destruye la ventana.
````

### 19.6 Verify-critical config and local infrastructure

| Fichero | Verify que lo necesitan | Resolución o entorno | Exclusión de `blueprints/` |
|---|---|---|---|
| `Cargo.toml` | todos | features de `windows-sys` declaradas; `lib` y `bin` con rutas explícitas | `exclude = ["/blueprints"]`; cargo compila solo las rutas declaradas |
| `rust-toolchain.toml` | todos | canal y componentes | n/a — rustup solo busca este nombre hacia arriba |
| `.gitignore`, `.gitattributes` | Checkpoints | — | n/a — el blueprint se versiona a propósito |
| `scripts/extraer.py` | 1, 2, 3, 11 | biblioteca estándar | n/a — lee un único fichero por su ruta |
| `scripts/verificar_totales.py` | 4, 11 | lee `CLAUDE_CONFIG_DIR` y `USERPROFILE` del entorno de Windows | n/a — recorre solo `--root` |
| `scripts/fixture_viva.py` | 8, 9, 10, 11 | biblioteca estándar; se niega a salir de `target/` | n/a — escribe solo en `target/` |
| `scripts/cerrar_prueba.sh` | 8, 9, 10, 11 | ninguna | n/a — no recorre carpetas |
| `tests/fixtures/**` | 4, 5 | datos | n/a |

`cargo fmt`, `cargo clippy` y `cargo test` siguen el árbol de módulos de los objetivos declarados y no recorren carpetas, así que este documento no les afecta.

<!-- workspace: Cargo.toml -->
```toml
[package]
name = "burbuja"
version = "0.1.0"
edition = "2024"
rust-version = "1.100"
description = "Burbuja de escritorio con el uso local de tokens de Claude Code"
publish = false
exclude = ["/blueprints"]

[lib]
name = "burbuja"
path = "src/lib.rs"

[[bin]]
name = "burbuja"
path = "src/main.rs"

[[bin]]
name = "burbuja-cli"
path = "src/bin/burbuja-cli.rs"

[dependencies]
serde = { version = "=1.0.230", features = ["derive"] }
serde_json = { version = "=1.0.157", features = ["float_roundtrip"] }

[dependencies.windows-sys]
version = "=0.101.0"
features = [
    "Win32_Foundation",
    "Win32_Graphics_Gdi",
    "Win32_Security",
    "Win32_Storage_FileSystem",
    "Win32_System_IO",
    "Win32_System_LibraryLoader",
    "Win32_System_ProcessStatus",
    "Win32_System_SystemInformation",
    "Win32_System_Threading",
    "Win32_System_Time",
    "Win32_UI_Controls",
    "Win32_UI_HiDpi",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_UI_Shell",
    "Win32_UI_WindowsAndMessaging",
]

[dev-dependencies]
tempfile = "=3.27.0"

[profile.release]
opt-level = "z"
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

`Win32_System_LibraryLoader` (`GetModuleHandleW`) y `Win32_UI_Controls` (`WM_MOUSELEAVE`) no están confirmadas: compila y, si un nombre no existe, busca el símbolo en la documentación del crate y corrige solo esa línea.

<!-- workspace: rust-toolchain.toml -->
```toml
[toolchain]
channel = "1.100.1"
components = ["clippy", "rustfmt"]
profile = "minimal"
```

<!-- workspace: .gitignore -->
```text
/target/
/.claude/settings.local.json
__pycache__/
```

<!-- workspace: .gitattributes -->
```text
* text=auto eol=lf
*.jsonl -text
```

<!-- workspace: scripts/extraer.py -->
```python
"""Escribe en disco los bloques marcados del blueprint. Nunca sobrescribe.

Uso: python scripts/extraer.py workspace | paso-01 | paso-02 | paso-03 | paso-11
"""

import pathlib
import re
import sys

BLUEPRINT = pathlib.Path("blueprints/burbuja-tokens-blueprint.md")
MARCA = re.compile(
    r"^<!-- (?P<grupo>workspace|paso-\d\d): (?P<ruta>\S+)(?P<sin_salto> sin-salto-final)? -->\n"
    r"(?P<valla>`{3,})[^\n]*\n(?P<cuerpo>.*?)\n(?P=valla)$",
    re.M | re.S,
)


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    raiz = pathlib.Path.cwd().resolve()
    texto = BLUEPRINT.read_text(encoding="utf-8")
    bloques = [m for m in MARCA.finditer(texto) if m["grupo"] == sys.argv[1]]
    if not bloques:
        print(f"no hay bloques del grupo {sys.argv[1]}", file=sys.stderr)
        return 1
    for bloque in bloques:
        destino = (raiz / bloque["ruta"]).resolve()
        if not destino.is_relative_to(raiz):
            print(f"ruta fuera del proyecto: {bloque['ruta']}", file=sys.stderr)
            return 1
        if destino.exists():
            print(f"ya existe, se deja igual: {bloque['ruta']}")
            continue
        final = "" if bloque["sin_salto"] else "\n"
        destino.parent.mkdir(parents=True, exist_ok=True)
        destino.write_text(bloque["cuerpo"] + final, encoding="utf-8", newline="\n")
        print(f"escrito: {bloque['ruta']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
```

<!-- workspace: scripts/verificar_totales.py -->
```python
"""Recuento independiente de tokens, para contrastar burbuja-cli. Solo imprime contadores.

Sin --now, el corte son los 10 minutos anteriores: lo que se escriba durante la
comprobación queda fuera en ambos programas. Sin --cli, solo muestra su recuento.
Salida: 0 iguales, 1 distintos, 2 uso incorrecto.
"""

import argparse
import json
import os
import subprocess
import sys
from datetime import datetime, timedelta, timezone

CAMPOS = {
    "input": "input_tokens",
    "output": "output_tokens",
    "cache_creation": "cache_creation_input_tokens",
    "cache_read": "cache_read_input_tokens",
}


def raiz_por_defecto():
    base = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.environ["USERPROFILE"], ".claude")
    return os.path.join(base, "projects")


def ruta_larga(ruta):
    absoluta = os.path.abspath(ruta)
    return absoluta if absoluta.startswith("\\\\?\\") else "\\\\?\\" + absoluta


def instante(texto):
    valor = datetime.fromisoformat(texto.replace("Z", "+00:00"))
    if valor.tzinfo is None:
        raise ValueError("falta la zona horaria")
    return valor


def dia_local(momento, desfase):
    zona = None if desfase is None else timezone(timedelta(minutes=desfase))
    return momento.astimezone(zona).date()


def entero(valor):
    return isinstance(valor, int) and not isinstance(valor, bool) and valor >= 0


def leer_linea(cruda):
    """(id, instante, cuentas) si la línea aporta consumo; None en otro caso."""
    try:
        dato = json.loads(cruda)
    except ValueError:
        return None
    if not isinstance(dato, dict) or dato.get("type") != "assistant":
        return None
    mensaje = dato.get("message")
    if not isinstance(mensaje, dict) or mensaje.get("model") == "<synthetic>":
        return None
    uso = mensaje.get("usage")
    if not isinstance(uso, dict) or not isinstance(mensaje.get("id"), str):
        return None
    if not entero(uso.get("input_tokens")) or not entero(uso.get("output_tokens")):
        return None
    cache = [uso.get(clave) for clave in CAMPOS.values()]
    if any(valor is not None and not entero(valor) for valor in cache):
        return None
    try:
        momento = instante(dato["timestamp"])
    except (KeyError, TypeError, AttributeError, ValueError):
        return None
    return mensaje["id"], momento, {nombre: uso.get(clave) or 0 for nombre, clave in CAMPOS.items()}


def contar(raiz, ahora, hasta, desfase):
    hoy = dia_local(ahora, desfase)
    primero = hoy - timedelta(days=6)
    totales = {"today": dict.fromkeys(CAMPOS, 0), "week": dict.fromkeys(CAMPOS, 0)}
    lineas = 0
    for carpeta, _, nombres in os.walk(ruta_larga(raiz)):
        for nombre in nombres:
            if not nombre.endswith(".jsonl"):
                continue
            vistos = {}
            try:
                with open(os.path.join(carpeta, nombre), "rb") as fichero:
                    for cruda in fichero:
                        if not cruda.endswith(b"\n") or b'"usage"' not in cruda:
                            continue
                        leida = leer_linea(cruda)
                        if leida is None or leida[1] > hasta:
                            continue
                        lineas += 1
                        ident, momento, cuentas = leida
                        previas = vistos.setdefault(ident, dict.fromkeys(CAMPOS, 0))
                        dia = dia_local(momento, desfase)
                        for campo, valor in cuentas.items():
                            extra = max(0, valor - previas[campo])
                            previas[campo] += extra
                            if primero <= dia <= hoy:
                                totales["week"][campo] += extra
                            if dia == hoy:
                                totales["today"][campo] += extra
            except OSError:
                continue
    return totales, lineas


def main():
    analizador = argparse.ArgumentParser(description=__doc__)
    analizador.add_argument("--cli")
    analizador.add_argument("--root", default=None)
    analizador.add_argument("--now", default=None)
    analizador.add_argument("--utc-offset-min", type=int, default=None)
    opciones = analizador.parse_args()

    raiz = opciones.root or raiz_por_defecto()
    if opciones.now:
        ahora = instante(opciones.now)
    else:
        ahora = datetime.now(timezone.utc).replace(microsecond=0) - timedelta(minutes=10)
    corte = ahora.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    ahora = instante(corte)

    propios, lineas = contar(raiz, ahora, ahora, opciones.utc_offset_min)
    print("python:", json.dumps(propios), "lineas:", lineas)
    if not opciones.cli:
        return 0

    orden = [os.path.abspath(opciones.cli), "totals", "--json", "--root", raiz]
    orden += ["--now", corte, "--until", corte]
    if opciones.utc_offset_min is not None:
        orden += ["--utc-offset-min", str(opciones.utc_offset_min)]
    resultado = subprocess.run(orden, capture_output=True, text=True, encoding="utf-8", check=False)
    if resultado.returncode != 0:
        print(f"la CLI terminó con {resultado.returncode}", file=sys.stderr)
        return 1
    informe = json.loads(resultado.stdout)
    ajenos = {
        periodo: {campo: informe[periodo][campo] for campo in CAMPOS} for periodo in propios
    }
    print("cli:   ", json.dumps(ajenos), "estado:", informe["status"])
    if informe["status"] != "ok" or ajenos != propios:
        print("DISTINTOS", file=sys.stderr)
        return 1
    print("iguales")
    return 0


if __name__ == "__main__":
    sys.exit(main())
```

<!-- workspace: scripts/fixture_viva.py -->
```python
"""Registros sintéticos con fecha de hoy, para probar la ventana. Solo escribe bajo target/.

--reset   crea la raíz con un mensaje de hoy (1 520 000) y otro de hace 3 días (2 080 000)
--append  añade un mensaje de hoy (100 000)
"""

import argparse
import json
import pathlib
import shutil
import sys
import time
from datetime import datetime, timedelta, timezone


def bajo_target(texto):
    ruta = pathlib.Path(texto).resolve()
    base = (pathlib.Path.cwd() / "target").resolve()
    if ruta == base or not ruta.is_relative_to(base):
        raise SystemExit(f"solo se permite escribir bajo {base}")
    return ruta


def linea(ident, momento, entrada, salida, creacion, lectura):
    marca = momento.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.000Z")
    uso = {
        "input_tokens": entrada,
        "output_tokens": salida,
        "cache_creation_input_tokens": creacion,
        "cache_read_input_tokens": lectura,
    }
    mensaje = {"id": ident, "model": "claude-prueba", "usage": uso}
    return json.dumps({"type": "assistant", "timestamp": marca, "message": mensaje}) + "\n"


def main():
    analizador = argparse.ArgumentParser(description=__doc__)
    modo = analizador.add_mutually_exclusive_group(required=True)
    modo.add_argument("--reset", action="store_true")
    modo.add_argument("--append", action="store_true")
    analizador.add_argument("--raiz", required=True)
    analizador.add_argument("--estado")
    analizador.add_argument("--posicion-imposible", action="store_true")
    opciones = analizador.parse_args()

    raiz = bajo_target(opciones.raiz)
    sesion = raiz / "proyecto-demo" / "sesion-viva.jsonl"
    ahora = datetime.now(timezone.utc)

    if opciones.append:
        with open(sesion, "a", encoding="utf-8", newline="\n") as fichero:
            fichero.write(linea(f"msg_viva_{time.time_ns()}", ahora, 100_000, 0, 0, 0))
        return 0

    if raiz.exists():
        shutil.rmtree(raiz)
    sesion.parent.mkdir(parents=True)
    with open(sesion, "w", encoding="utf-8", newline="\n") as fichero:
        antes = ahora - timedelta(days=3)
        fichero.write(linea("msg_viva_1", antes, 1_000_000, 80_000, 1_000_000, 63_000_000))
        fichero.write(linea("msg_viva_2", ahora, 1_000_000, 200_000, 320_000, 45_000_000))

    if opciones.estado:
        estado = bajo_target(opciones.estado)
        if estado.exists():
            shutil.rmtree(estado)
        if opciones.posicion_imposible:
            estado.mkdir(parents=True)
            contenido = {
                "schema": 1,
                "tz": "",
                "root": "",
                "position": {"edge": "right", "vertical": 5.0, "monitor": "\\\\.\\NOEXISTE"},
                "files": [],
                "days": {},
                "usage_lines": 0,
                "unique_ids": 0,
                "bad_lines": 0,
            }
            (estado / "state.json").write_text(json.dumps(contenido), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
```

Estos registros suman 1 520 000 hoy y 3 600 000 en 7 días (lectura de caché: 45 000 000 y 108 000 000). Por eso los gates esperan `1,5 M` y `7d 3,6 M`; tras un `--append`, `1,6 M` y `7d 3,7 M`. No los lances en los segundos que rodean la medianoche.

<!-- workspace: scripts/cerrar_prueba.sh -->
```bash
#!/usr/bin/env bash
# Cierra las burbujas de prueba. Nunca la normal: siempre pasa --state-dir. Sale siempre con 0.
cd "$(dirname "$0")/.." || exit 0
cli=./target/release/burbuja-cli.exe
[ -x "$cli" ] || exit 0 # aún no se ha compilado: no hay nada que cerrar
for estado in target/pruebas/estado target/pruebas/real; do
  "$cli" probe quit --if-running --wait-ms 10000 --state-dir "$estado" >/dev/null 2>&1 ||
    echo "aviso: no se pudo cerrar la burbuja de $estado" >&2
done
exit 0
```

Hasta el paso 8 la CLI no conoce `probe quit`; en ese primer uso el aviso es normal y no hay ninguna ventana abierta. Si el aviso aparece desde el paso 8 en adelante, la ventana de prueba no responde: termina solo el proceso cuya ruta sea `target/release/burbuja.exe` de este proyecto, por su identificador y nunca por nombre, porque podría estar abierta la burbuja normal.

<!-- workspace: tests/fixtures/basico/proyecto-a/sesion-1.jsonl -->
```text
{"type":"user","timestamp":"2026-12-22T12:00:00.000Z","message":{"role":"user","content":"texto-sintetico"}}
{"type":"assistant","timestamp":"2026-12-22T12:00:05.000Z","requestId":"req_a1","message":{"id":"msg_a1","type":"message","model":"claude-prueba","content":[{"type":"text","text":"texto-sintetico"}],"usage":{"input_tokens":100,"output_tokens":20,"cache_creation_input_tokens":300,"cache_read_input_tokens":4000,"service_tier":"standard"}}}
{"type":"assistant","timestamp":"2026-12-22T12:00:06.000Z","requestId":"req_a1","message":{"id":"msg_a1","type":"message","model":"claude-prueba","content":[{"type":"text","text":"texto-sintetico"}],"usage":{"input_tokens":100,"output_tokens":20,"cache_creation_input_tokens":300,"cache_read_input_tokens":4000}}}
{"type":"assistant","timestamp":"2026-12-22T12:00:07.000Z","requestId":"req_a1","message":{"id":"msg_a1","type":"message","model":"claude-prueba","content":[],"usage":{"input_tokens":100,"output_tokens":25,"cache_creation_input_tokens":300,"cache_read_input_tokens":4000}}}
{"message":{"model":"claude-prueba","id":"msg_a2","usage":{"output_tokens":7,"input_tokens":10,"cache_read_input_tokens":50,"cache_creation_input_tokens":0}},"requestId":"req_a2","type":"assistant","timestamp":"2026-12-22T03:00:00.000Z"}
{"type":"assistant","timestamp":"2026-12-22T02:59:59.999Z","message":{"id":"msg_a3","model":"claude-prueba","usage":{"input_tokens":1000,"output_tokens":200,"cache_creation_input_tokens":3000,"cache_read_input_tokens":40000}}}
{"type":"assistant","timestamp":"2026-12-22T12:00:30.000Z","message":{"id":"msg_s1","model":"<synthetic>","usage":{"input_tokens":5,"output_tokens":5,"cache_creation_input_tokens":5,"cache_read_input_tokens":5}}}
{"type":"assistant","timestamp":"2026-12-22T12:01:00.000Z","message":{"id":"msg_rota",
{"type":"assistant","timestamp":"2026-12-16T03:00:00.000Z","message":{"id":"msg_a4","model":"claude-prueba","usage":{"input_tokens":1,"output_tokens":2,"cache_creation_input_tokens":3,"cache_read_input_tokens":4}}}
{"type":"assistant","timestamp":"2026-12-16T02:59:59.999Z","message":{"id":"msg_a5","model":"claude-prueba","usage":{"input_tokens":9000,"output_tokens":9000,"cache_creation_input_tokens":9000,"cache_read_input_tokens":9000}}}
```

<!-- workspace: tests/fixtures/basico/proyecto-a/sesion-1/subagents/agent-1.jsonl -->
```text
{"type":"assistant","timestamp":"2026-12-22T15:30:00.000Z","message":{"id":"msg_b1","model":"claude-prueba","usage":{"input_tokens":50,"output_tokens":60,"cache_creation_input_tokens":70,"cache_read_input_tokens":80}}}
{"type":"assistant","timestamp":"2026-12-22T15:31:00.000Z","message":{"id":"msg_b2","model":"claude-prueba"}}
```

<!-- workspace: tests/fixtures/basico/proyecto-b/sesion-2.jsonl sin-salto-final -->
```text
{"type":"assistant","timestamp":"2026-12-20T10:00:00.000Z","message":{"id":"msg_c1","model":"claude-prueba","usage":{"input_tokens":500,"output_tokens":600,"cache_creation_input_tokens":700,"cache_read_input_tokens":800}}}
{"type":"assistant","timestamp":"2026-12-22T20:59:59.000Z","message":{"id":"msg_c2","model":"claude-prueba","usage":{"input_tokens":3,"output_tokens":4}}}
{"type":"assistant","timestamp":"2026-12-22T20:59:59.500Z","message":{"id":"msg_c3","model":"claude-prueba","usage":{"input_tokens":7777,"output_tokens":7777}}}
```

<!-- workspace: tests/fixtures/desconocido/proyecto/sesion.jsonl -->
```text
{"type":"assistant","timestamp":"2026-12-22T12:00:00.000Z","message":{"id":"msg_d1","model":"claude-prueba","usage":{"tokens_in":5,"tokens_out":6}}}
{"type":"assistant","timestamp":"2026-12-22T12:00:01.000Z","message":{"id":"msg_d2","model":"claude-prueba","usage":{"tokens_in":5,"tokens_out":6}}}
{"type":"assistant","timestamp":"2026-12-22T12:00:02.000Z","message":{"id":"msg_d3","model":"claude-prueba","usage":{"tokens_in":5,"tokens_out":6}}}
```

#### Resolution convention matrix

**La convención:** `use crate::modulo::Cosa` dentro de la biblioteca; `use burbuja::modulo::Cosa` desde fuera.

| Contexto | Comando que lo ejercita | Forma | Ajuste que lo hace posible |
|---|---|---|---|
| Biblioteca | `cargo build --release --locked` | `crate::` | `Cargo.toml`, `[lib] path = "src/lib.rs"` y los `pub mod` de `src/lib.rs` |
| Binarios | `cargo build --release --locked` | `burbuja::` | `Cargo.toml`, `[lib] name = "burbuja"` y las dos entradas `[[bin]]` |
| Pruebas | `cargo test --locked` | `burbuja::` | El mismo `[lib] name`; cargo descubre `tests/*.rs` por defecto |
| Scripts | `python scripts/verificar_totales.py …` | No importan módulos del proyecto | Solo biblioteca estándar de Python |

#### Cross-artifact value reconciliation

| Valor | Fuente única | Literal | Otros lugares | Comparado |
|---|---|---|---|---|
| Biblioteca | `Cargo.toml`, `[lib] name` | `burbuja` | `src/main.rs`, `src/bin/burbuja-cli.rs`, `CLAUDE.md` | yes |
| Binario gráfico | `Cargo.toml`, `[[bin]] name` | `burbuja` → `target/release/burbuja.exe` | §5, §9, §12, §19.1, §19.3, `scripts/aceptacion.sh`, `scripts/instalar.sh` | yes |
| Binario de consola | `Cargo.toml`, `[[bin]] name` | `burbuja-cli` → `target/release/burbuja-cli.exe` | los mismos, `verificar_totales.py --cli` y §20.1 | yes |
| Ruta de este documento | `scripts/extraer.py`, `BLUEPRINT` | `blueprints/burbuja-tokens-blueprint.md` | §3, §10, `AGENTS.md` | yes |
| Canal de Rust | `rust-toolchain.toml` | `1.100.1` | §11; `rust-version` de `Cargo.toml` usa `1.100` | yes |
| Versiones de crates | `Cargo.toml` | `=0.101.0`, `=1.0.230`, `=1.0.157`, `=3.27.0` | §11 | yes |
| Estado de prueba | `scripts/aceptacion.sh` | `target/pruebas/estado` | §9 pasos 8 a 11, §12, `scripts/cerrar_prueba.sh`, `CLAUDE.md`, `.claude/settings.json` | yes |
| Estado de la medición real | `scripts/aceptacion.sh` | `target/pruebas/real` | §9 paso 11, §12, `scripts/cerrar_prueba.sh` | yes |
| Copia de prueba | §9 paso 11 | `target/pruebas/instalacion` | `.claude/settings.json` | yes |
| Carpeta propia en el perfil | `src/state.rs`, `default_state_dir` | `.burbuja` | §4, §5, §12, `scripts/instalar.sh` (`.burbuja/bin`), `CLAUDE.md`, §20.3 | yes |
| Raíz de prueba | `scripts/aceptacion.sh` | `target/pruebas/raiz` | §9 pasos 8 a 10, `CLAUDE.md` | yes |
| Umbral de memoria | §1 | `10485760` | paso 11, `scripts/aceptacion.sh`, `CLAUDE.md`, §16 | yes |
| Umbral de CPU | §1 | `300` ms en 60 s | paso 11, `scripts/aceptacion.sh`, §16 | yes |
| Esquema de estado | `src/state.rs`, `SCHEMA` | `1` | §4, `scripts/fixture_viva.py` | yes |

#### Byte-exact artifact reconciliation

| Artefacto | Escrito por | Primera comparación | Reglas del blueprint que lo fijan | Qué lo produce | Confirmado |
|---|---|---|---|---|---|
| Línea JSON de `totals` | §5 | Paso 4 | §4 clasificación y deduplicación; orden de campos de `TotalsReport` | `serde_json::to_string`: enteros y claves en orden de declaración. Sin mensajes del runtime ni decimales | yes en las reglas; las sumas se hicieron a mano y las contrasta `verificar_totales.py` |
| `1,5 M`, `7d 3,6 M`, `1,6 M`, `7d 3,7 M` | §19.6 | Paso 8 | §6 textos; `format_tokens` | Aritmética entera propia | yes |
| `Lectura caché \| 45,0 M \| 108 M` | §7 | Paso 10 | §7 texto del panel; `format_tokens` | Código propio; `serde_json` no escapa `á` | yes |
| `burbuja <versión>` | Paso 1 | Paso 1 | §5 | `println!` propio | yes, por expresión regular |

Ningún literal comparado contiene texto generado por Rust, Windows o una dependencia.

---

## 20. Acceptance Gate, Risks & Decision Log

### 20.1 Global acceptance gate

El proyecto está **terminado** cuando este bloque sale con 0 sobre un árbol limpio, con el paso 11 ya etiquetado.

```bash
set -e
export PATH="$HOME/.cargo/bin:$PATH"
cargo fmt --check                                                 # expect: exit 0
cargo clippy --all-targets --locked -- -D warnings                # expect: exit 0
cargo test --locked                                               # expect: exit 0, 0 failed
status=0; grep -rn '#\[ignore' src tests || status=$?; test "$status" -eq 1   # 1 = ninguna prueba omitida · 2 = error de grep
status=0; grep -rniE 'credentials\.json|TcpStream|UdpSocket|WinHttp|WinInet|WinSock' src Cargo.toml || status=$?; test "$status" -eq 1   # 1 = sin red ni credenciales
status=0; grep -rnE 'EmptyWorkingSet|SetProcessWorkingSetSize' src || status=$?; test "$status" -eq 1   # 1 = memoria sin maquillar
bash scripts/cerrar_prueba.sh                                     # expect: exit 0 — libera el .exe antes de compilar
cargo build --release --locked                                    # expect: exit 0
./target/release/burbuja.exe --version | grep -qE '^burbuja [0-9]+\.[0-9]+\.[0-9]+$'          # expect: exit 0
python scripts/verificar_totales.py --cli target/release/burbuja-cli.exe --root tests/fixtures/basico --now 2026-12-22T21:00:00Z --utc-offset-min -180   # expect: exit 0
bash scripts/aceptacion.sh                                        # expect: exit 0 — totales reales, memoria y CPU
test -z "$(git status --porcelain)"                               # expect: exit 0 — todo está en commits
```

Comprobaciones manuales, una vez, después de construir. **Repositorio:**

- [ ] Cada paso de §9 tiene su tag: `git tag -l 'step-*'` muestra uno por paso.
- [ ] Cada fichero de *Files that must be committed* (§10) está versionado: `git ls-files --error-unmatch <ruta>` sale con 0, una ruta por orden.
- [ ] `.gitignore` entró en el primer commit: `test "$(git log --diff-filter=A --format=%H -- .gitignore | tail -n 1)" = "$(git rev-list --max-parents=0 HEAD)"` sale con 0.
- [ ] El bloque Bootstrap, ejecutado otra vez, **sale con 0** y no cambia `Cargo.toml`, `Cargo.lock` ni `src/`.
- [ ] Las tablas *Cross-artifact value reconciliation* y *Byte-exact artifact reconciliation* de §19.6 siguen siendo ciertas.
- [ ] Ningún no objetivo de §1 se ha construido.
- [ ] Se ha vuelto una vez a un tag anterior, compilado y regresado (§12).

**Con la burbuja abierta** (las hace una persona):

- [ ] Se arrastra sin retrasos ni parpadeo y se pega al soltar, a la altura donde se dejó.
- [ ] Un clic izquierdo sin mover no hace nada visible.
- [ ] El panel aparece tras una breve pausa, por el lado interior, y desaparece al salir. No quita el foco a la ventana en uso.
- [ ] Clic derecho: «Segundo plano» y «Salir». El menú se cierra al hacer clic fuera.
- [ ] En segundo plano vuelve con un clic en el icono junto al reloj. Si Windows lo escondió en el desbordamiento (^), se puede arrastrar a la zona visible.
- [ ] Alt+F4 no la cierra.
- [ ] Texto legible y bordes suaves sobre fondo claro y oscuro.
- [ ] Con un segundo monitor, si lo hay: pasa de uno a otro, se ajusta al otro DPI, y al desconectarlo vuelve a un sitio visible.
- [ ] Icono de bandeja alcanzable con Win+B e Intro.
- [ ] SmartScreen o Smart App Control no bloquean el `.exe` (§20.2).

Los avisos no se toleran: `clippy` los trata como errores.

### 20.2 Risk register

| Riesgo | Probabilidad | Impacto | Primera señal | Mitigación |
|---|---|---|---|---|
| Claude Code cambia el formato de los registros | M | A | «sin datos» o `bad_lines` creciente | Regla `no_data` de §4 y skill `revisar-formato`. Hueco conocido: si el cambio llega a mitad de una sesión ya reconocida, la cifra se queda corta hasta la siguiente |
| Ids duplicados entre ficheros distintos (sesiones bifurcadas) | B | M | Total mayor de lo esperado | Hoy no ocurre: medido. La ventana es por fichero, y el script de Python hace lo mismo, así que **no** lo detectaría. Si aparece, deduplicar entre ficheros |
| Repetición de un id a más de 64 ids de distancia | B | B | Python y CLI difieren | El máximo medido es 15 líneas; Python usa una ventana ilimitada y lo delata |
| Claude Code borra registros antiguos | M | B | Desaparecen ficheros | Los agregados por día se conservan. Solo se pierden si además hay que reconstruir |
| Rutas de más de 260 caracteres | A | M | Falta consumo de un subagente | Rutas absolutas con `std::fs`, `\\?\` en Win32 y prueba `ruta_larga` |
| Eventos de carpeta perdidos o desbordados | M | B | La cifra tarda hasta 60 s | Rescan de respaldo cada 60 s |
| **Objetivo de memoria sin verificar** | M | M | Falla `aceptacion.sh` | Nadie lo ha medido aún. Se informa del número real y decide la usuaria. Dónde mirar primero: DLL cargadas por el menú y la bandeja, tamaño de pila, búfer de lectura |
| **Nombres de `windows-sys` sin compilar** | M | B | Error en `cargo check` | Corregir el nombre exacto; `Win32_System_LibraryLoader` y `Win32_UI_Controls` son los dudosos |
| Smart App Control de Windows 11 podría bloquear binarios locales sin firma | B | A | El `.exe` no arranca y Windows avisa | Posible, no verificado. Mirar Seguridad de Windows → Control de aplicaciones y navegador. Desactivarlo es decisión de la usuaria: puede no poder reactivarse fácilmente |
| Primera lectura lenta (unos 383 MB byte a byte) | M | B | `app.scan_ms` alto | Ocurre una vez; después se parte del estado. Si molesta, medir antes de optimizar |
| Tentación de ampliar el alcance (límites, gráficas) | M | M | Aparece código sin paso | Tabla de no objetivos |

### 20.3 Decision log

| # | Decisión | Alternativa descartada | Por qué | Se revertiría si |
|---|---|---|---|---|
| 1 | Rust con Win32 directo | C# con WPF | Memoria sin runtime .NET | La medición real no mejorara a .NET |
| 2 | `windows-sys` | `windows` | Sin COM, menos código | Hiciera falta una API COM |
| 3 | La lectura de caché fuera del total | Sumar los cuatro campos | Es unas 30 veces el resto y ocultaría el dato útil | La usuaria quisiera ver volumen bruto |
| 4 | Solo registros locales, sin porcentaje del plan | Consultar con las credenciales guardadas | Riesgo y dependencia de un servicio no documentado; la app de escritorio no ejecuta la statusLine | Claude Code escribiera el límite en local |
| 5 | Lectura en streaming | Leer líneas enteras | Líneas de casi 5 MB | Las líneas largas desaparecieran |
| 6 | Notificación como simple aviso, comparando tamaño y fecha | Interpretar cada evento | Un solo camino, inmune a desbordes | Hubiera miles de ficheros |
| 7 | Un JSON atómico | SQLite | Pocos KB y un solo escritor | Se pidiera histórico |
| 8 | Estado en `%USERPROFILE%\.burbuja` | AppData | Una app empaquetada puede virtualizar AppData | Se lanzara siempre desde el Explorador |
| 9 | Respuesta de `probe` por fichero | `WM_COPYDATA` | Síncrono, sin ventana receptora y con una feature menos | La consulta fuera muy frecuente |
| 10 | GDI con máscara | Direct2D | Memoria y dependencias | Hicieran falta gráficas |
| 11 | Binario `burbuja-cli` aparte | Consola en el mismo `.exe` | El principal es del subsistema `windows` y los gates necesitan stdout y códigos | Nunca |
| 12 | Opacidad completa al pasar el ratón aunque esté inactiva | Mantener el 55 % | Al 55 % el contraste baja del mínimo | La usuaria prefiriera lo contrario |
| 13 | El icono de bandeja está siempre | Solo en segundo plano | Con un único sitio donde buscarla no se pierde | Estorbara |
| 15 | Porcentaje del plan con `claude -p /usage` (2026-12-24, cambia la decisión 4) | Estimarlo con los tokens; leer las credenciales | Dato real de la cuenta, sin gastar tokens ni tocar credenciales | Claude Code dejara de ofrecerlo |
| 14 | Colores fijos oscuros | Seguir el tema de Windows | Flota sobre cualquier fondo | Se pidiera un tema claro |

### 20.4 What to build next

Solo si se cumple su condición de §1, en este orden:

1. Arranque con Windows — cuando la usuaria lo pida.
2. Comparación con semanas anteriores — cuando la eche en falta.
3. Límites del plan — cuando exista una fuente local y documentada.
4. Instalador y firma — cuando se reparta a otras personas.

---

*Fin del blueprint. El orden de construcción es §9. Para cuando §20.1 esté en verde.*
