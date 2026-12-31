# -*- coding: utf-8 -*-
"""Pruebas de verificacion_pluvial.py. Datos sinteticos."""

import math

from base_edificio import CotejoCorpus, LineaDeComandos, comun, estado, filas, unittest

import verificacion_pluvial as pl

LIMITES = comun.cargar_limites("pluvial")["limites"]
IDF = [{"duracion_min": t, "intensidad_mm_h": i} for t, i in ((30, 120), (60, 80), (120, 50), (240, 26))]


def techo(clave="bajantes", lluvia=100, autoridad=None, **pieza):
    dato = dict({"nombre": "P1", "diametro_mm": 101.6, "area_techo_m2": 400}, **pieza)
    return {"lluvia_techo": {"intensidad_mm_h": lluvia, "fijada_por_autoridad": autoridad}, clave: [dato]}


def tramo(**cambios):
    return {"tramos": [dict({"nombre": "T1", "diametro_mm": 300, "pendiente_pct": 1, "n": 0.013,
                             "caudal_l_s": 50}, **cambios)]}


class Pluvial(CotejoCorpus, LineaDeComandos, unittest.TestCase):
    limites, guion, ejemplo = "pluvial", "verificacion_pluvial.py", "pluvial.json"

    def test_techo_a_mano(self):
        # Techo 350 + muro 60/2 + 4 gpm x 9 x 25/100 = 350 + 30 + 9 = 389 m2.
        # Tabla 16, 4" y 100 mm/h: 427 m2. Con 440 de techo son 479 y no alcanza.
        extra = {"area_muro_m2": 60, "descarga_gpm": 4}
        f = filas(pl.verificar(techo(area_techo_m2=350, **extra)), "Bajante")[0]
        self.assertEqual((f["demanda"], f["capacidad"], f["estado"]), (389.0, 427, "CUMPLE"))
        self.assertEqual(estado(pl.verificar(techo(area_techo_m2=440, **extra)), "Bajante"), "NO CUMPLE")

    def test_lectura_conservadora_de_tablas(self):
        # 110 mm/h -> columna 125; pendiente 3 % -> fila 2 %; tubo de 160 mm -> 152: 561 m2.
        f = filas(pl.verificar(techo("colectores", 110, diametro_mm=160, pendiente_pct=3)), "Colector")[0]
        self.assertEqual(f["capacidad"], 561)
        self.assertEqual(f["lectura"], {"diametro_tabla_mm": 152.0, "lluvia_tabla_mm_h": 125, "pendiente_tabla_pct": 2.0})
        f = filas(pl.verificar(techo("canaletas", 100, diametro_mm=152, pendiente_pct=0.5)), "Canaleta")[0]
        self.assertEqual((f["capacidad"], f["estado"]), (89, "NO CUMPLE"))

    def test_fuera_de_tabla(self):
        self.assertEqual(estado(pl.verificar(techo(lluvia=150)), "Bajante"), "NO CUMPLE")
        self.assertEqual(estado(pl.verificar(techo(lluvia=151)), "Bajante"), "INCOMPLETO")
        self.assertEqual(estado(pl.verificar(techo("colectores", pendiente_pct=0.9)), "Colector"), "INCOMPLETO")
        r = pl.verificar(techo(diametro_mm=50))
        self.assertEqual((estado(r, "Diametro minimo"), estado(r, "Bajante")), ("NO CUMPLE", "INCOMPLETO"))

    def test_lluvia_menor_que_la_base(self):
        for lluvia, autoridad, esperado in ((100, None, "CUMPLE"), (95, None, "INCOMPLETO"), (95, True, "CUMPLE")):
            r = pl.verificar(techo(lluvia=lluvia, autoridad=autoridad))
            self.assertEqual(estado(r, "Lluvia de diseno del techo"), esperado)

    def test_casilla_del_codigo_fuera_de_proporcion_avisa(self):
        r = pl.verificar(techo("colectores", diametro_mm=381, pendiente_pct=1))
        self.assertEqual([f["estado"] for f in filas(r, "Colector")], ["CUMPLE", "AVISO"])
        self.assertIn("5063", filas(r, "Colector")[1]["motivo"])

    def test_tablas_completas_y_decrecientes(self):
        for clave in ("bajantes", "colectores", "canaletas"):
            valor = LIMITES[clave]["valor"]
            for tabla in [valor["filas"]] if "filas" in valor else valor["pendientes"].values():
                columnas = list(zip(*(tabla[d] for d in sorted(tabla, key=float))))
                self.assertEqual(len(columnas), len(valor["intensidades"]))
                self.assertTrue(all(list(c) == sorted(set(c)) for c in columnas))
                self.assertTrue(all(f == sorted(set(f), reverse=True) for f in tabla.values()))

    def test_racional_a_mano(self):
        # C = (0.95 x 6000 + 0.17 x 4000)/10000 = 0.638. Q = 0.638 x 90 x 10000/3600 = 159.5 L/s.
        r = pl.verificar({"cuencas": [{"nombre": "C1", "intensidad_mm_h": 90}],
                          "superficies": [{"cuenca": "C1", "tipo": "asfalto", "area_m2": 6000},
                                          {"cuenca": "C1", "tipo": "firme_menos_2", "area_m2": 4000}],
                          "tramos": [{"nombre": "T", "diametro_mm": 450, "pendiente_pct": 1, "n": 0.013,
                                      "cuencas": ["C1"]}]})
        self.assertAlmostEqual(r["cuencas"]["C1"]["c"], 0.638)
        self.assertAlmostEqual(r["cuencas"]["C1"]["caudal_l_s"], 159.5)
        self.assertEqual(filas(r, "Capacidad a tubo lleno (Manning)")[0]["demanda"], 159.5)

    def test_coeficiente_fuera_de_la_tabla_avisa(self):
        for tipo, c, esperado in (("metal", 0.5, "INCOMPLETO"), ("arenoso_menos_2", 0.3, "AVISO")):
            r = pl.verificar({"cuencas": [{"nombre": "C1", "intensidad_mm_h": 90}],
                              "superficies": [{"cuenca": "C1", "tipo": tipo, "c": c, "area_m2": 10}]})
            self.assertEqual(estado(r, "Coeficiente de escurrimiento"), esperado)

    def test_cuenca_sin_lluvia_queda_incompleta(self):
        r = pl.verificar({"cuencas": [{"nombre": "C"}], "superficies": [{"cuenca": "C", "c": 1, "area_m2": 10}]})
        self.assertEqual((estado(r, "Caudal de la cuenca"), r["veredicto"]), ("INCOMPLETO", "INCOMPLETO"))

    def test_manning_a_mano(self):
        # D = 0.300, S = 0.01, n = 0.013: R = 0.075, R^(2/3) = 0.17784; V = 1.368 m/s; Q = 96.7 L/s.
        caudal, velocidad = pl.tubo_lleno(0.3, 0.01, 0.013)
        self.assertAlmostEqual(velocidad, 1.368, places=3)
        self.assertAlmostEqual(caudal, 0.0967, places=4)
        # A medio tubo: la mitad del caudal con la misma velocidad.
        relativo, parcial = pl.tirante(caudal / 2, 0.3, 0.01, 0.013)
        self.assertAlmostEqual(relativo, 0.5, places=9)
        self.assertAlmostEqual(parcial, velocidad, places=9)
        self.assertLess(pl.tirante(caudal, 0.3, 0.01, 0.013)[0], 0.83)

    def test_tramo(self):
        titulo = "Velocidad a caudal maximo"
        self.assertEqual(pl.verificar(tramo())["veredicto"], comun.SIN_FALLOS)
        r = pl.verificar(tramo(caudal_l_s=97))
        self.assertEqual((estado(r, "Capacidad a tubo lleno (Manning)"), estado(r, titulo)), ("NO CUMPLE", "INCOMPLETO"))
        self.assertEqual(estado(pl.verificar(tramo(caudal_l_s=0)), titulo), "AVISO")
        self.assertEqual(estado(pl.verificar(tramo(diametro_mm=299)), "Diametro minimo de la red"), "NO CUMPLE")
        self.assertEqual(estado(pl.verificar(tramo(pendiente_pct=0.1, caudal_l_s=10)), titulo), "NO CUMPLE")

    def test_retencion_a_mano(self):
        # C A = 0.5 x 20000 = 10000 m2; salida 50 L/s = 90 m3 cada 30 min.
        # 30 min: 600 - 90 = 510. 60: 800 - 180 = 620. 120: 1000 - 360 = 640. 240: 1040 - 720 = 320.
        base = {"area_m2": 20000, "c": 0.5, "tc_min": 30, "caudal_salida_l_s": 50, "idf": IDF}
        # Entre 60 y 120 min la lamina va de 80 a 100 mm: exponente ln(1.25)/ln(2) = 0.3219.
        # V' = 0 en t = 60 (800 x 0.3219/180)^(1/0.6781) = 101.8 min: V = 948.3 - 305.3 = 643.0 m3.
        r = pl.verificar({"retencion": dict(base, volumen_disponible_m3=655)})
        curva, critica = r["retencion"]["por_duracion"], r["retencion"]["critica"]
        self.assertEqual([round(p["volumen_m3"], 6) for p in curva if not p["interpolado"]], [510, 620, 640, 320])
        t = 60 * (800 * math.log2(1.25) / 180) ** (1 / (1 - math.log2(1.25)))
        self.assertTrue(critica["interpolado"])
        self.assertAlmostEqual(critica["duracion_min"], t)
        self.assertAlmostEqual(critica["volumen_m3"], 800 * (t / 60) ** math.log2(1.25) - 3 * t)
        self.assertEqual(r["veredicto"], comun.SIN_FALLOS)
        r = pl.verificar({"retencion": dict(base, volumen_disponible_m3=641)})
        self.assertEqual(r["veredicto"], "NO CUMPLE")
        self.assertEqual(pl.verificar({"retencion": base})["veredicto"], "INCOMPLETO")

    def test_retencion_sin_salida_pide_curva_mas_larga(self):
        dato = {"area_m2": 100, "c": 1, "tc_min": 60, "caudal_salida_l_s": 0, "volumen_disponible_m3": 99, "idf": IDF}
        r = pl.verificar({"retencion": dato})
        self.assertEqual(len(r["retencion"]["por_duracion"]), 3)
        self.assertEqual(estado(r, "Duracion critica"), "INCOMPLETO")

    def test_retencion_con_curva_pobre(self):
        base = {"area_m2": 10000, "c": 0.9, "tc_min": 10, "caudal_salida_l_s": 25}

        def correr(disponible, *puntos):
            idf = [{"duracion_min": t, "intensidad_mm_h": i} for t, i in puntos]
            return pl.verificar({"retencion": dict(base, idf=idf, volumen_disponible_m3=disponible)})
        # Con (60, 60) el volumen real es 450 m3: ninguna curva recortada puede dar por bueno menos.
        self.assertEqual(correr(220, (10, 150), (240, 15))["veredicto"], "NO CUMPLE")
        self.assertEqual(correr(400, (10, 150), (240, 15))["veredicto"], "INCOMPLETO")
        self.assertEqual(correr(400, (120, 30), (240, 15))["veredicto"], "INCOMPLETO")
        self.assertEqual(correr(400, (10, 150), (60, 60), (240, 15))["veredicto"], "NO CUMPLE")
        self.assertEqual(correr(460, (10, 150), (30, 90), (60, 60), (240, 15))["veredicto"], comun.SIN_FALLOS)

    def test_retencion_sin_datos_desde_tc(self):
        # Volumen 0 en una curva que empieza tarde: entre tc y su primer punto no se sabe nada.
        for salida, puntos in ((50, [(1440, 5)]), (60, [(120, 20), (240, 11)])):
            idf = [{"duracion_min": t, "intensidad_mm_h": i} for t, i in puntos]
            r = pl.verificar({"retencion": {"area_m2": 10000, "c": 0.9, "tc_min": 10, "idf": idf,
                                            "caudal_salida_l_s": salida, "volumen_disponible_m3": 0}})
            self.assertEqual((r["retencion"]["critica"]["volumen_m3"], r["veredicto"]), (0, "INCOMPLETO"))

    def test_retencion_con_intensidad_casi_constante(self):
        curva = pl.volumen_retencion(9000, 0.025, 10, [(10, 100), (20, 99.9999999)])
        self.assertEqual([p["duracion_min"] for p in curva], [10, 20])

    def test_retencion_que_no_es_objeto(self):
        for malo in ("x", [1], 5):
            with self.assertRaises(comun.ErrorEntrada):
                pl.verificar({"cuencas": [{"nombre": "C"}], "retencion": malo,
                              "superficies": [{"cuenca": "C", "c": 1, "area_m2": 10}]})

    def test_retencion_interpola_en_tc(self):
        curva = pl.volumen_retencion(1000, 0, 45, [(30, 120), (60, 60)])
        self.assertEqual([p["duracion_min"] for p in curva], [45, 60])
        self.assertAlmostEqual(curva[0]["intensidad_mm_h"], 80)

    def test_metodo_racional_hasta_10_km2(self):
        r = pl.verificar({"cuencas": [{"nombre": "C"}], "superficies": [{"cuenca": "C", "c": 0.5, "area_m2": 1.1e7}]})
        self.assertEqual(r["veredicto"], "NO CUMPLE")

    def test_entradas_invalidas(self):
        ret = {"area_m2": 100, "c": 1, "tc_min": 60, "caudal_salida_l_s": 0, "idf": IDF}
        cuenca, sup = [{"nombre": "C"}], {"cuenca": "C", "area_m2": 1, "c": 1}
        malas = [
            {}, {"bajantes": [{"nombre": "B", "diametro_mm": 100, "area_techo_m2": 5}]},
            techo(diametro_mm=4), techo(area_techo_m2=math.inf), techo(pendiente_pct=1), techo("colectores"),
            techo(lluvia=0), tramo(n=None), tramo(n=1.3), tramo(cuencas=["C"]), tramo(caudal_l_s=None),
            tramo(caudal_l_s=None, cuencas=["C"]), tramo(caudal_l_s=None, cuencas="C"),
            {"cuencas": cuenca}, {"superficies": [sup]}, {"cuencas": cuenca, "superficies": [dict(sup, c=1.2)]},
            {"cuencas": cuenca, "superficies": [dict(sup, c=None)]},
            {"cuencas": cuenca, "superficies": [dict(sup, tipo="grava")]},
            dict(tramo(caudal_l_s=None, cuencas=["C", "C"]), cuencas=cuenca, superficies=[sup]),
            {"retencion": dict(ret, idf=[])}, {"retencion": dict(ret, tc_min=500)},
            {"retencion": dict(ret, cuenca="C")}, {"retencion": dict(ret, area_m2=None, c=None, cuenca=["C"])},
            {"retencion": dict(ret, idf=IDF + [{"duracion_min": 300, "intensidad_mm_h": 5}])},
            {"retencion": dict(ret, idf=IDF + [{"duracion_min": 300, "intensidad_mm_h": 30}])}]
        for mala in malas:
            with self.subTest(str(mala)[:120]), self.assertRaises(comun.ErrorEntrada):
                pl.verificar(mala)


if __name__ == "__main__":
    unittest.main()
