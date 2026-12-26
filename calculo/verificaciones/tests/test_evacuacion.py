# -*- coding: utf-8 -*-
"""Pruebas de verificacion_evacuacion.py. Datos sinteticos."""

from base_edificio import CotejoCorpus, LineaDeComandos, comun, estado, filas, unittest

import verificacion_evacuacion as ev

LIMITES = comun.cargar_limites("evacuacion")["limites"]


def caso(**cambios):
    """Oficina de una planta: 930 m2 / 9.3 = 100 personas y dos puertas de 1 m."""
    base = {"id": "SINTETICO",
            "edificio": {"rociadores": False, "riesgo": "ordinario"},
            "niveles": [{"nombre": "PB", "grupo": "O", "recorrido_max_m": 40}],
            "recintos": [{"nivel": "PB", "nombre": "R1", "uso": "oficina", "area_m2": 930}],
            "salidas": [{"nivel": "PB", "nombre": "S1", "tipo": "puerta", "ancho_m": 1.0},
                        {"nivel": "PB", "nombre": "S2", "tipo": "puerta", "ancho_m": 1.0}]}
    return dict(base, **cambios)


def personas(n):
    return [{"nivel": "PB", "nombre": "R1", "personas": n}]


def puertas(cantidad, ancho=1.0):
    return [{"nivel": "PB", "nombre": "S%d" % i, "tipo": "puerta", "ancho_m": ancho}
            for i in range(cantidad)]


class Evacuacion(CotejoCorpus, LineaDeComandos, unittest.TestCase):
    limites, guion, ejemplo = "evacuacion", "verificacion_evacuacion.py", "evacuacion.json"

    def test_caso_a_mano(self):
        # Dos niveles. N2: 500 m2 de oficina /9.3 = 53.8 -> 54; sala 70 m2 /1.4 = 50. Total 104.
        # Escaleras de 1.20 m: 120/0.76 = 157.9 -> 157 cada una; con puerta de 0.90: 180. Manda 157.
        # PB: 280 m2 /1.4 = 200 propias + 104 de N2 = 304; dos puertas de 1.00 m = 200 + 200 = 400.
        r = ev.verificar(caso(
            niveles=[{"nombre": "PB", "grupo": "R", "recorrido_max_m": 65, "personas_de_otros_niveles": 104},
                     {"nombre": "N2", "grupo": "O", "recorrido_max_m": 60.01}],
            recintos=[{"nivel": "PB", "nombre": "Sala", "uso": "reunion_menos_concentrada", "area_m2": 280},
                      {"nivel": "N2", "nombre": "Oficina", "uso": "oficina", "area_m2": 500},
                      {"nivel": "N2", "nombre": "Sala", "uso": "reunion_menos_concentrada", "area_m2": 70}],
            salidas=puertas(2) + [
                {"nivel": "N2", "nombre": e, "tipo": t, "ancho_m": a}
                for e in ("E1", "E2") for t, a in (("puerta", 0.90), ("escalera", 1.20))]))
        self.assertEqual(r["ocupantes"]["por_nivel"], {"PB": 200, "N2": 104})
        pb, n2 = (filas(r, "Capacidad de las salidas", n)[0] for n in ("PB", "N2"))
        self.assertEqual((pb["demanda"], pb["capacidad"], pb["ratio"]), (304, 400, 0.76))
        self.assertEqual(n2["capacidad_por_salida"], {"E1": 157, "E2": 157})
        self.assertEqual(estado(r, "Recorrido hasta la salida", "PB"), "CUMPLE")
        self.assertEqual(estado(r, "Recorrido hasta la salida", "N2"), "NO CUMPLE")
        self.assertEqual(r["veredicto"], "NO CUMPLE")

    def test_redondeo_asientos_y_gradas(self):
        for dato, esperado in (({"uso": "oficina", "area_m2": 9.3}, 1), ({"uso": "oficina", "area_m2": 9.31}, 2),
                               ({"uso": "oficina", "area_m2": 27.9}, 3), ({"asientos": 45}, 45),
                               ({"grada_m": 4.5}, 10), ({"grada_m": 4.6}, 11), ({"personas": 7}, 7)):
            contado = ev.ocupantes_recinto(dict(dato, nivel="PB", nombre="R"), LIMITES)[0]
            self.assertEqual(contado, esperado, dato)

    def test_uso_sin_factor_queda_incompleto(self):
        r = ev.verificar(caso(recintos=personas(20) + [
            {"nivel": "PB", "nombre": "Deposito", "uso": "almacen", "area_m2": 100}]))
        self.assertEqual((r["veredicto"], estado(r, "Carga de ocupantes")), ("INCOMPLETO", "INCOMPLETO"))

    def test_numero_de_salidas_en_los_bordes(self):
        limite = LIMITES["numero_salidas"]
        for carga, exigidas in ((1, 2), (500, 2), (501, 3), (999, 3), (1000, 4), (1001, 4)):
            self.assertEqual(ev.salidas_exigidas(carga, False, limite), exigidas, carga)
        r = ev.verificar(caso(recintos=personas(1000), salidas=puertas(4, 2.0)))
        self.assertIn("no define", filas(r, "Numero de salidas")[0]["motivo"])

    def test_salida_unica(self):
        una = dict(recintos=personas(10), salidas=puertas(1))
        bajo = {"rociadores": False, "riesgo": "bajo"}
        r = ev.verificar(caso(edificio=bajo, **una))
        self.assertEqual(estado(r, "Numero de salidas"), "CUMPLE")
        self.assertEqual(estado(r, "Ancho minimo"), "INCOMPLETO")  # la Tabla 3 no aplica
        oficina, vivienda = ({"nombre": "PB", "grupo": "O"}, {"nombre": "PB", "grupo": "H", "uso_h": "apartamentos"})
        for edificio, n, nivel in ((bajo, 11, oficina), (bajo, 10, vivienda), (dict(bajo, riesgo="ordinario"), 10, oficina)):
            r = ev.verificar(caso(edificio=edificio, recintos=personas(n), salidas=puertas(1), niveles=[nivel]))
            self.assertEqual(estado(r, "Numero de salidas"), "NO CUMPLE")
        # Basta un nivel de riesgo mayor para perder la excepcion en todo el edificio.
        r = ev.verificar(caso(edificio=bajo, niveles=[oficina, {"nombre": "N2", "grupo": "O", "riesgo": "alto"}], **una))
        self.assertEqual(estado(r, "Numero de salidas", "PB"), "NO CUMPLE")

    def test_carga_del_edificio_avisa(self):
        r = ev.verificar(caso(
            niveles=[{"nombre": n, "grupo": "O", "recorrido_max_m": 10} for n in ("PB", "N2")],
            recintos=[{"nivel": n, "nombre": "R", "personas": 400} for n in ("PB", "N2")],
            salidas=[dict(s, nivel=n, ancho_m=1.2) for n in ("PB", "N2") for s in puertas(2)]))
        self.assertEqual([f["estado"] for f in filas(r, "Numero de salidas", "N2")], ["CUMPLE", "AVISO"])
        self.assertEqual(r["veredicto"], comun.SIN_FALLOS)

    def test_anchos_minimos(self):
        def anchos(tipo, ancho, servidas=None):
            fila = {"nivel": "PB", "nombre": "E", "tipo": tipo, "ancho_m": ancho}
            if servidas is not None:
                fila = dict(fila, personas_servidas=servidas)
            r = ev.verificar(caso(salidas=puertas(1) + [fila]))
            return estado(r, "Ancho minimo de " + tipo, "PB / E")
        for argumentos, esperado in ((("puerta", 0.90), "CUMPLE"), (("puerta", 0.899), "NO CUMPLE"),
                                     (("rampa", 1.09), "NO CUMPLE"), (("escalera", 1.05, 50), "CUMPLE"),
                                     (("escalera", 1.05, 51), "NO CUMPLE"), (("escalera", 1.05), "NO CUMPLE")):
            self.assertEqual(anchos(*argumentos), esperado, argumentos)

    def test_recorrido_por_grupo(self):
        def maximo(grupo, riesgo, rociadores, uso=None):
            caso_, _, falta = ev.limite_recorrido({"grupo": grupo, "uso_h": uso}, riesgo, rociadores, LIMITES)
            return falta and "falta" or caso_.get("aplicable")
        for argumentos, esperado in (
                (("A", "ordinario", True), 60), (("A", "alto", False), 25), (("E", "bajo", True), 50),
                (("G", "ordinario", True), 65), (("I", "ordinario", True), 75), (("I", "alto", True), 60),
                (("M", "ordinario", True), 80), (("M", "alto", True), 28), (("O", "bajo", True), 90),
                (("P", "bajo", True), 65), (("R", "ordinario", False), 65), (("R", "ordinario", True), 80),
                (("S", "bajo", True), 75), (("M", "bajo", False), "falta"), (("H", "bajo", True), "falta"),
                (("H", "bajo", True, "hoteles"), 60), (("H", "bajo", False, "apartamentos"), 30)):
            self.assertEqual(maximo(*argumentos), esperado, argumentos)

    def test_hotel_pide_los_dos_recorridos_y_almacen_bajo_no_tiene_limite(self):
        hotel = {"nombre": "PB", "grupo": "H", "uso_h": "hoteles", "recorrido_max_m": 30}
        r = ev.verificar(caso(niveles=[hotel]))
        self.assertEqual(estado(r, "Recorrido hasta la salida"), "CUMPLE")
        self.assertEqual(estado(r, "Recorrido de la habitacion al corredor"), "INCOMPLETO")
        r = ev.verificar(caso(niveles=[{"nombre": "PB", "grupo": "A", "riesgo": "bajo", "recorrido_max_m": 900}]))
        self.assertEqual(estado(r, "Recorrido hasta la salida"), "CUMPLE")

    def test_factores_de_capacidad(self):
        for tipo, puerta, escalera in (("general", 200, 131), ("salud_sin_rociadores", 76, 66),
                                       ("asilos", 200, 100), ("alto_riesgo", 100, 55)):
            factores = LIMITES["factor_capacidad"]["valor"][tipo]
            for pieza, esperado in (("puerta", puerta), ("rampa", puerta), ("escalera", escalera)):
                self.assertEqual(ev.capacidad_salida([{"tipo": pieza, "ancho_m": 1.0}], factores), esperado)

    def test_la_fila_de_la_tabla_2_sale_de_los_datos(self):
        def capacidad(edificio, nivel):
            r = ev.verificar(caso(edificio=dict({"rociadores": True, "riesgo": "ordinario"}, **edificio),
                                  niveles=[dict({"nombre": "PB", "grupo": "O"}, **nivel)]))
            return filas(r, "Capacidad de las salidas")[0]["capacidad"]
        for edificio, nivel, esperado in (
                ({}, {}, 400), ({"riesgo": "alto"}, {}, 200), ({}, {"riesgo": "alto"}, 200), ({}, {"grupo": "S"}, 400),
                ({"rociadores": False}, {"grupo": "S"}, 152),
                ({"rociadores": False, "riesgo": "alto"}, {"grupo": "S"}, 152)):
            self.assertEqual(capacidad(edificio, nivel), esperado, (edificio, nivel))
        factores, _ = ev.factores_capacidad({"grupo": "H", "uso_h": "pensiones_asilos"},
                                            {"riesgos": {"bajo"}, "rociadores": True}, LIMITES)
        self.assertEqual(factores, {"escalera": 1.0, "otros": 0.5})

    def test_sin_salidas_o_sin_ocupantes(self):
        self.assertEqual(estado(ev.verificar(caso(salidas=[])), "Numero de salidas"), "NO CUMPLE")
        self.assertEqual(ev.verificar(caso(recintos=personas(0)))["veredicto"], "INCOMPLETO")

    def test_entradas_invalidas(self):
        r1 = {"nivel": "PB", "nombre": "R1"}
        malas = [
            caso(edificio={"rociadores": "si", "riesgo": "bajo"}), caso(edificio={"riesgo": "bajo"}),
            caso(edificio={"rociadores": True, "riesgo": "medio"}), dict(caso(), id=float("nan")),
            caso(niveles=[{"nombre": "PB", "grupo": "O", "recorrido_max_m": 0}]),
            caso(recintos=[dict(r1, uso="oficina", area_m2=0)]),
            caso(niveles=[]), caso(niveles=[{"nombre": "PB", "grupo": "Z"}]),
            caso(niveles=[{"nombre": "PB", "grupo": "O"}] * 2), caso(recintos=[]), caso(recintos=["x"]),
            caso(recintos=[dict(r1, uso="oficina")]), caso(recintos=[dict(r1, uso="nave", area_m2=5)]),
            caso(recintos=[dict(r1, uso="oficina", area_m2=5, personas=3)]),
            caso(recintos=[dict(r1, uso="oficina", area_m2=-5)]),
            caso(recintos=[dict(r1, uso="oficina", area_m2=float("nan"))]),
            caso(recintos=[dict(r1, uso="oficina", area_m2=10 ** 400)]),
            caso(recintos=[dict(r1, uso="oficina", area_m2="12")]),
            caso(recintos=[dict(r1, personas=2.5)]), caso(recintos=personas(5) * 2),
            caso(recintos=[{"nivel": "N9", "nombre": "R", "personas": 1}]),
            caso(salidas=[{"nivel": "PB", "nombre": "S", "tipo": "puerta", "ancho_m": 90}]),
            caso(salidas=[{"nivel": "PB", "nombre": "S", "tipo": "puerta", "ancho": 0.9}])]
        for mala in malas:
            with self.subTest(str(mala)[:120]), self.assertRaises(comun.ErrorEntrada):
                ev.verificar(mala)


if __name__ == "__main__":
    unittest.main()
