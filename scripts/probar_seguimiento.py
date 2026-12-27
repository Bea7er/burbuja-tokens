"""Comprueba que la burbuja aparece y desaparece con un programa. Usa una ventana propia, no Claude.

Se ejecuta tras compilar en release. Escribe solo bajo target/pruebas.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
BIN = Path(sys.argv[1]) if len(sys.argv) > 1 else RAIZ / "target" / "release"
ESTADO = RAIZ / "target" / "pruebas" / "estado"
DATOS = RAIZ / "target" / "pruebas" / "raiz"
VENTANA = """
import sys, tkinter
t = tkinter.Tk(); t.title("prueba"); t.geometry("200x80+50+50")
def orden():
    o = sys.stdin.readline().strip()
    if o == "fin": t.destroy(); return
    {"ver": t.deiconify, "minimizar": t.iconify, "ocultar": t.withdraw}[o]()
    t.update(); print("ok", flush=True); t.after(10, orden)
t.after(10, orden); t.mainloop()
"""


def cli(*args):
    orden = [BIN / "burbuja-cli.exe", "probe", *args, "--state-dir", ESTADO]
    return subprocess.run(orden, capture_output=True, text=True, encoding="utf-8")


def visible():
    """La burbuja y su icono de la bandeja aparecen y desaparecen juntos."""
    informe = json.loads(cli("--wait-ms", "10000").stdout)
    return informe["visible"], informe["app"]["tray"]


def espera(valor, que):
    fin = time.time() + 6
    while visible() != (valor, valor):
        assert time.time() < fin, f"FALLO: {que}"
        time.sleep(0.2)
    print("bien:", que, flush=True)


def main():
    python = Path(getattr(sys, "_base_executable", sys.executable))
    cli("quit", "--if-running", "--wait-ms", "10000")
    fixture = [sys.executable, RAIZ / "scripts" / "fixture_viva.py", "--reset"]
    subprocess.run([*fixture, "--raiz", DATOS, "--estado", ESTADO], check=True)
    app = [BIN / "burbuja.exe", "--root", DATOS, "--state-dir", ESTADO, "--follow", python.name]
    burbuja = subprocess.Popen([*app, "--hidden"])
    ventana = None
    try:
        time.sleep(3)
        espera(False, "arranca oculta sin el programa")
        ventana = subprocess.Popen(
            [python, "-c", VENTANA], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )

        def ordena(orden):
            ventana.stdin.write(orden + "\n")
            ventana.stdin.flush()
            assert ventana.stdout.readline().strip() == "ok"

        espera(True, "aparece al abrirlo")
        ordena("minimizar")
        time.sleep(3)
        espera(True, "sigue con la ventana minimizada")
        cli("hide")
        time.sleep(3)
        assert visible() == (False, True), "FALLO: en segundo plano no se queda oculta"
        ordena("ver")
        espera(True, "en segundo plano, vuelve al restaurar el programa")
        cli("hide")
        time.sleep(3)
        assert visible() == (False, True), "FALLO: reaparece sin haber reabierto nada"
        ordena("ocultar")
        espera(False, "desaparece al cerrarlo a la bandeja")
        informe = json.loads(cli().stdout)["app"]
        assert informe["session_percent"] is None
        ordena("ver")
        espera(True, "vuelve al reabrirlo")
        ventana.stdin.write("fin\n")
        ventana.stdin.flush()
        espera(False, "desaparece al salir del programa")
        cli("show")
        time.sleep(3)
        espera(True, "mostrada a mano sin el programa, se queda")
        antes = json.loads(cli("cpu", "--seconds", "20", "--wait-ms", "0").stdout)
        print("CPU en 20 s:", antes["cpu_delta_ms"], "ms · RAM:", antes["private_ws_bytes"])
    finally:
        if ventana and ventana.poll() is None:
            ventana.kill()
        cli("quit", "--if-running", "--wait-ms", "10000")
        burbuja.wait(15)
    print("Seguimiento correcto")


if __name__ == "__main__":
    os.chdir(RAIZ)
    main()
