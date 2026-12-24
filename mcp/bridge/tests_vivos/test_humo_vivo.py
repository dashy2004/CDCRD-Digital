"""Humo vivo, OPCIONAL: recorre las herramientas contra el CSiBridge 27 que este abierto.

    python -m pytest mcp/bridge/tests_vivos -m vivo -s

Cambia el modelo abierto: parte de puente-control-1217-2.bdb, lo guarda con nombre nuevo en copias\\ y al
terminar vuelve a abrir el que estaba (lo que no se haya guardado en el se pierde). No sobrescribe nada ni cierra CSiBridge. Tarda cerca de un minuto.
"""
import os
import sys
import time
from pathlib import Path

import pytest

RAIZ = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(RAIZ / "src"), str(RAIZ / "docs" / "pruebas-vivas")]
CARPETA = r"C:\Documentos\AIQ-CSiBridge"
BASE = os.path.join(CARPETA, "puente-control-1217-2.bdb")
X0, Y0, Z0, ALTURA = 0.0, 100.0, 10.0, 1.6     # lejos de las barras del modelo de control
PESO_CONTROL = 24 * (8 * 25 * 0.8 * 1.6 + 3 * 7.5 * 1.0 * 1.2 + 6 * 3.14159265 / 4 * 1.2**2)
pytestmark = pytest.mark.vivo


def bien(r: dict) -> dict:
    assert r["ok"], r.get("error")
    return r


@pytest.fixture(scope="module")
def b():
    from Bridge import Bridge
    puente = Bridge()
    bien(puente.tomar_turno("tests_vivos", "recorrido vivo del MCP (cambia el modelo abierto medio minuto)"))
    previo = bien(puente.get_model_info())["archivo"] or ""
    if not previo.lower().startswith(CARPETA.lower() + os.sep) or not os.path.exists(previo):
        pytest.skip("el modelo abierto no es una copia guardada en %s: no se reemplaza" % CARPETA)
    os.makedirs(os.path.join(CARPETA, "copias"), exist_ok=True)
    sello = time.strftime("%m%d-%H%M%S")
    bien(puente.abrir_modelo(BASE))
    bien(puente.guardar_copia(os.path.join(CARPETA, "copias", "humo-%s.bdb" % sello)))
    puente.sello = sello
    yield puente
    r = puente.abrir_modelo(previo)
    if not r["ok"]:
        print("no se pudo reabrir %s: %s" % (previo, r["error"]))
    puente.soltar_turno()


def test_recorrido_completo(b):
    from cargas import PERFILES
    from comprobacion_influencia import envolvente

    bien(b.set_units("kN, m, C"))
    bien(b.crear_eje("EJE", 50.0, X0, Y0, Z0))
    assert "ya existe" in b.crear_eje("EJE", 50.0)["error"]
    area = bien(b.crear_tablero_vigas_t("TAB", "C35", 10.0, ALTURA, 0.20, 0.40, 4, 1.25))["area_m2"]
    bien(b.crear_apoyo("FIJO", ["fijo"] * 3 + ["libre"] * 3))
    bien(b.crear_apoyo("MOVIL", ["fijo"] * 2 + ["libre"] * 4))
    bien(b.crear_estribo("EST"))
    bien(b.crear_pila("PILA2", "CAB100x120", 10.0, "PILA120", 6.0, [2.5, 7.5]))
    bien(b.crear_diafragma("DIA", 0.30))
    bien(b.crear_puente("PTE", "EJE", "TAB", [25.0, 25.0], "EST", "FIJO", "MOVIL", Z0 - ALTURA, Z0 - ALTURA - 0.1,
                        ["PILA2"], "MOVIL"))
    bien(b.agregar_diafragma("PTE", "LUZ-1", 12.5, "DIA"))
    assert bien(b.agregar_diafragma("PTE", "LUZ-2", 12.5, "DIA"))["total"] == 2
    m = bien(b.actualizar_puente("PTE"))
    assert m["areas"] > 100 and m["barras"] == 21 + 3     # cabezal y dos columnas
    for n, d in (("C1", -1.8), ("C2", 1.8)):
        bien(b.crear_carril(n, "EJE", 0.0, 50.0, d, 3.6))
    bien(b.crear_vehiculo("MOPC-U2", "camion"))
    bien(b.crear_vehiculo("MOPC-U2", "tandem"))
    bien(b.crear_vehiculo("AASHTO", "camion", 1.8, 3.0))  # anchos solo para ejercitar los parametros
    bien(b.crear_vehiculo("AASHTO", "tandem", 1.8, 3.0))
    for perfil in PERFILES:
        bien(b.crear_caso_movil("MOV-" + perfil, perfil, ["C1", "C2"]))
    casos = ["DEAD"] + ["MOV-" + p for p in PERFILES]
    bien(b.analizar(os.path.join(CARPETA, "copias", "humo-%s-analisis.bdb" % b.sello), casos))

    fz = bien(b.leer_reaccion_base("DEAD"))["filas"][0]["FZ"]
    col = 3.14159265 / 4 * 1.2**2 * (6.0 - 0.6)           # la altura incluye el cabezal; la barra nace en su eje
    mano = PESO_CONTROL + 24 * (area * 50 + 2 * 0.3 * 1.4 * (7.1 - 3 * 0.4) + 1.2 * 10 + 2 * col)
    print("\nDEAD FZ=%.1f a mano=%.1f (%.2f %%)" % (fz, mano, 100 * (fz / mano - 1)))
    assert fz == pytest.approx(mano, rel=0.015)
    assert "leer_fuerzas_tablero" in b.leer_reaccion_base("MOV-AASHTO")["error"]
    for perfil, datos in PERFILES.items():
        cortes = bien(b.leer_fuerzas_tablero("PTE", "MOV-" + perfil))["cortes"]
        for x, clave, i in ((10.0, "M_max", 0), (25.0, "M_min", 1)):
            leido = next(c[clave] for c in cortes if c["estacion"] == x)
            ref = envolvente(datos, x)[i]
            print("%s x=%g %s=%.1f influencia=%.1f (%.1f %%)" % (perfil, x, clave, leido, ref, 100 * (leido / ref - 1)))
            assert leido == pytest.approx(ref, rel=0.07)
    assert "bloqueado" in b.crear_estribo("OTRO")["error"]
    bien(b.desbloquear_modelo())
    assert "PTE" in bien(b.listar_puente())["puentes"]


def test_regla_del_90_por_ciento_de_dos_camiones(b):
    """Sigue al recorrido anterior, sobre el mismo modelo. Corrido en vivo el 2026-12-21.

    Comprueba que con el vehiculo de dos camiones el momento negativo sobre la pila sube al valor de la regla
    (Unidad II, Art. 69) y que el momento positivo en el vano no cambia."""
    from cargas import PERFILES
    from comprobacion_influencia import dos_camiones, envolvente

    for perfil in PERFILES:
        v = bien(b.crear_vehiculo_dos_camiones(perfil))
        assert v["factor"] == 0.9
        assert bien(b.crear_caso_movil("A69-" + perfil, perfil, ["C1", "C2"]))["regla_del_90_por_ciento"]
    casos = ["DEAD"] + ["A69-" + p for p in PERFILES]
    bien(b.analizar(os.path.join(CARPETA, "copias", "humo-%s-art69.bdb" % b.sello), casos))
    for perfil, datos in PERFILES.items():
        cortes = bien(b.leer_fuerzas_tablero("PTE", "A69-" + perfil))["cortes"]
        en = lambda x, clave: next(c[clave] for c in cortes if c["estacion"] == x)      # noqa: E731
        pila, regla, un_camion = en(25.0, "M_min"), dos_camiones(datos, 25.0), envolvente(datos, 25.0)[1]
        print("%s pila M_min=%.1f; regla del 90 %%=%.1f; un camion=%.1f" % (perfil, pila, regla, un_camion))
        assert regla < un_camion                                    # la regla manda sobre la pila
        assert pila == pytest.approx(regla, rel=0.07)
        assert en(10.0, "M_max") == pytest.approx(envolvente(datos, 10.0)[0], rel=0.07)   # el vano no cambia

    # Reacciones por apoyo: en peso propio la herramienta exige que la suma de la reaccion de base.
    assert bien(b.leer_reacciones_apoyo("DEAD"))["suma_igual_a_la_base"]
    for perfil, esperado in (("MOPC-U2", 2606.8), ("AASHTO", 1625.0)):       # verificador puentes_hl93, dos carriles
        apoyos = bien(b.leer_reacciones_apoyo("A69-" + perfil))["apoyos"]
        pila = sum(p["vertical_max"] for p in apoyos if abs(p["x"] - 25.0) < 1e-6 and p["y"] > 50)
        print("%s reaccion de la pila (suma de sus dos columnas)=%.1f; regla del 90 %%=%.1f" % (perfil, pila, esperado))
        assert 0.97 * esperado < pila < 1.25 * esperado          # dos columnas: maximos no simultaneos
