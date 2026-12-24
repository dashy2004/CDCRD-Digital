"""Puentes sobre eje: curva, peralte, esviaje y varios vanos. Los datos son los inventados de `ejemplos`."""
import copy
import json
import math
from pathlib import Path

import ezdxf
import pytest
import sintetico

from planos_csibridge import __main__ as cli
from planos_csibridge import contraste_eje, laminas, laminas_eje, obra, salida
from planos_csibridge.contraste import _clave
from planos_csibridge.eje import Eje
from planos_csibridge.modelo import NoSoportado, desde_tablas

EJEMPLOS = Path(__file__).parent.parent / "ejemplos"


def _leer(nombre):
    return tuple(json.loads((EJEMPLOS / f"{nombre}-{que}.json").read_text(encoding="utf-8")) for que in ("eje", "obra"))


@pytest.fixture
def curvo():
    return _leer("curvo")


@pytest.fixture
def esviado():
    return _leer("esviado")


def _dibujo(datos):
    return laminas_eje.dibujar(obra.desde_archivos(*copy.deepcopy(datos)))


def _malas(doc, datos):
    return " | ".join(m.nombre for m in contraste_eje.comparar(doc, *datos) if not m.pasa)


def _entidad(doc, clave):
    return next(e for hoja in doc.layouts for e in hoja if _clave(e) == clave)


def _eje_simple(elementos, **otros):
    largo = sum(e["longitud"] for e in elementos)
    return {"formato": "eje-puente", "version": "1.0", "unidades": {"longitud": "m", "angulo": "grados", "pendiente": "m/m"},
            "planta": {"estacion_inicial": 0, "punto_inicial": {"este": 0, "norte": 0}, "acimut_inicial_deg": 0, "elementos": elementos},
            "rasante": {"pvis": [{"estacion": 0, "cota": 10, "longitud_curva": 0}, {"estacion": largo, "cota": 10, "longitud_curva": 0}]},
            "peraltes": [{"estacion": 0, "izquierda": 0, "derecha": 0}, {"estacion": largo, "izquierda": 0, "derecha": 0}], **otros}


# ---- eje, contra valores calculados a mano ----------------------------------------------
@pytest.mark.parametrize("sentido, este", [("derecha", 100), ("izquierda", -100)])
def test_cuarto_de_circulo(sentido, este):
    largo = 50 * math.pi
    e = Eje(_eje_simple([{"tipo": "arco", "longitud": largo, "radio": 100, "sentido": sentido}]))
    assert e.punto(largo) == pytest.approx((este, 100), abs=1e-6)
    lado = 1 if sentido == "derecha" else -1
    assert e.punto(largo, 5) == pytest.approx((este, 100 - 5 * lado), abs=1e-6)      # la derecha del avance


def test_espiral():
    e = Eje(_eje_simple([{"tipo": "espiral", "longitud": 60, "radio_inicial": None, "radio_final": 200, "sentido": "derecha"}]))
    t = 60 / 400
    assert e.acimut(60) == pytest.approx(t)
    x = 60 * (t / 3 - t ** 3 / 42 + t ** 5 / 1320)
    y = 60 * (1 - t ** 2 / 10 + t ** 4 / 216)
    assert e.punto(60) == pytest.approx((x, y), abs=1e-6)


def test_curva_vertical_y_peralte():
    doc = _eje_simple([{"tipo": "tangente", "longitud": 200}])
    doc["rasante"]["pvis"] = [{"estacion": 0, "cota": 10, "longitud_curva": 0}, {"estacion": 100, "cota": 12, "longitud_curva": 80},
                              {"estacion": 200, "cota": 10, "longitud_curva": 0}]
    doc["peraltes"] = [{"estacion": 0, "izquierda": -0.02, "derecha": -0.02}, {"estacion": 200, "izquierda": 0.06, "derecha": -0.06}]
    e = Eje(doc)
    assert e.cota(100) == pytest.approx(12 - 0.04 * 80 / 8)
    assert e.cota(30) == pytest.approx(10.6)
    assert e.peralte(100) == pytest.approx((0.02, -0.04))
    assert e.superficie(100, -3) == pytest.approx(11.6 + 0.06)
    assert e.superficie(100, 3) == pytest.approx(11.6 - 0.12)


def test_cruce_con_esviaje_en_recta():
    e = Eje(_eje_simple([{"tipo": "tangente", "longitud": 100}]))
    s, x = e.cruce(50, math.radians(30), 4)
    assert x == pytest.approx(4 / math.cos(math.radians(30)))
    assert s == pytest.approx(50 - 4 * math.tan(math.radians(30)))                    # horario: el lado derecho queda atras


def test_cruce_converge_con_coordenadas_reales(curvo):
    e = Eje(curvo[0])
    for d in (-4.5, 4.5):
        s, x = e.cruce(1055, math.radians(25), d)
        a = e.acimut(1055) + math.radians(25)
        este, norte = e.punto(1055)
        assert e.punto(s, d) == pytest.approx((este + x * math.cos(a), norte - x * math.sin(a)), abs=1e-6)


def test_recorrido_sin_estaciones_repetidas():
    doc = _eje_simple([{"tipo": "tangente", "longitud": 100}])
    doc["rasante"]["pvis"].insert(1, {"estacion": 50.0000000000005, "cota": 11, "longitud_curva": 0})
    doc["peraltes"].insert(1, {"estacion": 50, "izquierda": 0, "derecha": 0})
    r = Eje(doc).recorrido(0, 100)
    assert len(r) == 3 and min(b - a for a, b in zip(r, r[1:])) > 1


# ---- dibujo y contraste ------------------------------------------------------------------
@pytest.mark.parametrize("nombre", ["curvo", "esviado"])
def test_plano_sin_errores_y_contraste(nombre, tmp_path):
    datos = _leer(nombre)
    doc = _dibujo(datos)
    assert not doc.audit().has_errors
    ruta = salida.guardar_dxf(doc, tmp_path / "p.dxf")
    assert _malas(ezdxf.readfile(ruta), datos) == ""
    for e in doc.modelspace().query("LWPOLYLINE"):
        assert not _clave(e) or e.dxf.flags & 128                                     # trazos seguidos en las curvas


def test_medidas_del_esviado_calculadas_a_mano(esviado):
    doc = _dibujo(esviado)
    texto = lambda clave: _entidad(doc, clave).plain_text()
    cota = lambda clave: _entidad(doc, clave).get_measurement()
    assert cota("soporte:1:ancho") == pytest.approx(11 / math.cos(math.radians(25)), abs=1e-6)
    assert cota("vano:1:ancho") == pytest.approx(11)
    # rasante 100.2 en E-1; borde derecho a 5.5 m, 5.5 tan 25 mas atras, pendiente 1 %, bombeo 2 %
    assert float(texto("soporte:1:nivel:der")) == pytest.approx(100.2 - 5.5 * math.tan(math.radians(25)) * 0.01 - 0.11, abs=6e-4)
    assert float(texto("tabla:largos:2:5")) == pytest.approx(28 + 4.5 * (math.tan(math.radians(25)) + math.tan(math.radians(10))), abs=6e-4)
    assert texto("tabla:replanteo:1:7") == "45.0000°"


def test_otro_puente_no_pasa_el_contraste(curvo):
    doc, (eje, piezas) = _dibujo(curvo), copy.deepcopy(curvo)
    eje["peraltes"][2]["derecha"] = 0.051
    malas = _malas(doc, (eje, piezas))
    assert "Banda: peralte derecho (%)" in malas and "Elevación: losa (m)" in malas


@pytest.mark.parametrize("clave, cambio, nombre", [
    ("planta:losa", "mover", "Planta: Losa"),
    ("planta:viga:3:izq", "vertice", "Planta: Viga V-3"),
    ("planta:apoyo:2", "mover", "Planta: P-1, esquinas"),
    ("planta:columna:2:1", "mover", "Planta: P-1, columna 1"),
    ("planta:luz-linea:2", "vertice", "Planta: luz 2"),
    ("elevacion:viga", "vertice", "Elevación: última viga"),
    ("elevacion:aparato:3", "mover", "Elevación: P-2, contornos"),
    ("vano:2:viga:1", "vertice", "vano:2: vigas"),
    ("soporte:3:columna:1", "mover", "soporte:3: apoyo"),
    ("soporte:1:nivel:izq", "texto", "soporte:1: niveles"),
    ("vano:1:fondo:2", "texto", "vano:1: niveles"),
    ("banda:4:7", "texto", "Banda: borde izquierdo"),
    ("tabla:fondos:3:4", "texto", "Cuadro fondos: números"),
    ("tabla:largos:0:2", "texto", "Cuadro largos: textos"),
    ("tabla:replanteo:2:3", "mover", "Cuadro replanteo: celdas"),
    ("titulo:P-03:1", "texto", "Estación escrita en los títulos"),
    ("soporte:2:canto", "texto", "Cota soporte:2:canto"),
    ("planta:rotulo:2", "lejos", "Planta: rótulos"),
])
def test_contraste_detecta_un_elemento_alterado(curvo, clave, cambio, nombre):
    doc = _dibujo(curvo)
    e = _entidad(doc, clave)
    if cambio in ("mover", "lejos"):
        d = 40 if cambio == "lejos" else 0.005
        e.translate(d, d, 0) if e.dxf.paperspace == 0 else e.translate(20, 0, 0)
    elif cambio == "vertice":
        puntos = [tuple(p) for p in e.get_points()]
        k = len(puntos) // 2
        puntos[k] = (puntos[k][0] + 0.005, puntos[k][1] + 0.005, *puntos[k][2:])
        e.set_points(puntos)
    elif e.dxftype() == "DIMENSION":
        e.dxf.text = "1.55"
    else:
        ultimo = max(i for i, c in enumerate(e.text) if c.isdigit())
        e.text = e.text[:ultimo] + str((int(e.text[ultimo]) + 2) % 10) + e.text[ultimo + 1:]
    assert nombre in _malas(doc, curvo)


@pytest.mark.parametrize("clave, mensaje", [
    ("planta:losa", "le falta"), ("banda:1:3", "faltan elementos"), ("soporte:2:canto", "le falta"), ("tabla:largos:1:1", "le falta")])
def test_contraste_detecta_un_elemento_borrado(curvo, clave, mensaje):
    doc = _dibujo(curvo)
    e = _entidad(doc, clave)
    e.get_layout().delete_entity(e)
    with pytest.raises(ValueError, match=mensaje):
        contraste_eje.comparar(doc, *curvo)


def test_contraste_detecta_un_elemento_de_mas_o_repetido(curvo):
    doc = _dibujo(curvo)
    e = _entidad(doc, "planta:eje").copy()
    doc.modelspace().add_entity(e)
    with pytest.raises(ValueError, match="repite"):
        contraste_eje.comparar(doc, *curvo)
    e.set_xdata("PLANO_ID", [(1000, "planta:otra-cosa")])
    with pytest.raises(ValueError, match="planta:otra-cosa"):
        contraste_eje.comparar(doc, *curvo)


def test_contraste_detecta_sombreado_ventana_y_cajetin(curvo):
    doc = _dibujo(curvo)
    borde = doc.modelspace().query("HATCH")[3].paths.paths[0]
    borde.vertices = [(x + 0.005, y, b) for x, y, b in borde.vertices]
    ventana = next(v for v in doc.layouts.get("P-01").query("VIEWPORT") if v.dxf.id != 1)
    ventana.dxf.view_twist_angle += 20
    numero = next(e for e in doc.layouts.get("P-02").query("MTEXT") if e.plain_text() == "P-02")
    numero.text = "P-03"
    malas = _malas(doc, curvo)
    assert "Sombreados" in malas and "no se ven enteros" in malas and "Láminas con otro número" in malas


# ---- lo que no se dibuja se rechaza ---------------------------------------------------------
def _poner(raiz, camino, valor):
    *previo, ultimo = camino
    for c in previo:
        raiz = raiz[c]
    if valor is KeyError:
        del raiz[ultimo]
    else:
        raiz[ultimo] = valor


@pytest.mark.parametrize("cual, camino, valor, error, mensaje", [
    (0, ("formato",), "otro", ValueError, "eje-puente"),
    (0, ("unidades", "longitud"), "ft", ValueError, "metros"),
    (0, ("rasante",), KeyError, ValueError, "rasante"),
    (0, ("peraltes",), None, NoSoportado, "peraltes"),
    (0, ("peraltes", 2, "derecha"), 5, ValueError, "escrito en %"),
    (0, ("planta", "punto_inicial"), KeyError, ValueError, "punto_inicial"),
    (0, ("planta", "elementos", 2, "tipo"), "clotoide-doble", NoSoportado, "clotoide-doble"),
    (0, ("planta", "elementos", 2, "sentido"), "arriba", ValueError, "sentido"),
    (0, ("planta", "elementos", 1, "radio_inicial"), KeyError, ValueError, "radio_inicial"),
    (0, ("planta", "elementos", 1, "inicio"), {"este": 1, "norte": 2, "acimut_deg": 3}, ValueError, "no coinciden"),
    (0, ("planta", "elementos", 2, "longitud"), 1e-9, ValueError, "."),
    (0, ("rasante", "pvis", 1, "longitud_curva"), 400, ValueError, "enciman"),
    (0, ("rasante", "pvis", 1, "estacion"), 900, ValueError, "crecer"),
    (0, ("rasante", "pvis", 0, "longitud_curva"), 10, ValueError, "no llevan curva"),
    (0, ("rasante", "pvis", 0, "cota"), float("nan"), ValueError, "numero"),
    (0, ("apoyos", 1, "tipo"), "estribo", NoSoportado, "estribo en cada extremo"),
    (0, ("apoyos", 1, "estacion"), 1060, ValueError, "crecer"),
    (0, ("apoyos", 1, "nombre"), "E-1", ValueError, "nombre distinto"),
    (0, ("apoyos", 3, "estacion"), 1150, ValueError, "."),
    (0, ("luces",), [25, 31, 25], ValueError, "luces"),
    (0, ("seccion",), KeyError, ValueError, "calzada"),
    (0, ("seccion", "ancho_tablero"), 9.5, ValueError, "9.500"),
    (0, ("seccion", "ancho_calzada"), 9.5, ValueError, "mas ancha"),
    (0, ("seccion", "carriles", 0, "desfase"), -2.5, ValueError, "se sale de la calzada"),
    (1, ("formato",), "otro", ValueError, "puente-obra"),
    (1, ("tablero", "tipo"), "cajon", NoSoportado, "cajon"),
    (1, ("tablero", "vigas_en_planta"), "cuerdas", NoSoportado, "cuerdas"),
    (1, ("tablero", "separaciones"), [], NoSoportado, "dos vigas"),
    (1, ("tablero", "voladizo_derecho"), 1.1, ValueError, "suman"),
    (1, ("tablero", "canto_total"), KeyError, ValueError, "canto_total"),
    (1, ("tablero", "color"), "gris", ValueError, "color"),
    (1, ("tablero", "diafragmas"), {}, NoSoportado, "diafragmas"),
    (1, ("apoyos", 0, "nombre"), "E-9", ValueError, "no son los del eje"),
    (1, ("apoyos", 0, "esviaje_deg"), KeyError, ValueError, "esviaje_deg"),
    (1, ("apoyos", 0, "esviaje_deg"), 70, NoSoportado, "esviaje"),
    (1, ("apoyos", 0, "zapata"), {}, NoSoportado, "zapata"),
    (1, ("apoyos", 0, "estribo", "largo"), 6, ValueError, "cae fuera"),
    (1, ("apoyos", 0, "estribo", "cota_superior"), 59.5, ValueError, "asiento"),
    (1, ("apoyos", 0, "estribo", "cota_base"), 60, ValueError, "por debajo"),
    (1, ("apoyos", 1, "pila", "columnas", 0, "distancia"), 0.2, ValueError, "se sale del cabezal"),
    (1, ("apoyos", 1, "pila", "columnas", 0, "altura"), 0.9, ValueError, "no llega"),
    (1, ("apoyos", 1, "pila", "columnas", 1, "distancia"), 2.8, ValueError, "encimadas"),
])
def test_rechaza_datos_malos_o_que_no_sabe_dibujar(curvo, cual, camino, valor, error, mensaje):
    _poner(curvo[cual], camino, valor)
    with pytest.raises(error, match=mensaje):
        obra.desde_archivos(*curvo)


def test_rechaza_vigas_prefabricadas_en_curva_y_cartela_escasa(curvo, esviado):
    eje, piezas = copy.deepcopy(curvo[0]), curvo[1]
    piezas["tablero"] = {**copy.deepcopy(esviado[1]["tablero"]), "ancho_total": 9.0, "separaciones": [2.0, 2.0, 2.0], "voladizo_izquierdo": 1.5,
                         "voladizo_derecho": 1.5}
    for a in piezas["apoyos"]:
        cuerpo = a.get("estribo") or a["pila"]["cabezal"]
        cuerpo["cota_superior"] -= 0.5
    with pytest.raises(NoSoportado, match="no seria recta"):
        obra.desde_archivos(eje, piezas)
    esviado[1]["tablero"]["cartela_losa"] = 0.001
    with pytest.raises(ValueError, match="no basta"):
        obra.desde_archivos(*esviado)


def test_rechaza_lineas_de_apoyo_que_se_cortan(esviado):
    eje, piezas = esviado
    eje["apoyos"][1]["estacion"], eje["luces"] = 3, [3, 53]
    piezas["apoyos"][0]["esviaje_deg"], piezas["apoyos"][1]["esviaje_deg"] = -30, 30
    with pytest.raises(NoSoportado, match="se cortan"):
        obra.desde_archivos(eje, piezas)


# ---- linea de ordenes ------------------------------------------------------------------------
def _rutas(nombre):
    return [str(EJEMPLOS / f"{nombre}-{que}.json") for que in ("eje", "obra")]


def test_ordenes_dibujar_y_contrastar(tmp_path, capsys):
    dxf = tmp_path / "p.dxf"
    assert cli.main(["dibujar-eje", *_rutas("esviado"), str(dxf)]) == 0
    assert cli.main(["contrastar-eje", *_rutas("esviado"), str(dxf)]) == 0
    assert "Eje: eje-inventado-esviado. Obra: obra-inventada-esviada." in (tmp_path / "p-contraste-dxf.md").read_text(encoding="utf-8")
    assert cli.main(["contrastar-eje", *_rutas("curvo"), str(dxf)]) == 2
    assert "ERROR" in capsys.readouterr().err


def test_no_deja_laminas_viejas(tmp_path, capsys):
    (tmp_path / "p-P-09.png").write_text("de otra entrega")
    assert cli.main(["dibujar-eje", *_rutas("esviado"), str(tmp_path / "p.dxf"), "--png", "--reemplazar"]) == 2
    assert "p-P-09.png" in capsys.readouterr().err and not (tmp_path / "p.dxf").exists()


def test_dwg_de_un_puente_en_curva(tmp_path):
    try:
        salida.buscar_oda()
    except FileNotFoundError:
        pytest.skip("sin ODA File Converter")
    assert cli.main(["dibujar-eje", *_rutas("curvo"), str(tmp_path / "p.dxf"), "--dwg"]) == 0
    assert "NO PASA" not in (tmp_path / "p-contraste-dwg.md").read_text(encoding="utf-8")


def test_la_ventana_principal_de_cada_lamina_va_en_la_capa_0(curvo, tmp_path):
    """Si no, AUDIT de AutoCAD marca error en el DXF. ODA lo corrige al convertir, y en el DWG no se ve."""
    for i, doc in enumerate((_dibujo(curvo), laminas.dibujar(desde_tablas(sintetico.datos())))):
        leido = ezdxf.readfile(salida.guardar_dxf(doc, tmp_path / f"{i}.dxf"))
        hojas = [h for h in leido.layouts if not h.is_modelspace]
        assert len(hojas) >= 3
        for hoja in hojas:
            principal, *otras = hoja.query("VIEWPORT")
            assert (principal.dxf.id, principal.dxf.layer) == (1, "0")
            assert {v.dxf.layer for v in otras} <= {"P-VENTANA"}
