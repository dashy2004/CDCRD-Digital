# -*- coding: utf-8 -*-
"""Cortante asociado a Mn caso por caso (21.2.4.1), su contraste con el axial creciente y su independencia del eje."""
import unittest
from unittest import mock

from base_muro import BASE, DOBLE_T, ELE, ELE_115, XG_ELE, con, con_cortante, en_otro_eje, fila, vm
from test_muro_especial_flexion import A_MANO
import muro_especial_seccion as ms

RESISTENCIA = "Resistencia al cortante del segmento"
CLAVES = ("Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh")

# A_MANO con los momentos dados en x = 1.50 m (centroide en 2.00 m: e = +0.50 m) y dos combinaciones.
# C1: Pu = 2361.15 kN, el axial del punto resuelto a mano: Mn = 7242.460625 kN m en los dos sentidos.
#     En el centroide: M_g = 500 y M_E = 4000 kN m; P_E = 400 kN; V_g = 50 y V_E = 350 kN.
#     En el eje: Mu_Eh = 4000 - 400 x 0.5 = 3800; Mu = 4500 - 2361.15 x 0.5 = 3319.425.
# C2: el sismo al reves: P = 1961.15 - 400 = 1561.15; M = 500 - 4000 = -3500; V = 50 - 350 = -300.
#     En el eje: Mu_Eh = -4000 + 200 = -3800; Mu = -3500 - 1561.15 x 0.5 = -4280.575.
COMBINACIONES = [
    {"id": "C1", "Pu": 2361.15, "Mu": 3319.425, "Mu_Eh": 3800.0, "Pu_Eh": 400.0, "Vu": 400.0, "Vu_Eh": 350.0},
    {"id": "C2", "Pu": 1561.15, "Mu": -4280.575, "Mu_Eh": -3800.0, "Pu_Eh": -400.0, "Vu": -300.0, "Vu_Eh": -350.0}]
A_MANO_MN = con(A_MANO, cortante__VuEh=350.0, cortante__Vu_no_sismico=50.0,
                seccion_critica={"cota": 0.0, "Mu": 4280.575, "Vu": 400.0, "Pu": 2361.15, "Pu_min": 1561.15,
                                 "x_referencia_momentos": 1.5, "combinaciones": COMBINACIONES})


def cambiar(base, indice, **claves):
    e = con(base)
    e["seccion_critica"]["combinaciones"][indice].update(claves)
    return e


def espectrales(m_g=-1250.0):
    """ELE con las ocho combinaciones de un analisis espectral: P_E = 1500 kN y M_E = 29 500 kN m sin signo,
    combinados con todos los signos sobre dos axiales de gravedad (5500 y 4500 kN). El cortante sigue al momento."""
    lista = []
    for p_g in (5500.0, 4500.0):
        for sp in (1.0, -1.0):
            for sm in (1.0, -1.0):
                lista.append({"id": "Pg %g %sP %sM" % (p_g, "+" if sp > 0 else "-", "+" if sm > 0 else "-"),
                              "Pu": p_g + sp * 1500.0, "Mu": m_g + sm * 29500.0, "Mu_Eh": sm * 29500.0,
                              "Pu_Eh": sp * 1500.0, "Vu": sm * 1500.0, "Vu_Eh": sm * 1500.0})
    return con(ELE, seccion_critica__combinaciones=lista, seccion_critica__Mu=30750.0)


def sin_separacion(base):
    e = con(base)
    for comb in e["seccion_critica"]["combinaciones"]:
        for clave in CLAVES:
            comb.pop(clave, None)
    return e


class AMano(unittest.TestCase):
    def test_formula(self):
        # Mn = 10 000, M_g = 1000, M_E = 6000: lambda = 9000/6000 = 1.5. V = 50 + 1.5 x 800 = 1250.
        self.assertAlmostEqual(ms.lambda_axial_fijo(10000.0, 1000.0, 6000.0), 1.5, places=12)

    def test_caso_con_gravedad_axial_sismico_y_cortante_de_gravedad(self):
        # C1: lambda = (7242.460625 - 500)/4000 = 1.685615. V = 50 + 1.685615 x 350 = 639.965 kN.
        r = vm.verificar(A_MANO_MN)
        uno, dos = r["cortante"]["cortante_de_Mn_casos"]
        self.assertEqual((uno["M_g_centroide_kNm"], uno["M_E_centroide_kNm"], uno["V_g_kN"], uno["V_E_kN"]),
                         (500.0, 4000.0, 50.0, 350.0))
        self.assertAlmostEqual(uno["Mn_kNm"], 7242.461, places=2)
        self.assertAlmostEqual(uno["lambda"], (7242.460625 - 500.0) / 4000.0, places=5)
        self.assertAlmostEqual(uno["V_kN"], 50.0 + 350.0 * (7242.460625 - 500.0) / 4000.0, places=2)
        # C2, sentido 2: M_g = +500 va contra el sismo y lambda = (Mn2 + 500)/4000. El cortante de gravedad
        # se suma siempre, aunque aqui vaya contra el del sismo: V = 50 + lambda x 350.
        self.assertEqual((dos["sentido"], dos["M_g_centroide_kNm"], dos["M_E_centroide_kNm"]), (2, 500.0, -4000.0))
        self.assertAlmostEqual(dos["lambda"], (dos["Mn_kNm"] + 500.0) / 4000.0, places=5)
        self.assertAlmostEqual(dos["V_kN"], 50.0 + dos["lambda"] * 350.0, places=2)
        # Gobierna el mayor.
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], max(uno["V_kN"], dos["V_kN"]), places=3)
        self.assertEqual([uno["gobierna"], dos["gobierna"]], [uno["V_kN"] >= dos["V_kN"], dos["V_kN"] > uno["V_kN"]])
        self.assertIn("21.2.4.1", r["cortante"]["cortante_de_Mn_metodo"])
        self.assertIn("no es de norma", r["cortante"]["cortante_de_Mn_metodo"])

    def test_sin_gravedad_ni_axial_sismico_es_mn_v_sobre_m(self):
        # DOBLE_T: M_g = 0, P_E = 0, V_g = 0. V = Mn V/M = 24 331.367 x 1200/4000 = 7299.41 kN.
        r = vm.verificar(DOBLE_T)
        caso = r["cortante"]["cortante_de_Mn_casos"][0]
        self.assertAlmostEqual(caso["V_kN"], caso["Mn_kNm"] * 1200.0 / 4000.0, places=2)
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], 7299.41, places=1)
        # Vn = 6051 kN es menor: phi = 0.60 sin declarar nada.
        self.assertEqual((r["cortante"]["phi_exigente"], r["cortante"]["phi_favorable"]), (0.6, 0.6))

    def test_con_axial_sismico_nulo_el_contraste_es_el_mismo_numero(self):
        for caso in vm.verificar(DOBLE_T)["cortante"]["cortante_de_Mn_casos"]:
            self.assertEqual(caso["lambda_contraste"], caso["lambda"])
            self.assertEqual(caso["V_contraste_kN"], caso["V_kN"])
        # Tambien con gravedad en el momento y en el cortante.
        e = con(A_MANO_MN)
        for comb in e["seccion_critica"]["combinaciones"]:
            comb["Mu_Eh"] += comb["Pu_Eh"] * 0.5                       # el mismo M_E en el centroide
            comb["Pu_Eh"] = 0.0
        r = vm.verificar(e)["cortante"]
        for caso in r["cortante_de_Mn_casos"]:
            self.assertEqual(caso["lambda_contraste"], caso["lambda"])
        self.assertEqual(r["cortante_de_Mn_contraste_kN"], r["cortante_de_Mn_kN"])


class IndependenciaDelEje(unittest.TestCase):
    def test_tres_ejes_dan_el_mismo_cortante_el_mismo_phi_y_las_mismas_filas(self):
        ejes = {x: vm.verificar(en_otro_eje(ELE, x)) for x in (XG_ELE, 3.0, 0.0)}   # centroide, lw/2 y extremo 1
        base = ejes[XG_ELE]
        self.assertAlmostEqual(base["cortante"]["cortante_de_Mn_kN"], 2500.683, places=2)
        self.assertAlmostEqual(base["cortante"]["cortante_de_Mn_contraste_kN"], 2611.015, places=1)
        for x, r in ejes.items():
            self.assertEqual(r["veredicto"], "CUMPLE", x)
            for clave in ("cortante_de_Mn_kN", "cortante_de_Mn_contraste_kN"):
                self.assertAlmostEqual(r["cortante"][clave], base["cortante"][clave], places=2, msg=(x, clave))
            self.assertEqual((r["cortante"]["phi_exigente"], r["cortante"]["phi_favorable"]), (0.75, 0.75), x)
            for caso, otro in zip(r["cortante"]["cortante_de_Mn_casos"], base["cortante"]["cortante_de_Mn_casos"]):
                for clave in ("M_g_centroide_kNm", "M_E_centroide_kNm", "lambda", "V_kN", "lambda_contraste"):
                    self.assertAlmostEqual(caso[clave], otro[clave], places=4, msg=(x, clave))
            self.assertEqual([c["chequeo"] for c in r["chequeos"]], [c["chequeo"] for c in base["chequeos"]], x)
            for fila_x, fila_0 in zip(r["chequeos"], base["chequeos"]):
                self.assertEqual(fila_x["estado"], fila_0["estado"], (x, fila_x["chequeo"]))
                for clave in ("demanda", "capacidad", "ratio"):
                    if isinstance(fila_0[clave], float):
                        self.assertAlmostEqual(fila_x[clave], fila_0[clave], places=5, msg=(x, fila_x["chequeo"]))
        # Lo declarado si cambia: en el extremo 1, Mu = 28000 - 7000 x 2.161765 = 12 867.6 kN m.
        self.assertAlmostEqual(ejes[0.0]["seccion"]["demandas"][0]["Mu_declarado_kNm"], 28000.0 - 7000.0 * XG_ELE, places=2)

    def test_sin_eje_declarado_vale_el_centroide(self):
        a, b = vm.verificar(ELE)["cortante"], vm.verificar(en_otro_eje(ELE, XG_ELE))["cortante"]
        self.assertAlmostEqual(a["cortante_de_Mn_kN"], b["cortante_de_Mn_kN"], places=2)


class Contraste(unittest.TestCase):
    def test_la_raiz_es_el_primer_cruce_desde_la_combinacion(self):
        # Rectangular de test_muro_especial_seccion. Desde P = 2361.15 kN (c = 500 mm) el axial crece con el sismo.
        piezas, barras = ms.piezas(4000.0, 250.0, 0.0), ((200.0, 2000.0), (3800.0, 2000.0))
        args = (piezas, barras, 28.0, 420.0, 4000.0, 3800.0, 500.0)
        p_g, p_e, m_g, m_e = 1961.15e3, 400e3, 500e6, 4000e6
        lam = ms.lambda_axial_creciente(*args, p_g, p_e, m_g, m_e)
        sec = ms.seccion(piezas, barras, 28.0, 420.0, 4000.0, 3800.0)
        # El punto toca la curva nominal...
        self.assertAlmostEqual(ms.nominal(p_g + lam * p_e, sec)["Mn"], m_g + lam * m_e, delta=1e-6 * m_e)
        # ...y entre lambda = 1 y la raiz la recta va por dentro: es el primer cruce.
        for i in range(200):
            l = 1.0 + (lam - 1.0) * i / 200.0
            self.assertGreater(ms.nominal(p_g + l * p_e, sec)["Mn"], m_g + l * m_e)
        self.assertGreater(lam, 1.0)
        # Con mas axial la seccion resiste mas: lambda sale mayor que con el axial fijo.
        self.assertGreater(lam, ms.lambda_axial_fijo(7242.460625e6, m_g, m_e))
        # Con el sismo descargando el muro, la curva se recorre hacia c menores y tambien hay cruce.
        baja = ms.lambda_axial_creciente(*args, 2761.15e3, -400e3, m_g, m_e)
        self.assertAlmostEqual(ms.nominal(2761.15e3 - baja * 400e3, sec)["Mn"], m_g + baja * m_e, delta=1e-6 * m_e)
        self.assertLess(baja, ms.lambda_axial_fijo(7242.460625e6, m_g, m_e))

    def test_sin_cruce_no_hay_raiz(self):
        piezas, barras = ms.piezas(4000.0, 250.0, 0.0), ((200.0, 2000.0), (3800.0, 2000.0))
        args = (piezas, barras, 28.0, 420.0, 4000.0, 3800.0, 500.0)
        # La combinacion ya esta fuera de la curva: M = 8000 > Mn = 7242 kN m.
        self.assertIsNone(ms.lambda_axial_creciente(*args, 1961.15e3, 400e3, 4000e6, 4000e6))

    def test_a_lados_distintos_de_vn_se_toma_060_y_se_avisa(self):
        # ELE: principal 2500.7 kN y contraste 2611.0 kN, los dos bajo Vn = 4811 kN: phi del principal, sin aviso.
        r = vm.verificar(ELE)
        self.assertEqual(r["cortante"]["phi_exigente"], 0.75)
        self.assertFalse(any("contraste" in a for a in r["avisos"]))
        # Con 1.9 veces mas cortante: principal 4751.3 kN < Vn = 4811.5 kN < contraste 4960.9 kN.
        r = vm.verificar(con_cortante(ELE, 1.9))
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], 1.9 * 2500.683, places=1)
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_contraste_kN"], 1.9 * 2611.015, places=1)
        self.assertLess(r["cortante"]["cortante_de_Mn_kN"], r["cortante"]["Vn_kN"])
        self.assertGreater(r["cortante"]["cortante_de_Mn_contraste_kN"], r["cortante"]["Vn_kN"])
        self.assertEqual(r["cortante"]["phi_exigente"], 0.6)
        aviso = [a for a in r["avisos"] if "lados distintos" in a]
        self.assertEqual(len(aviso), 1)
        self.assertIn("4751.3", aviso[0])
        self.assertIn("4960.9", aviso[0])

    def test_sin_raiz_no_se_aprueba_con_075(self):
        # Una curva cerrada siempre se cruza si la combinacion esta dentro: no hay seccion real que lo produzca,
        # y la rama se prueba sustituyendo la funcion.
        with mock.patch.object(ms, "lambda_axial_creciente", return_value=None):
            r = vm.verificar(ELE)
        self.assertIsNone(r["cortante"]["cortante_de_Mn_contraste_kN"])
        self.assertIsNone(r["cortante"]["cortante_de_Mn_casos"][0]["V_contraste_kN"])
        self.assertEqual(r["cortante"]["phi_exigente"], 0.6)
        self.assertTrue(any("no encuentra cruce" in a for a in r["avisos"]))
        # Con mas cortante, 0.60 Vn = 2887 kN ya no alcanza y no hay CUMPLE.
        fuerte = con_cortante(ELE, 16.0 / 15.0)
        self.assertEqual(fila(vm.verificar(fuerte), RESISTENCIA)["estado"], "CUMPLE")
        with mock.patch.object(ms, "lambda_axial_creciente", return_value=None):
            self.assertNotEqual(fila(vm.verificar(fuerte), RESISTENCIA)["estado"], "CUMPLE")


class SinSeparacion(unittest.TestCase):
    def test_no_se_calcula_y_phi_queda_sin_conocer(self):
        for entrada in (sin_separacion(ELE), con(ELE, seccion_critica__combinaciones=None), A_MANO, BASE):
            c = vm.verificar(entrada)["cortante"]
            self.assertIsNone(c["cortante_de_Mn_kN"])
            self.assertEqual(c["cortante_de_Mn_casos"], [])
        c = vm.verificar(sin_separacion(ELE))["cortante"]
        self.assertEqual((c["phi_exigente"], c["phi_favorable"]), (0.6, 0.75))
        # Ni en una seccion simetrica vuelve Mn Vu/Mu.
        c = vm.verificar(sin_separacion(DOBLE_T))["cortante"]
        self.assertEqual((c["cortante_de_Mn_kN"], c["phi_exigente"]), (None, 0.6))

    def test_las_cuatro_claves_van_juntas(self):
        for clave in CLAVES:
            e = con(ELE)
            del e["seccion_critica"]["combinaciones"][0][clave]
            r = vm.verificar(e)
            self.assertEqual(r["chequeos"][0]["chequeo"], "Entrada", clave)
            self.assertIn("juntos", r["chequeos"][0]["motivo"])

    def test_en_todas_las_combinaciones_o_en_ninguna(self):
        e = con(ELE)
        for clave in CLAVES:
            del e["seccion_critica"]["combinaciones"][1][clave]
        c = fila(vm.verificar(e), RESISTENCIA)
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("en todas o en ninguna", c["motivo"])


class CombinacionesNormales(unittest.TestCase):
    """Entradas correctas que no deben quedar INCOMPLETO por una cordura."""

    def test_ocho_espectrales_con_signos_sueltos(self):
        r = vm.verificar(espectrales())
        self.assertEqual(r["veredicto"], "CUMPLE", [c for c in r["chequeos"] if c["estado"] != "CUMPLE"])
        c = r["cortante"]
        self.assertEqual(len(c["cortante_de_Mn_casos"]), 8)
        for caso in c["cortante_de_Mn_casos"]:
            # M_g = -1250 y V_g = 0: lambda = (Mn -+ 1250... )/29 500 con el Mn de su sentido y de su axial.
            signo = 1.0 if caso["sentido"] == 1 else -1.0
            self.assertAlmostEqual(caso["lambda"], (caso["Mn_kNm"] - signo * -1250.0) / 29500.0, places=4)
            self.assertAlmostEqual(caso["V_kN"], caso["lambda"] * 1500.0, places=2)
            self.assertIsNotNone(caso["V_contraste_kN"])
        self.assertAlmostEqual(c["cortante_de_Mn_kN"], max(x["V_kN"] for x in c["cortante_de_Mn_casos"]), places=3)
        # Los dos metodos quedan bajo Vn = 4811 kN: phi = 0.75.
        self.assertLess(max(c["cortante_de_Mn_kN"], c["cortante_de_Mn_contraste_kN"]), c["Vn_kN"])
        self.assertEqual((c["phi_exigente"], c["phi_favorable"]), (0.75, 0.75))
        # El axial sismico sube o baja con independencia del sentido del momento.
        self.assertEqual({(x["Pu_Eh_kN"] > 0, x["sentido"]) for x in c["cortante_de_Mn_casos"]},
                         {(True, 1), (True, 2), (False, 1), (False, 2)})

    def test_los_tres_ejes_con_signos_sueltos(self):
        ejes = [vm.verificar(en_otro_eje(espectrales(), x))["cortante"] for x in (XG_ELE, 3.0, 0.0)]
        for otro in ejes[1:]:
            for clave in ("cortante_de_Mn_kN", "cortante_de_Mn_contraste_kN", "phi_exigente"):
                self.assertAlmostEqual(otro[clave], ejes[0][clave], places=2, msg=clave)
            for caso, base in zip(otro["cortante_de_Mn_casos"], ejes[0]["cortante_de_Mn_casos"]):
                self.assertAlmostEqual(caso["V_kN"], base["V_kN"], places=2)
                self.assertAlmostEqual(caso["V_contraste_kN"], base["V_contraste_kN"], places=2)

    def test_una_combinacion_con_poco_sismo_en_la_direccion_del_muro(self):
        # La fila del 30 %: Mu = 3000, con 9000 de sismo y -6000 de gravedad. Se calcula como las demas:
        # lambda = (Mn + 6000)/9000 y V = 450 lambda.
        e = con(ELE)
        e["seccion_critica"]["combinaciones"].append(
            {"id": "30 %", "Pu": 5000.0, "Mu": 3000.0, "Mu_Eh": 9000.0, "Pu_Eh": 450.0, "Vu": 450.0, "Vu_Eh": 450.0})
        r = vm.verificar(e)
        self.assertEqual(r["veredicto"], "CUMPLE", [c for c in r["chequeos"] if c["estado"] != "CUMPLE"])
        caso = r["cortante"]["cortante_de_Mn_casos"][2]
        self.assertAlmostEqual(caso["lambda"], (caso["Mn_kNm"] + 6000.0) / 9000.0, places=4)
        self.assertAlmostEqual(caso["V_kN"], 450.0 * caso["lambda"], places=2)
        self.assertEqual(r["cortante"]["phi_exigente"], 0.75)
        self.assertFalse(any("no se puede establecer" in a for a in r["avisos"]))

    def test_gravedad_que_domina_el_cortante(self):
        # V_g = 900 kN y V_E = 600 kN: V = |900 + lambda 600| en un sentido y |900 - lambda 600| en el otro.
        e = con(ELE, cortante__VuEh=600.0, cortante__Vu_no_sismico=900.0)
        uno, dos = e["seccion_critica"]["combinaciones"]
        uno.update(Vu=1500.0, Vu_Eh=600.0)
        dos.update(Vu=300.0, Vu_Eh=-600.0)
        r = vm.verificar(e)
        a, b = r["cortante"]["cortante_de_Mn_casos"]
        self.assertAlmostEqual(a["V_kN"], 900.0 + a["lambda"] * 600.0, places=2)
        self.assertAlmostEqual(b["V_kN"], 900.0 + b["lambda"] * 600.0, places=2)      # la gravedad nunca resta
        self.assertAlmostEqual(b["V_contraste_kN"], 900.0 + b["lambda_contraste"] * 600.0, places=2)
        self.assertNotEqual(fila(r, RESISTENCIA)["estado"], "INCOMPLETO")


class MuroQueSoloCumpleCon075(unittest.TestCase):
    """ELE_115: cualquier dato que baje el cortante asociado a Mn sin motivo lo aprobaria en falso."""

    def test_base(self):
        r = vm.verificar(ELE_115)
        self.assertEqual(r["veredicto"], "CUMPLE")
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], 1.15 * 2500.683, places=1)     # 2875.8 kN
        sin = vm.verificar(sin_separacion(ELE_115))
        self.assertEqual(fila(sin, RESISTENCIA)["estado"], "INCOMPLETO")

    def test_vu_mal_declarado_no_baja_el_cortante(self):
        # Antes, con Vu = 0, la mitad o de signo contrario, V_g restaba y V bajaba de 2876 a 2139 kN.
        base = vm.verificar(ELE_115)["cortante"]["cortante_de_Mn_kN"]
        for vu in (0.0, 862.5, -1725.0):
            c = vm.verificar(cambiar(ELE_115, 0, Vu=vu))["cortante"]
            self.assertGreaterEqual(c["cortante_de_Mn_kN"], base, vu)
            caso = c["cortante_de_Mn_casos"][0]
            self.assertAlmostEqual(caso["V_kN"], abs(caso["V_g_kN"]) + caso["lambda"] * 1725.0, places=2)
            self.assertAlmostEqual(caso["V_contraste_kN"], abs(caso["V_g_kN"]) + caso["lambda_contraste"] * 1725.0, places=2)

    def test_vu_eh_nulo_con_momento_sismico_es_una_contradiccion(self):
        r = vm.verificar(cambiar(ELE_115, 0, Vu_Eh=0.0))
        c = fila(r, RESISTENCIA)
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("Vu_Eh", c["motivo"])
        self.assertIsNone(r["cortante"]["cortante_de_Mn_kN"])

    def test_cada_sentido_trae_su_cortante_sismico(self):
        # Ocho espectrales: si todos los casos de un sentido traen la mitad del cortante sismico, no concuerda.
        e = con_cortante(espectrales(), 1.15)
        self.assertEqual(vm.verificar(e)["veredicto"], "CUMPLE")
        for comb in e["seccion_critica"]["combinaciones"]:
            if comb["Mu_Eh"] < 0:
                comb["Vu_Eh"], comb["Vu"] = comb["Vu_Eh"] / 2.0, comb["Vu"] / 2.0
        c = fila(vm.verificar(e), RESISTENCIA)
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("cortante.VuEh", c["motivo"])


class NoConcluyente(unittest.TestCase):
    """Datos correctos con los que un caso no se puede calcular con sentido: phi = 0.60 y aviso, no INCOMPLETO."""

    def revisar(self, entrada, texto, indice):
        r = vm.verificar(entrada)
        self.assertEqual((r["cortante"]["phi_exigente"], r["cortante"]["phi_favorable"]), (0.6, 0.75))
        self.assertTrue(any("no se puede establecer" in a and texto in a for a in r["avisos"]), r["avisos"])
        caso = r["cortante"]["cortante_de_Mn_casos"][indice]
        self.assertIn(texto, caso["motivo"])
        self.assertIsNone(caso["V_kN"])
        self.assertFalse(caso["gobierna"])
        return r

    def test_momento_sismico_casi_nulo(self):
        # 290 kN m frente a Mn = 47 680: menos del 1 %. El otro caso se calcula, pero no se sigue con 0.75.
        r = self.revisar(cambiar(ELE, 0, Mu_Eh=290.0), "casi nulo", 0)
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], 1859.585, places=1)
        # 0.60 Vn = 2887 kN alcanza para Ve = 2735 kN: CUMPLE. Con mas cortante, 0.75 si y 0.60 no: INCOMPLETO.
        self.assertEqual(fila(r, RESISTENCIA)["estado"], "CUMPLE")
        fuerte = con_cortante(cambiar(ELE, 0, Mu_Eh=290.0), 16.0 / 15.0)
        self.assertEqual(fila(vm.verificar(fuerte), RESISTENCIA)["estado"], "INCOMPLETO")

    def test_una_combinacion_que_ya_supera_mn(self):
        # Mn del sentido 2 con Pu = 3000 kN es 38 191.7 kN m: con Mu = -38 500 la combinacion lo supera.
        e = cambiar(con(ELE, seccion_critica__Mu=38500.0), 1, Mu=-38500.0, Mu_Eh=-37500.0)
        r = self.revisar(e, "ya supera Mn", 1)
        self.assertEqual(fila(r, RESISTENCIA)["estado"], "CUMPLE")
        self.assertEqual(fila(r, "Flexocompresion")["estado"], "NO CUMPLE")


class Contradicciones(unittest.TestCase):
    def motivo(self, entrada):
        r = vm.verificar(entrada)
        c = fila(r, RESISTENCIA)
        self.assertIsNone(r["cortante"]["cortante_de_Mn_kN"])
        self.assertEqual(c["estado"], "INCOMPLETO")
        return c["motivo"]

    def test_vu_eh_con_el_cortante_sismico_del_muro(self):
        e = cambiar(cambiar(ELE, 0, Vu_Eh=1200.0, Vu=1200.0), 1, Vu_Eh=-1200.0, Vu=-1200.0)
        self.assertIn("cortante.VuEh", self.motivo(e))
        self.assertIn("seccion_critica.Vu", self.motivo(cambiar(cambiar(ELE, 0, Vu=1400.0), 1, Vu=-1400.0)))

    def test_el_signo_del_cortante_va_con_el_del_momento(self):
        self.assertIn("signo", self.motivo(cambiar(ELE, 1, Vu_Eh=1500.0, Vu=1500.0)))

    def test_momento_sismico_fuera_de_escala(self):
        # Diez veces el mayor momento de las combinaciones (31 000 kN m) es otra unidad.
        self.assertIn("unidades", self.motivo(cambiar(ELE, 0, Mu_Eh=2950000.0)))

    def test_el_axial_sismico_cabe_entre_los_axiales(self):
        # Pu va de 3000 a 7000 kN: |Pu_Eh| no pasa de 4000. Con signos sueltos (1500) no estorba.
        self.assertIn("Pu_Eh", self.motivo(cambiar(ELE, 0, Pu_Eh=4100.0)))
        self.assertIsNotNone(vm.verificar(espectrales())["cortante"]["cortante_de_Mn_kN"])

    def test_lo_declarado_se_contrasta_con_lo_calculado(self):
        r = vm.verificar(con(DOBLE_T, cortante__Vn_menor_que_cortante_de_Mn=False, cortante__fuente_Mn="programa"))
        self.assertEqual(r["cortante"]["phi_exigente"], 0.6)
        self.assertTrue(any("no concuerdan" in a for a in r["avisos"]))
        r = vm.verificar(con(ELE, cortante__Vn_menor_que_cortante_de_Mn=True))
        self.assertEqual(r["cortante"]["phi_exigente"], 0.6)
        self.assertTrue(any("no concuerdan" in a for a in r["avisos"]))
        r = vm.verificar(con(ELE, cortante__Vn_menor_que_cortante_de_Mn=False))
        self.assertEqual(r["veredicto"], "CUMPLE")
        self.assertFalse(any("no concuerdan" in a for a in r["avisos"]))

    def test_en_todas_las_combinaciones_o_en_ninguna(self):
        e = con(ELE)
        for clave in CLAVES:
            del e["seccion_critica"]["combinaciones"][1][clave]
        self.assertIn("en todas o en ninguna", self.motivo(e))

    def test_en_un_nivel_no_se_calcula(self):
        from base_muro import NIVEL
        self.assertIsNone(vm.verificar(NIVEL)["cortante"]["cortante_de_Mn_kN"])


if __name__ == "__main__":
    unittest.main()
