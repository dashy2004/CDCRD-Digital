"""Puentes validos en el limite de lo que se dibuja, y planos alterados que el contraste debe rechazar."""
import copy
import json
import math
from pathlib import Path

import pytest

from planos_csibridge import __main__ as cli
from planos_csibridge import contraste_eje, laminas_eje, obra
from planos_csibridge.contraste import _clave
from planos_csibridge.eje import Eje

EJEMPLOS = Path(__file__).parent.parent / "ejemplos"


def _leer(nombre):
    return tuple(json.loads((EJEMPLOS / f"{nombre}-{que}.json").read_text(encoding="utf-8")) for que in ("eje", "obra"))


@pytest.fixture(scope="module")
def curvo():
    return _leer("curvo")


def _puente(elementos, apoyos, esviajes, acimut=0, peraltes=None, pendiente=0.01, separaciones=(2.2, 2.2, 2.2), voladizo=1.0, luces=None):
    """Puente inventado de vigas T, de 9 m de ancho, con los asientos 0.25 m por debajo de la viga mas baja."""
    largo = sum(e["longitud"] for e in elementos)
    eje = {"formato": "eje-puente", "version": "1.0", "unidades": {"longitud": "m", "angulo": "grados", "pendiente": "m/m"},
           "planta": {"estacion_inicial": 0, "punto_inicial": {"este": 5000, "norte": 9000}, "acimut_inicial_deg": acimut, "elementos": elementos},
           "rasante": {"pvis": [{"estacion": 0, "cota": 100}, {"estacion": largo, "cota": 100 + pendiente * largo}]},
           "peraltes": [{"estacion": s, "izquierda": i, "derecha": d} for s, i, d in peraltes or [(0, -0.02, -0.02), (largo, -0.02, -0.02)]],
           "seccion": {"ancho_calzada": 7}, "apoyos": [{"nombre": f"A{i}", "estacion": s, "tipo": "pila"} for i, s in enumerate(apoyos)]}
    eje["apoyos"][0]["tipo"] = eje["apoyos"][-1]["tipo"] = "estribo"
    if luces:
        eje["luces"] = luces
    tablero = {"tipo": "vigas-t", "ancho_total": 9.0, "espesor_losa": 0.2, "canto_total": 1.5, "alma": {"exterior": 0.4, "interior": 0.35},
               "separaciones": list(separaciones), "voladizo_izquierdo": voladizo, "voladizo_derecho": voladizo, "vigas_en_planta": "paralelas-al-eje"}
    g, piezas = Eje(eje), []
    for a, esviaje in zip(eje["apoyos"], esviajes, strict=True):
        bajo = round(min(g.superficie(g.cruce(a["estacion"], math.radians(esviaje), d)[0], d) for d in (-3.3, -1.1, 1.1, 3.3)) - 1.5 - 0.25, 3)
        ancho = round(9 / math.cos(math.radians(esviaje)) + 1, 2)
        cuerpo = {"estribo": {"largo": ancho, "espesor": 1.2, "cota_superior": bajo, "cota_base": bajo - 4}} if a["tipo"] == "estribo" else {
            "pila": {"cabezal": {"largo": ancho, "ancho": 1.4, "canto": 1.1, "cota_superior": bajo}, "columnas": [{"distancia": ancho / 2, "altura": 7, "diametro": 1.1}]}}
        piezas.append({"nombre": a["nombre"], "esviaje_deg": esviaje, **cuerpo})
    return eje, {"formato": "puente-obra", "version": "1.0", "tablero": tablero, "apoyos": piezas}


def _recta(largo=80):
    return [{"tipo": "tangente", "longitud": largo}]


def _arco(largo, radio, sentido="derecha"):
    return [{"tipo": "arco", "longitud": largo, "radio": radio, "sentido": sentido}]


def _dibujo(datos):
    return laminas_eje.dibujar(obra.desde_archivos(*copy.deepcopy(datos)))


def _malas(doc, datos):
    return " | ".join(m.nombre for m in contraste_eje.comparar(doc, *datos) if not m.pasa)


def _entidad(doc, clave):
    return next(e for hoja in doc.layouts for e in hoja if _clave(e) == clave)


@pytest.mark.parametrize("datos", [
    pytest.param(_puente(_recta(), (20, 50), (40, 40)), id="esviaje grande, la elevacion pasa de los estribos"),
    pytest.param(_puente(_recta(), (20, 50), (0, 0), peraltes=[(0, -0.02, -0.02), (20, -0.02, -0.02), (50, -0.02, 0.02), (80, -0.02, 0.02)]),
                 id="el peralte derecho cambia de signo dentro del vano"),
    pytest.param(_puente(_recta(), (20, 50), (0, 0), separaciones=(2.333,) * 3, voladizo=0.8), id="separaciones en tercios"),
    pytest.param(_puente(_recta(), (10, 30.3334, 50.6668, 71.0002), (0, 0, 0, 0), luces=[20.333] * 3), id="luces redondeadas al milimetro"),
    pytest.param(_puente(_arco(200 * math.radians(20), 200, "izquierda") + _recta(120), (90, 120), (0, 0), acimut=20), id="el eje acaba justo al norte"),
    pytest.param(_puente(_recta(), (20, 50), (30, 30), acimut=240), id="linea de apoyo justo al norte"),
    pytest.param(_puente(_arco(80, 100.075), (20, 50), (0, 0)), id="radio con tercer decimal 5"),
    pytest.param(_puente(_recta(), (20, 50), (1e-8, 0.004)), id="esviaje que no se llega a leer"),
    pytest.param(_puente(_recta(), (0, 30), (0, 0)), id="el eje empieza en el estribo"),
    pytest.param(_puente(_recta(200), (4, 64, 124), (40, 0, 0)), id="la cota de la luz pasa del comienzo del eje"),
])
def test_puentes_validos_que_deben_pasar(datos):
    assert _malas(_dibujo(datos), datos) == ""


@pytest.mark.parametrize("decimales, angulo", [(3, 3), (4, 6)])
def test_acepta_inicios_redondeados(curvo, decimales, angulo):
    eje, piezas = copy.deepcopy(curvo)
    for el, t in zip(eje["planta"]["elementos"], Eje(eje).tramos):
        el["inicio"] = {"estacion": t.s0, "este": round(t.este, decimales), "norte": round(t.norte, decimales), "acimut_deg": round(math.degrees(t.acimut), angulo)}
    assert _malas(_dibujo((eje, piezas)), (eje, piezas)) == ""


def test_pendiente_escrita_en_un_corte_esviado():
    """Pendiente 1 %, bombeo 2 % y esviaje 25: el lado que sube con el avance se ve mas tendido."""
    datos = _leer("esviado")
    doc = _dibujo(datos)
    for lado, suma in (("izq", 1), ("der", -1)):
        ancho = 5.5 / math.cos(math.radians(25))
        debe = 100 * (suma * 5.5 * math.tan(math.radians(25)) * 0.01 - 0.11) / ancho
        assert _entidad(doc, f"soporte:1:peralte:{lado}").plain_text() == f"{debe:.2f} % EN EL CORTE"
        assert _entidad(doc, f"vano:1:peralte:{lado}").plain_text() == "-2.00 %"
    _entidad(doc, "soporte:1:peralte:izq").dxf.rotation += 1
    assert "inclinación" in _malas(doc, datos)


def test_corte_sin_puntos_repetidos_en_el_eje():
    for ancho in (8.8, 9.0, 9.35, 11.2, 12.4):
        corte = laminas_eje.ve.Corte(None, 0.0, 0.3)
        ds = corte.entre(-ancho / 2, ancho / 2)
        assert 0.0 in ds and min(b - a for a, b in zip(ds, ds[1:])) > 0.001


# ---- alteraciones ---------------------------------------------------------------------------
def _correr_cota(doc, clave, dx):
    cota = _entidad(doc, clave)
    for punto in ("defpoint", "defpoint2", "defpoint3", "text_midpoint"):
        cota.dxf.set(punto, cota.dxf.get(punto) + (dx, 0, 0))


def _vertices(doc, clave, cambio):
    e = _entidad(doc, clave)
    e.set_points(cambio([list(p) for p in e.get_points()]))


def _a_media_longitud(p):
    return [p[0], [(a + b) / 2 for a, b in zip(p[0], p[-1])]]


def _sin_sombreados(doc):
    for h in list(doc.modelspace().query("HATCH")):
        doc.modelspace().delete_entity(h)


@pytest.mark.parametrize("alterar, medida", [
    (lambda d: _correr_cota(d, "soporte:2:separacion:1", 1.5), "Puntos que mide cada cota"),
    (lambda d: _correr_cota(d, "elevacion:luz:1", 6), "Puntos que mide cada cota"),
    (lambda d: _vertices(d, "soporte:1:viga:1", lambda p: [p[0], p[1], p[3], p[2], *p[4:]]), "soporte:1: vigas"),
    (lambda d: _vertices(d, "planta:linea:2", _a_media_longitud), "Planta: línea de apoyo P-1"),
    (lambda d: _vertices(d, "vano:1:eje", _a_media_longitud), "vano:1: vigas"),
    (lambda d: _vertices(d, "planta:losa", lambda p: [[*p[0][:4], 0.8], *p[1:]]), "curvados"),
    (lambda d: setattr(_entidad(d, "planta:losa"), "closed", False), "abiertos"),
    (lambda d: d.layers.get("P-PILA").off(), "ocultos"),
    (lambda d: d.layers.get("P-VIGA").freeze(), "ocultos"),
    (lambda d: _entidad(d, "planta:eje").dxf.set("invisible", 1), "ocultos"),
    (lambda d: _entidad(d, "planta:eje").dxf.set("layer", "P-VENTANA"), "ocultos"),
    (lambda d: d.modelspace().add_line((0, 0), (9, 9)), "de más"),
    (_sin_sombreados, "de menos"),
])
def test_contraste_detecta_lo_que_no_cambia_ningun_numero(curvo, alterar, medida):
    doc = _dibujo(curvo)
    alterar(doc)
    assert medida in _malas(doc, curvo)


# ---- rechazos ---------------------------------------------------------------------------------
@pytest.mark.parametrize("cambiar, mensaje", [
    (lambda e, o: e.update(ecuaciones=[]), "ecuaciones"),
    (lambda e, o: e["planta"].update(ecuaciones=[]), "ecuaciones"),
    (lambda e, o: e["planta"]["elementos"][0].update(radio=100), "radio"),
    (lambda e, o: e["peraltes"][0].update(giro="borde interior"), "giro"),
    (lambda e, o: e["rasante"]["pvis"][1].update(longitud_curva_2=30), "longitud_curva_2"),
    (lambda e, o: e["seccion"].update(desfase_tablero=1), "desfase_tablero"),
    (lambda e, o: e["seccion"]["carriles"][1].update(desfase=-1), "encimados"),
    (lambda e, o: e["seccion"].update(carriles=["A"]), "carriles"),
    (lambda e, o: e.update(luces=25), "luces"),
    (lambda e, o: e.update(luces=["25", 30, 25]), "luces"),
    (lambda e, o: e["planta"]["elementos"][0].update(inicio="x"), "objeto"),
    (lambda e, o: e["apoyos"][0].update(nombre=["E-1"]), "nombre"),
    (lambda e, o: o["apoyos"][1]["pila"]["cabezal"].update(ancho=52), "enciman"),
])
def test_rechaza(curvo, cambiar, mensaje):
    eje, piezas = copy.deepcopy(curvo)
    cambiar(eje, piezas)
    with pytest.raises(ValueError, match=mensaje):
        obra.desde_archivos(eje, piezas)


def test_rechaza_una_viga_que_entra_en_el_asiento():
    eje, piezas = _puente(_recta(), (20, 50), (0, 0), pendiente=0.06)
    piezas["apoyos"][1]["estribo"]["cota_superior"] += 0.235           # quedan 15 mm en la linea y la viga baja 36 mm hacia el vano
    with pytest.raises(ValueError, match="entra en el asiento"):
        obra.desde_archivos(eje, piezas)


@pytest.mark.parametrize("que, contenido", [("eje", "[]"), ("cajetin", "[]"), ("cajetin", '{"aviso": 5}')])
def test_un_archivo_con_otra_forma_da_un_mensaje(tmp_path, capsys, que, contenido):
    malo = tmp_path / "malo.json"
    malo.write_text(contenido, encoding="utf-8")
    eje = malo if que == "eje" else EJEMPLOS / "esviado-eje.json"
    orden = ["dibujar-eje", str(eje), str(EJEMPLOS / "esviado-obra.json"), str(tmp_path / "p.dxf")]
    assert cli.main([*orden, *(["--cajetin", str(malo)] if que == "cajetin" else [])]) == 2
    assert "ERROR" in capsys.readouterr().err
