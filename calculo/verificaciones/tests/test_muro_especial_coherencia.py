# -*- coding: utf-8 -*-
"""Datos que se contradicen entre si: ninguno mejora el veredicto. Incluye el barrido campo por campo."""
import math
import unittest
from copy import deepcopy

from base_muro import BASE, BAJO, DOBLE_T, ELE, ELE_115, ELE_REF, NIVEL, con, estado, fila, vm

OTRO = {"id": "M2", "lw": 6.0, "bw": 0.30, "hw": 30.0, "rho_t": 0.00344, "Pu_min": 2500.0}
# Variantes que recorren todos los bloques de la entrada; las cuatro dan CUMPLE.
SIN = con(seccion_critica__Pu=3000.0,
          borde={"metodo": "desplazamiento", "delta_u": 0.30, "c": 0.60, "fuente_c": "dato",
                 "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.010, "s_borde": 0.11,
                                  "db_long": 0.01905, "hx": 0.30, "zona_critica": True,
                                  "longitud_estribada": 0.35}})
CONJUNTO = con(cortante__conjunto={"Ve_total": 5469.92, "otros": [OTRO]})
NO_LINEAL = con(cortante={"analisis": "no_lineal", "Ve_no_lineal": 2700.0,
                          "fuente_Ve": "analisis no lineal del ejemplo", "Vn_menor_que_cortante_de_Mn": False,
                          "fuente_Mn": "diagrama de interaccion del ejemplo"})
# c por equilibrio = 1.2541 m: el elemento pasa a 0.68 m (minimo 0.654). Con el acero declarado la flexocompresion
# se calcula: phi Mn = 18 898 kN m con Pu_min, y el ejemplo baja Mu a 16 000 kN m.
EQUILIBRIO = con({k: v for k, v in BASE.items() if k != "flexocompresion"}, seccion_critica__Mu=16000.0,
                 borde={"metodo": "desplazamiento", "delta_u": 0.30,
                        "armado_para_c": {"As_extremo_mm2": 3000.0, "d_extremo": 0.30},
                        "elemento": dict(BASE["borde"]["elemento"], l_be=0.68, bc1=0.64)})
VARIANTES = {"BASE": BASE, "BAJO": BAJO, "SIN": SIN, "CONJUNTO": CONJUNTO, "NO_LINEAL": NO_LINEAL,
             "EQUILIBRIO": EQUILIBRIO, "ELE": ELE, "ELE_REF": ELE_REF, "ELE_115": ELE_115, "NIVEL": NIVEL, "DOBLE_T": DOBLE_T}


def malformada(entrada, texto=""):
    r = vm.verificar(entrada)
    return [c["chequeo"] for c in r["chequeos"]] == ["Entrada"] and texto in r["chequeos"][0]["motivo"]


class Alturas(unittest.TestCase):
    def test_hn_no_puede_ser_menor_que_hwcs(self):
        # hn = 3 m con hwcs = 30 m daba omega dinamico 1.0 y Ve = 2250 kN en vez de 2735.
        self.assertTrue(malformada(con(muro__hn=3.0), "hn"))
        self.assertTrue(malformada(con(muro__hn=29.9), "hn"))
        self.assertEqual(vm.verificar(con(muro__hn=30.0))["veredicto"], "CUMPLE")

    def test_hwcs_no_puede_pasar_de_la_altura_del_muro(self):
        # hwcs = 60 m con hw = 30 m bajaba la deriva a la mitad.
        self.assertTrue(malformada(con(muro__hwcs=60.0, muro__hn=60.0), "hwcs"))
        self.assertTrue(malformada(con(muro__hwcs=30.1, muro__hn=30.1), "hwcs"))
        segmento = con(muro__hw=3.0, muro__hw_muro=30.0, muro__lw_muro=6.0)      # manda hw_muro
        self.assertNotEqual(vm.verificar(segmento)["chequeos"][0]["chequeo"], "Entrada")
        self.assertTrue(malformada(con(segmento, muro__hwcs=30.1, muro__hn=30.1), "hwcs"))

    def test_hu_y_altura_confinada_no_pasan_de_la_altura_del_muro(self):
        self.assertTrue(malformada(con(muro__hu=30.1), "hu"))
        self.assertTrue(malformada(con(borde__elemento__extension_vertical=30.1), "extension_vertical"))


class GeometriaDelBorde(unittest.TestCase):
    def test_borde_mas_ancho_que_el_muro_es_un_bulbo(self):
        r = vm.verificar(con(borde__elemento__b=0.45, borde__elemento__bc2=0.37))
        self.assertEqual([c["chequeo"] for c in r["chequeos"]], ["Alcance"])
        self.assertIn("bw", r["chequeos"][0]["motivo"])
        self.assertTrue(malformada(con(borde__elemento__b=0.25, borde__elemento__bc2=0.20), "b"))

    def test_no_caben_dos_bordes_mayores_que_media_longitud(self):
        self.assertTrue(malformada(con(borde__elemento__l_be=3.01, borde__elemento__bc1=2.9), "l_be"))
        self.assertFalse(malformada(con(borde__elemento__l_be=3.0, borde__elemento__bc1=2.9)))
        self.assertTrue(malformada(con(SIN, borde__sin_elemento__longitud_estribada=3.01), "longitud_estribada"))

    def test_eje_neutro_y_barras_dentro_de_la_seccion(self):
        self.assertTrue(malformada(con(borde__c=6.01), "c"))
        self.assertTrue(malformada(con(EQUILIBRIO, borde__armado_para_c__d_extremo=3.0), "d_extremo"))

    def test_el_nucleo_deja_recubrimiento(self):
        # Sin recubrimiento Ag/Ach = 1 y solo quedaria la expresion (b) de la Tabla 18.10.6.4(g).
        self.assertTrue(malformada(con(borde__elemento__bc2=0.30), "bc2"))
        self.assertTrue(malformada(con(borde__elemento__bc2=0.27), "bc2"))
        self.assertFalse(malformada(con(borde__elemento__bc2=0.26)))
        self.assertTrue(malformada(con(borde__elemento__bc1=0.64), "bc1"))
        self.assertFalse(malformada(con(borde__elemento__bc1=0.63)))


class Fuerzas(unittest.TestCase):
    def test_axial_que_la_seccion_no_puede_dar(self):
        # Tope: Ag (0.85 f'c + rho fy) con la mayor cuantia declarada, 0.012:
        # 1.8e6 x (23.8 + 5.04) N = 51912 kN. 6e6 kN eran 3333 MPa.
        self.assertTrue(malformada(con(seccion_critica__Pu=6.0e6), "Pu"))
        self.assertTrue(malformada(con(seccion_critica__Pu=52000.0), "Pu"))
        self.assertFalse(malformada(con(seccion_critica__Pu=51900.0)))
        # Traccion: no mas de rho fy Ag = 0.012 x 420 x 1.8e6 N = 9072 kN.
        self.assertTrue(malformada(con(seccion_critica__Pu_min=-9100.0), "Pu_min"))
        self.assertFalse(malformada(con(seccion_critica__Pu_min=-9000.0)))

    def test_sin_cuantias_declaradas_el_tope_usa_008(self):
        # Ag (0.85 x 28 + 0.08 x 420) = 1.8e6 x 57.4 N = 103320 kN.
        sin = con(refuerzo__rho_extremo=None)
        self.assertFalse(malformada(con(sin, seccion_critica__Pu=103000.0)))
        self.assertTrue(malformada(con(sin, seccion_critica__Pu=103500.0), "Pu"))

    def test_axial_menor_que_medio_peso_propio(self):
        # 0.5 x 23.5 x 6 x 0.30 x 30 = 634.5 kN: por debajo suele ser otra unidad.
        self.assertTrue(malformada(con(seccion_critica__Pu=600.0, seccion_critica__Pu_min=100.0), "peso"))
        self.assertFalse(malformada(con(seccion_critica__Pu=640.0, seccion_critica__Pu_min=100.0)))

    def test_vu_de_la_seccion_critica_no_supera_el_cortante_del_muro(self):
        # Vu = 1.5e6 kN achicaba Mu/(4 Vu). 18.10.6.2(b)(i) usa Vu sin amplificar; no puede pasar de Ve = 2734.96.
        c = fila(vm.verificar(con(seccion_critica__Vu=2800.0, seccion_critica__Mu=56000.0)), "Borde: altura confinada")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("no concuerda", c["motivo"])
        self.assertEqual(estado(con(seccion_critica__Vu=2700.0, seccion_critica__Mu=54000.0), "Borde: altura confinada"), "CUMPLE")
        self.assertEqual(estado(con(cortante__VuEh=None), "Borde: altura confinada"), "INCOMPLETO")
        self.assertNotEqual(vm.verificar(con(seccion_critica__Vu=1.5e6))["veredicto"], "CUMPLE")

    def test_el_cortante_de_diseno_se_contrasta_con_el_de_la_seccion_critica(self):
        # Muro bajo por esfuerzo: VuEh = 12 kN con Vu = 1200 kN en la seccion critica no concuerdan.
        nombre = "Cortante de la seccion critica"
        self.assertEqual(estado(con(BAJO, cortante__VuEh=12.0), nombre), "INCOMPLETO")
        self.assertEqual(estado(con(BAJO, seccion_critica__Vu=None), nombre), "INCOMPLETO")
        self.assertEqual([c for c in vm.verificar(BAJO)["chequeos"] if c["chequeo"] == nombre], [])

    def test_ramas_de_confinamiento_que_no_caben(self):
        # Cordura: Ash/(s bc) <= 0.04. En bc1: 0.04 x 100 x 610 = 2440 mm2.
        self.assertFalse(malformada(con(borde__elemento__Ash1_mm2=2440.0)))
        self.assertTrue(malformada(con(borde__elemento__Ash1_mm2=2450.0), "Ash1_mm2"))
        self.assertTrue(malformada(con(borde__elemento__Ash2_mm2=25800.0), "Ash2_mm2"))

    def test_el_borde_lleva_al_menos_el_refuerzo_distribuido(self):
        self.assertTrue(malformada(con(refuerzo__rho_extremo=0.0034), "rho_extremo"))
        self.assertTrue(malformada(con(SIN, borde__sin_elemento__rho_borde=0.003), "rho_borde"))

    def test_barras_del_extremo_frente_a_su_cuantia(self):
        # En 0.15 lw x bw = 270000 mm2: entre (0.012 - 0.00344) x 270000/1.05 = 2201 y 1.05 x 0.012 x 270000 = 3402 mm2.
        for area, mala in ((2190.0, True), (2210.0, False), (3400.0, False), (3410.0, True), (3.0, True)):
            e = con(EQUILIBRIO, borde__armado_para_c__As_extremo_mm2=area)
            self.assertEqual(malformada(e, "As_extremo_mm2"), mala, area)

    def test_brazo_mu_sobre_vu_fuera_de_escala(self):
        # Mu/(Vu hwcs) entre 0.05 y 2: 30000/(1500 x 30) = 0.667.
        self.assertTrue(malformada(con(seccion_critica__Mu=30.0), "Mu"))
        self.assertTrue(malformada(con(seccion_critica__Mu=2200.0), "Mu"))
        self.assertFalse(malformada(con(seccion_critica__Mu=2300.0)))
        self.assertTrue(malformada(con(seccion_critica__Mu=91000.0), "Mu"))

    def test_c_menor_que_el_que_pide_el_hormigon_solo(self):
        # Con armado simetrico y c < lw/2 el acero no descarga al hormigon: c >= Pu/(0.85 f'c bw beta1)
        # = 6000e3/(0.85 x 28 x 300 x 0.85) = 988.6 mm.
        r = vm.verificar(con(borde__c=0.98))
        self.assertIsNone(r["borde"]["c_m"])
        self.assertIn("no concuerda", r["borde"]["origen_c"])
        self.assertEqual(fila(r, "Necesidad de elemento de borde")["estado"], "INCOMPLETO")
        self.assertEqual(vm.verificar(con(borde__c=0.99))["borde"]["c_m"], 0.99)

    def test_c_declarado_pide_fuente_y_axial(self):
        for cambio in ({"borde__fuente_c": None}, {"seccion_critica__Pu": None}):
            r = vm.verificar(con(**cambio))
            self.assertIsNone(r["borde"]["c_m"], cambio)
            self.assertEqual(r["veredicto"], "INCOMPLETO", cambio)


class DatosExternos(unittest.TestCase):
    def test_ve_no_lineal_pide_fuente(self):
        self.assertEqual(vm.verificar(NO_LINEAL)["veredicto"], "CUMPLE")
        self.assertEqual(estado(con(NO_LINEAL, cortante__fuente_Ve=None), "Cortante de diseno"), "INCOMPLETO")
        # Con 1 kN, el Vu de la seccion critica (1500) ya no concuerda.
        self.assertEqual(vm.verificar(con(NO_LINEAL, cortante__Ve_no_lineal=1.0))["veredicto"], "INCOMPLETO")

    def test_omega_0_no_baja_del_de_la_tabla_del_codigo(self):
        # CDCRD T2, tabla de sistemas: 2.5 en todos los de muros especiales de hormigon armado.
        self.assertTrue(malformada(con(cortante__omega_0=1.0), "omega_0"))
        self.assertTrue(malformada(con(cortante__omega_0=2.49), "omega_0"))

    def test_omega_v_declarado_no_baja_de_1_sobre_09(self):
        # Mpr >= Mn >= Mu/phi con phi <= 0.9.
        e = con(cortante__omega_v=1.0, cortante__fuente_omega_v="seccion")
        self.assertTrue(malformada(e, "omega_v"))
        self.assertFalse(malformada(con(e, cortante__omega_v=1.12)))

    def test_cuantia_que_no_sale_de_las_barras_declaradas(self):
        # 2 capas de 12.7 mm a 250 mm en 300 mm: 2 x 126.68/(300 x 250) = 0.003378. Se admite un 5 %: 0.003547.
        self.assertFalse(malformada(con(refuerzo__rho_t=0.00354)))
        self.assertTrue(malformada(con(refuerzo__rho_t=0.00356), "rho_t"))
        self.assertTrue(malformada(con(refuerzo__rho_l=0.012), "rho_l"))
        self.assertTrue(malformada(con(refuerzo__capas=1), "rho"))
        # Sin diametro no se puede contrastar: no hay conformidad.
        self.assertEqual(estado(con(refuerzo__db=None), "Cuantia transversal distribuida"), "INCOMPLETO")
        self.assertEqual(estado(con(refuerzo__db=None), "Resistencia al cortante del segmento"), "INCOMPLETO")


class TraccionAxial(unittest.TestCase):
    def test_los_umbrales_usan_alfa_c_reducido(self):
        # Pu_min = -3150 kN: alfa_c = 0.17 x (1 - 3150e3/(3.5 x 1.8e6)) = 0.085, la mitad.
        # Umbral ACI 11.6.1: 0.5 x 0.75 x 0.085 x raiz(28) x 1.8e6 = 303.6 kN (607.2 sin reducir).
        # Ve = 1.5 x 1.215539 x 220 = 401.1 kN: sin traccion admitia rho_t = 0.0022; con traccion, no.
        e = con(cortante__VuEh=220.0, refuerzo__rho_t=0.0022, refuerzo__rho_l=0.0026)
        self.assertEqual(estado(e, "Cuantia transversal distribuida"), "INCOMPLETO")      # entre 40.8 y 607.2
        self.assertEqual(estado(con(e, seccion_critica__Pu_min=-3150.0), "Cuantia transversal distribuida"), "NO CUMPLE")

    def test_sin_axial_minimo_no_se_admite_la_reduccion(self):
        e = con(cortante__VuEh=10.0, refuerzo__rho_t=0.0022, refuerzo__rho_l=0.0026, seccion_critica__Pu_min=None)
        self.assertEqual(estado(e, "Cuantia transversal distribuida"), "INCOMPLETO")

    def test_los_otros_segmentos_llevan_su_axial(self):
        self.assertEqual(vm.verificar(CONJUNTO)["veredicto"], "CUMPLE")
        sin = deepcopy(CONJUNTO)
        del sin["cortante"]["conjunto"]["otros"][0]["Pu_min"]
        c = fila(vm.verificar(sin), "Resistencia al cortante del conjunto")
        self.assertEqual(c["estado"], "INCOMPLETO")
        self.assertIn("Pu_min", c["motivo"])
        # En traccion: alfa_c = 0.085 en el otro. Suma = 4219.84 + (0.085 x 5.291503 + 1.4448) x 1800 = 7630.08 kN.
        tension = deepcopy(CONJUNTO)
        tension["cortante"]["conjunto"]["otros"][0]["Pu_min"] = -3150.0
        c = fila(vm.verificar(tension), "Resistencia al cortante del conjunto")
        self.assertAlmostEqual(c["capacidad"], 0.75 * 7630.08, places=1)


class Barrido(unittest.TestCase):
    """Cada dato de cada variante: ausente, nulo, no finito, de otro signo y fuera de escala."""
    # Lo unico que puede seguir en CUMPLE, y por que. En BASE y CONJUNTO no hay mas que esto:
    PUEDEN_FALTAR = {"id": "es una etiqueta", "otros.id": "es una etiqueta", "combinaciones.id": "es una etiqueta",
                     "refuerzo.rho_l": "se calcula con la barra, la separacion, las capas y el espesor",
                     "refuerzo.rho_t": "se calcula con la barra, la separacion, las capas y el espesor",
                     "seccion_critica.x_referencia_momentos": "sin el, los momentos se suponen en el centroide y la "
                                                              "salida lo avisa; no hay otro dato con que contrastarlo"}
    OTRO_SIGNO = {
        "cortante.Vu_no_sismico": "el signo es el sentido del cortante; entra su valor absoluto",
        "seccion_critica.Pu_min": "en traccion se calcula con alfa_c reducido, y el muro bajo aun resiste",
        "nivel.Pu_min": "lo mismo con el axial del nivel",
        "otros.Pu_min": "lo mismo en el otro segmento del conjunto",
        "combinaciones.Pu_Eh": "el analisis espectral da el axial sismico sin signo y las combinaciones lo llevan con "
                               "los dos: ningun signo contradice a los demas datos",
        "combinaciones.Vu": "V_g = Vu - Vu_Eh entra en valor absoluto: un Vu de otro signo solo sube el cortante "
                            "asociado a Mn; en ELE_115, que solo cumple con 0.75, deja de aprobar",
    }
    FUERA_DE_ESCALA = {
        "combinaciones.Mu_Eh": "a la baja M_E queda casi nulo: phi = 0.60 con aviso, y estos muros cumplen con 0.60; "
                               "al alza lo para la cordura de diez veces el mayor momento",
        "combinaciones.Pu_Eh": "a la baja no hay dato con que contrastarlo (un muro aislado no toma axial sismico); "
                               "al alza lo para la diferencia entre el mayor y el menor Pu",
        "combinaciones.Vu": "V_g entra en valor absoluto: un Vu de otra escala solo sube el cortante asociado a Mn",

        "flexocompresion.dc": "es una razon: menor es mejor por definicion; sin acero declarado no hay con que "
                              "contrastarla, y con el se contrasta con la calculada",
        "seccion_critica.Pu_min": "solo interviene si es traccion; una compresion menor o mayor no cambia nada",
        "nivel.Pu_min": "lo mismo con el axial del nivel; la flexocompresion de esa variante es dato externo",
        "otros.Pu_min": "lo mismo en el otro segmento del conjunto",
        "otros.hw": "no cambia alfa_c: manda la razon hw/lw del muro entero, que es mayor (18.10.4.2)",
        "concentrado.x": "la barra del ala pasa de 0.15 m a la cara: sigue dentro del ala y el resultado no cambia",
    }
    # Datos que en esa variante no entran en ningun chequeo:
    NO_INTERVIENE = {
        "BAJO": {"alcance.continuo_base_a_tope": "hw/lw < 2 y metodo por esfuerzo",
                 "alcance.seccion_critica_unica": "hw/lw < 2 y metodo por esfuerzo",
                 "muro.hn": "con hwcs/lw < 2 no hay amplificacion dinamica",
                 "muro.hu": "no hace falta elemento especial",
                 "refuerzo.rho_extremo": "18.10.2.4 pide hw/lw >= 2",
                 "cortante.Vn_menor_que_cortante_de_Mn": "cumple tambien con phi = 0.60",
                 "borde.c": "sin estribos de borde, c no se usa",
                 "borde.fuente_c": "sin estribos de borde, c no se usa"},
        "SIN": {"muro.hu": "no hace falta elemento especial",
                "seccion_critica.Mu": "sin elemento especial y con zona_critica declarada, Mu no se usa",
                "sin_elemento.zona_critica": "la separacion cumple tambien en zona critica",
                "borde.delta_u": "al bajar actua el piso de 0.005 y sigue sin hacer falta elemento, como antes"},
        "NO_LINEAL": {"muro.hn": "el cortante del Apendice A no lleva amplificacion dinamica"},
        "ELE": {"borde.delta_u": "al bajar actua el piso de 0.005 y el extremo 2 sigue pidiendo elemento, como antes",
                "sin_elemento.zona_critica": "la separacion cumple tambien en zona critica"},
        "ELE_REF": {"borde.delta_u": "como en ELE", "sin_elemento.zona_critica": "como en ELE"},
        "ELE_115": {"borde.delta_u": "como en ELE", "sin_elemento.zona_critica": "como en ELE"},
        "NIVEL": {"alcance.continuo_base_a_tope": "en un nivel la necesidad de elemento sale de la seccion critica; "
                                                  "las demas reglas se aplican como si fuera true",
                  "alcance.seccion_critica_unica": "lo mismo",
                  "borde.delta_u": "la necesidad de elemento sale de la seccion critica, no de la deriva",
                  "muro.hu": "no hace falta elemento especial en el nivel",
                  "cortante.Vn_menor_que_cortante_de_Mn": "cumple tambien con phi = 0.60",
                  "seccion_critica.Pu_min": "de la seccion critica solo se usan Mu, Vu y Pu"},
        "DOBLE_T": {"seccion_critica.Mu": "con combinaciones la flexocompresion y el esfuerzo salen de ellas, y sin "
                                          "elemento especial Mu no se usa",
                    "alcance.continuo_base_a_tope": "hw/lw < 2 y metodo por esfuerzo",
                    "alcance.seccion_critica_unica": "hw/lw < 2 y metodo por esfuerzo",
                    "muro.hn": "con hwcs/lw < 2 no hay amplificacion dinamica",
                    "muro.hu": "no hace falta elemento especial"},
    }

    def hojas(self, objeto, ruta=()):
        for clave, valor in objeto.items():
            if isinstance(valor, dict):
                yield from self.hojas(valor, ruta + (clave,))
            elif isinstance(valor, list):
                for i, elemento in enumerate(valor):
                    yield from self.hojas(elemento, ruta + (clave, i))
            else:
                yield ruta + (clave,), valor

    def cambiar(self, base, ruta, valor, borrar=False):
        e = deepcopy(base)
        destino = e
        for parte in ruta[:-1]:
            destino = destino[parte]
        if borrar:
            del destino[ruta[-1]]
        else:
            destino[ruta[-1]] = valor
        return e

    def nombre(self, ruta):
        partes = [p for p in ruta if not isinstance(p, int)]
        return ".".join(partes[-2:]) if len(partes) > 1 else partes[0]

    def test_las_variantes_cumplen(self):
        for nombre, variante in VARIANTES.items():
            r = vm.verificar(variante)
            self.assertEqual(r["veredicto"], "CUMPLE", (nombre, [c for c in r["chequeos"] if c["estado"] != "CUMPLE"]))

    def test_barrido(self):
        permitidos = {"ausente": self.PUEDEN_FALTAR, "signo": self.OTRO_SIGNO, "escala": self.FUERA_DE_ESCALA}
        sobran, usados, probados = [], set(), 0
        for etiqueta, variante in VARIANTES.items():
            for ruta, valor in self.hojas(variante):
                nombre = self.nombre(ruta)
                pruebas = [("ausente", None, True), ("ausente", None, False)]
                if isinstance(valor, (int, float)) and not isinstance(valor, bool):
                    pruebas += [("no finito", x, False) for x in (math.nan, math.inf, -math.inf)]
                    pruebas += [("signo", -valor if valor else -1.0, False)]
                    pruebas += [("escala", valor * f, False) for f in (1000.0, 0.001, 100.0, 0.01) if valor]
                for clase, nuevo, borrar in pruebas:
                    probados += 1
                    r = vm.verificar(self.cambiar(variante, ruta, nuevo, borrar))
                    if r["veredicto"] != "CUMPLE":
                        continue
                    self.assertNotEqual(clase, "no finito", (etiqueta, nombre, nuevo))
                    if nombre in permitidos[clase]:
                        usados.add((clase, nombre))
                    elif nombre in self.NO_INTERVIENE.get(etiqueta, {}):
                        usados.add((etiqueta, nombre))
                    else:
                        sobran.append((etiqueta, nombre, clase, nuevo))
        self.assertGreater(probados, 3000)
        self.assertEqual(sobran, [], "\n".join(map(str, sobran)))
        # La lista no lleva entradas de mas.
        declarados = {(clase, nombre) for clase, lista in permitidos.items() for nombre in lista}
        declarados |= {(etiqueta, nombre) for etiqueta, lista in self.NO_INTERVIENE.items() for nombre in lista}
        self.assertEqual(declarados - usados, set())

    def test_logicos_y_textos_contrarios(self):
        # Ningun dato declarado al reves o vacio mejora: cada cambio deja de dar CUMPLE, salvo zona_critica = false
        # y las fuentes, que son texto libre.
        siguen = set()
        for etiqueta, variante in VARIANTES.items():
            for ruta, valor in self.hojas(variante):
                if isinstance(valor, bool):
                    r = vm.verificar(self.cambiar(variante, ruta, not valor))
                    if r["veredicto"] == "CUMPLE":
                        siguen.add(self.nombre(ruta))
                elif isinstance(valor, str) and ruta[-1] != "id" and self.nombre(ruta) not in self.NO_INTERVIENE.get(etiqueta, {}):
                    self.assertNotEqual(vm.verificar(self.cambiar(variante, ruta, "  "))["veredicto"], "CUMPLE", ruta)
        # continuo/unica en el muro bajo no intervienen (hw/lw < 2 y metodo por esfuerzo), y ese muro
        # resiste tambien con phi = 0.60. El nivel de NIVEL queda fuera de la altura confinada: alli no hace
        # falta elemento especial lo haya pedido o no la seccion critica.
        self.assertEqual(siguen - {"sin_elemento.zona_critica", "alcance.continuo_base_a_tope",
                                   "alcance.seccion_critica_unica", "cortante.Vn_menor_que_cortante_de_Mn",
                                   "nivel.elemento_especial_en_seccion_critica"}, set())
        dentro = con(NIVEL, nivel__cota=3.0, nivel__Mu=24000.0, nivel__Vu=1400.0, cortante__VuEh=1400.0,
                     borde=dict(BASE["borde"]))
        self.assertEqual(vm.verificar(dentro)["veredicto"], "CUMPLE")
        self.assertNotEqual(vm.verificar(con(dentro, nivel__elemento_especial_en_seccion_critica=False))["veredicto"],
                            "CUMPLE")
        self.assertNotEqual(vm.verificar(con(cortante__Vn_menor_que_cortante_de_Mn=True))["veredicto"], "CUMPLE")
        for clave in ("continuo_base_a_tope", "seccion_critica_unica"):
            self.assertNotEqual(vm.verificar(con(**{"alcance__" + clave: False}))["veredicto"], "CUMPLE")


if __name__ == "__main__":
    unittest.main()
