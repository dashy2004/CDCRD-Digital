# -*- coding: utf-8 -*-
"""Muro especial generico resuelto a mano (ACI 318-25 SI 18.10) y repetido en pulgada-libra."""
import math
import unittest

from base_muro import BASE, BAJO, con, fila, filas, vm

PULGADA, PSI, LIBRA = 25.4, 6.894757e-3, 4.4482216e-3     # mm, MPa y kN


class EjemploAMano(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.r = vm.verificar(BASE)

    def test_veredicto(self):
        self.assertEqual(self.r["veredicto"], "CUMPLE", [c for c in self.r["chequeos"] if c["estado"] != "CUMPLE"])
        self.assertTrue(self.r["resumen"]["cumple_todo"])

    def test_cortante_de_diseno(self):
        # hwcs/lw = 30/6 = 5 >= 2: omega_v = 1.5 (Tabla 18.10.3.3.3, p. 352).
        # hn = 30 m = 30/0.3048 = 98.4252 pies; raiz cubica 4.617095.
        # omega dinamico = 0.8 + 0.09 x 4.617095 = 1.215539.
        # Ve = 0 + 1.5 x 1.215539 x 1500 = 2734.96 kN.
        c = self.r["cortante"]
        self.assertEqual(c["omega_v"], 1.5)
        self.assertAlmostEqual(c["hn_pies"], 98.4252, places=4)
        self.assertAlmostEqual(c["omega_dinamico"], 1.215539, places=6)
        self.assertAlmostEqual(c["Ve_kN"], 2734.96, places=2)

    def test_hn_va_en_pies_tambien_en_la_edicion_si(self):
        # Con hn en metros saldria 0.8 + 0.09 x 30^(1/3) = 1.079651 y Ve = 2429.2 kN: 11 % menos.
        self.assertGreater(self.r["cortante"]["omega_dinamico"], 1.2)
        self.assertNotAlmostEqual(self.r["cortante"]["omega_dinamico"], 0.8 + 0.09 * 30 ** (1 / 3), places=2)
        self.assertAlmostEqual(vm.calculo.omega_dinamico(5.0, 30.48), 0.8 + 0.09 * 100 ** (1 / 3), places=12)

    def test_resistencia_al_cortante(self):
        # Acv = 6000 x 300 = 1.8e6 mm2; raiz(28) = 5.291503; hw/lw = 5: alfa_c = 0.17.
        # Vn = (0.17 x 5.291503 + 0.00344 x 420) x 1.8e6 = (0.899555 + 1.4448) x 1.8e6 N = 4219.84 kN.
        # Tope de un muro solo: 0.66 x 5.291503 x 1.8e6 = 6286.31 kN, no gobierna.
        # Vn >= cortante de Mn declarado: phi = 0.75; phi Vn = 3164.88 kN >= 2734.96. Razon 0.864157.
        c = fila(self.r, "Resistencia al cortante del segmento")
        self.assertAlmostEqual(c["demanda"], 2734.96, places=2)
        self.assertAlmostEqual(c["capacidad"], 3164.88, places=2)
        self.assertAlmostEqual(c["ratio"], 0.864157, places=5)
        self.assertEqual(c["estado"], "CUMPLE")
        self.assertAlmostEqual(self.r["cortante"]["Vn_kN"], 4219.84, places=2)
        self.assertIn("18.10.4.1", c["clausula"])
        self.assertIn("21.2.4.1", c["clausula"])

    def test_necesidad_de_elemento_de_borde(self):
        # delta_u/hwcs = 0.30/30 = 0.010; 1.5 x 0.010 = 0.015.
        # lw/(600 c) = 6/(600 x 1.2) = 0.008333. 0.015 >= 0.008333: hace falta (Ec. 18.10.6.2a, p. 356).
        b = self.r["borde"]
        self.assertIs(b["requiere_elemento_especial"], True)
        self.assertAlmostEqual(b["demanda"], 0.015, places=9)
        self.assertAlmostEqual(b["limite"], 0.008333, places=6)

    def test_ancho_o_capacidad_de_deriva(self):
        # (ii) raiz(1.2 x 6/40) = 0.424264 m > b = 0.30: no alcanza.
        # (iii) Ve/(0.66 raiz(f'c) Acv) = 2734.96/6286.31 = 0.435067; (lw/b)(c/b)/50 = 20 x 4/50 = 1.6.
        #       delta_c/hwcs = (4 - 1.6 - 0.435067)/100 = 0.019649 >= 0.015: cumple por (iii).
        c = fila(self.r, "Borde: ancho o capacidad de deriva")
        self.assertEqual(c["estado"], "CUMPLE")
        self.assertAlmostEqual(c["detalle"]["b_minimo_ii_m"], 0.424264, places=6)
        self.assertAlmostEqual(c["capacidad"], 0.019649, places=6)
        self.assertAlmostEqual(c["demanda"], 0.015, places=9)

    def test_geometria_del_elemento(self):
        # Longitud: mayor de c - 0.1 lw = 0.60 y c/2 = 0.60 -> 0.60 m; provista 0.65.
        self.assertAlmostEqual(fila(self.r, "Borde: longitud del elemento")["demanda"], 0.60, places=9)
        # Ancho: hu/16 = 2.7/16 = 0.16875 m.
        self.assertAlmostEqual(fila(self.r, "Borde: ancho por altura libre")["demanda"], 0.16875, places=9)
        # c/lw = 0.20 < 3/8: el minimo de 300 mm no aplica.
        self.assertEqual(filas(self.r, "Borde: ancho minimo de 300 mm"), [])
        # Altura confinada: mayor de lw = 6 y Mu/(4 Vu) = 30000/6000 = 5 -> 6 m.
        self.assertAlmostEqual(fila(self.r, "Borde: altura confinada")["demanda"], 6.0, places=9)

    def test_refuerzo_transversal_del_elemento(self):
        # Separacion: menor de 300/3 = 100, 6 x 19.05 = 114.3, so = 100 + (350 - 200)/3 = 150 y 150 -> 100 mm.
        s = fila(self.r, "Borde: separacion del refuerzo transversal")
        self.assertAlmostEqual(s["capacidad"], 0.100, places=9)
        self.assertEqual(s["estado"], "CUMPLE")
        # hx: menor de 350 y 2 x 300/3 = 200 mm; provisto 200.
        self.assertAlmostEqual(fila(self.r, "Borde: separacion entre barras soportadas")["capacidad"], 0.200, places=9)
        # Ag = 650 x 300 = 195000; Ach = 610 x 220 = 134200; Ag/Ach - 1 = 0.453055.
        # (a) 0.3 x 0.453055 x 28/420 = 0.009061; (b) 0.09 x 28/420 = 0.006000 -> 0.009061.
        # Ramas que cruzan bc1: 0.009061 x 100 x 610 = 552.73 mm2 (provisto 645).
        # Ramas que cruzan bc2: 0.009061 x 100 x 220 = 199.34 mm2 (provisto 258).
        uno, dos = filas(self.r, "Borde: confinamiento")
        self.assertAlmostEqual(uno["demanda"], 552.727, places=3)
        self.assertAlmostEqual(dos["demanda"], 199.344, places=3)
        self.assertEqual((uno["estado"], dos["estado"]), ("CUMPLE", "CUMPLE"))

    def test_refuerzo_distribuido(self):
        # 0.17 raiz(f'c) Acv = 1619.2 kN < Ve y hw/lw = 5 >= 2: dos capas (18.10.2.2, p. 347).
        self.assertEqual(fila(self.r, "Capas de refuerzo")["demanda"], 2)
        # Extremos: 0.5 x 5.291503/420 = 0.006299 (18.10.2.4(a), p. 350).
        self.assertAlmostEqual(fila(self.r, "Refuerzo longitudinal en los extremos")["demanda"], 0.006299, places=6)
        self.assertEqual(fila(self.r, "Cuantia transversal distribuida")["demanda"], 0.0025)
        # Separacion: menor de 450 mm y 3 x 300 = 900 mm; lw/3 = 2000 y lw/5 = 1200 no gobiernan.
        self.assertAlmostEqual(fila(self.r, "Separacion del refuerzo transversal")["capacidad"], 0.45, places=9)
        # hw/lw = 5 > 2: rho_l >= rho_t no aplica (18.10.4.3, p. 354).
        self.assertEqual(filas(self.r, "Cuantia longitudinal no menor"), [])

    def test_flexocompresion_es_dato_externo(self):
        c = fila(self.r, "Flexocompresion")
        self.assertEqual((c["estado"], c["ratio"]), ("CUMPLE", 0.82))
        self.assertIn("programa", c["fuente"])
        # Sin el acero concentrado declarado no se calcula: la fila lo dice y la salida tambien.
        self.assertIn("no calculado", c["nota"])
        self.assertFalse(self.r["seccion"]["calculada"])


class CaminoPulgadaLibra(unittest.TestCase):
    """Los mismos numeros con las formulas de la edicion pulgada-libra y conversion de unidades.

    Los coeficientes de la SI son conversiones redondeadas (2 psi = 0.166 y la SI da 0.17;
    8 psi = 0.664 y da 0.66; 6 psi = 0.498 y da 0.5): de ahi la tolerancia.
    """
    @classmethod
    def setUpClass(cls):
        cls.r = vm.verificar(BASE)
        cls.fc, cls.fy = 28.0 / PSI, 420.0 / PSI                 # psi
        cls.acv = (6000.0 / PULGADA) * (300.0 / PULGADA)         # in2

    def test_omega_dinamico_es_identico(self):
        # La Tabla 18.10.3.3.3 es la misma en las dos ediciones: 0.8 + 0.09 hn^(1/3) con hn en pies.
        hn = 30.0 * 1000.0 / PULGADA / 12.0
        self.assertAlmostEqual(self.r["cortante"]["omega_dinamico"], 0.8 + 0.09 * hn ** (1 / 3), places=6)

    def test_resistencia_nominal(self):
        # Vn = (2 raiz(f'c) + rho_t fyt) Acv, en libras.
        vn = (2.0 * math.sqrt(self.fc) + 0.00344 * self.fy) * self.acv * LIBRA
        self.assertAlmostEqual(self.r["cortante"]["Vn_kN"] / vn, 1.0, delta=0.012)

    def test_capacidad_de_deriva(self):
        ve = self.r["cortante"]["Ve_kN"] / LIBRA
        dc = (4.0 - (6.0 / 0.3) * (1.2 / 0.3) / 50.0 - ve / (8.0 * math.sqrt(self.fc) * self.acv)) / 100.0
        self.assertAlmostEqual(fila(self.r, "Borde: ancho o capacidad de deriva")["capacidad"] / dc, 1.0, delta=0.005)

    def test_refuerzo_en_los_extremos_y_limite_de_borde(self):
        # 6 raiz(f'c)/fy y 400/fy en psi.
        extremo = fila(self.r, "Refuerzo longitudinal en los extremos")["demanda"]
        self.assertAlmostEqual(extremo / (6.0 * math.sqrt(self.fc) / self.fy), 1.0, delta=0.005)
        limite = fila(vm.verificar(BAJO), "Borde sin elemento especial: estribos")
        self.assertAlmostEqual(limite["detalle"]["rho_limite"] / (400.0 / self.fy), 1.0, delta=0.02)

    def test_confinamiento_no_depende_de_las_unidades(self):
        requerido = 0.3 * (195000.0 / 134200.0 - 1.0) * self.fc / self.fy
        s, bc1 = 0.10 * 1000.0 / PULGADA, 0.61 * 1000.0 / PULGADA
        self.assertAlmostEqual(fila(self.r, "Borde: confinamiento")["demanda"],
                               requerido * s * bc1 * PULGADA ** 2, places=3)

    def test_separaciones_en_pulgadas(self):
        # 18 in = 457 mm (SI 450); 4 + (14 - hx)/3 in con hx = 200 mm -> 6 in = 152 mm (SI 150).
        self.assertAlmostEqual(vm.calculo.separacion_so(200.0), min(6.0, 4.0 + (14.0 - 200.0 / PULGADA) / 3.0) * PULGADA,
                               delta=3.0)
        self.assertAlmostEqual(fila(self.r, "Separacion del refuerzo longitudinal")["capacidad"] * 1000.0,
                               18.0 * PULGADA, delta=8.0)


class MuroBajoSinElementoDeBorde(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.r = vm.verificar(BAJO)

    def test_no_se_amplifica(self):
        # hwcs/lw = 6/8 = 0.75 <= 1: omega_v = 1 y omega dinamico = 1. Ve = 1200 kN.
        c = self.r["cortante"]
        self.assertEqual((c["omega_v"], c["omega_dinamico"]), (1.0, 1.0))
        self.assertAlmostEqual(c["Ve_kN"], 1200.0, places=6)

    def test_resistencia(self):
        # hw/lw = 0.75: alfa_c = 0.25. Acv = 8000 x 250 = 2.0e6.
        # Vn = (0.25 x 5.291503 + 0.0030 x 420) x 2.0e6 = (1.322876 + 1.26) x 2.0e6 N = 5165.75 kN.
        # phi = 0.75 (Vn >= cortante de Mn declarado): 3874.31 kN.
        c = fila(self.r, "Resistencia al cortante del segmento")
        self.assertAlmostEqual(c["capacidad"], 3874.31, places=2)
        self.assertEqual(c["estado"], "CUMPLE")

    def test_esfuerzo_en_la_fibra_extrema(self):
        # sigma = 1500e3/(8000 x 250) + 6 x 4000e6/(250 x 8000^2) = 0.75 + 1.50 = 2.25 MPa < 0.2 x 28 = 5.6.
        b = self.r["borde"]
        self.assertIs(b["requiere_elemento_especial"], False)
        self.assertAlmostEqual(b["demanda"], 2.25, places=9)
        self.assertAlmostEqual(b["limite"], 5.6, places=9)

    def test_sin_elemento_especial(self):
        # Ve = 1200 >= 0.083 x 5.291503 x 2.0e6 = 878.39 kN: hacen falta ganchos (18.10.6.5(a), p. 363).
        self.assertEqual(fila(self.r, "Borde sin elemento especial: ganchos")["estado"], "CUMPLE")
        # rho_borde = 0.004 <= 2.8/420 = 0.006667: no hacen falta estribos (18.10.6.5(b)).
        c = fila(self.r, "Borde sin elemento especial: estribos")
        self.assertEqual(c["estado"], "CUMPLE")
        self.assertAlmostEqual(c["detalle"]["rho_limite"], 0.006667, places=6)

    def test_rho_l_no_menor_que_rho_t(self):
        self.assertEqual(fila(self.r, "Cuantia longitudinal no menor")["estado"], "CUMPLE")

    def test_veredicto(self):
        self.assertEqual(self.r["veredicto"], "CUMPLE", [c for c in self.r["chequeos"] if c["estado"] != "CUMPLE"])


if __name__ == "__main__":
    unittest.main()
