# -*- coding: utf-8 -*-
"""Eje de referencia de los momentos, combinaciones con signo y decision al borde de 18.10.6.2(a)."""
import unittest

from base_muro import BASE, ELE, ELE_REF, XG_ELE, con, estado, fila, vm
from test_muro_especial_flexion import A_MANO
import muro_especial_demandas as md
import muro_especial_seccion as ms

COMBINACIONES = ELE["seccion_critica"]["combinaciones"]


def combos(*pares):
    return [{"id": "C%d" % i, "Pu": pu, "Mu": mu} for i, (pu, mu) in enumerate(pares, 1)]


class EjeDeReferencia(unittest.TestCase):
    def test_signo_a_mano(self):
        # Muro en L de test_muro_especial_seccion: centroide a 1625 mm del extremo 1 (el del ala).
        # Una compresion de 1000 kN aplicada en x = 1.000 m, entre el extremo 1 y el centroide, sin momento:
        # M_centroide = 0 + 1000 x (1.625 - 1.000) = +625 kN m. Positivo: comprime el extremo 1.
        self.assertAlmostEqual(md.trasladar(0.0, 1000.0, 1.625 - 1.000), 625.0, places=9)
        piezas = ms.piezas(4000.0, 250.0, 0.0, ala_1=(250.0, 1000.0, 0.0))
        uno, dos = ms.esfuerzos_extremos(1000e3, 625e6, piezas, 4000.0)
        # P/A = 1000e3/1.25e6 = 0.8 MPa; I = 2.037760417e12 mm4.
        # Extremo 1: 0.8 + 625e6 x 1625/2.037760417e12 = 0.8 + 0.4984 = 1.2984 MPa.
        # Extremo 2: 0.8 - 625e6 x 2375/2.037760417e12 = 0.8 - 0.7284 = 0.0716 MPa.
        self.assertAlmostEqual(uno, 1.2984, places=4)
        self.assertAlmostEqual(dos, 0.0716, places=4)
        self.assertGreater(uno, dos)
        # Aplicada del otro lado del centroide comprime el extremo 2.
        self.assertLess(md.trasladar(0.0, 1000.0, 1.625 - 3.000), 0.0)
        # Una traccion hace lo contrario.
        self.assertLess(md.trasladar(0.0, -1000.0, 1.625 - 1.000), 0.0)

    def test_rectangular_a_mano_con_el_eje_fuera_del_centro(self):
        # A_MANO: 4.00 m, centroide en 2.00 m, Pu = Pu_min = 2125.035 kN, Mu = 5000 kN m. Eje en x = 1.50 m:
        # e = +0.50 m y Pu e = 1062.52 kN m. Sentido 1: 5000 + 1062.52 = 6062.52; sentido 2: -5000 + 1062.52 = -3937.48.
        r = vm.verificar(con(A_MANO, seccion_critica__x_referencia_momentos=1.5))
        c = fila(r, "Flexocompresion")
        self.assertAlmostEqual(c["demanda"], 6062.5175, places=3)
        self.assertEqual((c["detalle"]["sentido"], c["detalle"]["excentricidad_m"]), (1, 0.5))
        self.assertAlmostEqual(c["detalle"]["Mu_centroide_kNm"], 6062.518, places=2)
        self.assertEqual(c["detalle"]["Mu_declarado_kNm"], 5000.0)
        demandas = {(d["origen"], d["sentido"]): d["Mu_centroide_kNm"] for d in r["seccion"]["demandas"]}
        self.assertAlmostEqual(demandas[("Pu", 2)], -3937.482, places=2)
        # Sin combinaciones con su parte sismica el cortante asociado a Mn no se calcula.
        self.assertIsNone(r["cortante"]["cortante_de_Mn_kN"])
        self.assertTrue(any("1.500 m" in a and "6062.5" in a and "depende del eje" in a for a in r["avisos"]))

    def test_rectangular_con_el_eje_en_el_centro_no_cambia(self):
        for base in (BASE, A_MANO):
            antes = vm.verificar(base)
            ahora = vm.verificar(con(base, seccion_critica__x_referencia_momentos=base["muro"]["lw"] / 2.0))
            ahora["seccion"]["x_referencia_momentos_m"] = None
            self.assertEqual(ahora, antes)

    def test_trasladar_y_destrasladar(self):
        # ELE_REF son las combinaciones de ELE dadas en x = 3.00 m: la flexocompresion es la misma.
        a, b = fila(vm.verificar(ELE), "Flexocompresion"), fila(vm.verificar(ELE_REF), "Flexocompresion")
        self.assertAlmostEqual(a["demanda"], b["demanda"], places=6)
        self.assertAlmostEqual(a["ratio"], b["ratio"], places=6)
        self.assertEqual(b["detalle"]["excentricidad_m"], round(XG_ELE - 3.0, 6))
        self.assertAlmostEqual(b["detalle"]["Mu_declarado_kNm"], -31000.0 + 3000.0 * 0.838235, places=1)
        self.assertEqual(vm.verificar(ELE_REF)["veredicto"], "CUMPLE")

    def test_sin_eje_en_seccion_asimetrica_se_avisa(self):
        aviso = [a for a in vm.verificar(ELE)["avisos"] if "x_referencia_momentos" in a]
        self.assertEqual(len(aviso), 1)
        self.assertIn("2.162 m", aviso[0])
        self.assertFalse(any("x_referencia_momentos" in a for a in vm.verificar(A_MANO)["avisos"]))
        self.assertFalse(any("suponen" in a for a in vm.verificar(ELE_REF)["avisos"]))

    def test_esfuerzo_de_18_10_6_3_con_el_momento_trasladado(self):
        # Por esfuerzo, extremo 2 de ELE_REF: Pu = 3000 kN, M_centroide = -31000 kN m.
        # 3000/2.55 + 31000 x 3.838235/9.705772 = 1176.5 + 12 259.2 = 13 435.7 kPa. Igual que sin trasladar.
        elemento = {"l_be": 0.65, "b": 0.30, "ancho_en_ala": 2.80}
        por = {"borde__metodo": "esfuerzo", "borde__extremo_1": {"elemento": elemento}}
        a, b = vm.verificar(con(ELE, **por))["borde"]["extremos"], vm.verificar(con(ELE_REF, **por))["borde"]["extremos"]
        self.assertAlmostEqual(b[1]["demanda"], 3.0 / 2.55 + 31.0 * 3.838235 / 9.705772, places=3)
        for uno, otro in zip(a, b):
            self.assertAlmostEqual(uno["demanda"], otro["demanda"], places=5)

    def test_altura_confinada_con_el_mayor_momento(self):
        # ELE_REF sin combinaciones: Mu = 30000 en x = 3.00 m, e = -0.838235 m. Con Pu = 7000 kN el traslado
        # vale 5867.6 kN m: 35 867.6 en un sentido y 24 132.4 en el otro. Altura: max(lw, 35 867.6/(4 x 1500)) = 6 m.
        e = con(ELE_REF, seccion_critica__combinaciones=None, seccion_critica__Mu=40000.0)
        r = vm.verificar(e)
        c = fila(r, "Borde: altura confinada [extremo 2]")
        self.assertAlmostEqual(c["demanda"], (40000.0 + 7000.0 * 0.838235) / (4 * 1500.0), places=3)
        # Con combinaciones, el mayor momento de ellas en el centroide, que no depende del eje: 31 000 kN m.
        alto = con(ELE_REF, cortante__VuEh=1000.0, seccion_critica__Vu=1000.0)
        for comb in alto["seccion_critica"]["combinaciones"]:
            comb["Vu"], comb["Vu_Eh"] = comb["Vu"] / 1.5, comb["Vu_Eh"] / 1.5
        c = fila(vm.verificar(alto), "Borde: altura confinada [extremo 2]")
        self.assertAlmostEqual(c["demanda"], 31000.0 / (4 * 1000.0), places=6)

    def test_eje_fuera_del_muro(self):
        r = vm.verificar(con(ELE, seccion_critica__x_referencia_momentos=6.5))
        self.assertIn("x_referencia_momentos", r["chequeos"][0]["motivo"])


class SoloLasCombinaciones(unittest.TestCase):
    def test_con_combinaciones_no_se_aplica_mu_en_los_dos_sentidos(self):
        # Sentido 2 con Pu = 3000 kN resiste 35 257 kN m. seccion_critica.Mu = 36 000 es el momento que comprime
        # el ala; el que la tracciona es 31 000. Antes salia NO CUMPLE por aplicar 36 000 en los dos sentidos.
        e = con(ELE, seccion_critica__Mu=36000.0,
                seccion_critica__combinaciones=combos((7000.0, 36000.0), (3000.0, -31000.0)))
        c = fila(vm.verificar(e), "Flexocompresion")
        self.assertEqual((c["estado"], c["demanda"], c["detalle"]["sentido"]), ("CUMPLE", 31000.0, 2))
        origenes = {d["origen"] for d in vm.verificar(e)["seccion"]["demandas"]}
        self.assertEqual(origenes, {"C1", "C2"})

    def test_sin_combinaciones_un_solo_sentido_que_falla_pide_combinaciones(self):
        # Con Pu_min = 3000 kN: 36 381 kN m en el sentido 1 y 35 257 en el 2. Mu = 36 000 solo falla en el 2.
        sin = con(ELE, seccion_critica__combinaciones=None)
        c = fila(vm.verificar(con(sin, seccion_critica__Mu=36000.0)), "Flexocompresion")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("combinaciones", c["motivo"])
        self.assertIn("extremo 2", c["motivo"])
        self.assertEqual(estado(con(sin, seccion_critica__Mu=35000.0), "Flexocompresion"), "CUMPLE")
        self.assertEqual(estado(con(sin, seccion_critica__Mu=37000.0), "Flexocompresion"), "NO CUMPLE")
        # En un muro simetrico los dos sentidos fallan a la vez: NO CUMPLE, como antes.
        self.assertEqual(estado(con(A_MANO, seccion_critica__Mu=6519.0), "Flexocompresion"), "NO CUMPLE")

    def test_las_combinaciones_cubren_los_dos_sentidos(self):
        for lista in (combos((7000.0, 31000.0)), combos((7000.0, 31000.0), (3000.0, 30000.0)),
                      combos((7000.0, -31000.0), (3000.0, -30000.0))):
            c = fila(vm.verificar(con(ELE, seccion_critica__combinaciones=lista)), "Flexocompresion")
            self.assertEqual(c["estado"], "INCOMPLETO", lista)
            self.assertIn("dos sentidos", c["motivo"])

    def test_las_combinaciones_envuelven_a_la_seccion_critica(self):
        def motivo(**cambios):
            c = fila(vm.verificar(con(ELE, **cambios)), "Flexocompresion")
            return c["estado"], c.get("motivo", "")
        # Mayor |Mu| 29 000 < seccion_critica.Mu = 30 000.
        e, m = motivo(seccion_critica__combinaciones=combos((7000.0, 28000.0), (3000.0, -29000.0)))
        self.assertEqual(e, "INCOMPLETO")
        self.assertIn("por debajo de seccion_critica.Mu", m)
        # Dentro del 1 %: 29 750 vale.
        self.assertEqual(motivo(seccion_critica__combinaciones=combos((7000.0, 28000.0), (3000.0, -29750.0)))[0], "CUMPLE")
        # Un sentido con menos de la mitad del momento que gobierna: 280 kN m en vez de 28 000.
        e, m = motivo(seccion_critica__combinaciones=combos((7000.0, 280.0), (3000.0, -31000.0)))
        self.assertEqual(e, "INCOMPLETO")
        self.assertIn("extremo 1", m)
        # Axiales: el mayor no llega a Pu, o el menor no baja a Pu_min.
        e, m = motivo(seccion_critica__combinaciones=combos((6000.0, 28000.0), (3000.0, -31000.0)))
        self.assertIn("seccion_critica.Pu ", m)
        e, m = motivo(seccion_critica__combinaciones=combos((7000.0, 28000.0), (4000.0, -31000.0)))
        self.assertIn("Pu_min", m)
        self.assertEqual(e, "INCOMPLETO")

    def test_la_discordancia_no_tapa_ni_se_tapa(self):
        # Aunque la combinacion que queda no cumpla, sin concordancia el estado es INCOMPLETO, no NO CUMPLE.
        c = fila(vm.verificar(con(ELE, seccion_critica__combinaciones=combos((7000.0, 60000.0)))), "Flexocompresion")
        self.assertEqual(c["estado"], "INCOMPLETO")
        # Y con combinaciones concordes que no alcanzan, NO CUMPLE.
        mal = con(ELE, seccion_critica__combinaciones=combos((7000.0, 28000.0), (3000.0, -36000.0)))
        self.assertEqual(estado(mal, "Flexocompresion"), "NO CUMPLE")

    def test_el_esfuerzo_tambien_sale_de_las_combinaciones(self):
        # Extremo 1: Pu = 7000, Mu = +28000: 7000/2.55 + 28000 x 2.161765/9.705772 = 2745.1 + 6236.4 = 8981.5 kPa.
        e = con(ELE, borde__metodo="esfuerzo", borde__extremo_1={"elemento": {"l_be": 0.65, "b": 0.30}})
        extremos = vm.verificar(e)["borde"]["extremos"]
        self.assertAlmostEqual(extremos[0]["demanda"], 7.0 / 2.55 + 28.0 * 2.161765 / 9.705772, places=3)


class AlBordeDelLimite(unittest.TestCase):
    """18.10.6.2(a) en A_MANO: c sale del equilibrio; se ajusta delta_u para quedar cerca de lw/(600 c)."""

    def caso(self, factor):
        c = vm.verificar(A_MANO)["borde"]["c_m"]
        limite = 4.0 / (600.0 * c)                                    # mayor que el piso de 1.5 x 0.005
        r = vm.verificar(con(A_MANO, borde__delta_u=factor * limite * 12.0 / 1.5))
        return r, [a for a in r["avisos"] if a.startswith("Necesidad de elemento de borde")]

    def test_a_menos_del_margen_se_avisa(self):
        for factor, requiere in ((0.97, False), (1.03, True)):
            r, avisos = self.caso(factor)
            self.assertIs(r["borde"]["requiere_elemento_especial"], requiere, factor)
            self.assertEqual(len(avisos), 1, factor)
            self.assertIn("armado supuesto", avisos[0])
            self.assertIn("No hace falta" if not requiere else "Hace falta", avisos[0])
            self.assertIn("3.0 %", avisos[0])

    def test_fuera_del_margen_no(self):
        for factor in (0.90, 1.10):
            self.assertEqual(self.caso(factor)[1], [], factor)
        self.assertFalse(any(a.startswith("Necesidad") for a in vm.verificar(ELE)["avisos"]))

    def test_el_aviso_no_cambia_el_veredicto(self):
        cerca, lejos = self.caso(0.97)[0], self.caso(0.90)[0]
        estados = lambda r: [(c["chequeo"], c["estado"]) for c in r["chequeos"]]
        self.assertEqual(estados(cerca), estados(lejos))
        self.assertEqual(cerca["veredicto"], lejos["veredicto"])


if __name__ == "__main__":
    unittest.main()
