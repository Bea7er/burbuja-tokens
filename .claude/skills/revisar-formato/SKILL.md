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
