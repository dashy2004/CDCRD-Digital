"""De la foto del modelo (formato `puente` 1.0) a lo que se dibuja: las tablas crudas, o el eje y la obra.

Lo que la foto no trae se toma de un complemento escrito a mano, con la forma de un `puente-obra` parcial.
El complemento solo rellena huecos: si contradice a la foto, es un error. Lo que la foto no define sin
ambigüedad (signo del esviaje y del desfase, orientacion de una columna rectangular) no se interpreta.
"""
from __future__ import annotations

import copy

from .lectura import TABLAS, TABLAS_DE_CABLES
from .modelo import NoSoportado

CERCA = 0.001               # m, entre estaciones y medidas de la foto, del eje y del complemento
NO_SE_DIBUJAN = {"diafragmas": "diafragmas", "tendones": "tendones"}


def _es_foto(puente: dict) -> bool:
    return puente.get("formato") == "puente" and str(puente.get("version", "")).split(".")[0] == "1"


def datos_de(d: dict) -> dict:
    """Los datos de `leer`. Si llega una foto, los arma con las tablas de CSiBridge que lleva sin interpretar."""
    if d.get("formato") != "puente":
        return d
    if not _es_foto(d):
        raise ValueError("se esperaba un archivo de formato puente, version 1")
    unidades = d.get("unidades") or {}
    if (unidades.get("fuerza"), unidades.get("longitud"), unidades.get("temperatura")) != ("kN", "m", "C"):
        raise ValueError("la foto debe venir en kN, m, C")
    tablas = (d.get("extra") or {}).get("tablas_csibridge") or {}
    faltan = [t for t in TABLAS + (TABLAS_DE_CABLES if d.get("tendones") else ()) if t not in tablas]
    if faltan:
        raise ValueError(f"a la foto le faltan {len(faltan)} tablas de CSiBridge en «extra.tablas_csibridge»: {'; '.join(faltan)}")
    o = d.get("origen") or {}
    return {"modelo": o.get("archivo") or "sin nombre en la foto", "leido": o.get("extraido") or "sin fecha",
            "programa": f"{o.get('programa', '')} {o.get('version', '')}".strip(), "unidades": "kN, m, C",
            "tablas": {**{t: [] for t in TABLAS_DE_CABLES}, **copy.deepcopy(tablas)}}


def separar(puente: dict, complemento: dict | None = None, omitir: bool = False) -> tuple[dict, dict]:
    """(eje, obra). Con `omitir`, sigue aunque el modelo tenga piezas que el plano no dibuja."""
    if not _es_foto(puente):
        raise ValueError("se esperaba un archivo de formato puente, version 1")
    sobra = [f"{len(puente[c])} {n}" for c, n in NO_SE_DIBUJAN.items() if puente.get(c)]
    if sobra and not omitir:
        raise NoSoportado(f"el modelo tiene {' y '.join(sobra)} que el plano no dibuja; añada --omitir para dibujar el resto")
    eje = (puente.get("eje") or {}).get("eje_puente")
    if not eje:
        raise NoSoportado("la foto no trae «eje.eje_puente», el eje con curvas y peraltes; dibuje con el archivo del eje y la obra")
    deducida = {"formato": "puente-obra", "version": "1.0", "id": puente.get("id", ""),
                "tablero": _tablero(puente, bool((puente["eje"].get("planta") or {}).get("recta"))),
                "apoyos": _apoyos(puente, eje)}
    extra = copy.deepcopy(complemento or {})
    ajenas = sorted(set(extra) - {"formato", "version", "id", "tablero", "apoyos"})
    if ajenas:
        raise ValueError(f"complemento: no se reconoce «{ajenas[0]}»")
    obra = _rellenar(deducida, {k: extra[k] for k in ("tablero", "apoyos") if k in extra}, "complemento")
    faltan = _huecos(obra)
    if faltan:
        raise ValueError(f"la foto no dice {', '.join(faltan)}; escribalo en el complemento")
    return copy.deepcopy(eje), obra


# ---- tablero -----------------------------------------------------------------------
def _tablero(puente: dict, recto: bool) -> dict:
    tableros = puente["secciones"]["tableros"]
    if len(tableros) != 1:
        raise NoSoportado(f"el modelo define {len(tableros)} secciones de tablero; se dibuja una sola en todo el puente")
    (t,) = tableros
    if t.get("desfase_eje"):
        raise NoSoportado(f"el tablero esta corrido {t['desfase_eje']} m del eje; se dibuja centrado")
    d = {c: t.get(c) for c in ("tipo", "ancho_total", "espesor_losa", "separaciones", "voladizo_izquierdo", "voladizo_derecho")}
    d["vigas_en_planta"] = "paralelas-al-eje" if recto else None
    if t["tipo"] == "vigas-t":
        return {**d, "canto_total": t.get("canto_total"), "alma": {c: (t.get("alma") or {}).get(c) for c in ("exterior", "interior")}}
    if t["tipo"] != "vigas-i-prefabricadas":
        raise NoSoportado(f"no se sabe dibujar un tablero «{t['tipo']}»")
    nombres = set(t.get("vigas") or [])
    if len(nombres) != 1:
        raise NoSoportado(f"se dibuja un tablero con todas las vigas iguales y la foto dice {sorted(nombres)}")
    medidas = {v["nombre"]: v.get("medidas") for v in puente["secciones"]["vigas"]}.get(nombres.pop())
    if not medidas:
        raise NoSoportado("la foto no trae las medidas de la viga")
    cartela = t.get("cartela_losa")
    if cartela is None and None not in (t.get("canto_total"), t.get("espesor_losa")):
        cartela = round(t["canto_total"] - t["espesor_losa"] - medidas["canto"], 6)
    return {**d, "cartela_losa": cartela, "viga": dict(medidas)}


# ---- apoyos ------------------------------------------------------------------------
def _apoyos(puente: dict, eje: dict) -> list[dict]:
    lados = {e["lado"]: e for e in puente["estribos"]}
    if sorted(lados) != ["fin", "inicio"] or len(puente["estribos"]) != 2:
        raise NoSoportado("se dibuja un puente con un estribo al inicio y otro al fin")
    marcos = {m["nombre"]: m for m in puente["secciones"].get("marcos") or []}
    en_foto = [lados["inicio"], *sorted(puente["pilas"], key=lambda p: p["estacion"]), lados["fin"]]
    en_eje = eje.get("apoyos") or []
    if len(en_foto) != len(en_eje) or any(abs(a["estacion"] - b["estacion"]) > CERCA for a, b in zip(en_foto, en_eje)):
        raise ValueError(f"los apoyos del modelo estan en {[a['estacion'] for a in en_foto]} y los del eje en {[b['estacion'] for b in en_eje]}")
    return [_apoyo(a, b["nombre"], marcos) for a, b in zip(en_foto, en_eje)]


def _apoyo(a: dict, nombre: str, marcos: dict) -> dict:
    for campo in ("esviaje_deg", "desfase"):
        if a.get(campo):
            raise NoSoportado(f"{nombre}: «{campo}» vale {a[campo]} y el formato puente 1.0 no define su signo; dibuje con el archivo de la obra")
    d = {"nombre": nombre, "esviaje_deg": a.get("esviaje_deg"), "desfase": a.get("desfase")}
    if "columnas" not in a:
        return {**d, "estribo": {"largo": None, "espesor": None, "cota_superior": a["cota_cabezal"], "cota_base": None}}
    cabezal = a.get("cabezal") or {}
    seccion = _marco(marcos, cabezal.get("seccion"), nombre)
    if seccion.get("forma", "rectangular") != "rectangular":
        raise NoSoportado(f"{nombre}: el cabezal no es rectangular")
    columnas = a.get("columnas") or []
    return {**d, "pila": {
        "cabezal": {"largo": cabezal.get("longitud"), "ancho": seccion.get("b"), "canto": seccion.get("h"), "cota_superior": a["cota_cabezal"]},
        "columnas": [{"distancia": c["distancia"], "altura": c["altura"], **_columna(_marco(marcos, c["seccion"], nombre), nombre)} for c in columnas]
        or None}}


def _marco(marcos: dict, seccion: str | None, nombre: str) -> dict:
    if seccion and seccion not in marcos:
        raise ValueError(f"{nombre}: la foto no trae la seccion «{seccion}» en «secciones.marcos»")
    return marcos.get(seccion, {})


def _columna(m: dict, nombre: str) -> dict:
    if m["forma"] == "circular":
        return {"diametro": m.get("diametro")}
    if m["forma"] != "rectangular":
        raise NoSoportado(f"{nombre}: no se sabe dibujar una columna de forma «{m['forma']}»")
    if m.get("b") != m.get("h"):
        raise NoSoportado(f"{nombre}: el formato puente 1.0 no dice hacia donde mira la columna de {m.get('b')} x {m.get('h')}; "
                          "dibuje con el archivo de la obra")
    return {"ancho": m.get("b"), "fondo": m.get("h")}


# ---- complemento -------------------------------------------------------------------
def _rellenar(foto, extra, donde: str):
    """La foto con sus huecos (None) tomados del complemento."""
    if foto is None:
        return extra
    if isinstance(foto, dict) and isinstance(extra, dict):
        ajenas = sorted(set(extra) - set(foto))
        if ajenas:
            raise ValueError(f"{donde}: no se reconoce «{ajenas[0]}»")
        return {k: _rellenar(v, extra[k], f"{donde}, {k}") if k in extra else v for k, v in foto.items()}
    if donde.endswith("apoyos") and isinstance(extra, list):
        por_nombre = {a.get("nombre"): a for a in extra}
        ajenos = sorted(str(n) for n in set(por_nombre) - {a["nombre"] for a in foto})
        if ajenos or len(por_nombre) != len(extra):
            raise ValueError(f"{donde}: apoyos repetidos o que no estan en el modelo {ajenos}")
        return [_rellenar(a, por_nombre.get(a["nombre"], {}), f"complemento, {a['nombre']}") for a in foto]
    numeros = all(isinstance(v, (int, float)) and not isinstance(v, bool) for v in (foto, extra))
    if foto == extra or (numeros and abs(foto - extra) <= CERCA):
        return foto
    raise ValueError(f"{donde}: dice {extra} y el modelo {foto}")


def _huecos(valor, donde: str = "") -> list[str]:
    if valor is None:
        return [f"«{donde}»"]
    if isinstance(valor, dict):
        return [h for k, v in valor.items() for h in _huecos(v, f"{donde}.{k}" if donde else k)]
    if isinstance(valor, list):
        return [h for i, v in enumerate(valor)
                for h in _huecos(v, f"{donde}[{v['nombre'] if isinstance(v, dict) and v.get('nombre') else i}]")]
    return []
