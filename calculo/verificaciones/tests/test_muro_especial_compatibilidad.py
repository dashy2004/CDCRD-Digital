# -*- coding: utf-8 -*-
"""Una entrada rectangular de la version anterior da los mismos numeros.

tests/datos/muro_especial_v1.json guarda seis entradas y la salida que daba el verificador antes de
la flexocompresion por franjas, las alas y la cota. Lo unico que cambia es lo que se pidio cambiar.
"""
import json
import unittest
from pathlib import Path

from base_muro import con, vm

ORO = json.loads((Path(__file__).resolve().parent / "datos" / "muro_especial_v1.json").read_text(encoding="utf-8"))
COTA, EXTERNA = "Cota de la seccion critica", "Flexocompresion (dato externo)"
NUEVAS = {COTA, "Flexocompresion", "Compresion axial maxima"}
CAMPOS = ("demanda", "capacidad", "unidad", "ratio", "estado", "clausula", "motivo", "lectura_favorable")


class MismosNumeros(unittest.TestCase):
    def test_cada_fila_anterior_sigue_igual(self):
        for nombre, caso in ORO.items():
            antes, ahora = caso["salida"], vm.verificar(caso["entrada"])
            filas = {c["chequeo"]: c for c in ahora["chequeos"]}
            for vieja in antes["chequeos"]:
                if nombre == "EQUILIBRIO" and vieja["chequeo"] == EXTERNA:
                    continue                                   # con el acero declarado ahora se calcula
                self.assertIn(vieja["chequeo"], filas, nombre)
                nueva = filas[vieja["chequeo"]]
                for campo in CAMPOS:
                    self.assertEqual(nueva.get(campo), vieja.get(campo), (nombre, vieja["chequeo"], campo))
                for clave, valor in vieja.get("detalle", {}).items():     # el detalle puede traer algo mas
                    self.assertEqual(nueva["detalle"][clave], valor, (nombre, vieja["chequeo"], clave))
            self.assertLessEqual(set(filas) - {c["chequeo"] for c in antes["chequeos"]}, NUEVAS, nombre)
            for bloque in ("geometria", "cortante", "borde"):
                for clave, valor in antes[bloque].items():
                    self.assertEqual(ahora[bloque][clave], valor, (nombre, bloque, clave))
            # Los avisos de antes siguen; los nuevos son contrastes que antes no se hacian.
            self.assertEqual([a for a in ahora["avisos"] if a in antes["avisos"]], antes["avisos"], nombre)
            for aviso in ahora["avisos"]:
                self.assertTrue(aviso in antes["avisos"] or aviso.startswith(("refuerzo.rho_", "La relacion demanda")),
                                (nombre, aviso))

    def test_contrastes_nuevos_sobre_las_entradas_de_antes(self):
        # BAJO: 2 capas de 12.7 mm cada 250 mm en 250 mm dan 0.00405 y se declaraba 0.0030: se dice.
        avisos = vm.verificar(ORO["BAJO"]["entrada"])["avisos"]
        self.assertEqual(len([a for a in avisos if a.startswith("refuerzo.rho_")]), 2)
        # EQUILIBRIO: con 3000 mm2 por extremo phi Mn = 18 898 kN m < Mu = 30 000; el dato externo decia 0.82.
        ahora = vm.verificar(ORO["EQUILIBRIO"]["entrada"])
        fila = next(c for c in ahora["chequeos"] if c["chequeo"] == "Flexocompresion")
        self.assertEqual(fila["estado"], "NO CUMPLE")
        self.assertAlmostEqual(fila["capacidad"], 18898.16, places=1)
        self.assertTrue(any(a.startswith("La relacion demanda") for a in ahora["avisos"]))

    def test_sin_cota_ya_no_hay_cumple(self):
        # Lo unico que pasa a faltar es la cota: las fuerzas de la seccion critica se toman en el arranque.
        for nombre, caso in ORO.items():
            ahora = vm.verificar(caso["entrada"])
            self.assertEqual(caso["salida"]["veredicto"], "CUMPLE", nombre)
            if nombre == "EQUILIBRIO":
                continue                                       # ademas, su flexocompresion calculada no alcanza
            self.assertEqual([c["chequeo"] for c in ahora["chequeos"] if c["estado"] != "CUMPLE"], [COTA], nombre)
            self.assertEqual(ahora["veredicto"], "INCOMPLETO", nombre)
            completa = con(caso["entrada"], muro__cota_arranque=-1.5, seccion_critica__cota=-1.5)
            self.assertEqual(vm.verificar(completa)["veredicto"], "CUMPLE", nombre)

    def test_con_el_acero_declarado_la_flexocompresion_se_calcula(self):
        ahora = vm.verificar(ORO["EQUILIBRIO"]["entrada"])
        nombres = [c["chequeo"] for c in ahora["chequeos"]]
        self.assertIn("Flexocompresion", nombres)
        self.assertNotIn(EXTERNA, nombres)
        self.assertTrue(ahora["seccion"]["calculada"])
        self.assertFalse(vm.verificar(ORO["BASE"]["entrada"])["seccion"]["calculada"])


if __name__ == "__main__":
    unittest.main()
