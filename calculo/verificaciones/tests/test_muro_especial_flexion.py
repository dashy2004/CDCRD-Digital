# -*- coding: utf-8 -*-
"""Flexocompresion calculada, cota de la seccion critica, nivel superior, cuantias y cortante asociado a Mn."""
import math
import unittest

from base_muro import BASE, DOBLE_T, ELE, NIVEL, con, estado, fila, filas, vm

# Muro rectangular de 4.00 x 0.25 m y 12 m de altura con 2000 mm2 a 0.20 m de cada extremo. Es el de
# test_muro_especial_seccion, resuelto a mano: con Pn = 2361.15 kN, c = 0.500 m y Mn = 7242.46 kN m.
# Se declara rho_l = 0 para que la cuenta salga a mano; por eso su fila de cuantia no cumple y aqui solo
# se miran las de flexocompresion.
A_MANO = {
    "id": "RECTANGULAR A MANO",
    "alcance": {"vaciado_en_sitio": True, "seccion_rectangular": True, "vigas_de_acople": False,
                "continuo_base_a_tope": True, "seccion_critica_unica": True},
    "muro": {"lw": 4.0, "bw": 0.25, "hw": 12.0, "hwcs": 12.0, "hn": 12.0, "hu": 2.7, "cota_arranque": 0.0},
    "materiales": {"fc": 28.0, "fy": 420.0, "fyt": 420.0},
    "refuerzo": {"rho_l": 0.0, "rho_t": 0.0030, "s_l": 0.25, "s_t": 0.25, "capas": 2, "db": 0.0127},
    "seccion": {"concentrado": [{"x": 0.2, "As_mm2": 2000.0}, {"x": 3.8, "As_mm2": 2000.0}]},
    "cortante": {"analisis": "lineal", "VuEh": 400.0, "Vu_no_sismico": 0.0},
    "seccion_critica": {"cota": 0.0, "Mu": 5000.0, "Vu": 400.0, "Pu": 2125.035, "Pu_min": 2125.035},
    "borde": {"metodo": "desplazamiento", "delta_u": 0.05},
}


class FlexocompresionCalculada(unittest.TestCase):
    def test_rectangular_resuelto_a_mano(self):
        # phi = 0.90 (et = 0.0198) y Pn = 2361.15 < 0.1 f'c Ag = 2800 kN: phi Pn = 2125.035 kN es el axial dado.
        # phi Mn = 0.9 x 7242.46 = 6518.21 kN m. Razon 5000/6518.21 = 0.767082.
        r = vm.verificar(A_MANO)
        c = fila(r, "Flexocompresion")
        self.assertAlmostEqual(c["capacidad"], 6518.2146, places=2)
        self.assertAlmostEqual(c["ratio"], 5000.0 / 6518.2146, places=5)
        self.assertEqual((c["estado"], c["detalle"]["phi"]), ("CUMPLE", 0.9))
        self.assertAlmostEqual(c["detalle"]["c_m"], 0.5, places=5)
        self.assertAlmostEqual(c["detalle"]["et"], 0.0198, places=6)
        self.assertRegex(c["clausula"], r"18\.10\.5\.1.*22\.2.*21\.2\.2")
        # Los dos sentidos dan lo mismo y el borde usa ese c con el axial sin phi: menor que 0.5 m.
        s = r["seccion"]["sentidos"]
        self.assertEqual(s[0]["casos"], s[1]["casos"])
        self.assertLess(r["borde"]["c_m"], 0.5)
        self.assertNotIn("extremos", r["borde"])

    def test_a_los_dos_lados_de_la_resistencia(self):
        self.assertEqual(estado(con(A_MANO, seccion_critica__Mu=6518.0), "Flexocompresion"), "CUMPLE")
        self.assertEqual(estado(con(A_MANO, seccion_critica__Mu=6519.0), "Flexocompresion"), "NO CUMPLE")

    def test_gobierna_el_axial_menor(self):
        # Con menos compresion la resistencia baja: el caso que gobierna es Pu_min.
        c = fila(vm.verificar(con(A_MANO, seccion_critica__Pu_min=1000.0)), "Flexocompresion")
        self.assertEqual(c["detalle"]["axial"], "Pu_min")
        self.assertLess(c["capacidad"], 6518.0)
        sin = fila(vm.verificar(con(A_MANO, seccion_critica__Pu_min=None)), "Flexocompresion")
        self.assertEqual(sin["estado"], "INCOMPLETO")
        self.assertIn("Pu_min", sin["motivo"])

    def test_sin_momento_o_sin_axial_no_hay_veredicto(self):
        self.assertEqual(estado(con(A_MANO, seccion_critica__Mu=None), "Flexocompresion"), "INCOMPLETO")
        self.assertEqual(estado(con(A_MANO, seccion_critica__Pu=None, seccion_critica__Pu_min=None),
                                "Flexocompresion"), "INCOMPLETO")

    def test_las_combinaciones_llevan_el_sentido(self):
        # En el muro en L el sentido 2 (ala traccionada) resiste 35 257 kN m con Pu = 3000 kN y el 1, 36 381.
        # Cada lista trae los dos signos y envuelve Pu = 7000 y Pu_min = 3000; el otro sentido va holgado.
        base = con(ELE, seccion_critica__Mu=20000.0)
        otra = {"id": "otra", "Pu": 7000.0}
        a = con(base, seccion_critica__combinaciones=[{"id": "A", "Pu": 3000.0, "Mu": 35800.0}, dict(otra, Mu=-20000.0)])
        b = con(base, seccion_critica__combinaciones=[{"id": "B", "Pu": 3000.0, "Mu": -35800.0}, dict(otra, Mu=20000.0)])
        self.assertEqual(estado(a, "Flexocompresion"), "CUMPLE")
        c = fila(vm.verificar(b), "Flexocompresion")
        self.assertEqual((c["estado"], c["detalle"]["sentido"], c["detalle"]["axial"]), ("NO CUMPLE", 2, "B"))
        self.assertAlmostEqual(c["capacidad"], 35257.201, places=2)

    def test_una_combinacion_no_baja_de_pu_min(self):
        mala = con(ELE, seccion_critica__combinaciones=[{"id": "A", "Pu": 2000.0, "Mu": 1000.0}])
        self.assertIn("Pu_min", vm.verificar(mala)["chequeos"][0]["motivo"])

    def test_phi_del_codigo_y_de_aci_no_se_elige(self):
        # Con Pu = 7000 kN en el sentido 2: phi Mn = 45 364 kN m con ACI 318-25 (phi = 0.8873 por 21.2.2.3) y
        # 45 776 kN m con la Tabla 21 del Codigo (phi = 0.90). Entre los dos, INCOMPLETO.
        otra = {"id": "otra", "Pu": 3000.0, "Mu": 30000.0}
        e = con(ELE, seccion_critica__combinaciones=[{"id": "C", "Pu": 7000.0, "Mu": -45500.0}, otra])
        c = fila(vm.verificar(e), "Flexocompresion")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertAlmostEqual(c["capacidad"], 45364.257, places=2)
        self.assertAlmostEqual(c["lectura_favorable"]["capacidad"], 45776.031, places=2)
        self.assertEqual(c["lectura_favorable"]["estado"], "CUMPLE")
        self.assertIn("21.2.2.3", c["motivo"])
        menos = con(ELE, seccion_critica__combinaciones=[{"id": "C", "Pu": 7000.0, "Mu": -45300.0}, otra])
        self.assertEqual(estado(menos, "Flexocompresion"), "CUMPLE")
        mas = con(ELE, seccion_critica__combinaciones=[{"id": "C", "Pu": 7000.0, "Mu": -45800.0}, otra])
        self.assertEqual(estado(mas, "Flexocompresion"), "NO CUMPLE")

    def test_el_dato_externo_solo_se_contrasta(self):
        r = vm.verificar(con(A_MANO, flexocompresion={"dc": 0.77, "fuente": "programa"}))
        self.assertEqual(fila(r, "Flexocompresion")["estado"], "CUMPLE")
        self.assertFalse(any("difiere" in a for a in r["avisos"]))
        r = vm.verificar(con(A_MANO, flexocompresion={"dc": 0.40, "fuente": "programa"}))
        self.assertEqual(fila(r, "Flexocompresion")["estado"], "CUMPLE")
        self.assertTrue(any("difiere" in a for a in r["avisos"]))
        # Si el programa dice que no cumple y el calculo que si, no concuerdan: no hay CUMPLE.
        r = vm.verificar(con(A_MANO, flexocompresion={"dc": 1.20, "fuente": "programa"}))
        self.assertEqual(fila(r, "Flexocompresion")["estado"], "INCOMPLETO")
        r = vm.verificar(con(A_MANO, flexocompresion={"dc": 0.77}))
        self.assertTrue(any("fuente" in a for a in r["avisos"]))

    def test_compresion_axial_maxima(self):
        # Po = 23.8 x (1e6 - 4000) + 420 x 4000 = 25 384.8 kN; phi 0.80 Po = 0.65 x 0.8 x 25 384.8 = 13 200.1 kN.
        c = fila(vm.verificar(A_MANO), "Compresion axial maxima")
        self.assertAlmostEqual(c["capacidad"], 0.65 * 0.80 * 25384.8, places=2)
        alto = con(A_MANO, seccion_critica__Pu=13300.0)
        self.assertEqual(estado(alto, "Compresion axial maxima"), "NO CUMPLE")

    def test_acero_concentrado_o_armado_para_c_pero_no_los_dos(self):
        doble = con(A_MANO, borde__armado_para_c={"As_extremo_mm2": 2000.0, "d_extremo": 0.2})
        self.assertEqual(vm.verificar(doble)["chequeos"][0]["chequeo"], "Entrada")
        fuera = con(A_MANO, seccion__concentrado=[{"x": 4.5, "As_mm2": 2000.0}])
        self.assertEqual(vm.verificar(fuera)["chequeos"][0]["chequeo"], "Entrada")
        # Las dos formas de declarar el mismo acero dan lo mismo.
        igual = con(A_MANO, seccion=None, borde__armado_para_c={"As_extremo_mm2": 2000.0, "d_extremo": 0.2})
        self.assertEqual(fila(vm.verificar(igual), "Flexocompresion"), fila(vm.verificar(A_MANO), "Flexocompresion"))

    def test_c_declarado_y_calculado_se_contrastan(self):
        # Con el acero declarado c sale del equilibrio. Si ademas se declara, se usa el mayor y se avisa si difieren.
        calculado = vm.verificar(A_MANO)["borde"]["c_m"]
        r = vm.verificar(con(A_MANO, borde__c=0.80, borde__fuente_c="programa"))
        self.assertEqual(r["borde"]["c_m"], 0.8)
        self.assertTrue(any("difiere" in a for a in r["avisos"]))
        r = vm.verificar(con(A_MANO, borde__c=calculado * 1.01, borde__fuente_c="programa"))
        self.assertFalse(any("difiere" in a for a in r["avisos"]))


class CotaDeLaSeccionCritica(unittest.TestCase):
    NOMBRE = "Cota de la seccion critica"

    def test_fuerzas_tomadas_en_el_arranque(self):
        c = fila(vm.verificar(BASE), self.NOMBRE)
        self.assertEqual((c["estado"], c["demanda"], c["capacidad"]), ("CUMPLE", -1.5, -1.5))

    def test_fuerzas_tomadas_en_la_planta_baja(self):
        # El muro arranca en la losa de cimentacion, 1.5 m por debajo de la planta baja.
        r = vm.verificar(con(seccion_critica__cota=0.0))
        c = fila(r, self.NOMBRE)
        self.assertEqual((c["estado"], c["demanda"], c["capacidad"]), ("INCOMPLETO", 0.0, -1.5))
        self.assertIn("nivel", c["motivo"])
        self.assertEqual(r["veredicto"], "INCOMPLETO")

    def test_un_centimetro_es_la_misma_cota(self):
        self.assertEqual(estado(con(seccion_critica__cota=-1.49), self.NOMBRE), "CUMPLE")
        self.assertEqual(estado(con(seccion_critica__cota=-1.48), self.NOMBRE), "INCOMPLETO")
        self.assertEqual(estado(con(seccion_critica__cota=-1.6), self.NOMBRE), "INCOMPLETO")

    def test_sin_alguna_de_las_dos_cotas(self):
        for cambio in ({"muro__cota_arranque": None}, {"seccion_critica__cota": None}):
            r = vm.verificar(con(**cambio))
            self.assertEqual(fila(r, self.NOMBRE)["estado"], "INCOMPLETO", cambio)
            self.assertEqual(r["veredicto"], "INCOMPLETO", cambio)


class NivelSuperior(unittest.TestCase):
    def test_un_nivel_alto_se_revisa_con_su_cortante(self):
        # Antes, Vu de la seccion critica (1500 kN) mayor que el cortante amplificado del nivel impedia revisarlo.
        r = vm.verificar(con(NIVEL, cortante__VuEh=700.0, nivel__Vu=700.0, nivel__Mu=9000.0))
        self.assertEqual(r["veredicto"], "CUMPLE", [c for c in r["chequeos"] if c["estado"] != "CUMPLE"])
        self.assertAlmostEqual(r["cortante"]["Ve_kN"], 1.5 * 1.215539 * 700.0, places=2)
        self.assertLess(r["cortante"]["Ve_kN"], 1500.0)
        self.assertTrue(any("10.5 m" in a and "aparte" in a for a in r["avisos"]))
        sin_nivel = con(NIVEL, cortante__VuEh=700.0, nivel=None)
        self.assertEqual(estado(sin_nivel, "Cortante de la seccion critica"), "INCOMPLETO")

    def test_el_cortante_del_nivel_se_contrasta_con_el_suyo(self):
        # La regla Vu <= Ve sigue, ahora con el Vu del nivel; y Mu/(Vu h) usa la altura sobre el nivel (18 m).
        self.assertEqual(estado(con(NIVEL, cortante__VuEh=11.0), "Cortante de la seccion critica"), "INCOMPLETO")
        malo = vm.verificar(con(NIVEL, nivel__Mu=900.0))                  # 900/(1100 x 18) = 0.045
        self.assertIn("Mu/(Vu h)", malo["chequeos"][0]["motivo"])

    def test_la_seccion_critica_sigue_en_el_arranque(self):
        r = vm.verificar(con(NIVEL, seccion_critica__cota=0.0))
        self.assertEqual(fila(r, "Cota de la seccion critica")["estado"], "INCOMPLETO")
        for cambio, texto in (({"nivel__cota": -1.5}, "por encima"), ({"nivel__cota": 28.5}, "tope"),
                              ({"muro__cota_arranque": None}, "cota_arranque"), ({"nivel__cota": None}, "cota")):
            r = vm.verificar(con(NIVEL, **cambio))
            self.assertEqual(r["chequeos"][0]["chequeo"], "Entrada", cambio)
            self.assertIn(texto, r["chequeos"][0]["motivo"], cambio)

    def test_fuera_de_la_altura_confinada_no_hace_falta_elemento(self):
        # max(lw, Mu/(4 Vu)) = max(6, 30000/(4 x 1500)) = 6 m sobre el arranque; el nivel esta a 12 m.
        b = vm.verificar(NIVEL)["borde"]
        self.assertEqual((b["requiere_elemento_especial"], b["demanda"], b["limite"], b["unidad"]), (False, 12.0, 6.0, "m"))
        # Fuera de la zona critica vale la separacion mayor de la Tabla 18.10.6.5(b): 8 db = 0.1524 m.
        self.assertAlmostEqual(fila(vm.verificar(NIVEL), "Borde sin elemento especial: estribos")["capacidad"], 0.1524)

    def test_dentro_de_la_altura_confinada_el_elemento_sigue(self):
        dentro = con(NIVEL, nivel__cota=3.0, nivel__Mu=24000.0, nivel__Vu=1400.0, cortante__VuEh=1400.0)
        r = vm.verificar(dentro)                                         # 4.5 m sobre el arranque
        self.assertIs(r["borde"]["requiere_elemento_especial"], True)
        self.assertEqual(fila(r, "Borde: elemento especial")["estado"], "INCOMPLETO")
        con_elemento = con(dentro, borde=dict(BASE["borde"]))
        r = vm.verificar(con_elemento)
        self.assertEqual(r["veredicto"], "CUMPLE", [c for c in r["chequeos"] if c["estado"] != "CUMPLE"])
        # La extension y la deriva son de la seccion critica: no se repiten en el nivel.
        self.assertEqual(filas(r, "Borde: altura confinada") + filas(r, "Borde: ancho o capacidad de deriva"), [])
        # Si en la seccion critica no hizo falta, tampoco aqui; pero la separacion es la de zona critica.
        no = con(dentro, nivel__elemento_especial_en_seccion_critica=False)
        r = vm.verificar(no)
        self.assertIs(r["borde"]["requiere_elemento_especial"], False)
        self.assertAlmostEqual(fila(r, "Borde sin elemento especial: estribos")["capacidad"], 6 * 0.01905, places=6)

    def test_lo_que_paso_en_la_seccion_critica_se_declara(self):
        for cambio in ({"nivel__elemento_especial_en_seccion_critica": None}, {"nivel__fuente": None},
                       {"seccion_critica__Mu": None}, {"seccion_critica__Vu": None}):
            self.assertEqual(estado(con(NIVEL, **cambio), "Necesidad de elemento de borde"), "INCOMPLETO", cambio)
        # Por desplazamiento, c es el de la seccion critica: se declara con su fuente.
        dentro = con(NIVEL, nivel__cota=3.0, nivel__Mu=24000.0, nivel__Vu=1400.0, cortante__VuEh=1400.0,
                     borde=dict(BASE["borde"]))
        self.assertEqual(estado(con(dentro, borde__c=None), "Borde: longitud del elemento"), "INCOMPLETO")

    def test_por_esfuerzo_en_el_nivel(self):
        # Pu = 4000 kN y Mu = 15000 kN m: 4000/1.8 + 15000 x 6/(0.30 x 36) = 2222 + 8333 = 10 556 kPa > 0.2 f'c = 5600.
        e = con(NIVEL, borde__metodo="esfuerzo")
        b = vm.verificar(e)["borde"]
        self.assertAlmostEqual(b["demanda"], 10.555556, places=5)
        self.assertIs(b["requiere_elemento_especial"], True)
        # Entre 0.15 f'c = 4.2 y 0.2 f'c = 5.6 MPa manda lo que paso abajo: Mu = 4500 da 2222 + 2500 = 4722 kPa.
        medio = con(e, nivel__Mu=4500.0, nivel__Vu=300.0, cortante__VuEh=300.0)
        self.assertIs(vm.verificar(medio)["borde"]["requiere_elemento_especial"], True)
        self.assertEqual(estado(con(medio, nivel__elemento_especial_en_seccion_critica=None),
                                "Necesidad de elemento de borde"), "INCOMPLETO")
        self.assertIs(vm.verificar(con(medio, nivel__elemento_especial_en_seccion_critica=False))
                      ["borde"]["requiere_elemento_especial"], False)
        # Por debajo de 0.15 f'c el elemento puede dejarse (18.10.6.3): Mu = 3000 da 2222 + 1667 = 3889 kPa.
        bajo = con(e, nivel__Mu=3000.0, nivel__Vu=200.0, cortante__VuEh=200.0)
        self.assertIs(vm.verificar(bajo)["borde"]["requiere_elemento_especial"], False)

    def test_el_cortante_de_mn_no_se_calcula_en_un_nivel(self):
        e = con(NIVEL, borde__armado_para_c={"As_extremo_mm2": 3000.0, "d_extremo": 0.30}, borde__c=None,
                borde__fuente_c=None, borde__metodo="esfuerzo", nivel__Mu=3000.0, nivel__Vu=200.0,
                cortante__VuEh=200.0, flexocompresion=None)
        r = vm.verificar(e)
        self.assertTrue(r["seccion"]["calculada"])
        self.assertIsNone(r["cortante"]["cortante_de_Mn_kN"])


class CuantiasCalculadas(unittest.TestCase):
    def test_barra_distinta_en_cada_direccion(self):
        # Vertical de 15.9 mm y horizontal de 12.7 mm, dos capas cada 200 mm en 300 mm.
        r = vm.verificar(ELE)["refuerzo"]
        self.assertAlmostEqual(r["rho_l_calculada"], 2 * math.pi * 0.0159 ** 2 / 4 / (0.30 * 0.20), places=6)
        self.assertAlmostEqual(r["rho_t_calculada"], 2 * math.pi * 0.0127 ** 2 / 4 / (0.30 * 0.20), places=6)
        self.assertEqual((r["rho_l"], r["rho_t"]), (r["rho_l_calculada"], r["rho_t_calculada"]))
        # Vn usa la horizontal: (0.17 x raiz(28) + 0.004223 x 420) x 1.8e6 N.
        rho_t = 2 * math.pi * 12.7 ** 2 / 4 / (300.0 * 200.0)
        self.assertAlmostEqual(vm.verificar(ELE)["cortante"]["Vn_kN"], (0.17 * 28 ** 0.5 + rho_t * 420) * 1800.0, places=3)

    def test_engrosar_el_muro_y_dejar_la_cuantia_vieja(self):
        # Con 0.40 m de espesor las mismas barras dan 2 x 126.68/(400 x 250) = 0.00253, no 0.00344.
        r = vm.verificar(con(muro__bw=0.40, borde__elemento__b=0.40, borde__elemento__bc2=0.32))
        self.assertEqual(r["chequeos"][0]["chequeo"], "Entrada")
        self.assertIn("espesor", r["chequeos"][0]["motivo"])
        self.assertIn("0.00253", r["chequeos"][0]["motivo"])
        # Sin declarar la cuantia sale la que hay; y con la correcta, tambien.
        for cuantias in ({"refuerzo__rho_l": None, "refuerzo__rho_t": None},
                         {"refuerzo__rho_l": 0.00253, "refuerzo__rho_t": 0.00253}):
            r = vm.verificar(con(muro__bw=0.40, borde__elemento__b=0.40, borde__elemento__bc2=0.32, **cuantias))
            self.assertNotEqual(r["chequeos"][0]["chequeo"], "Entrada")
            self.assertAlmostEqual(r["refuerzo"]["rho_l"], 0.00253, places=5)

    def test_cuantia_declarada_menor_que_la_de_las_barras_se_dice(self):
        r = vm.verificar(con(refuerzo__rho_l=0.0030))
        self.assertTrue(any(a.startswith("refuerzo.rho_l = 0.003 es menor") for a in r["avisos"]))
        self.assertEqual(fila(r, "Cuantia longitudinal distribuida")["capacidad"], 0.003)
        self.assertEqual(fila(r, "Cuantia longitudinal distribuida")["calculada"], 0.003378)
        self.assertFalse(any(a.startswith("refuerzo.rho") for a in vm.verificar(BASE)["avisos"]))

    def test_sin_una_de_las_dos_barras_no_hay_conformidad(self):
        e = con(refuerzo__db=None, refuerzo__db_l=0.0127)
        self.assertEqual(estado(e, "Cuantia transversal distribuida"), "INCOMPLETO")
        self.assertEqual(estado(con(e, refuerzo__db_t=0.0127), "Cuantia transversal distribuida"), "CUMPLE")

    def test_la_cuantia_del_ala_tambien_se_contrasta(self):
        mala = con(ELE, seccion__ala_1__rho_l=0.0060)                     # las barras dan 0.00338
        self.assertIn("ala_1", vm.verificar(mala)["chequeos"][0]["motivo"])


class CortanteAsociadoAMn(unittest.TestCase):
    def test_se_calcula_con_el_mayor_mn_y_la_relacion_mu_vu(self):
        # 21.2.4.1: el mayor Mn con los axiales mayorados de las combinaciones con sismo, 48 986.98 kN m
        # (sentido 2, Pu = 7000 kN). Cortante asociado: Mn Vu/Mu = 48 986.98 x 1500/30000 = 2449.35 kN.
        r = vm.verificar(ELE)
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], r["seccion"]["Mn_max_kNm"] * 1500.0 / 30000.0, places=2)
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], 2449.349, places=2)
        # Vn = 4811 kN no es menor: phi = 0.75 sin declarar nada.
        self.assertEqual((r["cortante"]["phi_exigente"], r["cortante"]["phi_favorable"]), (0.75, 0.75))

    def test_muro_bajo_controlado_por_cortante(self):
        # Doble T de 6 m de altura: cortante de Mn = 24 331 x 1200/4000 = 7299 kN > Vn = 6051 kN: phi = 0.60.
        r = vm.verificar(DOBLE_T)
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_kN"], 7299.41, places=1)
        self.assertEqual((r["cortante"]["phi_exigente"], r["cortante"]["phi_favorable"]), (0.6, 0.6))
        # 0.60 x 6050.8 = 3630.5 kN: a los dos lados.
        self.assertEqual(estado(con(DOBLE_T, cortante__VuEh=3600.0, seccion_critica__Vu=3600.0,
                                    seccion_critica__Mu=12000.0), "Resistencia al cortante del segmento"), "CUMPLE")
        self.assertEqual(estado(con(DOBLE_T, cortante__VuEh=3700.0, seccion_critica__Vu=3700.0,
                                    seccion_critica__Mu=12400.0), "Resistencia al cortante del segmento"), "NO CUMPLE")

    def test_si_se_declara_y_no_concuerda_vale_lo_exigente(self):
        declarado = con(DOBLE_T, cortante__Vn_menor_que_cortante_de_Mn=False, cortante__fuente_Mn="programa")
        r = vm.verificar(declarado)
        self.assertEqual(r["cortante"]["phi_exigente"], 0.6)
        self.assertTrue(any("no concuerdan" in a for a in r["avisos"]))
        al_reves = con(ELE, cortante__Vn_menor_que_cortante_de_Mn=True)
        r = vm.verificar(al_reves)
        self.assertEqual(r["cortante"]["phi_exigente"], 0.6)
        self.assertTrue(any("no concuerdan" in a for a in r["avisos"]))
        igual = con(ELE, cortante__Vn_menor_que_cortante_de_Mn=False)       # concuerda: ni aviso ni fuente
        r = vm.verificar(igual)
        self.assertEqual(r["veredicto"], "CUMPLE")
        self.assertFalse(any("no concuerdan" in a for a in r["avisos"]))

    def test_sin_acero_declarado_sigue_siendo_un_dato(self):
        self.assertIsNone(vm.verificar(BASE)["cortante"]["cortante_de_Mn_kN"])
        sin = con(cortante__Vn_menor_que_cortante_de_Mn=None)
        self.assertEqual(vm.verificar(sin)["cortante"]["phi_exigente"], 0.6)


if __name__ == "__main__":
    unittest.main()
