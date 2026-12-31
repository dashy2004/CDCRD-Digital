# -*- coding: utf-8 -*-
"""Medios de egreso: ocupantes, capacidad y numero de salidas, anchos y recorridos.

Base: CDCRD Volumen V, Titulo 5, capitulos 5.3 y 5.4 (limites/evacuacion.json).

Entrada JSON (tablas planas; cada una admite tambien --csv TABLA=archivo.csv):
  edificio:  {"rociadores": bool, "riesgo": bajo|ordinario|alto}
  niveles:   [{"nombre", "grupo": A|E|G|H|I|M|O|P|R|S, "uso_h"?, "riesgo"?,
              "recorrido_max_m"?, "recorrido_habitacion_m"?, "personas_de_otros_niveles"?}]
  recintos:  [{"nivel", "nombre", "uso", "area_m2" | "asientos" | "grada_m" | "personas"}]
  salidas:   [{"nivel", "nombre", "tipo": puerta|escalera|rampa, "ancho_m",
              "personas_servidas"?}]
              Filas con igual nivel y nombre son componentes en serie: manda el menor.

Uso: python verificacion_evacuacion.py entrada.json [--texto] [-o salida]
                                       [--csv recintos=recintos.csv] | --test
"""

import math
import sys

from comun_edificio import (AVISO, CUMPLE, INCOMPLETO, NO_CUMPLE, ErrorEntrada, booleano,
                            cargar_limites, comparar, ejecutar, fila, lista, nombre,
                            nombres_unicos, numero, objeto, opcion, salida)

GRUPOS = ("A", "E", "G", "H", "I", "M", "O", "P", "R", "S")
RIESGOS = ("bajo", "ordinario", "alto")
MEDIDAS = ("area_m2", "asientos", "grada_m", "personas")
NUMERICAS = MEDIDAS + ("ancho_m", "personas_servidas", "recorrido_max_m",
                       "recorrido_habitacion_m", "personas_de_otros_niveles")
NO_COMPRUEBA = (
    "la longitud real de los recorridos (se declara; no se mide en planta)",
    "separacion entre salidas, pasillos sin salida, puertas, herrajes, senales e iluminacion",
    "huella, contrahuella, barandas, resistencia al fuego y descarga al exterior",
    "que la carga de ocupantes declarada corresponda al uso real",
    "la perdida de una salida: el Codigo no la pide de forma expresa en 5.3.1.2",
)


def ocupantes_recinto(recinto, limites):
    """5.4.2.1.1: CO = AP / FCO, redondeado hacia arriba en cada recinto."""
    donde = "Recinto '%s'" % nombre(recinto, "Recinto")
    objeto(recinto, donde, ("nivel", "nombre", "uso") + MEDIDAS, ("nivel",))
    dadas = [m for m in MEDIDAS if recinto.get(m) is not None]
    if len(dadas) != 1:
        raise ErrorEntrada("%s: indique una sola medida entre %s." % (donde, ", ".join(MEDIDAS)))
    medida = dadas[0]
    valor = numero(recinto, medida, donde, minimo=0, maximo=1e6,
                   estricto=medida in ("area_m2", "grada_m"),
                   entero=medida in ("asientos", "personas"))
    if medida in ("asientos", "personas"):
        return valor, "%d %s" % (valor, medida), None
    if medida == "grada_m":
        paso = limites["grada_m_por_persona"]["valor"]
        return techo(valor / paso), "%g m / %g m por persona" % (valor, paso), None
    factores = limites["factor_ocupantes"]["valor"]
    sin_factor = limites["usos_sin_factor"]["valor"]
    uso = opcion(recinto, "uso", donde, tuple(factores) + tuple(sin_factor))
    if uso in sin_factor:
        return None, None, "La Tabla 1 dice N/A para '%s'; declare 'personas'." % sin_factor[uso]
    factor = factores[uso]["m2_por_persona"]
    detalle = "%g m2 (area %s) / %g" % (valor, factores[uso]["area"], factor)
    return techo(valor / factor), detalle, None


def techo(valor):
    return math.ceil(valor - 1e-9)


def _salidas_por_nivel(filas, niveles):
    """Agrupa los componentes en serie de cada salida."""
    agrupadas = {n: {} for n in niveles}
    for indice, dato in enumerate(filas, 1):
        donde = "Salida %d" % indice
        objeto(dato, donde, ("nivel", "nombre", "tipo", "ancho_m", "personas_servidas"),
               ("nivel", "nombre", "tipo", "ancho_m"))
        nivel = _nivel_conocido(dato, donde, niveles)
        componente = {
            "tipo": opcion(dato, "tipo", donde, ("puerta", "escalera", "rampa")),
            "ancho_m": numero(dato, "ancho_m", donde, minimo=0, estricto=True, maximo=30),
            "personas_servidas": numero(dato, "personas_servidas", donde, minimo=0, entero=True)}
        clave = nombre(dato, donde)
        previos = agrupadas[nivel].get(clave, ())
        agrupadas[nivel] = dict(agrupadas[nivel], **{clave: previos + (componente,)})
    return agrupadas


def _nivel_conocido(dato, donde, niveles):
    nivel = nombre(dato, donde, "nivel")
    if nivel not in niveles:
        raise ErrorEntrada("%s: el nivel '%s' no esta en 'niveles'." % (donde, nivel))
    return nivel


def factores_capacidad(nivel, edificio, limites):
    """Tabla 2, segun riesgo, grupo y rociadores. Si caben dos filas manda la mas exigente."""
    tabla = limites["factor_capacidad"]["valor"]
    filas = ["general"]
    if "alto" in edificio["riesgos"]:
        filas.append("alto_riesgo")
    if nivel["grupo"] == "S" and not edificio["rociadores"]:
        filas.append("salud_sin_rociadores")
    if nivel.get("uso_h") == "pensiones_asilos":
        filas.append("asilos")
    return {pieza: max(tabla[f][pieza] for f in filas) for pieza in ("escalera", "otros")}, filas[1:] or filas


def capacidad_salida(componentes, factores):
    """5.4.2.1.2: personas = ancho / FC. En serie manda el componente menor."""
    return min(math.floor(c["ancho_m"] * 100 / factores["escalera" if c["tipo"] == "escalera"
                                                         else "otros"] + 1e-9)
               for c in componentes)


def salidas_exigidas(personas, unica_permitida, limite):
    """5.3.1.2. Con 1000 justas el Codigo calla: se usa el valor mas exigente."""
    valores = limite["valor"]
    if unica_permitida:
        return 1
    if personas >= 1000:
        return valores["mas_de_1000"]
    return valores["mas_de_500"] if personas > 500 else valores["minimo"]


def limite_recorrido(nivel, riesgo, rociadores, limites):
    """Distancia maxima del grupo. Devuelve (caso, limite, motivo si falta)."""
    limite = limites["recorrido"][nivel["grupo"]]
    for caso in limite["valor"]:
        if "riesgo" in caso and riesgo not in caso["riesgo"]:
            continue
        if "uso" in caso and nivel.get("uso_h") != caso["uso"]:
            continue
        maximo = caso.get("max_rociadores", caso.get("max")) if rociadores else caso.get("max")
        habitacion = (caso.get("habitacion_rociadores") if rociadores else None) or caso.get("habitacion")
        return dict(caso, aplicable=maximo, aplicable_habitacion=habitacion), limite, None
    if nivel["grupo"] == "H":
        return None, limite, "Grupo H: indique 'uso_h' (pensiones_asilos, hoteles o apartamentos)."
    return None, limite, ("El Codigo no fija distancia para Grupo %s con riesgo %s."
                          % (nivel["grupo"], riesgo))


def _chequeo_recorrido(nivel, edificio, limites):
    elemento = nivel["nombre"]
    riesgo = nivel.get("riesgo") or edificio["riesgo"]
    caso, limite, falta = limite_recorrido(nivel, riesgo, edificio["rociadores"], limites)
    titulo = "Recorrido hasta la salida"
    if falta:
        return [fila(titulo, elemento, INCOMPLETO, limite, motivo=falta)]
    if caso.get("sin_limite"):
        return [fila(titulo, elemento, CUMPLE, limite, nivel.get("recorrido_max_m"), unidad="m",
                     motivo="Grupo A con riesgo bajo: el Codigo no pone limite.")]
    pares = [(titulo, "recorrido_max_m", caso["aplicable"])]
    if caso["aplicable_habitacion"]:
        pares.append(("Recorrido de la habitacion al corredor", "recorrido_habitacion_m",
                      caso["aplicable_habitacion"]))
    return [comparar(nombre_, elemento, nivel[clave], maximo, limite, "m")
            if nivel.get(clave) is not None
            else fila(nombre_, elemento, INCOMPLETO, limite, capacidad=maximo, unidad="m",
                      motivo="Falta '%s'." % clave)
            for nombre_, clave, maximo in pares]


def _chequeo_anchos(nivel, salidas, carga_edificio, limites):
    """Tabla 3 y 5.4.3.3.2: ancho libre minimo de cada componente."""
    minimos = limites["ancho_minimo"]
    if len(salidas) == 1:
        return [fila("Ancho minimo", nivel["nombre"], INCOMPLETO, minimos,
                     motivo="Con un unico medio de egreso la Tabla 3 no aplica: remite al "
                            "Titulo de Circulacion Vertical, que aqui no se revisa.")]
    filas = []
    for salida_, componentes in salidas.items():
        for componente in componentes:
            tipo, ancho = componente["tipo"], componente["ancho_m"]
            limite, motivo = minimos, None
            if tipo == "puerta":
                exigido = minimos["valor"]["puerta"]
            elif tipo == "rampa":
                limite = limites["ancho_minimo_rampa"]
                exigido = limite["valor"]
            else:
                servidas = componente["personas_servidas"]
                if servidas is None:
                    servidas = carga_edificio
                    motivo = "Sin 'personas_servidas': se uso la carga de todo el edificio."
                exigido = minimos["valor"]["escalera_mas_de_50" if servidas > 50
                                           else "escalera_hasta_50"]
            filas.append(comparar("Ancho minimo de " + tipo, "%s / %s" % (nivel["nombre"], salida_),
                                  exigido, ancho, limite, "m (exigido / libre)", motivo))
    return filas


def _chequeo_capacidad(nivel, propias, recibidas, salidas, edificio, limites):
    limite = limites["factor_capacidad"]
    factores, filas_tabla = factores_capacidad(nivel, edificio, limites)
    detalle = {s: capacidad_salida(c, factores) for s, c in salidas.items()}
    motivo = None
    if recibidas:
        motivo = ("%d personas propias y %d de otros niveles que descargan por este (5.4.1.4, p. 239"
                  "; Grupo O: 5.3.8.1.5, p. 229-230)." % (propias, recibidas))
    return comparar("Capacidad de las salidas", nivel["nombre"], propias + recibidas,
                    sum(detalle.values()), limite, "personas", motivo, capacidad_por_salida=detalle,
                    factores_cm_por_persona=dict(factores, filas_tabla_2=filas_tabla))


def _chequeo_numero(nivel, propias, carga_edificio, salidas, edificio, limites):
    limite = limites["numero_salidas"]
    unica = (not edificio["residencial"] and edificio["riesgos"] == {"bajo"}
             and carga_edificio <= limite["valor"]["unica_hasta"])
    exigidas = salidas_exigidas(propias, unica, limite)
    motivo = None
    if propias == 1000:
        motivo = "El Codigo no define el caso de 1000 personas justas; se exige el valor mayor."
    filas = [comparar("Numero de salidas", nivel["nombre"], exigidas, len(salidas), limite,
                      "salidas (exigidas / hay)", motivo)]
    por_edificio = salidas_exigidas(carga_edificio, unica, limite)
    if por_edificio > exigidas and len(salidas) < por_edificio:
        filas.append(fila("Numero de salidas", nivel["nombre"], AVISO, limite,
                          motivo="Se conto la carga del nivel. Si la autoridad cuenta la del "
                                 "edificio (%d personas), pediria %d salidas en cada piso."
                                 % (carga_edificio, por_edificio)))
    return filas


def _validar(entrada):
    objeto(entrada, "Entrada", ("id", "edificio", "niveles", "recintos", "salidas"), ("edificio",))
    edificio = objeto(entrada["edificio"], "edificio",
                      ("rociadores", "riesgo"))
    limpio = {"rociadores": booleano(edificio, "rociadores", "edificio", True),
              "riesgo": opcion(edificio, "riesgo", "edificio", RIESGOS)}
    niveles = lista(entrada, "niveles", True)
    nombres_unicos(niveles, "Nivel")
    niveles = [dict(n, nombre=n["nombre"].strip()) for n in niveles]
    for nivel in niveles:
        donde = "Nivel '%s'" % nivel["nombre"]
        objeto(nivel, donde, ("nombre", "grupo", "uso_h", "riesgo", "recorrido_max_m",
                              "recorrido_habitacion_m", "personas_de_otros_niveles"))
        opcion(nivel, "grupo", donde, GRUPOS)
        if nivel.get("riesgo") is not None:
            opcion(nivel, "riesgo", donde, RIESGOS)
        if nivel.get("uso_h") is not None:
            opcion(nivel, "uso_h", donde, ("pensiones_asilos", "hoteles", "apartamentos"))
        for clave in ("recorrido_max_m", "recorrido_habitacion_m"):
            numero(nivel, clave, donde, minimo=0, maximo=5000, estricto=True)
        numero(nivel, "personas_de_otros_niveles", donde, minimo=0, entero=True)
    return dict(limpio, residencial=any(n["grupo"] == "H" for n in niveles),
                riesgos={limpio["riesgo"]} | {n["riesgo"] for n in niveles if n.get("riesgo")}), niveles


def _ocupacion(entrada, niveles, limites):
    """Carga por nivel, detalle por recinto y filas de lo que no se pudo contar."""
    cargas = {n["nombre"]: 0 for n in niveles}
    detalle, pendientes, vistos = [], [], set()
    for indice, recinto in enumerate(lista(entrada, "recintos", True), 1):
        nivel = _nivel_conocido(recinto, "Recinto %d" % indice, cargas)
        personas, cuenta, falta = ocupantes_recinto(recinto, limites)
        clave = (nivel, recinto["nombre"].strip())
        if clave in vistos:
            raise ErrorEntrada("Recinto '%s' repetido en el nivel '%s'." % (clave[1], nivel))
        vistos.add(clave)
        if falta:
            pendientes.append(fila("Carga de ocupantes", "%s / %s" % clave, INCOMPLETO,
                                   limites["usos_sin_factor"], motivo=falta))
            continue
        cargas = dict(cargas, **{nivel: cargas[nivel] + personas})
        detalle.append({"nivel": nivel, "recinto": clave[1], "uso": recinto.get("uso"),
                        "cuenta": cuenta, "personas": personas})
    return cargas, detalle, pendientes


def verificar(entrada):
    documento = cargar_limites("evacuacion")
    limites = documento["limites"]
    edificio, niveles = _validar(entrada)
    cargas, detalle, chequeos = _ocupacion(entrada, niveles, limites)
    total = sum(cargas.values())
    salidas = _salidas_por_nivel(lista(entrada, "salidas"), cargas)
    for nivel in niveles:
        clave = nivel["nombre"]
        propias, recibidas = cargas[clave], int(nivel.get("personas_de_otros_niveles") or 0)
        if not propias + recibidas:
            chequeos.append(fila("Carga de ocupantes", clave, INCOMPLETO, limites["factor_ocupantes"],
                                 motivo="El nivel no tiene ocupantes contados."))
        if not salidas[clave]:
            chequeos.append(fila("Numero de salidas", clave, NO_CUMPLE, limites["numero_salidas"],
                                 motivo="El nivel no tiene salidas declaradas."))
            continue
        chequeos += _chequeo_numero(nivel, propias, total, salidas[clave], edificio, limites)
        chequeos.append(_chequeo_capacidad(nivel, propias, recibidas, salidas[clave],
                                           edificio, limites))
        chequeos += _chequeo_anchos(nivel, salidas[clave], total, limites)
        chequeos += _chequeo_recorrido(nivel, edificio, limites)
    return salida(entrada, documento, chequeos, NO_COMPRUEBA,
                  ocupantes={"por_nivel": cargas, "edificio": total, "por_recinto": detalle,
                             "redondeo": "hacia arriba en cada recinto"})


if __name__ == "__main__":
    sys.exit(ejecutar(sys.argv[1:], verificar, __doc__, "test_evacuacion",
                      ("niveles", "recintos", "salidas"), NUMERICAS))
