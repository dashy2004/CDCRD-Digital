# -*- coding: utf-8 -*-
"""Flexocompresion por franjas: dos secciones resueltas a mano, un metodo independiente y los limites."""
import math
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import muro_especial_calculo as mc
import muro_especial_seccion as ms

FC, FY = 28.0, 420.0            # beta1 = 0.85; 0.85 f'c = 23.8 MPa; Es ecu = 600 MPa


def sentido(piezas, barras, lw, dt, numero=1, franjas=ms.FRANJAS):
    if numero == 2:
        piezas, barras = ms.espejo(lw, piezas, barras)
    return ms.seccion(piezas, barras, FC, FY, lw, dt, franjas)


def bloque_y_barras(c, piezas, barras, xg, lw):
    """Metodo independiente: bloque integrado en forma cerrada por pieza y todo el acero como barras sueltas."""
    a = min(0.85 * c, lw)
    axial = momento = 0.0
    for x0, x1, ancho, _ in piezas:
        largo = max(0.0, min(x1, a) - x0)
        axial += 23.8 * ancho * largo
        momento += 23.8 * ancho * largo * (xg - x0 - largo / 2.0)
    for x, area in barras:
        tension = max(-FY, min(FY, 600.0 * (c - x) / c)) - (23.8 if x < a else 0.0)
        axial += area * tension
        momento += area * tension * (xg - x)
    return axial, momento


class RectangularAMano(unittest.TestCase):
    """Muro de 4000 x 250 mm con 2000 mm2 a 200 mm de cada extremo y sin acero repartido.

    Con c = 500 mm: a = 0.85 x 500 = 425 mm.
      Hormigon: 23.8 x 250 x 425 = 2 528 750 N, a 212.5 mm.
      Barra comprimida (x = 200): 600 x (500 - 200)/500 = 360 MPa; menos 23.8 del hormigon que
        desplaza, 336.2 MPa x 2000 = 672 400 N.
      Barra traccionada (x = 3800): 0.003 x 3300/500 = 0.0198, fluye: -420 x 2000 = -840 000 N.
      P = 2 528 750 + 672 400 - 840 000 = 2 361 150 N.
      M respecto al centro (2000): 2 528 750 x 1787.5 + 672 400 x 1800 + 840 000 x 1800
        = 4 520 140 625 + 1 210 320 000 + 1 512 000 000 = 7 242 460 625 N mm.
    """
    PIEZAS = ms.piezas(4000.0, 250.0, 0.0)
    BARRAS = ((200.0, 2000.0), (3800.0, 2000.0))

    def test_fuerzas_para_c_500(self):
        sec = sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0)
        axial, momento = ms.evaluar(500.0, sec)
        self.assertAlmostEqual(axial, 2361150.0, places=3)
        self.assertAlmostEqual(momento, 7242460625.0, places=0)

    def test_el_eje_neutro_sale_del_axial(self):
        sec = sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0)
        punto = ms.nominal(2361150.0, sec)
        self.assertAlmostEqual(punto["c"], 500.0, places=6)
        self.assertAlmostEqual(punto["Mn"] / 1e6, 7242.460625, places=4)
        self.assertAlmostEqual(punto["et"], 0.0198, places=9)

    def test_phi_y_resistencia_de_diseno(self):
        # et = 0.0198 >= ety + 0.003 = 0.0051: controlada por traccion, phi = 0.90 en la Tabla 21.2.2.
        # 21.2.2.3: 0.1 f'c Ag = 0.1 x 28 x 1e6 = 2 800 000 N > Pn = 2 361 150 N: el tope no actua.
        sec = sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0)
        punto = ms.de_diseno(0.9 * 2361150.0, sec, "aci")
        self.assertAlmostEqual(punto["phi"], 0.90, places=12)
        self.assertAlmostEqual(punto["c"], 500.0, places=5)
        self.assertAlmostEqual(punto["phiMn"] / 1e6, 0.9 * 7242.460625, places=3)

    def test_los_dos_sentidos_coinciden_en_una_seccion_simetrica(self):
        uno = ms.nominal(2361150.0, sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0, 1))
        dos = ms.nominal(2361150.0, sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0, 2))
        self.assertAlmostEqual(uno["c"], dos["c"], places=9)
        self.assertAlmostEqual(uno["Mn"], dos["Mn"], places=2)


class EleAMano(unittest.TestCase):
    """Muro en L: alma de 4000 x 250 mm y, en el extremo 1, un ala de 250 mm de espesor con 1000 mm de vuelo efectivo.

    Barras: 2000 mm2 en x = 125 (eje del ala) y 2000 mm2 en x = 3800. Sin acero repartido.
    Area: 250 x 4000 + 1000 x 250 = 1 250 000 mm2.
    Centroide: (1 000 000 x 2000 + 250 000 x 125)/1 250 000 = 1625 mm desde el extremo 1.

    Sentido 1 (ala comprimida), c = 200 mm: a = 170 mm, dentro del ala; ancho 1250 mm.
      Hormigon: 23.8 x 1250 x 170 = 5 057 500 N, a 85 mm.
      Barra del ala (x = 125): 600 x 75/200 = 225 MPa; menos 23.8: 201.2 x 2000 = 402 400 N.
      Barra del otro extremo: fluye en traccion, -840 000 N.
      P = 5 057 500 + 402 400 - 840 000 = 4 619 900 N.
      M = 5 057 500 x (1625 - 85) + 402 400 x (1625 - 125) + 840 000 x (3800 - 1625)
        = 7 788 550 000 + 603 600 000 + 1 827 000 000 = 10 219 150 000 N mm.

    Sentido 2 (ala traccionada), desde el extremo 2: barras en 200 y 3875; centroide a 2375 mm.
    Con c = 1000 mm: a = 850 mm, todo en el alma de 250 mm.
      Hormigon: 23.8 x 250 x 850 = 5 057 500 N, a 425 mm.
      Barra comprimida (x = 200): 600 x 800/1000 = 480 MPa, fluye: (420 - 23.8) x 2000 = 792 400 N.
      Barra del ala: fluye en traccion, -840 000 N.
      P = 5 057 500 + 792 400 - 840 000 = 5 009 900 N.
      M = 5 057 500 x (2375 - 425) + 792 400 x (2375 - 200) + 840 000 x (3875 - 2375)
        = 9 862 125 000 + 1 723 470 000 + 1 260 000 000 = 12 845 595 000 N mm.
    Con axiales parecidos, c = 200 mm si se comprime el ala y 1000 mm si se comprime el otro extremo.
    """
    LW = 4000.0
    PIEZAS = ms.piezas(LW, 250.0, 0.0, ala_1=(250.0, 1000.0, 0.0))
    BARRAS = ((125.0, 2000.0), (3800.0, 2000.0))

    def test_propiedades(self):
        area, xg, inercia = ms.propiedades(self.PIEZAS)
        self.assertAlmostEqual(area, 1250000.0, places=6)
        self.assertAlmostEqual(xg, 1625.0, places=9)
        # 250 x 4000^3/12 + 1e6 x 375^2 + 1000 x 250^3/12 + 250 000 x 1500^2
        self.assertAlmostEqual(inercia, 1.333333333e12 + 1.40625e11 + 1.302083333e9 + 5.625e11, delta=1e4)

    def test_sentido_1_ala_comprimida(self):
        sec = sentido(self.PIEZAS, self.BARRAS, self.LW, 3800.0, 1)
        axial, momento = ms.evaluar(200.0, sec)
        self.assertAlmostEqual(axial, 4619900.0, places=3)
        self.assertAlmostEqual(momento, 10219150000.0, places=0)
        self.assertAlmostEqual(ms.nominal(4619900.0, sec)["c"], 200.0, places=6)

    def test_sentido_2_ala_traccionada(self):
        sec = sentido(self.PIEZAS, self.BARRAS, self.LW, 3875.0, 2)
        axial, momento = ms.evaluar(1000.0, sec)
        self.assertAlmostEqual(axial, 5009900.0, places=3)
        self.assertAlmostEqual(momento, 12845595000.0, places=0)
        self.assertAlmostEqual(ms.nominal(5009900.0, sec)["c"], 1000.0, places=6)

    def test_el_eje_neutro_depende_del_sentido(self):
        uno = ms.nominal(4.8e6, sentido(self.PIEZAS, self.BARRAS, self.LW, 3800.0, 1))
        dos = ms.nominal(4.8e6, sentido(self.PIEZAS, self.BARRAS, self.LW, 3875.0, 2))
        self.assertLess(uno["c"], 250.0)
        self.assertGreater(dos["c"], 900.0)

    def test_girar_el_muro_intercambia_los_sentidos(self):
        girado = ms.espejo(self.LW, self.PIEZAS, self.BARRAS)            # el ala pasa al extremo 2
        for axial in (-5e5, 1e6, 4.8e6, 9e6):
            uno = ms.nominal(axial, sentido(self.PIEZAS, self.BARRAS, self.LW, 3800.0, 1))
            dos = ms.nominal(axial, sentido(girado[0], girado[1], self.LW, 3800.0, 2))
            self.assertAlmostEqual(uno["c"], dos["c"], places=7)
            self.assertAlmostEqual(uno["Mn"] / 1e6, dos["Mn"] / 1e6, places=6)

    def test_ala_de_ancho_cero_es_el_muro_rectangular(self):
        sin_ala = ms.piezas(self.LW, 250.0, 0.003)
        con_ala = ms.piezas(self.LW, 250.0, 0.003, ala_1=(250.0, 0.0, 0.003), ala_2=(0.0, 800.0, 0.003))
        self.assertEqual(sin_ala, con_ala)
        casi = ms.piezas(self.LW, 250.0, 0.003, ala_1=(250.0, 1e-9, 0.003))
        for numero in (1, 2):
            a = ms.nominal(3e6, sentido(sin_ala, self.BARRAS, self.LW, 3800.0, numero))
            b = ms.nominal(3e6, sentido(casi, self.BARRAS, self.LW, 3800.0, numero))
            self.assertAlmostEqual(a["c"], b["c"], places=6)
            self.assertAlmostEqual(a["Mn"] / 1e6, b["Mn"] / 1e6, places=5)


class MetodoIndependiente(unittest.TestCase):
    """Franjas con acero repartido frente al bloque cerrado con cada barra en su sitio."""
    LW, BW, RHO = 6000.0, 300.0, 0.00344

    def test_axial_igual_al_de_la_formula_cerrada_del_muro_rectangular(self):
        # muro_especial_calculo.axial_para_c integra el alma en forma cerrada: otro codigo, mismo modelo.
        piezas = ms.piezas(self.LW, self.BW, self.RHO)
        barras = ((300.0, 3000.0), (5700.0, 3000.0))
        sec = sentido(piezas, barras, self.LW, 5700.0)
        for c in (150.0, 600.0, 1254.1, 2900.0, 5999.0):
            cerrado = mc.axial_para_c(c, self.LW, self.BW, FC, FY, self.RHO, 3000.0, 300.0)
            self.assertAlmostEqual(ms.evaluar(c, sec)[0], cerrado, delta=1e-6 * abs(cerrado) + 1e-3)
        c = mc.eje_neutro_por_equilibrio(6000e3, self.LW, self.BW, FC, FY, self.RHO, 3000.0, 300.0)
        self.assertAlmostEqual(ms.nominal(6000e3, sec)["c"], c, places=6)

    def test_diagrama_del_muro_en_l_contra_barras_sueltas(self):
        # Alma con 2 barras de 129 mm2 cada 250 mm (rho = 258/(300 x 250) = 0.00344) y ala de 300 mm con
        # 1200 mm de vuelo y la misma malla: en el ala, 0.00344 x 1200 x 300 = 1238.4 mm2, en sus dos caras
        # (a 50 y 250 mm), 619.2 mm2 en cada una.
        piezas = ms.piezas(self.LW, self.BW, self.RHO, ala_1=(300.0, 1200.0, self.RHO))
        concentradas = ((150.0, 2000.0), (5700.0, 3000.0))
        reales = (tuple((125.0 + 250.0 * i, 258.0) for i in range(24)) + ((50.0, 619.2), (250.0, 619.2))
                  + concentradas)
        # El mismo acero en hilos cada 10 mm: 0.00344 x 300 x 10 = 10.32 mm2 en el alma y 41.28 mm2 en el ala.
        hilos = (tuple((5.0 + 10.0 * i, 10.32) for i in range(600)) + tuple((5.0 + 10.0 * i, 41.28) for i in range(30))
                 + concentradas)
        xg = ms.propiedades(piezas)[1]
        po = 23.8 * 2.16e6                                               # 0.85 f'c Ag = 51 408 kN
        for numero, dt in ((1, 5700.0), (2, 5850.0)):
            sec = sentido(piezas, concentradas, self.LW, dt, numero)
            centro = xg if numero == 1 else self.LW - xg
            for barras, tolerancia in ((hilos, 0.0005), (reales, 0.015)):
                p_vista, b_vista = (piezas, barras) if numero == 1 else ms.espejo(self.LW, piezas, barras)
                for c in (120.0, 250.0, 400.0, 900.0, 1800.0, 3500.0):
                    axial, momento = ms.evaluar(c, sec)
                    axial_b, momento_b = bloque_y_barras(c, p_vista, b_vista, centro, self.LW)
                    # Hilos finos: 0.05 %. Barra a barra, como se construye: 1.5 %, y solo con el eje
                    # neutro dentro del ala, donde una barra cambia de lado del bloque.
                    self.assertAlmostEqual(axial, axial_b, delta=tolerancia * po, msg=(numero, c))
                    self.assertAlmostEqual(momento, momento_b, delta=tolerancia * abs(momento_b), msg=(numero, c))

    def test_el_momento_converge_al_refinar_las_franjas(self):
        piezas = ms.piezas(self.LW, self.BW, 0.01, ala_1=(300.0, 1200.0, 0.01))
        barras = ((300.0, 3000.0), (5700.0, 3000.0))
        momentos = [ms.evaluar(900.0, sentido(piezas, barras, self.LW, 5700.0, 2, n))[1] for n in (6, 12, 24, 48, 3000)]
        axiales = [ms.evaluar(900.0, sentido(piezas, barras, self.LW, 5700.0, 2, n))[0] for n in (6, 3000)]
        errores = [abs(m - momentos[-1]) for m in momentos[:-1]]
        self.assertGreater(errores[0], 0.0)
        for grueso, fino in zip(errores, errores[1:]):
            self.assertLess(fino, grueso / 2.0)                          # baja con cada refinamiento
        self.assertLess(abs(ms.evaluar(900.0, sentido(piezas, barras, self.LW, 5700.0, 2))[1] - momentos[-1]),
                        1e-5 * momentos[-1])                            # con las franjas de produccion
        self.assertAlmostEqual(axiales[0], axiales[1], delta=1e-6 * abs(axiales[1]))   # el axial no depende


class Limites(unittest.TestCase):
    PIEZAS = ms.piezas(4000.0, 250.0, 0.004, ala_1=(250.0, 1000.0, 0.003))
    BARRAS = ((125.0, 2000.0), (3800.0, 2000.0))

    def test_compresion_pura(self):
        # Po = 0.85 f'c (Ag - Ast) + fy Ast (Ec. 22.4.2.2). Ast = 0.004 x 1e6 + 0.003 x 250 000 + 4000 = 8750 mm2.
        po, maximo = ms.axial_maximo(self.PIEZAS, self.BARRAS, FC, FY)
        self.assertAlmostEqual(po, 23.8 * (1250000.0 - 8750.0) + 420.0 * 8750.0, places=3)
        self.assertAlmostEqual(maximo, 0.80 * po, places=3)
        for numero in (1, 2):
            sec = sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0, numero)
            axial, momento = ms.evaluar(4000.0 * 1e6, sec)
            self.assertAlmostEqual(axial, po, delta=1e-6 * po)
            # El acero no es simetrico respecto al centroide del hormigon: queda un momento pequeno.
            self.assertLess(abs(momento), 0.02 * po * 4000.0)

    def test_traccion_pura(self):
        total = ms.traccion_maxima(self.PIEZAS, self.BARRAS, FY)
        self.assertAlmostEqual(total, 420.0 * 8750.0, places=3)
        for numero in (1, 2):
            sec = sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0, numero)
            self.assertAlmostEqual(ms.evaluar(1e-3, sec)[0], -total, delta=1e-3 * total)
            self.assertIsNone(ms.nominal(-1.01 * total, sec))
            self.assertIsNone(ms.nominal(1.01 * ms.axial_maximo(self.PIEZAS, self.BARRAS, FC, FY)[0], sec))

    def test_el_diagrama_nominal_crece_con_c(self):
        sec = sentido(self.PIEZAS, self.BARRAS, 4000.0, 3800.0, 2)
        axiales = [ms.evaluar(c, sec)[0] for c in (50.0, 200.0, 800.0, 2000.0, 3900.0, 8000.0)]
        self.assertEqual(axiales, sorted(axiales))


class Phi(unittest.TestCase):
    def test_tabla_21_2_2(self):
        ety = 420.0 / 200000.0                                           # 0.0021
        self.assertEqual(ms.phi_aci(0.0021, ety), 0.65)
        self.assertAlmostEqual(ms.phi_aci(0.0036, ety), 0.65 + 0.25 * 0.5, places=12)
        self.assertEqual(ms.phi_aci(0.0051, ety), 0.90)
        self.assertEqual(ms.phi_aci(-0.001, ety), 0.65)

    def test_la_tabla_21_del_codigo_imprime_otra_transicion(self):
        # CDCRD T5, Tabla 21 (p. 343): 0.75 + 0.15 (et - ety)/0.003 tambien en la columna de estribos.
        ety = 0.0021
        self.assertEqual(ms.phi_codigo(0.0021, ety), 0.65)
        self.assertAlmostEqual(ms.phi_codigo(0.0036, ety), 0.825, places=12)
        self.assertEqual(ms.phi_codigo(0.0060, ety), 0.90)

    def test_tope_de_21_2_2_3(self):
        # Ag = 1e6 mm2, f'c = 28: 0.1 f'c Ag = 2800 kN. Con Pn,bal = 12 800 kN, a media recta phi = 0.775.
        self.assertEqual(ms.tope_phi_por_axial(2.0e6, 12.8e6, 28.0, 1e6), 0.90)
        self.assertAlmostEqual(ms.tope_phi_por_axial(7.8e6, 12.8e6, 28.0, 1e6), 0.775, places=12)
        self.assertAlmostEqual(ms.tope_phi_por_axial(12.8e6, 12.8e6, 28.0, 1e6), 0.65, places=12)
        self.assertEqual(ms.tope_phi_por_axial(13.0e6, 12.8e6, 28.0, 1e6), 0.90)      # ya manda la Tabla 21.2.2
        self.assertEqual(ms.tope_phi_por_axial(3.0e6, 2.0e6, 28.0, 1e6), 0.90)       # Pn,bal < 0.1 f'c Ag: no aplica

    def test_el_tope_baja_la_resistencia_de_diseno(self):
        # Rectangular de 4000 x 250 con Pu = 5000 kN: Pn = Pu/phi pasa de 0.1 f'c Ag = 2800 kN.
        piezas, barras = ms.piezas(4000.0, 250.0, 0.0), ((200.0, 2000.0), (3800.0, 2000.0))
        sec = sentido(piezas, barras, 4000.0, 3800.0)
        aci, codigo = ms.de_diseno(5.0e6, sec, "aci"), ms.de_diseno(5.0e6, sec, "codigo")
        self.assertAlmostEqual(codigo["phi"], 0.90, places=12)
        self.assertLess(aci["phi"], 0.90)
        self.assertGreater(aci["phi"], 0.65)
        self.assertLess(aci["phiMn"], codigo["phiMn"])
        for punto in (aci, codigo):
            self.assertAlmostEqual(punto["phi"] * punto["Pn"], 5.0e6, delta=1.0)
        esperado = ms.tope_phi_por_axial(aci["Pn"], sec["pn_bal"], FC, 1e6)
        self.assertAlmostEqual(aci["phi"], esperado, places=9)


class Alas(unittest.TestCase):
    def test_vuelo_efectivo(self):
        # 18.10.5.2: el menor de media distancia al alma vecina y 25 % de la altura sobre la seccion.
        self.assertEqual(ms.vuelo_efectivo(3000.0, 2500.0, 30000.0), 2500.0)
        self.assertEqual(ms.vuelo_efectivo(3000.0, 2500.0, 6000.0), 1500.0)
        self.assertEqual(ms.vuelo_efectivo(1000.0, 2500.0, 30000.0), 1000.0)
        self.assertEqual(ms.vuelo_efectivo(3000.0, None, 30000.0), 3000.0)

    def test_alfa_sh(self):
        # Ec. 18.10.4.4: bw = 300, bcf = 1200, tcf = 300, Acv = 1.8e6: 0.7 x (1 + 450 000/1 800 000)^2 = 1.09375.
        self.assertAlmostEqual(ms.alfa_sh(300.0, 1200.0, 300.0, 1.8e6), 1.09375, places=12)
        self.assertEqual(ms.alfa_sh(300.0, 0.0, 0.0, 1.8e6), 1.0)                     # sin ala: 0.7, y no baja de 1.0
        self.assertEqual(ms.alfa_sh(300.0, 3000.0, 400.0, 1.8e6), 1.2)                # tope

    def test_anchos_de_la_zona_comprimida(self):
        piezas = ms.piezas(4000.0, 250.0, 0.0, ala_1=(250.0, 1000.0, 0.0))
        self.assertAlmostEqual(ms.ancho_medio(piezas, 200.0), 1250.0)
        self.assertAlmostEqual(ms.ancho_medio(piezas, 500.0), (1250.0 * 250.0 + 250.0 * 250.0) / 500.0)
        self.assertAlmostEqual(ms.ancho_minimo(piezas, 200.0), 1250.0)
        self.assertAlmostEqual(ms.ancho_minimo(piezas, 500.0), 250.0)

    def test_esfuerzos_extremos(self):
        # Rectangular: P/A +- 6M/(b l^2).
        piezas = ms.piezas(6000.0, 300.0, 0.0)
        uno, dos = ms.esfuerzos_extremos(6000e3, 30000e6, piezas, 6000.0)
        self.assertAlmostEqual(uno, mc.esfuerzo_fibra_extrema(6000e3, 30000e6, 6000.0, 300.0), places=9)
        self.assertAlmostEqual(dos, 6000e3 / 1.8e6 - 6 * 30000e6 / (300.0 * 6000.0 ** 2), places=9)
        # En L el extremo sin ala queda mas lejos del centroide y se comprime mas.
        ele = ms.piezas(4000.0, 250.0, 0.0, ala_1=(250.0, 1000.0, 0.0))
        inercia = ms.propiedades(ele)[2]
        ala = ms.esfuerzos_extremos(2e6, 5e9, ele, 4000.0)[0]
        punta = ms.esfuerzos_extremos(2e6, -5e9, ele, 4000.0)[1]
        self.assertAlmostEqual(ala, 2e6 / 1.25e6 + 5e9 * 1625.0 / inercia, places=9)
        self.assertAlmostEqual(punta, 2e6 / 1.25e6 + 5e9 * 2375.0 / inercia, places=9)
        self.assertGreater(punta, ala)


if __name__ == "__main__":
    unittest.main()
