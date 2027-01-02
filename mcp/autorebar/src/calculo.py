# AutoRebar MCP - calculo puro (sin AutoCAD): diametros, longitudes de corte, pesos,
# lectura del CSV de BarList y despiece de una viga o columna a operaciones de dibujo.
# Todo en milimetros y kilogramos. Sirve de "calculo a mano" para contrastar la planilla.

import csv
import math
import re

DENSIDAD_ACERO = 7850.0          # kg/m3; reproduce la masa que reporta AutoRebar (0.617 kg/m para 10 mm)

# Barras en pulgadas de uso en RD -> diametro nominal en mm
PULGADAS = {"1/4": 6.35, "3/8": 9.525, "1/2": 12.7, "5/8": 15.875, "3/4": 19.05, "7/8": 22.225,
            "1": 25.4, "1 1/8": 28.575, "1 1/4": 31.75, "1 3/8": 34.925}


def diametro_mm(d):
    """Acepta mm (12, 12.7), pulgadas ('3/4\"', '1\"', '1 1/4') o numero de barra ('#6')."""
    if isinstance(d, (int, float)):
        if d <= 0:
            raise ValueError("diametro debe ser positivo")
        return float(d)
    s = str(d).strip().lower().replace("ø", "").replace("∅", "").replace("''", '"')
    if s.startswith("#"):
        return round(int(s[1:]) * 25.4 / 8.0, 3)
    if s.endswith('"') or s.endswith("in") or "/" in s:
        s = s.rstrip('"').replace("in", "").strip()
        if s in PULGADAS:
            return PULGADAS[s]
        m = re.fullmatch(r"(?:(\d+)\s+)?(\d+)/(\d+)", s)
        if m:
            return round((int(m.group(1) or 0) + int(m.group(2)) / int(m.group(3))) * 25.4, 3)
        return round(float(s) * 25.4, 3)
    return float(s.replace("mm", "").strip())


def masa_lineal(d_mm, densidad=DENSIDAD_ACERO):
    """kg por metro de una barra redonda de diametro d_mm."""
    return math.pi * (d_mm / 1000.0) ** 2 / 4.0 * densidad


def radio_eje_doblez(d_mm, n1=4.0, n2=7.0, limite=16.0):
    """Radio del doblez medido al eje de la barra. Mandril D = n1*d si d <= limite, si no n2*d
    (criterio por defecto de AutoRebar: Eurocodigo 2, 8.3; se cambia en arSettings > Rebars)."""
    n = n1 if d_mm <= limite + 1e-9 else n2
    return (n / 2.0 + 0.5) * d_mm


def longitud_corte(vertices, d_mm, n1=4.0, n2=7.0, limite=16.0):
    """Longitud real de una barra doblada cuyo eje pasa por 'vertices' (esquinas vivas).

    Suma de tramos menos, en cada doblez de angulo t, la diferencia entre las dos
    tangentes y el arco: 2*r*tan(t/2) - r*t. Es lo que AutoRebar llama
    'actual Rebar length'.
    """
    pts = [(float(p[0]), float(p[1])) for p in vertices]
    total = sum(math.dist(pts[i], pts[i + 1]) for i in range(len(pts) - 1))
    r = radio_eje_doblez(d_mm, n1, n2, limite)
    for i in range(1, len(pts) - 1):
        ax, ay = pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]
        bx, by = pts[i + 1][0] - pts[i][0], pts[i + 1][1] - pts[i][1]
        la, lb = math.hypot(ax, ay), math.hypot(bx, by)
        if la < 1e-9 or lb < 1e-9:
            continue
        cosang = max(-1.0, min(1.0, (ax * bx + ay * by) / (la * lb)))
        t = math.acos(cosang)                       # angulo de giro
        if t > 1e-6 and t < math.pi - 1e-6:
            total -= 2.0 * r * math.tan(t / 2.0) - r * t
    return total


def peso_a_mano(partidas, densidad=DENSIDAD_ACERO):
    """partidas: [{diametro_mm, longitud_mm, cantidad}] -> filas con kg y total."""
    filas, total = [], 0.0
    for p in partidas:
        kg = masa_lineal(p["diametro_mm"], densidad) * p["longitud_mm"] / 1000.0 * p["cantidad"]
        total += kg
        filas.append({**p, "kg_por_m": round(masa_lineal(p["diametro_mm"], densidad), 4), "kg": round(kg, 3)})
    return {"filas": filas, "total_kg": round(total, 3)}


def _num(s):
    s = (s or "").strip().replace("%", "")
    try:
        return float(s)
    except ValueError:
        return None


def leer_csv_barlist(ruta):
    """Lee el CSV que escribe el comando BarList de AutoRebar."""
    for cod in ("utf-8-sig", "mbcs", "latin-1"):
        try:
            with open(ruta, newline="", encoding=cod) as f:
                filas = [r for r in csv.reader(f) if any(c.strip() for c in r)]
            break
        except UnicodeDecodeError:
            continue
    if not filas:
        return {"encabezado": [], "filas": [], "total_kg": 0.0}
    enc = [c.strip() for c in filas[0]]

    def col(*claves):
        for i, c in enumerate(enc):
            if all(k.lower() in c.lower() for k in claves):
                return i
        return None

    i_marca, i_acero, i_dia = col("mark"), col("grade"), col("dia")
    i_l1, i_m1 = col("cutting length 1"), col("mass of each bar 1")
    i_n, i_lt, i_mt, i_nota = col("total number"), col("total length"), col("total mass"), col("note")
    out = []
    for r in filas[1:]:
        g = lambda i: r[i].strip() if i is not None and i < len(r) else ""
        out.append({"marca": g(i_marca), "acero": g(i_acero), "diametro": _num(g(i_dia)),
                    "longitud_corte": _num(g(i_l1)), "kg_por_barra": _num(g(i_m1)),
                    "cantidad": _num(g(i_n)), "longitud_total": _num(g(i_lt)),
                    "kg_total": _num(g(i_mt)), "nota": g(i_nota)})
    return {"encabezado": enc, "filas": out,
            "total_kg": round(sum(f["kg_total"] or 0.0 for f in out), 3)}


# ---------------------------------------------------------------------------
# Despiece: de la descripcion de una viga o columna a operaciones de dibujo.
# Es el puente con las skills de armado: ellas deciden cuantas barras y de que
# diametro (desde ETABS); aqui solo se convierte esa decision en geometria.
# ---------------------------------------------------------------------------

def _cantidad_estribos(longitud, separacion):
    return int(math.floor(longitud / separacion + 1e-9)) + 1


def despiece_viga(v):
    """Viga en alzado + una seccion. Unidades mm.

    v = {nombre, x, y, largo, b, h, recubrimiento=40,
         estribo: {diametro, separacion, longitud=largo-100} | {diametro, cantidad},
         superior: {cantidad, diametro, gancho=12d|0}, inferior: {...},
         adicionales: [{cara: 'sup'|'inf', cantidad, diametro, desde, hasta}]}   (desde/hasta medidos desde x)
    """
    x0, y0 = float(v.get("x", 0)), float(v.get("y", 0))
    L, b, h = float(v["largo"]), float(v["b"]), float(v["h"])
    rec = float(v.get("recubrimiento", 40))
    nombre = v.get("nombre", "V")
    est = v.get("estribo") or {}
    de = diametro_mm(est["diametro"]) if est else 0.0
    ops = [{"tipo": "concreto", "puntos": [[x0, y0], [x0 + L, y0], [x0 + L, y0 + h], [x0, y0 + h]]}]
    xs = x0 + L + 800.0                                   # seccion a la derecha del alzado
    ops.append({"tipo": "concreto", "puntos": [[xs, y0], [xs + b, y0], [xs + b, y0 + h], [xs, y0 + h]]})

    def corrido(cfg, cara, etiqueta):
        d = diametro_mm(cfg["diametro"])
        g = float(cfg.get("gancho", 12 * d))
        xa, xb = x0 + rec, x0 + L - rec
        if cara == "sup":
            y = y0 + h - rec - de - d / 2.0
            pts = [[xa, y - g], [xa, y], [xb, y], [xb, y - g]] if g > 0 else [[xa, y], [xb, y]]
            ym = y0 + h + 950.0
        else:
            y = y0 + rec + de + d / 2.0
            pts = [[xa, y + g], [xa, y], [xb, y], [xb, y + g]] if g > 0 else [[xa, y], [xb, y]]
            ym = y0 - 150.0
        xm = x0 + L / 2.0
        return {"tipo": "barra", "diametro_mm": d, "puntos": pts, "cantidad": int(cfg["cantidad"]),
                "etiqueta": etiqueta, "marca_en": [xm, ym], "marca_hasta": [xm + 400.0, ym],
                "nota": "%s corrido %s" % (nombre, "sup." if cara == "sup" else "inf.")}

    if v.get("superior"):
        ops.append(corrido(v["superior"], "sup", nombre + "S"))
    if v.get("inferior"):
        ops.append(corrido(v["inferior"], "inf", nombre + "I"))
    for i, a in enumerate(v.get("adicionales") or [], 1):
        d = diametro_mm(a["diametro"])
        sup = a.get("cara", "sup") == "sup"
        base = (y0 + h - rec - de - d / 2.0 - 60.0) if sup else (y0 + rec + de + d / 2.0 + 60.0)
        xa, xb = x0 + float(a["desde"]), x0 + float(a["hasta"])
        xm = (xa + xb) / 2.0
        ops.append({"tipo": "barra", "diametro_mm": d, "puntos": [[xa, base], [xb, base]],
                    "cantidad": int(a["cantidad"]), "etiqueta": nombre + "A", "numero": i,
                    "marca_en": [xm - 200.0, y0 + h + 450.0 if sup else y0 - 650.0],
                    "marca_hasta": [xm + 200.0, y0 + h + 450.0 if sup else y0 - 650.0],
                    "nota": "%s adic. %s %d" % (nombre, "sup." if sup else "inf.", i)})
    if est:
        cant = int(est["cantidad"]) if est.get("cantidad") else \
            _cantidad_estribos(float(est.get("longitud", L - 100.0)), float(est["separacion"]))
        ops.append({"tipo": "estribo", "diametro_mm": de, "recubrimiento": rec,
                    "esquina_gancho": [xs, y0 + h], "esquina_opuesta": [xs + b, y0],
                    "cantidad": cant, "separacion": float(est.get("separacion", 0) or 0),
                    "etiqueta": nombre + "E", "marca_en": [xs + b + 150.0, y0 + h + 100.0],
                    "marca_hasta": [xs + b + 550.0, y0 + h + 100.0],
                    "nota": "%s estribos" % nombre, "b": b, "h": h})
    return ops


def despiece_columna(c):
    """Columna: alzado con una barra longitudinal tipo + seccion con su estribo. Unidades mm.

    c = {nombre, x, y, b, h, altura, recubrimiento=40,
         longitudinal: {cantidad, diametro, empalme=0, gancho=0},
         estribo: {diametro, separacion, longitud=altura-100} | {diametro, cantidad}}
    """
    x0, y0 = float(c.get("x", 0)), float(c.get("y", 0))
    b, h, H = float(c["b"]), float(c["h"]), float(c["altura"])
    rec = float(c.get("recubrimiento", 40))
    nombre = c.get("nombre", "C")
    est = c.get("estribo") or {}
    de = diametro_mm(est["diametro"]) if est else 0.0
    ops = [{"tipo": "concreto", "puntos": [[x0, y0], [x0 + b, y0], [x0 + b, y0 + H], [x0, y0 + H]]}]
    xs = x0 + b + 1200.0
    ops.append({"tipo": "concreto", "puntos": [[xs, y0], [xs + b, y0], [xs + b, y0 + h], [xs, y0 + h]]})
    lon = c.get("longitudinal")
    if lon:
        d = diametro_mm(lon["diametro"])
        emp, g = float(lon.get("empalme", 0)), float(lon.get("gancho", 0))
        xb = x0 + rec + de + d / 2.0
        pts = [[xb, y0], [xb, y0 + H + emp]]
        if g > 0:
            pts = [[xb + g, y0]] + pts
        ops.append({"tipo": "barra", "diametro_mm": d, "puntos": pts, "cantidad": int(lon["cantidad"]),
                    "etiqueta": nombre + "L", "marca_en": [x0 + b + 150.0, y0 + H / 2.0],
                    "marca_hasta": [x0 + b + 550.0, y0 + H / 2.0], "nota": "%s longitudinal" % nombre})
    if est:
        cant = int(est["cantidad"]) if est.get("cantidad") else \
            _cantidad_estribos(float(est.get("longitud", H - 100.0)), float(est["separacion"]))
        ops.append({"tipo": "estribo", "diametro_mm": de, "recubrimiento": rec,
                    "esquina_gancho": [xs, y0 + h], "esquina_opuesta": [xs + b, y0],
                    "cantidad": cant, "separacion": float(est.get("separacion", 0) or 0),
                    "etiqueta": nombre + "E", "marca_en": [xs + b + 150.0, y0 + h + 100.0],
                    "marca_hasta": [xs + b + 550.0, y0 + h + 100.0],
                    "nota": "%s estribos" % nombre, "b": b, "h": h})
    return ops

