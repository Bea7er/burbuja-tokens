# Burbuja de Tokens — instrucciones para agentes

Burbuja nativa de Windows 11, en Rust y Win32, que muestra el porcentaje gastado del plan de Claude (sesión de 5 horas y semana) y, en el panel, los tokens de Claude Code de hoy y de 7 días.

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
3. Porcentajes solo desde `claude -p /usage`; si no se entienden, «—». Sin red propia, sin credenciales, sin escribir bajo `%USERPROFILE%\.claude`.
4. Solo datos sintéticos en pruebas; nunca contenido de registros reales.
5. Pruebas con ventana, siempre con `--state-dir` propio.

El orden de construcción está en `blueprints/burbuja-tokens-blueprint.md`, §9. Arquitectura, fronteras y diseño: `CLAUDE.md`, que es la referencia.
