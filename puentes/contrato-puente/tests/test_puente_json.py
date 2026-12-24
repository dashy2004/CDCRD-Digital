"""Contrato puente.json 1.0: forma, coherencia, computos a mano, comparacion y linea de comandos."""
import copy
import json
import subprocess
import sys
from pathlib import Path

import pytest

import puente_json
from puente_json import comparar, comprobar, computar, validar
from puente_json.__main__ import main

RAIZ = Path(__file__).resolve().parents[1]


def errores(puente) -> str:
    return " | ".join(validar(puente).errores)


def test_el_ejemplo_del_repositorio_es_valido_y_es_el_de_las_pruebas(puente):
    ejemplo = puente_json.cargar(str(RAIZ / "ejemplos" / "puente-sintetico-viga-i.json"))
    assert ejemplo == puente and validar(ejemplo) == puente_json.Resultado((), ())


def test_el_validador_propio_coincide_con_jsonschema(puente):
    jsonschema = pytest.importorskip("jsonschema")
    oficial = jsonschema.Draft202012Validator(puente_json.cargar_esquema())
    assert not list(oficial.iter_errors(puente)) and comprobar(puente) == []
    cambios = [("version", "2.0"), ("unidades.fuerza", "tonf"), ("luces", []), ("luces.0.longitud", 0),
               ("luces.0.sobra", 1), ("materiales.0.tipo", "madera"), ("origen.huella", {"algoritmo": "md5"}),
               ("tendones.0.perfil", [{"x": 0, "y": 0, "z": 0, "distancia_cable": 0}]), ("eje.punto_inicial.z", "0"),
               ("apoyos.0.grados.U1", "suelto"), ("apoyos.0.rigideces", [0.0] * 5), ("casos.0.tipo_csibridge", [1]),
               ("resultados.cortes.0.indice", -1), ("tendones.0.viga", 0), ("id", ""), ("origen.bloqueado", 1),
               ("secciones.tableros.0.n_vigas", 2.5), ("no_leido", [{"campo": "x"}]), ("eje.estacion_final", float("nan"))]
    for ruta, valor in cambios:
        malo = copy.deepcopy(puente)
        nodo, *resto = malo, *ruta.split(".")
        for clave in resto[:-1]:
            nodo = nodo[int(clave)] if clave.isdigit() else nodo[clave]
        nodo[int(resto[-1]) if resto[-1].isdigit() else resto[-1]] = valor
        valido_oficial = ruta == "eje.estacion_final" or not list(oficial.iter_errors(malo))   # NaN: jsonschema lo deja pasar
        assert not valido_oficial or ruta == "eje.estacion_final", ruta
        assert comprobar(malo), ruta
    for falta in ("formato", "eje", "resultados", "no_leido"):
        malo = {k: v for k, v in puente.items() if k != falta}
        assert comprobar(malo) == ["(raiz): falta '%s'" % falta] and list(oficial.iter_errors(malo))


def test_una_palabra_nueva_en_el_esquema_no_se_ignora():
    from puente_json.esquema import _revisar_esquema
    with pytest.raises(ValueError, match="oneOf"):
        _revisar_esquema({"type": "object", "properties": {"a": {"type": "string", "oneOf": []}}})


def test_coherencia_de_luces_y_tablero(puente):
    puente["luces"][0]["longitud"] = 29.0
    assert "luces[0]: la longitud 29 no es la diferencia de estaciones (30)" in errores(puente)
    puente["luces"][0].update(longitud=30.0, tablero="OTRO")
    assert "el tablero 'OTRO' no esta en secciones.tableros" in errores(puente)
    puente["luces"][0]["tablero"] = "TAB"
    puente["eje"]["estacion_final"] = 20.0
    assert "luces: van de 0 a 30 y el eje de 0 a 20" in errores(puente)


def test_coherencia_del_tablero_y_las_vigas(puente):
    t = puente["secciones"]["tableros"][0]
    t["separaciones"] = [2.5, 2.5]
    assert "4 vigas piden 3 separaciones y hay 2" in errores(puente)
    t["separaciones"] = [2.5, 2.5, 3.0]
    assert "voladizos y separaciones suman 10.5 m y el ancho es 10 m" in errores(puente)
    t.update(separaciones=[2.5] * 3, vigas=["VIGA-160"] * 3 + ["NO-EXISTE"])
    assert "la seccion de viga 'NO-EXISTE' no esta en secciones.vigas" in errores(puente)
    t["vigas"] = ["VIGA-160"] * 4
    puente["secciones"]["vigas"][0]["material"] = "H-99"
    assert "el material 'H-99' no esta en materiales" in errores(puente)


def test_el_area_de_la_viga_se_contrasta_con_la_del_programa(puente):
    viga = puente["secciones"]["vigas"][0]
    assert puente_json.area_viga_i(viga["medidas"]) == pytest.approx(0.568)       # la cuenta a mano del conftest
    viga["propiedades"]["area"] = 0.60
    r = validar(puente)
    assert r.valido and "el area por partes (0.56800 m2) no coincide con la del programa (0.60000 m2)" in r.avisos[0]
    viga["medidas"]["espesor_alma"] = 0.7
    assert "el alma no cabe en el ala o en el bulbo" in errores(puente)


def test_coherencia_de_la_subestructura(puente):
    puente["estribos"][1]["estacion"] = 25.0
    assert "estribos: el de fin esta en 25 y el puente termina en 30" in errores(puente)
    puente["estribos"][1].update(estacion=30.0, apoyo="AP-X", cota_cabezal=-1.0)
    e = errores(puente)
    assert "el apoyo 'AP-X' no esta en apoyos" in e and "la cota del cabezal (-1) queda por encima del apoyo (-1.8)" in e
    puente["estribos"][1].update(apoyo="AP-MOVIL", cota_cabezal=-1.9)
    puente["pilas"] = [{"luz_anterior": "LUZ-1", "estacion": 30.0, "definicion": "P", "apoyo": "AP-MOVIL",
                        "cota_apoyo": -1.8, "cota_cabezal": -1.9, "cabezal": None, "columnas": None}]
    assert "pilas: 1 luces piden 0 pilas y hay 1" in errores(puente)
    puente["pilas"] = []
    puente["diafragmas"] = [{"luz": "LUZ-1", "distancia": 10.0, "estacion": 12.0}]
    assert "diafragmas[0]: distancia 10 y estacion 12 no cuadran con la luz 'LUZ-1'" in errores(puente)


def test_coherencia_de_los_tendones(puente):
    t = puente["tendones"][0]
    t["longitud"] += 0.5
    assert "tendones[0] 'T1': longitud" in errores(puente)
    t["longitud"] -= 0.5
    t.update(viga=5, material="CABLE")
    t["cargas"][0]["patron"] = "TESADO"
    e = errores(puente)
    assert "esta en la viga 5 y el tablero tiene 4" in e and "el material 'CABLE' no esta" in e and "el patron 'TESADO'" in e
    t.update(viga=1, material="TORON", cargas=[])
    assert "tendones[0] 'T1': sin carga de tesado" in validar(puente).avisos
    t["perfil"][3]["distancia_cable"] = 0.0
    assert "las distancias del perfil no crecen" in errores(puente)


def test_coherencia_de_cargas_casos_y_resultados(puente):
    puente["cargas"][0].update(patron="NADA", estacion_final=45.0)
    e = errores(puente)
    assert "cargas[0]: el patron 'NADA' no esta en patrones" in e and "va de 0 a 45 y el puente de 0 a 30" in e
    puente["cargas"] = []
    puente["combinaciones"][0]["terminos"][1]["nombre"] = "SISMO"
    assert "combinaciones[0] 'SERVICIO': 'SISMO' no es un caso definido" in errores(puente)
    puente["combinaciones"] = []
    r = puente["resultados"]
    r["reacciones_base"][0]["caso"] = "MODAL"
    r["fuerzas_tablero"][0].update(corte=9)
    r["tensiones"][0]["caso"] = "FANTASMA"
    e = errores(puente)
    assert "el caso 'MODAL' figura como no analizado" in e and "el corte 9 no esta en cortes" in e
    assert "'FANTASMA' no es un caso ni una combinacion" in e
    r["fuerzas_tablero"][0].update(corte=1, estacion=14.0)
    assert "estacion 14 y el corte 1 esta en 15" in errores(puente)


def test_nombres_repetidos_y_huella_obligatoria(puente):
    puente["materiales"].append(dict(puente["materiales"][0]))
    assert "materiales: nombres repetidos: H-VIGA" in errores(puente)
    puente["materiales"].pop()
    puente["origen"]["programa"] = "CSiBridge"
    assert "una foto de CSiBridge debe traer la huella del modelo" in errores(puente)
    puente["no_leido"] = [{"campo": "eje.peraltes", "motivo": "sin comprobar"}]
    puente["origen"]["programa"] = "sintetico"
    assert validar(puente).avisos == ("no leido: eje.peraltes (sin comprobar)",)


def test_computos_iguales_a_la_cuenta_a_mano(puente):
    c = computar(puente)
    # Vigas: 4 x 0.568 m2 x 30 m = 68.16 m3. Losa: 10 x 0.2 x 30 = 60 m3. A 24 kN/m3: 1635.84 + 1440 = 3075.84 kN.
    por = {p["partida"] + "/" + str(p["material"]): p for p in c["partidas"] if p["unidad"] == "m3" and "Hormigon" in p["partida"]}
    assert por["Hormigon de vigas/H-VIGA"]["cantidad"] == pytest.approx(68.16)
    assert por["Hormigon de vigas/H-VIGA"]["base"] == "4 vigas x 0.568000 m2 (area del programa) x 30 m"
    assert por["Hormigon de losa/H-LOSA"]["cantidad"] == pytest.approx(60.0)
    assert c["resumen"]["hormigon_m3"] == pytest.approx(128.16) and c["resumen"]["peso_hormigon_kN"] == pytest.approx(3075.84)
    assert c["resumen"]["peso_hormigon_kN"] == pytest.approx(puente["resultados"]["reacciones_base"][0]["FZ"])
    # Tendones: parabola de 30 m y 0.9 m de flecha en 10 tramos; L ~ 30 + 8 f2 / (3 L) = 30.072 m.
    largo = puente["tendones"][0]["longitud"]
    assert largo == pytest.approx(30.0 + 8 * 0.9**2 / (3 * 30.0), abs=2e-3)
    assert c["resumen"]["tendones_m"] == pytest.approx(2 * largo) and c["resumen"]["numero_tendones"] == 2
    toron = next(t for t in c["por_material"] if t["material"] == "TORON")
    assert toron["volumen_m3"] == pytest.approx(2 * largo * 0.0014) and toron["masa_t"] == pytest.approx(toron["peso_kN"] / 9.80665)
    assert [n["elemento"] for n in c["no_computado"]] == ["subestructura (estribos y pilas)"]


def test_computos_sin_dato_no_se_estiman(puente):
    puente["secciones"]["vigas"][0]["propiedades"] = None           # sin el area del programa, la calcula por partes
    assert "area por partes" in computar(puente)["partidas"][1]["base"]
    puente["materiales"][2]["peso_especifico"] = 0.0                # un toron sin peso no pesa cero: no se sabe
    assert next(t for t in computar(puente)["por_material"] if t["material"] == "TORON")["peso_kN"] is None
    puente["secciones"]["tableros"][0]["espesor_losa"] = None
    c = computar(puente)
    assert {"elemento": "losa de LUZ-1", "motivo": "el tablero no trae ancho o espesor de losa"} in c["no_computado"]
    puente["luces"][0]["tablero"] = "NO"
    with pytest.raises(ValueError, match="no es valido"):
        computar(puente)


def test_computos_de_vigas_t(puente):
    t = puente["secciones"]["tableros"][0]
    t.update(tipo="vigas-t", tipo_csibridge=7, canto_total=1.6, vigas=None, separaciones=None, material_vigas="H-VIGA",
             alma={"exterior": 0.4, "interior": 0.3})
    almas = next(p for p in computar(puente)["partidas"] if "almas" in p["elemento"])
    assert almas["cantidad"] == pytest.approx((2 * 0.4 + 2 * 0.3) * 1.4 * 30) and almas["material"] == "H-VIGA"


def test_csv_de_computos(puente):
    lineas = puente_json.a_csv(computar(puente)).splitlines()
    assert lineas[0] == "partida;elemento;material;cantidad;unidad;base"
    assert lineas[1].startswith("Hormigon de losa;LUZ-1 (30 m);H-LOSA;60,000000;m3;")


def test_comparar_dos_fotos(puente):
    otra = copy.deepcopy(puente)
    assert comparar(puente, otra) == []
    otra["origen"]["extraido"] = "2027-01-01T00:00:00"              # la fecha de la foto no es un cambio del puente
    otra["materiales"].reverse()                                     # ni el orden de una lista con nombres
    otra["secciones"]["tableros"][0]["espesor_losa"] = 0.22
    otra["tendones"].pop()
    otra["patrones"].append({"nombre": "VIENTO", "tipo_csibridge": 6, "peso_propio": 0.0})
    otra["resultados"]["reacciones_base"][0]["FZ"] *= 1 + 1e-12      # ruido numerico
    cambios = {c["ruta"]: c for c in comparar(puente, otra)}
    assert set(cambios) == {"secciones.tableros[TAB].espesor_losa", "tendones[T2]", "patrones[VIENTO]"}
    assert cambios["secciones.tableros[TAB].espesor_losa"] == {
        "ruta": "secciones.tableros[TAB].espesor_losa", "cambio": "valor", "antes": 0.2, "despues": 0.22}
    assert cambios["tendones[T2]"]["cambio"] == "quitado" and cambios["patrones[VIENTO]"]["cambio"] == "nuevo"


def test_huella_y_foto_al_dia(puente, tmp_path):
    modelo = tmp_path / "modelo.bdb"
    modelo.write_bytes(b"abc")
    h = puente_json.huella_de(str(modelo))
    assert h["valor"] == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" and h["bytes"] == 3
    puente["origen"].update(ruta=str(modelo), huella=h)
    assert puente_json.foto_al_dia(puente)[0]
    modelo.write_bytes(b"abcd")
    bien, motivo = puente_json.foto_al_dia(puente)
    assert not bien and "el modelo cambio despues de la foto" in motivo
    assert puente_json.foto_al_dia(puente, str(tmp_path / "no.bdb")) == (False, "no existe el modelo %s" % (tmp_path / "no.bdb"))


def test_linea_de_comandos(puente, tmp_path, capsys):
    bueno, malo = tmp_path / "bueno.json", tmp_path / "malo.json"
    bueno.write_text(json.dumps(puente), encoding="utf-8")
    puente["luces"][0]["longitud"] = 1.0
    malo.write_text(json.dumps(puente), encoding="utf-8")
    assert main(["validar", str(bueno)]) == 0 and "VALIDO (0 errores, 0 avisos)" in capsys.readouterr().out
    assert main(["validar", str(malo)]) == 1 and "ERROR  luces[0]" in capsys.readouterr().out
    assert main(["comparar", str(bueno), str(bueno)]) == 0 and main(["comparar", str(bueno), str(malo)]) == 1
    assert "valor    luces[LUZ-1].longitud: 30.0 -> 1.0" in capsys.readouterr().out
    salida = tmp_path / "computos.csv"
    assert main(["computos", str(bueno), str(salida)]) == 0 and salida.read_text(encoding="utf-8-sig").count("\n") == 7
    with pytest.raises(FileExistsError):
        main(["computos", str(bueno), str(salida)])
    assert main(["al-dia", str(bueno)]) == 1 and main([]) == 2 and main(["otra", "x"]) == 2
    r = subprocess.run([sys.executable, "-m", "puente_json", "validar", str(bueno)], cwd=str(RAIZ), capture_output=True, text=True)
    assert r.returncode == 0 and "VALIDO" in r.stdout


def test_un_tablero_variable_no_se_computa(puente):
    puente["luces"][0]["seccion_variable"] = True
    c = computar(puente)
    assert c["resumen"]["hormigon_m3"] == 0 and c["resumen"]["tendones_m"] > 60
    assert c["no_computado"][0] == {"elemento": "losa y vigas de LUZ-1",
                                    "motivo": "el tablero varia a lo largo de la luz y la foto solo trae el de partida"}


def _terreno() -> dict:
    return {"origen": {"tipo": "civil3d-mcp", "superficie": "TERRENO-EJEMPLO", "alineamiento": "EJE", "leido": "2026-12-24T14:00:00"},
            "perfil_eje": [{"estacion": 0.0, "cota": -6.0}, {"estacion": 15.0, "cota": -9.5}, {"estacion": 30.0, "cota": -5.0}],
            "cortes": [{"nombre": "E-1", "estacion": 0.0, "giro_deg": 10.0,
                        "puntos": [{"u": -8.0, "cota": -6.2}, {"u": 0.0, "cota": -6.0}, {"u": 8.0, "cota": -5.7}]},
                       {"nombre": "centro LUZ-1", "estacion": 15.0, "giro_deg": 0.0,
                        "puntos": [{"u": -8.0, "cota": -9.0}, {"u": 8.0, "cota": -9.9}]}],
            "via": {"estacion": 0.0, "bombeo": {"izquierda": -0.02, "derecha": -0.02},
                    "puntos": [{"codigos": ["Crown"], "desfase": 0.0, "desnivel": 0.0},
                               {"codigos": ["ETW"], "desfase": 3.65, "desnivel": -0.073}]}}


def test_un_puente_que_viene_de_civil3d_no_necesita_huella_y_puede_traer_terreno(puente):
    jsonschema = pytest.importorskip("jsonschema")
    puente["origen"].update(programa="Civil 3D", extractor="civil3d-puente", bloqueado=False)
    puente["terreno"] = _terreno()
    assert validar(puente).valido
    jsonschema.Draft202012Validator(puente_json.cargar_esquema()).validate(puente)
    puente["terreno"] = None
    assert validar(puente).valido
    puente["origen"]["programa"] = "Revit"
    assert "no es uno de" in errores(puente)


def test_coherencia_del_terreno(puente):
    puente["terreno"] = _terreno()
    t = puente["terreno"]
    t["perfil_eje"][2]["estacion"] = 15.0
    assert "terreno.perfil_eje: las estaciones no crecen" in errores(puente)
    t["perfil_eje"][2]["estacion"] = 30.0
    t["cortes"][1].update(nombre="E-1", estacion=45.0)
    t["cortes"][0]["puntos"][2]["u"] = -1.0
    e = errores(puente)
    assert "terreno.cortes: nombres repetidos: E-1" in e and "terreno.cortes[1] 'E-1': esta en 45 y el eje va de 0 a 30" in e
    assert "terreno.cortes[0] 'E-1': los puntos no van de izquierda a derecha" in e
    puente["terreno"] = _terreno()
    puente["terreno"]["cortes"][0]["puntos"] = [{"u": 0.0, "cota": 1.0}]
    assert "hacen falta al menos 2 elementos" in errores(puente)
    puente["terreno"] = {**_terreno(), "pendiente_media": 0.1}
    assert "terreno: 'pendiente_media' no esta en el contrato" in errores(puente)
    puente["terreno"] = _terreno()
    puente["terreno"]["via"] = None                      # la via es opcional
    assert validar(puente).valido


def test_el_eje_de_civil3d_debe_cuadrar_con_la_foto(puente):
    doc = {"formato": "eje-puente", "version": "1.0", "id": "eje-inventado",
           "planta": {"estacion_inicial": 0.0, "elementos": []},
           "apoyos": [{"nombre": "E-1", "estacion": 0.0, "tipo": "estribo"}, {"nombre": "E-2", "estacion": 30.0, "tipo": "estribo"}]}
    puente["eje"]["eje_puente"] = doc
    assert validar(puente).valido                        # su forma se valida con su propio esquema, no aqui
    doc["apoyos"][1]["estacion"] = 32.0
    assert "eje.eje_puente: sus apoyos estan en [0.0, 32.0] y las luces de la foto dan [0.0, 30.0]" in errores(puente)
    doc["apoyos"] = []
    doc["planta"]["estacion_inicial"] = 100.0
    assert "eje.eje_puente: su planta empieza en 100 y el eje de la foto en 0" in errores(puente)
    doc.update(formato="otro")
    assert errores(puente) == "eje.eje_puente: no es un documento eje-puente 1.0"
