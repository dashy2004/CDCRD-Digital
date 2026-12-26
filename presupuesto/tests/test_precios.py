"""Pruebas de precios.py. Todos los datos son inventados y viven en un directorio temporal."""
import contextlib
import csv
import datetime
import io
import json
import os
import tempfile
import unittest

from openpyxl import Workbook

import precios


def crear_libro_materiales(ruta):
    libro = Workbook()
    hoja = libro.active
    hoja.title = "Materiales"
    hoja.append(["Código", "Descripción", "Unidad", "Sin ITBIS", "ITBIS", "Con ITBIS"])
    hoja.append(["M-001", "Cemento gris tipo portland", "Funda", 100.0, 18.0, 118.0])
    hoja.append(["M-002", "Arena lavada de río", "m³", 1000, 180, 1180])
    hoja.append(["M-003", "Bloque de hormigón de 6 pulgadas", "Und", "consultar", None, None])
    hoja.append([None, None, None, None, None, None])
    hoja.append(["M-005", "Varilla corrugada de 3/8", "qq", "2,500.50", None, 2950.59])
    hoja.append(["M-006", "Cerámica de piso económica", "M2", 400, None, 472])
    libro.save(ruta)


def crear_libro_mano_de_obra(ruta):
    libro = Workbook()
    hoja = libro.active
    hoja.title = "MO"
    hoja.append(["Listado inventado de mano de obra"])
    hoja.append(["Descripción", "Ud", "Precio"])
    hoja.append(["Colocación de cerámica en piso", "m2", 250])
    hoja.append(["Excavación a mano", "m3", 800])
    hoja.append(["Pintura (exenta)", "m2", True])
    hoja.append(["Mortero (precio en texto europeo)", "m2", "801,50"])
    hoja["E2"] = datetime.date(2001, 3, 4)
    libro.save(ruta)


class BaseConLibros(unittest.TestCase):
    def setUp(self):
        temporal = tempfile.TemporaryDirectory()
        self.addCleanup(temporal.cleanup)
        self.dir = temporal.name
        crear_libro_materiales(os.path.join(self.dir, "materiales.xlsx"))
        crear_libro_mano_de_obra(os.path.join(self.dir, "mano de obra.xlsx"))
        self.config = {
            "fuentes": [
                {
                    "nombre": "materiales",
                    "archivo": "materiales.xlsx",
                    "hoja": "Materiales",
                    "fecha": "2001-02-03",
                    "fila_inicial": 2,
                    "columnas": {
                        "codigo": "A",
                        "descripcion": "B",
                        "unidad": "C",
                        "precio_sin_itbis": "D",
                        "precio_con_itbis": "F",
                    },
                },
                {
                    "nombre": "mano de obra",
                    "archivo": "mano de obra.xlsx",
                    "hoja": "MO",
                    "fecha": "2001-03-04",
                    "fila_inicial": 3,
                    "tasa_itbis": 0.18,
                    "columnas": {"descripcion": "A", "unidad": "B", "precio_sin_itbis": "C"},
                },
            ]
        }
        self.ruta_config = os.path.join(self.dir, "config.json")
        with open(self.ruta_config, "w", encoding="utf-8") as archivo:
            json.dump(self.config, archivo, ensure_ascii=False)


class PruebasIndice(BaseConLibros):
    def setUp(self):
        super().setUp()
        self.indice = precios.cargar_indice(self.config, self.dir)

    def test_no_indexa_filas_sin_precio_numerico(self):
        descripciones = [registro["descripcion"] for registro in self.indice]
        self.assertEqual(len(self.indice), 6)
        self.assertNotIn("Bloque de hormigón de 6 pulgadas", descripciones)
        self.assertNotIn("Pintura (exenta)", descripciones)

    def test_busca_sin_distinguir_mayusculas_ni_acentos(self):
        resultados = precios.buscar(self.indice, "CEMENTO Gris")
        self.assertEqual(len(resultados), 1)
        self.assertEqual(precios.buscar(self.indice, "ceramica")[0]["fila"], 7)
        self.assertEqual(len(precios.buscar(self.indice, "cerámica")), 2)

    def test_exige_todas_las_palabras(self):
        self.assertEqual(precios.buscar(self.indice, "cemento blanco"), [])
        self.assertEqual(len(precios.buscar(self.indice, "piso ceramica")), 2)

    def test_resultado_trae_el_rastro_completo(self):
        resultado = precios.buscar(self.indice, "cemento")[0]
        self.assertEqual(resultado["archivo"], "materiales.xlsx")
        self.assertEqual(resultado["hoja"], "Materiales")
        self.assertEqual(resultado["fila"], 2)
        self.assertEqual(resultado["celda"], "D2")
        self.assertEqual(resultado["fecha"], "2001-02-03")
        self.assertEqual(resultado["codigo"], "M-001")
        self.assertEqual(resultado["unidad"], "Funda")
        self.assertAlmostEqual(resultado["precio_sin_itbis"], 100.0)
        self.assertAlmostEqual(resultado["itbis"], 18.0)
        self.assertAlmostEqual(resultado["precio_con_itbis"], 118.0)

    def test_fila_vacia_no_corre_la_numeracion(self):
        resultado = precios.buscar(self.indice, "varilla")[0]
        self.assertEqual(resultado["celda"], "D6")
        self.assertAlmostEqual(resultado["precio_sin_itbis"], 2500.50)
        self.assertAlmostEqual(resultado["itbis"], 450.09)

    def test_filtra_por_unidad_normalizada(self):
        resultados = precios.buscar(self.indice, "ceramica", unidad="m²")
        self.assertEqual(len(resultados), 2)
        self.assertEqual(precios.buscar(self.indice, "ceramica", unidad="m3"), [])
        self.assertEqual(len(precios.buscar(self.indice, "", unidad="M3")), 2)

    def test_calcula_itbis_con_la_tasa_de_la_fuente(self):
        resultado = precios.buscar(self.indice, "excavacion")[0]
        self.assertEqual(resultado["celda"], "C4")
        self.assertAlmostEqual(resultado["itbis"], 144.0)
        self.assertAlmostEqual(resultado["precio_con_itbis"], 944.0)

    def test_columna_de_itbis_en_lugar_de_precio_con_itbis(self):
        fuente = dict(self.config["fuentes"][0])
        fuente["columnas"] = {"descripcion": "B", "unidad": "C", "precio_sin_itbis": "D", "itbis": "E"}
        indice = precios.cargar_indice({"fuentes": [fuente]}, self.dir)
        arena = precios.buscar(indice, "arena")[0]
        self.assertAlmostEqual(arena["precio_con_itbis"], 1180.0)
        self.assertIsNone(precios.buscar(indice, "varilla")[0]["itbis"])

    def test_configuracion_incompleta_es_error(self):
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": [{"archivo": "materiales.xlsx"}]}, self.dir)
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": []}, self.dir)

    def test_configuracion_mal_tipada_es_error(self):
        fuente = dict(self.config["fuentes"][0], fila_inicial="dos")
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": [fuente]}, self.dir)
        fuente = dict(self.config["fuentes"][1], tasa_itbis="0.18")
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": [fuente]}, self.dir)
        fuente = dict(self.config["fuentes"][1], tasa_itbis=18)
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": [fuente]}, self.dir)
        fuente = dict(self.config["fuentes"][0], columnas=["A", "B"])
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": [fuente]}, self.dir)

    def test_un_precio_con_miles_mal_agrupados_no_se_indexa(self):
        self.assertEqual(precios.buscar(self.indice, "mortero"), [])

    def test_hoja_o_archivo_inexistente_es_error(self):
        fuente = dict(self.config["fuentes"][0], hoja="No existe")
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": [fuente]}, self.dir)
        fuente = dict(self.config["fuentes"][0], archivo="no_existe.xlsx")
        with self.assertRaises(precios.ErrorPrecios):
            precios.cargar_indice({"fuentes": [fuente]}, self.dir)


class PruebasAuditoria(BaseConLibros):
    def test_verificar_celda_coincide(self):
        resultado = precios.verificar_celda("materiales.xlsx", "Materiales", "D3", 1000, base=self.dir)
        self.assertTrue(resultado["coincide"])
        self.assertAlmostEqual(resultado["encontrado"], 1000.0)

    def test_verificar_celda_no_coincide(self):
        resultado = precios.verificar_celda("materiales.xlsx", "Materiales", "D3", 999.5, base=self.dir)
        self.assertFalse(resultado["coincide"])
        self.assertAlmostEqual(resultado["diferencia"], 0.5)

    def test_verificar_celda_respeta_tolerancia(self):
        ruta = os.path.join(self.dir, "materiales.xlsx")
        self.assertTrue(precios.verificar_celda(ruta, "Materiales", "$F$2", 118.004)["coincide"])
        self.assertFalse(precios.verificar_celda(ruta, "Materiales", "F2", 118.02)["coincide"])
        self.assertTrue(precios.verificar_celda(ruta, "Materiales", "F2", 118.02, tolerancia=0.05)["coincide"])

    def test_celda_no_numerica_o_vacia_no_coincide(self):
        texto = precios.verificar_celda("materiales.xlsx", "Materiales", "D4", 10, base=self.dir)
        self.assertFalse(texto["coincide"])
        self.assertIn("no es numérica", texto["motivo"])
        vacia = precios.verificar_celda("materiales.xlsx", "Materiales", "Z99", 10, base=self.dir)
        self.assertFalse(vacia["coincide"])
        self.assertIsNone(vacia["encontrado"])

    def test_auditar_una_celda_de_texto_respeta_el_separador_decimal(self):
        fila = {"archivo": "mano de obra.xlsx", "hoja": "MO", "celda": "C6", "precio": "801,50"}
        con_coma = precios.auditar([fila], base=self.dir, separador_decimal=",")
        self.assertTrue(con_coma[0]["coincide"])
        self.assertAlmostEqual(con_coma[0]["encontrado"], 801.5)
        con_punto = precios.auditar([dict(fila, precio="801.50")], base=self.dir)
        self.assertFalse(con_punto[0]["coincide"])
        self.assertIn("no es numérica", con_punto[0]["motivo"])

    def test_auditar_varias_filas_y_errores(self):
        filas = [
            {"archivo": "materiales.xlsx", "hoja": "Materiales", "celda": "D7", "precio": "400"},
            {"archivo": "mano de obra.xlsx", "hoja": "MO", "celda": "C3", "precio": "251"},
            {"archivo": "materiales.xlsx", "hoja": "Otra", "celda": "D2", "precio": "1"},
            {"archivo": "falta.xlsx", "hoja": "X", "celda": "A1", "precio": "1"},
            {"archivo": "materiales.xlsx", "hoja": "Materiales", "celda": "D2", "precio": "cien"},
        ]
        resultados = precios.auditar(filas, base=self.dir)
        self.assertEqual([r["coincide"] for r in resultados], [True, False, False, False, False])
        self.assertIn("hoja", resultados[2]["motivo"])
        self.assertIn("archivo", resultados[3]["motivo"])
        self.assertIn("precio esperado", resultados[4]["motivo"])


class PruebasCli(BaseConLibros):
    def ejecutar(self, argumentos):
        salida = io.StringIO()
        with contextlib.redirect_stdout(salida), contextlib.redirect_stderr(io.StringIO()):
            codigo = precios.main(argumentos)
        return codigo, salida.getvalue()

    def test_buscar_en_json(self):
        codigo, salida = self.ejecutar(
            ["buscar", "--config", self.ruta_config, "ceramica", "piso", "--unidad", "m2", "--json"]
        )
        self.assertEqual(codigo, 0)
        datos = json.loads(salida)
        self.assertEqual({d["celda"] for d in datos}, {"D7", "C3"})

    def test_buscar_en_texto_muestra_la_celda(self):
        codigo, salida = self.ejecutar(["buscar", "--config", self.ruta_config, "arena"])
        self.assertEqual(codigo, 0)
        self.assertIn("materiales.xlsx", salida)
        self.assertIn("D3", salida)

    def escribir_csv(self, filas, delimitador=","):
        ruta = os.path.join(self.dir, "auditoria.csv")
        with open(ruta, "w", encoding="utf-8-sig", newline="") as archivo:
            escritor = csv.writer(archivo, delimiter=delimitador)
            escritor.writerow(["archivo", "hoja", "celda", "precio"])
            escritor.writerows(filas)
        return ruta

    def test_auditar_csv_todo_coincide(self):
        ruta = self.escribir_csv([["materiales.xlsx", "Materiales", "D2", "100"]])
        codigo, salida = self.ejecutar(["auditar", ruta])
        self.assertEqual(codigo, 0)
        self.assertIn("1 de 1", salida)

    def test_auditar_csv_con_diferencias_devuelve_1(self):
        ruta = self.escribir_csv(
            [["materiales.xlsx", "Materiales", "D2", "100"], ["mano de obra.xlsx", "MO", "C4", "801,5"]],
            delimitador=";",
        )
        codigo, salida = self.ejecutar(["auditar", ruta, "--separador-decimal", ","])
        self.assertEqual(codigo, 1)
        self.assertIn("1 de 2", salida)
        self.assertIn("C4", salida)

    def test_auditar_json_admite_celdas_con_fecha(self):
        ruta = self.escribir_csv([["mano de obra.xlsx", "MO", "E2", "1"]])
        codigo, salida = self.ejecutar(["auditar", ruta, "--json"])
        self.assertEqual(codigo, 1)
        datos = json.loads(salida)
        self.assertIn("no es numérica", datos[0]["motivo"])

    def test_auditar_csv_sin_columnas_devuelve_2(self):
        ruta = os.path.join(self.dir, "malo.csv")
        with open(ruta, "w", encoding="utf-8") as archivo:
            archivo.write("a,b\n1,2\n")
        codigo, _ = self.ejecutar(["auditar", ruta])
        self.assertEqual(codigo, 2)


if __name__ == "__main__":
    unittest.main()
