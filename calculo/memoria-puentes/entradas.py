"""Datos de diseno que el modelo no decide: el proyectista los declara con su fuente.

Cada dato es {"valor": ..., "fuente": "de donde sale"}. Los obligatorios tienen que estar; `valor: null`
significa «sin decidir» y todo lo que depende de el sale NO EVALUADO. No hay valores por defecto.
"""
from __future__ import annotations

import math

OBLIGATORIOS = {
    "fc_viga_MPa": "f'c de la viga (MPa)",
    "fc_losa_MPa": "f'c de la losa (MPa)",
    "fci_MPa": "f'ci al tensar (MPa)",
    "exposicion": "Exposición (corrosión)",
    "reparto_viva": "Reparto de carga viva",
}
OPCIONALES = {
    "ductos_inyectados": "Ductos inyectados (cordones adheridos)",
    "phi_w": "Φw de compresión en servicio",
    "Ep_MPa": "E del acero de pretensado (MPa)",
    "fpu_MPa": "fpu del cordón (MPa)",
    "fpy_MPa": "fpy del cordón (MPa)",
    "armadura_adherida_superior": "Armadura adherida arriba al transferir",
    "sigma_cable_servicio_MPa": "Tensión del cordón en servicio tras pérdidas (MPa)",
}
ELECCIONES = {"exposicion": ("moderada", "severa"), "reparto_viva": ("formula", "modelo")}
LOGICOS = ("ductos_inyectados", "armadura_adherida_superior")


class EntradaIncompleta(ValueError):
    pass


def validar(entradas: dict) -> dict:
    """Devuelve las entradas si estan completas; si no, lanza EntradaIncompleta con todo lo que falta."""
    entradas = entradas or {}
    fallos = []
    for clave, que in OBLIGATORIOS.items():
        if clave not in entradas:
            fallos.append("falta «%s» (%s)" % (clave, que))
    for clave, dato in entradas.items():
        if clave not in OBLIGATORIOS and clave not in OPCIONALES:
            fallos.append("«%s» no es un dato de diseño conocido" % clave)
            continue
        if not isinstance(dato, dict) or "valor" not in dato or not str(dato.get("fuente") or "").strip():
            fallos.append("«%s» debe ser {\"valor\": ..., \"fuente\": \"...\"} con la fuente escrita" % clave)
            continue
        x = dato["valor"]
        if x is None:
            continue
        if clave in ELECCIONES:
            if x not in ELECCIONES[clave]:
                fallos.append("«%s» debe ser %s o null" % (clave, " / ".join(ELECCIONES[clave])))
        elif clave in LOGICOS:
            if not isinstance(x, bool):
                fallos.append("«%s» debe ser true, false o null" % clave)
        elif isinstance(x, bool) or not isinstance(x, (int, float)) or not math.isfinite(x) or x <= 0:
            fallos.append("«%s» debe ser un número positivo o null" % clave)
    if fallos:
        raise EntradaIncompleta("datos_diseno incompletos en memoria.json: " + "; ".join(fallos))
    return entradas


def plantilla() -> dict:
    return {clave: {"valor": None, "fuente": ""} for clave in OBLIGATORIOS}


CLAVES_RESISTENCIA = {"de_m", "cargas_DC", "cargas_DW", "fy_estribos_MPa", "ducto_mm", "fuente", "k_fps"}


# bloques de datos declarados de las comprobaciones de servicio: {"valor": ..., "fuente": "..."}
BLOQUES = {
    "diferidas": ("humedad_pct", "t_tesado_dias", "t_losa_dias", "t_final_dias", "k_e", "fci_sobre_fc"),
    "flecha": ("carriles", "presencia_multiple", "divisor"),
    "fatiga": ("camiones", "impacto_pct", "umbral_acero_MPa", "coef_fisura"),
}


# intervalos admisibles: fuera de ellos es casi seguro un error de unidad o de tecleo
RANGOS = {
    "humedad_pct": (20, 100), "t_tesado_dias": (1, 400), "t_losa_dias": (2, 1000), "t_final_dias": (365, 100000),
    "k_e": (3000, 7000), "fci_sobre_fc": (0.4, 1.0), "carriles": (1, 12), "presencia_multiple": (0.5, 1.2),
    "divisor": (100, 5000), "impacto_pct": (1, 100), "umbral_acero_MPa": (20, 250), "coef_fisura": (0.05, 1.0),
}


def _positivo(x) -> bool:
    return isinstance(x, (int, float)) and not isinstance(x, bool) and math.isfinite(x) and x > 0


def _faltas_camion(c, n: int) -> list:
    if not (isinstance(c, dict) and c.get("nombre") and str(c.get("fuente") or "").strip()):
        return ["fatiga.camiones[%d] necesita «nombre» y «fuente»" % n]
    ejes, seps = c.get("ejes_kN"), c.get("separaciones_m")
    if not (isinstance(ejes, list) and ejes and all(map(_positivo, ejes)) and isinstance(seps, list)
            and len(seps) == len(ejes) - 1 and all(map(_positivo, seps))):
        return ["fatiga.camiones[%d]: «ejes_kN» positivos y una separación menos que ejes" % n]
    return []


def _faltas_bloques(cfg: dict) -> list:
    faltas = []
    for bloque, claves in BLOQUES.items():
        for clave, dato in (cfg.get(bloque) or {}).items():
            if clave.startswith(("_", "nota")):
                continue
            if clave not in claves:
                faltas.append("%s: clave desconocida «%s»" % (bloque, clave))
            elif clave == "camiones":
                if not isinstance(dato, list):
                    faltas.append("fatiga.camiones debe ser una lista")
                    continue
                faltas += [f for n, c in enumerate(dato, 1) for f in _faltas_camion(c, n)]
            elif not (isinstance(dato, dict) and "valor" in dato and str(dato.get("fuente") or "").strip()):
                faltas.append("%s.%s debe ser {\"valor\": ..., \"fuente\": \"...\"}" % (bloque, clave))
            elif dato["valor"] is not None:
                menor, mayor = RANGOS[clave]
                if not (_positivo(dato["valor"]) and menor <= dato["valor"] <= mayor):
                    faltas.append("%s.%s debe estar entre %s y %s, o ser null" % (bloque, clave, menor, mayor))
    return faltas


def no_finitos(x, ruta: str = "datos") -> list:
    """Rutas con NaN o infinito: cualquier comparacion con ellos sale falsa y pasaria por CUMPLE."""
    if isinstance(x, float):
        return [] if math.isfinite(x) else [ruta]
    if isinstance(x, dict):
        return [r for k, v in x.items() for r in no_finitos(v, "%s.%s" % (ruta, k))]
    if isinstance(x, list):
        return [r for i, v in enumerate(x) for r in no_finitos(v, "%s[%d]" % (ruta, i))]
    return []


def validar_config(cfg: dict) -> None:
    """Forma de los bloques declarados: una clave mal escrita no puede pasar en silencio."""
    faltas = ["resistencia: clave desconocida «%s»" % k for k in cfg.get("resistencia") or {}
              if k not in CLAVES_RESISTENCIA and not k.startswith(("_", "nota"))]
    faltas += _faltas_bloques(cfg)
    for n, alt in enumerate(cfg.get("alternativas") or [], 1):
        if not (isinstance(alt, dict) and alt.get("nombre") and isinstance(alt.get("datos_diseno"), dict)):
            faltas.append("alternativas[%d] necesita «nombre» y «datos_diseno»" % n)
    if faltas:
        raise EntradaIncompleta("; ".join(faltas))
