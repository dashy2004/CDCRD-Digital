"""Linea de ordenes: leer el modelo o el eje, dibujar, convertir a DWG y contrastar."""
from __future__ import annotations

import argparse
import datetime
import json
import shutil
import sys
import tempfile
from pathlib import Path

import ezdxf

from . import contraste, contraste_eje, contrato, laminas, laminas_eje, lectura, obra, salida, turno_csibridge
from .modelo import desde_tablas
from .papel import CAMPOS


def _leer_json(ruta: Path) -> dict:
    d = json.loads(ruta.read_text(encoding="utf-8"))
    if not isinstance(d, dict):
        raise ValueError(f"{ruta.name} no contiene un objeto JSON")
    return d


def _leer(a) -> int:
    datos = turno_csibridge.leer_con_turno(lectura.leer_modelo, a.sesion, a.modelo, a.servidor)
    a.datos.parent.mkdir(parents=True, exist_ok=True)
    a.datos.write_text(json.dumps(datos, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"modelo {datos['modelo']}\ndatos  {a.datos}")
    return 0


def _hermanos(dxf: Path) -> list[Path]:
    """Los archivos que una entrega con este nombre puede haber dejado."""
    return [r for r in (dxf, dxf.with_suffix(".dwg"), *sorted(dxf.parent.glob(f"{dxf.stem}-P-??.png"))) if r.exists()]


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


def _sin_laminas_viejas(dxf: Path, doc) -> None:
    """Las imagenes de una entrega anterior con mas laminas no se quedan junto al plano nuevo."""
    nuevas = {f"{dxf.stem}-{h.name}.png" for h in doc.layouts if not h.is_modelspace}
    sobran = [r.name for r in _hermanos(dxf) if r.suffix == ".png" and r.name not in nuevas]
    if sobran:
        raise ValueError(f"el plano nuevo tiene menos laminas; borre {', '.join(sobran)} o use otro nombre")


def _dibujar(a) -> int:
    datos = contrato.datos_de(_leer_json(a.datos))
    return _hacer(a, lambda campos: laminas.dibujar(desde_tablas(datos), campos), *_contra_modelo(datos))


def _dibujar_eje(a) -> int:
    eje, piezas = _leer_json(a.eje), _leer_json(a.obra)
    return _hacer(a, lambda campos: laminas_eje.dibujar(obra.desde_archivos(eje, piezas), campos), *_contra_eje(eje, piezas))


def _separar(a) -> int:
    for r in (a.eje, a.obra):
        if r.exists() and not a.reemplazar:
            raise ValueError(f"ya existe {r.name}; use otro nombre o --reemplazar")
    eje, piezas = contrato.separar(_leer_json(a.puente), _leer_json(a.complemento) if a.complemento else None, a.omitir)
    obra.desde_archivos(eje, piezas)                        # si no se puede dibujar, se dice ahora
    for ruta, doc in ((a.eje, eje), (a.obra, piezas)):
        ruta.parent.mkdir(parents=True, exist_ok=True)
        ruta.write_text(json.dumps(doc, ensure_ascii=False, indent=1), encoding="utf-8")
        print(ruta)
    return 0


def _contra_modelo(datos: dict):
    origen = f"Modelo: {datos.get('modelo', 'sin nombre en los datos')}. Leído: {datos.get('leido', 'sin fecha')}."
    return lambda doc: contraste.comparar(doc, datos), origen


def _contra_eje(eje: dict, piezas: dict):
    origen = f"Eje: {eje.get('id', 'sin nombre')}. Obra: {piezas.get('id', 'sin nombre')}."
    return lambda doc: contraste_eje.comparar(doc, eje, piezas), origen


def _hacer(a, dibujar, comparar, origen: str) -> int:
    """Hace todo en una carpeta temporal y solo entrega el plano si pasa el contraste."""
    dxf = a.salida.with_suffix(".dxf")
    _comprobar_destino(a, dxf)
    doc = dibujar({"fecha": datetime.date.today().isoformat(), **(_leer_json(a.cajetin) if a.cajetin else {})})
    _sin_laminas_viejas(dxf, doc)
    dxf.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as t:
        hechos = [salida.guardar_dxf(doc, Path(t) / dxf.name)]
        if a.dwg:
            hechos.append(salida.convertir(hechos[0], hechos[0].with_suffix(".dwg")))
        resultados = [_contrastar_uno(r, comparar, origen) for r in hechos]
        informes = [r for _, r in resultados]
        if any(malas for malas, _ in resultados):
            for r in informes:
                _entregar(r, dxf.parent / f"RECHAZADO-{r.name}")
            print("El plano NO se entrega: no coincide con los datos.", file=sys.stderr)
            return 1
        imagenes = salida.png(doc, Path(t), dxf.stem) if a.png else []
        for r in [*hechos, *imagenes, *informes]:
            _entregar(r, dxf.parent / r.name)
    return 0


def _entregar(origen: Path, destino: Path) -> None:
    shutil.copyfile(origen, destino)
    print(f"{destino.suffix[1:].upper():<6} {destino}")


def _contrastar_uno(ruta: Path, comparar, origen: str) -> tuple[int, Path]:
    """(medidas fuera de tolerancia, informe). El DWG se vuelve a pasar a DXF para medir lo que quedo dentro."""
    if ruta.suffix.lower() == ".dwg":
        with tempfile.TemporaryDirectory() as t:
            doc = ezdxf.readfile(salida.convertir(ruta, Path(t) / "vuelta.dxf"))
    else:
        doc = ezdxf.readfile(ruta)
    medidas = comparar(doc)
    informe = ruta.with_name(f"{ruta.stem}-contraste-{ruta.suffix[1:].lower()}.md")
    informe.write_text(origen + "\n\n" + contraste.informe(medidas), encoding="utf-8")
    malas = [m for m in medidas if not m.pasa]
    print(f"{'PASA  ' if not malas else 'FALLA '} {ruta.name}: {len(medidas) - len(malas)}/{len(medidas)} medidas")
    for m in malas:
        print(f"  {m.nombre}: plano {m.plano:.4f}, debe ser {m.modelo:.4f}")
    return len(malas), informe


def _contrastar(plano: Path, comparar, origen: str) -> int:
    return 1 if _contrastar_uno(plano, comparar, origen)[0] else 0


def _opciones_de_salida(o, accion) -> None:
    o.add_argument("salida", type=Path, help="archivo .dxf")
    o.add_argument("--cajetin", type=Path, help="JSON con " + ", ".join(CAMPOS))
    o.add_argument("--dwg", action="store_true", help="tambien DWG, con ODA File Converter")
    o.add_argument("--png", action="store_true", help="una imagen por lamina")
    o.add_argument("--reemplazar", action="store_true", help="permite escribir encima de un plano que ya existe")
    o.set_defaults(accion=accion)


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(prog="planos-csibridge", description=__doc__)
    sub = ap.add_subparsers(dest="orden", required=True)
    o = sub.add_parser("leer", help="lee el modelo abierto en CSiBridge, sin cambiarlo y con el turno del servidor")
    o.add_argument("datos", type=Path, help="JSON que se escribe")
    o.add_argument("--modelo", required=True, help="nombre o ruta del .bdb que debe estar abierto")
    o.add_argument("--sesion", required=True, help="quien toma el turno de CSiBridge")
    o.add_argument("--servidor", type=Path, help="carpeta mcp/bridge/src del servidor, si no es la de este repositorio")
    o.set_defaults(accion=_leer)
    o = sub.add_parser("dibujar", help="puente de un vano recto; no necesita CSiBridge")
    o.add_argument("datos", type=Path, help="JSON de leer, o una foto del modelo (formato puente) con sus tablas")
    _opciones_de_salida(o, _dibujar)
    o = sub.add_parser("dibujar-eje", help="puente de uno o varios vanos sobre un eje con curva y peralte")
    o.add_argument("eje", type=Path, help="JSON del eje (formato eje-puente)")
    o.add_argument("obra", type=Path, help="JSON del tablero, las pilas y los estribos (formato puente-obra)")
    _opciones_de_salida(o, _dibujar_eje)
    o = sub.add_parser("separar", help="saca el eje y la obra de una foto del modelo (formato puente)")
    o.add_argument("puente", type=Path)
    o.add_argument("eje", type=Path, help="JSON que se escribe")
    o.add_argument("obra", type=Path, help="JSON que se escribe")
    o.add_argument("--complemento", type=Path, help="JSON con lo que la foto no trae, como un puente-obra parcial")
    o.add_argument("--omitir", action="store_true", help="sigue aunque haya diafragmas o tendones, que no se dibujan")
    o.add_argument("--reemplazar", action="store_true", help="permite escribir encima")
    o.set_defaults(accion=_separar)
    o = sub.add_parser("contrastar", help="mide un DXF o DWG de «dibujar» contra los datos")
    o.add_argument("datos", type=Path)
    o.add_argument("plano", type=Path)
    o.set_defaults(accion=lambda a: _contrastar(a.plano, *_contra_modelo(contrato.datos_de(_leer_json(a.datos)))))
    o = sub.add_parser("contrastar-eje", help="mide un DXF o DWG de «dibujar-eje» contra el eje y la obra")
    o.add_argument("eje", type=Path)
    o.add_argument("obra", type=Path)
    o.add_argument("plano", type=Path)
    o.set_defaults(accion=lambda a: _contrastar(a.plano, *_contra_eje(_leer_json(a.eje), _leer_json(a.obra))))
    a = ap.parse_args(argv)
    try:
        return a.accion(a)
    except (lectura.ErrorLectura, ValueError, OSError, RuntimeError) as e:
        print(f"ERROR: {e}", file=sys.stderr)
        return 2
    except (TypeError, AttributeError) as e:
        print(f"ERROR: un dato tiene otra forma de la esperada: {e}", file=sys.stderr)
        return 2
    except (KeyError, IndexError, StopIteration) as e:
        print(f"ERROR: a los datos les falta algo que el plano necesita: {e!r}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
