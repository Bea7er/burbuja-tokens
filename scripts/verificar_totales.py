"""Recuento independiente de tokens, para contrastar burbuja-cli. Solo imprime contadores.

Sin --now, el corte son los 10 minutos anteriores: lo que se escriba durante la
comprobación queda fuera en ambos programas. Sin --cli, solo muestra su recuento.
Salida: 0 iguales, 1 distintos, 2 uso incorrecto.
"""

import argparse
import json
import os
import subprocess
import sys
from datetime import datetime, timedelta, timezone

CAMPOS = {
    "input": "input_tokens",
    "output": "output_tokens",
    "cache_creation": "cache_creation_input_tokens",
    "cache_read": "cache_read_input_tokens",
}


def raiz_por_defecto():
    base = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.environ["USERPROFILE"], ".claude")
    return os.path.join(base, "projects")


def ruta_larga(ruta):
    absoluta = os.path.abspath(ruta)
    return absoluta if absoluta.startswith("\\\\?\\") else "\\\\?\\" + absoluta


def instante(texto):
    valor = datetime.fromisoformat(texto.replace("Z", "+00:00"))
    if valor.tzinfo is None:
        raise ValueError("falta la zona horaria")
    return valor


def dia_local(momento, desfase):
    zona = None if desfase is None else timezone(timedelta(minutes=desfase))
    return momento.astimezone(zona).date()


def entero(valor):
    return isinstance(valor, int) and not isinstance(valor, bool) and valor >= 0


def leer_linea(cruda):
    """(id, instante, cuentas) si la línea aporta consumo; None en otro caso."""
    try:
        dato = json.loads(cruda)
    except ValueError:
        return None
    if not isinstance(dato, dict) or dato.get("type") != "assistant":
        return None
    mensaje = dato.get("message")
    if not isinstance(mensaje, dict) or mensaje.get("model") == "<synthetic>":
        return None
    uso = mensaje.get("usage")
    if not isinstance(uso, dict) or not isinstance(mensaje.get("id"), str):
        return None
    if not entero(uso.get("input_tokens")) or not entero(uso.get("output_tokens")):
        return None
    cache = [uso.get(clave) for clave in CAMPOS.values()]
    if any(valor is not None and not entero(valor) for valor in cache):
        return None
    try:
        momento = instante(dato["timestamp"])
    except (KeyError, TypeError, AttributeError, ValueError):
        return None
    return mensaje["id"], momento, {nombre: uso.get(clave) or 0 for nombre, clave in CAMPOS.items()}


def contar(raiz, ahora, hasta, desfase):
    hoy = dia_local(ahora, desfase)
    primero = hoy - timedelta(days=6)
    totales = {"today": dict.fromkeys(CAMPOS, 0), "week": dict.fromkeys(CAMPOS, 0)}
    lineas = 0
    for carpeta, _, nombres in os.walk(ruta_larga(raiz)):
        for nombre in nombres:
            if not nombre.endswith(".jsonl"):
                continue
            vistos = {}
            try:
                with open(os.path.join(carpeta, nombre), "rb") as fichero:
                    for cruda in fichero:
                        if not cruda.endswith(b"\n") or b'"usage"' not in cruda:
                            continue
                        leida = leer_linea(cruda)
                        if leida is None or leida[1] > hasta:
                            continue
                        lineas += 1
                        ident, momento, cuentas = leida
                        previas = vistos.setdefault(ident, dict.fromkeys(CAMPOS, 0))
                        dia = dia_local(momento, desfase)
                        for campo, valor in cuentas.items():
                            extra = max(0, valor - previas[campo])
                            previas[campo] += extra
                            if primero <= dia <= hoy:
                                totales["week"][campo] += extra
                            if dia == hoy:
                                totales["today"][campo] += extra
            except OSError:
                continue
    return totales, lineas


def main():
    analizador = argparse.ArgumentParser(description=__doc__)
    analizador.add_argument("--cli")
    analizador.add_argument("--root", default=None)
    analizador.add_argument("--now", default=None)
    analizador.add_argument("--utc-offset-min", type=int, default=None)
    opciones = analizador.parse_args()

    raiz = opciones.root or raiz_por_defecto()
    if opciones.now:
        ahora = instante(opciones.now)
    else:
        ahora = datetime.now(timezone.utc).replace(microsecond=0) - timedelta(minutes=10)
    corte = ahora.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    ahora = instante(corte)

    propios, lineas = contar(raiz, ahora, ahora, opciones.utc_offset_min)
    print("python:", json.dumps(propios), "lineas:", lineas)
    if not opciones.cli:
        return 0

    orden = [os.path.abspath(opciones.cli), "totals", "--json", "--root", raiz]
    orden += ["--now", corte, "--until", corte]
    if opciones.utc_offset_min is not None:
        orden += ["--utc-offset-min", str(opciones.utc_offset_min)]
    resultado = subprocess.run(orden, capture_output=True, text=True, encoding="utf-8", check=False)
    if resultado.returncode != 0:
        print(f"la CLI terminó con {resultado.returncode}", file=sys.stderr)
        return 1
    informe = json.loads(resultado.stdout)
    ajenos = {
        periodo: {campo: informe[periodo][campo] for campo in CAMPOS} for periodo in propios
    }
    print("cli:   ", json.dumps(ajenos), "estado:", informe["status"])
    if informe["status"] != "ok" or ajenos != propios:
        print("DISTINTOS", file=sys.stderr)
        return 1
    print("iguales")
    return 0


if __name__ == "__main__":
    sys.exit(main())
