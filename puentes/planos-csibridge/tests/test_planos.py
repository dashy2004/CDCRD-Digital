import json
import math

import ezdxf
import pytest

import sintetico
from planos_csibridge import __main__ as cli
from planos_csibridge import contraste, lectura, salida, turno_csibridge, vistas
from planos_csibridge.laminas import dibujar
from planos_csibridge.lienzo import estacion
from planos_csibridge.modelo import NoSoportado, desde_tablas
from planos_csibridge.propiedades import seccion_poligono, volumenes


@pytest.fixture
def datos():
    return sintetico.datos()


@pytest.fixture
def puente(datos):
    return desde_tablas(datos)


# ---- modelo -------------------------------------------------------------------
def test_geometria_del_puente(puente):
    assert (puente.luz, puente.ancho, len(puente.vigas)) == (20.0, 8.0, 4)
    assert puente.z_rasante == 0 and puente.z_fondo == pytest.approx(-1.2)
    assert [v.centro for v in puente.vigas] == pytest.approx([3, 1, -1, -3])      # la primera a la izquierda
    assert [a.movimiento for a in puente.apoyos] == ["FIJO", "LIBRE A LO LARGO"]
    assert puente.cables_de(1)[0].fuerza == pytest.approx(1300)


def test_eje_con_rumbo_y_origen_cualquiera(puente):
    c, s = math.cos(0.7), math.sin(0.7)
    girado = desde_tablas(sintetico.datos(rumbo=(c, s), origen=(5000.0, -300.0)))
    for a, b in zip(girado.cables, puente.cables):
        assert all(
            p == pytest.approx(q, abs=1e-5) for p, q in zip(a.puntos, b.puntos))


def _cambia(tabla, campo, valor, fila=0):
    def f(d):
        d["tablas"][tabla][fila][campo] = valor
    return f


def _ensancha(d, poligono, solo_derecha=False):
    """Agranda el alma de una viga sin cambiar sus niveles."""
    filas = [f for f in d["tablas"]["Frame Section Properties 06 - Polygon Data"] if f["Polygon"] == poligono]
    xs = [float(f["X"]) for f in filas]
    medio = (min(xs) + max(xs)) / 2
    for f, x in zip(filas, xs):
        if abs(x - medio) < 0.11 and (x > medio or not solo_derecha):
            f["X"] = str(x + 0.05 * (1 if x > medio else -1))


@pytest.mark.parametrize("cambio, mensaje", [
    (_cambia("Bridge Object Definitions 01 - General", "NumSpans", "2"), "una luz"),
    (_cambia("Bridge Object Definitions 01 - General", "NumHinges", "1"), "articulaciones"),
    (_cambia("Bridge Object Definitions 03 - Spans 1 - General", "Variation", "Yes"), "varia"),
    (_cambia("Bridge Object Definitions 09 - Super Elevation 1 - General", "SuperElev", "2"), "peralte"),
    (_cambia("Bridge Layout Line 2 - Horizontal Layout Data", "SegType", "Curve Right", 1), "recta"),
    (_cambia("Bridge Layout Line 3 - Vertical Layout Data", "Grade", "0.02"), "pendiente"),
    (_cambia("Bridge Object Definitions 06 - Abutments", "BearingDir", "N300000E"), "esviaje"),
    (_cambia("Bridge Object Definitions 11 - Prestress 1 - General", "TendonArea", "0.002"), "no son iguales"),
    (_cambia("Bridge Object Definitions 11 - Prestress 1 - General", "LoadType", "Force"), "tension"),
    (_cambia("Tendon Layout Data 02 - Segments", "YGlobal", "2.5"), "se sale del alma"),
    (_cambia("Bridge Object Definitions 11 - Prestress 1 - General", "RefLine", "Girder 9"), "no existe"),
    (_cambia("Bridge Object Definitions 11 - Prestress 1 - General", "TendonObj", "OTRO"), "sin datos de tesado"),
    (_cambia("Bridge Object Definitions 12 - Prestress 2 - Vertical Layout", "SegType", "Linear", 1), "no es parabola"),
    (_cambia("Tendon Layout Data 02 - Segments", "XGlobal", "0.5"), "de apoyo a apoyo"),
    (_cambia("Bridge Bearing Definitions", "U3Type", "Partial"), "elastomerico"),
    (_cambia("Bridge Object Definitions 06 - Abutments", "BearElev", "-1.0"), "fondo de la viga"),
    (_cambia("Bridge Object Definitions 06 - Abutments", "HorizOff", "0.3"), "corrido"),
    (_cambia("Bridge Object Definitions 06 - Abutments", "SubElev", "-1.0"), "por encima"),
    (lambda d: _ensancha(d, "3"), "no son iguales"),
    (lambda d: [_ensancha(d, str(i), solo_derecha=True) for i in range(2, 6)], "no es simetrica"),
])
def test_rechaza_lo_que_no_sabe_dibujar(datos, cambio, mensaje):
    cambio(datos)
    with pytest.raises(NoSoportado, match=mensaje):
        desde_tablas(datos)


def test_rechaza_otras_unidades(datos):
    with pytest.raises(ValueError, match="kN, m, C"):
        desde_tablas({**datos, "unidades": "kip, ft, F"})


def test_propiedades_de_un_rectangulo():
    a, cg, i = seccion_poligono([(0, 1), (2, 1), (2, 4), (0, 4)])
    assert (a, cg, i) == pytest.approx((6, 2.5, 2 * 3 ** 3 / 12))


def test_volumenes(puente):
    assert volumenes(puente) == pytest.approx((8 * 0.2 * 20, (0.6 * 0.15 + 0.2 * 0.85) * 20 * 4))


def test_suavizado_pasa_por_los_puntos_y_por_la_parabola():
    base = [(float(x), x * x / 10) for x in range(5)]
    suave = vistas._suavizar(base)
    assert set(base) <= set(suave)
    assert all(z == pytest.approx(x * x / 10) for x, z in suave)
    assert vistas._suavizar(base[:4]) == base[:4]


# ---- plano --------------------------------------------------------------------
def test_documento_sin_errores_y_con_tres_laminas(puente):
    doc = dibujar(puente)
    assert not doc.audit().has_errors
    assert doc.layout_names()[1:] == ["P-01", "P-02", "P-03"]
    assert doc.header["$INSUNITS"] == 6


def test_contraste_pasa_y_sobrevive_al_archivo(datos, puente, tmp_path):
    ruta = salida.guardar_dxf(dibujar(puente), tmp_path / "p.dxf")
    medidas = contraste.comparar(ezdxf.readfile(ruta), datos)
    assert len(medidas) > 20
    assert [m.nombre for m in medidas if not m.pasa] == []


def test_textos_y_trazos_que_autocad_muestra_igual(puente):
    doc = dibujar(puente, {"proyecto": r"A{1}\B"})
    assert not doc.query("TEXT")                    # un TEXT centrado sale corrido en el DWG de ODA
    assert all(not hoja.dxf.layout_flags & 1 for hoja in doc.layouts if not hoja.is_modelspace)
    assert r"A{1}\B" in [t.plain_text() for t in doc.layouts.get("P-01").query("MTEXT")]


def _entidad(doc, clave, tipo="LWPOLYLINE"):
    return next(e for e in doc.modelspace().query(tipo) if contraste._clave(e) == clave)


def _malas(doc, datos):
    return " / ".join(m.nombre for m in contraste.comparar(doc, datos) if not m.pasa)


def test_contraste_detecta_un_modelo_distinto(datos, puente):
    doc = dibujar(puente)
    for f in datos["tablas"]["Joint Coordinates"]:
        if float(f["GlobalX"]) > 1:
            f["GlobalX"] = "20.01"
    assert "Cota planta:luz" in _malas(doc, datos)


def test_contraste_detecta_una_ventana_fuera_de_escala(datos, puente):
    doc = dibujar(puente)
    [v for v in doc.layouts.get("P-02").query("VIEWPORT") if v.dxf.id != 1][0].dxf.view_height *= 1.01
    assert "P-02, ventana 1" in _malas(doc, datos)


def test_contraste_detecta_una_cota_escrita_a_mano(datos, puente):
    doc = dibujar(puente)
    cota = _entidad(doc, "perfil:ini:cable:2", "DIMENSION")
    for e in cota.get_geometry_block():
        if e.dxftype() == "MTEXT":
            e.text = "0.710"
    assert "Cota perfil:ini:cable:2" in _malas(doc, datos)


def test_contraste_detecta_una_viga_movida(datos, puente):
    doc = dibujar(puente)
    _entidad(doc, "seccion:viga:2").translate(0, 0.05, 0)
    assert "Inercia homogeneizada" in _malas(doc, datos)
    _entidad(doc, "seccion:viga:2").translate(0.05, -0.05, 0)
    assert "Posición de las vigas" in _malas(doc, datos)


def test_contraste_detecta_un_cable_dibujado_mal(datos, puente):
    doc = dibujar(puente)
    e = _entidad(doc, "perfil:cable:1")
    puntos = [tuple(q) for q in e.get_points()]
    puntos[7] = (puntos[7][0], puntos[7][1] + 0.05, *puntos[7][2:])
    e.set_points(puntos)
    assert "C1, altura dibujada" in _malas(doc, datos)


@pytest.mark.parametrize("clave, nombre", [("tabla:cables:1:3", "C1, fuerza"), ("tabla:alturas:4:2", "C2, altura"),
                                            ("tabla:general:1:1", "luz"), ("tabla:propiedades:3:1", "centro de gravedad"), ("tabla:materiales:3:1", "fpu"), ("tabla:volumenes:1:1", "volumen de la losa")])
def test_contraste_detecta_una_tabla_alterada(datos, puente, clave, nombre):
    doc = dibujar(puente)
    celda = next(t for h in doc.layouts for t in h.query("MTEXT") if contraste._clave(t) == clave)
    celda.text = "99.9"
    assert nombre in _malas(doc, datos)


def test_toda_cota_se_compara_con_el_modelo(datos, puente):
    """Alterar cualquiera de las cotas, una por una, tiene que notarse."""
    doc = dibujar(puente)
    cotas = list(doc.modelspace().query("DIMENSION"))
    for cota in cotas:
        texto = next(e for e in cota.get_geometry_block() if e.dxftype() == "MTEXT")
        antes, texto.text = texto.text, "77.7"
        assert f"Cota {contraste._clave(cota)}" in _malas(doc, datos).split(" / ")
        texto.text = antes
    assert len(cotas) > 30


@pytest.mark.parametrize("clave, texto, nombre", [
    ("planta:rotulo:2", "V-3", "Rótulo de viga, planta"), ("seccion:rotulo:1", "V-4", "Rótulo de viga, seccion"),
    ("planta:estacion:2", "0+999.00", "Estaciones"), ("elevacion:nivel:fondo", "N. -1.00", "Nivel, fondo"),
    ("elevacion:apoyo:1", "MOVIL (LIBRE A LO LARGO)", "Apoyos mal"), ("corte:0:rotulo:1", "C2", "Rótulo de cable, cortes"),
    ("perfil:rotulo:1", "C2", "Rótulo de cable, trazado")])
def test_contraste_detecta_un_rotulo_cambiado(datos, puente, clave, texto, nombre):
    doc = dibujar(puente)
    _entidad(doc, clave, "MTEXT").text = texto
    assert nombre in _malas(doc, datos)


@pytest.mark.parametrize("clave, nombre", [("corte:0:circulo:1", "Cables en los cortes"), ("elevacion:movil:2", "Apoyos mal")])
def test_contraste_detecta_un_simbolo_movido(datos, puente, clave, nombre):
    doc = dibujar(puente)
    _entidad(doc, clave, "CIRCLE").translate(0.1, 0.1, 0)
    assert nombre in _malas(doc, datos)


def test_contraste_detecta_un_cable_truncado(datos, puente):
    doc = dibujar(puente)
    e = _entidad(doc, "perfil:cable:1")
    e.set_points([tuple(q) for q in e.get_points()][:2])
    assert "C1, largo dibujado" in _malas(doc, datos)


def test_contraste_detecta_filas_borradas(datos, puente):
    doc = dibujar(puente)
    hoja = doc.layouts.get("P-03")
    for t in [t for t in hoja.query("MTEXT") if contraste._clave(t).startswith("tabla:alturas:11:")]:
        hoja.delete_entity(t)
    assert "puntos del trazado" in _malas(doc, datos)


@pytest.mark.parametrize("valor, texto", [(0, "0+000.00"), (-10, "-0+010.00"), (1234.5, "1+234.50"), (999.999, "1+000.00"), (-0.001, "0+000.00")])
def test_estaciones(valor, texto):
    assert estacion(valor) == texto


def test_cajetin_con_un_texto_que_no_cabe(puente):
    with pytest.raises(ValueError, match="PROYECTO no cabe"):
        dibujar(puente, {"proyecto": "X" * 300})


def test_cota_sin_clave_es_un_error(datos, puente):
    doc = dibujar(puente)
    doc.modelspace().add_linear_dim(base=(0, 1), p1=(0, 0), p2=(3, 0)).render()
    with pytest.raises(ValueError, match="sin clave"):
        contraste.comparar(doc, datos)


@pytest.mark.parametrize("opciones", [{"cota": 105.3}, {"rumbo": (math.cos(0.7), math.sin(0.7)), "origen": (5000.0, -300.0)}])
def test_contraste_en_otra_posicion(opciones):
    d = sintetico.datos(**opciones)
    assert _malas(dibujar(desde_tablas(d)), d) == ""


def test_cota_del_modelo_y_estaciones_se_rotulan():
    doc = dibujar(desde_tablas(sintetico.datos(cota=105.3)))
    textos = [t.plain_text() for t in doc.query("MTEXT")]
    assert any("cota 105.300 del modelo" in t for t in textos) and "0+100.00" in textos and "0+120.00" in textos


@pytest.mark.parametrize("luz, escala", [(20, 50), (40, 100), (80, 200)])
def test_la_escala_se_ajusta_a_la_luz(monkeypatch, luz, escala):
    monkeypatch.setattr(sintetico, "LUZ", float(luz))
    monkeypatch.setattr(sintetico, "PASO", luz / 10)
    d = sintetico.datos()
    doc = dibujar(desde_tablas(d))
    assert _malas(doc, d) == ""
    assert f"ESCALA 1:{escala}" in [t.plain_text() for t in doc.query("MTEXT")]


def test_puente_que_no_cabe_se_rechaza(monkeypatch):
    monkeypatch.setattr(sintetico, "LUZ", 160.0)
    monkeypatch.setattr(sintetico, "PASO", 16.0)
    with pytest.raises(NoSoportado, match="no cabe"):
        dibujar(desde_tablas(sintetico.datos()))


def test_separacion_con_tres_decimales(monkeypatch):
    monkeypatch.setattr(sintetico, "SEP", 2.125)
    monkeypatch.setattr(sintetico, "ANCHO", 2 + 3 * 2.125)
    d = sintetico.datos()
    doc = dibujar(desde_tablas(d))
    assert _malas(doc, d) == ""
    assert contraste.texto_de_cota(_entidad(doc, "seccion:separacion:1", "DIMENSION")) == 2.125


def test_cajetin_desconocido(puente):
    with pytest.raises(ValueError, match="cliente"):
        dibujar(puente, {"cliente": "x"})


def test_puente_sin_cables(datos):
    for t in list(datos["tablas"]):
        if "Prestress" in t or t.startswith("Tendon"):
            datos["tablas"][t] = []
    doc = dibujar(desde_tablas(datos))
    assert doc.layout_names()[1:] == ["P-01", "P-02"]
    assert _malas(doc, datos) == ""


# ---- lectura con CSiBridge simulado ---------------------------------------------
class ModeloFalso:
    """Solo tiene metodos de lectura: si el lector intentara escribir, fallaria."""

    def __init__(self, datos, unidades=6, codigo=0, nombres=("inventado.bdb",)):
        self.nombres = list(nombres)
        self.t, self.unidades, self.codigo = datos["tablas"], unidades, codigo
        self.DatabaseTables = self

    def GetModelFilename(self, con_ruta):
        return "C:\\modelos\\" + (self.nombres.pop(0) if len(self.nombres) > 1 else self.nombres[0])

    def GetPresentUnits(self):
        return self.unidades

    def GetVersion(self):
        return ("27.1.0", 27.1, 0)

    def GetAvailableTables(self):
        return (len(self.t), [], list(self.t), [], 0)

    def GetTableForDisplayArray(self, nombre, campos, grupo):
        filas = self.t[nombre]
        campos = list(dict.fromkeys(c for f in filas for c in f))
        return ([], 1, campos, len(filas), [f.get(c) for f in filas for c in campos], self.codigo)


def test_lectura_devuelve_lo_mismo(datos):
    leido = lectura.leer_modelo(ModeloFalso(datos))
    assert desde_tablas(leido) == desde_tablas(datos)


def test_lectura_dice_de_que_modelo_salio(datos):
    leido = lectura.leer_modelo(ModeloFalso(datos))
    assert leido["modelo"] == "inventado.bdb" and leido["leido"]


def test_lectura_rechaza_un_cambio_de_modelo_a_mitad(datos):
    with pytest.raises(lectura.ErrorLectura, match="cambio durante la lectura"):
        lectura.leer_modelo(ModeloFalso(datos, nombres=("uno.bdb", "otro.bdb")))


def test_lectura_de_un_puente_sin_cables(datos):
    for t in lectura.TABLAS_DE_CABLES:
        del datos["tablas"][t]
    assert desde_tablas(lectura.leer_modelo(ModeloFalso(datos))).cables == ()


def test_lectura_no_cambia_unidades_ni_calla_errores(datos):
    with pytest.raises(lectura.ErrorLectura, match="unidades"):
        lectura.leer_modelo(ModeloFalso(datos, unidades=5))
    with pytest.raises(lectura.ErrorLectura, match="codigo 1"):
        lectura.leer_modelo(ModeloFalso(datos, codigo=1))
    del datos["tablas"]["Joint Coordinates"]
    with pytest.raises(lectura.ErrorLectura, match="Joint Coordinates"):
        lectura.leer_modelo(ModeloFalso(datos))


# ---- linea de ordenes -----------------------------------------------------------
def test_ordenes_leer_dibujar_y_contrastar(datos, tmp_path, monkeypatch, capsys):
    monkeypatch.setattr(turno_csibridge, "leer_con_turno", lambda leer, *_: leer(ModeloFalso(datos)))
    j, dxf, caj = tmp_path / "d.json", tmp_path / "p.dxf", tmp_path / "c.json"
    caj.write_text(json.dumps({"proyecto": "EJEMPLO"}), encoding="utf-8")
    assert cli.main(["leer", str(j), "--modelo", "inventado", "--sesion", "prueba"]) == 0
    assert cli.main(["dibujar", str(j), str(dxf), "--cajetin", str(caj)]) == 0
    assert cli.main(["contrastar", str(j), str(dxf)]) == 0
    assert "PASA" in capsys.readouterr().out
    assert "fuera de tolerancia" in (tmp_path / "p-contraste-dxf.md").read_text(encoding="utf-8")


def test_orden_con_datos_malos_avisa_y_sale_con_2(datos, tmp_path, capsys):
    datos["tablas"]["Bridge Object Definitions 01 - General"][0]["NumSpans"] = "3"
    j = tmp_path / "d.json"
    j.write_text(json.dumps(datos), encoding="utf-8")
    assert cli.main(["dibujar", str(j), str(tmp_path / "p.dxf")]) == 2
    assert "una luz" in capsys.readouterr().err
    assert not (tmp_path / "p.dxf").exists()


def test_no_entrega_un_plano_que_no_coincide(datos, tmp_path, capsys):
    datos["tablas"]["Bridge Section Definitions 09 - PCC I Girders 1 - General"][0]["TotalWidth"] = "8.5"
    j = tmp_path / "d.json"
    j.write_text(json.dumps(datos), encoding="utf-8")
    assert cli.main(["dibujar", str(j), str(tmp_path / "p.dxf")]) == 1
    assert "NO se entrega" in capsys.readouterr().err
    assert not (tmp_path / "p.dxf").exists() and "NO PASA" in (tmp_path / "RECHAZADO-p-contraste-dxf.md").read_text(encoding="utf-8")


def test_no_escribe_encima_sin_permiso(datos, tmp_path, capsys):
    j, dxf = tmp_path / "d.json", tmp_path / "p.dxf"
    j.write_text(json.dumps(datos), encoding="utf-8")
    dxf.write_text("editado a mano")
    assert cli.main(["dibujar", str(j), str(dxf)]) == 2
    assert dxf.read_text() == "editado a mano" and "--reemplazar" in capsys.readouterr().err
    assert cli.main(["dibujar", str(j), str(dxf), "--reemplazar"]) == 0
    dxf.with_suffix(".dwg").write_text("viejo")
    assert cli.main(["dibujar", str(j), str(dxf), "--reemplazar"]) == 2
    assert "quedaria viejo" in capsys.readouterr().err


def test_datos_incompletos_avisan(datos, tmp_path, capsys):
    del datos["tablas"]["Joint Coordinates"]
    j = tmp_path / "d.json"
    j.write_text(json.dumps(datos), encoding="utf-8")
    assert cli.main(["dibujar", str(j), str(tmp_path / "p.dxf")]) == 2
    assert "les falta algo" in capsys.readouterr().err and not (tmp_path / "p.dxf").exists()


def test_png(puente, tmp_path):
    pytest.importorskip("matplotlib")
    assert len(salida.png(dibujar(puente), tmp_path, "p", dpi=30)) == 3


def test_dwg_ida_y_vuelta(datos, puente, tmp_path):
    try:
        salida.buscar_oda()
    except FileNotFoundError:
        pytest.skip("sin ODA File Converter")
    dxf = salida.guardar_dxf(dibujar(puente), tmp_path / "p.dxf")
    dwg = salida.convertir(dxf, tmp_path / "p.dwg")
    vuelta = ezdxf.readfile(salida.convertir(dwg, tmp_path / "v.dxf"))
    assert _malas(vuelta, datos) == ""
