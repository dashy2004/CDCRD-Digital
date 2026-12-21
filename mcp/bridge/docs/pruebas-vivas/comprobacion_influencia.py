"""Comprobacion independiente: viga continua de 2 luces, EI constante, por lineas de influencia.

No usa CSiBridge. Lee las cargas de mcp/bridge/src/cargas.py y barre el camion y el tandem sobre
las lineas de influencia de momento. dos_camiones aplica ademas la regla del 90 % (Unidad II, Art. 69). Uso: python comprobacion_influencia.py x1 x2 ... (m desde el inicio)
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


def dos_camiones(perfil: dict, x: float) -> float:
    """Momento MINIMO en x por la regla del 90 %: dos camiones en el mismo sentido y carril, con los ejes traseros
    a la separacion minima y al menos la distancia del perfil entre el ultimo eje de uno y el primero del otro,
    mas el carril en las zonas que restan. Los ejes que alivian el efecto no cuentan. Ya lleva el 0.90 y el IM."""
    regla, p = perfil["dos_camiones"], perfil["camion_kN"]
    s1, (smin, _smax) = perfil["camion_sep_m"]
    ejes = ((0.0, p[0]), (s1, p[1]), (s1 + smin, p[2]))
    largo, margen = s1 + smin, s1 + smin + regla["separacion_min_m"]
    n = int(round((2 * LUZ + 2 * margen) / PASO))
    frentes = [-margen + i * PASO for i in range(n + 1)]
    salto = int(round((largo + regla["separacion_min_m"]) / PASO))        # entre los frentes de los dos camiones
    peor = 0.0
    for sentido in (1, -1):
        uno = [sum(min(0.0, w * influencia(x, f + sentido * d)) for d, w in ejes if 0 <= f + sentido * d <= 2 * LUZ)
               for f in frentes]
        mejor_detras = float("inf")                # minimo de los frentes que quedan a distancia suficiente
        for i, efecto in enumerate(uno):
            if i >= salto:
                mejor_detras = min(mejor_detras, uno[i - salto])
                peor = min(peor, efecto + mejor_detras)
    xs = [i * PASO for i in range(int(round(2 * LUZ / PASO)) + 1)]
    carril = sum(min(0.0, influencia(x, a)) for a in xs) * PASO * perfil["carril_kN_m"]
    f = max(perfil["presencia_multiple"][k] * k for k in range(1, CARRILES + 1))
    return f * regla["factor"] * (peor * (1 + perfil["IM"]) + carril)


if __name__ == "__main__":
    for nombre, datos in PERFILES.items():
        for punto in map(float, sys.argv[1:] or ("10", "25")):
            mx, mn = envolvente(datos, punto)
            dos = dos_camiones(datos, punto)
            print(f"{nombre:8s} x={punto:6.2f} m  Mmax={mx:8.1f}  Mmin={mn:8.1f}  Mmin con dos camiones al 90 %={dos:8.1f}"
                  f" kN.m ({CARRILES} carriles)")
