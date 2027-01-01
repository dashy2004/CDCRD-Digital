# -*- coding: utf-8 -*-
"""Casos de borde que antes lanzaban una excepcion o dependian del repr de Python."""
import unittest

from base_muro import ELE, NIVEL, con, vm
import muro_especial_coherencia as coherencia
import muro_especial_cortante_mn as cmn


def caso(m_e, pu=1000.0):
    return {"origen": "C", "sentido": 1, "Pu": pu, "P_E": 0.0, "M_g": 0.0, "M_E": m_e, "V_g": 0.0, "V_E": 10.0,
            "Mn": None, "lambda": None, "V": None, "lambda_contraste": None, "V_contraste": None, "gobierna": False}


def flex(mn):
    """Seccion cuyo punto nominal del sentido 1 con Pu = 1000 kN tiene el Mn dado, en N mm."""
    return {"puntos": {1: {1000.0 * 1000.0: {"nominal": {"Mn": mn, "c": 100.0}}}}}


class CortanteDeMnSinLambda(unittest.TestCase):
    def test_momento_sismico_nulo_con_mn_negativo_no_divide(self):
        # Antes: 0 <= 0.01 x Mn era falso con Mn < 0 y se dividia entre cero.
        c = caso(0.0)
        self.assertIn("casi nulo", cmn._resolver(c, {}, {}, flex(-5e9), None))
        self.assertIsNone(c["lambda"])
        self.assertIsNone(c["V"])

    def test_casi_nulo_se_mide_contra_el_valor_absoluto_de_mn(self):
        self.assertIn("casi nulo", cmn._resolver(caso(40.0), {}, {}, flex(-5e9), None))
        self.assertIn("casi nulo", cmn._resolver(caso(0.0), {}, {}, flex(0.0), None))

    def test_mn_no_positivo_en_el_sentido_del_sismo_no_da_lambda(self):
        for mn in (0.0, -5e9):
            c = caso(4000.0)
            motivo = cmn._resolver(c, {}, {}, flex(mn), None)
            self.assertIn("Mn no es positivo", motivo, mn)
            self.assertEqual((c["lambda"], c["V"], c["V_contraste"]), (None, None, None))


class AlturaNula(unittest.TestCase):
    def test_sin_altura_sobre_la_seccion_no_se_divide(self):
        for altura in (0.0, -1e-15):
            motivo = coherencia._brazo("la seccion revisada", 1000.0, 100.0, altura)
            self.assertIn("no queda muro por encima de la seccion revisada", motivo)
        self.assertIsNone(coherencia._brazo("la seccion revisada", 1000.0, 100.0, None))
        self.assertIsNone(coherencia._brazo("la seccion revisada", 1000.0, 100.0, 10.0))


class IdDeCombinacion(unittest.TestCase):
    def test_una_lista_o_un_objeto_no_es_una_etiqueta(self):
        for malo in (["a"], {"a": 1}):
            e = con(ELE)
            e["seccion_critica"]["combinaciones"][0]["id"] = malo
            r = vm.verificar(e)
            self.assertEqual([c["chequeo"] for c in r["chequeos"]], ["Entrada"])
            self.assertEqual(r["chequeos"][0]["motivo"],
                             "Entrada malformada: combinaciones.id debe ser un texto o un numero")

    def test_textos_numeros_y_logicos_siguen_valiendo(self):
        for bueno in ("C1", 7, 2.5, True, None):
            e = con(ELE)
            e["seccion_critica"]["combinaciones"][0]["id"] = bueno
            self.assertNotEqual(vm.verificar(e)["chequeos"][0]["chequeo"], "Entrada", bueno)
        self.assertEqual(vm.verificar(NIVEL)["veredicto"], "CUMPLE")


if __name__ == "__main__":
    unittest.main()
