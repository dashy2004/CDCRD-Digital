# -*- coding: utf-8 -*-
"""Aviso informativo cuando el cortante asociado a Mn lo gobierna un caso con lambda mayor que LAMBDA_ALTA."""
import unittest
from unittest import mock

from base_muro import DOBLE_T, ELE, con, con_cortante, vm
import muro_especial_cortante_mn as cmn

INICIO = "El cortante asociado a Mn"
MN_30 = 43739.074                # Mn del sentido 1 con Pu = 5000 kN en el muro en L, kN m


def con_fila_del_30(lam):
    """ELE mas una combinacion de otra direccion: M_g = -6000 kN m y un M_E tal que lambda = (Mn + 6000)/M_E."""
    m_e = (MN_30 + 6000.0) / lam
    e = con(ELE)
    e["seccion_critica"]["combinaciones"].append(
        {"id": "30 %", "Pu": 5000.0, "Mu": m_e - 6000.0, "Mu_Eh": m_e, "Pu_Eh": 450.0, "Vu": 1500.0, "Vu_Eh": 1500.0})
    return e


def avisos(r):
    return [a for a in r["avisos"] if a.startswith(INICIO) and "mayor que 3" in a]


class LambdaAlta(unittest.TestCase):
    def test_criterio(self):
        self.assertEqual(cmn.LAMBDA_ALTA, 3.0)

    def test_justo_por_debajo_no_avisa(self):
        r = vm.verificar(con_fila_del_30(2.99))
        self.assertAlmostEqual(r["cortante"]["cortante_de_Mn_casos"][2]["lambda"], 2.99, places=4)
        self.assertTrue(r["cortante"]["cortante_de_Mn_casos"][2]["gobierna"])
        self.assertEqual(avisos(r), [])

    def test_justo_por_encima_avisa(self):
        r = vm.verificar(con_fila_del_30(3.01))
        texto = avisos(r)
        self.assertEqual(len(texto), 1)
        # El caso que gobierna, su lambda y su V = 1500 x 3.01 = 4515 kN; y el mayor con lambda <= 3: 2500.7 kN.
        self.assertEqual(texto[0], (
            "El cortante asociado a Mn lo gobierna 30 % con lambda = 3.01, mayor que 3 (criterio nuestro, no de "
            "norma), y V = 4515.0 kN. Su momento sismico en el plano del muro es pequeno (16524.6 kN m en el "
            "centroide) y hay que multiplicarlo mucho para llegar a Mn: el valor es conservador y se mantiene. "
            "Entre los casos con lambda <= 3 el mayor es 2500.7 kN (1.2D + L + E, ala comprimida)."))

    def test_el_aviso_no_cambia_nada_mas(self):
        con_aviso = vm.verificar(con_fila_del_30(3.01))
        with mock.patch.object(cmn, "LAMBDA_ALTA", 1e9):
            sin_aviso = vm.verificar(con_fila_del_30(3.01))
        self.assertEqual(avisos(sin_aviso), [])
        self.assertEqual([a for a in con_aviso["avisos"] if a not in avisos(con_aviso)], sin_aviso["avisos"])
        for clave in con_aviso:
            if clave != "avisos":
                self.assertEqual(con_aviso[clave], sin_aviso[clave], clave)

    def test_sin_aviso_la_salida_es_la_de_antes(self):
        # El ejemplo gobierna con lambda = 1.667: ni aviso ni cambio en el cortante asociado a Mn.
        r = vm.verificar(ELE)
        self.assertEqual(avisos(r), [])
        self.assertEqual(len(r["avisos"]), 4)
        self.assertEqual((r["cortante"]["cortante_de_Mn_kN"], r["cortante"]["cortante_de_Mn_contraste_kN"],
                          r["cortante"]["phi_exigente"], r["veredicto"]), (2500.683, 2611.015, 0.75, "CUMPLE"))

    def test_sin_ningun_caso_con_lambda_baja_lo_dice(self):
        # DOBLE_T: lambda = 6.08 y 5.40.
        texto = avisos(vm.verificar(DOBLE_T))
        self.assertEqual(len(texto), 1)
        self.assertIn("lo gobierna Pu + E con lambda = 6.08", texto[0])
        self.assertIn("V = 7299.4 kN", texto[0])
        self.assertTrue(texto[0].endswith("No hay ningun caso con lambda <= 3."))

    def test_el_contraste_cuando_es_el_que_decide_phi(self):
        # Fila del 30 % con lambda = 2.99 en el principal y 3.10 en el contraste, y 1.05 veces mas cortante:
        # principal 4709.3 kN < Vn = 4811.5 kN < contraste 4886.3 kN. Decide el contraste, con lambda > 3.
        r = vm.verificar(con_cortante(con_fila_del_30(2.99), 1.05))
        self.assertEqual(r["cortante"]["phi_exigente"], 0.6)
        self.assertTrue(any("lados distintos" in a for a in r["avisos"]))
        texto = avisos(r)
        self.assertEqual(len(texto), 1)
        self.assertTrue(texto[0].startswith("El cortante asociado a Mn del contraste con el axial creciente, que es "
                                            "el que decide phi, lo gobierna 30 % con lambda = 3.10, mayor que 3"))
        self.assertIn("V = 4886.3 kN", texto[0])
        self.assertIn("el mayor es 2741.6 kN (1.2D + L + E, ala comprimida)", texto[0])
        # Sin que decida (los dos bajo Vn), el contraste no avisa.
        self.assertEqual(avisos(vm.verificar(con_fila_del_30(2.99))), [])

    def test_un_solo_aviso_si_pasan_los_dos(self):
        r = vm.verificar(con_cortante(con_fila_del_30(3.01), 1.05))
        self.assertEqual(len(avisos(r)), 1)
        self.assertIn("lo gobierna 30 % con lambda = 3.01", avisos(r)[0])


if __name__ == "__main__":
    unittest.main()
