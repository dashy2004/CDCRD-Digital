"""Herramientas de la etapa 2 con COM simulado. No equivalen a verificacion viva (ver tests_vivos)."""
import json
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

import comthread
import Bridge as modulo_bridge
from Bridge import Bridge
from carga_viva import tramos
from cargas import PERFILES
from com_falso import Mundo

DOCS = Path(__file__).resolve().parents[1] / "docs"


@pytest.fixture
def bm(tmp_path, monkeypatch):
    monkeypatch.setattr(modulo_bridge, "CARPETA_SEGURA", str(tmp_path))
    b = Bridge(turno=None)
    b._model = Mundo(str(tmp_path / "copia-prueba.bdb"))
    return b, b._model


@pytest.fixture
def armado(bm):
    """Modelo con todas las definiciones, dos luces y dos carriles."""
    b, m = bm
    for r in (b.crear_eje("EJE", 50.0), b.crear_tablero_vigas_t("TAB", "C35", 10.0, 1.6, 0.2, 0.4, 4, 1.25),
              b.crear_apoyo("AP", ["fijo"] * 2 + ["libre"] * 4), b.crear_estribo("EST"),
              b.crear_pila("PILA", "CAB", 10.0, "COL", 6.0, [2.5, 7.5]), b.crear_diafragma("DIA", 0.3),
              b.crear_puente("PTE", "EJE", "TAB", [25.0, 25.0], "EST", "AP", "AP", -1.6, -1.7, ["PILA"], "AP"),
              b.crear_carril("C1", "EJE", 0.0, 50.0, -1.8, 3.6), b.crear_carril("C2", "EJE", 0.0, 50.0, 1.8, 3.6)):
        assert r["ok"], r
    return b, m


# ---- guardas de escritura ------------------------------------------------------

def test_no_escribe_fuera_de_la_carpeta_segura(bm):
    b, m = bm
    m.archivo = r"C:\Otro\modelo.bdb"
    m.estados = {"DEAD": 4}
    for r in (b.crear_eje("E", 10.0), b.crear_estribo("E"), b.actualizar_puente("P"), b.desbloquear_modelo(),
              b.set_units("kN, mm, C"), b.agregar_diafragma("P", "L", 1.0, "D"),
              b.crear_carril("C", "E", 0.0, 1.0, 0.0, 3.0),
              b.crear_vehiculo("AASHTO", "camion"), b.crear_caso_movil("M", "AASHTO", ["C"]),
              b.analizar(r"C:\Otro\y.bdb", ["DEAD"]), b.leer_reaccion_base("DEAD"), b.leer_fuerzas_tablero("P", "DEAD")):
        assert not r["ok"] and "copia" in r["error"]
    assert m.llamadas == [] and m.unidades == 6


def test_carpeta_con_el_mismo_prefijo_no_vale(bm, tmp_path):
    b, m = bm
    m.archivo = str(tmp_path) + "-otra\\x.bdb"
    assert not b.crear_estribo("E")["ok"]


def test_modelo_bloqueado_u_otras_unidades(bm):
    b, m = bm
    m.bloqueado = True
    assert "bloqueado" in b.crear_estribo("E")["error"]
    m.bloqueado, m.unidades = False, 5
    assert "unidades" in b.crear_estribo("E")["error"]
    assert m.llamadas == []


@pytest.mark.parametrize("ajeno", [r"C:\Otro\trabajo.bdb", "", "(Untitled)"])
def test_abrir_no_reemplaza_un_modelo_ajeno_sin_permiso(bm, tmp_path, ajeno):
    b, m = bm
    (tmp_path / "copia.bdb").write_bytes(b"x")
    copia = str(tmp_path / "copia.bdb")
    assert b.abrir_modelo(copia)["ok"]
    m.archivo = ajeno
    assert "reemplazar=True" in b.abrir_modelo(copia)["error"] and m.archivo == ajeno
    assert b.abrir_modelo(copia, reemplazar=True)["ok"] and m.archivo == copia


def test_union_hacia_fuera_no_vale(bm, tmp_path, monkeypatch):
    b, _ = bm
    real = modulo_bridge.os.path.realpath
    monkeypatch.setattr(modulo_bridge.os.path, "realpath",
                        lambda p: r"C:\Otro\x.bdb" if "union" in str(p) else real(p))
    assert not b.guardar_copia(str(tmp_path / "union" / "x.bdb"))["ok"]


def test_unidades_que_no_cambian_son_error(bm):
    b, m = bm
    assert b.set_units("kN, mm, C")["ok"] and m.unidades == 5
    m.no_guarda = {"SetPresentUnits"}
    assert not b.set_units("kN, m, C")["ok"]
    m.no_guarda, m.fallas = set(), {"SetPresentUnits": 1}
    assert "devolvio 1" in b.set_units("kN, m, C")["error"]


def test_todo_el_trabajo_com_va_por_un_solo_hilo(bm, monkeypatch):
    """Con el ejecutor de verdad: ninguna herramienta toca COM desde el hilo que la llama."""
    b, m = bm
    with ThreadPoolExecutor(max_workers=1) as ex:
        hilo = ex.submit(threading.get_ident).result()
        monkeypatch.setattr(comthread, "get_executor", lambda: ex)
        monkeypatch.setattr(comthread, "_COM_THREAD_ID", hilo)
        assert b.crear_estribo("E")["ok"] and b.listar_puente()["ok"] and b.get_units()["ok"]
        assert m.hilos == {hilo}


def test_las_herramientas_aceptan_todos_sus_argumentos_por_nombre(armado):
    """El servidor MCP llama siempre por nombre: ningun argumento puede chocar con el envoltorio."""
    import inspect
    b, m = armado
    assert b.actualizar_puente(puente="PTE", malla=1.0, segmento_tablero=2.0)["ok"]
    assert b.agregar_diafragma(puente="PTE", luz="LUZ-1", distancia=5.0, diafragma="DIA")["ok"]
    for nombre in dir(Bridge):
        f = getattr(b, nombre)
        if nombre.startswith("_") or not callable(f) or not hasattr(f, "__wrapped__"):
            continue
        huecos = [p for p in inspect.signature(f).parameters]
        try:
            f(**{p: None for p in huecos})
        except TypeError as e:
            assert "multiple values" not in str(e), nombre


def test_toda_herramienta_con_com_esta_envuelta():
    sin_com = {"perfil_carga", "estado_turno"}
    publicas = {n for c in Bridge.__mro__[:-1] for n, f in vars(c).items() if callable(f) and not n.startswith("_")}
    assert {n for n in publicas if not hasattr(getattr(Bridge, n), "__wrapped__")} == sin_com


def test_desbloquear(bm):
    b, m = bm
    m.bloqueado = True
    assert b.desbloquear_modelo()["ok"] and not m.bloqueado


# ---- definiciones --------------------------------------------------------------

def test_armado_completo_se_lee_de_vuelta(armado):
    r = armado[0].listar_puente()
    assert r["puentes"] == ["PTE"] and r["carriles"] == ["C1", "C2"] and r["vehiculos"] == []


def test_no_pisa_definiciones(armado):
    b, m = armado
    antes = m.veces("SetAbutment")
    assert "ya existe" in b.crear_estribo("EST")["error"]
    assert "ya existe" in b.crear_carril("C1", "EJE", 0.0, 50.0, 0.0, 3.6)["error"]
    assert "ya existe" in b.crear_puente("PTE", "EJE", "TAB", [25.0], "EST", "AP", "AP", -1.6, -1.7)["error"]
    assert m.veces("SetAbutment") == antes


def test_tablero_area_y_vigas(bm):
    r = bm[0].crear_tablero_vigas_t("T", "C35", 10.0, 1.6, 0.2, 0.4, 4, 1.25)
    assert r["vigas"] == 4 and r["area_m2"] == pytest.approx(10 * 0.2 + 4 * 0.4 * 1.4)


def test_tablero_invalido_segun_csibridge(bm):
    b, m = bm
    m.BridgeModeler_1.DeckSection.aviso = "vigas solapadas"
    assert "vigas solapadas" in b.crear_tablero_vigas_t("T", "C35", 10.0, 1.6, 0.2, 0.4, 4, 1.25)["error"]


@pytest.mark.parametrize("cambio", [{"vigas": 2}, {"espesor_losa": 1.6}, {"ancho": 0}, {"altura": float("nan")},
                                    {"material": " "}, {"vigas": 3.5}, {"ancho": 4.0}])
def test_tablero_entradas_malas(bm, cambio):
    b, m = bm
    datos = dict(nombre="T", material="C35", ancho=10.0, altura=1.6, espesor_losa=0.2, espesor_alma=0.4, vigas=4,
                 voladizo=1.25)
    assert not b.crear_tablero_vigas_t(**{**datos, **cambio})["ok"]
    assert m.llamadas == []


def test_apoyo_codigos_y_validacion(bm):
    b, m = bm
    assert b.crear_apoyo("A", ["fijo", "fijo", "libre", "libre", "libre", "libre"])["grados"]["U3"] == "libre"
    assert m.argumentos("SetBearingUser")[1] == [2, 2, 1, 1, 1, 1]
    assert not b.crear_apoyo("B", ["fijo"] * 5)["ok"]
    assert not b.crear_apoyo("B", ["fijo"] * 5 + ["resorte"])["ok"]


def test_pila_columnas_dentro_del_cabezal(bm):
    b, _ = bm
    assert not b.crear_pila("P", "CAB", 10.0, "COL", 6.0, [2.5, 12.0])["ok"]
    assert not b.crear_pila("P", "CAB", 10.0, "COL", 6.0, [])["ok"]
    assert not b.crear_pila("P", "", 10.0, "COL", 6.0, [2.5])["ok"]
    assert not b.crear_pila("P", "CAB", 10.0, " ", 6.0, [2.5])["ok"]
    assert bm[1].BridgeModeler_1.Bent.nombres == []


def test_codigo_de_retorno_distinto_de_cero(bm):
    b, m = bm
    m.fallas["SetSolid"] = 1
    r = b.crear_diafragma("D", 0.3)
    assert "SetSolid devolvio 1" in r["error"] and r["a_medias"] == ["diafragma 'D'"]
    assert "a_medias" not in b.crear_diafragma("D", 0.3)          # ya existe: esta vez no creo nada


def test_lectura_distinta_es_error(bm):
    b, m = bm
    m.altera["GetSolid"] = lambda s: [0.25, *s[1:]]
    assert "se escribio 0.3 y se leyo 0.25" in b.crear_diafragma("D", 0.3)["error"]


PUENTE = ("P2", "EJE", "TAB", [25.0, 25.0], "EST", "AP", "AP", -1.6, -1.7, ["PILA"], "AP")


@pytest.mark.parametrize("metodo,accion", [
    ("SetHorizontalLayoutData", lambda b: b.crear_eje("N", 30.0)),
    *[(s, lambda b: b.crear_tablero_vigas_t("N", "C35", 10.0, 1.6, 0.2, 0.4, 4, 1.25)) for s in (
        "SetGeneralData", "SetSlabThicknessData", "SetExteriorGirderData", "SetInteriorGirderData",
        "SetLeftOverhangDimensions", "SetRightOverhangDimensions")],
    ("SetBearingUser", lambda b: b.crear_apoyo("N", ["fijo"] * 6)),
    ("SetAbutment", lambda b: b.crear_estribo("N")),
    ("SetColumnData", lambda b: b.crear_pila("N", "CAB", 10.0, "COL", 6.0, [5.0])),
    ("SetGeneralData", lambda b: b.crear_pila("N", "CAB", 10.0, "COL", 6.0, [5.0])),
    ("SetSolid", lambda b: b.crear_diafragma("N", 0.3)),
    *[(s, lambda b: b.crear_puente(*PUENTE)) for s in (
        "SetSpanLayoutByLength", "SetDeckSectionAssigns", "SetSubstructureAssignment", "SetBearingAssignment",
        "SetBentAssignment", "SetBentLocation")],
    ("DiaphragmAssign", lambda b: b.agregar_diafragma("PTE", "LUZ-1", 5.0, "DIA")),
    ("SetLaneFromLayoutLine", lambda b: b.crear_carril("N", "EJE", 0.0, 50.0, 0.0, 3.6)),
    ("SetVerticalLoads", lambda b: b.crear_vehiculo("AASHTO", "camion", 1.8, 3.0)),
    *[(s, lambda b: [b.crear_vehiculo("AASHTO", c) for c in ("camion", "tandem")] and
       b.crear_caso_movil("N", "AASHTO", ["C1", "C2"])) for s in ("SetLoads", "SetLanesLoaded", "SetMultiLaneSF")],
])
@pytest.mark.parametrize("modo", ["no guarda", "codigo 1"])
def test_devuelve_0_sin_guardar_o_codigo_1(armado, modo, metodo, accion):
    b, m = armado
    m.no_guarda, m.fallas = ({metodo}, {}) if modo == "no guarda" else (set(), {metodo: 1})
    r = accion(b)
    assert not r["ok"] and "ya existe" not in r["error"], r


# ---- objeto de puente ----------------------------------------------------------

def test_puente_fija_todas_las_cotas(armado):
    _, m = armado
    bo = m.BridgeModeler_1.BridgeObject
    for lado in (1, 2):
        assert bo.AbutmentAssign.datos[("SubstructureAssignment", "PTE", lado)][2] == -1.7
        assert bo.AbutmentAssign.datos[("BearingAssignment", "PTE", lado)][3] == -1.6
    assert bo.BentAssign.datos[("BentLocation", "PTE", "LUZ-1")][0] == -1.7
    assert bo.BentAssign.datos[("BearingAssignment", "PTE", "LUZ-1", 1)][3] == -1.6


@pytest.mark.parametrize("cambio,texto", [
    ({"pilas": []}, "exactamente una pila"), ({"luces": [30.0, 30.0]}, "suman"), ({"tablero": "NO"}, "tablero sin definir"),
    ({"apoyo_pilas": ""}, "apoyo_pilas"), ({"cota_cabezales": -1.0}, "por encima"), ({"pilas": ["X"]}, "pila sin definir")])
def test_puente_entradas_malas(armado, cambio, texto):
    b, m = armado
    datos = dict(nombre="OTRO", eje="EJE", tablero="TAB", luces=[25.0, 25.0], estribo="EST", apoyo_inicial="AP",
                 apoyo_final="AP", cota_apoyos=-1.6, cota_cabezales=-1.7, pilas=["PILA"], apoyo_pilas="AP")
    r = b.crear_puente(**{**datos, **cambio})
    assert not r["ok"] and texto in r["error"]
    assert m.BridgeModeler_1.BridgeObject.nombres == ["PTE"]


def test_diafragma_y_actualizar(armado):
    b, m = armado
    assert b.agregar_diafragma("PTE", "LUZ-1", 12.5, "DIA")["total"] == 1
    m.pendientes = ["PTE"]
    assert b.actualizar_puente("PTE")["areas"] == 7
    assert m.argumentos("Update")[:4] == ("PTE", 4, 2, 1.2)
    assert not b.actualizar_puente("NO-EXISTE")["ok"]
    for luz, d in (("LUZ-9", 5.0), ("LUZ-1", 25.0)):
        assert not b.agregar_diafragma("PTE", luz, d, "DIA")["ok"]
    m.n_areas = 0
    assert "no tiene areas" in b.actualizar_puente("PTE")["error"]


# ---- carga viva ----------------------------------------------------------------

@pytest.mark.parametrize("perfil", sorted(PERFILES))
def test_vehiculo_lleva_IM_en_los_ejes(armado, perfil):
    b, m = armado
    r = b.crear_vehiculo(perfil, "camion")
    d, im = PERFILES[perfil], 1 + PERFILES[perfil]["IM"]
    assert r["ejes_con_IM_kN"] == pytest.approx([p * im for p in d["camion_kN"]])
    nombre, sfu, sfe, n, tipos, dmin, dmax, carril, _, _, ejes, _, _ = m.argumentos("SetVerticalLoads")
    assert (nombre, sfu, sfe, n, tipos) == (perfil + "-CAMION", 1.0, 1.0, 4, [1, 3, 4, 2])
    assert carril == [d["carril_kN_m"]] * 4 and ejes[-1] == 0.0 and dmax[1] == 0.0
    assert "1+IM" in m.argumentos("SetNotes")[1] and r["fuente"] == d["fuente"]


def test_vehiculo_factores_distintos_de_uno_es_error(armado):
    b, m = armado
    m.altera["GetVerticalLoads"] = lambda s: [1.0, 1.33, *s[2:]]
    assert "factores de escala" in b.crear_vehiculo("AASHTO", "tandem")["error"]


def test_perfil_obligatorio_y_aviso_de_vigencia(armado):
    b, _ = armado
    assert not b.crear_vehiculo("", "camion")["ok"]
    assert not b.crear_vehiculo("HL-93", "camion")["ok"]
    assert not b.crear_vehiculo("AASHTO", "grua")["ok"]
    assert "PENDIENTE" in b.crear_vehiculo("MOPC-U2", "camion")["aviso"]
    assert b.crear_vehiculo("AASHTO", "camion")["aviso"] == ""


def test_anchos_declarados(armado):
    b, m = armado
    r = b.crear_vehiculo("AASHTO", "tandem", ancho_eje=1.8, ancho_carga_carril=3.0)
    a = m.argumentos("SetVerticalLoads")
    assert a[8] == [3] * 3 and a[9] == [3.0] * 3 and a[11] == [2] * 3 and a[12] == [1.8] * 3
    assert r["ancho_eje_m"] == 1.8 and r["ancho_carga_carril_m"] == 3.0


def test_anchos_por_defecto_salen_del_perfil(armado):
    r = armado[0].crear_vehiculo("MOPC-U2", "camion")
    assert (r["ancho_eje_m"], r["ancho_carga_carril_m"]) == (1.8, 3.0)


def test_tramos_no_tocan_el_perfil():
    antes = json.dumps(PERFILES, default=str)
    tramos(PERFILES["AASHTO"], "camion")
    assert json.dumps(PERFILES, default=str) == antes


def test_caso_movil(armado):
    b, m = armado
    assert "vehiculo sin definir" in b.crear_caso_movil("MOV", "AASHTO", ["C1"])["error"]
    for c in ("camion", "tandem"):
        assert b.crear_vehiculo("AASHTO", c)["ok"]
    r = b.crear_caso_movil("MOV", "AASHTO", ["C1", "C2"])
    assert r["ok"], r
    assert r["presencia_multiple"] == [1.2, 1.0] and r["clase"] == "CLASE-MOV"
    assert "dos camiones" in r["aviso"]
    assert m.argumentos("SetLanesLoaded") == ("MOV", 1, 2, ["C1", "C2"])
    assert "ya existe" in b.crear_caso_movil("MOV", "AASHTO", ["C1"])["error"]
    for carriles in ([], ["C1", "C1"], ["NO"]):
        assert not b.crear_caso_movil("MOV2", "AASHTO", carriles)["ok"]


def test_vehiculo_de_dos_camiones(armado):
    """90 % de dos camiones a 15 m, ejes traseros a 4.3 m, mas el 90 % del carril; solo para apoyos."""
    b, m = armado
    r = b.crear_vehiculo_dos_camiones("MOPC-U2")
    assert r["ok"], r
    nombre, _u, _e, n, tipos, dmin, dmax, carril, _tf, _af, ejes, _te, _ae = m.argumentos("SetVerticalLoads")
    assert (nombre, n, tipos) == ("MOPC-U2-DOS-CAMIONES", 7, [1, 3, 3, 4, 3, 3, 2])
    assert dmin == [0.0, 4.3, 4.3, 15.0, 4.3, 4.3, 0.0] and dmax == [0.0] * 7
    assert ejes == pytest.approx([0.9 * 1.33 * p for p in (56, 232, 232, 56, 232, 232, 0)])
    assert carril == pytest.approx([13.5] * 7)
    assert m.argumentos("SetUsage") == ("MOPC-U2-DOS-CAMIONES", True, True, False)
    assert r["factor"] == 0.9 and "0.90" in m.argumentos("SetNotes")[1] and "ya existe" in \
        b.crear_vehiculo_dos_camiones("MOPC-U2")["error"]


def test_uso_del_vehiculo_que_no_se_guarda(armado):
    b, m = armado
    m.no_guarda = {"SetUsage"}
    r = b.crear_vehiculo_dos_camiones("AASHTO")
    assert "uso del vehiculo" in r["error"] and r["a_medias"] == ["vehiculo 'AASHTO-DOS-CAMIONES'"]


def test_caso_movil_incluye_los_dos_camiones_si_existen(armado):
    b, m = armado
    for c in ("camion", "tandem"):
        assert b.crear_vehiculo("AASHTO", c)["ok"]
    sin = b.crear_caso_movil("SIN", "AASHTO", ["C1", "C2"])
    assert not sin["regla_del_90_por_ciento"] and "dos camiones" in sin["aviso"] and len(sin["vehiculos"]) == 2
    assert b.crear_vehiculo_dos_camiones("AASHTO")["ok"]
    con = b.crear_caso_movil("CON", "AASHTO", ["C1", "C2"])
    assert con["regla_del_90_por_ciento"] and con["aviso"] == "" and con["vehiculos"][2] == "AASHTO-DOS-CAMIONES"
    assert m.argumentos("VehicleClass.AddNew")[2] == [1.0, 1.0, 1.0]
    m.no_guarda = {"VehicleClass"}
    assert "vehiculos de la clase" in b.crear_caso_movil("MAL", "AASHTO", ["C1"])["error"]


def test_caso_movil_sobre_la_rigidez_de_las_etapas(armado):
    b, m = armado
    for c in ("camion", "tandem"):
        assert b.crear_vehiculo("AASHTO", c)["ok"]
    assert "no existe el caso" in b.crear_caso_movil_sobre_etapas("V", "AASHTO", ["C1"], "ETAPAS")["error"]
    m.casos_de_patron.append("ETAPAS")
    r = b.crear_caso_movil_sobre_etapas("V", "AASHTO", ["C1"], "ETAPAS")
    assert r["ok"] and r["rigidez_de"] == "ETAPAS" and m.argumentos("SetInitialCase") == ("V", "ETAPAS")
    assert b.crear_caso_movil("W", "AASHTO", ["C1"])["rigidez_de"] == "estructura sin cargar"
    m.no_guarda = {"SetInitialCase"}
    assert "caso inicial" in b.crear_caso_movil_sobre_etapas("X", "AASHTO", ["C1"], "ETAPAS")["error"]


def test_carril_estaciones(armado):
    assert not armado[0].crear_carril("C3", "EJE", 50.0, 0.0, 0.0, 3.6)["ok"]
    assert not armado[0].crear_carril("C3", "NO", 0.0, 50.0, 0.0, 3.6)["ok"]
    assert "estacion" in armado[0].crear_carril("C3", "EJE", 0.0, 500.0, 0.0, 3.6)["error"]


# ---- analisis y resultados -----------------------------------------------------

def test_analizar_guarda_antes_en_archivo_nuevo(armado, tmp_path):
    b, m = armado
    m.estados = {"DEAD": 4, "MODAL": 1}
    ruta = str(tmp_path / "analisis.bdb")
    assert b.analizar(ruta, ["DEAD"])["archivo"] == ruta
    orden = [n for n, _ in m.llamadas if n in ("Save", "SetRunCaseFlag", "RunAnalysis")]
    assert orden == ["Save", "SetRunCaseFlag", "SetRunCaseFlag", "RunAnalysis"]
    assert "ya existe" in b.analizar(ruta, ["DEAD"])["error"]
    assert m.veces("RunAnalysis") == 1


def test_analizar_no_corre_si_algo_falta(armado, tmp_path):
    b, m = armado
    assert "sin definir" in b.analizar(str(tmp_path / "a.bdb"), ["NO"])["error"]
    assert not b.analizar(str(tmp_path / "a.bdb"), [])["ok"]
    assert not b.analizar(r"C:\Otro\a.bdb", ["DEAD"])["ok"]
    assert not b.analizar(str(tmp_path / "a.sdb"), ["DEAD"])["ok"]
    m.pendientes = ["PTE"]
    assert "sin actualizar" in b.analizar(str(tmp_path / "a.bdb"), ["DEAD"])["error"]
    m.pendientes, m.fallas["SaveSinArchivo"] = [], True
    assert "no existe" in b.analizar(str(tmp_path / "a.bdb"), ["DEAD"])["error"]
    assert m.veces("RunAnalysis") == 0


def test_caso_que_no_termina_se_declara(armado, tmp_path):
    b, m = armado
    m.estados = {"DEAD": 3}
    r = b.analizar(str(tmp_path / "a.bdb"), ["DEAD"])
    assert not r["ok"] and r["estados"] == {"DEAD": 3}


def test_reaccion_de_base(bm):
    b, m = bm
    m.estados, m.base = {"DEAD": 4, "MOV": 4, "VIENTO": 1}, [("LinStatic", 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0)]
    m.casos_moviles = {"MOV"}
    assert b.leer_reaccion_base("DEAD")["filas"][0]["FZ"] == 3.0
    assert "leer_fuerzas_tablero" in b.leer_reaccion_base("MOV")["error"]
    assert "no esta analizado" in b.leer_reaccion_base("VIENTO")["error"]
    m.base = []
    assert "no devolvio filas" in b.leer_reaccion_base("DEAD")["error"]


def test_reacciones_por_apoyo_usan_el_eje_local_vertical(bm):
    """Los nudos del Bridge Modeler tienen el eje 1 vertical; los normales, el 3."""
    b, m = bm
    m.estados = {"DEAD": 4, "MOV": 4}
    m.coordenadas = {"P": (25.0, 0.0, 2.0), "E": (0.0, 0.0, 8.0), "N": (9.0, 0.0, 0.0), "V": (1.0, 1.0, 1.0)}
    m.ejes_de_nudo = {"P": (90.0, -90.0, 0.0), "E": (90.0, -90.0, 0.0)}
    m.reacciones = {"P": [(None, 300.0, 0.0, 7.0)], "E": [(None, 100.0, 5.0, 0.0)], "N": [(None, 0.0, 0.0, 50.0)],
                    "V": [(None, 0.0, 0.0, 0.0)]}
    m.base = [("LinStatic", 0.0, 0.0, 0.0, 450.0, 0.0, 0.0, 0.0)]
    r = b.leer_reacciones_apoyo("DEAD")
    assert r["ok"], r
    assert [(p["nudo"], p["vertical_max"]) for p in r["apoyos"]] == [("E", 100.0), ("N", 50.0), ("P", 300.0)]
    assert r["suma_igual_a_la_base"] and r["aviso"] == ""
    m.base = [("LinStatic", 0.0, 0.0, 0.0, 999.0, 0.0, 0.0, 0.0)]
    assert "no da la reaccion de base" in b.leer_reacciones_apoyo("DEAD")["error"]


def test_reacciones_en_carga_movil_y_ejes_inclinados(bm):
    b, m = bm
    m.estados, m.casos_moviles = {"MOV": 4}, {"MOV"}
    m.coordenadas, m.ejes_de_nudo = {"P": (25.0, 0.0, 2.0)}, {"P": (90.0, -90.0, 0.0)}
    m.reacciones = {"P": [("Max", 2587.5, 0.0, 523.9), ("Min", 0.0, 0.0, -523.9)]}
    r = b.leer_reacciones_apoyo("MOV")
    assert r["apoyos"] == [{"nudo": "P", "x": 25.0, "y": 0.0, "z": 2.0, "vertical_max": 2587.5, "vertical_min": 0.0}]
    assert "no es simultanea" in r["aviso"] and not r["suma_igual_a_la_base"]
    m.ejes_de_nudo = {"P": (0.0, 30.0, 0.0)}
    assert "ningun eje local vertical" in b.leer_reacciones_apoyo("MOV")["error"]
    m.reacciones = {"P": [("Max", 0.0, 0.0, 0.0), ("Min", 0.0, 0.0, 0.0)]}
    assert "ningun nudo tiene reaccion" in b.leer_reacciones_apoyo("MOV")["error"]
    assert "no esta analizado" in b.leer_reacciones_apoyo("OTRO")["error"]


def test_fuerzas_de_tablero(bm):
    b, m = bm
    m.estados = {"MOV": 4}
    assert "no tiene cortes" in b.leer_fuerzas_tablero("PTE", "MOV")["error"]
    m.cortes = [(2, 0.0), (1, 10.0)]
    fila = lambda v, mo: [2, ("MOV",) * 2, ("Max", "Min"), (0.0,) * 2, (0.0,) * 2, v, (0.0,) * 2, (0.0,) * 2,
                          (0.0,) * 2, mo, 0]
    m.fuerzas = {0: fila((5.0, -9.0), (0.0, 0.0)), 1: fila((3.0, -4.0), (80.0, -20.0))}
    c = b.leer_fuerzas_tablero("PTE", "MOV")["cortes"]
    assert c[0]["lado"] == "despues" and c[0]["V_min"] == -9.0
    assert c[1] == {"estacion": 10.0, "lado": "antes", "V_max": 3.0, "V_min": -4.0, "M_max": 80.0, "M_min": -20.0}


# ---- catalogo ------------------------------------------------------------------

def test_catalogo_cubre_lo_que_usa_el_servidor():
    cat = json.loads((DOCS / "oapi-catalog.json").read_text(encoding="utf-8"))
    assert cat["schema"] == "cdcrd-oapi-catalog/1" and cat["method_count"] == len(cat["methods"])
    firmas = {(m["interface"].split(".")[-1], m["name"]): m["parameter_names"] for m in cat["methods"]}
    assert len(firmas[("cBMVehicle", "SetVerticalLoads")]) == 13
    assert ("cBridgeModeler_1", "get_BridgeObject") in firmas
    assert "crear_puente" in cat["mcp_tools"]
