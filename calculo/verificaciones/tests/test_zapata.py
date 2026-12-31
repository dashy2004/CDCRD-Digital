# -*- coding: utf-8 -*-
"""Cortante en una direccion de la zapata aislada. Casos sinteticos resueltos a mano."""
import math
import sys
import unittest
from copy import deepcopy
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verificacion_zapata as zp

BASE = {"zapata": {"B": 3.0, "L": 3.0, "h": 0.50, "recubrimiento": 0.075, "db": 0.020, "capa_inferior": "X",
                   "As_provisto_X_mm2": 2700, "As_provisto_Y_mm2": 2700},
        "columna": {"cx": 0.40, "cy": 0.40}, "materiales": {"fc": 25.0, "fy": 420.0},
        "suelo": {"sigma_adm": 200.0}, "cargas": {"P_serv": 1300.0, "Pu": 1800.0}}


def cortante(entrada, eje):
    return next(c for c in zp.verificar(entrada)["chequeos"]
                if c["chequeo"] == "Cortante en una direccion " + eje)


def con(**zapata):
    e = deepcopy(BASE)
    e["zapata"].update(zapata)
    return e


class CortanteUnaDireccion(unittest.TestCase):
    def test_caso_a_mano(self):
        # d = 0.415 m; q = 200 kPa; voladizo critico 1.30 - 0.415 = 0.885 m: Vu = 200 x 3 x 0.885 = 531 kN.
        # rho = 2700/(3000 x 415) = 0.0021687; raiz cubica 0.129442.
        # phiVc = 0.75 x 0.66 x 0.129442 x 5 x 3000 x 415 / 1000 = 398.85 kN. Con 0.17 daba 793.7 y pasaba.
        c = cortante(BASE, "X")
        self.assertAlmostEqual(c["demanda"], 531.0, places=3)
        self.assertAlmostEqual(c["capacidad"], 398.85, places=2)
        self.assertEqual(c["estado"], "NO CUMPLE")
        self.assertIn("5.6.9.15", c["clausula"])

    def test_la_resistencia_sube_con_la_raiz_cubica_del_acero(self):
        doble = cortante(con(As_provisto_X_mm2=5400), "X")["capacidad"]
        self.assertAlmostEqual(doble / cortante(BASE, "X")["capacidad"], 2 ** (1 / 3), places=5)

    def test_tope_de_042(self):
        c = cortante(con(As_provisto_X_mm2=1e6), "X")
        self.assertAlmostEqual(c["capacidad"], 0.75 * 0.42 * 5 * 3000 * 415 / 1000, places=3)

    def test_raiz_de_fc_limitada_a_83(self):
        alto = con()
        alto["materiales"]["fc"] = 100.0
        self.assertAlmostEqual(cortante(alto, "X")["capacidad"] / cortante(BASE, "X")["capacidad"], 8.3 / 5, places=5)

    def test_revisa_las_dos_direcciones(self):
        # Zapata alargada: el voladizo largo esta en Y, que antes no se revisaba.
        # Las barras en Y van sobre las de X: d = 0.415 - 0.020 = 0.395 m.
        larga = con(B=1.5, L=5.0)
        self.assertAlmostEqual(cortante(larga, "Y")["demanda"], 1800 / 7.5 * 1.5 * (2.3 - 0.395), places=3)
        self.assertEqual(cortante(larga, "Y")["estado"], "NO CUMPLE")
        self.assertEqual(cortante(larga, "X")["estado"], "CUMPLE")

    def test_sin_acero_declarado_usa_el_requerido_y_lo_dice(self):
        c = cortante(con(As_provisto_X_mm2=None), "X")
        flexion = next(f for f in zp.verificar(BASE)["chequeos"] if f["chequeo"].startswith("Flexion direccion X"))
        rho = flexion["As_requerido_mm2"] / (3000 * 415)
        self.assertAlmostEqual(c["capacidad"], 0.75 * 0.66 * rho ** (1 / 3) * 5 * 3000 * 415 / 1000, places=1)
        self.assertIn("requerido", c["supuesto_acero"])
        self.assertNotIn("supuesto_acero", cortante(BASE, "X"))

    def test_seccion_critica_dentro_de_la_columna(self):
        chica = con(B=1.0)
        self.assertEqual(cortante(chica, "X")["estado"], "INCOMPLETO")

    def test_acero_nulo_o_negativo_no_da_resistencia(self):
        self.assertEqual(cortante(con(As_provisto_X_mm2=0), "X")["estado"], "INCOMPLETO")
        self.assertEqual(zp.verificar(con(As_provisto_X_mm2=-5))["resumen"]["estado"], "INCOMPLETO")

    def test_geometria_imposible_queda_incompleta(self):
        for malo in ({"h": 0.05}, {"L": -3.0}):
            self.assertEqual(zp.verificar(con(**malo))["resumen"]["estado"], "INCOMPLETO")

    def test_avisa_que_no_usa_los_momentos_ultimos(self):
        momento = deepcopy(BASE)
        momento["cargas"]["Mux"] = 50.0
        self.assertTrue(any("Mux" in a for a in zp.verificar(momento)["avisos"]))
        self.assertFalse(any("Mux" in a for a in zp.verificar(BASE)["avisos"]))


if __name__ == "__main__":
    unittest.main()
