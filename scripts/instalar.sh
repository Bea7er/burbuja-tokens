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
