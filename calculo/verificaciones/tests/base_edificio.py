# -*- coding: utf-8 -*-
"""Apoyo de las pruebas: ruta de importacion, corpus y busqueda de filas."""

import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

CARPETA = Path(__file__).resolve().parents[1]
REPO = CARPETA.parents[1]
sys.path.insert(0, str(CARPETA))

import comun_edificio as comun  # noqa: E402


def filas(resultado, chequeo, elemento=None):
    return [c for c in resultado["chequeos"]
            if c["chequeo"] == chequeo and elemento in (None, c["elemento"])]


def estado(resultado, chequeo, elemento=None):
    encontradas = filas(resultado, chequeo, elemento)
    assert len(encontradas) == 1, (chequeo, elemento, encontradas)
    return encontradas[0]["estado"]


def plano(texto):
    """Sin espacios: el PDF parte palabras y cifras de forma distinta en cada pagina."""
    return re.sub(r"\s+", "", texto)


class CotejoCorpus:
    """Mezcla: cada limite cita una clausula que existe, en esa pagina y con ese texto."""

    limites = None

    def _limites(self):
        for clave, valor in comun.cargar_limites(self.limites)["limites"].items():
            hijos = valor.items() if clave == "recorrido" else [(clave, valor)]
            yield from hijos

    def test_limites_contra_el_corpus(self):
        documento = comun.cargar_limites(self.limites)
        corpus = {}
        for titulo in documento["titulos"]:
            ruta = REPO / "datos" / ("vol-%d" % documento["volumen"]) / ("T%02d.json" % titulo)
            datos = json.loads(ruta.read_text(encoding="utf-8-sig"))
            corpus.update({c["id"]: c for c in datos["clausulas"]})
        for clave, limite in self._limites():
            with self.subTest(clave):
                clausula = corpus[limite["clausula"]]
                self.assertTrue(set(limite["pagina_pdf"]) <= set(clausula["paginas"]) or
                                limite["corpus"] == "ausente")
                self.assertFalse(clausula["flags"]["vision_ok"], "actualice la nota de cotejo")
                if limite["corpus"] == "coincide":
                    for evidencia in limite["evidencia"]:
                        self.assertIn(plano(evidencia), plano(clausula["texto"]))


class LineaDeComandos:
    """Mezcla: codigos de salida y formatos del guion."""

    guion = ejemplo = None

    def correr(self, *argumentos):
        return subprocess.run([sys.executable, str(CARPETA / self.guion), *map(str, argumentos)],
                              capture_output=True, text=True, encoding="utf-8", timeout=60, check=False)

    def test_ejemplo_en_json_y_texto(self):
        ruta = CARPETA / "ejemplos" / self.ejemplo
        proceso = self.correr(ruta)
        self.assertEqual(proceso.returncode, 0, proceso.stderr)
        resultado = json.loads(proceso.stdout)
        self.assertEqual(resultado["veredicto"], comun.SIN_FALLOS)
        self.assertIn("No declara", resultado["alcance"])
        texto = self.correr(ruta, "--texto")
        self.assertIn("No comprueba:", texto.stdout)
        self.assertIn("p. ", texto.stdout)

    def test_errores_de_entrada_dan_codigo_2(self):
        with tempfile.TemporaryDirectory() as carpeta:
            malo = Path(carpeta) / "malo.json"
            for contenido in ("{", "[]", '{"no_existe": 1}'):
                malo.write_text(contenido, encoding="utf-8")
                proceso = self.correr(malo)
                self.assertEqual((proceso.returncode, proceso.stdout), (2, ""), contenido)
                self.assertIn("ERROR DE ENTRADA", proceso.stderr)
        self.assertEqual(self.correr("no-existe.json").returncode, 2)


__all__ = ["CotejoCorpus", "LineaDeComandos", "comun", "estado", "filas", "unittest"]
