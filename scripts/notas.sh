#!/usr/bin/env bash
# Notas de una versión: los commits feat y fix desde la última etiqueta.
#   bash scripts/notas.sh 0.1.2
set -euo pipefail
cd "$(dirname "$0")/.."

desde=$(git describe --tags --abbrev=0 --match 'v*' 2>/dev/null || true)
echo "## Novedades"
echo
git log --no-merges --format='%s' ${desde:+"$desde"..HEAD} |
  sed -nE 's/^(feat|fix)(\([^)]*\))?!?: */- /p'
cat <<FIN

## Actualizar

Desde la 0.1.2, la burbuja avisa sola: haz clic en la notificación o en **Actualizar** en su menú. Si tienes la 0.1.0 o la 0.1.1, elige **Salir**, sustituye los ficheros de tu carpeta por los del \`.zip\` y abre \`burbuja.exe\`.

## Instalar por primera vez

1. Descarga \`burbuja-de-tokens-$1-windows-x64.zip\` y descomprímelo en una carpeta fija.
2. Haz doble clic en \`burbuja.exe\`.

Necesitas Windows 11, la app de escritorio de Claude y Claude Code instalado con la sesión iniciada. El [README](https://github.com/Bea7er/burbuja-tokens#readme) explica cómo comprobarlo y cómo hacer que arranque con Windows.

El programa no está firmado, así que Windows puede mostrar un aviso al abrirlo. Los \`.exe\` sueltos son los que usa la actualización automática.
FIN
