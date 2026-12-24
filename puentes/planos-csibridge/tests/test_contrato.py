"""De la foto del modelo al eje y la obra. La foto se arma con el puente inventado de `ejemplos`."""
import copy
import json
from pathlib import Path

import pytest
import sintetico

from planos_csibridge import __main__ as cli
from planos_csibridge import contrato, lectura, obra
from planos_csibridge.modelo import NoSoportado

EJEMPLOS = Path(__file__).parent.parent / "ejemplos"


def _leer(nombre):
    return json.loads((EJEMPLOS / nombre).read_text(encoding="utf-8"))


@pytest.fixture
def caso():
    """(foto, complemento, eje, obra) del puente en curva, sin esviaje ni desfase y con columnas redondas."""
    eje, piezas = _leer("curvo-eje.json"), _leer("curvo-obra.json")
    for a in piezas["apoyos"]:
        a.update(esviaje_deg=0, desfase=0)
    piezas["apoyos"][2]["pila"]["columnas"] = [{"distancia": 4.6, "altura": 7.5, "ancho": 1.2, "fondo": 1.2}]
    t = piezas["tablero"]
    tablero = {"nombre": "TAB", "tipo_csibridge": 5, "material_losa": "H", "n_vigas": 4, "vigas": ["T"] * 4,
               **{k: v for k, v in t.items() if k != "vigas_en_planta"}}
    comun = {"definicion": "D", "apoyo": "AP", "cota_apoyo": None, "esviaje_deg": 0, "desfase": 0}
    e1, p1, p2, e2 = piezas["apoyos"]
    estribos = [{"lado": lado, "estacion": s, "cota_cabezal": a["estribo"]["cota_superior"], **comun}
                for lado, s, a in (("inicio", 1000.0, e1), ("fin", 1080.0, e2))]
    pilas = [{"luz_anterior": "V", "estacion": s, "cota_cabezal": a["pila"]["cabezal"]["cota_superior"], **comun,
              "cabezal": {"seccion": "CAB", "longitud": a["pila"]["cabezal"]["largo"]},
              "columnas": [{"seccion": "RED" if "diametro" in c else "CUA", "distancia": c["distancia"], "altura": c["altura"]}
                           for c in a["pila"]["columnas"]]} for s, a in ((1055.0, p2), (1025.0, p1))]
    foto = {"formato": "puente", "version": "1.0", "id": piezas["id"], "eje": {"planta": {"recta": False}, "eje_puente": eje},
            "secciones": {"vigas": [], "tableros": [tablero], "marcos": [
                {"nombre": "CAB", "forma": "rectangular", "b": 1.4, "h": 1.1}, {"nombre": "RED", "forma": "circular", "diametro": 1.1},
                {"nombre": "CUA", "forma": "rectangular", "b": 1.2, "h": 1.2}]},
            "estribos": estribos, "pilas": pilas, "diafragmas": [], "tendones": []}
    complemento = {"tablero": {"vigas_en_planta": "paralelas-al-eje"}, "apoyos": [
        {"nombre": a["nombre"], "estribo": {k: v for k, v in a["estribo"].items() if k != "cota_superior"}} for a in (e1, e2)]}
    return foto, complemento, eje, piezas


def test_la_foto_da_el_mismo_eje_y_la_misma_obra(caso):
    foto, complemento, eje, piezas = caso
    antes = copy.deepcopy((foto, complemento))
    assert contrato.separar(foto, complemento) == (eje, piezas)
    assert (foto, complemento) == antes
    obra.desde_archivos(eje, piezas)


def test_vigas_i(caso):
    foto, complemento, *_ = caso
    viga = _leer("esviado-obra.json")["tablero"]["viga"]
    t = foto["secciones"]["tableros"][0]
    t.update(tipo="vigas-i-prefabricadas", canto_total=1.65, vigas=["I"] * 4)
    foto["secciones"]["vigas"] = [{"nombre": "I", "medidas": viga}]
    _, piezas = contrato.separar(foto, complemento)
    assert piezas["tablero"]["cartela_losa"] == pytest.approx(0.05) and piezas["tablero"]["viga"] == viga
    t["vigas"][0] = "OTRA"
    with pytest.raises(NoSoportado, match="iguales"):
        contrato.separar(foto, complemento)


def test_dice_todo_lo_que_falta(caso):
    with pytest.raises(ValueError) as e:
        contrato.separar(caso[0])
    for campo in ("tablero.vigas_en_planta", "apoyos[E-1].estribo.largo", "apoyos[E-2].estribo.cota_base"):
        assert f"«{campo}»" in str(e.value)


@pytest.mark.parametrize("cambiar, error, mensaje", [
    (lambda f, c: f.update(formato="otro"), ValueError, "formato puente"),
    (lambda f, c: f["eje"].update(eje_puente=None), NoSoportado, "eje_puente"),
    (lambda f, c: f.update(tendones=[{}, {}]), NoSoportado, "2 tendones"),
    (lambda f, c: f["secciones"]["tableros"].append({}), NoSoportado, "2 secciones de tablero"),
    (lambda f, c: f["secciones"]["tableros"][0].update(desfase_eje=0.4), NoSoportado, "corrido"),
    (lambda f, c: f["secciones"]["tableros"][0].update(tipo="otro"), NoSoportado, "otro"),
    (lambda f, c: f["estribos"].pop(), NoSoportado, "estribo al inicio"),
    (lambda f, c: f["estribos"][0].update(esviaje_deg=10), NoSoportado, "signo"),
    (lambda f, c: f["pilas"][0].update(desfase=0.2), NoSoportado, "signo"),
    (lambda f, c: f["pilas"][0].update(estacion=1056.0), ValueError, "1056.0"),
    (lambda f, c: f["secciones"]["marcos"][2].update(h=1.0), NoSoportado, "hacia donde mira"),
    (lambda f, c: f["secciones"]["marcos"][1].update(forma="otra"), NoSoportado, "otra"),
    (lambda f, c: f["secciones"]["marcos"].pop(0), ValueError, "CAB"),
    (lambda f, c: f["secciones"]["marcos"][0].update(forma="circular"), NoSoportado, "no es rectangular"),
    (lambda f, c: f["estribos"][1].update(esviaje_deg=None), ValueError, r"apoyos\[E-2\].esviaje_deg"),
    (lambda f, c: c["tablero"].update(ancho_total=9.5), ValueError, "9.5"),
    (lambda f, c: c["tablero"].update(color="gris"), ValueError, "color"),
    (lambda f, c: c.update(otra=1), ValueError, "otra"),
    (lambda f, c: c["apoyos"][0].update(nombre="E-9"), ValueError, "E-9"),
])
def test_rechaza(caso, cambiar, error, mensaje):
    foto, complemento, *_ = caso
    cambiar(foto, complemento)
    with pytest.raises(error, match=mensaje):
        contrato.separar(foto, complemento)


def test_orden_separar(caso, tmp_path, capsys):
    foto, complemento, eje, piezas = caso
    foto["diafragmas"] = [{}]
    for nombre, d in (("f", foto), ("c", complemento)):
        (tmp_path / f"{nombre}.json").write_text(json.dumps(d), encoding="utf-8")
    orden = ["separar", *(str(tmp_path / f"{n}.json") for n in "feo"), "--complemento", str(tmp_path / "c.json")]
    assert cli.main(orden) == 2 and "--omitir" in capsys.readouterr().err
    assert cli.main([*orden, "--omitir"]) == 0
    assert json.loads((tmp_path / "o.json").read_text(encoding="utf-8")) == piezas
    assert cli.main([*orden, "--omitir"]) == 2 and "ya existe" in capsys.readouterr().err


# ---- las tablas crudas de la foto -----------------------------------------------------------
def _foto_con_tablas():
    return {"formato": "puente", "version": "1.0", "unidades": {"longitud": "m", "fuerza": "kN", "temperatura": "C"},
            "origen": {"archivo": "inventado.bdb", "extraido": "2026-01-15T10:00:00", "programa": "CSiBridge", "version": "27.1.0"},
            "tendones": [{}], "extra": {"tablas_csibridge": sintetico.datos()["tablas"]}}


def test_dibuja_y_contrasta_desde_las_tablas_de_la_foto(tmp_path, capsys):
    foto = tmp_path / "puente.json"
    foto.write_text(json.dumps(_foto_con_tablas()), encoding="utf-8")
    assert cli.main(["dibujar", str(foto), str(tmp_path / "p.dxf")]) == 0
    assert cli.main(["contrastar", str(foto), str(tmp_path / "p.dxf")]) == 0
    assert "inventado.bdb" in (tmp_path / "p-contraste-dxf.md").read_text(encoding="utf-8")


def test_los_datos_de_leer_pasan_sin_cambios():
    datos = sintetico.datos()
    assert contrato.datos_de(datos) is datos


@pytest.mark.parametrize("cambiar, mensaje", [
    (lambda f: f.update(version="2.0"), "version 1"),
    (lambda f: f["unidades"].update(longitud="mm"), "kN, m, C"),
    (lambda f: f.pop("extra"), "24 tablas"),
    (lambda f: f["extra"]["tablas_csibridge"].pop(lectura.TABLAS_DE_CABLES[0]), "1 tablas"),
])
def test_rechaza_una_foto_que_no_trae_lo_necesario(cambiar, mensaje):
    foto = _foto_con_tablas()
    cambiar(foto)
    with pytest.raises(ValueError, match=mensaje):
        contrato.datos_de(foto)
