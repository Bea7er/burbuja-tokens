# Burbuja de Tokens

Una burbuja para Windows 11 que muestra cuánto llevas gastado de tu plan de Claude.

- **Centro:** porcentaje usado de la sesión de 5 horas.
- **Anillo de fuera:** la sesión. **Anillo de dentro:** la semana. Al cerrarse el círculo, se acaba el límite.
- **Al pasar el ratón:** los dos porcentajes y los tokens de Claude Code de hoy y de 7 días.

Aparece al abrir la app de escritorio de Claude y desaparece al cerrarla. Usa alrededor de 1,5 MB de RAM.

*English: a tiny Windows 11 bubble showing how much of your Claude plan you have used (5-hour session and week). The interface is in Spanish.*

## Qué necesitas

- Windows 11 de 64 bits.
- La app de escritorio de Claude y un plan con límites de uso. Probado solo con Pro.
- [Claude Code](https://code.claude.com/docs) instalado y con la sesión iniciada. Se busca en `%USERPROFILE%\.local\bin\claude.exe` y, si no está, un `claude.exe` en el PATH.

Para comprobarlo, ejecuta `claude -p /usage` en PowerShell: deben salir las líneas `Current session` y `Current week`.

## Usarla

1. Descarga el `.zip` de la sección **Releases** y descomprímelo en una carpeta fija.
2. Haz doble clic en `burbuja.exe`.

El ejecutable no está firmado, así que Windows puede avisar de que no reconoce el programa. Si prefieres no fiarte de él, compílalo tú.

- **Moverla:** arrástrala; se pega al borde más cercano.
- **Clic derecho → Segundo plano:** la oculta. Vuelve desde su icono, junto al reloj, o al abrir Claude de nuevo, también si solo estaba minimizado.
- **Clic derecho → Salir:** la cierra hasta que la abras otra vez.
- **«—» en el centro:** aún no hay respuesta o no se entendió. Tras un fallo reintenta a los 10 minutos.

### Que arranque con Windows (opcional)

1. Pulsa `Win + R`, escribe `shell:startup` y acepta.
2. Arrastra `burbuja.exe` a esa carpeta con el botón derecho y elige **Crear accesos directos aquí**.
3. En las propiedades del acceso directo, añade ` --hidden` al final de **Destino**. Así espera oculta hasta que abras Claude.

Para quitarla: **Salir**, y borra el acceso directo, la carpeta del programa y `%USERPROFILE%\.burbuja`.

## Actualizaciones

Cuando hay una versión nueva, sale una notificación de Windows y un punto blanco en la burbuja. Haz clic en la notificación, o clic derecho → **Actualizar**: la descarga, comprueba que está intacta, se sustituye y se vuelve a abrir. Sin tu clic no instala nada.

Busca versiones al arrancar y una vez al día. Para que no lo haga, añade ` --updates no` al final de **Destino** en su acceso directo. Las versiones 0.1.0 y 0.1.1 no saben actualizarse: hay que cambiarlas a mano por una posterior.

## Privacidad

- No envía tus datos a ningún sitio ni lee tus credenciales.
- Solo se conecta a GitHub, para buscar y descargar versiones nuevas. Como en cualquier descarga, GitHub ve tu dirección IP.
- El porcentaje lo pide a tu propio Claude Code con `claude -p /usage`, que no gasta tokens. Es Claude Code quien se conecta. Lo hace como mucho una vez por minuto; durante unos 2 segundos ocupa cerca de 265 MB.
- Los tokens los cuenta en los registros locales de Claude Code (`%USERPROFILE%\.claude\projects`), en solo lectura. Guarda contadores, nunca conversaciones.

Si una versión nueva de Claude Code cambia el texto de `/usage`, el porcentaje dejará de verse hasta que se actualice la burbuja.

## Compilar

Hacen falta [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio. Para los scripts, además, Git Bash y Python 3.

```sh
cargo build --release --locked
cargo test --locked
bash scripts/empaquetar.sh   # crea el zip en target/entrega
```

La arquitectura está en [CLAUDE.md](CLAUDE.md).

## Licencia

Creada por Bea7er. Licencia [MIT](LICENSE). Proyecto independiente, sin relación con Anthropic. «Claude» es una marca de Anthropic.
