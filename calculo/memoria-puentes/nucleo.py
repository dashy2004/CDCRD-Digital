"""Lo comun a las comprobaciones: veredictos, formato y geometria de la viga I. Sin red ni CSiBridge."""
from __future__ import annotations

CUMPLE, NO_CUMPLE, COINCIDE, REVISAR = "CUMPLE", "NO CUMPLE", "COINCIDE", "REVISAR"
NO_EVALUADO, NO_APLICA = "NO EVALUADO", "NO APLICA"


def num(x: float, nd: int = 1) -> str:
    return f"{round(x, nd) + 0.0:,.{nd}f}".replace(",", " ")


def propiedades_viga_i(v: dict) -> dict:
    """Area, centro de gravedad desde el fondo e inercia por partes (mismo calculo que mcp/bridge)."""
    canto, ala, t_ala = v["canto"], v["ancho_ala"], v["espesor_ala"]
    cs, alma, bulbo = v["cartela_superior"], v["alma"], v["ancho_bulbo"]
    tb, ci = v["espesor_bulbo"], v["cartela_inferior"]
    v_sup, v_inf, h_alma = (ala - alma) / 2, (bulbo - alma) / 2, canto - t_ala - tb
    partes = [
        ("Ala superior", ala * t_ala, canto - t_ala / 2, ala * t_ala**3 / 12),
        ("Cartelas superiores", v_sup * cs, canto - t_ala - cs / 3, 2 * v_sup * cs**3 / 36),
        ("Alma", alma * h_alma, tb + h_alma / 2, alma * h_alma**3 / 12),
        ("Cartelas inferiores", v_inf * ci, tb + ci / 3, 2 * v_inf * ci**3 / 36),
        ("Bulbo", bulbo * tb, tb / 2, bulbo * tb**3 / 12),
    ]
    area = sum(p[1] for p in partes)
    yb = sum(p[1] * p[2] for p in partes) / area
    inercia = sum(p[3] + p[1] * (p[2] - yb) ** 2 for p in partes)
    return {"area": area, "yb": yb, "inercia": inercia, "partes": partes}


def ancho_viga(v: dict, y: float) -> float:
    """Ancho de la viga I a la altura y medida desde el fondo."""
    canto, ala, alma, bulbo = v["canto"], v["ancho_ala"], v["alma"], v["ancho_bulbo"]
    if y < 0 or y > canto:
        return 0.0
    if y <= v["espesor_bulbo"]:
        return bulbo
    ci = v["cartela_inferior"]
    if y < v["espesor_bulbo"] + ci:
        return bulbo - (bulbo - alma) * (y - v["espesor_bulbo"]) / ci
    if y >= canto - v["espesor_ala"]:
        return ala
    cs = v["cartela_superior"]
    desde_ala = canto - v["espesor_ala"] - y
    if desde_ala < cs:
        return ala - (ala - alma) * desde_ala / cs
    return alma


def integrar(ancho, desde: float, hasta: float, pasos: int = 2000) -> tuple:
    """(area, momento estatico respecto a 0) de una seccion dada por su ancho en funcion de y."""
    dy = (hasta - desde) / pasos
    area = momento = 0.0
    for i in range(pasos):
        y = desde + (i + 0.5) * dy
        b = ancho(y)
        area += b * dy
        momento += b * y * dy
    return area, momento


def viga_interior(vigas: int) -> int:
    return (vigas + 1) // 2


def valor(entradas: dict, clave: str):
    """El valor declarado de un dato de diseno, o None si no se declaro o esta sin decidir."""
    dato = (entradas or {}).get(clave)
    return dato.get("valor") if isinstance(dato, dict) else None
