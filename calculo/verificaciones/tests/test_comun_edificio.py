# -*- coding: utf-8 -*-
"""Pruebas de la lectura de CSV y de la linea de comandos comunes."""

import contextlib
import io
import json
import tempfile
from pathlib import Path

from base_edificio import comun, unittest

import verificacion_evacuacion as ev


class Csv(unittest.TestCase):
    def setUp(self):
        temporal = tempfile.TemporaryDirectory()
        self.addCleanup(temporal.cleanup)
        self.carpeta = Path(temporal.name)

    def archivo(self, texto, nombre="t.csv"):
        ruta = self.carpeta / nombre
        ruta.write_text(texto, encoding="utf-8")
        return str(ruta)

    def leer(self, texto):
        return comun.leer_csv(self.archivo(texto), ("area_m2",), ("liso",))

    def test_separadores_y_tipos(self):
        esperado = [{"nombre": "01", "area_m2": 12.5, "liso": True}]
        self.assertEqual(self.leer("\ufeffnombre;area_m2;liso\n01;12,5;sí\n;;\n"), esperado)
        self.assertEqual(self.leer("nombre,area_m2,liso\n01,12.5,true\n"), esperado)
        self.assertEqual(self.leer("nombre,area_m2,liso\n01,,\n"), [{"nombre": "01"}])

    def test_errores(self):
        for texto in ("", "nombre,area_m2\n01,12,5\n", "nombre,area_m2\n01\n", "nombre;area_m2\n01;doce\n",
                      "nombre,liso\n01,quizas\n", "nombre;area_m2\n01;1,500\n", "nombre,nombre\n01,02\n"):
            with self.subTest(texto), self.assertRaises(comun.ErrorEntrada):
                self.leer(texto)

    def correr(self, *argumentos):
        fuera, error = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(fuera), contextlib.redirect_stderr(error):
            codigo = comun.ejecutar(list(argumentos), ev.verificar, "ayuda", "", ("recintos",), ev.NUMERICAS)
        return codigo, fuera.getvalue(), error.getvalue()

    def test_linea_de_comandos_con_csv_y_archivo_de_salida(self):
        entrada = self.archivo(json.dumps({
            "edificio": {"rociadores": True, "riesgo": "ordinario"},
            "niveles": [{"nombre": "PB", "grupo": "O", "recorrido_max_m": 20}],
            "salidas": [{"nivel": "PB", "nombre": s, "tipo": "puerta", "ancho_m": 1} for s in "AB"]}), "e.json")
        tabla = self.archivo("nivel;nombre;uso;area_m2\nPB;01;oficina;93,0\nPB;02;oficina;9,4\n")
        destino = self.carpeta / "s.json"
        codigo, _, _ = self.correr(entrada, "--csv", "recintos=" + tabla, "-o", str(destino))
        self.assertEqual(codigo, 0)
        self.assertEqual(json.loads(destino.read_text(encoding="utf-8"))["ocupantes"]["edificio"], 12)
        for malos in ((entrada, "--csv", "otra=x"), (entrada, "--csv"), (entrada, "--nada"), ("--texto",),
                      (entrada, "--csv", "recintos=" + str(self.carpeta / "no.csv"))):
            self.assertEqual(self.correr(*malos)[0], 2, malos)
        base = Path(entrada).read_text(encoding="utf-8")
        for texto in (base.replace("{", '{"id": NaN, ', 1), base.replace("{", '{"id": "\\ud800", ', 1),
                      base.replace("20", "9" * 5000), "[" * 100000):
            nulo = self.carpeta / "nulo.json"
            codigo, fuera, error = self.correr(self.archivo(texto, "roto.json"), "-o", str(nulo))
            self.assertEqual((codigo, fuera, nulo.exists()), (2, "", False), texto[:60])
            self.assertIn("ERROR DE ENTRADA", error)
        self.assertEqual((self.correr()[0], self.correr("--help")[0]), (2, 0))


if __name__ == "__main__":
    unittest.main()
