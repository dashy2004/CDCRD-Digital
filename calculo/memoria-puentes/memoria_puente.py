"""Memoria de diseno de puentes desde CSiBridge. Determinista: sin IA y sin internet.

  python memoria_puente.py --modelo copia.bdb --salida carpeta    # CSiBridge abierto sin modelo
  python memoria_puente.py --salida carpeta                        # igual, sobre la instancia ya abierta
  python memoria_puente.py --datos carpeta\\datos.json --salida carpeta   # solo regenera el documento

memoria.json debe declarar en `datos_diseno` los f'c, el f'ci, la exposicion y el reparto de carga viva,
cada uno con su fuente (ver README). Los limites de tension salen del archivo `limites_archivo`.
"""
from __future__ import annotations

import argparse
import glob
import json
import logging
import os
import shutil
import subprocess
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)

from documento import generar          # noqa: E402
from entradas import EntradaIncompleta, plantilla, validar, validar_config      # noqa: E402
from limites import validar_archivo      # noqa: E402

log = logging.getLogger("memoria_puente")

CFG_DEFECTO = {
    "titulo": "", "subtitulo": "", "elaboro": "", "reviso": "", "marca": "BORRADOR",
    "estado": "Borrador para revisión", "puente": "", "aviso": "",
    "tolerancia_pct": 1.0, "tolerancia_tension_pct": 3.0,
    "datos_diseno": plantilla(), "limites_archivo": "", "resistencia": {}, "alternativas": [], "casos": {},
    "patrones_en_etapas": None, "paso_transferencia": None, "casos_resultados": [], "combinaciones": {},
    "no_comprobado_extra": [], "capturas": True,
}


def leer_json(ruta: str) -> dict:
    with open(ruta, encoding="utf-8-sig") as f:
        return json.load(f)


def escribir_json(ruta: str, dato: dict) -> None:
    with open(ruta, "w", encoding="utf-8") as f:
        json.dump(dato, f, ensure_ascii=False, indent=2)


def preparar_config(ruta_cfg: str) -> tuple:
    """(configuracion validada, archivo de limites o None). Falla antes de tocar CSiBridge."""
    cfg = {**CFG_DEFECTO, **leer_json(ruta_cfg)}
    for vieja in ("fc_kPa", "limites"):
        if vieja in cfg:
            raise EntradaIncompleta("«%s» ya no se usa: el f'c va en datos_diseno y los límites en limites_archivo"
                                    % vieja)
    validar(cfg["datos_diseno"])
    validar_config(cfg)
    for alt in cfg["alternativas"]:
        validar({**cfg["datos_diseno"], **alt["datos_diseno"]})
    archivo = None
    if cfg["limites_archivo"]:
        ruta = os.path.join(os.path.dirname(os.path.abspath(ruta_cfg)), cfg["limites_archivo"])
        if not os.path.isfile(ruta):
            raise EntradaIncompleta("no existe el archivo de límites %s" % ruta)
        archivo = leer_json(ruta)
        validar_archivo(archivo)
        cfg["_limites_nombre"] = os.path.basename(ruta)
    return cfg, archivo


def copiar_modelo(origen: str, carpeta: str) -> str:
    """Copia el .bdb con sus archivos de resultados a `carpeta`; el original no se abre."""
    os.makedirs(carpeta, exist_ok=True)
    if os.path.abspath(os.path.dirname(origen)).lower() == os.path.abspath(carpeta).lower():
        raise ValueError("--modelo no puede estar en la carpeta de trabajo de --salida: indique el original")
    base = os.path.splitext(os.path.abspath(origen))[0]
    for ruta in glob.glob(glob.escape(base) + ".*"):
        shutil.copy2(ruta, carpeta)
    return os.path.join(carpeta, os.path.basename(origen))


def procesos_csibridge() -> list:
    r = subprocess.run(["tasklist", "/FI", "IMAGENAME eq CSiBridge.exe", "/FO", "CSV", "/NH"],
                       capture_output=True, text=True)
    return [int(x.split('","')[1]) for x in r.stdout.splitlines() if x.startswith('"')]


def extraer(args, cfg: dict) -> dict:
    """Lee el modelo (y toma capturas). Solo aqui se toca CSiBridge."""
    from extraer import Lector, KN_M_C, llamar, nombres
    from Bridge import Bridge
    from comthread import run_in_com

    def trabajo() -> dict:
        prestada = False
        b = Bridge()
        # El servidor de CSiBridge exige el turno en cada llamada: se toma aqui y se suelta al terminar.
        turno = b.tomar_turno("memoria de puentes (memoria_puente.py)", "leer el modelo y tomar capturas")
        if not turno["ok"]:
            raise RuntimeError(turno["error"])
        try:
            return con_turno(b, prestada)
        finally:
            b.soltar_turno()

    def con_turno(b, prestada: bool) -> dict:
        if args.modelo:
            # CSiBridge admite una sola instancia: nunca se arranca otra; se usa la abierta si no tiene modelo.
            if not procesos_csibridge():
                raise RuntimeError("abra CSiBridge sin ningun modelo y repita: este programa no lo arranca")
            actual = b._modelo().GetModelFilename(True)
            if actual and os.path.isfile(actual):
                raise RuntimeError("CSiBridge ya tiene un modelo abierto: cierrelo usted, o ejecute sin --modelo")
            prestada = True
        try:
            m = b._modelo()
            if args.modelo:
                copia = copiar_modelo(args.modelo, os.path.join(args.salida, "trabajo"))
                llamar("File.OpenFile", m.File.OpenFile, copia)
                b._refijar_modelo()                 # el modelo del turno pasa a ser la copia recien abierta
                llamar("SetPresentUnits", m.SetPresentUnits, KN_M_C)
                existentes = nombres(m.RespCombo)
                for nombre, miembros in cfg["combinaciones"].items():
                    if nombre not in existentes:
                        r = b.crear_combinacion(nombre, miembros)
                        if not r["ok"]:
                            log.warning("combinacion %s: %s", nombre, r["error"])
            if m.GetPresentUnits() != KN_M_C:
                raise RuntimeError("el modelo abierto no esta en kN, m, C: cambielo o use --modelo")
            datos = Lector(b, dict(cfg)).todo()
            if cfg["capturas"]:
                try:
                    from capturar import capturar
                    datos["capturas"] = capturar(b, datos, args.salida)
                except Exception as e:
                    log.exception("capturas")
                    datos["capturas"] = []
                    datos["no_leido"].append("Capturas: fallaron (%s)." % str(e)[:200])
            return datos
        finally:
            if prestada:
                b._modelo().InitializeNewModel(KN_M_C)   # se devuelve vacia, sin guardar

    return run_in_com(trabajo)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--salida", required=True, help="carpeta de la memoria (fuera del repositorio)")
    ap.add_argument("--modelo", help="modelo .bdb a copiar y abrir en una instancia propia")
    ap.add_argument("--datos", help="datos.json ya leido: no se conecta a CSiBridge")
    ap.add_argument("--config", help="memoria.json; por defecto <salida>\\memoria.json")
    ap.add_argument("--sin-pdf", action="store_true")
    args = ap.parse_args(argv)
    logging.basicConfig(level=logging.WARNING, format="%(levelname)s %(message)s")
    args.salida = os.path.abspath(args.salida)
    os.makedirs(args.salida, exist_ok=True)
    ruta_cfg = args.config or os.path.join(args.salida, "memoria.json")
    if not os.path.isfile(ruta_cfg):
        escribir_json(ruta_cfg, CFG_DEFECTO)
    try:
        cfg, archivo = preparar_config(ruta_cfg)
    except EntradaIncompleta as e:
        sys.stdout.write("%s\nComplete %s y repita.\n" % (e, ruta_cfg))
        return 1

    ruta_datos = args.datos or os.path.join(args.salida, "datos.json")
    if args.datos:
        datos = leer_json(args.datos)
    else:
        datos = extraer(args, cfg)
        escribir_json(ruta_datos, datos)

    docx = os.path.join(args.salida, "memoria-puente.docx")
    mem = generar(datos, cfg, docx, os.path.dirname(os.path.abspath(ruta_datos)), archivo)
    sys.stdout.write("DOCX: %s\ncomprobaciones: %d, limites: %d, sin comprobar: %d\n"
                     % (docx, len(mem.comprobaciones), len(mem.limites), len(mem.pendientes)))
    if not args.sin_pdf:
        motor = os.path.join(AQUI, "..", "memoria-diseno", "word_pdf.ps1")
        pdf = os.path.splitext(docx)[0] + ".pdf"
        shell = shutil.which("pwsh") or shutil.which("powershell")
        r = subprocess.run([shell, "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", motor,
                            "-Docx", docx, "-Pdf", pdf], capture_output=True, text=True)
        if r.returncode or not os.path.isfile(pdf):
            sys.stdout.write("PDF no generado (requiere Microsoft Word): %s\n" % r.stderr.strip()[:300])
            return 2
        sys.stdout.write("PDF: %s (%s)\n" % (pdf, r.stdout.strip()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
