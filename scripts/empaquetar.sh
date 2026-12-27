#!/usr/bin/env bash
# Crea en target/entrega el zip para repartir y los .exe sueltos que descarga la actualización. No publica nada.
set -euo pipefail
cd "$(dirname "$0")/.."

# Sin rutas de este PC dentro del .exe y sin depender de vcruntime140.dll.
sep=$'\x1f'
CARGO_ENCODED_RUSTFLAGS="-Ctarget-feature=+crt-static${sep}--remap-path-prefix=$(cygpath -w "$HOME")=~${sep}--remap-path-prefix=$(cygpath -w "$PWD")=."
export CARGO_ENCODED_RUSTFLAGS
CARGO_TARGET_DIR="$(pwd -W)/target/reparto"
export CARGO_TARGET_DIR
cargo build --release --locked

python - "$(basename "$HOME")" <<'PY'
import hashlib, re, shutil, sys, zipfile
from pathlib import Path

version = re.search(r'^version = "(.+)"', Path("Cargo.toml").read_text("utf-8"), re.M)[1]
ficheros = [Path("target/reparto/release") / n for n in ("burbuja.exe", "burbuja-cli.exe")]
for programa in ficheros:
    datos = programa.read_bytes().lower()
    for prohibido in (sys.argv[1], "vcruntime140"):
        if prohibido.lower().encode() in datos:
            sys.exit(f"{programa.name} contiene «{prohibido}»: no se reparte")
destino = Path("target/entrega")
destino.mkdir(parents=True, exist_ok=True)
for programa in ficheros:
    shutil.copyfile(programa, destino / programa.name)
ficheros += [Path("README.md"), Path("LICENSE")]
destino /= f"burbuja-de-tokens-{version}-windows-x64.zip"
with zipfile.ZipFile(destino, "w", zipfile.ZIP_DEFLATED) as z:
    for f in ficheros:
        z.write(f, f"burbuja-de-tokens/{f.name}")
huella = hashlib.sha256(destino.read_bytes()).hexdigest()
Path(f"{destino}.sha256").write_text(f"{huella}  {destino.name}\n", "utf-8", newline="\n")
print(destino, destino.stat().st_size, "bytes")
PY
