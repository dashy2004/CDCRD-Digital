# -*- coding: utf-8 -*-
"""Pruebas de verificacion_residuales.py. Datos sinteticos y cuentas hechas a mano."""

from base_edificio import CotejoCorpus, LineaDeComandos, comun, estado, filas, unittest

import verificacion_residuales as re_

APARATOS = [{"nombre": "Inodoros", "salida": "S1", "unidades": 10, "cantidad": 10},
            {"nombre": "Lavamanos", "salida": "S1", "unidades": 2, "cantidad": 10},
            {"nombre": "Urinarios", "salida": "S2", "unidades": 5, "cantidad": 2}]


def tramo(**cambios):
    base = {"nombre": "T1", "caudal_l_s": 7.614, "diametro_mm": 150, "pendiente_pct": 1, "n": 0.013}
    return {"tramos": [dict(base, **cambios)]}


def bombeo(caudal_diario=16, **cambios):
    base = {"agua": "tratada", "area_planta_m2": 4, "cota_parada_m": 10, "cota_arranque_m": 11,
            "cota_alarma_m": 11.05, "cota_llegada_m": 11.3, "cota_descarga_m": 18, "bombas": 2,
            "caudal_bomba_l_s": 5, "caudal_max_entrada_l_s": 2, "eficiencia": 0.5,
            "impulsion": {"diametro_mm": 100, "longitud_m": 100, "c_hazen_williams": 150, "k_menores": 10}}
    return {"caudal_diario_m3": caudal_diario, "bombeo": dict(base, **cambios)}


def absorcion(caudal_diario=10, cantidades=(7,), grupo=None, **cambios):
    pozo = {"diametro_interior_m": 3.4, "profundidad_util_m": 2.4, "separacion_m": 1.5,
            "suelo_bajo_fondo_m": 3}
    grupos = [dict(pozo, nombre="P%d" % i, grupo="G%d" % i, cantidad=n, **(grupo or {}))
              for i, n in enumerate(cantidades, 1)]
    base = {"tasa_min_por_pulgada": 5, "tasa_medida": True, "metodo": "tabla_34",
            "solucion_justificada": True}
    return {"caudal_diario_m3": caudal_diario, "absorcion": dict(base, **cambios), "pozos": grupos}


class Residuales(CotejoCorpus, LineaDeComandos, unittest.TestCase):
    limites, guion, ejemplo = "residuales", "verificacion_residuales.py", "residuales.json"

    # ---------------------------------------------------------------- caudal de punta

    def test_caudal_por_unidades_a_mano(self):
        # S1 = 10x10 + 10x2 = 120 u -> 73 gpm x 0.0630902 = 4.606 L/s (fluxometro); 48 gpm = 3.028 (tanque).
        # S1 + S2 = 130 u -> entre 120 (73) y 140 (77): 75 gpm = 4.732 L/s.
        entrada = dict(tramo(caudal_l_s=None, salidas=["S1"]), aparatos=APARATOS, curva="fluxometro")
        t = re_.verificar(entrada)["tramos"][0]
        self.assertEqual((t["unidades"], t["caudal_l_s"]), (120, 4.606))
        entrada["curva"] = "tanque"
        self.assertEqual(re_.verificar(entrada)["tramos"][0]["caudal_l_s"], 3.028)
        entrada = dict(tramo(caudal_l_s=None, salidas=["S1", "S2"]), aparatos=APARATOS, curva="fluxometro")
        self.assertEqual(re_.verificar(entrada)["tramos"][0]["caudal_l_s"], 4.732)

    def test_curva_no_se_aplana_en_el_extremo(self):
        # 875 u: a medio camino entre 750 (177) y 1000 (208): 192.5 gpm = 12.145 L/s.
        self.assertAlmostEqual(re_.caudal_de_punta(875, "fluxometro"), 12.145, 3)
        self.assertAlmostEqual(re_.caudal_de_punta(5000, "fluxometro"), 593 * 0.0630902, 6)
        self.assertAlmostEqual(re_.caudal_de_punta(2, "fluxometro"), 15 * 0.0630902, 6)
        with self.assertRaises(comun.ErrorEntrada):
            re_.caudal_de_punta(5001, "tanque")

    def test_curva_crece_siempre(self):
        curva = comun.cargar_limites("residuales")["curva_hunter"]
        for clave in ("fluxometro", "tanque"):
            for (u1, q1), (u2, q2) in zip(curva[clave], curva[clave][1:]):
                self.assertTrue(u1 < u2 and q1 < q2, (clave, u1))

    def test_salida_desconocida_o_curva_ausente(self):
        base = dict(tramo(caudal_l_s=None, salidas=["S9"]), aparatos=APARATOS, curva="fluxometro")
        with self.assertRaisesRegex(comun.ErrorEntrada, "S9"):
            re_.verificar(base)
        with self.assertRaisesRegex(comun.ErrorEntrada, "curva"):
            re_.verificar(dict(tramo(caudal_l_s=None, salidas=["S1"]), aparatos=APARATOS))
        with self.assertRaises(comun.ErrorEntrada):
            re_.verificar(tramo(salidas=["S1"]))

    # ---------------------------------------------------------------- colector

    def test_colector_a_media_seccion_a_mano(self):
        # D = 150, 1 %, n 0.013: V llena = 0.0375^(2/3) x 0.1 / 0.013 = 0.8618 m/s; Q llena = 15.23 L/s.
        # Con la mitad (7.614) va a medio tubo: misma velocidad y R = D/4; arrastre 9810 x 0.0375 x 0.01 = 3.68 Pa.
        t = re_.verificar(tramo())["tramos"][0]
        self.assertAlmostEqual(t["tirante_relativo"], 0.5, 3)
        self.assertAlmostEqual(t["velocidad_m_s"], 0.862, 3)
        self.assertAlmostEqual(t["arrastre_pa"], 3.68, 2)
        self.assertAlmostEqual(t["capacidad_l_s"], 15.23, 2)

    def test_pendiente_de_edificio(self):
        clave = "Pendiente o velocidad minima"
        self.assertEqual(estado(re_.verificar(tramo()), clave), "CUMPLE")
        self.assertEqual(estado(re_.verificar(tramo(pendiente_pct=0.3)), clave), "NO CUMPLE")
        lento = re_.verificar(tramo(pendiente_pct=2, caudal_l_s=0.05))
        self.assertEqual(estado(lento, clave), "CUMPLE")  # con 2 % basta la pendiente
        self.assertEqual(estado(lento, "Arrastre"), "AVISO")

    def test_velocidades_de_alcantarillado(self):
        # D = 203, n 0.013: al 0.2 %, 0.472 m/s a tubo lleno; al 20 %, 4.72 m/s (hormigon simple admite 3).
        r = re_.verificar(tramo(sistema="alcantarillado", diametro_mm=203, pendiente_pct=0.2))
        self.assertEqual(estado(r, "Velocidad minima a tubo lleno"), "NO CUMPLE")
        r = re_.verificar(tramo(sistema="alcantarillado", diametro_mm=203, pendiente_pct=20, material="hormigon_simple"))
        self.assertEqual(estado(r, "Velocidad maxima"), "NO CUMPLE")

    def test_salidas_como_texto_de_csv(self):
        entrada = dict(tramo(caudal_l_s=None, salidas="S1 + S2"), aparatos=APARATOS, curva="fluxometro")
        self.assertEqual(re_.verificar(entrada)["tramos"][0]["unidades"], 130)

    def test_diametro_y_distancia_segun_sistema(self):
        r = re_.verificar(tramo(longitud_m=15.5))
        self.assertEqual(estado(r, "Diametro minimo"), "CUMPLE")
        self.assertEqual(estado(r, "Distancia entre cajas o registros"), "NO CUMPLE")
        r = re_.verificar(tramo(sistema="alcantarillado", material="pvc", longitud_m=90))
        self.assertEqual(estado(r, "Diametro minimo"), "NO CUMPLE")
        self.assertEqual(estado(r, "Distancia entre cajas o registros"), "INCOMPLETO")
        r = re_.verificar(tramo(sistema="alcantarillado", material="pvc", longitud_m=90, diametro_mm=203))
        self.assertEqual(estado(r, "Distancia entre cajas o registros"), "CUMPLE")

    def test_tubo_corto_de_capacidad(self):
        r = re_.verificar(tramo(caudal_l_s=16))
        self.assertEqual(estado(r, "Capacidad a tubo lleno (Manning)"), "NO CUMPLE")
        self.assertIsNone(r["tramos"][0]["velocidad_m_s"])
        self.assertEqual(estado(r, "Pendiente o velocidad minima"), "INCOMPLETO")

    # ---------------------------------------------------------------- bombeo

    def test_bombeo_a_mano(self):
        # Util 4 m2 x 1 m = 4 m3; 16 / 4 = 4 dosis al dia. v = 0.005 / 0.007854 = 0.637 m/s.
        # Hazen-Williams: 0.404 m en 100 m. Menores 10 x 0.637^2 / 19.61 = 0.207 m. Estatica 18 - 10 = 8 m.
        # Total 8.611 m; 9.807 x 5 x 8.611 / 1000 / 0.5 = 0.844 kW. Arranques: 3600 x 0.005 / (4 x 4) = 1.125 por hora.
        r = re_.verificar(bombeo())
        b = r["bombeo"]
        self.assertEqual((b["volumen_util_m3"], b["dosis_por_dia"], b["arranques_max_h"]), (4.0, 4.0, 1.125))
        self.assertAlmostEqual(b["friccion_m"], 0.404, 3)
        self.assertAlmostEqual(b["altura_total_m"], 8.611, 3)
        self.assertAlmostEqual(b["potencia_eje_kw"], 0.844, 3)
        self.assertEqual(r["veredicto"], comun.SIN_FALLOS)

    def test_dosis_agua_tratada_y_detencion_agua_cruda(self):
        self.assertEqual(estado(re_.verificar(bombeo(16.2)), "Dosis por dia"), "NO CUMPLE")
        # Cruda: 4 m3 con 16 m3/dia tardan 6 h en llenarse; el Codigo pide evitar mas de 30 min.
        r = re_.verificar(bombeo(agua="cruda"))
        self.assertEqual(filas(r, "Detencion en el carcamo")[0]["demanda"], 360)
        self.assertEqual(estado(r, "Detencion en el carcamo"), "NO CUMPLE")
        self.assertEqual(filas(r, "Dosis por dia"), [])
        # 192 m3/dia: 4 m3 en 30 min justos. La mitad del caudal los dobla.
        self.assertEqual(estado(re_.verificar(bombeo(192, agua="cruda")), "Detencion en el carcamo"), "CUMPLE")
        r = re_.verificar(bombeo(192, agua="cruda", fraccion_caudal=0.5))
        self.assertEqual(filas(r, "Detencion en el carcamo")[0]["demanda"], 60)

    def test_capacidad_con_reserva(self):
        clave = "Capacidad de bombeo"
        self.assertEqual(estado(re_.verificar(bombeo(caudal_max_entrada_l_s=5.1)), clave), "NO CUMPLE")
        self.assertEqual(estado(re_.verificar(bombeo(caudal_max_entrada_l_s=9, bombas=3)), clave), "CUMPLE")
        self.assertEqual(estado(re_.verificar(bombeo(caudal_max_entrada_l_s=None)), clave), "INCOMPLETO")
        for bombas, esperado in ((1, "NO CUMPLE"), (2, "AVISO"), (3, "CUMPLE")):
            self.assertEqual(estado(re_.verificar(bombeo(bombas=bombas)), "Numero de bombas"), esperado)

    def test_caudal_de_llegada_encadenado_al_colector(self):
        entrada = dict(tramo(), **bombeo(caudal_max_entrada_l_s=None, tramo_de_llegada="T1"))
        f = filas(re_.verificar(entrada), "Capacidad de bombeo")[0]
        self.assertEqual((f["demanda"], f["estado"]), (7.614, "NO CUMPLE"))
        justo = dict(tramo(caudal_l_s=5.0004), **bombeo(caudal_max_entrada_l_s=None, tramo_de_llegada="T1"))
        self.assertEqual(estado(re_.verificar(justo), "Capacidad de bombeo"), "NO CUMPLE")
        entrada["bombeo"]["tramo_de_llegada"] = "otro"
        with self.assertRaisesRegex(comun.ErrorEntrada, "otro"):
            re_.verificar(entrada)

    def test_alarma_motor_y_velocidad(self):
        self.assertEqual(estado(re_.verificar(bombeo(cota_alarma_m=11.4)), "Nivel de alarma"), "NO CUMPLE")
        self.assertEqual(estado(re_.verificar(bombeo(cota_alarma_m=None)), "Nivel de alarma"), "INCOMPLETO")
        self.assertEqual(estado(re_.verificar(bombeo(cota_alarma_m=11.25)), "Nivel de alarma"), "AVISO")
        self.assertEqual(estado(re_.verificar(bombeo(motor_kw=0.75)), "Potencia del motor"), "NO CUMPLE")
        rapida = bombeo(caudal_bomba_l_s=12)
        self.assertEqual(estado(re_.verificar(rapida), "Velocidad en la impulsion"), "NO CUMPLE")
        self.assertEqual(estado(re_.verificar(bombeo(caudal_bomba_l_s=4)), "Velocidad de limpieza"), "AVISO")

    def test_cotas_incoherentes(self):
        for cambios in ({"cota_arranque_m": 10}, {"cota_descarga_m": 9}, {"area_planta_m2": 5e-324}):
            with self.assertRaises(comun.ErrorEntrada):
                re_.verificar(bombeo(**cambios))

    # ---------------------------------------------------------------- pozos

    def test_area_de_pozos_a_mano(self):
        # 1.2 gal/pie2 dia x 40.7458 = 48.895 L/m2 dia; 10,000 / 48.895 = 204.5 m2.
        # Pozo de 3.4 m por dentro (4.0 en la Tabla 31) y 2.4 m: 30.4 m2. Con 7, 212.8 m2; con 6, 182.4.
        f = filas(re_.verificar(absorcion()), "Area de absorcion")[0]
        self.assertEqual((f["demanda"], f["capacidad"], f["estado"]), (204.52, 212.8, "CUMPLE"))
        self.assertEqual(estado(re_.verificar(absorcion(cantidades=(6,))), "Area de absorcion"), "NO CUMPLE")

    def test_dos_sistemas_a_partir_de_18925_litros(self):
        # 40 m3: 818.1 m2; cada sistema, 75 % = 613.6 m2. 21 pozos = 638.4; 20 = 608.
        r = re_.verificar(absorcion(40, (21, 21)))
        self.assertEqual([(f["demanda"], f["estado"]) for f in filas(r, "Area de absorcion")],
                         [(613.56, "CUMPLE")] * 2)
        self.assertEqual(r["veredicto"], comun.SIN_FALLOS)
        r = re_.verificar(absorcion(40, (21, 20)))
        self.assertEqual([f["estado"] for f in filas(r, "Area de absorcion")], ["CUMPLE", "NO CUMPLE"])
        self.assertEqual(estado(re_.verificar(absorcion(40, (60,))), "Numero de sistemas"), "NO CUMPLE")
        with self.assertRaisesRegex(comun.ErrorEntrada, "dos"):
            re_.verificar(absorcion(40, (21, 21, 21)))

    def test_umbral_de_dos_sistemas(self):
        clave = "Numero de sistemas"
        self.assertEqual(estado(re_.verificar(absorcion(18.925, (20,))), clave), "CUMPLE")
        self.assertEqual(estado(re_.verificar(absorcion(18.93, (20,))), clave), "NO CUMPLE")

    def test_dos_sistemas_de_igual_tamano(self):
        # 21 y 22 pozos: 638.4 y 668.8 m2, 4.5 % de diferencia; 21 y 40, 47.5 %.
        for cantidades, esperado in (((21, 21), "CUMPLE"), ((21, 22), "AVISO"), ((40, 21), "NO CUMPLE")):
            r = re_.verificar(absorcion(40, cantidades))
            self.assertEqual(estado(r, "Igualdad de los dos sistemas"), esperado, cantidades)
        self.assertEqual(filas(re_.verificar(absorcion()), "Igualdad de los dos sistemas"), [])

    def test_metodo_de_la_tabla_29(self):
        # 20 unidades equivalentes x 10.2 m2 = 204 m2.
        r = re_.verificar(absorcion(metodo="tabla_29", unidades_equivalentes=20))
        self.assertEqual(filas(r, "Area de absorcion")[0]["demanda"], 204)
        with self.assertRaisesRegex(comun.ErrorEntrada, "unidades_equivalentes"):
            re_.verificar(absorcion(metodo="tabla_29"))

    def test_avisa_de_las_columnas_de_la_tabla_34(self):
        # Leyendo la columna metrica como 0.03 m3/m2 dia harian falta 333.3 m2.
        f = filas(re_.verificar(absorcion()), "Carga de la Tabla 34")[0]
        self.assertEqual(f["estado"], "AVISO")
        self.assertIn("333", f["motivo"])
        r = re_.verificar(absorcion(metodo="tabla_29", unidades_equivalentes=20))
        self.assertEqual(filas(r, "Carga de la Tabla 34"), [])

    def test_escalones_de_infiltracion(self):
        for tasa, area in ((9.99, 204.5), (10, 306.8), (29.9, 306.8)):
            f = filas(re_.verificar(absorcion(tasa_min_por_pulgada=tasa)), "Area de absorcion")[0]
            self.assertAlmostEqual(f["demanda"], area, 1)
        r = re_.verificar(absorcion(tasa_min_por_pulgada=30))
        self.assertEqual(estado(r, "Tasa de infiltracion"), "NO CUMPLE")
        self.assertEqual(filas(r, "Area de absorcion"), [])

    def test_area_del_pozo_tabla_o_geometria(self):
        self.assertEqual(re_.area_de_pozo(3.4, 2.1), (26.6, 26.389, "Tabla 31"))
        self.assertEqual(re_.area_de_pozo(3.4, 2.0), (25.133, 25.133, "pi D h"))

    def test_mas_pozo_nunca_da_menos_area(self):
        # La casilla 2.1 x 0.9 m imprime 4.4 y la geometria da 5.9: cerca de ella manda la casilla.
        self.assertEqual(re_.area_de_pozo(1.5, 0.89)[0], 4.4)
        self.assertEqual(re_.area_de_pozo(3.4, 2.41)[0], 30.4)
        for diametro in (1.5, 1.6, 2.0, 2.8, 3.4, 3.6):
            areas = [re_.area_de_pozo(diametro, h / 100)[0] for h in range(50, 300)]
            self.assertEqual(areas, sorted(areas), diametro)
        for h in (0.9, 1.0, 2.4):
            areas = [re_.area_de_pozo(d / 100, h)[0] for d in range(140, 400)]
            self.assertEqual(areas, sorted(areas), h)

    def test_solo_cumple_por_el_redondeo_de_la_tabla(self):
        # 11 pozos: tabla 334.4 m2, geometria 331.8. Con 16.3 m3 hacen falta 333.4 m2.
        r = re_.verificar(absorcion(16.3, (11,)))
        self.assertEqual(estado(r, "Area de absorcion"), "CUMPLE")
        self.assertEqual(estado(r, "Margen del area"), "AVISO")

    def test_requisitos_del_pozo(self):
        for cambio, clave in (({"diametro_interior_m": 1.4}, "Diametro interior del pozo"),
                              ({"separacion_m": 1.4}, "Separacion entre pozos"),
                              ({"suelo_bajo_fondo_m": 2.8}, "Suelo bajo el fondo")):
            self.assertEqual(estado(re_.verificar(absorcion(cantidades=(20,), grupo=cambio)), clave), "NO CUMPLE")
        sin_dato = re_.verificar(absorcion(grupo={"suelo_bajo_fondo_m": None}))
        self.assertEqual(estado(sin_dato, "Suelo bajo el fondo"), "INCOMPLETO")

    def test_supuestos_dejan_el_resultado_incompleto(self):
        r = re_.verificar(absorcion(tasa_medida=False))
        self.assertEqual((estado(r, "Prueba de infiltracion"), r["veredicto"]), ("INCOMPLETO", "INCOMPLETO"))
        r = re_.verificar(absorcion(solucion_justificada=None))
        self.assertEqual(estado(r, "Aplicacion diaria"), "INCOMPLETO")

    def test_entrada_vacia_o_sin_caudal_diario(self):
        with self.assertRaises(comun.ErrorEntrada):
            re_.verificar({})
        with self.assertRaisesRegex(comun.ErrorEntrada, "caudal_diario_m3"):
            re_.verificar(absorcion(None))


if __name__ == "__main__":
    unittest.main()
