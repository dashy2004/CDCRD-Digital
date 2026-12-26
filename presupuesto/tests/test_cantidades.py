"""Pruebas de cantidades.py. Todos los datos son inventados y viven en un directorio temporal."""
import contextlib
import io
import json
import os
import tempfile
import unittest

from openpyxl import Workbook, load_workbook

import cantidades

P2_POR_M2 = 10.763910416709722

CONFIG = {
    "tablas": {
        "columna_codigo": "Código de partida",
        "columna_unidad": "Unidad",
        "columna_cantidad": "Cantidad",
    },
    "libro": {
        "hoja": "Presupuesto",
        "fila_inicial": 3,
        "columna_codigo": "A",
        "columna_unidad": "C",
        "columna_cantidad": "D",
    },
}

FILAS_LIBRO = [
    ["P-01", "Muro inventado", "m2", None, 10],
    ["P-02", "Piso inventado", "p2", 5, 20],
    ["P-03", "Relleno inventado", "m3", None, 30],
    ["P-04", "Zócalo inventado", "ml", None, 40],
    ["P-05", "Puerta inventada", "und", None, 50],
    ["P-06", "Partida con fórmula", "m2", "=1+1", 60],
    ["P-07", "Partida sin tabla", "m2", 7, 70],
    [None, "Subtítulo sin código", None, None, None],
    ["P-08", "Partida en otra unidad", "m3", 8, 80],
]


def crear_libro(ruta, filas=FILAS_LIBRO):
    libro = Workbook()
    hoja = libro.active
    hoja.title = "Presupuesto"
    hoja.append(["Presupuesto inventado"])
    hoja.append(["Código", "Descripción", "Ud", "Cantidad", "Precio", "Importe"])
    for numero, fila in enumerate(filas, 3):
        hoja.append(fila + [f"=D{numero}*E{numero}"])
    libro.create_sheet("Otra")["A1"] = "no se toca"
    libro.save(ruta)


TABLA_MUROS = (
    "Tabla de planificación de muros\t\t\t\n"
    "Tipo\tCódigo de partida\tUnidad\tCantidad\n"
    "\t\t\t\n"
    "Muro A\tP-01\tm²\t12.50 m²\n"
    "Muro B\tP-01\t\t7.50 m²\n"
    "Piso A\tP-02\tm²\t10.00 m²\n"
    "Muro C\tP-06\tm²\t3.00 m²\n"
    "Muro D\tX-99\tm²\t4.00 m²\n"
    "Muro E\t\tm²\t9.00 m²\n"
    "Muro F\tP-08\tm²\t2.00 m²\n"
    "Total general: 7\t\t\t48.00 m²\n"
)

TABLA_VARIOS = (
    "Tipo,Código de partida,Unidad,Cantidad\n"
    'Relleno,P-03,m³,"1,234.50 m³"\n'
    "Zócalo,P-04,m,15.25\n"
    "Zócalo,P-04,ml,4.75\n"
    "Puerta,P-05,,3\n"
    "Puerta,P-05,und,2\n"
    "Puerta,P-05,und,varias\n"
)


class BaseCantidades(unittest.TestCase):
    def setUp(self):
        temporal = tempfile.TemporaryDirectory()
        self.addCleanup(temporal.cleanup)
        self.dir = temporal.name
        self.libro = os.path.join(self.dir, "presupuesto.xlsx")
        self.salida = os.path.join(self.dir, "presupuesto con cantidades.xlsx")
        crear_libro(self.libro)
        self.muros = self.escribir("muros.txt", TABLA_MUROS, "utf-16")
        self.varios = self.escribir("varios.csv", TABLA_VARIOS, "utf-8-sig")

    def escribir(self, nombre, texto, codificacion):
        ruta = os.path.join(self.dir, nombre)
        with open(ruta, "w", encoding=codificacion, newline="") as archivo:
            archivo.write(texto)
        return ruta

    def valores(self, ruta=None):
        libro = load_workbook(ruta or self.salida)
        hoja = libro["Presupuesto"]
        datos = {hoja.cell(f, 1).value: hoja.cell(f, 4).value for f in range(3, hoja.max_row + 1)}
        libro.close()
        return datos


class PruebasLectura(BaseCantidades):
    def test_separa_numero_y_unidad(self):
        self.assertEqual(cantidades.separar_cantidad("12.50 m²"), (12.5, "m²"))
        self.assertEqual(cantidades.separar_cantidad("1,234.50 m³"), (1234.5, "m³"))
        self.assertEqual(cantidades.separar_cantidad("1.234,50 m", ","), (1234.5, "m"))
        self.assertEqual(cantidades.separar_cantidad("3"), (3.0, ""))
        self.assertEqual(cantidades.separar_cantidad(4.5), (4.5, ""))
        self.assertEqual(cantidades.separar_cantidad("varias"), (None, ""))
        self.assertEqual(cantidades.separar_cantidad(""), (None, ""))

    def test_convierte_unidades(self):
        self.assertAlmostEqual(cantidades.convertir(1, "m²", "P2"), P2_POR_M2)
        self.assertAlmostEqual(cantidades.convertir(P2_POR_M2, "pie2", "m2"), 1.0)
        self.assertAlmostEqual(cantidades.convertir(2, "m", "ML"), 2.0)
        self.assertAlmostEqual(cantidades.convertir(2, "Unidad", "und"), 2.0)
        self.assertAlmostEqual(cantidades.convertir(2, "saco", "Saco"), 2.0)
        self.assertIsNone(cantidades.convertir(2, "m2", "m3"))
        self.assertIsNone(cantidades.convertir(2, "saco", "m3"))

    def test_unidades_extra_de_la_configuracion(self):
        extra = cantidades.tabla_unidades({"yd3": ["volumen", 0.764554857984]})
        self.assertAlmostEqual(cantidades.convertir(1, "yd3", "m3", extra), 0.764554857984)

    def test_lee_utf16_con_titulo_totales_y_filas_sin_codigo(self):
        lectura = cantidades.leer_tabla(self.muros, CONFIG["tablas"])
        self.assertEqual(len(lectura["filas"]), 6)
        self.assertEqual(lectura["filas"][0]["codigo"], "P-01")
        self.assertEqual(lectura["filas"][0]["linea"], 4)
        self.assertAlmostEqual(lectura["filas"][0]["cantidad"], 12.5)
        self.assertEqual(lectura["filas"][0]["unidad"], "m²")
        self.assertEqual(len(lectura["filas_sin_codigo"]), 1)
        self.assertEqual(lectura["filas_sin_codigo"][0]["linea"], 9)
        self.assertEqual(lectura["filas_de_total"], 1)

    def test_tabla_sin_las_columnas_es_error(self):
        ruta = self.escribir("mala.csv", "a,b\n1,2\n", "utf-8")
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.leer_tabla(ruta, CONFIG["tablas"])


class PruebasVolcado(BaseCantidades):
    def setUp(self):
        super().setUp()
        self.informe = cantidades.volcar(CONFIG, [self.muros, self.varios], self.libro, self.salida)

    def test_suma_por_codigo_y_convierte_a_la_unidad_de_la_partida(self):
        valores = self.valores()
        self.assertAlmostEqual(valores["P-01"], 20.0)
        self.assertAlmostEqual(valores["P-02"], round(10 * P2_POR_M2, 6))
        self.assertAlmostEqual(valores["P-03"], 1234.5)
        self.assertAlmostEqual(valores["P-04"], 20.0)
        escritas = {e["codigo"]: e for e in self.informe["escritas"]}
        self.assertEqual(escritas["P-01"]["celda"], "D3")
        self.assertEqual(escritas["P-02"]["anterior"], 5)
        self.assertEqual(len(escritas), 4)

    def test_una_suma_parcial_no_se_escribe_y_se_informa(self):
        # P-05 tiene filas buenas y una fila no numérica: su suma sería parcial.
        self.assertIsNone(self.valores()["P-05"])
        parciales = self.informe["sumas_parciales_no_escritas"]
        self.assertEqual([(p["codigo"], p["cantidad"]) for p in parciales], [("P-05", 5.0)])

    def test_no_toca_el_libro_de_entrada_ni_lo_demas(self):
        originales = self.valores(self.libro)
        self.assertIsNone(originales["P-01"])
        self.assertEqual(originales["P-02"], 5)
        libro = load_workbook(self.salida)
        self.assertEqual(libro["Otra"]["A1"].value, "no se toca")
        self.assertEqual(libro["Presupuesto"]["F3"].value, "=D3*E3")
        self.assertEqual(libro["Presupuesto"]["E3"].value, 10)
        libro.close()

    def test_no_pisa_formulas_y_las_reporta(self):
        self.assertEqual(self.valores()["P-06"], "=1+1")
        formulas = self.informe["formulas_no_pisadas"]
        self.assertEqual(len(formulas), 1)
        self.assertEqual(formulas[0]["celda"], "D8")
        self.assertAlmostEqual(formulas[0]["cantidad"], 3.0)

    def test_informa_codigos_sin_partida_y_partidas_sin_cantidad(self):
        sin_partida = self.informe["codigos_sin_partida"]
        self.assertEqual([c["codigo"] for c in sin_partida], ["X-99"])
        self.assertEqual(sin_partida[0]["cantidades"], {"m2": 4.0})
        self.assertEqual([p["codigo"] for p in self.informe["partidas_sin_cantidad"]], ["P-07", "P-08"])
        self.assertEqual(self.valores()["P-07"], 7)

    def test_informa_unidades_incompatibles_y_no_las_suma(self):
        incompatibles = self.informe["unidades_incompatibles"]
        self.assertEqual(len(incompatibles), 1)
        self.assertEqual(incompatibles[0]["codigo"], "P-08")
        self.assertEqual(incompatibles[0]["unidad_partida"], "m3")
        self.assertEqual(incompatibles[0]["linea"], 10)
        self.assertEqual(self.valores()["P-08"], 8)

    def test_informa_filas_sin_codigo_cantidades_no_numericas_y_unidades_asumidas(self):
        self.assertEqual(len(self.informe["filas_sin_codigo"]), 1)
        self.assertEqual(self.informe["filas_sin_codigo"][0]["tabla"], "muros.txt")
        self.assertEqual(len(self.informe["cantidades_no_numericas"]), 1)
        self.assertEqual(self.informe["cantidades_no_numericas"][0]["codigo"], "P-05")
        asumidas = self.informe["unidades_asumidas"]
        self.assertEqual([(a["codigo"], a["linea"]) for a in asumidas], [("P-05", 5)])


class PruebasErrores(BaseCantidades):
    def test_codigo_repetido_en_el_libro_es_error_y_no_escribe(self):
        crear_libro(self.libro, FILAS_LIBRO + [["P-01", "Repetida", "m2", None, 1]])
        with self.assertRaises(cantidades.ErrorCantidades) as contexto:
            cantidades.volcar(CONFIG, [self.muros], self.libro, self.salida)
        self.assertIn("P-01", str(contexto.exception))
        self.assertFalse(os.path.exists(self.salida))

    def test_la_salida_no_puede_ser_el_libro_de_entrada(self):
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.volcar(CONFIG, [self.muros], self.libro, self.libro)
        if os.path.exists(self.libro.upper()):  # solo donde el sistema no distingue mayúsculas
            with self.assertRaises(cantidades.ErrorCantidades):
                cantidades.volcar(CONFIG, [self.muros], self.libro, self.libro.upper())

    def test_la_salida_conserva_la_extension_del_libro(self):
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.volcar(CONFIG, [self.muros], self.libro, self.salida[:-5] + ".xlsm")

    def test_tabla_binaria_o_truncada_es_error(self):
        ruta = os.path.join(self.dir, "binaria.txt")
        with open(ruta, "wb") as archivo:
            archivo.write(b"\xff\xfeA\x00B")  # UTF-16 con BOM y longitud impar
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.leer_tabla(ruta, CONFIG["tablas"])

    def test_configuracion_mal_tipada_es_error(self):
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.tabla_unidades({"saco": ["peso", 0]})
        mala = {"tablas": CONFIG["tablas"], "libro": dict(CONFIG["libro"], fila_inicial="dos")}
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.volcar(mala, [self.muros], self.libro, self.salida)
        mala = {"tablas": CONFIG["tablas"], "libro": dict(CONFIG["libro"], decimales="dos")}
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.volcar(mala, [self.muros], self.libro, self.salida)

    def test_celda_combinada_no_se_escribe_y_se_informa(self):
        libro = load_workbook(self.libro)
        libro["Presupuesto"].merge_cells("D5:D6")  # P-03 es la esquina; P-04 queda combinada
        libro.save(self.libro)
        libro.close()
        informe = cantidades.volcar(CONFIG, [self.varios], self.libro, self.salida)
        combinadas = informe["celdas_combinadas"]
        self.assertEqual([c["codigo"] for c in combinadas], ["P-04"])
        self.assertAlmostEqual(self.valores()["P-03"], 1234.5)

    def test_tabla_con_punto_y_coma(self):
        ruta = self.escribir(
            "pyc.csv", "Tipo;Código de partida;Unidad;Cantidad\nRelleno;P-03;m³;1,234.50 m³\n", "utf-8"
        )
        lectura = cantidades.leer_tabla(ruta, CONFIG["tablas"])
        self.assertAlmostEqual(lectura["filas"][0]["cantidad"], 1234.5)

    def test_no_sobrescribe_una_salida_existente_sin_permiso(self):
        cantidades.volcar(CONFIG, [self.muros], self.libro, self.salida)
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.volcar(CONFIG, [self.muros], self.libro, self.salida)
        cantidades.volcar(CONFIG, [self.muros], self.libro, self.salida, sobrescribir=True)

    def test_hoja_inexistente_o_configuracion_incompleta_es_error(self):
        mala = {"tablas": CONFIG["tablas"], "libro": dict(CONFIG["libro"], hoja="No existe")}
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.volcar(mala, [self.muros], self.libro, self.salida)
        with self.assertRaises(cantidades.ErrorCantidades):
            cantidades.volcar({"tablas": CONFIG["tablas"]}, [self.muros], self.libro, self.salida)


class PruebasCli(BaseCantidades):
    def ejecutar(self, argumentos):
        salida = io.StringIO()
        with contextlib.redirect_stdout(salida), contextlib.redirect_stderr(io.StringIO()):
            codigo = cantidades.main(argumentos)
        return codigo, salida.getvalue()

    def test_cli_escribe_la_copia_y_el_informe(self):
        config = os.path.join(self.dir, "config.json")
        with open(config, "w", encoding="utf-8") as archivo:
            json.dump(CONFIG, archivo, ensure_ascii=False)
        informe = os.path.join(self.dir, "informe.json")
        codigo, salida = self.ejecutar(
            ["--config", config, "--libro", self.libro, "--salida", self.salida,
             "--informe", informe, self.muros, self.varios]
        )
        self.assertEqual(codigo, 0)
        self.assertIn("X-99", salida)
        self.assertAlmostEqual(self.valores()["P-01"], 20.0)
        with open(informe, encoding="utf-8") as archivo:
            self.assertEqual(len(json.load(archivo)["escritas"]), 4)

    def test_cli_no_escribe_el_informe_sobre_los_archivos_del_volcado(self):
        config = os.path.join(self.dir, "config.json")
        with open(config, "w", encoding="utf-8") as archivo:
            json.dump(CONFIG, archivo)
        codigo, _ = self.ejecutar(
            ["--config", config, "--libro", self.libro, "--salida", self.salida,
             "--informe", self.libro, self.muros]
        )
        self.assertEqual(codigo, 2)
        self.assertFalse(os.path.exists(self.salida))
        load_workbook(self.libro).close()  # el libro sigue siendo un xlsx legible

    def test_cli_devuelve_2_si_hay_error(self):
        config = os.path.join(self.dir, "config.json")
        with open(config, "w", encoding="utf-8") as archivo:
            json.dump(CONFIG, archivo)
        codigo, _ = self.ejecutar(
            ["--config", config, "--libro", self.libro, "--salida", self.libro, self.muros]
        )
        self.assertEqual(codigo, 2)


if __name__ == "__main__":
    unittest.main()
