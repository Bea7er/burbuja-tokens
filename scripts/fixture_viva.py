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
