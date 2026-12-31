# -*- coding: utf-8 -*-
"""Pruebas de verificacion_rociadores.py. Datos sinteticos."""

import random

from base_edificio import CotejoCorpus, LineaDeComandos, comun, estado, filas, unittest

import verificacion_rociadores as ro

LIMITES = comun.cargar_limites("rociadores")["limites"]
RECTANGULO = [(0, 0), (12, 0), (12, 6), (0, 6)]


def sistema(**cambios):
    return dict({"riesgo": "bajo", "grupo": "O", "repuestos": 6}, **cambios)


def recinto(**cambios):
    return dict({"nombre": "R1", "tipo": "STD", "area_m2": 72, "numero_rociadores": 4}, **cambios)


def caso(recintos=None, **cambios):
    return dict({"id": "SINTETICO", "sistema": sistema(), "recintos": recintos or [recinto()]}, **cambios)


def con_posiciones(puntos, vertices=RECTANGULO, **cambios):
    return caso([recinto(numero_rociadores=len(puntos), **cambios)],
                vertices=[{"recinto": "R1", "x": x, "y": y} for x, y in vertices],
                rociadores=[{"recinto": "R1", "nombre": "C%d" % i, "x": x, "y": y}
                            for i, (x, y) in enumerate(puntos, 1)])


class Rociadores(CotejoCorpus, LineaDeComandos, unittest.TestCase):
    limites, guion, ejemplo = "rociadores", "verificacion_rociadores.py", "rociadores.json"

    def test_caso_a_mano(self):
        # Recinto de 12 x 6 m = 72 m2 en riesgo ligero: 72/20.9 = 3.44 -> 4 rociadores.
        # Tres en fila en x = 2, 5 y 10: limites a 3.5 y 7.5 m. Cargan 21, 24 y 27 m2. Media 24.
        r = ro.verificar(con_posiciones([(2, 3), (5, 3), (10, 3)]))
        self.assertEqual([d["area_m2"] for d in r["area_por_rociador"]], [21.0, 24.0, 27.0])
        media = filas(r, "Cobertura media")[0]
        self.assertEqual((media["demanda"], media["minimo_por_area"], media["estado"]), (24.0, 4, "NO CUMPLE"))
        # Con cuatro a 3 m la media es 18. Amontonados en x = 1, 2, 3 y 10 la media sigue en 18,
        # pero C3 carga de 2.5 a 6.5 m (24 m2) y C4 de 6.5 a 12 m (33 m2).
        r = ro.verificar(con_posiciones([(1.5, 3), (4.5, 3), (7.5, 3), (10.5, 3)]))
        self.assertEqual(r["veredicto"], comun.SIN_FALLOS)
        r = ro.verificar(con_posiciones([(1, 3), (2, 3), (3, 3), (10, 3)]))
        self.assertEqual(estado(r, "Cobertura media"), "CUMPLE")
        peor = filas(r, "Area que carga el rociador mas cargado")[0]
        self.assertEqual((peor["demanda"], peor["estado"], peor["rociadores_que_exceden"]),
                         (33.0, "NO CUMPLE", ["C3", "C4"]))

    def test_areas_suman_el_recinto_concavo_y_en_cualquier_sentido(self):
        ele = [(0, 0), (10, 0), (10, 4), (4, 4), (4, 9), (0, 9)]
        azar = random.Random(7)
        puntos = [p for p in ((azar.uniform(0, 10), azar.uniform(0, 9)) for _ in range(60)) if ro.dentro(p, ele)]
        for contorno in (ele, ele[::-1]):
            self.assertAlmostEqual(sum(ro.areas_tributarias(contorno, puntos)), 60.0, places=6)

    def test_contorno_que_no_es_un_poligono_simple(self):
        malos = {
            "se cruza": [(0, 0), (12, 6), (12, 0), (0, 6)],
            "dos lobulos por un vertice": [(0, 0), (20, 0), (20, 20), (10, 20), (10, 0), (10, -10), (0, -10)],
            "pajarita": [(0, 0), (10, 10), (20, 20), (20, 0), (10, 10), (0, 10)],
            "recorrido dos veces": [(0, 0), (10, 0), (10, 10), (0, 10)] * 2,
            "vertice repetido": [(0, 0), (0, 0), (10, 0), (10, 10)],
            "ida y vuelta": [(0, 0), (10, 0), (10, 10), (10, 15), (10, 10), (0, 10)],
            "alineado": [(0, 0), (5, 0), (9, 0)]}
        for clave, vertices in malos.items():
            with self.subTest(clave), self.assertRaises(comun.ErrorEntrada):
                ro.contorno_valido(vertices, "R")
        for vertices in (RECTANGULO, RECTANGULO + [(0, 0)], [(0, 0), (6, 0), (12, 0), (12, 6), (0, 6)],
                         [(0, 0), (4, 0), (0, 3)]):
            self.assertGreater(abs(ro.area_poligono(ro.contorno_valido(vertices, "R"))), 5)

    def test_sin_contorno_se_dice_que_falta_el_reparto(self):
        juntos = con_posiciones([(0.5 + i / 10, 3) for i in range(4)], area_m2=72)
        r = ro.verificar({k: v for k, v in juntos.items() if k != "vertices"})
        self.assertEqual((estado(r, "Area que carga cada rociador"), r["veredicto"]), ("INCOMPLETO", "INCOMPLETO"))
        self.assertEqual(estado(ro.verificar(caso()), "Area que carga cada rociador"), "AVISO")

    def test_limite_justo(self):
        for area, esperado in ((41.8, "CUMPLE"), (41.81, "NO CUMPLE")):
            r = ro.verificar(caso([recinto(area_m2=area, numero_rociadores=2)]))
            self.assertEqual(estado(r, "Cobertura media"), esperado)

    def test_coberturas(self):
        for tipo, instalacion, riesgo, esperado in (
                ("STD", "techo", "bajo", 20.9), ("STD", "techo", "ordinario", 12.1), ("STD", "techo", "alto", 8.4),
                ("STD", "pared", "bajo", 18.2), ("STD", "pared", "ordinario", 9.3), ("STD", "pared", "alto", None),
                ("EC", "techo", "ordinario", 37.2), ("QREC", "techo", "bajo", 37.2), ("EC", "techo", "alto", None),
                ("QR", "techo", "ordinario", None), ("ESFR", "techo", "alto", None)):
            dato = {"tipo": tipo, "instalacion": instalacion, "riesgo": riesgo}
            self.assertEqual(ro.cobertura_maxima(dato, LIMITES)[0], esperado, dato)

    def test_listado_del_producto_suple_o_reduce_pero_no_amplia(self):
        qr = {"tipo": "QR", "instalacion": "techo", "riesgo": "ordinario"}
        self.assertEqual(ro.cobertura_maxima(dict(qr, cobertura_listada_m2=12), LIMITES)[0], 12)
        ec = dict(qr, tipo="EC")
        self.assertEqual(ro.cobertura_maxima(dict(ec, cobertura_listada_m2=30), LIMITES)[0], 30)
        self.assertEqual(ro.cobertura_maxima(dict(ec, cobertura_listada_m2=50), LIMITES)[0], 37.2)
        r = ro.verificar(caso([recinto(tipo="QR", riesgo="ordinario")]))
        self.assertEqual(estado(r, "Cobertura"), "INCOMPLETO")

    def test_tabla_8(self):
        for tipo, riesgo, grupo, alta, esperado in (
                ("STD", "bajo", "O", False, "CUMPLE"), ("RESIDENCIAL", "bajo", "H", False, "CUMPLE"),
                ("RESIDENCIAL", "bajo", "O", False, "NO CUMPLE"), ("QR", "ordinario", "R", False, "CUMPLE"),
                ("STD", "ordinario", "R", False, "AVISO"), ("STD", "ordinario", "A", False, "CUMPLE"),
                ("EC", "ordinario", "A", False, "NO CUMPLE"), ("CMSA", "alto", "I", False, "CUMPLE"),
                ("CMSA", "alto", "A", True, "NO CUMPLE"), ("ESFR", "alto", "A", True, "CUMPLE"),
                ("QR", "alto", "M", False, "INCOMPLETO")):
            r = ro.verificar(caso([recinto(tipo=tipo)], sistema=sistema(riesgo=riesgo, grupo=grupo, alta_estiba=alta)))
            self.assertEqual(estado(r, "Tipo de rociador segun el riesgo"), esperado, (tipo, riesgo, grupo))

    def test_pared(self):
        for cambios, esperado in (({"cielo_liso_y_plano": True}, "CUMPLE"), ({}, "INCOMPLETO"),
                                  ({"cielo_liso_y_plano": False}, "NO CUMPLE"),
                                  ({"cielo_liso_y_plano": True, "riesgo": "ordinario"}, "NO CUMPLE")):
            r = ro.verificar(caso([recinto(instalacion="pared", **cambios)]))
            self.assertEqual(estado(r, "Rociador de pared"), esperado, cambios)

    def test_repuestos_y_detector_de_flujo(self):
        for total, esperado in ((1, 6), (299, 6), (300, 12), (999, 12), (1000, 24), (1001, 24)):
            self.assertEqual(ro.repuestos_exigidos(total, LIMITES["repuestos"]), esperado)
        self.assertFalse(filas(ro.verificar(caso(sistema=sistema(total_rociadores=20))), "Detector de flujo de agua"))
        for tiene, esperado in ((None, "INCOMPLETO"), (True, "CUMPLE"), (False, "NO CUMPLE")):
            r = ro.verificar(caso(sistema=sistema(total_rociadores=21, detector_flujo=tiene)))
            self.assertEqual(estado(r, "Detector de flujo de agua"), esperado)
        r = ro.verificar(caso([recinto(numero_rociadores=None)], sistema=sistema(repuestos=None)))
        self.assertEqual(estado(r, "Rociadores de repuesto"), "INCOMPLETO")

    def test_recinto_sin_rociadores(self):
        r = ro.verificar(caso([recinto(numero_rociadores=0), recinto(nombre="R2")]))
        self.assertEqual(filas(r, "Cobertura media", "R1")[0]["minimo_por_area"], 4)
        self.assertEqual(r["veredicto"], "NO CUMPLE")

    def test_pulsadores(self):
        r = ro.verificar({"niveles": [{"nombre": "PB", "recorrido_max_a_pulsador_m": 60}, {"nombre": "N2"}],
                          "pulsadores": [{"nombre": n, "nivel": "PB", "altura_m": h}
                                         for n, h in (("P1", 1.5), ("P2", 2.0), ("P3", 1.2), ("P4", 2.01))],
                          "salidas": [{"nivel": "PB", "nombre": "S1", "pulsador": "P1"},
                                      {"nivel": "PB", "nombre": "S2"}]})
        self.assertEqual([f["estado"] for f in filas(r, "Altura del pulsador")],
                         ["CUMPLE", "CUMPLE", "NO CUMPLE", "NO CUMPLE"])
        self.assertEqual([f["estado"] for f in filas(r, "Recorrido hasta un pulsador")], ["CUMPLE", "NO CUMPLE"])
        self.assertEqual([f["estado"] for f in filas(r, "Pulsador cerca de la salida")],
                         ["CUMPLE", "NO CUMPLE", "INCOMPLETO"])
        solo = {"niveles": [{"nombre": "PB", "recorrido_max_a_pulsador_m": 30}]}
        self.assertEqual(ro.verificar(solo)["veredicto"], "NO CUMPLE")
        solo = dict(solo, niveles=[{"nombre": "PB"}], pulsadores=[{"nombre": "P", "nivel": "PB", "altura_m": 1.5}])
        self.assertEqual(estado(ro.verificar(solo), "Recorrido hasta un pulsador"), "INCOMPLETO")

    def test_entradas_invalidas(self):
        nivel = [{"nombre": "PB"}]
        malas = [
            {}, {"sistema": sistema()}, caso(sistema={"riesgo": "bajo"}), caso([recinto(tipo="XX")]),
            caso([recinto(area_m2=0)]), caso([recinto(), recinto()]), caso([recinto(cobertura=12)]),
            caso(sistema=sistema(total_rociadores=3)),
            con_posiciones([(2, 3), (2, 3.001)]), con_posiciones([(2, 3), (13, 3)]),
            con_posiciones([(2, 3)], area_m2=80), con_posiciones([(2, 3)], vertices=[(0, 0), (1, 1)]),
            dict(con_posiciones([(2, 3)]), rociadores=[{"recinto": "R9", "nombre": "a", "x": 1, "y": 1}]),
            {"niveles": nivel, "salidas": [{"nivel": "PB", "nombre": "S"}] * 2},
            dict(con_posiciones([(2, 3), (5, 3)]), rociadores=[{"recinto": "R1", "nombre": "a", "x": x, "y": 1} for x in (1, 5)]),
            {"niveles": nivel, "pulsadores": [{"nombre": "P", "nivel": "N9", "altura_m": 1.5}]},
            {"niveles": nivel, "salidas": [{"nivel": "PB", "nombre": "S", "pulsador": "P9"}]},
            {"niveles": nivel, "salidas": [{"nivel": "PB", "nombre": "S", "pulsador": ["P"]}]}]
        for mala in malas:
            with self.subTest(str(mala)[:120]), self.assertRaises(comun.ErrorEntrada):
                ro.verificar(mala)


if __name__ == "__main__":
    unittest.main()
