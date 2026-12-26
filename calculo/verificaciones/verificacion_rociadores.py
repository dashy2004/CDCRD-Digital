# -*- coding: utf-8 -*-
"""Rociadores automaticos y pulsadores: cobertura, tipo, repuestos y altura.

Base: CDCRD Volumen V, Titulo 5, 5.6.7 y 5.5.1.1.2 (limites/rociadores.json).

Entrada JSON (cada tabla admite tambien --csv TABLA=archivo.csv):
  sistema:    {"riesgo": bajo|ordinario|alto, "grupo": A|E|...|S, "alta_estiba"?: bool,
               "repuestos"?: n, "detector_flujo"?: bool, "total_rociadores"?: n}
  recintos:   [{"nombre", "tipo": STD|EC|QR|QREC|RESIDENCIAL|CMSA|ESFR,
               "instalacion"?: techo|pared, "area_m2"?, "numero_rociadores"?, "riesgo"?, "grupo"?,
               "cobertura_listada_m2"?, "cielo_liso_y_plano"?: bool}]
  rociadores: [{"recinto", "nombre", "x", "y"}]   posiciones en metros (opcional)
  vertices:   [{"recinto", "x", "y"}]             contorno del recinto, en orden
  niveles:    [{"nombre", "recorrido_max_a_pulsador_m"?}]
  pulsadores: [{"nombre", "nivel", "altura_m"}]
  salidas:    [{"nivel", "nombre", "pulsador"?}]  pulsador que sirve a esa salida

Con posiciones y contorno se calcula el area que carga cada rociador: la parte del
recinto mas cercana a el que a los demas. Sin ellos, solo el promedio del recinto.

Uso: python verificacion_rociadores.py entrada.json [--texto] [-o salida]
                                       [--csv rociadores=posiciones.csv] | --test
"""

import math
import sys

from comun_edificio import (AVISO, CUMPLE, INCOMPLETO, NO_CUMPLE, ErrorEntrada, booleano,
                            cargar_limites, comparar, ejecutar, fila, lista, nombre,
                            nombres_unicos, numero, objeto, opcion, salida)

TIPOS = ("STD", "EC", "QR", "QREC", "RESIDENCIAL", "CMSA", "ESFR")
RIESGOS = ("bajo", "ordinario", "alto")
GRUPOS = ("A", "E", "G", "H", "I", "M", "O", "P", "R", "S")
NUMERICAS = ("x", "y", "area_m2", "numero_rociadores", "cobertura_listada_m2", "altura_m",
             "recorrido_max_a_pulsador_m")
LOGICAS = ("cielo_liso_y_plano",)
DISTANCIA_MINIMA = 0.01  # m; dos posiciones mas cerca se toman por un duplicado
CONTACTO = 1e-6  # m; por debajo, dos partes del contorno se tocan
NO_COMPRUEBA = (
    "separacion entre rociadores, distancia a muros y obstaculos (5.6.7.4.1 remite a NFPA 13, "
    "que no esta en el repositorio)",
    "hidraulica, caudal, presion, tuberias, bomba y reserva de agua",
    "si el uso exige rociadores, ni la clasificacion de riesgo declarada",
    "que los productos esten listados",
    "que la distancia declarada hasta el pulsador sea la real",
)


# ---------------------------------------------------------------- geometria

def area_poligono(vertices):
    """Area con signo (formula del agrimensor)."""
    return sum(a[0] * b[1] - b[0] * a[1]
               for a, b in zip(vertices, vertices[1:] + vertices[:1])) / 2


def recortar(vertices, punto, normal):
    """Deja la parte del poligono con (p - punto) . normal <= 0 (Sutherland-Hodgman)."""
    def lado(p):
        return (p[0] - punto[0]) * normal[0] + (p[1] - punto[1]) * normal[1]

    resultado = []
    for a, b in zip(vertices, vertices[1:] + vertices[:1]):
        da, db = lado(a), lado(b)
        if da <= 0:
            resultado.append(a)
        if (da < 0 < db) or (db < 0 < da):
            t = da / (da - db)
            resultado.append((a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])))
    return resultado


def areas_tributarias(contorno, puntos):
    """Area del recinto mas cercana a cada punto (celdas de Voronoi recortadas)."""
    areas = []
    for i, p in enumerate(puntos):
        celda = contorno
        otros = sorted((math.dist(p, q), q) for j, q in enumerate(puntos) if j != i)
        for distancia, q in otros:
            if not celda or distancia / 2 > max(math.dist(p, v) for v in celda):
                break
            medio = ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2)
            celda = recortar(celda, medio, (q[0] - p[0], q[1] - p[1]))
        areas.append(abs(area_poligono(celda)) if len(celda) > 2 else 0.0)
    return areas


def distancia_a_lado(punto, a, b):
    """Distancia de un punto al segmento a-b."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    largo2 = dx * dx + dy * dy
    t = max(0, min(1, ((punto[0] - a[0]) * dx + (punto[1] - a[1]) * dy) / largo2)) if largo2 else 0
    return math.dist(punto, (a[0] + t * dx, a[1] + t * dy))


def se_tocan(a, b, c, d):
    """Dos lados se cruzan, se solapan o se tocan en un extremo."""
    def giro(p, q, r):
        return (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])

    if giro(a, b, c) * giro(a, b, d) < 0 and giro(c, d, a) * giro(c, d, b) < 0:
        return True
    return min(distancia_a_lado(a, c, d), distancia_a_lado(b, c, d),
               distancia_a_lado(c, a, b), distancia_a_lado(d, a, b)) < CONTACTO


def contorno_valido(vertices, donde):
    """Exige un poligono simple: con area, sin vertices repetidos ni lados que se toquen."""
    if len(vertices) > 1 and vertices[0] == vertices[-1]:
        vertices = vertices[:-1]
    if len(vertices) < 3 or abs(area_poligono(vertices)) < 1e-6:
        raise ErrorEntrada("%s: el contorno necesita tres vertices no alineados." % donde)
    lados = list(zip(vertices, vertices[1:] + vertices[:1]))
    for i, (a, b) in enumerate(lados):
        siguiente = lados[(i + 1) % len(lados)][1]
        regresa = distancia_a_lado(siguiente, a, b) < CONTACTO or distancia_a_lado(a, b, siguiente) < CONTACTO
        otros = lados[i + 2:len(lados) - (i == 0)]
        if math.dist(a, b) < CONTACTO or regresa or any(se_tocan(a, b, *otro) for otro in otros):
            raise ErrorEntrada("%s: el contorno se cruza, se toca o repite un vertice cerca de "
                               "(%g, %g). Debe ser un solo poligono." % (donde, *b))
    return vertices


def dentro(punto, vertices):
    """Punto dentro del poligono o a menos de 1 mm de su borde."""
    x, y = punto
    interior = False
    for (x1, y1), (x2, y2) in zip(vertices, vertices[1:] + vertices[:1]):
        if distancia_a_lado(punto, (x1, y1), (x2, y2)) <= 1e-3:
            return True
        if (y1 > y) != (y2 > y) and x < (x2 - x1) * (y - y1) / (y2 - y1) + x1:
            interior = not interior
    return interior


# ---------------------------------------------------------------- reglas

def tipos_admitidos(riesgo, grupo, alta_estiba, limites):
    """Tabla 8: tipos por riesgo y grupo; tupla vacia si la tabla no trae la combinacion."""
    por_grupo = limites["tipos"]["valor"][riesgo]
    if riesgo == "alto" and grupo == "A":
        return ("ESFR",) if alta_estiba else ("CMSA",)
    return tuple(por_grupo.get(grupo) or por_grupo.get("otros") or ())


def _chequeo_tipo(recinto, sistema, limites):
    tabla, tipo = limites["tipos"], recinto["tipo"]
    admitidos = tipos_admitidos(recinto["riesgo"], recinto["grupo"], sistema["alta_estiba"], limites)
    base = ("Tipo de rociador segun el riesgo", recinto["nombre"])
    contexto = "riesgo %s, Grupo %s" % (recinto["riesgo"], recinto["grupo"])
    if tipo in admitidos:
        return fila(*base, CUMPLE, tabla, motivo="%s admitido: %s." % (tipo, contexto))
    lista_ = ", ".join(admitidos) or "ningun tipo"
    if tipo == "STD" and recinto["instalacion"] == "techo":
        return fila(*base, AVISO, limites["convencional_en_todo_riesgo"],
                    motivo="5.6.7.2.3 permite el convencional montante o colgante en todo riesgo, "
                           "pero la Tabla 8 (p. 280-281) lista %s para %s. El Codigo no concuerda "
                           "consigo mismo: confirme el tipo con la autoridad." % (lista_, contexto))
    if not admitidos:
        return fila(*base, INCOMPLETO, tabla, motivo="La Tabla 8 no trae %s." % contexto)
    return fila(*base, NO_CUMPLE, tabla,
                motivo="La Tabla 8 lista %s para %s; llego %s." % (lista_, contexto, tipo))


def cobertura_maxima(recinto, limites):
    """5.6.7.1.2. Devuelve (m2 por rociador, motivo). El listado del producto solo puede reducir."""
    tipo, listada = recinto["tipo"], recinto.get("cobertura_listada_m2")
    por_riesgo = limites["cobertura"]["valor"].get(tipo, {}).get(recinto["instalacion"], {})
    maxima = por_riesgo.get(recinto["riesgo"])
    if maxima is None:
        falta = "El Codigo no da cobertura para %s de %s en riesgo %s" % (
            tipo, recinto["instalacion"], recinto["riesgo"])
        if listada is None:
            return None, falta + "; indique 'cobertura_listada_m2' segun el listado del producto."
        return listada, falta + "; se uso la del listado del producto."
    if listada is not None and listada < maxima:
        return listada, "Manda el listado del producto; el Codigo admite %g m2." % maxima
    return maxima, None


def _chequeo_pared(recinto, limites):
    if recinto["instalacion"] != "pared":
        return []
    limite, base = limites["pared_solo_riesgo_bajo"], ("Rociador de pared", recinto["nombre"])
    if recinto["riesgo"] != "bajo":
        nota = (" 5.6.7.1.2 si le da cobertura (9.3 m2): el Codigo no concuerda consigo mismo y "
                "aqui manda la prohibicion." if recinto["riesgo"] == "ordinario" else "")
        return [fila(*base, NO_CUMPLE, limite, motivo="Solo se admite en riesgo ligero." + nota)]
    liso = recinto.get("cielo_liso_y_plano")
    if liso is None:
        return [fila(*base, INCOMPLETO, limite, motivo="Falta 'cielo_liso_y_plano'.")]
    return [fila(*base, CUMPLE if liso else NO_CUMPLE, limite,
                 motivo="Riesgo ligero con cielo %sliso y plano." % ("" if liso else "que no es "))]


def _chequeo_cobertura(recinto, puntos, contorno, limites):
    maxima, motivo = cobertura_maxima(recinto, limites)
    limite, elemento = limites["cobertura"], recinto["nombre"]
    if maxima is None:
        return [fila("Cobertura", elemento, INCOMPLETO, limite, unidad="m2/rociador", motivo=motivo)], []
    area = abs(area_poligono(contorno)) if contorno else recinto.get("area_m2")
    cantidad = len(puntos) or recinto.get("numero_rociadores")
    if area is None or cantidad is None:
        return [fila("Cobertura", elemento, INCOMPLETO, limite, capacidad=maxima, unidad="m2/rociador",
                     motivo="Faltan el area o los rociadores del recinto.")], []
    minimos = math.ceil(area / maxima - 1e-9)
    if not cantidad:
        return [fila("Cobertura media", elemento, NO_CUMPLE, limite, capacidad=maxima,
                     unidad="m2/rociador", motivo="Recinto declarado sin rociadores.",
                     rociadores=0, minimo_por_area=minimos)], []
    filas = [comparar("Cobertura media", elemento, area / cantidad, maxima, limite, "m2/rociador",
                      motivo, rociadores=cantidad, minimo_por_area=minimos)]
    if not (puntos and contorno):
        estado = INCOMPLETO if puntos else AVISO
        return filas + [fila("Area que carga cada rociador", elemento, estado, limite, unidad="m2/rociador",
                             motivo="Solo se reviso la media del recinto. Para el reparto hacen falta "
                                    "'rociadores' y 'vertices'.")], []
    areas = areas_tributarias(contorno, [p for _, p in puntos])
    detalle = [{"recinto": elemento, "rociador": n, "area_m2": round(a, 2),
                "excede": a > maxima + 1e-6} for (n, _), a in zip(puntos, areas)]
    exceden = [d["rociador"] for d in detalle if d["excede"]]
    peor = max(areas)
    extra = {"rociadores_que_exceden": exceden} if exceden else {}
    filas.append(comparar("Area que carga el rociador mas cargado", elemento, peor,
                          maxima + (1e-6 if not exceden else 0), limite, "m2/rociador",
                          "%d de %d rociadores pasan del limite." % (len(exceden), cantidad)
                          if exceden else None, **extra))
    return filas, detalle


def repuestos_exigidos(total, limite):
    """5.6.7.6.1. Con 300 y 1000 justos el Codigo calla: se usa el valor mayor."""
    valores = limite["valor"]
    if total < 300:
        return valores["menos_de_300"]
    return valores["menos_de_1000"] if total < 1000 else valores["mas_de_1000"]


def _chequeos_sistema(sistema, contados, limites):
    declarado = sistema.get("total_rociadores")
    if declarado is not None and contados is not None and declarado < contados:
        raise ErrorEntrada("sistema: 'total_rociadores' (%d) es menor que los de los recintos (%d)."
                           % (declarado, contados))
    total = declarado if declarado is not None else contados
    repuestos, flujo = limites["repuestos"], limites["detector_flujo_desde"]
    if total is None:
        return [fila("Rociadores de repuesto", "Sistema", INCOMPLETO, repuestos,
                     motivo="No se conoce el total: falta en algun recinto.")]
    if not total:
        return []
    filas = []
    exigidos, hay = repuestos_exigidos(total, repuestos), sistema.get("repuestos")
    justo = "El Codigo no define el caso de %d justos; se exige el mayor." % total
    if hay is None:
        filas.append(fila("Rociadores de repuesto", "Sistema", INCOMPLETO, repuestos, exigidos,
                          unidad="repuestos", motivo="Falta 'repuestos'."))
    else:
        filas.append(comparar("Rociadores de repuesto", "Sistema", exigidos, hay, repuestos,
                              "repuestos (exigidos / hay)", justo if total in (300, 1000) else None))
    if total > flujo["valor"]:
        tiene = sistema.get("detector_flujo")
        estado = INCOMPLETO if tiene is None else CUMPLE if tiene else NO_CUMPLE
        filas.append(fila("Detector de flujo de agua", "Sistema", estado, flujo,
                          motivo="%d rociadores: el detector es obligatorio." % total))
    return filas


def _chequeos_pulsadores(entrada, limites):
    niveles, pulsadores = lista(entrada, "niveles"), lista(entrada, "pulsadores")
    conocidos, salidas = nombres_unicos(niveles, "Nivel"), lista(entrada, "salidas")
    nombres_unicos(pulsadores, "Pulsador")
    filas, ubicacion = [], {}
    altura = limites["pulsador_altura"]
    for dato in pulsadores:
        donde = "Pulsador '%s'" % dato["nombre"]
        objeto(dato, donde, ("nombre", "nivel", "altura_m"), ("nivel", "altura_m"))
        ubicacion = dict(ubicacion, **{dato["nombre"].strip(): _nivel(dato, donde, conocidos)})
        alto = numero(dato, "altura_m", donde, minimo=0, maximo=10)
        minimo, maximo = altura["valor"]["min"], altura["valor"]["max"]
        correcto = minimo - 1e-9 <= alto <= maximo + 1e-9
        filas.append(fila("Altura del pulsador", dato["nombre"], CUMPLE if correcto else NO_CUMPLE,
                          altura, motivo="A %g m; se admite de %.2f a %.2f m." % (alto, minimo, maximo)))
    for nivel in niveles:
        filas.append(_recorrido_pulsador(nivel, ubicacion, limites["pulsador_recorrido"]))
    vistas = set()
    for indice, dato in enumerate(salidas, 1):
        donde = "Salida %d" % indice
        objeto(dato, donde, ("nivel", "nombre", "pulsador"), ("nivel", "nombre"))
        clave = (_nivel(dato, donde, conocidos), nombre(dato, donde))
        if clave in vistas:
            raise ErrorEntrada("La salida '%s / %s' esta repetida." % clave)
        vistas.add(clave)
        filas.append(_salida_con_pulsador(dato, clave[0], ubicacion, limites["pulsador_por_salida"]))
    return filas + [fila("Pulsador cerca de la salida", nivel, INCOMPLETO, limites["pulsador_por_salida"],
                         motivo="El nivel no tiene 'salidas' declaradas.")
                    for nivel in sorted(conocidos - {n for n, _ in vistas})]


def _nivel(dato, donde, conocidos):
    nivel = nombre(dato, donde, "nivel")
    if nivel not in conocidos:
        raise ErrorEntrada("%s: el nivel '%s' no esta en 'niveles'." % (donde, nivel))
    return nivel


def _recorrido_pulsador(nivel, ubicacion, limite):
    donde = "Nivel '%s'" % nivel["nombre"]
    objeto(nivel, donde, ("nombre", "recorrido_max_a_pulsador_m"))
    recorrido = numero(nivel, "recorrido_max_a_pulsador_m", donde, minimo=0, maximo=5000)
    if nivel["nombre"].strip() not in ubicacion.values():
        return fila("Recorrido hasta un pulsador", nivel["nombre"], NO_CUMPLE, limite,
                    motivo="El nivel no tiene pulsadores declarados.")
    if recorrido is None:
        return fila("Recorrido hasta un pulsador", nivel["nombre"], INCOMPLETO, limite,
                    capacidad=limite["valor"], unidad="m", motivo="Falta 'recorrido_max_a_pulsador_m'.")
    return comparar("Recorrido hasta un pulsador", nivel["nombre"], recorrido, limite["valor"], limite, "m")


def _salida_con_pulsador(dato, nivel, ubicacion, limite):
    elemento, pulsador = "%s / %s" % (nivel, nombre(dato, "Salida")), dato.get("pulsador")
    if pulsador is not None and not isinstance(pulsador, str):
        raise ErrorEntrada("Salida '%s': 'pulsador' debe ser un nombre." % elemento)
    if not pulsador:
        return fila("Pulsador cerca de la salida", elemento, NO_CUMPLE, limite,
                    motivo="La salida no tiene pulsador asignado.")
    if ubicacion.get(pulsador.strip()) != nivel:
        raise ErrorEntrada("Salida '%s': el pulsador '%s' no existe en ese nivel." % (elemento, pulsador))
    return fila("Pulsador cerca de la salida", elemento, CUMPLE, limite,
                motivo="Pulsador %s. El Codigo no da una distancia para 'cerca'." % pulsador)


# ---------------------------------------------------------------- entrada

def _sistema(entrada):
    crudo = objeto(entrada.get("sistema", {}), "sistema",
                   ("riesgo", "grupo", "alta_estiba", "repuestos", "detector_flujo", "total_rociadores"))
    return {"riesgo": opcion(crudo, "riesgo", "sistema", RIESGOS),
            "grupo": opcion(crudo, "grupo", "sistema", GRUPOS),
            "alta_estiba": bool(booleano(crudo, "alta_estiba", "sistema")),
            "detector_flujo": booleano(crudo, "detector_flujo", "sistema"),
            "repuestos": numero(crudo, "repuestos", "sistema", minimo=0, entero=True),
            "total_rociadores": numero(crudo, "total_rociadores", "sistema", minimo=0, entero=True)}


def _recinto(dato, sistema):
    donde = "Recinto '%s'" % dato["nombre"]
    objeto(dato, donde, ("nombre", "tipo", "instalacion", "area_m2", "numero_rociadores", "riesgo",
                         "grupo", "cobertura_listada_m2", "cielo_liso_y_plano"))
    return {"nombre": dato["nombre"].strip(),
            "tipo": opcion(dato, "tipo", donde, TIPOS),
            "instalacion": opcion(dato, "instalacion", donde, ("techo", "pared"), "techo"),
            "riesgo": opcion(dato, "riesgo", donde, RIESGOS, sistema["riesgo"]),
            "grupo": opcion(dato, "grupo", donde, GRUPOS, sistema["grupo"]),
            "area_m2": numero(dato, "area_m2", donde, minimo=0, estricto=True, maximo=1e6),
            "numero_rociadores": numero(dato, "numero_rociadores", donde, minimo=0, entero=True),
            "cobertura_listada_m2": numero(dato, "cobertura_listada_m2", donde, minimo=0,
                                           estricto=True, maximo=100),
            "cielo_liso_y_plano": booleano(dato, "cielo_liso_y_plano", donde)}


def _puntos(entrada, clave, recintos, con_nombre):
    grupos = {r: () for r in recintos}
    for indice, dato in enumerate(lista(entrada, clave), 1):
        donde = "%s %d" % (clave, indice)
        objeto(dato, donde, ("recinto", "nombre", "x", "y") if con_nombre else ("recinto", "x", "y"))
        recinto = nombre(dato, donde, "recinto")
        if recinto not in grupos:
            raise ErrorEntrada("%s: el recinto '%s' no esta en 'recintos'." % (donde, recinto))
        punto = (numero(dato, "x", donde, obligatorio=True), numero(dato, "y", donde, obligatorio=True))
        nuevo = (nombre(dato, donde), punto) if con_nombre else punto
        grupos = dict(grupos, **{recinto: grupos[recinto] + (nuevo,)})
    return {r: list(p) for r, p in grupos.items()}


def _validar_posiciones(recinto, puntos, contorno):
    donde = "Recinto '%s'" % recinto["nombre"]
    declarados = recinto["numero_rociadores"]
    if puntos and declarados is not None and declarados != len(puntos):
        raise ErrorEntrada("%s: dice %d rociadores y trae %d posiciones."
                           % (donde, declarados, len(puntos)))
    if len({n for n, _ in puntos}) != len(puntos):
        raise ErrorEntrada("%s: hay nombres de rociador repetidos." % donde)
    ordenados = sorted(puntos, key=lambda p: p[1])
    for i, (uno, a) in enumerate(ordenados):
        for otro, b in ordenados[i + 1:]:
            if b[0] - a[0] > DISTANCIA_MINIMA:
                break
            if math.dist(a, b) < DISTANCIA_MINIMA:
                raise ErrorEntrada("%s: '%s' y '%s' estan en el mismo punto." % (donde, uno, otro))
    if not contorno:
        return None
    limpio = contorno_valido(contorno, donde)
    fuera = [n for n, p in puntos if not dentro(p, limpio)]
    if fuera:
        raise ErrorEntrada("%s: rociadores fuera del contorno: %s." % (donde, ", ".join(fuera)))
    area, declarada = abs(area_poligono(limpio)), recinto["area_m2"]
    if declarada is not None and abs(area - declarada) > 0.02 * declarada:
        raise ErrorEntrada("%s: el contorno mide %.2f m2 y se declararon %.2f."
                           % (donde, area, declarada))
    return limpio


def verificar(entrada):
    documento = cargar_limites("rociadores")
    limites = documento["limites"]
    objeto(entrada, "Entrada", ("id", "sistema", "recintos", "rociadores", "vertices", "niveles",
                                "pulsadores", "salidas"))
    chequeos, detalle, conteos = [], [], []
    if entrada.get("recintos"):
        sistema = _sistema(entrada)
        crudos = lista(entrada, "recintos", True)
        nombres_unicos(crudos, "Recinto")
        recintos = [_recinto(dato, sistema) for dato in crudos]
        claves = [r["nombre"] for r in recintos]
        puntos = _puntos(entrada, "rociadores", claves, True)
        vertices = _puntos(entrada, "vertices", claves, False)
        for recinto in recintos:
            suyos = puntos[recinto["nombre"]]
            contorno = _validar_posiciones(recinto, suyos, vertices[recinto["nombre"]])
            filas, areas = _chequeo_cobertura(recinto, suyos, contorno, limites)
            chequeos += [_chequeo_tipo(recinto, sistema, limites)] + _chequeo_pared(recinto, limites) + filas
            detalle += areas
            conteos.append(len(suyos) or recinto["numero_rociadores"])
        contados = None if None in conteos else sum(conteos)
        chequeos += _chequeos_sistema(sistema, contados, limites)
    elif any(entrada.get(c) for c in ("sistema", "rociadores", "vertices")):
        raise ErrorEntrada("Hay datos de rociadores, pero falta 'recintos'.")
    chequeos += _chequeos_pulsadores(entrada, limites)
    if not chequeos:
        raise ErrorEntrada("La entrada no trae recintos ni pulsadores que revisar.")
    return salida(entrada, documento, chequeos, NO_COMPRUEBA, area_por_rociador=detalle)


if __name__ == "__main__":
    sys.exit(ejecutar(sys.argv[1:], verificar, __doc__, "test_rociadores",
                      ("recintos", "rociadores", "vertices", "niveles", "pulsadores", "salidas"),
                      NUMERICAS, LOGICAS))
