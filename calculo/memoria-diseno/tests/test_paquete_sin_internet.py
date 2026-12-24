"""El script que arma el paquete sin internet, con una aplicación y un Python de mentira."""
import shutil
import subprocess
import zipfile
from pathlib import Path

import pytest

SCRIPT = Path(__file__).resolve().parents[1] / "sin-internet" / "empaquetar.ps1"
POWERSHELL = shutil.which("pwsh") or shutil.which("powershell")

pytestmark = pytest.mark.skipif(POWERSHELL is None, reason="necesita PowerShell")


def archivo(ruta):
    ruta.parent.mkdir(parents=True, exist_ok=True)
    ruta.write_text("x", encoding="utf-8")
    return ruta


def empaquetar(tmp_path, script=SCRIPT, python=None):
    return subprocess.run(
        [POWERSHELL, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script),
         "-App", str(tmp_path / "app"), "-Python", str(python or tmp_path / "py"),
         "-Salida", str(tmp_path / "salida" / "paquete.zip"), "-SinDependencias"],
        capture_output=True, text=True, errors="replace")


def test_el_paquete_lleva_app_motor_python_y_ejemplo_sin_lo_instalado_por_el_usuario(tmp_path):
    archivo(tmp_path / "app" / "MemoriaPlus.exe")
    archivo(tmp_path / "py" / "python.exe")
    archivo(tmp_path / "py" / "Lib" / "os.py")
    archivo(tmp_path / "py" / "Lib" / "site-packages" / "ajeno" / "__init__.py")

    corrida = empaquetar(tmp_path)

    assert corrida.returncode == 0, corrida.stderr
    with zipfile.ZipFile(tmp_path / "salida" / "paquete.zip") as z:
        nombres = {n.replace("\\", "/") for n in z.namelist()}
    for esperado in ("Abrir MemoriaPlus.cmd", "Iniciar.ps1", "LEEME.txt", "app/MemoriaPlus.exe",
                     "memoria-diseno/generar.py", "memoria-diseno/LICENSE.txt",
                     "python/python.exe", "python/Lib/os.py", "Ejemplo/fuentes.json"):
        assert esperado in nombres
    assert not [n for n in nombres if "site-packages/ajeno" in n]


def test_sin_la_aplicacion_no_se_arma_nada(tmp_path):
    archivo(tmp_path / "py" / "python.exe")

    corrida = empaquetar(tmp_path)

    assert corrida.returncode != 0
    assert not (tmp_path / "salida" / "paquete.zip").exists()


def test_un_archivo_de_proyecto_dejado_en_ejemplo_no_viaja_en_el_paquete(tmp_path):
    motor = tmp_path / "repo" / "calculo" / "memoria-diseno"
    shutil.copytree(SCRIPT.parents[1], motor, ignore=shutil.ignore_patterns("tests", "__pycache__", ".venv"))
    archivo(tmp_path / "repo" / "LICENSE")
    archivo(motor / "ejemplo" / "memoria.json")
    archivo(motor / "ejemplo" / "modelo-real.EDB")
    archivo(tmp_path / "app" / "MemoriaPlus.exe")
    archivo(tmp_path / "py" / "python.exe")

    corrida = empaquetar(tmp_path, script=motor / "sin-internet" / "empaquetar.ps1")

    assert corrida.returncode == 0, corrida.stderr
    with zipfile.ZipFile(tmp_path / "salida" / "paquete.zip") as z:
        ejemplo = {n.replace("\\", "/") for n in z.namelist() if n.startswith("Ejemplo")}
    assert ejemplo == {"Ejemplo/" + n for n in (
        "fuentes.json", "fuentes.plantilla.json", "memoria.plantilla.json",
        "sistema_demo_27_losas.DL", "sistema_demo_27_losas.TXT")}


def test_un_entorno_virtual_se_rechaza_aunque_se_indique_su_carpeta_scripts(tmp_path):
    archivo(tmp_path / "app" / "MemoriaPlus.exe")
    archivo(tmp_path / "venv" / "pyvenv.cfg")
    archivo(tmp_path / "venv" / "Scripts" / "python.exe")

    corrida = empaquetar(tmp_path, python=tmp_path / "venv" / "Scripts")

    assert corrida.returncode != 0
    assert not (tmp_path / "salida" / "paquete.zip").exists()
