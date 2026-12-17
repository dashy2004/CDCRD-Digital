"""Cargas HS de AASHTO Standard, para reproducir memorias antiguas. kN, m.

Separadas de cargas.py porque funcionan de otro modo: camion y carril son ALTERNATIVAS (manda el mayor) y el
impacto depende de la luz. Ninguna herramienta MCP las usa todavia: falta la prueba viva (docs/BACKLOG).

[H] Ejes, separaciones, carril y cargas puntuales: vehiculos HSn-44 y HSn-44L de la biblioteca instalada con
    CSiBridge 27 (Libraries/Vehicles/AASHTO.xml), donde n multiplica: 20 para HS20, 25 para HS25.
[P] Impacto 50/(L+125), L en pies, maximo 0.30: tomado de una memoria de calculo; sin cotejar con la norma.
[P] Reduccion por numero de carriles: sin fuente leida; no se incluye.
"""
from __future__ import annotations

KIP, PIE = 4.4482216152605, 0.3048
CLASES = {"HS20-44": 20, "HS25-44": 25}
IMPACTO_MAXIMO = 0.30


def perfil_hs(nombre: str) -> dict:
    """Camion y carril HS. El nombre es obligatorio."""
    if nombre not in CLASES:
        raise ValueError("perfil HS obligatorio; opciones: " + ", ".join(sorted(CLASES)))
    n = CLASES[nombre]
    return {
        "camion_kN": [0.4 * n * KIP, 1.6 * n * KIP, 1.6 * n * KIP],
        "camion_sep_m": [14 * PIE, (14 * PIE, 30 * PIE)],
        "carril_kN_m": 0.032 * n * KIP / PIE,
        "puntual_momento_kN": 0.9 * n * KIP,
        "puntual_cortante_kN": 1.3 * n * KIP,
        "ancho_eje_m": 6 * PIE,
        "ancho_carril_m": 10 * PIE,
        "fuente": "HSn-44 y HSn-44L, n=%d, biblioteca AASHTO de CSiBridge 27" % n,
    }


def impacto(luz_m: float) -> float:
    """Fraccion de impacto de AASHTO Standard para una luz cargada en metros. [P] sin cotejar."""
    if luz_m <= 0:
        raise ValueError("luz_m debe ser mayor que 0")
    return min(IMPACTO_MAXIMO, 50 / (luz_m / PIE + 125))
