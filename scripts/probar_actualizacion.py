"""Actualización completa de una burbuja de prueba, con un servidor en este PC. No toca GitHub.

Se ejecuta tras compilar en release. Escribe solo bajo target/pruebas.
"""

import ctypes
import functools
import hashlib
import http.server
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from ctypes import wintypes
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
PRUEBAS = RAIZ / "target" / "pruebas"
BIN = RAIZ / "target" / "release"
FUENTE = PRUEBAS / "fuente"
CARPETA = PRUEBAS / "actualizable"
WEB = PRUEBAS / "web"
ESTADO = PRUEBAS / "estado"
DATOS = PRUEBAS / "raiz"
NUEVA = "9.9.9"
PROGRAMAS = ("burbuja.exe", "burbuja-cli.exe")
WM_APP_TRAY = 0x8000 + 2
CLIC_EN_AVISO = 1029


def cli(*args):
    orden = [BIN / "burbuja-cli.exe", "probe", *args, "--state-dir", ESTADO]
    return subprocess.run(orden, capture_output=True, text=True, encoding="utf-8")


def version(programa):
    return subprocess.run([programa, "--version"], capture_output=True, text=True).stdout.split()[1]


def compila_nueva():
    FUENTE.mkdir(parents=True, exist_ok=True)
    shutil.copytree(RAIZ / "src", FUENTE / "src", dirs_exist_ok=True)
    for nombre in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        texto = (RAIZ / nombre).read_text("utf-8")
        texto = re.sub(r'(name = "burbuja"\nversion = )".*?"', rf'\1"{NUEVA}"', texto)
        (FUENTE / nombre).write_text(texto, "utf-8")
    entorno = {**os.environ, "CARGO_TARGET_DIR": str(PRUEBAS / "fuente-target")}
    subprocess.run(["cargo", "build", "--release", "--locked", "-q"], cwd=FUENTE, env=entorno, check=True)
    return PRUEBAS / "fuente-target" / "release"


def publica(origen, puerto, *, rota=False):
    ficheros = []
    for nombre in PROGRAMAS:
        datos = (origen / nombre).read_bytes()
        (WEB / nombre).write_bytes(datos)
        huella = hashlib.sha256(b"otra cosa" if rota else datos).hexdigest()
        url = f"http://127.0.0.1:{puerto}/{nombre}"
        ficheros.append(
            {"name": nombre, "size": len(datos), "digest": f"sha256:{huella}", "browser_download_url": url}
        )
    (WEB / "latest").write_text(json.dumps({"tag_name": f"v{NUEVA}", "assets": ficheros}), "utf-8")


def clic_en_aviso(pid):
    """Lo que envía Windows al hacer clic en la notificación."""
    usuario = ctypes.windll.user32
    encontradas = []

    @ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)
    def mira(ventana, _):
        dueno, clase = wintypes.DWORD(), ctypes.create_unicode_buffer(100)
        usuario.GetWindowThreadProcessId(wintypes.HWND(ventana), ctypes.byref(dueno))
        usuario.GetClassNameW(wintypes.HWND(ventana), clase, 100)
        if dueno.value == pid and ".Window." in clase.value:
            encontradas.append(ventana)
        return True

    usuario.EnumWindows(mira, 0)
    usuario.PostMessageW(wintypes.HWND(encontradas[0]), WM_APP_TRAY, 0, CLIC_EN_AVISO)


def informe():
    return json.loads(cli("--wait-ms", "20000").stdout)


def main():
    cli("quit", "--if-running", "--wait-ms", "10000")
    fixture = [sys.executable, RAIZ / "scripts" / "fixture_viva.py", "--reset"]
    subprocess.run([*fixture, "--raiz", DATOS, "--estado", ESTADO], check=True)
    nueva = compila_nueva()
    for carpeta in (CARPETA, WEB):
        shutil.rmtree(carpeta, ignore_errors=True)
        carpeta.mkdir(parents=True)
    for nombre in PROGRAMAS:
        shutil.copyfile(BIN / nombre, CARPETA / nombre)
    app = CARPETA / "burbuja.exe"
    antes = version(app)

    pedidos = []

    class Servidor(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *_):
            pedidos.append((self.path, self.headers["User-Agent"]))

    servidor = http.server.ThreadingHTTPServer(
        ("127.0.0.1", 0), functools.partial(Servidor, directory=WEB)
    )
    puerto = servidor.server_address[1]
    threading.Thread(target=servidor.serve_forever, daemon=True).start()
    publica(nueva, puerto, rota=True)
    orden = [app, "--root", DATOS, "--state-dir", ESTADO]
    burbuja = subprocess.Popen([*orden, "--updates", f"http://127.0.0.1:{puerto}/latest"])
    try:
        time.sleep(9)
        assert [p for p, _ in pedidos] == ["/latest"], pedidos
        assert informe()["pid"] == burbuja.pid and version(app) == antes
        print("bien: pregunta una vez y no instala nada sin permiso")

        clic_en_aviso(burbuja.pid)
        time.sleep(4)
        assert version(app) == antes and informe()["pid"] == burbuja.pid
        assert sorted(f.name for f in CARPETA.iterdir()) == sorted(PROGRAMAS)
        print("bien: rechaza una descarga cuya huella no coincide y sigue funcionando")
        cli("quit", "--wait-ms", "10000")
        burbuja.wait(15)

        publica(nueva, puerto)
        burbuja = subprocess.Popen([*orden, "--updates", f"http://127.0.0.1:{puerto}/latest"])
        time.sleep(9)
        clic_en_aviso(burbuja.pid)
        assert burbuja.wait(30) == 0
        despues = informe()
        assert despues["pid"] != burbuja.pid and despues["visible"]
        assert [version(CARPETA / n) for n in PROGRAMAS] == [NUEVA, NUEVA]
        print(f"bien: de {antes} a {NUEVA}, reabierta sola")
        time.sleep(8)
        assert sorted(f.name for f in CARPETA.iterdir()) == sorted(PROGRAMAS)
        print("bien: no deja ficheros de más · RAM:", informe()["private_ws_bytes"])
        print("se presenta como:", {agente for _, agente in pedidos})
    finally:
        cli("quit", "--if-running", "--wait-ms", "10000")
        servidor.shutdown()
    print("Actualización correcta")


if __name__ == "__main__":
    os.chdir(RAIZ)
    main()
