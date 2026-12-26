"""Pruebas de comun.py, sobre todo del rechazo de números mal formados."""
import unittest

from comun import a_numero, normalizar, normalizar_unidad


class PruebasANumero(unittest.TestCase):
    def test_numeros_bien_formados(self):
        self.assertAlmostEqual(a_numero("2,500.50"), 2500.5)
        self.assertAlmostEqual(a_numero("1,234,567"), 1234567.0)
        self.assertAlmostEqual(a_numero("RD$ 1,200"), 1200.0)
        self.assertAlmostEqual(a_numero("-2,500.50"), -2500.5)
        self.assertAlmostEqual(a_numero(".5"), 0.5)
        self.assertAlmostEqual(a_numero("1.234,50", ","), 1234.5)
        self.assertAlmostEqual(a_numero("1.234.567", ","), 1234567.0)
        self.assertAlmostEqual(a_numero("1234,56", ","), 1234.56)
        self.assertAlmostEqual(a_numero(3), 3.0)

    def test_miles_mal_agrupados_no_son_numeros(self):
        # Con decimal '.', una coma seguida de menos o más de 3 dígitos es ambigua.
        self.assertIsNone(a_numero("12,50"))
        self.assertIsNone(a_numero("1.234,56"))
        self.assertIsNone(a_numero("1,2,3"))
        self.assertIsNone(a_numero("1,23,456"))
        self.assertIsNone(a_numero("1234,56"))
        self.assertIsNone(a_numero("12.50", ","))
        self.assertIsNone(a_numero("1,234.56", ","))

    def test_espacios_dentro_del_numero_no_son_numeros(self):
        self.assertIsNone(a_numero("12 50"))
        self.assertIsNone(a_numero("1 234.50"))

    def test_otras_entradas_invalidas(self):
        self.assertIsNone(a_numero("consultar"))
        self.assertIsNone(a_numero(True))
        self.assertIsNone(a_numero(None))
        self.assertIsNone(a_numero("1.2.3"))
        self.assertIsNone(a_numero("1,234.5.6"))

    def test_normalizar(self):
        self.assertEqual(normalizar("  CERÁMICA m² "), "ceramica m2")
        self.assertEqual(normalizar_unidad("M². "), "m2")


if __name__ == "__main__":
    unittest.main()
