# -*- coding: utf-8 -*-
"""Generadores de entradas para paridad_verificaciones.py.

Cada verificacion tiene un generador de casos validos que cae a proposito en
el borde de sus limites; `generar` les aplica ademas mutaciones: campos
borrados, nulos, tipos equivocados y numeros extremos.
"""

import copy
import json
from pathlib import Path
from random import Random
from typing import Any, Callable, Iterator

from paridad_muro_casos import muro

RAIZ = Path(__file__).resolve().parents[2]
RAROS: list[Any] = [
    None, True, False, 0, 1, -1, 2.5, -0.0, 1e308, 5e-324, 1e-9, 10**15, "", " ", "3.5",
    " 2 \t", "\u00a01.5\x1f", "1e3", "1_0", "1__0", "+.5", "5.", "inf", "-Infinity", "nan", "abc",
    "D", "x", "X", "EY", "corte", "interior", "superior_a_inferior", [], [1], ["X"], {}, {"a": 1},
    "stra\u00dfe", "\u00f1and\u00fa y", "\u01c6", 2**53 + 1, -7, 0.1, 1e16, 123456.789,
]
FACTORES = [0.0, -1.0, 1e-3, 0.5, 0.999999, 1.000001, 2.0, 1e3, 1e150, 1e-150, 1e300, 1e-320]
BORDES = [0.5, 0.9, 0.999999, 1.0, 1.0, 1.000001, 1.1, 1.5]


def corto(x: float, cifras: int = 17) -> float:
    """El numero con esas cifras; con 17 se conserva el binario exacto."""
    return float("%.*g" % (cifras, x))


def _tabla(archivo: str) -> Any:
    ruta = RAIZ / "datos" / "machine" / archivo
    return json.loads(ruta.read_text(encoding="utf-8"))


def _opcional(rng: Random, destino: dict, clave: str, valores: list, p: float = 0.5) -> None:
    if rng.random() < p:
        destino[clave] = rng.choice(valores)


def deriva(rng: Random) -> dict:
    tabla = _tabla("derivas_limites.json")
    fila = rng.choice(tabla["valores"])
    categoria = rng.choice(["I_II", "III", "IV"])
    pisos = []
    for i in range(rng.randint(1, 4)):
        hpx = rng.choice([3.0, round(rng.uniform(2.4, 6.0), 2)])
        limite = rng.choice([fila[categoria], fila[categoria], 0.005, 0.010])
        pisos.append({
            "piso": "N%d" % (i + 1), "direccion": rng.choice("XY"),
            "caso": rng.choice(["Ex", "Ey"]), "hpx_m": hpx,
            "deriva_diseno_m": corto(limite * hpx * rng.choice(BORDES)),
            "dos_lineas_resistencia_2_10_11_2": rng.choice([True, False, False, None])})
    entrada = {"id": "D-%d" % rng.randint(1, 999), "tipo_estructura": fila["tipo"],
               "categoria_riesgo": categoria, "cds": rng.choice("ABCDEFdf"),
               "componentes_acomodan_desplazamiento": rng.choice([True, True, False, None]),
               "sistema_exclusivamente_porticos_momento": rng.choice([True, False, False, None]),
               "pisos": pisos}
    _opcional(rng, entrada, "rho", [1.0, 1.3, 1.3, "1.3", None, 0])
    return entrada


def masa_modal(rng: Random) -> dict:
    acumulado = {"sum_ux": 0.0, "sum_uy": 0.0}
    paso = rng.choice([0.2, 0.5, 0.9])
    modos = []
    for i in range(rng.randint(1, 8)):
        modo: dict = {"modo": rng.choice([i + 1, i + 1, i + 1, float(i + 1)])}
        for clave, previo in acumulado.items():
            valor = round(min(1.0, previo + rng.uniform(0, paso)), 4)
            borde = rng.choice([valor] * 6 + [0.9, 0.899999, 0.9000001, 1, previo - 1e-10])
            acumulado[clave] = modo[clave] = borde if borde >= previo - 1e-9 else valor
        modos.append(modo)
    return {"id": "M-%d" % rng.randint(1, 999), "modos": modos}


def cortante(rng: Random) -> dict:
    filas = []
    for direccion in "XY":
        modelo: Any = rng.choice([round(rng.uniform(0.2, 2.5), 3), 1, 2])
        limite: Any = rng.choice([round(rng.uniform(0.2, 2.5), 3), modelo, 1])
        usado = min(modelo, limite) * rng.choice([1] * 8 + [1 + 5e-7, 1 + 2e-6, 0.99, 1.2])
        vb: Any = rng.choice([rng.randint(100, 5000), round(rng.uniform(100, 5000), 1)])
        vu: Any = rng.choice([vb, corto(vb * rng.choice(BORDES), 9), rng.randint(100, 5000)])
        filas.append({"direccion": direccion, "periodo_modelo_s": modelo,
                      "periodo_limite_2_10_8_1_4_s": limite, "periodo_usado_vb_s": corto(usado),
                      "vb_kn": vb, "vu_kn": vu})
    return {"id": "C-%d" % rng.randint(1, 999), "direcciones": filas}


def zapata(rng: Random) -> dict:
    b = round(rng.uniform(1.0, 4.0), 2)
    largo = rng.choice([b, round(rng.uniform(1.0, 4.0), 2)])
    zap: dict = {"B": b, "L": largo, "h": round(rng.uniform(0.3, 0.9), 2)}
    _opcional(rng, zap, "recubrimiento", [0.075, 0.05, "0.075"])
    _opcional(rng, zap, "db", [0.016, 0.0127, 0.01905])
    for eje in "XY":
        _opcional(rng, zap, "As_provisto_%s_mm2" % eje, [None, 500, 2580.0, 6000.0, 12000, 0])
    _opcional(rng, zap, "capa_inferior", ["X", "Y", "X", "Y", None, "x"], 0.7)
    columna: dict = {"cx": rng.choice([0.3, 0.4, round(rng.uniform(0.25, 0.9), 2), b]),
                     "cy": rng.choice([0.3, 0.4, round(rng.uniform(0.25, 0.9), 2)])}
    _opcional(rng, columna, "posicion", ["interior"] * 4 + ["borde"] * 3 + ["esquina"] * 2 + ["Borde", None, 3], 0.8)
    if columna.get("posicion") == "borde" or rng.random() < 0.1:
        _opcional(rng, columna, "borde_perpendicular_a", ["X", "Y", "X", "Y", None, "Z"], 0.9)
    materiales: dict = {"fc": rng.choice([20.594, 21.0, 28.0, 35.0]),
                        "fy": rng.choice([411.9, 420.0])}
    _opcional(rng, materiales, "gamma_hormigon", [23.536, 24.0])
    _opcional(rng, materiales, "db_columna", [0.01905, 0.0254])
    suelo: dict = {"sigma_adm": rng.choice([100.0, 150.0, 200, 300.0])}
    _opcional(rng, suelo, "sigma_adm_control", ["corte", "corte", "asentamiento", None])
    p = round(rng.uniform(100, 3000), 1)
    momentos = [0.0, 0, 0.0, 0, None, round(rng.uniform(-300, 300), 1),
                round(rng.uniform(-3000, 3000), 1)]
    cargas: dict = {"P_serv": p, "Pu": round(p * rng.uniform(1.2, 1.6), 1)}
    if rng.random() < 0.05:     # datos en mm, o carga nula
        zap["h"], cargas["Pu"] = rng.choice([(450.0, p), (zap["h"], 0.0), (zap["h"], -p)])
    if rng.random() < 0.35:
        _opcional(rng, cargas, "Mux", momentos)
        _opcional(rng, cargas, "Muy", momentos)
    for clave in ("Mx_serv", "My_serv", "Mx_serv_sismo", "My_serv_sismo"):
        _opcional(rng, cargas, clave, momentos, 0.45)
    _opcional(rng, cargas, "P_serv_sismo", [None, round(p * 1.2, 1), round(p * 0.7, 1), -round(p * 0.1, 1)])
    _opcional(rng, cargas, "sismo_aplica", [False, False, None, True], 0.4)
    entrada = {"zapata": zap, "columna": columna, "materiales": materiales, "suelo": suelo,
               "cargas": cargas}
    _opcional(rng, entrada, "id", ["Z-1", None, 7], 0.8)
    return entrada


def _fila_torsional(rng: Random, valores: list[float], ordenada: bool, direccion: str) -> dict:
    """Renglon de deriva o desplazamiento; `ordenada` lo deja coherente y evaluable."""
    caso: Any = rng.choice(["E" + direccion.lower(), "E" + direccion, "S " + direccion])
    promedio = rng.choice([0.001, 0.0009, 0.002, 0.00125, 1.0])
    fila = {"piso": rng.choice(["N1", "N2", "N3"]), "caso": caso, "direccion": direccion,
            "d_max": corto(promedio * rng.choice(valores)), "d_prom": promedio}
    if not ordenada:
        fila["caso"] = rng.choice([caso, caso, "Ex", "sy", "SISMO-01", 5])
        fila["piso"] = rng.choice([fila["piso"], 2, 1.5, None])
        fila["direccion"] = rng.choice([direccion, direccion.lower(), "Z"])
        fila["d_prom"] = rng.choice([promedio, promedio, 0.0])
        _opcional(rng, fila, "direccion_caso", ["X", "Y", "x", None, "", direccion], 0.4)
    return fila


def torsional(rng: Random) -> dict:
    regimenes = [[1.0, 1.1, 1.2], [1.0, 1.2, 1.2000001, 1.3, 1.4, 1.39999],
                 [1.1, 1.4000001, 1.5, 1.6], [1.3, 1.6, 1.6000001, 1.7, 750.0]]
    ordenada = rng.random() < 0.6
    cit = rng.choice(regimenes) if ordenada else [c for regimen in regimenes for c in regimen]
    direcciones = "XY" if ordenada else [rng.choice("XY") for _ in range(rng.randint(0, 5))]
    entrada: dict = {
        "id": "T-%d" % rng.randint(1, 999), "cds": rng.choice("ABCDDDEFd"),
        "ecc_accidental": rng.choice([True] * 8 + [False, None]),
        "derivas": [_fila_torsional(rng, cit, ordenada, d)
                    for d in direcciones for _ in range(rng.randint(1, 3))]}
    if rng.random() < 0.5:
        entrada["desplazamientos"] = [
            _fila_torsional(rng, cit + [3.0, 9.0], ordenada, rng.choice("XY"))
            for _ in range(rng.randint(0, 3))]
    _opcional(rng, entrada, "h1_por_resistencia", [False, False, False, False, None, True], 0.8)
    _opcional(rng, entrada, "diafragma_flexible", [False, False, False, False, True, None], 0.4)
    _opcional(rng, entrada, "vivienda_unifamiliar_2_niveles", [False, True, None], 0.4)
    return entrada


def verticales(rng: Random) -> dict:
    relaciones = [0.5, 0.59, 0.6, 0.64, 0.65, 0.69, 0.7, 0.75, 0.79, 0.8, 0.99, 1.0, 1.0, 1.0,
                  1.2, 1.3, 1.31, 1.8]
    claves = ["rigidez_x_kn_m", "rigidez_y_kn_m", "resistencia_x_kn", "resistencia_y_kn",
              "dimension_sistema_x_m", "dimension_sistema_y_m"]
    previo: dict = {clave: rng.choice([100, 250.0, 1000, 12.5]) for clave in claves}
    irregular = rng.choice([0.0, 0.05, 0.35])
    sueltas = rng.random() < 0.3
    pisos = []
    for i in range(rng.randint(4, 7) if sueltas else rng.randint(2, 6)):
        piso: dict = {"piso": "P%d" % (10 - i)}
        for clave in claves:
            relacion = rng.choice(relaciones) if rng.random() < irregular else 1.0
            piso[clave] = previo[clave] if relacion == 1.0 else corto(previo[clave] * relacion)
        piso["desfase_en_plano"] = rng.random() < irregular / 2
        if piso["desfase_en_plano"]:
            _opcional(rng, piso, "elemento_discontinuo_columna", [True, True, False, None], 0.8)
            _opcional(rng, piso, "soporte_y_conexiones_omega0_verificados",
                      [True, True, False, None], 0.8)
        if sueltas:  # rigideces sin relacion entre pisos: ejercitan el promedio de tres
            opciones = [round(rng.uniform(50, 100), 1), rng.randint(50, 100),
                        round(rng.uniform(0.1, 0.9), 3), 2**31 + rng.randint(0, 3),
                        round(rng.uniform(1e9, 3e9), 1)]
            piso.update({clave: rng.choice(opciones) for clave in claves[:2]})
        pisos.append(piso)
        previo = piso
    entrada: dict = {"id": "V-%d" % rng.randint(1, 999), "cds": rng.choice("CCDDDDEEFFFA"),
                     "orden_pisos": "superior_a_inferior", "pisos": pisos}
    _opcional(rng, entrada, "conexiones_diafragma_25pct_verificadas", [True, True, False, None])
    _opcional(rng, entrada, "colectores_25pct_verificados", [True, True, False, None])
    return entrada


VALIDOS: dict[str, Callable[[Random], dict]] = {
    "deriva": deriva, "masa-modal": masa_modal, "cortante-dinamico": cortante, "zapata": zapata,
    "irregularidad-torsional": torsional, "irregularidades-verticales": verticales,
    "muro-especial": muro,
}


def _rutas(valor: Any, ruta: tuple = ()) -> Iterator[tuple]:
    """Rutas de todos los nodos que cuelgan de `valor`."""
    if isinstance(valor, dict):
        hijos: Any = valor.items()
    else:
        hijos = enumerate(valor) if isinstance(valor, list) else ()
    for clave, hijo in hijos:
        yield ruta + (clave,)
        yield from _rutas(hijo, ruta + (clave,))


def mutar(rng: Random, caso: Any) -> Any:
    """Copia del caso con un nodo borrado, duplicado, escalado o cambiado de tipo."""
    caso = copy.deepcopy(caso)
    rutas = list(_rutas(caso))
    if not rutas:
        return copy.deepcopy(rng.choice(RAROS))
    ruta = rng.choice(rutas)
    padre = caso
    for clave in ruta[:-1]:
        padre = padre[clave]
    clave, actual, tirada = ruta[-1], padre[ruta[-1]], rng.random()
    es_numero = isinstance(actual, (int, float)) and not isinstance(actual, bool)
    if tirada < 0.15 and isinstance(padre, dict):
        del padre[clave]
    elif tirada < 0.22 and isinstance(padre, list):
        padre.insert(rng.randint(0, len(padre)), copy.deepcopy(actual))
    elif tirada < 0.6 and es_numero:
        escalado = actual * rng.choice(FACTORES)
        padre[clave] = corto(escalado) if abs(escalado) < 1e308 else 1e308
    else:
        padre[clave] = copy.deepcopy(rng.choice(RAROS))
    return caso


def generar(nombre: str, rng: Random, cantidad: int) -> list[Any]:
    """`cantidad` entradas: la mitad validas o en el borde y la mitad mutadas."""
    valido = VALIDOS[nombre]
    entradas: list[Any] = copy.deepcopy(RAROS[:6]) + [[], {}, "x"]
    while len(entradas) < cantidad:
        caso: Any = valido(rng)
        tirada = rng.random()
        if tirada >= 0.5:
            for _ in range(1 if tirada < 0.85 else rng.randint(2, 4)):
                caso = mutar(rng, caso)
        entradas.append(caso)
    return entradas[:cantidad]
