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
