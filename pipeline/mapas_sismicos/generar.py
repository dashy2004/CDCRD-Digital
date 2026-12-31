"""Genera los datos de `datos/machine/mapas_sismicos/` desde el PDF oficial del R-001.

    python generar.py <r-001.pdf> [--tomo <Tomo I del CDCRD.pdf>] [--figuras <carpeta>]

Con `--tomo` coteja además lo digitalizado contra las Figuras 3 a 6 del CDCRD y, con
`--figuras`, guarda las superposiciones para mirarlas.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path

import numpy as np

import cotejo
import curvas as C
import fallas as F
import niveles as N
import trazos as T

DESTINO = Path(__file__).resolve().parents[2] / "datos" / "machine" / "mapas_sismicos"
MALLA = C.Malla(lon0=-72.10, lat0=17.40, paso=0.02, nx=196, ny=131)
FECHA = "2026-12-31"
DECIMALES = 4  # de grado: unos 11 m


def _fuente(marco, mapa, figura, clausula, pagina_tomo):
    rms, maximo = marco.error_km()
    return {
        "fuente": {
            "clausulas": [clausula], "figuras": [figura], "tomo": 1, "paginas": [pagina_tomo],
            "version_codigo": "2026-07", "metodo": "trazos vectoriales del mapa equivalente del R-001",
            "fecha_extraccion": FECHA,
            "origen_de_los_trazos": {
                "documento": "R-001, Reglamento para el análisis y diseño sísmico de estructuras",
                "mapa": mapa, "pagina_pdf": marco.pagina, "sha256": T.SHA256_R001,
            },
        },
        "georreferencia": {
            "sistema": "longitud y latitud en grados decimales, tal como las rotula el marco del mapa; "
                       "el mapa no declara datum",
            "puntos_de_control": [[round(p, 2), g] for p, g in marco.lon] + [[round(p, 2), g] for p, g in marco.lat],
            "nota_puntos_de_control": "posición de cada marca del marco en puntos PDF y su valor en grados; "
                                      "primero las de longitud, luego las de latitud",
            "ajuste": "lineal por eje, por mínimos cuadrados",
            "error_rms_km": round(rms, 3), "error_max_km": round(maximo, 3),
        },
    }


def _puntos(linea):
    return [[round(x, DECIMALES), round(y, DECIMALES)] for x, y in linea]


def mapa_de_curvas(documento, clave, marco, mapa, figura, clausula, pagina_tomo):
    piezas = C.curvas(documento, marco)
    niv, puesto, malos = N.niveles(piezas, clave)
    isla = C.tierra(documento, marco)
    z = np.clip(MALLA.ajustar(piezas, niv, isla), min(v for v in niv.values() if v), max(v for v in niv.values() if v))
    r = MALLA.residuos(z, piezas, niv, isla)
    este, norte = MALLA.lon0 + MALLA.paso * (MALLA.nx - 1), MALLA.lat0 + MALLA.paso * (MALLA.ny - 1)
    lineas = [
        {"nivel": niv[c], "gruesa": gruesa, "puntos": _puntos(puntos)}
        for c, (gruesa, puntos) in enumerate(piezas)
        if niv[c] is not None and any(MALLA.lon0 <= x <= este and MALLA.lat0 <= y <= norte for x, y in puntos)
    ]
    datos = {
        "parametro": f"mapa_{clave}",
        "descripcion": f"Isoaceleraciones espectrales de referencia {clave.capitalize()}, 2 % de excedencia en 50 años",
        "unidad": "g",
        **_fuente(marco, mapa, figura, clausula, pagina_tomo),
        "niveles": {
            "regla": "cada curva rotulada vale su rótulo; una curva sin rótulo, la interpolación lineal "
                     "entre los puestos rotulados vecinos",
            "rotulos_por_puesto": {f"{k:.2f}": v for k, v in sorted(N.ROTULOS[clave].items())},
            "piezas_sin_nivel": sorted(c for c, v in niv.items() if v is None),
            "vecinas_no_consecutivas": sum(malos.values()),
        },
        "malla": {
            "metodo": "superficie armónica entre curvas, resuelta solo en tierra y con los huecos de los "
                      "rótulos cerrados; ajuste por mínimos cuadrados; se evalúa con interpolación bilineal",
            "lon0": MALLA.lon0, "lat0": MALLA.lat0, "paso": MALLA.paso, "nx": MALLA.nx, "ny": MALLA.ny,
            "orden": "filas de sur a norte; en cada fila, de oeste a este",
            "escala": 10000,
            "residuo_en_curvas_g": {"rms": round(float(np.sqrt((r**2).mean())), 4),
                                    "p95": round(float(np.percentile(abs(r), 95)), 4),
                                    "max": round(float(abs(r).max()), 4), "vertices": int(len(r))},
            "valores": [int(round(z[i, j] * 10000)) for j in range(MALLA.ny) for i in range(MALLA.nx)],
        },
        "curvas": lineas,
    }
    return datos, [p for c, (_, p) in enumerate(piezas) if niv[c] is not None]


def escribir(nombre, datos):
    DESTINO.mkdir(parents=True, exist_ok=True)
    texto = json.dumps(datos, ensure_ascii=False, separators=(",", ":"))
    (DESTINO / nombre).write_text(texto + "\n", encoding="utf-8", newline="\n")
    print(f"{nombre}: {len(texto) // 1024} KB")


def main():
    lector = argparse.ArgumentParser(description=__doc__)
    lector.add_argument("r001", type=Path)
    lector.add_argument("--tomo", type=Path)
    lector.add_argument("--figuras", type=Path)
    a = lector.parse_args()
    documento = T.abrir(a.r001)

    ss, curvas_ss = mapa_de_curvas(documento, "ss", T.MAPA_SS, 6, "4", "2.9.4.2", 46)
    s1, curvas_s1 = mapa_de_curvas(documento, "s1", T.MAPA_S1, 7, "5", "2.9.4.2", 47)
    trazas, areas = F.fallas(documento), F.areas_de_campo_cercano(documento)
    frontera = F.frontera_de_zonas(documento)
    firme, islas, provincias = F.pais(documento)
    campo = {
        "parametro": "campo_cercano",
        "descripcion": "Trazas de falla y área de campo cercano",
        "distancia_km": 5.0,
        **_fuente(T.MAPA_FALLAS, 11, "6", "2.9.4.3", 48),
        "nota": "las líneas de trazos del mapa quedan como tramos sueltos; se quitaron las flechas de "
                "sentido y los dientes de cabalgamiento, que son símbolo y no traza",
        "fallas": [_puntos(f) for f in trazas],
        "areas": [_puntos(p) for p in areas],
    }
    zonas = {
        "parametro": "zonas_sismicas",
        "descripcion": "Límite entre la Zona I y la Zona II, contorno del país y límites de provincia",
        **_fuente(T.MAPA_ZONAS, 1, "3", "2.9.4.1", 45),
        "umbral_ss_g": 0.95,
        "nota": "el límite dibujado va de oeste a este con la Zona I a su izquierda; coincide con la "
                "curva de 1.00 g del mapa de Ss, no con la de 0.95 g que fija el texto",
        "frontera": _puntos(frontera),
        "contorno": _puntos(firme),
        "islas": [_puntos(i) for i in islas if len(i) > 5],
        "provincias": [_puntos(p) for p in provincias],
    }
    for nombre, datos in (("ss.json", ss), ("s1.json", s1), ("campo_cercano.json", campo), ("zonas.json", zonas)):
        escribir(nombre, datos)
    if a.tomo:
        cotejar(a.tomo, a.figuras, {"fig3": [("límite de zonas", [frontera], None), ("contorno", [firme], "azul")],
                                    "fig4": [("curvas de Ss", curvas_ss, None)],
                                    "fig5": [("curvas de S1", curvas_s1, None)],
                                    "fig6": [("fallas", trazas, "rojo")]}, areas)


def cotejar(ruta_tomo, carpeta, capas, areas):
    import cv2
    import fitz

    tomo = fitz.open(ruta_tomo)
    for figura, (pagina, _) in cotejo.FIGURAS.items():
        imagen = cotejo.imagen_de(tomo, pagina)
        a_pixel, grados_por_pixel = cotejo.marco_de(imagen, figura)
        for nombre, lineas, color in capas[figura]:
            mediana, p95, maximo, n = cotejo.separacion_km(imagen, a_pixel, grados_por_pixel, lineas, color)
            print(f"{figura} {nombre}: mediana {mediana:.2f} km, p95 {p95:.2f} km, máx {maximo:.2f} km "
                  f"({n} vértices; 1 píxel = {grados_por_pixel * T.KM_POR_GRADO_LON:.2f} km)")
        if carpeta:
            carpeta.mkdir(parents=True, exist_ok=True)
            dibujo = [(lineas, (0, 0, 255), 1) for _, lineas, _ in capas[figura]]
            if figura == "fig6":
                dibujo = [(capas[figura][0][1], (255, 160, 0), 2), (areas, (0, 150, 0), 2)]
            cv2.imwrite(str(carpeta / f"cotejo-{figura}.jpg"), cotejo.superponer(imagen, a_pixel, dibujo, 1.5),
                        [cv2.IMWRITE_JPEG_QUALITY, 80])


if __name__ == "__main__":
    main()
