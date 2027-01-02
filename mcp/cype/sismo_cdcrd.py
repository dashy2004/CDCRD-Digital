"""Espectro de diseño del CDCRD 2026 (Vol. I, edicion de julio, cl. 2.9.2 y 2.9.4) para darlo a CYPE
como espectro del usuario, y para compararlo con el que lleva el modelo de ETABS.

Los factores de sitio (Tablas 7 y 8) se leen de `datos/machine/factores_sitio.json` de CDCRD-Digital
si se pasa su ruta; si no, hay que dar Fa y Fv. Este guion no decide Ss, S1 ni la clase de suelo.

Uso:
  python sismo_cdcrd.py --ss 0.64 --s1 0.25 --clase D --factores <factores_sitio.json> \
      --i 1.25 --r 4.5 --salida carpeta [--comparar modelo.$et --funcion CDCRD-D]
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path

G = 9.80665


def interpola(x: float, xs: list[float], ys: list[float]) -> float:
    if x <= xs[0]:
        return ys[0]
    if x >= xs[-1]:
        return ys[-1]
    for (x0, y0), (x1, y1) in zip(zip(xs, ys), zip(xs[1:], ys[1:])):
        if x0 <= x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    raise ValueError(x)


def factores(ss: float, s1: float, clase: str, ruta_json: str) -> tuple[float, float]:
    d = json.loads(Path(ruta_json).read_text(encoding="utf-8"))
    fa, fv = d["Fa"]["clases"][clase], d["Fv"]["clases"][clase]
    if isinstance(fa, str):
        raise ValueError(f"Clase {clase}: {fa}")
    return interpola(ss, d["Fa"]["puntos_Ss"], fa), interpola(s1, d["Fv"]["puntos_S1"], fv)


def parametros(ss: float, s1: float, fa: float, fv: float, campo_cercano: bool = False) -> dict:
    sms, sm1 = fa * ss, fv * s1
    k = 1.0 if campo_cercano else 2.0 / 3.0
    sds, sd1 = k * sms, k * sm1
    ts = sd1 / sds
    return {"Ss": ss, "S1": s1, "Fa": fa, "Fv": fv, "SMS": sms, "SM1": sm1, "SDS": sds, "SD1": sd1,
            "T0": 0.2 * ts, "Ts": ts, "campo_cercano": campo_cercano}


def sa(t: float, p: dict) -> float:
    """Aceleracion espectral elastica en g (Figura 7; Figura 8 si es campo cercano)."""
    if t <= p["Ts"]:
        if p["campo_cercano"] or t >= p["T0"]:
            return p["SDS"]
        return p["SDS"] * (0.4 + 0.6 * t / p["T0"])
    return p["SD1"] / t


def periodos(p: dict, t_max: float = 4.0, paso: float = 0.05) -> list[float]:
    ts = {0.0, round(p["T0"], 6), round(p["Ts"], 6), t_max}
    n = int(round(t_max / paso))
    ts.update(round(i * paso, 6) for i in range(n + 1))
    return sorted(ts)


def tabla(p: dict, i: float = 1.0, r: float = 1.0, t_max: float = 4.0, paso: float = 0.05) -> list[dict]:
    filas = []
    for t in periodos(p, t_max, paso):
        e = sa(t, p)
        filas.append({"T_s": t, "Sa_g": round(e, 6), "Sa_m_s2": round(e * G, 5),
                      "Sa_diseno_g": round(e * i / r, 6)})
    return filas


def comparar_con_etabs(ruta_et: str, funcion: str, p: dict) -> dict:
    import e2k
    vals = e2k.leer(ruta_et).funciones.get(funcion)
    if not vals:
        return {"funcion": funcion, "encontrada": False}
    pares = list(zip(vals[0::2], vals[1::2]))
    peor = max(abs(a - sa(t, p)) for t, a in pares)
    return {"funcion": funcion, "encontrada": True, "puntos": len(pares),
            "diferencia_maxima_g": round(peor, 6), "coincide": peor < 5e-4}


def escribir(carpeta: str, p: dict, filas: list[dict], extra: dict) -> list[str]:
    c = Path(carpeta)
    c.mkdir(parents=True, exist_ok=True)
    (c / "espectro_cdcrd.json").write_text(
        json.dumps({"parametros": p, **extra, "tabla": filas}, ensure_ascii=False, indent=1), encoding="utf-8")
    # Dos columnas, separadas por tabulador: periodo (s) y aceleracion elastica (g).
    (c / "espectro_elastico_g.txt").write_text(
        "\n".join(f"{f['T_s']:.4f}\t{f['Sa_g']:.6f}" for f in filas) + "\n", encoding="ascii")
    (c / "espectro_elastico_m_s2.txt").write_text(
        "\n".join(f"{f['T_s']:.4f}\t{f['Sa_m_s2']:.5f}" for f in filas) + "\n", encoding="ascii")
    (c / "espectro.csv").write_text(
        "T_s;Sa_elastico_g;Sa_elastico_m_s2;Sa_diseno_g\n" + "\n".join(
            f"{f['T_s']};{f['Sa_g']};{f['Sa_m_s2']};{f['Sa_diseno_g']}" for f in filas) + "\n", encoding="ascii")
    return [str(x) for x in sorted(c.iterdir())]


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("--ss", type=float, required=True)
    a.add_argument("--s1", type=float, required=True)
    a.add_argument("--clase")
    a.add_argument("--factores")
    a.add_argument("--fa", type=float)
    a.add_argument("--fv", type=float)
    a.add_argument("--campo-cercano", action="store_true")
    a.add_argument("--i", type=float, default=1.0)
    a.add_argument("--r", type=float, default=1.0)
    a.add_argument("--omega", type=float)
    a.add_argument("--cd", type=float)
    a.add_argument("--salida", required=True)
    a.add_argument("--comparar")
    a.add_argument("--funcion", default="CDCRD-D")
    o = a.parse_args()
    if o.fa is None or o.fv is None:
        o.fa, o.fv = factores(o.ss, o.s1, o.clase, o.factores)
    par = parametros(o.ss, o.s1, o.fa, o.fv, o.campo_cercano)
    extra = {"norma": "CDCRD 2026, Vol. I, edicion de julio, cl. 2.9.2 y 2.9.4", "clase_de_sitio": o.clase,
             "I": o.i, "R": o.r, "Omega": o.omega, "Cd": o.cd, "Cs_meseta": round(par["SDS"] * o.i / o.r, 5)}
    if o.comparar:
        extra["comparacion_etabs"] = comparar_con_etabs(o.comparar, o.funcion, par)
    archivos = escribir(o.salida, par, tabla(par, o.i, o.r), extra)
    print(json.dumps({"parametros": {k: (round(v, 5) if isinstance(v, float) else v) for k, v in par.items()},
                      **extra, "archivos": archivos}, ensure_ascii=False, indent=1))
