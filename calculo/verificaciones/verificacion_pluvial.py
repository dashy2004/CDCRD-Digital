# -*- coding: utf-8 -*-
"""Drenaje pluvial: bajantes, colectores y canaletas de techo, caudales, tubos y retencion.

Base: CDCRD Volumen II, Titulo 3 (3.3) y Titulo 7 (7.5) (limites/pluvial.json).
Manning y el volumen de retencion son calculo hidraulico: no salen de un articulo.

Entrada JSON (toda seccion es opcional; las tablas admiten --csv TABLA=archivo.csv):
  lluvia_techo: {"intensidad_mm_h", "fijada_por_autoridad"?: bool}
  bajantes:   [{"nombre", "diametro_mm", "area_techo_m2", "area_muro_m2"?, "descarga_gpm"?}]
  colectores: igual, con "pendiente_pct"
  canaletas:  igual, con "pendiente_pct" (semicirculares)
  superficies: [{"cuenca", "nombre", "area_m2", "tipo"? (Tabla 51), "c"?}]
  cuencas:    [{"nombre", "intensidad_mm_h"}]
  tramos:     [{"nombre", "diametro_mm", "pendiente_pct", "n", "caudal_l_s"? | "cuencas"?: [..]}]
  retencion:  {"cuenca" | ("area_m2", "c"), "tc_min", "caudal_salida_l_s",
               "volumen_disponible_m3"?, "idf": [{"duracion_min", "intensidad_mm_h"}, ...]}

Lecturas de tabla, siempre del lado seguro: columna de lluvia igual o superior, fila de
pendiente igual o inferior y mayor diametro tabulado que no pase del dado. No interpola.

Uso: python verificacion_pluvial.py entrada.json [--texto] [-o salida]
                                    [--csv superficies=areas.csv] | --test
"""

import math
import sys

from comun_edificio import (AVISO, CUMPLE, INCOMPLETO, NO_CUMPLE, ErrorEntrada, booleano,
                            cargar_limites, comparar, ejecutar, fila, lista, nombre, nombres_unicos, numero,
                            objeto, opcion, salida)

CLAVES_RETENCION = ("cuenca", "area_m2", "c", "tc_min", "caudal_salida_l_s",
                    "volumen_disponible_m3", "idf")
SALTO_MAXIMO = 4  # razon entre duraciones vecinas a partir de la cual interpolar no es fiable
HOLGURA_DIAMETRO = 0.5  # mm; el Codigo imprime 152.0 y 152.4 para el mismo tubo de 6"
LITROS_POR_M3 = 1000
NUMERICAS = ("diametro_mm", "area_techo_m2", "area_muro_m2", "descarga_gpm", "pendiente_pct",
             "area_m2", "c", "intensidad_mm_h", "n", "caudal_l_s")
NO_COMPRUEBA = (
    "la intensidad de lluvia: use la aprobada por la autoridad para el periodo de retorno exigido",
    "el tiempo de concentracion ni el desfase entre cuencas (los caudales se suman)",
    "remanso, perdidas en pozos, tapa, imbornales y borde libre de canales",
    "infiltracion y vaciado del estanque (retencion con caudal de salida constante)",
    "rebosaderos de techo",
)


# ---------------------------------------------------------------- techo

def leer_tabla(filas, intensidades, diametro, intensidad):
    """Area admisible en m2. Devuelve (area, columna, diametro tabulado) o (None, motivo, None)."""
    columna = next((i for i in intensidades if i >= intensidad - 1e-9), None)
    if columna is None:
        return None, "La lluvia de %g mm/h pasa de la tabla (%g)." % (intensidad, intensidades[-1]), None
    posibles = [d for d in filas if float(d) <= diametro + HOLGURA_DIAMETRO]
    if not posibles:
        return None, "El diametro de %g mm es menor que el primero de la tabla." % diametro, None
    elegido = max(posibles, key=float)
    return filas[elegido][intensidades.index(columna)], columna, elegido


def area_equivalente(dato, intensidad, limites):
    """3.3.3 y 3.3.5: techo + mitad del muro + descarga continua convertida en area."""
    descarga = limites["descarga_continua"]["valor"]
    por_gpm = descarga["m2_por_gpm"] * descarga["intensidad_mm_h"] / intensidad
    return (dato["area_techo_m2"] + limites["fraccion_muro"]["valor"] * (dato["area_muro_m2"] or 0)
            + por_gpm * (dato["descarga_gpm"] or 0))


def _pieza(dato, clase, con_pendiente):
    donde = "%s '%s'" % (clase, dato["nombre"])
    claves = ("nombre", "diametro_mm", "area_techo_m2", "area_muro_m2", "descarga_gpm")
    objeto(dato, donde, claves + (("pendiente_pct",) if con_pendiente else ()))
    limpio = {"nombre": dato["nombre"].strip(),
              "diametro_mm": numero(dato, "diametro_mm", donde, 10, 3000, obligatorio=True),
              "area_techo_m2": numero(dato, "area_techo_m2", donde, 0, 1e6, obligatorio=True),
              "area_muro_m2": numero(dato, "area_muro_m2", donde, 0, 1e6),
              "descarga_gpm": numero(dato, "descarga_gpm", donde, 0, 1e5)}
    if con_pendiente:
        return dict(limpio, pendiente_pct=numero(dato, "pendiente_pct", donde, 0, 100, True,
                                                 obligatorio=True))
    return limpio


def _anomalia(filas, intensidades, elegido, columna):
    """La tabla sigue area x lluvia = constante; avisa si una casilla se sale mas de 5 %."""
    impresa = filas[elegido][intensidades.index(columna)]
    esperada = filas[elegido][0] * intensidades[0] / columna
    if impresa <= esperada * 1.05 or impresa - esperada < 2:
        return None
    return ("La casilla impresa (%g m2) pasa %.0f %% de la proporcion de su propia fila (%.0f m2): "
            "posible errata del Codigo; confirme antes de apurar el tamano."
            % (impresa, 100 * (impresa / esperada - 1), esperada))


def _chequeo_pieza(pieza, clase, tabla, intensidad, limites):
    elemento, valor = pieza["nombre"], tabla["valor"]
    minimo = limites["diametro_minimo_techo"]
    diametro = pieza["diametro_mm"]
    alcanza = diametro + HOLGURA_DIAMETRO >= minimo["valor"]
    filas = [fila("Diametro minimo", elemento, CUMPLE if alcanza else NO_CUMPLE, minimo,
                  minimo["valor"], diametro, "mm (exigido / hay)")]
    tamanos, pendiente = valor.get("filas"), None
    if tamanos is None:
        pendiente = max((p for p in valor["pendientes"] if float(p) <= pieza["pendiente_pct"] + 1e-9),
                        key=float, default=None)
        if pendiente is None:
            return filas + [fila(clase, elemento, INCOMPLETO, tabla, unidad="m2",
                                 motivo="La pendiente de %g %% es menor que la minima de la tabla."
                                        % pieza["pendiente_pct"])]
        tamanos = valor["pendientes"][pendiente]
    demanda = area_equivalente(pieza, intensidad, limites)
    admisible, columna, elegido = leer_tabla(tamanos, valor["intensidades"], pieza["diametro_mm"],
                                             intensidad)
    if admisible is None:
        return filas + [fila(clase, elemento, INCOMPLETO, tabla, demanda, unidad="m2", motivo=columna)]
    lectura = {"diametro_tabla_mm": float(elegido), "lluvia_tabla_mm_h": columna}
    if pendiente is not None:
        lectura = dict(lectura, pendiente_tabla_pct=float(pendiente))
    filas.append(comparar(clase, elemento, demanda, admisible, tabla, "m2 de techo", lectura=lectura))
    aviso = _anomalia(tamanos, valor["intensidades"], elegido, columna)
    return filas + ([fila(clase, elemento, AVISO, tabla, motivo=aviso)] if aviso else [])


def _techo(entrada, limites):
    clases = (("bajantes", "Bajante", False), ("colectores", "Colector", True),
              ("canaletas", "Canaleta", True))
    if not any(entrada.get(clave) for clave, _, _ in clases):
        return []
    lluvia = objeto(entrada.get("lluvia_techo") or {}, "lluvia_techo",
                    ("intensidad_mm_h", "fijada_por_autoridad"))
    base = limites["intensidad_base"]
    intensidad = numero(lluvia, "intensidad_mm_h", "lluvia_techo", 0, 1000, True, obligatorio=True)
    autoridad = booleano(lluvia, "fijada_por_autoridad", "lluvia_techo")
    if intensidad >= base["valor"] or autoridad:
        filas = [fila("Lluvia de diseno del techo", "Techo", CUMPLE, base,
                      motivo="%g mm/h%s." % (intensidad, ", fijada por la autoridad" if autoridad else ""))]
    else:
        filas = [fila("Lluvia de diseno del techo", "Techo", INCOMPLETO, base,
                      motivo="%g mm/h es menor que la base de %g y no se declaro que la fije la "
                             "autoridad competente." % (intensidad, base["valor"]))]
    for clave, clase, con_pendiente in clases:
        piezas = lista(entrada, clave)
        nombres_unicos(piezas, clase)
        for dato in piezas:
            filas += _chequeo_pieza(_pieza(dato, clase, con_pendiente), clase, limites[clave],
                                    intensidad, limites)
    return filas


# ---------------------------------------------------------------- caudales

def _superficie(dato, indice, limites):
    donde = "Superficie %d" % indice
    objeto(dato, donde, ("cuenca", "nombre", "area_m2", "tipo", "c"), ("cuenca",))
    area = numero(dato, "area_m2", donde, 0, 1e9, True, obligatorio=True)
    c, tipo = numero(dato, "c", donde, 0, 1, True), dato.get("tipo")
    tabla, aviso = limites["coeficientes"], None
    if tipo is None and c is None:
        raise ErrorEntrada("%s: indique 'tipo' de la Tabla 51 o 'c'." % donde)
    if tipo is not None:
        menor, mayor = tabla["valor"][opcion(dato, "tipo", donde, tuple(tabla["valor"]))]
        c = mayor if c is None else c
        if not menor - 1e-9 <= c <= mayor + 1e-9:
            aviso = fila("Coeficiente de escurrimiento", dato.get("nombre") or donde,
                         INCOMPLETO if c < menor else AVISO, tabla,
                         motivo="C = %g queda fuera de %.2f-%.2f para '%s'." % (c, menor, mayor, tipo))
    return {"cuenca": nombre(dato, donde, "cuenca"), "area": area, "ca": c * area}, aviso


def _cuencas(entrada, limites):
    """7.5.4: Q = C I A / 3600, con C ponderado por area."""
    crudas = lista(entrada, "cuencas")
    nombres_unicos(crudas, "Cuenca")
    leidas = [_superficie(d, i, limites) for i, d in enumerate(lista(entrada, "superficies"), 1)]
    filas, conocidas = [aviso for _, aviso in leidas if aviso], {c["nombre"].strip() for c in crudas}
    huerfanas = sorted({s["cuenca"] for s, _ in leidas} - conocidas)
    if huerfanas:
        raise ErrorEntrada("Superficies de cuencas que no estan en 'cuencas': %s." % ", ".join(huerfanas))
    resultado, divisor = {}, limites["racional_divisor"]["valor"]
    for cruda in crudas:
        clave, donde = cruda["nombre"].strip(), "Cuenca '%s'" % cruda["nombre"]
        objeto(cruda, donde, ("nombre", "intensidad_mm_h"))
        propias = [s for s, _ in leidas if s["cuenca"] == clave]
        if not propias:
            raise ErrorEntrada("%s: no tiene superficies." % donde)
        area, ca = sum(s["area"] for s in propias), sum(s["ca"] for s in propias)
        lluvia = numero(cruda, "intensidad_mm_h", donde, 0, 1000, True)
        caudal = None if lluvia is None else ca * lluvia / divisor
        resultado = dict(resultado, **{clave: {"area_m2": area, "c": ca / area, "caudal_l_s": caudal}})
        if lluvia is None and clave != (entrada.get("retencion") or {}).get("cuenca"):
            filas.append(fila("Caudal de la cuenca", clave, INCOMPLETO, limites["racional_divisor"],
                              unidad="L/s", motivo="Falta 'intensidad_mm_h'."))
        filas.append(comparar("Area admitida para el metodo racional", clave, area / 1e6,
                              limites["racional_area_maxima_km2"]["valor"],
                              limites["racional_area_maxima_km2"], "km2"))
    return resultado, filas


def tubo_lleno(diametro_m, pendiente, n):
    """Manning a seccion llena: caudal en m3/s y velocidad en m/s."""
    velocidad = (diametro_m / 4) ** (2 / 3) * math.sqrt(pendiente) / n
    return velocidad * math.pi * diametro_m ** 2 / 4, velocidad


def tirante(caudal, diametro_m, pendiente, n):
    """Tirante relativo y velocidad para un caudal que no pasa del de tubo lleno."""
    def estado(angulo):
        area = diametro_m ** 2 / 8 * (angulo - math.sin(angulo))
        radio = area / (diametro_m * angulo / 2)
        velocidad = radio ** (2 / 3) * math.sqrt(pendiente) / n
        return area * velocidad, velocidad

    # Hasta 270 grados el caudal crece siempre y ya pasa del de tubo lleno (1.03 veces).
    bajo, alto = 1e-6, 1.5 * math.pi
    for _ in range(80):
        medio = (bajo + alto) / 2
        bajo, alto = (medio, alto) if estado(medio)[0] < caudal else (bajo, medio)
    return (1 - math.cos(alto / 2)) / 2, estado(alto)[1]


def _caudal_tramo(dato, donde, cuencas):
    directo, nombres = numero(dato, "caudal_l_s", donde, 0, 1e7), dato.get("cuencas")
    if (directo is None) == (nombres is None):
        raise ErrorEntrada("%s: indique 'caudal_l_s' o 'cuencas', uno de los dos." % donde)
    if directo is not None:
        return directo
    if not isinstance(nombres, list) or not nombres or not all(isinstance(c, str) for c in nombres):
        raise ErrorEntrada("%s: 'cuencas' debe ser una lista de nombres." % donde)
    if len(set(nombres)) != len(nombres):
        raise ErrorEntrada("%s: hay cuencas repetidas." % donde)
    caudales = [cuencas.get(c, {}).get("caudal_l_s") for c in nombres]
    if None in caudales:
        raise ErrorEntrada("%s: cuenca desconocida o sin 'intensidad_mm_h' en %s."
                           % (donde, ", ".join(nombres)))
    return sum(caudales)


def _chequeo_tramo(dato, cuencas, limites):
    donde = "Tramo '%s'" % dato["nombre"]
    objeto(dato, donde, ("nombre", "diametro_mm", "pendiente_pct", "n", "caudal_l_s", "cuencas"))
    diametro = numero(dato, "diametro_mm", donde, 10, 10000, obligatorio=True)
    pendiente = numero(dato, "pendiente_pct", donde, 0, 100, True, obligatorio=True) / 100
    n = numero(dato, "n", donde, 0.005, 0.1, obligatorio=True)
    caudal, elemento = _caudal_tramo(dato, donde, cuencas), dato["nombre"].strip()
    lleno, _ = tubo_lleno(diametro / 1000, pendiente, n)
    lleno_l_s = lleno * LITROS_POR_M3
    minimo, lenta = limites["diametro_minimo_red"], limites["velocidad_minima"]
    filas = [comparar("Diametro minimo de la red", elemento, minimo["valor"], diametro, minimo,
                      "mm (exigido / hay)"),
             comparar("Capacidad a tubo lleno (Manning)", elemento, caudal, lleno_l_s, None, "L/s")]
    if not caudal:
        return filas + [fila("Velocidad a caudal maximo", elemento, AVISO, lenta, unidad="m/s",
                             motivo="Tramo sin caudal: no hay velocidad que comparar.")]
    if caudal > lleno_l_s * (1 + 1e-9):
        return filas + [fila("Velocidad a caudal maximo", elemento, INCOMPLETO, lenta, unidad="m/s",
                             motivo="El tubo no lleva el caudal a gravedad: trabaja a presion.")]
    relativo, velocidad = tirante(caudal / LITROS_POR_M3, diametro / 1000, pendiente, n)
    return filas + [comparar("Velocidad a caudal maximo", elemento, lenta["valor"], velocidad, lenta,
                             "m/s (exigida / hay)", tirante_relativo=round(relativo, 3))]


# ---------------------------------------------------------------- retencion

def volumen_retencion(ca_m2, salida_m3_s, tc_min, idf):
    """Racional modificado: V(t) = C A i(t) t - Qs t, para t >= tc.

    Entre dos puntos de la curva la lamina sigue una recta en escala logaritmica, y se busca ahi
    el maximo: puede caer entre las duraciones dadas. Devuelve la lista ordenada por duracion.
    """
    puntos = [(t, i, False) for t, i in idf if t >= tc_min - 1e-9]
    for (t1, i1), (t2, i2) in zip(idf, idf[1:]):
        exponente = 1 + math.log(i2 / i1) / math.log(t2 / t1)  # lamina = P1 (t/t1)^exponente
        candidatas = [tc_min]
        if 0 < exponente < 1 and salida_m3_s:
            entra = ca_m2 * i1 / 1000 * t1 / 60 * exponente
            avance = math.log(entra / (salida_m3_s * t1 * 60)) / (1 - exponente)  # ln(t/t1) del maximo
            if 0 < avance < math.log(t2 / t1):
                candidatas.append(t1 * math.exp(avance))
        puntos += [(t, i1 * (t / t1) ** (exponente - 1), True) for t in candidatas
                   if t1 < t < t2 and t >= tc_min]
    return [{"duracion_min": t, "intensidad_mm_h": i, "interpolado": interpolado,
             "volumen_m3": max(0.0, ca_m2 * i / 1000 * t / 60 - salida_m3_s * t * 60)}
            for t, i, interpolado in sorted(puntos)]


def _curva_insuficiente(curva, critica, tc_min, duraciones):
    """Motivo por el que la curva dada no basta para fiarse del maximo, o None."""
    if critica is curva[0] and curva[0]["duracion_min"] > tc_min + 1e-9:
        return ("El maximo cae en la primera duracion (%g min), mayor que 'tc_min': anada duraciones "
                "mas cortas." % critica["duracion_min"])
    if not critica["volumen_m3"] and not critica["interpolado"]:
        return None  # en tc ya sale mas de lo que entra, y la intensidad solo baja despues
    if critica is curva[-1]:
        return ("El volumen aun crece en la ultima duracion (%g min): alargue la curva."
                % critica["duracion_min"])
    for t1, t2 in zip(duraciones, duraciones[1:]):
        if t1 <= critica["duracion_min"] <= t2 and t2 / t1 > SALTO_MAXIMO:
            return ("La curva salta de %g a %g min junto al maximo: anada duraciones intermedias."
                    % (t1, t2))
    return None


def _curva(crudas):
    """Curva de lluvia ordenada: la intensidad baja con la duracion y la lamina no decrece."""
    puntos = []
    for indice, dato in enumerate(crudas, 1):
        donde = "Punto %d de 'idf'" % indice
        objeto(dato, donde, ("duracion_min", "intensidad_mm_h"))
        puntos.append((numero(dato, "duracion_min", donde, 0, 20160, True, obligatorio=True),
                       numero(dato, "intensidad_mm_h", donde, 0, 1000, True, obligatorio=True)))
    puntos.sort()
    for (t1, i1), (t2, i2) in zip(puntos, puntos[1:]):
        if t1 == t2 or i2 > i1 or t2 * i2 < t1 * i1 * (1 - 1e-3):
            raise ErrorEntrada("retencion: curva 'idf' incoherente entre %g y %g min (la intensidad "
                               "debe bajar y la lamina total no puede disminuir)." % (t1, t2))
    return puntos


def _escorrentia(dato, cuencas):
    clave = dato.get("cuenca")
    if clave is not None:
        if (dato.get("area_m2") is not None or dato.get("c") is not None
                or not isinstance(clave, str) or clave not in cuencas):
            raise ErrorEntrada("retencion: 'cuenca' debe existir y no combinarse con 'area_m2' y 'c'.")
        return cuencas[clave]["area_m2"] * cuencas[clave]["c"]
    return (numero(dato, "area_m2", "retencion", 0, 1e9, True, obligatorio=True)
            * numero(dato, "c", "retencion", 0, 1, True, obligatorio=True))


def _retencion(entrada, cuencas):
    dato = entrada.get("retencion")
    if dato is None:
        return None, []
    tc = numero(dato, "tc_min", "retencion", 0, 1440, True, obligatorio=True)
    salida_ = numero(dato, "caudal_salida_l_s", "retencion", 0, 1e7, obligatorio=True)
    idf = _curva(lista(dato, "idf", True))
    curva = volumen_retencion(_escorrentia(dato, cuencas), salida_ / LITROS_POR_M3, tc, idf)
    if not curva:
        raise ErrorEntrada("retencion: ninguna duracion de 'idf' llega al 'tc_min'.")
    critica = max(curva, key=lambda p: p["volumen_m3"])
    disponible = numero(dato, "volumen_disponible_m3", "retencion", 0, 1e9)
    if disponible is None:
        filas = [fila("Volumen de retencion", "Estanque", INCOMPLETO, None, critica["volumen_m3"],
                      unidad="m3", motivo="Falta 'volumen_disponible_m3'.")]
    else:
        filas = [comparar("Volumen de retencion", "Estanque", critica["volumen_m3"], disponible, None, "m3")]
    insuficiente = _curva_insuficiente(curva, critica, tc, [t for t, _ in idf])
    if insuficiente:
        filas.append(fila("Duracion critica", "Estanque", INCOMPLETO, None, motivo=insuficiente))
    return {"critica": critica, "por_duracion": curva}, filas


def verificar(entrada):
    documento = cargar_limites("pluvial")
    limites = documento["limites"]
    objeto(entrada, "Entrada", ("id", "lluvia_techo", "bajantes", "colectores", "canaletas",
                                "superficies", "cuencas", "tramos", "retencion"))
    if entrada.get("retencion") is not None:
        objeto(entrada["retencion"], "retencion", CLAVES_RETENCION)
    chequeos = _techo(entrada, limites)
    cuencas, filas = _cuencas(entrada, limites)
    chequeos += filas
    tramos = lista(entrada, "tramos")
    nombres_unicos(tramos, "Tramo")
    for tramo in tramos:
        chequeos += _chequeo_tramo(tramo, cuencas, limites)
    retencion, filas = _retencion(entrada, cuencas)
    chequeos += filas
    if not chequeos:
        raise ErrorEntrada("La entrada no trae nada que revisar.")
    return salida(entrada, documento, chequeos, NO_COMPRUEBA, cuencas=cuencas, retencion=retencion)


if __name__ == "__main__":
    sys.exit(ejecutar(sys.argv[1:], verificar, __doc__, "test_pluvial",
                      ("bajantes", "colectores", "canaletas", "superficies", "cuencas", "tramos"),
                      NUMERICAS))
