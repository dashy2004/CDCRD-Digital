# -*- coding: utf-8 -*-
"""Alcance y validacion de la entrada: ningun dato ausente o imposible termina en CUMPLE."""
import contextlib
import io
import json
import math
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from base_muro import BASE, BAJO, con, fila, vm

GUION = Path(vm.__file__).resolve()


def malformada(entrada):
    r = vm.verificar(entrada)
    return r["veredicto"] == "INCOMPLETO" and r["chequeos"][0]["chequeo"] == "Entrada" and len(r["chequeos"]) == 1


class Alcance(unittest.TestCase):
    def fuera(self, entrada, texto):
        r = vm.verificar(entrada)
        self.assertEqual(r["veredicto"], "INCOMPLETO")
        self.assertEqual([c["chequeo"] for c in r["chequeos"]], ["Alcance"])
        self.assertIn(texto, r["chequeos"][0]["motivo"])
        self.assertFalse(r["resumen"]["cumple_todo"])

    def test_machon_a_los_dos_lados_de_los_limites(self):
        # Tabla R18.10.1, p. 346: hw/lw >= 2 y lw/bw <= 6. Muro de 0.30 m: lw = 1.80 m da lw/bw = 6.
        self.fuera(con(muro__lw=1.80), "18.10.8")
        self.assertNotEqual(vm.verificar(con(muro__lw=1.81))["chequeos"][0]["chequeo"], "Alcance")
        # lw/bw = 5 y altura libre del segmento 2.99 m: hw/lw < 2, es muro. Con 3.00 m, machon.
        segmento = con(muro__lw=1.5, muro__hw=2.99, muro__hw_muro=30.0, muro__lw_muro=6.0)
        self.assertNotEqual(vm.verificar(segmento)["chequeos"][0]["chequeo"], "Alcance")
        self.fuera(con(segmento, muro__hw=3.0), "machon")

    def test_vigas_de_acople_alas_y_prefabricados(self):
        self.fuera(con(alcance__vigas_de_acople=True), "18.10.7")
        self.fuera(con(alcance__seccion_rectangular=False), "alas")
        self.fuera(con(alcance__vaciado_en_sitio=False), "18.11")

    def test_sin_declarar_el_alcance_no_se_revisa(self):
        for clave in ("vaciado_en_sitio", "seccion_rectangular", "vigas_de_acople"):
            self.fuera(con(**{"alcance__" + clave: None}), "declare alcance." + clave)
        sin = {k: v for k, v in BASE.items() if k != "alcance"}
        self.fuera(sin, "declare alcance")


class Validacion(unittest.TestCase):
    def test_no_finitos_textos_y_logicos(self):
        for malo in (math.nan, math.inf, -math.inf, "6.0", True, [6.0]):
            for ruta in ("muro__lw", "materiales__fc", "refuerzo__rho_t", "cortante__VuEh", "borde__c",
                         "borde__elemento__s", "seccion_critica__Pu", "flexocompresion__dc"):
                self.assertTrue(malformada(con(**{ruta: malo})), (ruta, malo))

    def test_negativos_y_ceros_donde_no_caben(self):
        for ruta in ("muro__lw", "muro__bw", "muro__hw", "muro__hn", "materiales__fc", "materiales__fy",
                     "refuerzo__s_l", "borde__c", "borde__elemento__l_be", "seccion_critica__Vu"):
            for malo in (0, -1.0):
                self.assertTrue(malformada(con(**{ruta: malo})), (ruta, malo))
        for ruta in ("refuerzo__rho_l", "cortante__VuEh", "borde__delta_u", "seccion_critica__Mu",
                     "borde__elemento__Ash1_mm2", "flexocompresion__dc"):
            self.assertTrue(malformada(con(**{ruta: -0.001})), ruta)

    def test_unidades_imposibles(self):
        casos = {"muro__lw": 6000.0,             # mm
                 "muro__bw": 30.0,               # cm
                 "materiales__fc": 280.0,        # kg/cm2
                 "materiales__fy": 4200.0,       # kg/cm2
                 "refuerzo__rho_t": 0.25,        # porcentaje
                 "refuerzo__s_t": 250.0,         # mm
                 "refuerzo__db": 12.7,           # mm
                 "borde__elemento__s": 100.0,    # mm
                 "borde__c": 1200.0,             # mm
                 "cortante__VuEh": 1.5e9,        # N
                 "materiales__lambda": 1.2}
        for ruta, valor in casos.items():
            r = vm.verificar(con(**{ruta: valor}))
            self.assertTrue(malformada(con(**{ruta: valor})), ruta)
            self.assertIn("unidades", r["chequeos"][0]["motivo"], ruta)

    def test_claves_desconocidas(self):
        for ruta in ("muro__Lw", "refuerzo__rho", "cortante__Vueh", "borde__elemento__lbe", "extra"):
            r = vm.verificar(con(**{ruta: 1.0}))
            self.assertTrue(malformada(con(**{ruta: 1.0})), ruta)
            self.assertIn("clave desconocida", r["chequeos"][0]["motivo"])

    def test_faltan_los_datos_basicos(self):
        for ruta in ("muro__lw", "muro__bw", "muro__hw", "materiales__fc", "materiales__fy", "materiales__fyt"):
            self.assertTrue(malformada(con(**{ruta: None})), ruta)
        for clave in ("muro", "materiales"):
            self.assertTrue(malformada({k: v for k, v in BASE.items() if k != clave}), clave)
        for malo in (None, [], "muro", 3):
            self.assertTrue(malformada(malo), malo)
        self.assertTrue(malformada(con(muro=[1, 2])))

    def test_incoherencias(self):
        self.assertTrue(malformada(con(muro__hw_muro=30.0)))                          # falta lw_muro
        self.assertTrue(malformada(con(muro__hw_muro=20.0, muro__lw_muro=6.0)))       # muro menor que el segmento
        self.assertTrue(malformada(con(muro__bw=0.5, muro__lw=0.4)))
        self.assertTrue(malformada(con(seccion_critica__Pu_min=7000.0)))              # mayor que Pu
        self.assertTrue(malformada(con(cortante__omega_v=1.6, cortante__omega_0=2.5)))
        self.assertTrue(malformada(con(refuerzo__capas=2.5)))
        self.assertTrue(malformada(con(refuerzo__capas=True)))
        self.assertTrue(malformada(con(cortante__analisis="estatico")))
        self.assertTrue(malformada(con(borde__metodo="otro")))
        self.assertTrue(malformada(con(alcance__vaciado_en_sitio="si")))
        self.assertTrue(malformada(con(cortante__fuente_Mn=5)))
        self.assertTrue(malformada(con(cortante__conjunto={"Ve_total": 100.0, "otros": []})))
        self.assertTrue(malformada(con(cortante__conjunto={"Ve_total": 100.0, "otros": [3]})))
        self.assertTrue(malformada(con(cortante__conjunto={"Ve_total": 100.0, "otros": [{"lw": 6.0}]})))

    def test_ningun_bloque_ausente_da_cumple(self):
        for clave in ("refuerzo", "cortante", "seccion_critica", "borde", "flexocompresion"):
            for base in (BASE, BAJO):
                sin = {k: v for k, v in base.items() if k != clave}
                self.assertEqual(vm.verificar(sin)["veredicto"], "INCOMPLETO", clave)

    def test_ningun_dato_ausente_da_cumple(self):
        # Se quita cada dato del ejemplo, uno por uno. Solo los que tienen valor por omision pueden seguir en CUMPLE:
        # la etiqueta y las cuantias, que se calculan con la barra, la separacion, las capas y el espesor.
        opcionales = {"id", "rho_l", "rho_t"}
        for seccion, datos in BASE.items():
            if not isinstance(datos, dict):
                continue
            for clave in datos:
                if clave in opcionales:
                    continue
                r = vm.verificar(con(**{seccion + "__" + clave: None}))
                self.assertNotEqual(r["veredicto"], "CUMPLE", seccion + "." + clave)
        for clave in BASE["borde"]["elemento"]:
            r = vm.verificar(con(**{"borde__elemento__" + clave: None}))
            self.assertNotEqual(r["veredicto"], "CUMPLE", clave)


class Flexocompresion(unittest.TestCase):
    def test_a_los_dos_lados_de_1(self):
        self.assertEqual(fila(vm.verificar(con(flexocompresion__dc=1.0)), "Flexocompresion")["estado"], "CUMPLE")
        self.assertEqual(vm.verificar(con(flexocompresion__dc=1.001))["veredicto"], "NO CUMPLE")

    def test_sin_fuente_no_se_acepta(self):
        for fuente in (None, "", "   "):
            self.assertEqual(fila(vm.verificar(con(flexocompresion__fuente=fuente)), "Flexocompresion")["estado"], "INCOMPLETO")


class Salida(unittest.TestCase):
    def test_contrato(self):
        r = vm.verificar(BASE)
        self.assertEqual(sorted(r), ["avisos", "borde", "chequeos", "cortante", "geometria", "id", "no_comprueba",
                                     "refuerzo", "resumen", "seccion", "veredicto"])
        for c in r["chequeos"]:
            self.assertTrue({"chequeo", "demanda", "capacidad", "unidad", "ratio", "estado", "clausula"} <= set(c), c)
            self.assertIn(c["estado"], ("CUMPLE", "NO CUMPLE", "INCOMPLETO"))
            self.assertRegex(c["clausula"], r"p\. \d+")
        self.assertEqual(r["resumen"]["ratio_maximo"], max(c["ratio"] for c in r["chequeos"] if c["ratio"] is not None))
        json.dumps(r)

    def test_el_estado_no_sale_del_valor_redondeado(self):
        # rho_l = 0.00249999 se imprime 0.0025 y no cumple.
        c = fila(vm.verificar(con(refuerzo__rho_l=0.00249999)), "Cuantia longitudinal distribuida")
        self.assertEqual((c["capacidad"], c["estado"]), (0.0025, "NO CUMPLE"))

    def test_la_tolerancia_solo_cubre_el_punto_flotante(self):
        self.assertTrue(vm.calculo.no_mayor(0.45 * 1000.0, 450.0))
        self.assertTrue(vm.calculo.no_mayor(0.1 + 0.2, 0.3))
        self.assertFalse(vm.calculo.no_mayor(450.001, 450.0))

    def test_no_compara_contra_una_ruta_local(self):
        for texto in json.dumps(vm.verificar(BASE)), Path(vm.__file__).read_text(encoding="utf-8"):
            self.assertNotIn("OneDrive", texto)
            self.assertNotIn(".pdf", texto)


class LineaDeOrdenes(unittest.TestCase):
    def correr(self, *args):
        return subprocess.run([sys.executable, str(GUION), *args], capture_output=True, text=True, encoding="utf-8",
                              timeout=60, check=False)

    def test_ejemplo_y_codigos_de_salida(self):
        ejemplo = GUION.parent / "ejemplos" / "muro_especial.json"
        self.assertEqual(dict(json.loads(ejemplo.read_text(encoding="utf-8")), id=BASE["id"]), BASE)
        p = self.correr(str(ejemplo))
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertEqual(json.loads(p.stdout)["veredicto"], "CUMPLE")
        self.assertEqual(self.correr().returncode, 2)
        self.assertEqual(self.correr("--test").returncode, 0)
        with tempfile.TemporaryDirectory() as carpeta:
            self.assertEqual(self.correr(str(Path(carpeta) / "no_existe.json")).returncode, 2)
            lista = Path(carpeta) / "lista.json"
            lista.write_text(json.dumps([BASE, con(flexocompresion=None)]), encoding="utf-8")
            salida = Path(carpeta) / "salida.json"
            p = self.correr(str(lista), "-o", str(salida))
            self.assertEqual(p.returncode, 1)
            self.assertEqual([r["veredicto"] for r in json.loads(salida.read_text(encoding="utf-8"))],
                             ["CUMPLE", "INCOMPLETO"])

    def test_en_el_mismo_proceso(self):
        ejemplo = str(GUION.parent / "ejemplos" / "muro_especial.json")
        with tempfile.TemporaryDirectory() as carpeta, contextlib.redirect_stdout(io.StringIO()) as salida:
            self.assertEqual(vm.main(["--test"]), 0)
            self.assertEqual(vm.main([]), 2)
            self.assertEqual(vm.main([ejemplo]), 0)
            self.assertEqual(vm.main([str(Path(carpeta) / "no_existe.json")]), 2)
            destino = Path(carpeta) / "salida.json"
            self.assertEqual(vm.main([ejemplo, "-o", str(destino)]), 0)
            self.assertEqual(json.loads(destino.read_text(encoding="utf-8"))["veredicto"], "CUMPLE")
        self.assertIn("autotest OK", salida.getvalue())


if __name__ == "__main__":
    unittest.main()
