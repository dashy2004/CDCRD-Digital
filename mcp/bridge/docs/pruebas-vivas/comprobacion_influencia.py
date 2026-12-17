"""Comprobacion independiente: viga continua de 2 luces, EI constante, por lineas de influencia.

No usa CSiBridge. Lee las cargas de mcp/bridge/src/cargas.py y barre el camion y el tandem sobre
las lineas de influencia de momento. Uso: python comprobacion_influencia.py x1 x2 ... (m desde el inicio)
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "src"))
from cargas import PERFILES  # noqa: E402

LUZ, CARRILES, PASO = 25.0, 2, 0.05


def m_apoyo(a: float) -> float:
    """Momento en el apoyo central por P=1 en a (solucion clasica de dos luces iguales)."""
    d = a if a <= LUZ else 2 * LUZ - a
    return -d * (LUZ**2 - d**2) / (4 * LUZ**2)


def influencia(x: float, a: float) -> float:
    """Momento en x por P=1 en a."""
    mb = m_apoyo(a)
    if x > LUZ:
        x, a = 2 * LUZ - x, 2 * LUZ - a
    simple = 0.0
    if 0 <= a <= LUZ:
        simple = a * (LUZ - x) / LUZ if a <= x else x * (LUZ - a) / LUZ
    return simple + mb * x / LUZ


def envolvente(perfil: dict, x: float) -> tuple[float, float]:
    """(maximo, minimo) con carril parcial, IM solo en ejes, un vehiculo por carril."""
    n = int(round(2 * LUZ / PASO))
    xs = [i * PASO for i in range(n + 1)]
    eta = [influencia(x, a) for a in xs]
    q, im = perfil["carril_kN_m"], 1 + perfil["IM"]
    carril = (sum(e for e in eta if e > 0) * PASO * q, sum(e for e in eta if e < 0) * PASO * q)
    p, (s1, (smin, smax)) = perfil["camion_kN"], perfil["camion_sep_m"]
    trenes = [[(0.0, perfil["tandem_kN"][0]), (perfil["tandem_sep_m"], perfil["tandem_kN"][1])]]
    s = smin
    while s <= smax + 1e-9:
        trenes.append([(0.0, p[0]), (s1, p[1]), (s1 + s, p[2])])
        s += 0.1
    ejes = [0.0]
    for tren in trenes:
        for sentido in (1, -1):
            for x0 in xs:
                # Un eje fuera del puente no carga.
                ejes.append(sum(w * influencia(x, x0 + sentido * d) for d, w in tren
                                if 0 <= x0 + sentido * d <= 2 * LUZ))
    f = max(perfil["presencia_multiple"][k] * k for k in range(1, CARRILES + 1))
    return f * (max(ejes) * im + carril[0]), f * (min(ejes) * im + carril[1])


if __name__ == "__main__":
    for nombre, datos in PERFILES.items():
        for punto in map(float, sys.argv[1:] or ("10", "25")):
            mx, mn = envolvente(datos, punto)
            print(f"{nombre:8s} x={punto:6.2f} m  Mmax={mx:8.1f}  Mmin={mn:8.1f} kN.m ({CARRILES} carriles)")
