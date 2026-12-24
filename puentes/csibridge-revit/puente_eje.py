# -*- coding: utf-8 -*-
"""De los archivos `eje-puente` y `puente-obra` a los solidos que levanta revit_eje.py.

Corre fuera de Revit (CPython) porque usa la geometria de `planos_csibridge` (paquete
`puentes/planos-csibridge`), la misma con que se dibujan los planos en DXF:

    python puente_eje.py eje.json obra.json geometria.json salida.rvt

Ejes locales: x sobre la cuerda del primer al ultimo apoyo, y a la izquierda del avance, z = cota.
"""
import json
import math
import sys

from planos_csibridge.obra import desde_archivos

LADOS = 24  # de una columna circular


class Local:
    def __init__(self, obra):
        a, b = (obra.eje.punto(obra.soportes[i].estacion) for i in (0, -1))
        self.origen = a
        self.giro = math.atan2(b[1] - a[1], b[0] - a[0])

    def punto(self, en, z=0.0):
        dx, dy = en[0] - self.origen[0], en[1] - self.origen[1]
        c, s = math.cos(self.giro), math.sin(self.giro)
        return [round(dx * c + dy * s, 6), round(-dx * s + dy * c, 6), round(z, 6)]

    def vector(self, en):
        o = self.punto(self.origen)
        p = self.punto((self.origen[0] + en[0], self.origen[1] + en[1]))
        return [p[0] - o[0], p[1] - o[1]]


def _fracciones(obra, a, b):
    """Posiciones 0..1 entre dos apoyos, en las estaciones que siguen la curva."""
    pasos = obra.eje.recorrido(a.estacion, b.estacion)
    return [(s - a.estacion) / (b.estacion - a.estacion) for s in pasos]


def _estaciones(obra, a, b, d):
    """Donde empieza y acaba la paralela a distancia d entre las lineas de apoyo."""
    return [obra.eje.cruce(s.estacion, s.giro, d)[0] for s in (a, b)]


def _barrido(obra, local, a, b, fracciones, puntos):
    """Secciones a lo largo del vano. `puntos` son (distancia al eje, funcion cota(s))."""
    limites = dict((d, _estaciones(obra, a, b, d)) for d, _ in puntos)
    secciones = []
    for f in fracciones:
        fila = []
        for d, cota in puntos:
            s = limites[d][0] + (limites[d][1] - limites[d][0]) * f
            fila.append(local.punto(obra.eje.punto(s, d), cota(s)))
        secciones.append(fila)
    return secciones


def _tablero(obra, local):
    t = obra.tablero
    a, b = obra.soportes[0], obra.soportes[-1]
    medio = t.ancho / 2
    arriba = [(d, lambda s, d=d: obra.eje.superficie(s, d)) for d in (-medio, 0.0, medio)]
    abajo = [(d, lambda s, d=d: obra.eje.superficie(s, d) - t.losa) for d in (medio, 0.0, -medio)]
    return {"marca": "LOSA", "clase": "losa", "secciones": _barrido(obra, local, a, b, _fracciones(obra, a, b), arriba + abajo)}


def _bajo_losa(obra, d):
    return lambda s: obra.eje.superficie(s, d) - obra.tablero.losa


def _vigas(obra, local):
    t = obra.tablero
    for j, (a, b) in enumerate(zip(obra.soportes, obra.soportes[1:]), 1):
        for i, d in enumerate(t.ejes, 1):
            marca = "V%02d-T%d" % (i, j)
            fondo = lambda s, d=d: obra.fondo(s, d)
            if t.tipo == "vigas-t":
                m = t.anchos[i - 1] / 2
                puntos = [(d - m, _bajo_losa(obra, d - m)), (d + m, _bajo_losa(obra, d + m)), (d + m, fondo), (d - m, fondo)]
                yield {"marca": marca, "clase": "viga", "secciones": _barrido(obra, local, a, b, _fracciones(obra, a, b), puntos)}
                continue
            # viga I recta: bastan sus dos extremos, que estan sobre el eje de la viga
            sa, sb = _estaciones(obra, a, b, d)
            alto = max(z for _, z in t.contorno)
            secciones = [[local.punto(obra.eje.punto(s, d + y), obra.fondo(s, d) + z) for y, z in t.contorno] for s in (sa, sb)]
            yield {"marca": marca, "clase": "viga", "secciones": secciones}
            if t.cartela > 0:
                m = t.anchos[i - 1] / 2
                cima = lambda s, d=d, alto=alto: obra.fondo(s, d) + alto
                puntos = [(d - m, _bajo_losa(obra, d - m)), (d + m, _bajo_losa(obra, d + m)), (d + m, cima), (d - m, cima)]
                caja = [[local.punto(obra.eje.punto(s, p), z(s)) for p, z in puntos] for s in (sa, sb)]
                yield {"marca": "C%02d-T%d" % (i, j), "clase": "cartela", "secciones": caja}


def _prisma(obra, local, soporte, contorno, z0, z1):
    """Prisma vertical; `contorno` son (u sobre la linea de apoyo, v hacia adelante)."""
    planta = [obra.en_apoyo(soporte, u, v) for u, v in contorno]
    return [[local.punto(p, z) for p in planta] for z in (z0, z1)]


def _caja(u, v, ancho, fondo):
    return [(u - ancho / 2, v - fondo / 2), (u + ancho / 2, v - fondo / 2), (u + ancho / 2, v + fondo / 2), (u - ancho / 2, v + fondo / 2)]


def _soportes(obra, local):
    for s in obra.soportes:
        clase = "cabezal" if s.tipo == "pila" else "estribo"
        yield {"marca": s.nombre, "clase": clase,
               "secciones": _prisma(obra, local, s, _caja(s.centro, 0.0, s.largo, s.ancho), s.abajo, s.arriba)}
        for k, c in enumerate(s.columnas, 1):
            if c.circular:
                contorno = [(c.x + c.ancho / 2 * math.cos(2 * math.pi * i / LADOS), c.ancho / 2 * math.sin(2 * math.pi * i / LADOS))
                            for i in range(LADOS)]
            else:
                contorno = _caja(c.x, 0.0, c.ancho, c.fondo)
            yield {"marca": "%s-C%d" % (s.nombre, k), "clase": "columna",
                   "secciones": _prisma(obra, local, s, contorno, c.base, s.abajo)}


def _corte(obra, local, nombre, estacion, giro):
    """Datos de una seccion transversal: centro, derecha, adelante y lo que se rotula."""
    a = obra.eje.acimut(estacion) + giro
    izquierda, derecha = obra.eje.peralte(estacion)
    medio = obra.tablero.ancho / 2
    bordes = [local.punto(obra.eje.punto(estacion, d), obra.eje.superficie(estacion, d)) for d in (-medio, medio)]
    return {"nombre": nombre, "estacion": estacion, "esviaje_deg": math.degrees(giro), "centro": local.punto(obra.eje.punto(estacion)),
            "derecha": local.vector((math.cos(a), -math.sin(a))), "adelante": local.vector((math.sin(a), math.cos(a))),
            "rasante": obra.eje.cota(estacion), "peralte_izq": izquierda, "peralte_der": derecha,
            "radio": (1.0 / abs(obra.eje.curvatura(estacion))) if abs(obra.eje.curvatura(estacion)) > 1e-9 else None,
            "bordes": bordes}


def _hueco(obra, soporte):
    """Menor y mayor distancia entre el fondo de las vigas y la cara superior del apoyo (pedestales)."""
    alturas = [obra.fondo(obra.eje.cruce(soporte.estacion, soporte.giro, d)[0], d) - soporte.arriba for d in obra.tablero.ejes]
    return [min(alturas), max(alturas)]


def _controles(obra, local):
    """Puntos de la losa para medir en el modelo: cota de arriba y espesor."""
    t = obra.tablero
    for a, b in zip(obra.soportes, obra.soportes[1:]):
        s = (a.estacion + b.estacion) / 2
        for d in (-0.4 * t.ancho, 0.0, 0.4 * t.ancho):
            p = local.punto(obra.eje.punto(s, d), obra.eje.superficie(s, d))
            yield {"estacion": s, "desfase": d, "x": p[0], "y": p[1], "z": p[2], "espesor": t.losa}


def geometria(eje, obra_doc, salida):
    obra = desde_archivos(eje, obra_doc)
    local = Local(obra)
    a, b = obra.soportes[0].estacion, obra.soportes[-1].estacion
    centros = [_corte(obra, local, "TRAMO %d" % j, (p.estacion + q.estacion) / 2, 0.0)
               for j, (p, q) in enumerate(zip(obra.soportes, obra.soportes[1:]), 1)]
    solidos = [_tablero(obra, local)] + list(_vigas(obra, local)) + list(_soportes(obra, local))
    return {
        "nombre": obra_doc.get("id", "puente"), "salida": salida,
        "cajetin": {"proyecto": "PUENTE %d VANOS" % len(obra.luces)}, "longitud": b - a, "luces": list(obra.luces),
        "ancho": obra.tablero.ancho, "tipo": obra.tablero.tipo, "vigas": obra.tablero.n,
        "esviado": obra.esviada, "solidos": solidos,
        "apoyos": [dict(_corte(obra, local, s.nombre, s.estacion, s.giro), hueco=_hueco(obra, s)) for s in obra.soportes],
        "largos_apoyo": [{"centro": s.centro, "largo": s.largo, "ancho": s.ancho} for s in obra.soportes],
        "centros": centros, "controles": list(_controles(obra, local)),
        "eje": [local.punto(obra.eje.punto(s), obra.eje.cota(s)) for s in obra.eje.recorrido(a, b)],
    }


def main(argumentos):
    if len(argumentos) != 4:
        print("uso: python puente_eje.py eje.json obra.json geometria.json salida.rvt")
        return 2
    eje, obra, destino, salida = argumentos
    docs = []
    for ruta in (eje, obra):
        with open(ruta, encoding="utf-8") as f:
            docs.append(json.load(f))
    datos = geometria(docs[0], docs[1], salida)
    with open(destino, "w", encoding="utf-8") as f:
        json.dump(datos, f)
    print("%d solidos, %.1f m en %d vanos -> %s" % (len(datos["solidos"]), datos["longitud"], len(datos["luces"]), destino))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
