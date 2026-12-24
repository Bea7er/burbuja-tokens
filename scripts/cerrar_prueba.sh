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
