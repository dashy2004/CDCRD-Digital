"""Linea de ordenes: leer el modelo abierto, dibujar, convertir a DWG y contrastar."""
from __future__ import annotations

import argparse
import datetime
import json
import shutil
import sys
import tempfile
from pathlib import Path

import ezdxf

from . import contraste, lectura, salida
from .laminas import CAMPOS, dibujar
from .modelo import desde_tablas


def _leer_json(ruta: Path) -> dict:
    return json.loads(ruta.read_text(encoding="utf-8"))


def _leer(a) -> int:
    datos = lectura.leer_modelo()
    a.datos.parent.mkdir(parents=True, exist_ok=True)
    a.datos.write_text(json.dumps(datos, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"modelo {datos['modelo']}\ndatos  {a.datos}")
    return 0


def _hermanos(dxf: Path) -> list[Path]:
    """Los archivos que una entrega con este nombre puede haber dejado."""
    return [r for r in (dxf, dxf.with_suffix(".dwg"), *sorted(dxf.parent.glob(f"{dxf.stem}-P-0?.png"))) if r.exists()]


def _comprobar_destino(a, dxf: Path) -> None:
    viejos = _hermanos(dxf)
    if viejos and not a.reemplazar:
        raise ValueError(f"ya existe {', '.join(r.name for r in viejos)}; puede tener cambios hechos a mano. "
                         "Use otro nombre o --reemplazar")
    for r in viejos:
        if (r.suffix == ".dwg" and not a.dwg) or (r.suffix == ".png" and not a.png):
            raise ValueError(f"{r.name} quedaria viejo junto al plano nuevo: añada --{r.suffix[1:]} o use otro nombre")
        try:
            with r.open("r+b"):
                pass
        except OSError as e:
            raise ValueError(f"{r.name} esta abierto en otro programa; cierrelo y repita") from e


def _dibujar(a) -> int:
    """Hace todo en una carpeta temporal y solo entrega el plano si pasa el contraste."""
    dxf = a.salida.with_suffix(".dxf")
    _comprobar_destino(a, dxf)
    datos = _leer_json(a.datos)
    campos = {"fecha": datetime.date.today().isoformat(), **(_leer_json(a.cajetin) if a.cajetin else {})}
    doc = dibujar(desde_tablas(datos), campos)
    dxf.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        hechos = [salida.guardar_dxf(doc, Path(t) / dxf.name)]
        if a.dwg:
            hechos.append(salida.convertir(hechos[0], hechos[0].with_suffix(".dwg")))
        resultados = [_contrastar_uno(r, datos) for r in hechos]
        informes = [r for _, r in resultados]
        if any(malas for malas, _ in resultados):
            for r in informes:
                _entregar(r, dxf.parent / f"RECHAZADO-{r.name}")
            print("El plano NO se entrega: no coincide con el modelo.", file=sys.stderr)
            return 1
        imagenes = salida.png(doc, Path(t), dxf.stem) if a.png else []
        for r in [*hechos, *imagenes, *informes]:
            _entregar(r, dxf.parent / r.name)
    return 0


def _entregar(origen: Path, destino: Path) -> None:
    shutil.copyfile(origen, destino)
    print(f"{destino.suffix[1:].upper():<6} {destino}")


def _contrastar_uno(ruta: Path, datos: dict) -> tuple[int, Path]:
    """(medidas fuera de tolerancia, informe). El DWG se vuelve a pasar a DXF para medir lo que quedo dentro."""
    if ruta.suffix.lower() == ".dwg":
        with tempfile.TemporaryDirectory() as t:
            doc = ezdxf.readfile(salida.convertir(ruta, Path(t) / "vuelta.dxf"))
    else:
        doc = ezdxf.readfile(ruta)
    medidas = contraste.comparar(doc, datos)
    informe = ruta.with_name(f"{ruta.stem}-contraste-{ruta.suffix[1:].lower()}.md")
    origen = f"Modelo: {datos.get('modelo', 'sin nombre en los datos')}. Leído: {datos.get('leido', 'sin fecha')}.\n\n"
    informe.write_text(origen + contraste.informe(medidas), encoding="utf-8")
    malas = [m for m in medidas if not m.pasa]
    print(f"{'PASA  ' if not malas else 'FALLA '} {ruta.name}: {len(medidas) - len(malas)}/{len(medidas)} medidas")
    for m in malas:
        print(f"  {m.nombre}: plano {m.plano:.4f}, modelo {m.modelo:.4f}")
    return len(malas), informe


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="planos-csibridge", description=__doc__)
    sub = ap.add_subparsers(dest="orden", required=True)
    o = sub.add_parser("leer", help="lee el modelo abierto en CSiBridge, sin cambiarlo")
    o.add_argument("datos", type=Path, help="JSON que se escribe")
    o.set_defaults(accion=_leer)
    o = sub.add_parser("dibujar", help="hace el DXF y lo contrasta con el modelo; no necesita CSiBridge")
    o.add_argument("datos", type=Path)
    o.add_argument("salida", type=Path, help="archivo .dxf")
    o.add_argument("--cajetin", type=Path, help="JSON con " + ", ".join(CAMPOS))
    o.add_argument("--dwg", action="store_true", help="tambien DWG, con ODA File Converter")
    o.add_argument("--png", action="store_true", help="una imagen por lamina")
    o.add_argument("--reemplazar", action="store_true", help="permite escribir encima de un plano que ya existe")
    o.set_defaults(accion=_dibujar)
    o = sub.add_parser("contrastar", help="mide un DXF o DWG ya hecho contra los datos")
    o.add_argument("datos", type=Path)
    o.add_argument("plano", type=Path)
    o.set_defaults(accion=lambda a: 1 if _contrastar_uno(a.plano, _leer_json(a.datos))[0] else 0)
    a = ap.parse_args(argv)
    try:
        return a.accion(a)
    except (lectura.ErrorLectura, ValueError, OSError, RuntimeError) as e:
        print(f"ERROR: {e}", file=sys.stderr)
        return 2
    except (KeyError, IndexError, StopIteration) as e:
        print(f"ERROR: a los datos les falta algo que el plano necesita: {e!r}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
