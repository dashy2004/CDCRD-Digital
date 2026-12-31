# -*- coding: utf-8 -*-
"""Presion con contacto parcial y acero a flexion con el bloque de compresion. Casos a mano."""
import math
import sys
import unittest
from copy import deepcopy
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verificacion_zapata as zp

GRAVEDAD = "Presion de contacto, servicio gravitatorio"
SISMO = "Presion de contacto, servicio con sismo"
# B = L = 2 m y peso propio 2 x 2 x 0.4 x 25 = 40 kN: con P_serv = 160, la carga total es 200 kN.
BASE = {"zapata": {"B": 2.0, "L": 2.0, "h": 0.40}, "columna": {"cx": 0.40, "cy": 0.40},
        "materiales": {"fc": 21.0, "fy": 420.0, "gamma_hormigon": 25.0},
        "suelo": {"sigma_adm": 150.0, "sigma_adm_control": "corte"},
        "cargas": {"P_serv": 160.0, "Pu": 220.0, "sismo_aplica": False}}


def con(base=BASE, **cambios):
    """Copia de `base` con `seccion__clave=valor` cambiado."""
    e = deepcopy(base)
    for ruta, valor in cambios.items():
        seccion, clave = ruta.split("__")
        e[seccion][clave] = valor
    return e


def fila(resultado, nombre):
    return next(c for c in resultado["chequeos"] if c["chequeo"].startswith(nombre))


class ContactoParcial(unittest.TestCase):
    def test_gravedad_con_levantamiento_en_una_direccion(self):
        # e = 120/200 = 0.6 m > B/6 = 0.333. Lineal: 50 + 120/1.3333 = 140 y cumplia con 150.
        # Contacto parcial: 2 x 200 / (3 x 2 x (1 - 0.6)) = 166.67 kN/m2.
        r = zp.verificar(con(cargas__My_serv=120.0, cargas__Muy=150.0))
        c = fila(r, GRAVEDAD)
        self.assertAlmostEqual(c["demanda"], 166.666667, places=5)
        self.assertEqual(c["estado"], "NO CUMPLE")
        self.assertAlmostEqual(r["presion"]["maxima"], 166.7, places=6)
        self.assertEqual(r["presion"]["minima"], -40.0)
        self.assertTrue(any("levantamiento" in a for a in r["avisos"]))

    def test_sismo_con_levantamiento_en_una_direccion(self):
        # Admisible con sismo: 125 x 3.0/2.5 = 150. Antes daba 140 y CUMPLE.
        e = con(suelo__sigma_adm=125.0, cargas__P_serv_sismo=160.0, cargas__My_serv_sismo=120.0,
                cargas__sismo_aplica=None)
        r = zp.verificar(e)
        c = fila(r, SISMO)
        self.assertAlmostEqual(c["capacidad"], 150.0, places=9)
        self.assertAlmostEqual(c["demanda"], 166.666667, places=5)
        self.assertEqual(c["estado"], "NO CUMPLE")
        self.assertTrue(any("levantamiento" in a and "sismo" in a for a in r["avisos"]), r["avisos"])
        # En la otra direccion es lo mismo: la zapata es cuadrada.
        girada = con(e, cargas__My_serv_sismo=0.0, cargas__Mx_serv_sismo=-120.0)
        self.assertAlmostEqual(fila(zp.verificar(girada), SISMO)["demanda"], 166.666667, places=5)

    def test_en_el_borde_del_nucleo_las_dos_formulas_coinciden(self):
        # e = B/6: 2P/(3 b (B/2 - B/6)) = 2P/A = 100.
        r = zp.verificar(con(cargas__P_serv_sismo=160.0, cargas__My_serv_sismo=200.0 / 3.0))
        self.assertAlmostEqual(fila(r, SISMO)["demanda"], 100.0, places=6)

    def test_la_resultante_fuera_de_la_zapata_no_tiene_equilibrio(self):
        # e = 200/200 = 1.0 m = B/2.
        for clave, nombre in (("My_serv", GRAVEDAD), ("My_serv_sismo", SISMO)):
            r = zp.verificar(con(**{"cargas__P_serv_sismo": 160.0, "cargas__" + clave: 200.0}))
            c = fila(r, nombre)
            self.assertEqual((c["estado"], c["demanda"], c["ratio"]), ("NO CUMPLE", None, None), nombre)
            self.assertIn("equilibrio", c["motivo"])
        self.assertIsNone(zp.verificar(con(cargas__My_serv=200.0))["presion"]["maxima"])

    def test_biaxial_con_levantamiento_queda_incompleto(self):
        # Mx = My = 60: lineal 50 + 45 + 45 = 140 <= 150, minima 50 - 90 = -40.
        e = con(cargas__P_serv_sismo=160.0, cargas__Mx_serv_sismo=60.0, cargas__My_serv_sismo=60.0,
                suelo__sigma_adm=125.0)
        c = fila(zp.verificar(e), SISMO)
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertAlmostEqual(c["demanda"], 140.0, places=6)
        self.assertIn("dos direcciones", c["motivo"])
        g = fila(zp.verificar(con(cargas__Mx_serv=60.0, cargas__My_serv=60.0)), GRAVEDAD)
        self.assertEqual(g["estado"], "INCOMPLETO")

    def test_biaxial_que_ya_supera_la_admisible_no_cumple(self):
        # La lineal, 140, ya pasa de 130: con contacto parcial es mayor todavia.
        e = con(cargas__Mx_serv=60.0, cargas__My_serv=60.0, suelo__sigma_adm=130.0)
        c = fila(zp.verificar(e), GRAVEDAD)
        self.assertEqual(c["estado"], "NO CUMPLE")
        self.assertAlmostEqual(c["ratio"], 140.0 / 130.0, places=5)

    def test_sin_levantamiento_nada_cambia(self):
        # Mx = My = 20: 50 + 15 + 15 = 80 y minima 20.
        r = zp.verificar(con(cargas__Mx_serv=20.0, cargas__My_serv=20.0, cargas__Mux=1.0))
        c = fila(r, GRAVEDAD)
        self.assertAlmostEqual(c["demanda"], 80.0, places=6)
        self.assertEqual(c["estado"], "CUMPLE")
        self.assertFalse(any("levantamiento" in a for a in r["avisos"]))

    def test_el_renglon_del_nucleo_central_no_cambia(self):
        r = zp.verificar(con(cargas__My_serv=120.0))
        ex = fila(r, "Excentricidad ex")
        self.assertAlmostEqual(ex["demanda"], 0.6, places=9)
        self.assertEqual(ex["estado"], "NO CUMPLE")


class AceroConBloqueDeCompresion(unittest.TestCase):
    # B = L = 3 m, h = 0.50, d = 0.50 - 0.075 - 0.010 = 0.415 m en X; f'c = 25, fy = 420.
    BASE = {"zapata": {"B": 3.0, "L": 3.0, "h": 0.50, "recubrimiento": 0.075, "db": 0.020, "capa_inferior": "X",
                       "As_provisto_X_mm2": 14000, "As_provisto_Y_mm2": 14000},
            "columna": {"cx": 0.40, "cy": 0.40}, "materiales": {"fc": 25.0, "fy": 420.0},
            "suelo": {"sigma_adm": 800.0}, "cargas": {"P_serv": 4500.0, "Pu": 6250.0, "sismo_aplica": False}}

    def flexion(self, eje="X", **cambios):
        return fila(zp.verificar(con(self.BASE, **cambios)), "Flexion direccion " + eje)

    def test_cuantia_cercana_al_uno_por_ciento(self):
        # qu = 6250/9; Mu = qu x 3 x 1.3^2 / 2 = 1760.4167 kN m.
        # Rn = Mu / (0.9 x 3000 x 415^2) = 3.78578 MPa; 2 Rn / (0.85 x 25) = 0.356309.
        # rho = (21.25/420) x (1 - raiz(0.643691)) = 0.0100025; As = rho x 3000 x 415 = 12453.1 mm2.
        # Con el brazo fijo 0.95 d salian 11812.8: 5 % menos.
        c = self.flexion()
        self.assertAlmostEqual(c["Mu_kNm"], 1760.4, places=1)
        self.assertAlmostEqual(c["demanda"], 12453.1, delta=0.05)
        self.assertEqual((c["gobierna"], c["estado"]), ("flexion", "CUMPLE"))
        # Equilibrio: phi As fy (d - a/2) = Mu.
        As = c["demanda"]
        a = As * 420.0 / (0.85 * 25.0 * 3000.0)
        self.assertAlmostEqual(0.9 * As * 420.0 * (415.0 - a / 2.0) / 1e6, 6250.0 / 9.0 * 3.0 * 1.69 / 2.0, places=6)
        self.assertGreater(As / (1760.4167e6 / (0.9 * 420.0 * 0.95 * 415.0)), 1.05)

    def test_el_acero_requerido_nuevo_decide_el_veredicto_y_las_barras(self):
        # 12000 mm2 pasaban con 0.95 d (11812.8) y no alcanzan para 12453.1.
        c = self.flexion(zapata__As_provisto_X_mm2=12000)
        self.assertEqual(c["estado"], "NO CUMPLE")
        self.assertEqual(c["As_requerido_mm2"], round(c["demanda"], 0))
        for opcion in c["opciones_armado"]:
            self.assertGreaterEqual(opcion["As_provisto_mm2"], c["As_requerido_mm2"])

    def test_con_poco_momento_gobierna_el_minimo(self):
        # Mu = 253.5 kN m: rho = 0.001315 y As = 1637 mm2, menos que 0.0018 x 3000 x 500 = 2700.
        c = self.flexion(cargas__Pu=900.0)
        self.assertEqual(c["gobierna"], "As_min")
        self.assertEqual((c["As_calculado_mm2"], c["As_minimo_mm2"], c["As_requerido_mm2"]), (1637.0, 2700.0, 2700.0))

    def test_seccion_que_no_alcanza_no_cumple_y_no_da_nan(self):
        # Rn > 0.85 f'c / 2 = 10.625 MPa: no hay acero que equilibre Mu.
        r = zp.verificar(con(self.BASE, cargas__Pu=20000.0, zapata__As_provisto_X_mm2=None))
        c = fila(r, "Flexion direccion X")
        self.assertEqual((c["estado"], c["demanda"], c["As_calculado_mm2"]), ("NO CUMPLE", None, None))
        self.assertIn("no alcanza", c["motivo"])
        self.assertEqual(c["opciones_armado"], [])
        # El cortante no inventa una cuantia: sin acero requerido ni declarado queda incompleto.
        self.assertEqual(fila(r, "Cortante en una direccion X")["estado"], "INCOMPLETO")
        self.assertNotIn("NaN", str(r))

    def test_seccion_no_controlada_por_traccion_no_se_da_por_buena(self):
        # Pu = 11200: pide 25118 mm2. Con 30000, a/d = 0.476 y c/d = 0.560 > 0.003/(0.006 + 0.0021) = 0.370.
        c = self.flexion(cargas__Pu=11200.0, zapata__As_provisto_X_mm2=30000)
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("21.2.2", c["motivo"])
        # Sin acero declarado, los dos motivos.
        c = self.flexion(cargas__Pu=11200.0, zapata__As_provisto_X_mm2=None)
        self.assertIn("No se declaro", c["motivo"])
        self.assertIn("21.2.2", c["motivo"])
        # Acero de sobra en una seccion que con el requerido si lo estaba: tampoco.
        c = self.flexion(zapata__As_provisto_X_mm2=30000)
        self.assertEqual(c["estado"], "INCOMPLETO")

    def test_beta_1_baja_con_hormigones_de_mas_de_28_mpa(self):
        self.assertEqual(zp._beta_1(21.0), 0.85)
        self.assertAlmostEqual(zp._beta_1(35.0), 0.80, places=12)
        self.assertEqual(zp._beta_1(60.0), 0.65)


if __name__ == "__main__":
    unittest.main()
