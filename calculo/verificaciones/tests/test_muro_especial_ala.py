# -*- coding: utf-8 -*-
"""Muros con ala en el verificador: ancho efectivo, eje neutro por extremo, alfa_sh y reglas de borde."""
import unittest
from copy import deepcopy

from base_muro import BASE, DOBLE_T, ELE, con, estado, fila, filas, vm
import muro_especial_seccion as ms


def girado(e):
    """El mismo muro visto desde el otro lado: el ala, las barras, los bordes y el signo de Mu cambian de extremo."""
    g = deepcopy(e)
    lw = g["muro"]["lw"]
    g["seccion"] = {"ala_2": e["seccion"]["ala_1"],
                    "concentrado": [{"x": lw - b["x"], "As_mm2": b["As_mm2"]} for b in e["seccion"]["concentrado"]]}
    g["borde"]["extremo_1"], g["borde"]["extremo_2"] = e["borde"]["extremo_2"], e["borde"]["extremo_1"]
    for comb in g["seccion_critica"]["combinaciones"]:
        for clave in ("Mu", "Mu_Eh", "Vu", "Vu_Eh"):                  # los axiales no cambian de signo
            comb[clave] = -comb[clave]
    return g


class AnchoEfectivo(unittest.TestCase):
    def test_el_menor_de_tres(self):
        # 18.10.5.2: vuelo 2.50 m; media distancia al alma vecina 5.0/2 = 2.50 m; 25 % de 30 m = 7.50 m.
        ala = vm.verificar(ELE)["seccion"]["alas"][0]
        self.assertEqual((ala["extremo"], ala["vuelo_efectivo_a_m"], ala["ancho_efectivo_total_m"]), (1, 2.5, 2.8))
        corta = vm.verificar(con(ELE, seccion__ala_1__alma_vecina_a=3.0))["seccion"]["alas"][0]
        self.assertEqual(corta["vuelo_efectivo_a_m"], 1.5)
        # Con 6 m de muro sobre la seccion manda el 25 % de la altura: 1.50 m.
        bajo = con(ELE, muro__hw=6.0, muro__hwcs=6.0, muro__hn=6.0, seccion_critica__Mu=6000.0,
                   seccion_critica__combinaciones=None)
        self.assertEqual(vm.verificar(bajo)["seccion"]["alas"][0]["vuelo_efectivo_a_m"], 1.5)

    def test_area_y_centroide_de_la_seccion(self):
        # A = 6.0 x 0.30 + 2.5 x 0.30 = 2.55 m2; centroide (1.8 x 3.0 + 0.75 x 0.15)/2.55 = 2.161765 m.
        s = vm.verificar(ELE)["seccion"]
        self.assertAlmostEqual(s["area_m2"], 2.55, places=6)
        self.assertAlmostEqual(s["centroide_desde_extremo_1_m"], 5.5125 / 2.55, places=6)

    def test_ala_mal_declarada_no_aprueba(self):
        # Sin la distancia al alma vecina ni la declaracion de que no la hay, el ancho no se supone.
        r = vm.verificar(con(ELE, seccion__ala_1__alma_vecina_a=None))
        self.assertEqual(fila(r, "Ala: ancho efectivo")["estado"], "INCOMPLETO")
        self.assertEqual(estado(con(ELE, seccion__ala_1__alma_vecina_a=None), "Flexocompresion"), "INCOMPLETO")
        self.assertEqual([c["estado"] for c in filas(r, "Necesidad de elemento de borde")], ["INCOMPLETO"] * 2)
        self.assertEqual(r["veredicto"], "INCOMPLETO")
        libre = con(ELE, seccion__ala_1__alma_vecina_a=None, seccion__ala_1__sin_alma_vecina_a=True)
        self.assertEqual(vm.verificar(libre)["veredicto"], "CUMPLE")
        # Sin hwcs tampoco hay ancho efectivo; sin la cuantia del ala no hay flexocompresion.
        self.assertEqual(estado(con(ELE, muro__hwcs=None), "Ala: ancho efectivo"), "INCOMPLETO")
        self.assertEqual(estado(con(ELE, seccion__ala_1__db_l=None), "Flexocompresion"), "INCOMPLETO")
        self.assertEqual(estado(con(ELE, seccion__concentrado=None), "Flexocompresion"), "INCOMPLETO")

    def test_alcance(self):
        sin_ala = con(ELE, seccion__ala_1=None)
        self.assertIn("ala", vm.verificar(sin_ala)["chequeos"][0]["motivo"])
        self.assertEqual(vm.verificar(sin_ala)["chequeos"][0]["chequeo"], "Alcance")
        contradice = vm.verificar(con(ELE, alcance__seccion_rectangular=True))
        self.assertEqual(contradice["chequeos"][0]["chequeo"], "Entrada")
        sin_vuelo = vm.verificar(con(ELE, seccion__ala_1__vuelo_a=0.0, seccion__ala_1__vuelo_b=0.0))
        self.assertIn("vuelo", sin_vuelo["chequeos"][0]["motivo"])
        # Los dos vuelos se declaran, aunque uno sea cero; y un vuelo de milimetros suele ser otra unidad.
        for cambio in ({"seccion__ala_1__vuelo_b": None}, {"seccion__ala_1__vuelo_a": 0.025}):
            self.assertEqual(vm.verificar(con(ELE, **cambio))["chequeos"][0]["chequeo"], "Entrada", cambio)
        ambos = vm.verificar(con(ELE, seccion__ala_1__sin_alma_vecina_a=True))
        self.assertEqual(ambos["chequeos"][0]["chequeo"], "Entrada")


class EjeNeutroPorExtremo(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.r = vm.verificar(ELE)

    def test_c_de_cada_sentido_contra_la_seccion_armada_aparte(self):
        # rho del alma: 2 x pi 15.9^2/4 / (300 x 200); del ala: 2 x pi 12.7^2/4 / (300 x 250).
        rho_alma = 2 * 3.141592653589793 * 15.9 ** 2 / 4 / (300.0 * 200.0)
        rho_ala = 2 * 3.141592653589793 * 12.7 ** 2 / 4 / (300.0 * 250.0)
        piezas = ms.piezas(6000.0, 300.0, rho_alma, ala_1=(300.0, 2500.0, rho_ala))
        barras = ((150.0, 4000.0), (5700.0, 8000.0))
        uno = ms.nominal(7000e3, ms.seccion(piezas, barras, 28.0, 420.0, 6000.0, 5700.0))
        p2, b2 = ms.espejo(6000.0, piezas, barras)
        dos = ms.nominal(7000e3, ms.seccion(p2, b2, 28.0, 420.0, 6000.0, 5850.0))
        extremos = self.r["borde"]["extremos"]
        self.assertAlmostEqual(extremos[0]["c_m"], uno["c"] / 1000.0, places=6)
        self.assertAlmostEqual(extremos[1]["c_m"], dos["c"] / 1000.0, places=6)
        self.assertLess(extremos[0]["c_m"], 0.30)                       # el bloque cabe en el ala
        self.assertGreater(extremos[1]["c_m"], 1.4)
        self.assertAlmostEqual(self.r["seccion"]["Mn_max_kNm"], max(uno["Mn"], dos["Mn"]) / 1e6, places=3)

    def test_solo_el_extremo_sin_ala_pide_elemento_especial(self):
        # 1.5 du/hwcs = 0.015. Extremo 1: lw/(600 c) = 6/(600 x 0.24146) = 0.0414 > 0.015, no hace falta.
        # Extremo 2: 6/(600 x 1.504294) = 0.00665 <= 0.015, hace falta.
        extremos = self.r["borde"]["extremos"]
        self.assertEqual([x["requiere_elemento_especial"] for x in extremos], [False, True])
        self.assertAlmostEqual(extremos[0]["limite"], 6.0 / (600 * extremos[0]["c_m"]), places=5)
        self.assertAlmostEqual(extremos[1]["limite"], 6.0 / (600 * extremos[1]["c_m"]), places=5)
        nombres = [c["chequeo"] for c in self.r["chequeos"]]
        self.assertIn("Borde: longitud del elemento [extremo 2]", nombres)
        self.assertIn("Borde sin elemento especial: estribos [extremo 1]", nombres)
        self.assertNotIn("Borde: longitud del elemento [extremo 1]", nombres)
        # El resumen es el del extremo con c mayor.
        self.assertEqual(self.r["borde"]["c_m"], extremos[1]["c_m"])

    def test_longitud_del_elemento_con_el_c_de_su_sentido(self):
        # max(c - 0.1 lw, c/2) = max(1.504294 - 0.6, 0.752147) = 0.904294 m.
        c = fila(self.r, "Borde: longitud del elemento [extremo 2]")
        self.assertAlmostEqual(c["demanda"], 0.904294, places=5)

    def test_girar_el_muro_intercambia_los_extremos(self):
        g = vm.verificar(girado(ELE))
        self.assertEqual(g["veredicto"], "CUMPLE")
        a, b = self.r["borde"]["extremos"], g["borde"]["extremos"]
        for clave in ("c_m", "limite", "requiere_elemento_especial"):
            self.assertAlmostEqual(a[0][clave], b[1][clave], places=6)
            self.assertAlmostEqual(a[1][clave], b[0][clave], places=6)
        s, t = self.r["seccion"]["sentidos"], g["seccion"]["sentidos"]
        for i, j in ((0, 1), (1, 0)):
            for caso, otro in zip(s[i]["casos"], t[j]["casos"]):
                for clave in ("phiMn_kNm", "phi", "c_m", "et", "Mn_kNm"):
                    self.assertAlmostEqual(caso[clave], otro[clave], places=3, msg=clave)
        self.assertAlmostEqual(fila(self.r, "Flexocompresion")["ratio"], fila(g, "Flexocompresion")["ratio"], places=5)
        for clave in ("cortante_de_Mn_kN", "cortante_de_Mn_contraste_kN"):
            self.assertAlmostEqual(self.r["cortante"][clave], g["cortante"][clave], places=2)

    def test_al_achicar_el_ala_se_llega_al_muro_rectangular(self):
        # El limite de ancho cero esta en test_muro_especial_seccion; aqui, con el vuelo minimo admitido (5 cm).
        casi = con(ELE, seccion__ala_1__vuelo_a=0.05)
        recto = con(ELE, alcance__seccion_rectangular=True, seccion__ala_1=None)
        a, b = vm.verificar(casi), vm.verificar(recto)
        for sentido in (0, 1):
            for caso, otro in zip(a["seccion"]["sentidos"][sentido]["casos"], b["seccion"]["sentidos"][sentido]["casos"]):
                self.assertAlmostEqual(caso["phiMn_kNm"], otro["phiMn_kNm"], delta=0.02 * otro["phiMn_kNm"])
                self.assertAlmostEqual(caso["c_nominal_m"], otro["c_nominal_m"], delta=0.05 * otro["c_nominal_m"])
        self.assertAlmostEqual(a["cortante"]["Vn_kN"], b["cortante"]["Vn_kN"], places=6)

    def test_el_ala_lleva_su_cuantia_minima(self):
        # Ala de 0.30 m con 2 capas de 12.7 mm cada 250 mm: 0.003378 >= 0.0025 (18.10.2.1).
        c = fila(self.r, "Ala: cuantia longitudinal [extremo 1]")
        self.assertEqual((c["demanda"], c["capacidad"], c["estado"]), (0.0025, 0.003378, "CUMPLE"))
        rala = con(ELE, seccion__ala_1__s_l=0.40)
        self.assertEqual(estado(rala, "Ala: cuantia longitudinal"), "NO CUMPLE")


class ReglasDeBordeConAla(unittest.TestCase):
    # Por esfuerzo el extremo del ala tambien pide elemento: P/A + M y/I con la seccion de ancho efectivo.
    ELEMENTO_1 = {"l_be": 0.65, "b": 0.30, "bc1": 0.61, "bc2": 0.22, "s": 0.10, "hx": 0.20, "db_long": 0.0191,
                  "Ash1_mm2": 645.0, "Ash2_mm2": 258.0, "ancho_en_ala": 2.80}
    POR_ESFUERZO = con(ELE, borde__metodo="esfuerzo", borde__extremo_1={"elemento": ELEMENTO_1})

    def test_esfuerzo_con_la_seccion_de_ancho_efectivo(self):
        # A = 2.55 m2, I = 9.705772 m4, centroide a 2.161765 m del extremo 1 y a 3.838235 m del extremo 2.
        # Con combinaciones, el esfuerzo sale de ellas. Extremo 1 (Pu = 7000, Mu = +28000):
        # 7000/2.55 + 28000 x 2.161765/9.705772 = 2745.1 + 6236.4 = 8981.5 kPa.
        # Extremo 2 (Pu = 3000, Mu = -31000): 3000/2.55 + 31000 x 3.838235/9.705772 = 1176.5 + 12 259.2 = 13 435.7 kPa.
        extremos = vm.verificar(self.POR_ESFUERZO)["borde"]["extremos"]
        self.assertAlmostEqual(extremos[0]["demanda"], 7.0 / 2.55 + 28.0 * 2.161765 / 9.705772, places=3)
        self.assertAlmostEqual(extremos[1]["demanda"], 3.0 / 2.55 + 31.0 * 3.838235 / 9.705772, places=3)
        # Sin combinaciones, Pu = 7000 y Mu = 30000 en los dos sentidos: 9427.0 y 14 608.9 kPa.
        sin = vm.verificar(con(self.POR_ESFUERZO, seccion_critica__combinaciones=None))["borde"]["extremos"]
        self.assertAlmostEqual(sin[0]["demanda"], 7.0 / 2.55 + 30.0 * 2.161765 / 9.705772, places=3)
        self.assertAlmostEqual(sin[1]["demanda"], 7.0 / 2.55 + 30.0 * 3.838235 / 9.705772, places=3)
        self.assertEqual([x["limite"] for x in extremos], [5.6, 5.6])
        self.assertEqual([x["requiere_elemento_especial"] for x in extremos], [True, True])

    def test_el_elemento_abarca_el_ala_y_entra_en_el_alma(self):
        # 18.10.6.4(d): entra 300 mm en el alma, 0.30 + 0.30 = 0.60 m, y abarca el ancho efectivo, 2.80 m.
        r = vm.verificar(self.POR_ESFUERZO)
        entra = fila(r, "Borde: el elemento entra 300 mm en el alma [extremo 1]")
        self.assertEqual((entra["demanda"], entra["capacidad"], entra["estado"]), (0.6, 0.65, "CUMPLE"))
        abarca = fila(r, "Borde: el elemento abarca el ancho efectivo del ala [extremo 1]")
        self.assertEqual((abarca["demanda"], abarca["capacidad"], abarca["estado"]), (2.8, 2.8, "CUMPLE"))
        corto = con(self.POR_ESFUERZO, borde__extremo_1__elemento__l_be=0.55, borde__extremo_1__elemento__bc1=0.51)
        self.assertEqual(estado(corto, "Borde: el elemento entra 300 mm en el alma"), "NO CUMPLE")
        angosto = con(self.POR_ESFUERZO, borde__extremo_1__elemento__ancho_en_ala=1.5)
        self.assertEqual(estado(angosto, "Borde: el elemento abarca el ancho efectivo del ala"), "NO CUMPLE")
        sin_dato = con(self.POR_ESFUERZO, borde__extremo_1__elemento__ancho_en_ala=None)
        self.assertEqual(estado(sin_dato, "Borde: el elemento abarca el ancho efectivo del ala"), "INCOMPLETO")
        # En el extremo sin ala no hay filas de 18.10.6.4(d).
        self.assertEqual(filas(r, "Borde: el elemento entra 300 mm en el alma [extremo 2]"), [])

    def test_el_confinamiento_de_un_elemento_con_ala_no_se_revisa(self):
        r = vm.verificar(self.POR_ESFUERZO)
        c = fila(r, "Borde: confinamiento, ramas que cruzan bc1 y bc2 [extremo 1]")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertEqual(r["veredicto"], "INCOMPLETO")
        self.assertEqual(fila(r, "Borde: confinamiento, ramas que cruzan bc1 [extremo 2]")["estado"], "CUMPLE")

    def test_ancho_por_altura_libre_con_el_menor_ancho_de_la_zona(self):
        # Extremo 1: la longitud de 18.10.6.4(a) es c/2, dentro del ala: b = 2.80 m. hu/16 = 0.16875 m.
        r = vm.verificar(self.POR_ESFUERZO)
        self.assertEqual(fila(r, "Borde: ancho por altura libre [extremo 1]")["capacidad"], 2.8)
        self.assertEqual(fila(r, "Borde: ancho por altura libre [extremo 2]")["capacidad"], 0.3)

    def test_ancho_en_ala_solo_donde_hay_ala(self):
        mal = con(ELE, borde__extremo_2__elemento__ancho_en_ala=1.0)
        self.assertEqual(vm.verificar(mal)["chequeos"][0]["chequeo"], "Entrada")
        pasa = con(self.POR_ESFUERZO, borde__extremo_1__elemento__ancho_en_ala=2.9)
        self.assertIn("ancho_en_ala", vm.verificar(pasa)["chequeos"][0]["motivo"])

    def test_b_representativo_del_extremo_con_ala(self):
        # Por desplazamiento con mas deriva el extremo 1 tambien pide elemento. c = 0.24146 m queda en el ala:
        # b medio = 2.80 m y raiz(c lw/40) = raiz(0.24146 x 6/40) = 0.190 m: cumple por (ii).
        e = con(ELE, borde__delta_u=0.90, borde__extremo_1={"elemento": self.ELEMENTO_1})
        c = fila(vm.verificar(e), "Borde: ancho o capacidad de deriva [extremo 1]")
        self.assertEqual((c["via"], c["detalle"]["b_m"], c["estado"]), ("(ii)", 2.8, "CUMPLE"))
        self.assertAlmostEqual(c["demanda"], (0.24146 * 6.0 / 40.0) ** 0.5, places=5)

    def test_bulbo_sin_ala_declarada_sigue_fuera(self):
        r = vm.verificar(con(BASE, borde__elemento__b=0.45, borde__elemento__bc2=0.37))
        self.assertIn("ala", r["chequeos"][0]["motivo"])


class AlfaSh(unittest.TestCase):
    def test_con_ala_en_los_dos_extremos(self):
        # bw = 250, bcf = 2000, tcf = 250, Acv = 8000 x 250 = 2e6: 0.7 x (1 + 2250 x 250/2e6)^2 = 1.149121.
        r = vm.verificar(DOBLE_T)
        self.assertAlmostEqual(r["cortante"]["alfa_sh"], 0.7 * (1 + 2250 * 250 / 2e6) ** 2, places=6)
        c = fila(r, "Resistencia al cortante del segmento")
        # Tope: 1.149121 x 0.66 x raiz(28) x 2e6 N = 8026.4 kN.
        self.assertAlmostEqual(c["detalle"]["Vn_tope_kN"], 1.149121 * 0.66 * 28 ** 0.5 * 2000.0, places=1)
        self.assertAlmostEqual(c["detalle"]["alfa_sh"], 1.149121, places=6)

    def test_con_una_sola_ala_vale_1(self):
        # R18.10.4: con ala en un solo extremo se puede usar el menor bcf tcf, que es cero.
        self.assertEqual(vm.verificar(ELE)["cortante"]["alfa_sh"], 1.0)
        una = con(DOBLE_T, seccion__ala_2=None)
        self.assertEqual(vm.verificar(una)["cortante"]["alfa_sh"], 1.0)

    def test_manda_el_ala_menor(self):
        menor = con(DOBLE_T, seccion__ala_2__vuelo_a=0.5, seccion__ala_2__vuelo_b=0.0)
        self.assertAlmostEqual(vm.verificar(menor)["cortante"]["alfa_sh"], max(1.0, 0.7 * (1 + 750 * 250 / 2e6) ** 2),
                               places=6)


if __name__ == "__main__":
    unittest.main()
