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


def validar_config(cfg: dict) -> None:
    """Forma de `resistencia` y `alternativas`: una clave mal escrita no puede pasar en silencio."""
    faltas = ["resistencia: clave desconocida «%s»" % k for k in cfg.get("resistencia") or {}
              if k not in CLAVES_RESISTENCIA and not k.startswith(("_", "nota"))]
    for n, alt in enumerate(cfg.get("alternativas") or [], 1):
        if not (isinstance(alt, dict) and alt.get("nombre") and isinstance(alt.get("datos_diseno"), dict)):
            faltas.append("alternativas[%d] necesita «nombre» y «datos_diseno»" % n)
    if faltas:
        raise EntradaIncompleta("; ".join(faltas))
