# -*- coding: utf-8 -*-
"""Cada limite de ACI 318-25 (SI) 18.10 probado a sus dos lados."""
import math
import unittest

from base_muro import BASE, BAJO, con, estado, fila, filas, vm

mc = vm.calculo
R28 = math.sqrt(28.0)


class CortanteDeDiseno(unittest.TestCase):
    def test_omega_v_en_los_tres_tramos(self):
        # Tabla 18.10.3.3.3, p. 352.
        self.assertEqual([mc.omega_v(x) for x in (0.5, 1.0, 1.5, 2.0, 6.0)], [1.0, 1.0, 1.25, 1.5, 1.5])

    def test_omega_dinamico_solo_desde_hwcs_lw_2(self):
        self.assertEqual(mc.omega_dinamico(1.999, 60.0), 1.0)
        self.assertAlmostEqual(mc.omega_dinamico(2.0, 60.0), 0.8 + 0.09 * (60.0 / 0.3048) ** (1 / 3), places=12)

    def test_omega_dinamico_no_baja_de_1(self):
        # 0.8 + 0.09 hn^(1/3) = 1 con hn = (0.2/0.09)^3 = 10.974 pies = 3.345 m.
        self.assertEqual(mc.omega_dinamico(2.0, 3.30), 1.0)
        self.assertGreater(mc.omega_dinamico(2.0, 3.40), 1.0)

    def test_solo_se_amplifica_la_parte_sismica(self):
        # Ve = 300 + 1.5 x 1.215539 x 1500 = 3034.96 kN; amplificar todo daria 3281.95.
        r = vm.verificar(con(cortante__Vu_no_sismico=300.0))
        self.assertAlmostEqual(r["cortante"]["Ve_kN"], 3034.96, places=2)
        negativo = vm.verificar(con(cortante__Vu_no_sismico=-300.0))
        self.assertAlmostEqual(negativo["cortante"]["Ve_kN"], 3034.96, places=2)

    def test_interpolacion_entre_1_y_2(self):
        # hwcs/lw = 9/6 = 1.5: omega_v = 1.25 y omega dinamico = 1. Muro de 9 m: hw/lw = 1.5.
        r = vm.verificar(con(muro__hw=9.0, muro__hwcs=9.0, muro__hn=9.0, borde__metodo="esfuerzo",
                             seccion_critica__Mu=9000.0))
        self.assertEqual((r["cortante"]["omega_v"], r["cortante"]["omega_dinamico"]), (1.25, 1.0))
        self.assertAlmostEqual(r["cortante"]["Ve_kN"], 1875.0, places=6)

    def test_con_omega_0_no_se_usa_la_tabla(self):
        # 18.10.3.3.4, p. 353: Ve = 2.5 x 1500 = 3750 kN.
        r = vm.verificar(con(cortante__omega_0=2.5))
        self.assertAlmostEqual(r["cortante"]["Ve_kN"], 3750.0, places=6)
        self.assertIn("omega_0", r["cortante"]["origen_factor"])

    def test_omega_v_declarado_exige_fuente(self):
        self.assertEqual(estado(con(cortante__omega_v=1.8), "Cortante de diseno"), "INCOMPLETO")
        r = vm.verificar(con(cortante__omega_v=1.8, cortante__fuente_omega_v="Mpr/Mu de la seccion"))
        self.assertAlmostEqual(r["cortante"]["Ve_kN"], 1.8 * 1.215539 * 1500.0, places=2)

    def test_analisis_no_lineal_no_amplifica(self):
        # 18.10.3.3.1, p. 352.
        r = vm.verificar(con(cortante__analisis="no_lineal", cortante__Ve_no_lineal=2000.0,
                             cortante__fuente_Ve="analisis no lineal"))
        self.assertAlmostEqual(r["cortante"]["Ve_kN"], 2000.0, places=6)
        self.assertIsNone(r["cortante"]["omega_v"])
        self.assertEqual(estado(con(cortante__analisis="no_lineal"), "Cortante de diseno"), "INCOMPLETO")

    def test_sin_datos_no_hay_cortante_ni_conformidad(self):
        for clave in ("analisis", "VuEh", "Vu_no_sismico"):
            r = vm.verificar(con(**{"cortante__" + clave: None}))
            self.assertEqual(fila(r, "Cortante de diseno")["estado"], "INCOMPLETO", clave)
            self.assertEqual(fila(r, "Resistencia al cortante del segmento")["estado"], "INCOMPLETO", clave)
            self.assertEqual(r["veredicto"], "INCOMPLETO", clave)
        for clave in ("hwcs", "hn"):
            self.assertEqual(estado(con(**{"muro__" + clave: None}), "Cortante de diseno"), "INCOMPLETO", clave)


class ResistenciaAlCortante(unittest.TestCase):
    def test_alfa_c(self):
        # 18.10.4.1, p. 354.
        valores = [mc.alfa_c(x) for x in (1.0, 1.5, 1.75, 2.0, 3.0)]
        for obtenido, esperado in zip(valores, (0.25, 0.25, 0.21, 0.17, 0.17)):
            self.assertAlmostEqual(obtenido, esperado, places=12)

    def test_fc_no_pasa_de_85(self):
        self.assertEqual(mc.raiz_fc(84.0), math.sqrt(84.0))
        self.assertEqual(mc.raiz_fc(100.0), math.sqrt(85.0))
        self.assertTrue(any("85" in a for a in vm.verificar(con(materiales__fc=100.0))["avisos"]))

    def test_justo_a_cada_lado_de_la_resistencia(self):
        # phi Vn = 3164.88 kN. VuEh limite = 3164.88/(1.5 x 1.215539) = 1735.79 kN.
        self.assertEqual(estado(con(cortante__VuEh=1735.0), "Resistencia al cortante del segmento"), "CUMPLE")
        self.assertEqual(estado(con(cortante__VuEh=1736.5), "Resistencia al cortante del segmento"), "NO CUMPLE")

    def test_tope_de_un_muro_solo(self):
        # rho_t = 0.012: la ecuacion da (0.899555 + 5.04) x 1.8e6 = 10691 kN; el tope, 0.66 x raiz(28) x 1.8e6 = 6286.31.
        r = vm.verificar(con(refuerzo__rho_t=0.012, refuerzo__rho_l=0.012, refuerzo__db=0.0254))
        self.assertAlmostEqual(r["cortante"]["Vn_kN"], 0.66 * R28 * 1800.0, places=3)

    def test_tope_del_segmento_y_del_conjunto(self):
        # Con otro muro igual, el tope propio sube a 0.83 x raiz(28) x 1.8e6 = 7905.50 kN y el del conjunto
        # es 0.66 x raiz(28) x 3.6e6 = 12572.61 kN: la suma 7905.50 + 7905.50 queda cortada ahi.
        otro = {"id": "M2", "lw": 6.0, "bw": 0.30, "hw": 30.0, "rho_t": 0.012, "Pu_min": 2500.0}
        e = con(refuerzo__rho_t=0.012, refuerzo__rho_l=0.012, refuerzo__db=0.0254,
                cortante__conjunto={"Ve_total": 9000.0, "otros": [otro]})
        r = vm.verificar(e)
        self.assertAlmostEqual(r["cortante"]["Vn_kN"], 0.83 * R28 * 1800.0, places=3)
        c = fila(r, "Resistencia al cortante del conjunto")
        self.assertAlmostEqual(c["capacidad"], 0.75 * 0.66 * R28 * 3600.0, places=3)
        self.assertEqual(c["estado"], "CUMPLE")                 # 9000 <= 9429.46
        e["cortante"]["conjunto"]["Ve_total"] = 9500.0
        self.assertEqual(estado(e, "Resistencia al cortante del conjunto"), "NO CUMPLE")

    def test_conjunto_suma_sin_tope(self):
        # rho_t = 0.00344 en los dos: Vn = 4219.84 cada uno; suma 8439.68 < 12572.61.
        otro = {"lw": 6.0, "bw": 0.30, "hw": 30.0, "rho_t": 0.00344, "Pu_min": 2500.0}
        c = fila(vm.verificar(con(cortante__conjunto={"Ve_total": 5469.92, "otros": [otro]})), "Resistencia al cortante del conjunto")
        self.assertAlmostEqual(c["capacidad"], 0.75 * 8439.68, places=1)

    def test_conjunto_con_demanda_menor_que_la_del_segmento(self):
        otro = {"lw": 6.0, "bw": 0.30, "hw": 30.0, "rho_t": 0.00344, "Pu_min": 2500.0}
        e = con(cortante__conjunto={"Ve_total": 1000.0, "otros": [otro]})
        self.assertEqual(estado(e, "Resistencia al cortante del conjunto"), "INCOMPLETO")

    def test_razon_hw_lw_mayor_entre_muro_y_segmento(self):
        # 18.10.4.2, p. 354. Segmento de 3 m de alto en un muro de 30 x 6: manda hw/lw = 5 del muro.
        r = vm.verificar(con(muro__hw=3.0, muro__hw_muro=30.0, muro__lw_muro=6.0))
        self.assertAlmostEqual(r["cortante"]["alfa_c"], 0.17, places=12)
        # Muro bajo entero con un segmento esbelto dentro: manda el segmento.
        self.assertAlmostEqual(mc.alfa_c(max(2.0, 0.75)), 0.17, places=12)

    def test_traccion_neta_reduce_alfa_c(self):
        # Nu = -1260 kN: 0.17 x (1 - 1260e3/(3.5 x 1.8e6)) = 0.17 x 0.8 = 0.136 (Ec. 11.5.4.4 en MPa).
        r = vm.verificar(con(seccion_critica__Pu_min=-1260.0))
        self.assertAlmostEqual(r["cortante"]["alfa_c"], 0.136, places=9)
        self.assertTrue(any("0.17" in a and "11.5.4.4" in a for a in r["avisos"]))
        # Con el 2 que imprime la edicion SI, alfa_c seria 1.6: mas que sin traccion.
        self.assertEqual(mc.alfa_c_traccion(-1e12, 1.8e6), 0.0)

    def test_sin_axial_minimo_no_hay_conformidad(self):
        self.assertEqual(estado(con(seccion_critica__Pu_min=None), "Resistencia al cortante del segmento"), "INCOMPLETO")
        # Lo que ya no cumple sin traccion, no cumple.
        e = con(seccion_critica__Pu_min=None, cortante__VuEh=2500.0)
        self.assertEqual(estado(e, "Resistencia al cortante del segmento"), "NO CUMPLE")


class FactorPhi(unittest.TestCase):
    """phi Vn con 0.75 = 3164.88 kN y con 0.60 = 2531.90 kN; Ve = 2734.96 kN cae entre los dos."""

    def test_funcion(self):
        self.assertEqual(mc.phis_cortante(1.5, False, False), (0.75, 0.75))
        self.assertEqual(mc.phis_cortante(1.5, False, True), (0.60, 0.75))      # ACI exceptua; T5 5.5.5.1 no
        self.assertEqual(mc.phis_cortante(1.49, False, True), (0.60, 0.60))
        self.assertEqual(mc.phis_cortante(1.0, True, True), (0.60, 0.75))       # con omega_0
        self.assertEqual(mc.phis_cortante(1.0, False, None), (0.60, 0.75))      # dato desconocido
        self.assertEqual(mc.phis_cortante(None, False, True), (0.60, 0.60))     # analisis no lineal

    def test_contradiccion_entre_aci_y_codigo_no_se_elige(self):
        c = fila(vm.verificar(con(cortante__Vn_menor_que_cortante_de_Mn=True)), "Resistencia al cortante del segmento")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("5.5.5.1", c["motivo"])
        self.assertAlmostEqual(c["capacidad"], 2531.90, places=2)
        self.assertEqual(c["lectura_favorable"]["estado"], "CUMPLE")

    def test_dato_desconocido_no_aprueba(self):
        c = fila(vm.verificar(con(cortante__Vn_menor_que_cortante_de_Mn=None)), "Resistencia al cortante del segmento")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("Vn_menor_que_cortante_de_Mn", c["motivo"])

    def test_fuera_de_la_franja_las_dos_lecturas_coinciden(self):
        bajo = con(cortante__Vn_menor_que_cortante_de_Mn=True, cortante__VuEh=1300.0)     # Ve = 2370.3 <= 2531.9
        alto = con(cortante__Vn_menor_que_cortante_de_Mn=True, cortante__VuEh=1800.0)     # Ve = 3281.95 > 3164.88
        self.assertEqual(estado(bajo, "Resistencia al cortante del segmento"), "CUMPLE")
        self.assertEqual(estado(alto, "Resistencia al cortante del segmento"), "NO CUMPLE")

    def test_sin_excepcion_rige_060(self):
        # Muro de 9 m: omega_v = 1.25 < 1.5. Vn = (0.25 x raiz(28) + 1.4448) x 1.8e6 = 4981.82 kN; Ve = 1875.
        e = con(muro__hw=9.0, muro__hwcs=9.0, muro__hn=9.0, borde__metodo="esfuerzo",
                seccion_critica__Mu=9000.0, cortante__Vn_menor_que_cortante_de_Mn=True)
        c = fila(vm.verificar(e), "Resistencia al cortante del segmento")
        self.assertEqual(c["phi"], 0.60)
        self.assertAlmostEqual(c["capacidad"], 0.60 * 4981.82, places=1)

    def test_declarar_false_exige_fuente(self):
        self.assertEqual(estado(con(cortante__fuente_Mn=None), "Resistencia al cortante del segmento"), "INCOMPLETO")


class RefuerzoDistribuido(unittest.TestCase):
    def test_cuantia_longitudinal_a_los_dos_lados_de_00025(self):
        self.assertEqual(estado(con(refuerzo__rho_l=0.0025), "Cuantia longitudinal distribuida"), "CUMPLE")
        self.assertEqual(estado(con(refuerzo__rho_l=0.00249), "Cuantia longitudinal distribuida"), "NO CUMPLE")

    def test_cuantia_transversal_a_los_dos_lados_de_00025(self):
        self.assertEqual(estado(con(refuerzo__rho_t=0.0025), "Cuantia transversal distribuida"), "CUMPLE")
        self.assertEqual(estado(con(refuerzo__rho_t=0.00249), "Cuantia transversal distribuida"), "NO CUMPLE")

    def test_reduccion_de_rho_t_con_cortante_bajo(self):
        # 0.083 raiz(28) Acv = 790.55 kN. Umbral ACI 11.6.1: 0.5 x 0.75 x 0.17 x raiz(28) x 1.8e6 = 607.20 kN.
        # Umbral CDCRD T5 5.11.13.1: 0.042 x 0.60 x 0.17 x raiz(28) x 1.8e6 = 40.80 kN.
        f = lambda ve, coef, phi: mc.rho_t_minima(ve * 1e3, 1.0, 28.0, 1.8e6, 0.17, phi, coef, 12.7, 420.0)
        self.assertEqual((f(607.0, 0.5, 0.75), f(608.0, 0.5, 0.75)), (0.0020, 0.0025))
        self.assertEqual((f(40.7, 0.042, 0.60), f(40.9, 0.042, 0.60)), (0.0020, 0.0025))
        # Barra mayor de 16 mm o fy menor de 420: Tabla 11.6.1 da 0.0025.
        self.assertEqual(mc.rho_t_minima(1e3, 1.0, 28.0, 1.8e6, 0.17, 0.75, 0.5, 19.05, 420.0), 0.0025)
        self.assertEqual(mc.rho_t_minima(1e3, 1.0, 28.0, 1.8e6, 0.17, 0.75, 0.5, 12.7, 280.0), 0.0025)
        # Muro bajo: 0.5 x 0.75 x 0.25 = 0.094 > 0.083; manda el 0.083 de 18.10.2.1.
        g = lambda ve: mc.rho_t_minima(ve, 1.0, 28.0, 1.8e6, 0.25, 0.75, 0.5, 12.7, 420.0)
        self.assertEqual((g(790.0e3), g(791.0e3)), (0.0020, 0.0025))

    def test_entre_los_dos_umbrales_no_se_elige(self):
        # Ve = 1.5 x 1.215539 x 100 = 182.33 kN: entre 40.80 y 607.20. rho_t = 0.0022.
        e = con(cortante__VuEh=100.0, refuerzo__rho_t=0.0022)
        c = fila(vm.verificar(e), "Cuantia transversal distribuida")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("5.11.13.1", c["motivo"])
        self.assertEqual(estado(con(cortante__VuEh=20.0, refuerzo__rho_t=0.0022), "Cuantia transversal distribuida"), "CUMPLE")
        self.assertEqual(estado(con(cortante__VuEh=400.0, refuerzo__rho_t=0.0022), "Cuantia transversal distribuida"), "NO CUMPLE")
        self.assertEqual(estado(con(cortante__VuEh=100.0, refuerzo__rho_t=0.0019), "Cuantia transversal distribuida"), "NO CUMPLE")

    def test_rho_l_no_menor_que_rho_t_hasta_hw_lw_2(self):
        # 18.10.4.3, p. 354.
        self.assertEqual(estado(con(BAJO, refuerzo__rho_l=0.0029), "Cuantia longitudinal no menor"), "NO CUMPLE")
        doce = con(muro__hw=12.0, muro__hwcs=12.0, muro__hn=12.0)            # hw/lw = 2.0: aplica
        self.assertEqual(len(filas(vm.verificar(doce), "Cuantia longitudinal no menor")), 1)
        mas = con(muro__hw=12.1, muro__hwcs=12.1, muro__hn=12.1)
        self.assertEqual(filas(vm.verificar(mas), "Cuantia longitudinal no menor"), [])

    def test_separacion_a_los_dos_lados_de_450_mm(self):
        for clave, nombre in (("s_l", "Separacion del refuerzo longitudinal"), ("s_t", "Separacion del refuerzo transversal")):
            # Barra de 19 mm para que la cuantia salga a esa separacion.
            self.assertEqual(estado(con(**{"refuerzo__" + clave: 0.45, "refuerzo__db": 0.01905}), nombre), "CUMPLE")
            self.assertEqual(estado(con(**{"refuerzo__" + clave: 0.451, "refuerzo__db": 0.01905}), nombre), "NO CUMPLE")

    def test_separacion_no_pasa_de_tres_espesores(self):
        # bw = 0.12 m: 3 bw = 0.36 m. lw/bw = 50.
        e = con(muro__bw=0.12, refuerzo__s_l=0.36, refuerzo__capas=2, borde__elemento__b=0.12,
                borde__elemento__bc2=0.08)
        self.assertEqual(estado(e, "Separacion del refuerzo longitudinal"), "CUMPLE")
        self.assertEqual(estado(con(e, refuerzo__s_l=0.37), "Separacion del refuerzo longitudinal"), "NO CUMPLE")

    def test_separacion_lw_5_cuando_el_cortante_exige_refuerzo(self):
        # Muro de 2.0 x 0.25 m y 3 m: lw/5 = 0.40 m, lw/3 = 0.667 m. hw/lw = 1.5, lw/bw = 8.
        corto = con(BAJO, muro__lw=2.0, muro__hw=3.0, muro__hwcs=3.0, muro__hn=3.0, refuerzo__s_t=0.42,
                    refuerzo__rho_t=0.0025, seccion_critica__Pu=300.0, seccion_critica__Pu_min=100.0,
                    cortante__VuEh=400.0, seccion_critica__Mu=300.0, seccion_critica__Vu=400.0)
        # Umbral ACI: 0.5 x 0.75 x 0.25 x raiz(28) x 5e5 = 248.04 kN; omega_v = 1.25: Ve = 500 > 248.04.
        c = fila(vm.verificar(corto), "Separacion del refuerzo transversal")
        self.assertAlmostEqual(c["capacidad"], 0.40, places=9)
        self.assertEqual(c["estado"], "NO CUMPLE")
        self.assertEqual(estado(con(corto, refuerzo__s_t=0.40), "Separacion del refuerzo transversal"), "CUMPLE")
        # Ve = 125 kN: entre 16.67 (Codigo) y 248.04 (ACI): no se elige.
        medio = con(corto, cortante__VuEh=100.0, seccion_critica__Vu=100.0, seccion_critica__Mu=100.0)
        self.assertEqual(estado(medio, "Separacion del refuerzo transversal"), "INCOMPLETO")
        # Ve = 12.5 kN: bajo los dos umbrales, solo 450 mm y 3 bw.
        bajo = con(corto, cortante__VuEh=10.0, seccion_critica__Vu=10.0, seccion_critica__Mu=10.0)
        self.assertEqual(estado(bajo, "Separacion del refuerzo transversal"), "CUMPLE")

    def test_dos_capas_por_cortante(self):
        # Muro bajo de 0.25 m: 0.17 x raiz(28) x 2.0e6 = 1799.11 kN.
        una = con(BAJO, refuerzo__capas=1, refuerzo__s_l=0.15, refuerzo__s_t=0.15)
        self.assertEqual(estado(con(una, cortante__VuEh=1799.0), "Capas de refuerzo"), "CUMPLE")
        self.assertEqual(estado(con(una, cortante__VuEh=1800.0), "Capas de refuerzo"), "NO CUMPLE")

    def test_dos_capas_por_esbeltez_y_por_espesor(self):
        una = con(BAJO, refuerzo__capas=1, refuerzo__s_l=0.15, refuerzo__s_t=0.15)
        # hw/lw del muro entero: 2.0 exige dos capas; 1.99 no (18.10.2.2, p. 347). lw = 8 m.
        self.assertEqual(estado(con(una, muro__hw=16.0, muro__hwcs=16.0, muro__hn=16.0, cortante__VuEh=300.0),
                                "Capas de refuerzo"), "NO CUMPLE")
        self.assertEqual(estado(con(una, muro__hw=15.9, muro__hwcs=15.9, muro__hn=15.9, cortante__VuEh=300.0),
                                "Capas de refuerzo"), "CUMPLE")
        # Espesor: 0.25 m no exige; 0.26 m si (11.7.2.3, p. 185; CDCRD T5 5.11.14.2.3, p. 423).
        self.assertEqual(estado(una, "Capas de refuerzo"), "CUMPLE")
        self.assertEqual(estado(con(una, muro__bw=0.26), "Capas de refuerzo"), "NO CUMPLE")

    def test_sin_cortante_una_capa_no_se_aprueba(self):
        una = con(BAJO, refuerzo__capas=1, refuerzo__s_l=0.15, refuerzo__s_t=0.15, cortante__VuEh=None)
        self.assertEqual(estado(una, "Capas de refuerzo"), "INCOMPLETO")

    def test_refuerzo_en_los_extremos(self):
        # 0.5 x raiz(28)/420 = 0.0062994.
        self.assertEqual(estado(con(refuerzo__rho_extremo=0.0063), "Refuerzo longitudinal en los extremos"), "CUMPLE")
        self.assertEqual(estado(con(refuerzo__rho_extremo=0.00629), "Refuerzo longitudinal en los extremos"), "NO CUMPLE")
        self.assertEqual(estado(con(refuerzo__rho_extremo=None), "Refuerzo longitudinal en los extremos"), "INCOMPLETO")
        self.assertEqual(filas(vm.verificar(BAJO), "Refuerzo longitudinal en los extremos"), [])
        self.assertEqual(filas(vm.verificar(con(alcance__seccion_critica_unica=False)), "Refuerzo longitudinal en los extremos"), [])

    def test_resistencia_minima_del_concreto(self):
        # CDCRD T5 5.3.6, Tabla 1, p. 312.
        self.assertEqual(estado(con(materiales__fc=21.0), "Resistencia minima del concreto"), "CUMPLE")
        self.assertEqual(estado(con(materiales__fc=20.9), "Resistencia minima del concreto"), "NO CUMPLE")
        self.assertEqual(estado(con(materiales__fy=690.0, materiales__fc=34.0), "Resistencia minima del concreto"), "NO CUMPLE")
        self.assertEqual(estado(con(materiales__fy=690.0, materiales__fc=35.0), "Resistencia minima del concreto"), "CUMPLE")

    def test_datos_ausentes_quedan_incompletos(self):
        for clave, nombre in (("s_l", "Separacion del refuerzo longitudinal"), ("s_t", "Separacion del refuerzo transversal"),
                              ("capas", "Capas de refuerzo")):
            r = vm.verificar(con(**{"refuerzo__" + clave: None}))
            self.assertEqual(fila(r, nombre)["estado"], "INCOMPLETO", clave)
            self.assertNotEqual(r["veredicto"], "CUMPLE", clave)
        # La cuantia ausente se calcula con la barra, la separacion, las capas y el espesor; sin barra, no hay cuantia.
        for clave, nombre in (("rho_l", "Cuantia longitudinal distribuida"), ("rho_t", "Cuantia transversal distribuida")):
            c = fila(vm.verificar(con(**{"refuerzo__" + clave: None})), nombre)
            self.assertAlmostEqual(c["capacidad"], 2 * 126.677 / (300.0 * 250.0), places=6)
            self.assertIn("calculada", c["origen"])
            r = vm.verificar(con(**{"refuerzo__" + clave: None, "refuerzo__db": None}))
            self.assertEqual(fila(r, nombre)["estado"], "INCOMPLETO", clave)


if __name__ == "__main__":
    unittest.main()
