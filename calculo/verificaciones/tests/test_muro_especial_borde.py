# -*- coding: utf-8 -*-
"""Elementos de borde del muro especial: ACI 318-25 (SI) 18.10.6, cada limite a sus dos lados."""
import math
import unittest

from base_muro import BASE, BAJO, con, estado, fila, filas, vm

mc = vm.calculo
ESTRIBOS = "Borde sin elemento especial: estribos"
# Muro del ejemplo con cuantia de borde alta y sin elemento especial (c pequeno).
SIN = con(seccion_critica__Pu=3000.0,
          borde={"metodo": "desplazamiento", "delta_u": 0.30, "c": 0.60, "fuente_c": "dato",
                 "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.010, "s_borde": 0.11,
                                  "db_long": 0.01905, "hx": 0.30, "zona_critica": True,
                                  "longitud_estribada": 0.35}})


LIGERO = con(seccion_critica__Pu=3000.0)


def requiere(entrada):
    return vm.verificar(entrada)["borde"]["requiere_elemento_especial"]


class NecesidadPorDesplazamiento(unittest.TestCase):
    def test_a_los_dos_lados_de_la_ecuacion(self):
        # 1.5 x 0.30/30 = 0.015 = lw/(600 c) con c = 6/(600 x 0.015) = 0.6667 m.
        # Pu = 3000 kN para que c concuerde: el hormigon solo pide 0.494 m.
        self.assertIs(requiere(con(LIGERO, borde__c=0.67)), True)
        self.assertIs(requiere(con(LIGERO, borde__c=0.66)), False)

    def test_en_la_igualdad_hace_falta(self):
        # c = 0.8 m y delta_u = 0.25 m: 1.5 x 0.25/30 = 0.0125 = 6/(600 x 0.8).
        self.assertIs(requiere(con(LIGERO, borde__c=0.8, borde__delta_u=0.25)), True)

    def test_la_deriva_no_baja_de_0005(self):
        # delta_u = 0.03 m: 0.001 -> 0.005; 1.5 x 0.005 = 0.0075 = lw/(600 c) con c = 1.3333 m.
        r = vm.verificar(con(borde__delta_u=0.03, borde__c=1.34))
        self.assertAlmostEqual(r["borde"]["demanda"], 0.0075, places=9)
        self.assertIs(r["borde"]["requiere_elemento_especial"], True)
        self.assertIs(requiere(con(borde__delta_u=0.03, borde__c=1.33)), False)
        self.assertEqual(mc.deriva_de_diseno(0.1501, 30.0), 0.1501 / 30.0)

    def test_sin_c_no_se_supone(self):
        r = vm.verificar(con(borde__c=None))
        self.assertEqual(fila(r, "Necesidad de elemento de borde")["estado"], "INCOMPLETO")
        self.assertIsNone(r["borde"]["requiere_elemento_especial"])
        self.assertIsNone(r["borde"]["c_m"])
        self.assertEqual(r["veredicto"], "INCOMPLETO")

    def test_sin_delta_u_o_sin_metodo(self):
        self.assertEqual(estado(con(borde__delta_u=None), "Necesidad de elemento de borde"), "INCOMPLETO")
        self.assertEqual(estado(con(borde__metodo=None), "Necesidad de elemento de borde"), "INCOMPLETO")

    def test_solo_vale_en_muros_esbeltos_continuos_y_de_una_seccion_critica(self):
        # hwcs/lw = 11.9/6 < 2: 18.10.6.2 no aplica. Con 12/6 = 2, si.
        bajo = con(muro__hw=11.9, muro__hwcs=11.9, muro__hn=11.9)
        c = fila(vm.verificar(bajo), "Necesidad de elemento de borde")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("18.10.6.3", c["motivo"])
        self.assertIsNotNone(requiere(con(muro__hw=12.0, muro__hwcs=12.0, muro__hn=12.0)))
        for clave in ("continuo_base_a_tope", "seccion_critica_unica"):
            for valor in (False, None):
                e = con(**{"alcance__" + clave: valor})
                self.assertEqual(estado(e, "Necesidad de elemento de borde"), "INCOMPLETO", (clave, valor))


class NecesidadPorEsfuerzo(unittest.TestCase):
    def test_a_los_dos_lados_de_02_fc(self):
        # Muro bajo: sigma = Pu/2.0e6 + 6 Mu/(250 x 8000^2). Con Pu = 1500 kN y Mu = 12933.33 kN m: 0.75 + 4.85 = 5.60.
        self.assertIs(requiere(con(BAJO, seccion_critica__Mu=12930.0)), False)
        self.assertIs(requiere(con(BAJO, seccion_critica__Mu=12940.0)), True)

    def test_en_la_igualdad_no_hace_falta(self):
        # "Supera" 0.2 f'c: Pu = 3200 kN y Mu = 10666.67 kN m dan 1.6 + 4.0 = 5.6 justos.
        r = vm.verificar(con(BAJO, seccion_critica__Pu=3200.0, seccion_critica__Mu=32000.0 / 3.0))
        self.assertAlmostEqual(r["borde"]["demanda"], 5.6, places=6)
        self.assertIs(r["borde"]["requiere_elemento_especial"], False)

    def test_sin_fuerzas_no_se_decide(self):
        for clave in ("Pu", "Mu"):
            e = con(BAJO, **{"seccion_critica__" + clave: None})
            self.assertEqual(estado(e, "Necesidad de elemento de borde"), "INCOMPLETO", clave)

    def test_si_hace_falta_y_no_se_declara_el_elemento(self):
        r = vm.verificar(con(BAJO, seccion_critica__Mu=14000.0))
        self.assertEqual(fila(r, "Borde: elemento especial")["estado"], "INCOMPLETO")
        self.assertEqual(r["veredicto"], "INCOMPLETO")

    def test_por_esfuerzo_no_se_pide_la_deriva(self):
        r = vm.verificar(con(borde__metodo="esfuerzo"))
        self.assertEqual(filas(r, "Borde: ancho o capacidad de deriva") + filas(r, "Borde: altura confinada"), [])
        self.assertEqual(fila(r, "Borde: longitud del elemento")["estado"], "CUMPLE")
        self.assertTrue(any("0.15" in n for n in r["no_comprueba"]))


class AnchoOCapacidadDeDeriva(unittest.TestCase):
    NOMBRE = "Borde: ancho o capacidad de deriva"

    def test_por_ancho_a_los_dos_lados(self):
        # c = 0.60 m: raiz(0.60 x 6/40) = 0.30 m = b. Con delta_u = 0.35 m hace falta elemento (0.0175 >= 0.016667).
        ancho = con(LIGERO, borde__c=0.60, borde__delta_u=0.35)
        c = fila(vm.verificar(ancho), self.NOMBRE)
        self.assertEqual((c["estado"], c["via"]), ("CUMPLE", "(ii)"))
        self.assertEqual(fila(vm.verificar(con(ancho, borde__c=0.61)), self.NOMBRE)["via"], "(iii)")

    def test_capacidad_de_deriva_a_los_dos_lados(self):
        # Ejemplo: delta_c/hwcs = 0.019649. Con delta_u = 0.39 m: 1.5 x 0.013 = 0.0195 cumple; con 0.40 m: 0.0200 no.
        self.assertEqual(estado(con(borde__delta_u=0.39), self.NOMBRE), "CUMPLE")
        self.assertEqual(estado(con(borde__delta_u=0.40), self.NOMBRE), "NO CUMPLE")

    def test_piso_de_0015(self):
        # lw c/b^2 grande: la ecuacion da menos de 0.015 y se toma 0.015.
        self.assertEqual(mc.capacidad_deriva(6000.0, 300.0, 3000.0, 2.0e6, 28.0, 1.8e6), 0.015)
        self.assertGreater(mc.capacidad_deriva(6000.0, 300.0, 1200.0, 2.0e6, 28.0, 1.8e6), 0.015)

    def test_la_ecuacion_es_un_producto_y_no_una_resta(self):
        # R18.10.6.2 (p. 356): con Ve/(0.66 raiz(f'c) Acv) = 1 y delta_u/hwcs = 0.015 sale b = raiz(c lw/40).
        # 1.5 x 0.015 = (4 - x/50 - 1)/100 -> x = lw c/b^2 = 37.5, que el comentario redondea a 40.
        acv, b = 1.8e6, 300.0
        ve = 0.66 * math.sqrt(28.0) * acv
        c = 37.5 * b * b / 6000.0
        self.assertAlmostEqual(mc.capacidad_deriva(6000.0, b, c, ve, 28.0, acv), 0.0225, places=12)

    def test_sin_cortante_no_se_evalua_la_via_iii(self):
        self.assertEqual(estado(con(cortante__VuEh=None), self.NOMBRE), "INCOMPLETO")


class ElementoEspecial(unittest.TestCase):
    def test_longitud(self):
        # c = 1.20: mayor de 0.60 y 0.60. c = 2.0: mayor de 1.40 y 1.00.
        self.assertEqual((mc.longitud_borde_minima(1200.0, 6000.0), mc.longitud_borde_minima(2000.0, 6000.0),
                          mc.longitud_borde_minima(600.0, 6000.0)), (600.0, 1400.0, 300.0))
        self.assertEqual(estado(con(borde__elemento__l_be=0.61, borde__elemento__bc1=0.57), "Borde: longitud"), "CUMPLE")
        self.assertEqual(estado(con(borde__elemento__l_be=0.59, borde__elemento__bc1=0.55), "Borde: longitud"), "NO CUMPLE")

    def test_ancho_por_altura_libre(self):
        # hu/16 = b = 0.30 con hu = 4.80 m.
        self.assertEqual(estado(con(muro__hu=4.80), "Borde: ancho por altura libre"), "CUMPLE")
        self.assertEqual(estado(con(muro__hu=4.81), "Borde: ancho por altura libre"), "NO CUMPLE")
        self.assertEqual(estado(con(muro__hu=None), "Borde: ancho por altura libre"), "INCOMPLETO")

    def test_ancho_de_300_mm_desde_c_lw_de_tres_octavos(self):
        # c = 2.25 m = 3/8 de 6 m. Con b = 0.30 cumple; con muro y borde de 0.29, no.
        nombre = "Borde: ancho minimo de 300 mm"
        profundo = con(borde__c=2.25, borde__elemento__l_be=1.70, borde__elemento__bc1=1.66)
        self.assertEqual(estado(profundo, nombre), "CUMPLE")
        self.assertEqual(filas(vm.verificar(con(profundo, borde__c=2.24)), nombre), [])
        delgado = con(profundo, muro__bw=0.29, borde__elemento__b=0.29, borde__elemento__bc2=0.21)
        self.assertEqual(estado(delgado, nombre), "NO CUMPLE")
        # Sin una sola seccion critica, 18.10.6.4(c) no aplica.
        self.assertEqual(filas(vm.verificar(con(profundo, borde__metodo="esfuerzo", alcance__seccion_critica_unica=False)), nombre), [])

    def test_separacion_del_refuerzo_transversal(self):
        nombre = "Borde: separacion del refuerzo transversal"
        self.assertEqual(estado(con(borde__elemento__s=0.101), nombre), "NO CUMPLE")      # b/3 = 100 mm
        # Barra de 12.7 mm: 6 db = 76.2 mm gobierna.
        fina = con(borde__elemento__db_long=0.0127, borde__elemento__s=0.076)
        self.assertAlmostEqual(fila(vm.verificar(fina), nombre)["capacidad"], 0.0762, places=9)
        self.assertEqual(estado(con(fina, borde__elemento__s=0.077), nombre), "NO CUMPLE")

    def test_so_y_grados(self):
        # Ec. 18.7.5.3, p. 338: entre 100 y 150 mm.
        self.assertEqual([mc.separacion_so(x) for x in (100.0, 200.0, 350.0, 500.0)], [150.0, 150.0, 100.0, 100.0])
        self.assertAlmostEqual(mc.separacion_so(275.0), 125.0, places=9)
        # Elemento ancho (dimension menor 600): manda la barra. Grado 420: 6 db; 550: 5 db; 690: 4 db (Tabla 18.10.6.5(b)).
        f = lambda fy: mc.separacion_maxima_borde_especial(600.0, 19.05, fy, 200.0)
        self.assertAlmostEqual(f(420.0), 114.3, places=9)
        self.assertAlmostEqual(f(550.0), 95.25, places=9)
        self.assertAlmostEqual(f(690.0), 76.2, places=9)
        self.assertEqual((mc.grado(420.0), mc.grado(420.5), mc.grado(550.0), mc.grado(551.0), mc.grado(411.9)),
                         (420, 550, 550, 690, 420))

    def test_barras_soportadas(self):
        nombre = "Borde: separacion entre barras soportadas"
        self.assertEqual(estado(con(borde__elemento__hx=0.201), nombre), "NO CUMPLE")      # 2b/3 = 200 mm
        self.assertEqual((mc.hx_maximo_borde_especial(300.0), mc.hx_maximo_borde_especial(600.0)), (200.0, 350.0))

    def test_confinamiento_a_los_dos_lados(self):
        # Requeridos: 552.73 y 199.34 mm2.
        nombre = "Borde: confinamiento, ramas que cruzan "
        self.assertEqual(estado(con(borde__elemento__Ash1_mm2=553.0), nombre + "bc1"), "CUMPLE")
        self.assertEqual(estado(con(borde__elemento__Ash1_mm2=552.0), nombre + "bc1"), "NO CUMPLE")
        self.assertEqual(estado(con(borde__elemento__Ash2_mm2=199.0), nombre + "bc2"), "NO CUMPLE")

    def test_confinamiento_expresion_b_gobierna_con_poco_recubrimiento(self):
        # Ag/Ach - 1 = 0.25: (a) 0.075 f'c/fyt < (b) 0.09 f'c/fyt. En 0.30 las dos coinciden.
        self.assertAlmostEqual(mc.confinamiento_requerido(125.0, 100.0, 28.0, 420.0), 0.09 * 28.0 / 420.0, places=12)
        self.assertAlmostEqual(mc.confinamiento_requerido(140.0, 100.0, 28.0, 420.0), 0.12 * 28.0 / 420.0, places=12)

    def test_nucleo_mayor_que_el_elemento(self):
        self.assertEqual([c["chequeo"] for c in vm.verificar(con(borde__elemento__bc2=0.31))["chequeos"]], ["Entrada"])

    def test_altura_confinada(self):
        # Mayor de lw = 6 m y Mu/(4 Vu). Con Mu = 42000: 7.0 m.
        self.assertEqual(estado(con(borde__elemento__extension_vertical=5.99), "Borde: altura confinada"), "NO CUMPLE")
        alto = con(seccion_critica__Mu=42000.0, borde__elemento__extension_vertical=7.0)
        self.assertAlmostEqual(fila(vm.verificar(alto), "Borde: altura confinada")["demanda"], 7.0, places=9)
        self.assertEqual(estado(con(alto, borde__elemento__extension_vertical=6.9), "Borde: altura confinada"), "NO CUMPLE")

    def test_datos_ausentes_del_elemento(self):
        for clave in ("l_be", "b", "s", "hx", "db_long", "bc1", "Ash1_mm2", "extension_vertical"):
            r = vm.verificar(con(**{"borde__elemento__" + clave: None}))
            self.assertEqual(r["veredicto"], "INCOMPLETO", clave)
        self.assertEqual(estado(con(borde__elemento=None), "Borde: elemento especial"), "INCOMPLETO")


class SinElementoEspecial(unittest.TestCase):
    def test_base_cumple(self):
        r = vm.verificar(SIN)
        self.assertIs(r["borde"]["requiere_elemento_especial"], False)
        self.assertEqual(r["veredicto"], "CUMPLE", [c for c in r["chequeos"] if c["estado"] != "CUMPLE"])

    def test_cuantia_de_borde_a_los_dos_lados_de_28_sobre_fy(self):
        # 2.8/420 = 0.0066667. Por debajo no se piden estribos aunque falten sus datos.
        poco = con(SIN, borde__sin_elemento={"ganchos_o_estribos_U": True, "rho_borde": 0.00666})
        self.assertEqual(estado(poco, ESTRIBOS), "CUMPLE")
        mucho = con(SIN, borde__sin_elemento={"ganchos_o_estribos_U": True, "rho_borde": 0.00667})
        self.assertEqual(estado(mucho, ESTRIBOS), "INCOMPLETO")
        self.assertEqual(estado(con(SIN, borde__sin_elemento__rho_borde=None), ESTRIBOS), "INCOMPLETO")

    def test_separacion_de_la_tabla(self):
        # Grado 420 en zona critica: menor de 6 x 19.05 = 114.3 y 150 mm. Fuera: menor de 8 db = 152.4 y 200.
        self.assertEqual(estado(con(SIN, borde__sin_elemento__s_borde=0.115), ESTRIBOS), "NO CUMPLE")
        fuera = con(SIN, borde__sin_elemento__zona_critica=False, borde__sin_elemento__s_borde=0.152)
        self.assertEqual(estado(fuera, ESTRIBOS), "CUMPLE")
        self.assertEqual(estado(con(fuera, borde__sin_elemento__s_borde=0.153), ESTRIBOS), "NO CUMPLE")
        valores = [mc.separacion_tabla_borde(fy, 32.0, zona) for fy in (420.0, 550.0, 690.0) for zona in (True, False)]
        self.assertEqual(valores, [150.0, 200.0, 150.0, 150.0, 128.0, 150.0])
        valores = [mc.separacion_tabla_borde(fy, 19.05, zona) for fy in (420.0, 550.0, 690.0) for zona in (True, False)]
        for obtenido, esperado in zip(valores, (114.3, 152.4, 95.25, 114.3, 76.2, 114.3)):
            self.assertAlmostEqual(obtenido, esperado, places=9)

    def test_zona_sin_declarar_no_se_supone_favorable(self):
        e = con(SIN, borde__sin_elemento__zona_critica=None, borde__sin_elemento__s_borde=0.13)
        self.assertEqual(estado(e, ESTRIBOS), "INCOMPLETO")
        self.assertEqual(estado(con(e, borde__sin_elemento__s_borde=0.11), ESTRIBOS), "CUMPLE")
        self.assertEqual(estado(con(e, borde__sin_elemento__s_borde=0.16), ESTRIBOS), "NO CUMPLE")

    def test_barras_soportadas_y_longitud(self):
        # 18.7.5.2(e): hx <= 350 mm. Longitud: mayor de c - 0.1 lw = 0 y c/2 = 0.30 m.
        self.assertEqual(estado(con(SIN, borde__sin_elemento__hx=0.35), "Borde sin elemento especial: barras"), "CUMPLE")
        self.assertEqual(estado(con(SIN, borde__sin_elemento__hx=0.36), "Borde sin elemento especial: barras"), "NO CUMPLE")
        self.assertEqual(estado(con(SIN, borde__sin_elemento__longitud_estribada=0.30), "Borde sin elemento especial: longitud"), "CUMPLE")
        self.assertEqual(estado(con(SIN, borde__sin_elemento__longitud_estribada=0.29), "Borde sin elemento especial: longitud"), "NO CUMPLE")

    def test_ganchos_segun_el_cortante(self):
        nombre = "Borde sin elemento especial: ganchos"
        # Muro bajo: 0.083 x raiz(28) x 2.0e6 = 878.39 kN. Por debajo no se exigen.
        sin_ganchos = con(BAJO, borde__sin_elemento__ganchos_o_estribos_U=False)
        self.assertEqual(estado(con(sin_ganchos, cortante__VuEh=878.0), nombre), "CUMPLE")
        self.assertEqual(estado(con(sin_ganchos, cortante__VuEh=879.0), nombre), "NO CUMPLE")
        self.assertEqual(estado(con(BAJO, borde__sin_elemento__ganchos_o_estribos_U=None), nombre), "INCOMPLETO")
        self.assertEqual(estado(con(sin_ganchos, cortante__VuEh=None), nombre), "NO CUMPLE")

    def test_sin_declarar_el_borde(self):
        e = con(BAJO, borde={"metodo": "esfuerzo"})
        self.assertEqual(estado(e, "Borde sin elemento especial"), "INCOMPLETO")
        self.assertEqual(vm.verificar(e)["veredicto"], "INCOMPLETO")


class EjeNeutroPorEquilibrio(unittest.TestCase):
    ARGS = dict(lw=6000.0, bw=300.0, fc=28.0, fy=420.0, rho_l=0.00344, as_extremo=3000.0, d_extremo=300.0)

    def test_sin_acero_es_el_bloque(self):
        # P = 0.85 f'c bw beta1 c -> c = 6000e3/(0.85 x 28 x 300 x 0.85) = 988.63 mm.
        c = mc.eje_neutro_por_equilibrio(6000e3, 6000.0, 300.0, 28.0, 420.0, 0.0, 0.0, 300.0)
        self.assertAlmostEqual(c, 6000e3 / (0.85 * 28.0 * 300.0 * 0.85), places=6)

    def test_contra_una_suma_de_fibras_independiente(self):
        c = mc.eje_neutro_por_equilibrio(6000e3, **self.ARGS)
        # Suma por fibras de 0.1 mm: hormigon 0.85 f'c hasta a = 0.85 c, acero elastoplastico y
        # descuento del hormigon desplazado dentro del bloque.
        a, n, total = 0.85 * c, 60000, 0.0
        dx = 6000.0 / n
        barras = [((i + 0.5) * dx, 0.00344 * 300.0 * dx) for i in range(n)] + [(300.0, 3000.0), (5700.0, 3000.0)]
        for x, area in barras:
            tension = max(-420.0, min(420.0, 200000.0 * 0.003 * (c - x) / c))
            total += area * (tension - (0.85 * 28.0 if x < a else 0.0))
        total += 0.85 * 28.0 * 300.0 * a
        self.assertAlmostEqual(total / 6000e3, 1.0, places=5)
        self.assertTrue(800.0 < c < 1400.0, c)

    def test_mas_axial_da_mas_c(self):
        self.assertGreater(mc.eje_neutro_por_equilibrio(9000e3, **self.ARGS), mc.eje_neutro_por_equilibrio(6000e3, **self.ARGS))

    def test_sin_solucion_dentro_de_la_seccion(self):
        self.assertIsNone(mc.eje_neutro_por_equilibrio(1e9, **self.ARGS))
        self.assertIsNone(mc.eje_neutro_por_equilibrio(-1e9, **self.ARGS))

    def test_beta_1(self):
        self.assertEqual([mc.beta_1(x) for x in (21.0, 28.0, 55.0, 70.0)], [0.85, 0.85, 0.65, 0.65])
        self.assertAlmostEqual(mc.beta_1(35.0), 0.80, places=12)

    def test_el_verificador_lo_usa_si_no_se_da_c(self):
        e = con(borde__c=None, borde__fuente_c=None,
                borde__armado_para_c={"As_extremo_mm2": 3000.0, "d_extremo": 0.30})
        r = vm.verificar(e)
        self.assertAlmostEqual(r["borde"]["c_m"], mc.eje_neutro_por_equilibrio(6000e3, **self.ARGS) / 1000.0, places=6)
        self.assertIn("equilibrio", r["borde"]["origen_c"])
        self.assertIsNotNone(r["borde"]["requiere_elemento_especial"])
        # Sin axial no hay equilibrio que plantear.
        self.assertIsNone(vm.verificar(con(e, seccion_critica__Pu=None))["borde"]["c_m"])
        # Un axial que la seccion no equilibra: sin c.
        self.assertIsNone(vm.verificar(con(e, seccion_critica__Pu=45000.0))["borde"]["c_m"])


if __name__ == "__main__":
    unittest.main()
