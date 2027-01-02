"""Pruebas del JSON de CYPE Connect contra la guia oficial. Edificio y esfuerzos inventados."""
import json
import sys
from pathlib import Path

AQUI = Path(__file__).parent
sys.path.insert(0, str(AQUI.parent))

import json_cype_connect as jcc  # noqa: E402

E2K = str(AQUI / "edificio_inventado.e2k")


def test_guid_estable_de_22_caracteres():
    assert len(jcc.guid("a")) == 22 and jcc.guid("a") == jcc.guid("a") != jcc.guid("b")


def test_geometria_solo_acero_en_metros_y_n_mm2():
    modelo, r = jcc.geometria(E2K)
    mo = modelo["model"]
    assert modelo["modelVersion"] == 1
    assert r["barras"] == 1 and r["omitidas"] == {"no es acero": 16}
    acero = mo["materials"][0]["steel"]
    assert (acero["E"], acero["fy"], acero["fu"]) == (200000.0, 345.0, 450.0)
    assert round(acero["unitWeight"], 2) == 76.97                      # kN/m3
    tubo = mo["sections"][0]["circularTube"]
    assert (tubo["diameter"], tubo["thickness"]) == (0.168, 0.007)
    b = mo["members"][0]
    assert (b["x1"], b["y1"], b["z1"], b["x2"], b["y2"], b["z2"]) == (0.0, 0.0, 6.5, 3.0, 0.0, 5.0)
    assert len(mo["nodes"]) == 2 and len(mo["nodeMembersConnections"]) == 2
    assert jcc.validar(modelo) == []


def test_signos_como_el_ejemplo_de_la_guia():
    # Viga biapoyada de 5 m con 20.24 kN en el centro: en ETABS V2 = -10.12 y M3 = +25.31 (centro).
    cero = dict.fromkeys(jcc.COLUMNAS, 0.0)
    assert jcc.a_ejes_cype({**cero, "V2": -10.12}, +1, 0) == [0.0, 0.0, -10.12, 0.0, 0.0, 0.0]
    assert jcc.a_ejes_cype({**cero, "V2": -10.12, "M3": 25.31}, -1, 0) == [0.0, 0.0, 10.12, 0.0, 25.31, 0.0]
    # Columna que sube: el eje 2 de ETABS (X global) es el y de CYPE y el 3 (Y global) es el z.
    assert jcc.a_ejes_cype({**cero, "P": -100.0, "V2": 5.0, "M3": 7.0}, +1, 1) == [-100.0, 5.0, 0.0, 0.0, 0.0, 7.0]


def test_esfuerzos_desde_csv_y_archivos(tmp_path):
    tabla = tmp_path / "fuerzas.csv"
    tabla.write_text(
        "Story,Brace,Output Case,Station,P,V2,V3,T,M2,M3\n"
        "P2,D1,COMB1,0,-50,1,0,0,0,0\n"
        "P2,D1,COMB1,3.354,-50,-1,0,0,0,2\n"
        "P2,D1,SX,0,30,0,0,0,0,0\n"
        "P2,D1,SX,3.354,30,0,0,0,0,0\n"
        "P1,B1,COMB1,0,0,9,0,0,0,0\n", encoding="utf-8")
    r = jcc.escribir(E2K, str(tmp_path), "inventado", str(tabla), sismicas=("SX",))
    assert r["faltas"] == [] and r["esfuerzos"]["filas_de_barras_fuera_del_modelo"] == 1
    f = json.loads((tmp_path / "inventado.mar3du").read_text(encoding="utf-8"))
    lista = f["loadCombinationGroups"][0]["combinationsList"]
    assert [(c["combinationId"], c["loadSituation"]) for c in lista] == [("COMB1", "persistent"), ("SX", "seismic")]
    seg = f["membersForces"][0]["segments"][0]
    assert seg["localPosJ"] == 3.354102
    assert seg["forcesAtI"][0]["forces"] == [[-50.0, 0.0, 1.0, 0.0, 0.0, 0.0], [30.0, 0.0, 0.0, 0.0, 0.0, 0.0]]
    assert seg["forcesAtJ"][0]["forces"] == [[50.0, 0.0, 1.0, 0.0, 2.0, 0.0], [-30.0, 0.0, 0.0, 0.0, 0.0, 0.0]]
    g = json.loads((tmp_path / "inventado.mgun").read_text(encoding="utf-8"))
    assert f["membersForces"][0]["guid"] == g["model"]["members"][0]["guid"]


def test_validar_detecta_referencias_sueltas():
    modelo, _ = jcc.geometria(E2K)
    modelo["model"]["members"][0]["sectionId"] = "no existe"
    assert any("sin definir" in x for x in jcc.validar(modelo))


def _ejes_etabs(b):
    """Ejes 1, 2, 3 de ETABS sin giro, escritos aparte de los de CYPE: 2 sube; en vertical 2 = +X."""
    import math
    d = (b["x2"] - b["x1"], b["y2"] - b["y1"], b["z2"] - b["z1"])
    n = math.sqrt(sum(c * c for c in d))
    e1 = tuple(c / n for c in d)
    h = math.hypot(e1[0], e1[1])
    e2 = (1.0, 0.0, 0.0) if h < 1e-6 else (-e1[0] * e1[2] / h, -e1[1] * e1[2] / h, h)
    e3 = (e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0])
    return e1, e2, e3


def test_ida_y_vuelta_por_ejes_locales_en_barras_inclinadas_y_verticales():
    import math
    punto = lambda p: sum(a * c for a, c in p)  # noqa: E731
    casos = [(0, 0, 0, 4, 3, 2), (0, 0, 0, -2, 5, -1), (0, 0, 0, 0, 0, 3), (0, 0, 3, 0, 0, 0), (1, 1, 1, 6, 1, 1)]
    F, M = (3.0, -7.0, 11.0), (2.0, 5.0, -4.0)                  # accion de la barra sobre el nudo, en globales
    for c in casos:
        b = dict(zip(("x1", "y1", "z1", "x2", "y2", "z2"), map(float, c)))
        e = _ejes_etabs(b)
        for s in (+1, -1):                                      # extremo I y extremo J
            interno = {k: s * punto(zip(v, e[i])) for v, ks in ((F, "P V2 V3"), (M, "T M2 M3"))
                       for i, k in enumerate(ks.split())}
            interno["M2"] = -interno["M2"]                       # el M2 de CSI va al reves que el vector
            vertical = (1 if c[5] > c[2] else -1) if (c[0], c[1]) == (c[3], c[4]) else 0
            g = jcc.a_globales(b, jcc.a_ejes_cype(interno, s, vertical))
            assert all(math.isclose(a, r, abs_tol=1e-5) for a, r in zip(g, F + M)), (c, s, g)


def test_equilibrio_de_un_nudo_sin_carga_y_espectrales_aparte():
    # Dos barras en linea con axil constante: el nudo central cierra; con un caso sin signo, no.
    barra = lambda g, x1, x2: {"guid": g, "x1": x1, "y1": 0.0, "z1": 0.0, "x2": x2, "y2": 0.0, "z2": 0.0}  # noqa: E731
    modelo = {"model": {"members": [barra("a", 0.0, 2.0), barra("b", 2.0, 5.0)], "nodeMembersConnections": [
        {"nodeGuid": "n1", "membersGuids": ["a"]}, {"nodeGuid": "n2", "membersGuids": ["a", "b"]},
        {"nodeGuid": "n3", "membersGuids": ["b"]}]}}
    cero = dict.fromkeys(jcc.COLUMNAS, 0.0)
    def esf(g, nudos):
        i = [jcc.a_ejes_cype({**cero, "P": 40.0}, +1, 0), jcc.a_ejes_cype({**cero, "P": 40.0}, +1, 0)]
        j = [jcc.a_ejes_cype({**cero, "P": 40.0}, -1, 0), jcc.a_ejes_cype({**cero, "P": -40.0}, -1, 0)]
        return {"guid": g, "nodeGuids": nudos, "segments": [{"forcesAtI": [{"forces": i}], "forcesAtJ": [{"forces": j}]}]}
    fuerzas = {"loadCombinationGroups": [{"combinationsList": [{"combinationId": "C1"}, {"combinationId": "SX"}]}],
               "membersForces": [esf("a", ["n1", "n2"]), esf("b", ["n2", "n3"])]}
    todo = jcc.equilibrio(modelo, fuerzas)
    assert todo["nudo_peor"] == "n2" and todo["residuo_max_kN"] == 80.0      # el caso sin signo no cierra
    sin_sx = jcc.equilibrio(modelo, fuerzas, omitir=("SX",))
    assert sin_sx["nudos_comprobados"] == 3 and sin_sx["combinaciones"] == 1
    assert sin_sx["nudos_que_cierran"] == 1   # n1 y n3 son extremos con carga


def test_esfuerzos_por_caso_con_factores_y_espectrales(tmp_path):
    import esfuerzos_por_caso as ec
    modelo, _ = jcc.geometria(str(AQUI / "portico_acero_inventado.e2k"))
    assert len(modelo["model"]["members"]) == 4 and jcc.validar(modelo) == []
    (tmp_path / "barras.csv").write_text(
        "UniqueName,x1,y1,z1,x2,y2,z2\nV,0,0,4,6,0,4\nX,9,9,9,8,8,8\n", encoding="utf-8")
    (tmp_path / "esf.csv").write_text(
        "UniqueName,OutputCase,Station,P,V2,V3,T,M2,M3\n"
        "V,Dead,0.2,10,-4,0,0,0,-6\nV,Dead,3,10,0,0,0,0,5\nV,Dead,5.8,10,4,0,0,0,-6\n"
        "V,SX,0.2,3,1,0,0,0,2\nV,SX,5.8,3,1,0,0,0,2\n", encoding="utf-8")
    (tmp_path / "comb.csv").write_text(
        "estado,combinacion,Dead,SX (±)\nunico,G1,1.4,0\nunico,\"1,2D+EX\",1.2,2\n", encoding="utf-8")
    casadas, cuenta = ec.casar(modelo, str(tmp_path / "barras.csv"))
    assert cuenta == {"casadas": 1, "al_reves": 0, "sin_barra": 1}
    combos, espectrales = ec.leer_factores(str(tmp_path / "comb.csv"))
    assert espectrales == ["SX"]
    f, r = ec.construir(modelo, casadas, ec.leer_casos(str(tmp_path / "esf.csv")), combos)
    assert [c["combinationId"] for c in f["loadCombinationGroups"][0]["combinationsList"]] == \
        ["unico: G1", "unico: 1,2D+EX|+E", "unico: 1,2D+EX|-E"]
    seg = f["membersForces"][0]["segments"][0]
    assert (seg["rigidOffsetI"], seg["rigidOffsetJ"], r["brazo_rigido_max_m"]) == (0.2, 0.2, 0.2)
    i = seg["forcesAtI"][0]["forces"]
    assert i[0] == [14.0, 0.0, -5.6, 0.0, 8.4, 0.0]                  # 1.4 x Dead en ejes de CYPE
    assert i[1] == [18.0, 0.0, -2.8, 0.0, 11.2, 0.0] and i[2] == [6.0, 0.0, -6.8, 0.0, 3.2, 0.0]
    assert jcc.validar(modelo, f) == []


def test_carpeta_para_la_memoria_con_el_portico_inventado(tmp_path):
    import csv as _csv
    import para_memoria as pm
    E = str(AQUI / "portico_acero_inventado.e2k")
    tabla = tmp_path / "f.csv"
    tabla.write_text("Story,Label,Output Case,Station,P,V2,V3,T,M2,M3\n"
                     "P1,B1,C1,0,-20,-30,0,0,0,-40\nP1,B1,C1,6,-20,30,0,0,0,-40\n"
                     "P1,C1,C1,0,-30,-20,0,0,0,-40\nP1,C1,C1,4,-30,-20,0,0,0,40\n"
                     "P1,D1,C1,0,0,0,0,0,0,0\nP1,D1,C1,7.211,0,0,0,0,0,0\n", encoding="utf-8")
    modelo, r = jcc.geometria(E)
    fuerzas = jcc.esfuerzos(modelo, r, str(tabla))
    nombres = {v["guid"]: k for k, v in r["barras_etabs"].items()}
    filas, u = pm.union("N-1", modelo, fuerzas, pm.nudo_en(modelo, 0.0, 0.0, 4.0), nombres)
    assert sorted(f["barra"] for f in filas) == ["B1@P1", "C1@P1", "D1@P1"]
    viga = next(f for f in filas if f["barra"] == "B1@P1")
    assert (viga["extremo"], viga["N_max_kN"], viga["V_max_kN"], viga["M_max_kNm"]) == ("I", -20.0, 30.0, 40.0)
    assert u["residuo_equilibrio_kN"] == 0.0 and u["N_mayor_kN"] == 30.0      # el nudo cierra: viga y columna
    origen = pm.carpeta_uniones(str(tmp_path), "portico inventado", [(filas, u)], "ANSI/AISC 360-22 (LRFD)", "2027-01-01")
    raiz = tmp_path / "cype-uniones"
    assert (origen["tipo"], origen["version"], origen["disciplina"]) == ("cype", 1, "uniones")
    assert any("sin resultado de CYPE" in a for a in origen["avisos"])
    cap = json.loads((raiz / "capitulo.json").read_text(encoding="utf-8"))
    texto = json.dumps(cap, ensure_ascii=False)
    assert "CUMPLE" not in texto and not any(c.isdigit() for p in cap["contenido"] if "parrafo" in p
                                             for c in p["parrafo"].replace("|0", "").replace("|1", ""))
    assert origen["licencia"] == "educativa" and set(origen["datos_capitulos"]) == {"uniones_res", "uniones_tabla", "uniones_barras", "uniones_carga_directa"}
    with open(raiz / "datos" / "uniones.csv", encoding="utf-8") as fh:
        fila = next(_csv.DictReader(fh))
    assert fila["union"] == "N-1" and fila["uso_cype"] == "" and float(fila["N_mayor_kN"]) == 30.0
    assert json.loads((raiz / "datos" / "resultado.json").read_text(encoding="utf-8"))["uniones_con_resultado"] == 0


def test_modelo_neutro_desde_etabs_y_escritor_desde_el_neutro(tmp_path):
    import modelo_neutro as mn
    n = mn.desde_etabs(str(AQUI / "portico_3d_inventado.e2k"))
    assert mn.validar(n) == [] and len(n["barras"]) == 7 and len(n["nudos"]) == 6
    assert {b["tipo"] for b in n["barras"]} == {"columna", "viga", "diagonal"}
    bases = [x for x in n["nudos"] if x["apoyo"]]
    assert len(bases) == 3 and all(all(x["apoyo"]["impedidos"].values()) for x in bases)
    viga = next(s for s in n["secciones"] if s["id"] == "W12X96")
    assert viga["forma"] == "I" and 0.30 < viga["medidas_m"]["canto"] < 0.33   # metros, no milimetros
    por_id = {b["id"]: b for b in n["barras"]}
    assert por_id["B1@P1"]["eje_2"] == [0.0, 0.0, 1.0] and por_id["C1@P1"]["eje_2"] == [1.0, 0.0, 0.0]
    assert por_id["B1@P1"]["origen"]["programa"] == "ETABS" and por_id["B1@P1"]["eje_2_origen"] == "calculado"
    assert not any(por_id["B1@P1"]["articulaciones"]["i"].values())            # sin RELEASE: todo unido
    art = mn.articulaciones_csi("PINNED")
    assert art["i"]["m3"] and art["j"]["m2"] and not art["i"]["t"] and not art["i"]["p"]
    assert mn.articulaciones_csi("M3I TJ")["j"] == dict(p=False, v2=False, v3=False, t=True, m2=False, m3=False)
    assert mn.articulaciones_csi("ALGO RARO") is None
    mn.guardar(n, str(tmp_path / "n.json"))
    a, ra = jcc.geometria(mn.cargar(str(tmp_path / "n.json")))                 # el escritor no ve ETABS
    b, _ = jcc.geometria(str(AQUI / "portico_3d_inventado.e2k"))
    assert a == b and len(a["model"]["members"]) == 7
    assert set(ra["informe_de_traduccion"]) == {"igual", "equivalente", "sin_equivalente"}
    n["barras"][0]["seccion"] = "no existe"
    n["barras"][1]["color"] = "rojo"
    faltas = mn.validar(n)
    assert any("no definida" in f for f in faltas) and any("clave desconocida color" in f for f in faltas)


def test_ida_y_vuelta_neutro_cype_connect_neutro_y_esfuerzos_desde_el_neutro(tmp_path):
    import cype_connect_lector as ccl
    import modelo_neutro as mn
    n = mn.desde_etabs(str(AQUI / "portico_3d_inventado.e2k"))
    tabla = tmp_path / "f.csv"
    tabla.write_text("Story,Label,Output Case,Station,P,V2,V3,T,M2,M3\n"
                     "P1,B1,C1,0,-20,-30,7,3,-9,-40\nP1,B1,C1,6,-20,30,7,3,12,-40\n", encoding="utf-8")
    assert mn.leer_esfuerzos_etabs(n, str(tabla)) == {"filas": 2, "filas_de_barras_fuera_del_modelo": 0}
    assert mn.validar(n) == []
    modelo, r = jcc.geometria(n)
    por_neutro = jcc.esfuerzos(modelo, r, n)
    modelo2, r2 = jcc.geometria(n)
    assert por_neutro == jcc.esfuerzos(modelo2, r2, str(tabla))               # mismo resultado por las dos vias
    assert por_neutro["membersForces"][0]["segments"][0]["forcesAtI"][0]["forces"][0] == [-20.0, -7.0, -30.0, 3.0, 40.0, 9.0]
    (tmp_path / "p.mgun").write_text(json.dumps(modelo), encoding="utf-8")
    v = ccl.desde_cype_connect(str(tmp_path / "p.mgun"))
    assert mn.validar(v) == []
    xyz = lambda m: sorted((x["x"], x["y"], x["z"]) for x in m["nudos"])      # noqa: E731
    assert xyz(v) == xyz(n) and len(v["barras"]) == len(n["barras"])
    assert {s["id"]: s["medidas_m"] for s in v["secciones"]} == {s["id"]: s["medidas_m"] for s in n["secciones"]}
    otra_vez, _ = jcc.geometria(v)                                            # leer, escribir, leer, escribir
    assert otra_vez["model"]["nodes"] == modelo["model"]["nodes"] and otra_vez["model"]["sections"] == modelo["model"]["sections"]


def test_equilibrio_de_nudo_con_eje_2_en_el_modelo_neutro(tmp_path):
    import modelo_neutro as mn
    n = mn.desde_etabs(str(AQUI / "portico_acero_inventado.e2k"))
    tabla = tmp_path / "f.csv"
    tabla.write_text("Story,Label,Output Case,Station,P,V2,V3,T,M2,M3\n"
                     "P1,B1,C1,0,-20,-30,0,0,0,-40\nP1,B1,C1,6,-20,30,0,0,0,-40\n"
                     "P1,C1,C1,0,-30,-20,0,0,0,-40\nP1,C1,C1,4,-30,-20,0,0,0,40\n"
                     "P1,C2,C1,0,-30,20,0,0,0,40\nP1,C2,C1,4,-30,20,0,0,0,-40\n"
                     "P1,D1,C1,0,0,0,0,0,0,0\nP1,D1,C1,7.211,0,0,0,0,0,0\n", encoding="utf-8")
    mn.leer_esfuerzos_etabs(n, str(tabla))
    assert mn.residuos_de_nudos(n) == {"N2": 0.0, "N4": 0.0}   # cabezas de C1 y C2: cierran con eje_2


def _portico_etabs24():
    import modelo_neutro as mn
    ej = next(p for p in AQUI.parents if (p / "modelo-neutro").is_dir()) / "modelo-neutro" / "ejemplos"
    n = mn.desde_etabs(str(ej / "portico3d_etabs24.e2k"))     # diagonales con el extremo i abajo, como ETABS
    mn.leer_esfuerzos_etabs(n, str(ej / "portico3d_esfuerzos_etabs24.csv"))
    return mn, n


def test_equilibrio_3d_con_esfuerzos_calculados_por_etabs_24():
    """Portico 3D inventado calculado en ETABS 24.0.0: carga (50, 30, -80) kN en N2; B1 y B2 articuladas."""
    mn, n = _portico_etabs24()
    r = mn.residuos_de_nudos(n, con_momentos=True)
    for nudo in ("N4", "N6"):                               # sin carga: fuerzas y momentos cierran
        assert r[nudo]["fuerza_kN"] < 1e-4 and r[nudo]["momento_kNm"] < 1e-3
    assert abs(r["N2"]["fuerza_kN"] - 98.994949) < 1e-3 and r["N2"]["momento_kNm"] < 1e-3


def test_el_equilibrio_delata_un_m2_cambiado_de_signo_o_una_diagonal_invertida():
    mn, n = _portico_etabs24()
    for f in n["resultados"]["esfuerzos_barras"]["filas"]:
        f["M2"] = -f["M2"]
    assert max(v["momento_kNm"] for v in mn.residuos_de_nudos(n, con_momentos=True).values()) > 0.03
    mn, n = _portico_etabs24()
    d2 = next(b for b in n["barras"] if b["id"] == "D2@P1")
    d2["nudo_i"], d2["nudo_j"] = d2["nudo_j"], d2["nudo_i"]
    assert abs(mn.residuos_de_nudos(n)["N2"] - 98.994949) > 0.1
    # y en el escritor de CYPE: M2 entra con signo contrario en Mz (o en My si la barra es vertical)
    f = dict(P=0.0, V2=0.0, V3=0.0, T=0.0, M2=5.0, M3=0.0)
    assert jcc.a_ejes_cype(f, +1, 0)[5] == -5.0 and jcc.a_ejes_cype(f, +1, 1)[4] == -5.0
