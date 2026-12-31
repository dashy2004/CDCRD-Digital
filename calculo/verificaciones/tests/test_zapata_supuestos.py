# -*- coding: utf-8 -*-
"""Pruebas de verificacion_zapata: un bloque por fallo corregido, mas la simetria.

La resistencia a cortante en una direccion se prueba en test_zapata.py.

Uso: python -m unittest discover -s calculo/verificaciones/tests
"""

import contextlib
import io
import json
import sys
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from verificacion_zapata import main, verificar  # noqa: E402

CORTANTE = "Cortante en una direccion "
FLEXION = "Flexion direccion "


def entrada(**cambios):
    """Ejemplo del docstring sin momentos ultimos; `seccion__clave=valor` lo modifica."""
    base = {
        "id": "Z-1",
        "zapata": {"B": 2.20, "L": 2.20, "h": 0.45, "recubrimiento": 0.075, "db": 0.016},
        "columna": {"cx": 0.30, "cy": 0.30, "posicion": "interior"},
        "materiales": {"fc": 20.594, "fy": 411.9, "gamma_hormigon": 23.536, "db_columna": 0.01905},
        "suelo": {"sigma_adm": 200.0},
        "cargas": {"P_serv": 700.0, "Pu": 1000.0, "Mux": 0.0, "Muy": 0.0, "sismo_aplica": False},
    }
    for ruta, valor in cambios.items():
        seccion, clave = ruta.split("__")
        base[seccion][clave] = valor
    return base


def fila(resultado, prefijo):
    halladas = [c for c in resultado["chequeos"] if c["chequeo"].startswith(prefijo)]
    assert len(halladas) == 1, (prefijo, [c["chequeo"] for c in resultado["chequeos"]])
    return halladas[0]


def girar(e):
    """La misma zapata girada 90 grados: B<->L, cx<->cy, Mx<->My, acero X<->Y."""
    g = deepcopy(e)
    pares = [("zapata", "B", "L"), ("zapata", "As_provisto_X_mm2", "As_provisto_Y_mm2"),
             ("columna", "cx", "cy"), ("cargas", "Mux", "Muy"), ("cargas", "Mx_serv", "My_serv"),
             ("cargas", "Mx_serv_sismo", "My_serv_sismo")]
    for seccion, a, b in pares:
        g[seccion][a], g[seccion][b] = e[seccion].get(b), e[seccion].get(a)
    for seccion, clave in (("columna", "borde_perpendicular_a"), ("zapata", "capa_inferior")):
        if e[seccion].get(clave):
            g[seccion][clave] = {"X": "Y", "Y": "X"}[e[seccion][clave]]
    return g


class CortanteEnLasDosDirecciones(unittest.TestCase):
    """Fallo 1: solo se revisaba el volado en B."""

    def test_revisa_el_volado_largo_sin_importar_como_se_nombre(self):
        for b, l, largo, corto in ((1.2, 4.0, "Y", "X"), (4.0, 1.2, "X", "Y")):
            with self.subTest(B=b, L=l):
                r = verificar(entrada(zapata__B=b, zapata__L=l))
                # qu = 1000/4.8; d = 0.351 m (capa de arriba); volado critico = 1.85 - 0.351.
                self.assertAlmostEqual(fila(r, CORTANTE + largo)["demanda"],
                                       1000 / 4.8 * 1.2 * 1.499, places=3)
                self.assertAlmostEqual(fila(r, CORTANTE + corto)["demanda"],
                                       1000 / 4.8 * 4.0 * 0.099, places=3)
                self.assertEqual(fila(r, CORTANTE + largo)["estado"], "NO CUMPLE")
                self.assertEqual(fila(r, CORTANTE + corto)["estado"], "CUMPLE")
                self.assertEqual(r["resumen"]["estado"], "NO CUMPLE")

    def test_una_seccion_fuera_de_la_zapata_queda_incompleta_solo_en_ese_sentido(self):
        r = verificar(entrada(zapata__B=1.0, zapata__L=2.6))
        self.assertEqual(fila(r, CORTANTE + "X")["estado"], "INCOMPLETO")
        self.assertIsNotNone(fila(r, CORTANTE + "Y")["ratio"])


class PerimetroSegunPosicion(unittest.TestCase):
    """Fallo 2: b0 usaba cuatro lados en columnas de borde y de esquina."""

    D = 0.359     # promedio de las dos capas: 0.45 - 0.075 - 0.016

    def b0(self, **cambios):
        r = verificar(entrada(columna__cx=0.30, columna__cy=0.50, **cambios))
        return fila(r, "Punzonamiento")["detalle"]["b0_m"]

    def test_interior_cuatro_lados(self):
        self.assertAlmostEqual(self.b0(), 2 * (0.30 + self.D) + 2 * (0.50 + self.D), places=3)

    def test_borde_tres_lados_segun_el_eje_del_borde(self):
        d = self.D
        x = self.b0(columna__posicion="borde", columna__borde_perpendicular_a="X")
        y = self.b0(columna__posicion="borde", columna__borde_perpendicular_a="Y")
        self.assertAlmostEqual(x, 2 * (0.30 + d / 2) + (0.50 + d), places=3)
        self.assertAlmostEqual(y, 2 * (0.50 + d / 2) + (0.30 + d), places=3)

    def test_esquina_dos_lados(self):
        self.assertAlmostEqual(self.b0(columna__posicion="esquina"),
                               (0.30 + self.D / 2) + (0.50 + self.D / 2), places=3)

    def test_la_demanda_descuenta_el_area_dentro_del_perimetro(self):
        r = verificar(entrada(columna__posicion="esquina"))
        dentro = (0.30 + self.D / 2) ** 2
        self.assertAlmostEqual(fila(r, "Punzonamiento")["demanda"],
                               1000 - 1000 / 2.2 ** 2 * dentro, places=3)

    def test_borde_sin_declarar_el_eje_queda_incompleto(self):
        p = fila(verificar(entrada(columna__posicion="borde")), "Punzonamiento")
        self.assertEqual((p["estado"], p["ratio"]), ("INCOMPLETO", None))
        self.assertIn("borde_perpendicular_a", p["motivo"])

    def test_borde_y_esquina_nunca_cumplen_sin_la_transferencia_de_momento(self):
        for cambios in ({"columna__posicion": "esquina"},
                        {"columna__posicion": "borde", "columna__borde_perpendicular_a": "X"}):
            p = fila(verificar(entrada(cargas__Pu=50.0, **cambios)), "Punzonamiento")
            self.assertLess(p["ratio"], 1.0)
            self.assertEqual(p["estado"], "INCOMPLETO")

    def test_el_volado_hacia_el_borde_no_se_calcula_como_centrado(self):
        r = verificar(entrada(columna__posicion="borde", columna__borde_perpendicular_a="X"))
        for prefijo in (CORTANTE, FLEXION):
            self.assertIsNone(fila(r, prefijo + "X")["demanda"])
            self.assertIsNotNone(fila(r, prefijo + "Y")["demanda"])

    def test_perimetro_mayor_que_la_zapata_queda_incompleto(self):
        # Antes daba demanda negativa y CUMPLE.
        p = fila(verificar(entrada(zapata__B=0.6, zapata__L=0.6)), "Punzonamiento")
        self.assertEqual((p["estado"], p["ratio"]), ("INCOMPLETO", None))


class PeraltePorCapa(unittest.TestCase):
    """Las barras de una direccion van sobre las de la otra: no comparten peralte."""

    def peraltes(self, **cambios):
        g = verificar(entrada(**cambios))["geometria"]
        return g["d_X"], g["d_Y"], g["d"]

    def test_con_la_capa_declarada(self):
        self.assertEqual(self.peraltes(zapata__capa_inferior="X"), (0.367, 0.351, 0.359))
        self.assertEqual(self.peraltes(zapata__capa_inferior="Y"), (0.351, 0.367, 0.359))

    def test_sin_declarar_usa_el_menor_y_avisa(self):
        self.assertEqual(self.peraltes(), (0.351, 0.351, 0.359))
        avisos = verificar(entrada())["avisos"]
        self.assertTrue(any("capa_inferior" in a for a in avisos))
        avisos = verificar(entrada(zapata__capa_inferior="X"))["avisos"]
        self.assertFalse(any("capa_inferior" in a for a in avisos))

    def test_la_flexion_y_el_cortante_usan_el_de_su_capa(self):
        r = verificar(entrada(cargas__Pu=2500.0, zapata__capa_inferior="X"))
        x, y = fila(r, FLEXION + "X"), fila(r, FLEXION + "Y")
        self.assertEqual(x["Mu_kNm"], y["Mu_kNm"])
        # Mu = 512.78 kN m y b = 2200 mm. Con d = 367: Rn = 1.92281 MPa y As = 4002.5 mm2;
        # con d = 351: Rn = 2.10211 MPa y As = 4211.1 mm2. Con menos peralte el bloque de
        # compresion crece: la relacion pasa de 367/351, que era la del brazo fijo 0.95 d.
        self.assertEqual((x["As_calculado_mm2"], y["As_calculado_mm2"]), (4003.0, 4211.0))
        self.assertGreater(y["As_calculado_mm2"] / x["As_calculado_mm2"], 0.367 / 0.351)
        qu = 2500.0 / 2.2 ** 2
        self.assertAlmostEqual(fila(r, CORTANTE + "Y")["demanda"], qu * 2.2 * (0.95 - 0.351), places=3)


class PosicionDesconocida(unittest.TestCase):
    """Fallo 3: una posicion desconocida tomaba alfa_s = 40."""

    def test_queda_incompleto(self):
        for posicion in ("centro", "", None, 40, ["borde"]):
            with self.subTest(posicion=posicion):
                r = verificar(entrada(columna__posicion=posicion))
                p = fila(r, "Punzonamiento")
                self.assertEqual((p["estado"], p["ratio"]), ("INCOMPLETO", None))
                self.assertIn("posicion", p["motivo"])

    def test_sin_declarar_sigue_siendo_interior(self):
        e = entrada()
        del e["columna"]["posicion"]
        self.assertEqual(fila(verificar(e), "Punzonamiento")["detalle"]["alfa_s"], 40)


class MomentosUltimos(unittest.TestCase):
    """Fallo 4: Mux y Muy se pedian y no se usaban."""

    FILAS = (CORTANTE + "X", CORTANTE + "Y", "Punzonamiento", FLEXION + "X", FLEXION + "Y")
    ACERO = {"zapata__As_provisto_X_mm2": 4000.0, "zapata__As_provisto_Y_mm2": 4000.0}

    def test_sin_momentos_hay_veredicto(self):
        r = verificar(entrada(cargas__Pu=600.0, **self.ACERO))
        for f in self.FILAS:
            self.assertEqual(fila(r, f)["estado"], "CUMPLE", f)

    def test_con_momento_lo_que_cumplia_queda_incompleto(self):
        for momento in ({"cargas__Mux": 4.1}, {"cargas__Muy": -14.0}):
            r = verificar(entrada(cargas__Pu=600.0, **self.ACERO, **momento))
            for f in self.FILAS:
                with self.subTest(fila=f, momento=momento):
                    self.assertEqual(fila(r, f)["estado"], "INCOMPLETO")
                    self.assertIn("Mux", fila(r, f)["motivo"])
                    self.assertIsNotNone(fila(r, f)["ratio"])

    def test_con_momento_lo_que_no_cumplia_sigue_sin_cumplir(self):
        r = verificar(entrada(zapata__B=4.0, zapata__L=1.2, cargas__Muy=14.0))
        self.assertEqual(fila(r, CORTANTE + "X")["estado"], "NO CUMPLE")

    def test_momento_de_servicio_sin_su_momento_ultimo_queda_incompleto(self):
        for servicio in ({"cargas__My_serv": 9.92},
                         {"cargas__P_serv_sismo": 700.0, "cargas__My_serv_sismo": 9.92}):
            e = entrada(cargas__Pu=600.0, **servicio)
            del e["cargas"]["Muy"]
            with self.subTest(servicio=servicio):
                self.assertEqual(fila(verificar(e), "Punzonamiento")["estado"], "INCOMPLETO")

    def test_momento_ultimo_cero_con_momento_de_servicio_queda_incompleto(self):
        # Un momento de servicio mayorado no puede ser cero.
        e = entrada(cargas__Pu=600.0, cargas__Mx_serv=100.0, cargas__Mux=0.0, **self.ACERO)
        for f in self.FILAS:
            self.assertEqual(fila(verificar(e), f)["estado"], "INCOMPLETO", f)


class ContactoConColumnaExcentrica(unittest.TestCase):
    """Columna al ras del borde: sin su momento, la carga no puede tomarse como centrada."""

    BORDE = {"columna__posicion": "borde", "columna__borde_perpendicular_a": "X"}
    SISMO = {"cargas__P_serv_sismo": 700.0, "suelo__sigma_adm_control": "corte"}

    def estados(self, **cambios):
        r = verificar(entrada(**cambios))
        return [fila(r, f)["estado"] for f in ("Excentricidad ex", "Excentricidad ey",
                                              "Presion de contacto, servicio grav")]

    def test_borde_sin_momento_declarado(self):
        self.assertEqual(self.estados(**self.BORDE), ["INCOMPLETO", "CUMPLE", "INCOMPLETO"])

    def test_esquina_y_posicion_desconocida_sin_momentos(self):
        for posicion in ("esquina", "centro"):
            with self.subTest(posicion=posicion):
                self.assertEqual(self.estados(columna__posicion=posicion), ["INCOMPLETO"] * 3)

    def test_con_el_momento_declarado_hay_veredicto(self):
        # Cero escrito a mano vale: puede haber una viga de amarre.
        self.assertEqual(self.estados(cargas__My_serv=0.0, **self.BORDE), ["CUMPLE"] * 3)
        self.assertEqual(self.estados(cargas__My_serv=665.0, **self.BORDE)[0], "NO CUMPLE")

    def test_posicion_sin_resolver_pide_la_posicion_y_no_el_momento(self):
        for cambios, texto in (({"columna__posicion": "Interior"}, "columna.posicion"),
                               ({"columna__posicion": "borde"}, "borde_perpendicular_a")):
            self.assertIn(texto, fila(verificar(entrada(**cambios)), "Excentricidad ex")["motivo"])

    def test_borde_avisa_de_la_excentricidad_geometrica(self):
        def avisos(**cambios):
            return " ".join(verificar(entrada(**cambios))["avisos"])
        self.assertIn("0.95 m en X", avisos(cargas__My_serv=9.92, **self.BORDE))
        self.assertNotIn(" m en ", avisos())

    def test_un_sismo_que_no_cumple_no_queda_incompleto(self):
        sismo = "Presion de contacto, servicio con sismo"
        for carga, estado in ((700.0, "INCOMPLETO"), (5000.0, "NO CUMPLE")):
            r = verificar(entrada(cargas__P_serv_sismo=carga))
            self.assertEqual(fila(r, sismo)["estado"], estado)

    def test_traccion_sismica_menor_que_el_peso_propio_se_calcula(self):
        sismo = "Presion de contacto, servicio con sismo"
        r = verificar(entrada(**{**self.SISMO, "cargas__P_serv_sismo": -20.0}))
        self.assertAlmostEqual(fila(r, sismo)["demanda"], (2.2 ** 2 * 0.45 * 23.536 - 20) / 2.2 ** 2, places=5)
        self.assertEqual(fila(r, sismo)["estado"], "CUMPLE")

    def test_traccion_sismica_neta_solo_afecta_a_su_renglon(self):
        sismo = "Presion de contacto, servicio con sismo"
        r = verificar(entrada(**{**self.SISMO, "cargas__P_serv_sismo": -80.0}))
        self.assertEqual((fila(r, sismo)["estado"], fila(r, sismo)["ratio"]), ("INCOMPLETO", None))
        self.assertIn("traccion", fila(r, sismo)["motivo"])
        self.assertIsNotNone(fila(r, "Punzonamiento")["ratio"])

    def test_el_sismo_pide_su_propio_momento(self):
        base = {**self.BORDE, **self.SISMO, "cargas__My_serv": 0.0}
        sismo = "Presion de contacto, servicio con sismo"
        self.assertEqual(fila(verificar(entrada(**base)), sismo)["estado"], "INCOMPLETO")
        self.assertEqual(fila(verificar(entrada(cargas__My_serv_sismo=0.0, **base)), sismo)["estado"],
                         "CUMPLE")


class ValidacionDeEntrada(unittest.TestCase):
    """Fallo 5: no se validaban signos ni magnitudes."""

    def assertInvalida(self, e, texto):
        r = verificar(e)
        self.assertEqual(r["resumen"], {"estado": "INCOMPLETO", "cumple_todo": False,
                                        "ratio_maximo": None})
        self.assertEqual([c["chequeo"] for c in r["chequeos"]], ["Entrada"])
        self.assertIn(texto, r["chequeos"][0]["motivo"])

    def test_magnitudes_no_positivas(self):
        claves = ("zapata__B", "zapata__L", "zapata__h", "zapata__db", "columna__cx", "columna__cy",
                  "materiales__fc", "materiales__fy", "materiales__gamma_hormigon",
                  "materiales__db_columna", "suelo__sigma_adm", "cargas__P_serv", "cargas__Pu")
        for clave in claves:
            for valor in (-1.0, 0.0):
                with self.subTest(clave=clave, valor=valor):
                    self.assertInvalida(entrada(**{clave: valor}), clave.split("__")[1])

    def test_recubrimiento_y_acero_negativos(self):
        for clave in ("zapata__recubrimiento", "zapata__As_provisto_X_mm2",
                      "zapata__As_provisto_Y_mm2"):
            with self.subTest(clave=clave):
                self.assertInvalida(entrada(**{clave: -0.01}), clave.split("__")[1])

    def test_peralte_efectivo_no_positivo(self):
        self.assertInvalida(entrada(zapata__h=0.08), "peralte efectivo")
        self.assertInvalida(entrada(zapata__h=0.095), "peralte efectivo")   # solo falla la de arriba

    def test_columna_mayor_que_la_zapata(self):
        self.assertInvalida(entrada(columna__cx=2.5), "cx")
        self.assertInvalida(entrada(columna__cy=2.5), "cy")

    def test_valores_que_no_son_numeros(self):
        for valor in (float("nan"), float("inf"), "alto", None, True, [1], 10 ** 400):
            with self.subTest(valor=str(valor)[:12]):
                self.assertInvalida(entrada(zapata__B=valor), "B")
        self.assertInvalida(entrada(cargas__Mux="mucho"), "Mux")
        self.assertInvalida(entrada(columna__posicion="borde", columna__borde_perpendicular_a="Z"),
                            "borde_perpendicular_a")
        self.assertInvalida(entrada(zapata__capa_inferior="Z"), "capa_inferior")

    def test_magnitudes_de_otras_unidades(self):
        casos = (("zapata__B", 2200.0), ("zapata__h", 450.0), ("zapata__recubrimiento", 75.0),
                 ("zapata__db", 16.0), ("columna__cx", 300.0), ("materiales__fc", 210.0), ("materiales__fc", 140.0),
                 ("materiales__fy", 4200.0), ("materiales__gamma_hormigon", 2400.0),
                 ("materiales__db_columna", 19.05), ("suelo__sigma_adm", 2.0),
                 ("cargas__Pu", 1e9), ("cargas__Mux", -1e9), ("materiales__fy", 5e-324))
        for clave, valor in casos:
            with self.subTest(clave=clave, valor=valor):
                e = entrada(**{clave: valor})
                self.assertInvalida(e, clave.split("__")[1])
                self.assertIn("unidades", verificar(e)["chequeos"][0]["motivo"])

    def test_secciones_ausentes_o_mal_formadas(self):
        for seccion in ("zapata", "columna", "materiales", "suelo", "cargas"):
            e = entrada()
            del e[seccion]
            self.assertInvalida(e, seccion)
        self.assertInvalida(entrada() | {"cargas": [1]}, "cargas")
        self.assertInvalida("zapata", "objeto")


class Simetria(unittest.TestCase):
    """Girar la zapata y la columna no cambia ningun numero ni ningun veredicto."""

    ESPEJO = {CORTANTE + "X": CORTANTE + "Y", FLEXION + "X": FLEXION + "Y",
              "Excentricidad ex": "Excentricidad ey"}

    def test_girar_no_cambia_nada(self):
        casos = [
            entrada(zapata__B=1.2, zapata__L=4.0),
            entrada(zapata__B=1.8, zapata__L=2.6, columna__cx=0.25, columna__cy=0.60,
                    zapata__As_provisto_X_mm2=5200.0, zapata__As_provisto_Y_mm2=2600.0,
                    zapata__capa_inferior="X"),
            entrada(zapata__B=1.0, zapata__L=2.6),
            entrada(zapata__B=1.8, zapata__L=2.6, cargas__Mux=4.1, cargas__Muy=14.0,
                    cargas__Mx_serv=2.7, cargas__My_serv=9.9),
            entrada(zapata__B=1.8, zapata__L=2.6, columna__cy=0.5, columna__posicion="borde",
                    columna__borde_perpendicular_a="X"),
            entrada(zapata__B=1.8, zapata__L=2.6, columna__cy=0.5, columna__posicion="esquina"),
        ]
        espejo = self.ESPEJO | {b: a for a, b in self.ESPEJO.items()}
        fijas = ("Presion", "Punzonamiento", "Espesor")
        for i, e in enumerate(casos):
            r, g = verificar(e), verificar(girar(e))
            self.assertEqual(r["resumen"], g["resumen"])
            for prefijo in list(espejo) + list(fijas):
                with self.subTest(caso=i, fila=prefijo):
                    a, b = fila(r, prefijo), fila(g, espejo.get(prefijo, prefijo))
                    for clave in ("demanda", "capacidad", "ratio", "estado"):
                        if isinstance(a[clave], float):
                            self.assertAlmostEqual(a[clave], b[clave], places=5)
                        else:
                            self.assertEqual(a[clave], b[clave])


class LineaDeComandos(unittest.TestCase):
    def correr(self, datos):
        with tempfile.TemporaryDirectory() as carpeta:
            origen, destino = Path(carpeta) / "e.json", Path(carpeta) / "s.json"
            origen.write_text(json.dumps(datos, ensure_ascii=False), encoding="utf-8")
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(main([str(origen), "-o", str(destino)]), 0)
            return json.loads(destino.read_text(encoding="utf-8"))

    def test_conserva_los_acentos(self):
        self.assertEqual(self.correr({**entrada(), "id": "Zapata ñ-1 á"})["id"], "Zapata ñ-1 á")

    def test_otra_codificacion_da_un_mensaje_claro(self):
        with tempfile.TemporaryDirectory() as carpeta:
            origen = Path(carpeta) / "e.json"
            origen.write_bytes('{"id": "ñ"}'.encode("cp1252"))
            salida = io.StringIO()
            with contextlib.redirect_stdout(salida):
                self.assertEqual(main([str(origen)]), 1)
            self.assertIn("UTF-8", salida.getvalue())

    def test_lista_vacia(self):
        self.assertEqual(self.correr([]), [])


if __name__ == "__main__":
    unittest.main()
