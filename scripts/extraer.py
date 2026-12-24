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
