# Pruebas sin AutoCAD. Los valores de referencia son los que AutoRebar 2027 v3.5
# mostro en la prueba viva del 1-ene-2027 (ver docs/PRUEBA-VIGA-COLUMNA.md).
import math
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "src"))
import calculo  # noqa: E402


def test_diametros():
    assert calculo.diametro_mm(16) == 16.0
    assert calculo.diametro_mm('3/4"') == 19.05
    assert calculo.diametro_mm("#8") == 25.4
    assert calculo.diametro_mm('1 1/4"') == 31.75
    assert calculo.diametro_mm("12mm") == 12.0


def test_masa_lineal():
    assert round(calculo.masa_lineal(10), 3) == 0.617
    assert round(calculo.masa_lineal(19.05), 3) == 2.237


def test_longitud_barra_en_L_como_autorebar():
    # AutoRebar: barra de 16 con tramos 3000 y 400 -> L = 3383
    assert round(calculo.longitud_corte([(0, 0), (3000, 0), (3000, 400)], 16)) == 3383


def test_longitud_estribo_como_autorebar():
    # AutoRebar: estribo de 10 en seccion 300x500 con recubrimiento 40 -> L = 1426
    v = [(5105.355, 359.289), (5009.645, 455.0), (5255.0, 455.0), (5255.0, 45.0),
         (5045.0, 45.0), (5045.0, 490.355), (5140.711, 394.645)]
    assert round(calculo.longitud_corte(v, 10)) == 1426


def test_barra_recta_no_descuenta():
    assert calculo.longitud_corte([(0, 0), (1000, 0), (2500, 0)], 25) == 2500


def test_radio_doblez_cambia_con_el_diametro():
    assert calculo.radio_eje_doblez(16) == 40.0          # mandril 4d
    assert calculo.radio_eje_doblez(20) == 80.0          # mandril 7d


def test_despiece_viga_y_peso():
    ops = calculo.despiece_viga({
        "nombre": "V1", "largo": 6000, "b": 300, "h": 500, "recubrimiento": 40,
        "superior": {"cantidad": 3, "diametro": '3/4"'}, "inferior": {"cantidad": 2, "diametro": '3/4"'},
        "adicionales": [{"cara": "sup", "cantidad": 2, "diametro": '3/4"', "desde": 40, "hasta": 2000}],
        "estribo": {"diametro": '3/8"', "separacion": 150}})
    barras = [o for o in ops if o["tipo"] == "barra"]
    est = [o for o in ops if o["tipo"] == "estribo"][0]
    assert len(barras) == 3 and est["cantidad"] == 40            # 5900/150 -> 39 espacios + 1
    sup = barras[0]
    assert round(calculo.longitud_corte(sup["puntos"], sup["diametro_mm"]), 1) == 6311.8
    p = calculo.peso_a_mano([{"diametro_mm": 19.05, "longitud_mm": 6311.8, "cantidad": 3}])
    assert math.isclose(p["total_kg"], 42.37, abs_tol=0.01)


def test_despiece_columna():
    ops = calculo.despiece_columna({"nombre": "C1", "b": 400, "h": 400, "altura": 3000,
                                    "longitudinal": {"cantidad": 8, "diametro": '3/4"', "empalme": 900},
                                    "estribo": {"diametro": '3/8"', "separacion": 100}})
    lon = [o for o in ops if o["tipo"] == "barra"][0]
    assert calculo.longitud_corte(lon["puntos"], lon["diametro_mm"]) == 3900
    assert [o for o in ops if o["tipo"] == "estribo"][0]["cantidad"] == 30


def test_leer_csv(tmp_path):
    f = tmp_path / "b.csv"
    f.write_text("Mark,Grade,Dia [mm],Cutting length 1 [mm],Variable,Cutting length 2 [mm],"
                 "Mass of each bar 1 [kg],Mass of each bar 2 [kg],Total number,Total length [mm],"
                 "Total mass [kg],%,Note,\nE1,B450C,10,1426,No,,0.88,,26,37076,22.85,1,,\n", encoding="utf-8")
    r = calculo.leer_csv_barlist(str(f))
    assert r["filas"][0]["marca"] == "E1" and r["filas"][0]["cantidad"] == 26 and r["total_kg"] == 22.85
