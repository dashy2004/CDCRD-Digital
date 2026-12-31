# -*- coding: utf-8 -*-
"""Aguas residuales: caudal de punta, colector, carcamo con bombeo y pozos filtrantes.

Base: CDCRD Volumen II, Titulos 4, 6 y 7 (limites/residuales.json).
Manning, Hazen-Williams y la potencia son calculo hidraulico: no salen de un articulo. El Volumen
II no da unidades de aparato para el desague; la curva de Hunter viene del IPC y se declara.

Entrada JSON (toda seccion es opcional; aparatos, tramos y pozos admiten --csv TABLA=archivo.csv):
  curva:     "fluxometro" | "tanque"
  aparatos:  [{"nombre", "salida", "unidades" (por aparato), "cantidad"}]
  tramos:    [{"nombre", "salidas": [..] (en CSV, "S1 + S2") | "caudal_l_s", "diametro_mm" (interior), "pendiente_pct",
               "n", "sistema"?: "edificio" | "alcantarillado", "material"?, "longitud_m"?}]
  caudal_diario_m3: agua que llega al dia a los pozos
  bombeo:    {"agua": "cruda" | "tratada", "fraccion_caudal"?, "area_planta_m2", "cota_parada_m",
              "cota_arranque_m", "cota_alarma_m"?, "cota_llegada_m"?, "cota_descarga_m", "bombas",
              "caudal_bomba_l_s", "caudal_max_entrada_l_s"? | "tramo_de_llegada"?, "eficiencia",
              "motor_kw"?, "succion_mm"?, "impulsion": {"diametro_mm", "longitud_m",
              "c_hazen_williams", "k_menores"}}
  absorcion: {"tasa_min_por_pulgada", "tasa_medida"?: bool, "metodo": "tabla_34" | "tabla_29",
              "unidades_equivalentes"? (suma de U x FC), "solucion_justificada"?: bool}
  pozos:     [{"nombre", "grupo", "cantidad", "diametro_interior_m", "profundidad_util_m",
               "separacion_m"? (entre excavaciones), "suelo_bajo_fondo_m"?}]

Uso: python verificacion_residuales.py entrada.json [--texto] [-o salida]
                                       [--csv aparatos=aparatos.csv] | --test
"""

import math
import sys

from comun_edificio import (AVISO, CUMPLE, INCOMPLETO, NO_CUMPLE, ErrorEntrada, booleano,
                            cargar_limites, comparar, ejecutar, fila, lista, nombre, nombres_unicos,
                            numero, objeto, opcion, salida)
from verificacion_pluvial import tirante, tubo_lleno

GPM_A_L_S = 0.0630902
GAL_PIE2_A_L_M2 = 3.785411784 / 0.09290304
PESO_AGUA = 9.80665  # kN/m3
GRAVEDAD = 9.80665
LITROS_POR_M3 = 1000
PARED_Y_ANULAR = 0.60  # m; Tabla 31: 0.30 de pared y 0.30 de espacio anular
HOLGURA_MM = 0.5
HOLGURA_ALARMA = 0.05  # m; lectura propia de «aproximadamente a 0.05 m»
DIFERENCIA_SISTEMAS = 0.05  # lectura propia de «igual tamano»; por debajo solo avisa
MINIMO_FISICO = 0.01  # m, m2 o L/s: por debajo el dato es una errata
ARRASTRE_MINIMO = 1.0  # Pa; criterio habitual de tension tractiva, no es del Codigo
LIMPIEZA_IMPULSION = 0.60  # m/s; criterio habitual, no es del Codigo
SISTEMAS_DUALES = 2
CURVAS = ("fluxometro", "tanque")
CLAVES_TRAMO = ("nombre", "salidas", "caudal_l_s", "diametro_mm", "pendiente_pct", "n", "sistema",
                "material", "longitud_m")
CLAVES_BOMBEO = ("agua", "fraccion_caudal", "area_planta_m2", "cota_parada_m", "cota_arranque_m",
                 "cota_alarma_m", "cota_llegada_m", "cota_descarga_m", "bombas", "caudal_bomba_l_s",
                 "caudal_max_entrada_l_s", "tramo_de_llegada", "eficiencia", "motor_kw", "succion_mm",
                 "impulsion")
CLAVES_ABSORCION = ("tasa_min_por_pulgada", "tasa_medida", "metodo", "unidades_equivalentes",
                    "solucion_justificada")
CLAVES_POZO = ("nombre", "grupo", "cantidad", "diametro_interior_m", "profundidad_util_m",
               "separacion_m", "suelo_bajo_fondo_m")
NUMERICAS = ("unidades", "cantidad", "caudal_l_s", "diametro_mm", "pendiente_pct", "n", "longitud_m",
             "diametro_interior_m", "profundidad_util_m", "separacion_m", "suelo_bajo_fondo_m")
NO_COMPRUEBA = (
    "las unidades que se asignan a cada aparato (el Volumen II no las da para el desague)",
    "ventilacion, sifones, trampa de grasa ni camara septica",
    "la calidad del agua tratada, el permiso ambiental ni la vulnerabilidad del acuifero",
    "distancias de los pozos a linderos, edificios, cisternas y pozos de agua",
    "el tubo de distribucion a presion (6.9.5, 6.9.6 y dosis de 10 veces su volumen, 6.9.12)",
    "el medio que alterna los dos sistemas de pozos (6.7.2) y la energia propia de la alarma (6.9.11)",
    "golpe de ariete, curva de la bomba, NPSH y energia de emergencia (7.4.6.5)",
    "soleras, recubrimiento y cruces con otras redes",
)


# ---------------------------------------------------------------- caudal de punta

def caudal_de_punta(unidades, curva):
    """L/s para una suma de unidades. Interpola; por debajo del primer punto usa el primero."""
    puntos = cargar_limites("residuales")["curva_hunter"][curva]
    if unidades > puntos[-1][0]:
        raise ErrorEntrada("%g unidades pasan de la curva (%d)." % (unidades, puntos[-1][0]))
    if unidades <= puntos[0][0]:
        return puntos[0][1] * GPM_A_L_S if unidades else 0.0
    for (u1, q1), (u2, q2) in zip(puntos, puntos[1:]):
        if unidades <= u2:
            return (q1 + (q2 - q1) * (unidades - u1) / (u2 - u1)) * GPM_A_L_S
    raise AssertionError("curva sin tramo")  # inalcanzable: la curva es creciente


def _unidades_por_salida(entrada):
    suma = {}
    for indice, dato in enumerate(lista(entrada, "aparatos"), 1):
        donde = "Aparato %d" % indice
        objeto(dato, donde, ("nombre", "salida", "unidades", "cantidad"))
        nombre(dato, donde)
        clave = nombre(dato, donde, "salida")
        unidades = (numero(dato, "unidades", donde, 0, 1000, True, obligatorio=True)
                    * numero(dato, "cantidad", donde, 1, 1e5, entero=True, obligatorio=True))
        suma = dict(suma, **{clave: suma.get(clave, 0) + unidades})
    return suma


def _caudal_tramo(dato, donde, por_salida, curva):
    """Devuelve (caudal en L/s, unidades o None)."""
    directo, nombres = numero(dato, "caudal_l_s", donde, 0, 1e6), dato.get("salidas")
    if (directo is None) == (nombres is None):
        raise ErrorEntrada("%s: indique 'caudal_l_s' o 'salidas', uno de los dos." % donde)
    if directo is not None:
        return directo, None
    if isinstance(nombres, str):  # de un CSV: "S1 + S2"
        nombres = nombres.split("+")
    if not isinstance(nombres, list) or not nombres or not all(isinstance(s, str) and s.strip() for s in nombres):
        raise ErrorEntrada("%s: 'salidas' debe ser una lista de nombres." % donde)
    limpios = [s.strip() for s in nombres]
    if len(set(limpios)) != len(limpios):
        raise ErrorEntrada("%s: hay salidas repetidas." % donde)
    ausentes = sorted(set(limpios) - set(por_salida))
    if ausentes:
        raise ErrorEntrada("%s: salidas sin aparatos: %s." % (donde, ", ".join(ausentes)))
    if curva is None:
        raise ErrorEntrada("%s: falta 'curva' (fluxometro o tanque) para pasar de unidades a caudal." % donde)
    unidades = sum(por_salida[s] for s in limpios)
    return caudal_de_punta(unidades, curva), unidades


# ---------------------------------------------------------------- colector

def _hidraulica(caudal, diametro_m, pendiente, n):
    lleno, velocidad_llena = tubo_lleno(diametro_m, pendiente, n)
    datos = {"caudal_l_s": round(caudal, 3), "capacidad_l_s": round(lleno * LITROS_POR_M3, 3),
             "velocidad_llena_m_s": velocidad_llena, "tirante_relativo": None, "velocidad_m_s": None,
             "arrastre_pa": None}
    if not caudal or caudal > lleno * LITROS_POR_M3 * (1 + 1e-9):
        return datos
    relativo, velocidad = tirante(caudal / LITROS_POR_M3, diametro_m, pendiente, n)
    radio = (velocidad * n / math.sqrt(pendiente)) ** 1.5
    return dict(datos, tirante_relativo=round(relativo, 3), velocidad_m_s=velocidad,
                arrastre_pa=round(PESO_AGUA * 1000 * radio * pendiente, 3))


def _velocidad_edificio(elemento, pendiente_pct, datos, limites):
    """4.2.1.1 j: 2 %, o la pendiente que garantice 0.60 m/s."""
    clave, limite = "Pendiente o velocidad minima", limites["pendiente_edificio"]
    if pendiente_pct >= limite["valor"] - 1e-9:
        return comparar(clave, elemento, limite["valor"], pendiente_pct, limite, "% (exigida / hay)")
    if datos["velocidad_m_s"] is None:
        return fila(clave, elemento, INCOMPLETO, limite, unidad="m/s",
                    motivo="Menos de 2 % y sin velocidad que comparar: tramo sin caudal o a presion.")
    return comparar(clave, elemento, limites["velocidad_edificio"]["valor"], datos["velocidad_m_s"],
                    limites["velocidad_edificio"], "m/s (exigida / hay)",
                    "Menos de 2 %: se admite si garantiza 0.60 m/s. Aqui se mide con el caudal de punta; "
                    "con menos caudal va mas lento.")


def _distancia(elemento, longitud, diametro, de_edificio, limites):
    clave = "Distancia entre cajas o registros"
    if de_edificio:
        return comparar(clave, elemento, longitud, limites["distancia_cajas"]["valor"],
                        limites["distancia_cajas"], "m")
    limite = limites["distancia_registros"]
    maxima = next((m for desde, hasta, m in limite["valor"]
                   if desde - HOLGURA_MM <= diametro <= hasta + HOLGURA_MM), None)
    if maxima is None:
        return fila(clave, elemento, INCOMPLETO, limite, longitud, unidad="m",
                    motivo="La Tabla 49 no trae el diametro de %g mm." % diametro)
    return comparar(clave, elemento, longitud, maxima, limite, "m")


def _chequeo_tramo(dato, por_salida, curva, limites):
    donde, elemento = "Tramo '%s'" % dato["nombre"], dato["nombre"].strip()
    objeto(dato, donde, CLAVES_TRAMO)
    diametro = numero(dato, "diametro_mm", donde, 10, 5000, obligatorio=True)
    pendiente = numero(dato, "pendiente_pct", donde, 0, 100, True, obligatorio=True)
    n = numero(dato, "n", donde, 0.005, 0.1, obligatorio=True)
    longitud = numero(dato, "longitud_m", donde, 0, 1e5, True)
    de_edificio = opcion(dato, "sistema", donde, ("edificio", "alcantarillado"), "edificio") == "edificio"
    caudal, unidades = _caudal_tramo(dato, donde, por_salida, curva)
    datos = _hidraulica(caudal, diametro / 1000, pendiente / 100, n)
    minimo = limites["diametro_colector_edificio" if de_edificio else "diametro_alcantarillado"]
    filas = [fila("Diametro minimo", elemento,
                  CUMPLE if diametro + HOLGURA_MM >= minimo["valor"] else NO_CUMPLE, minimo,
                  minimo["valor"], diametro, "mm (exigido / hay)"),
             comparar("Capacidad a tubo lleno (Manning)", elemento, caudal, datos["capacidad_l_s"],
                      None, "L/s")]
    if de_edificio:
        filas.append(_velocidad_edificio(elemento, pendiente, datos, limites))
    else:
        filas.append(comparar("Velocidad minima a tubo lleno", elemento, limites["velocidad_alcantarillado"]["valor"],
                              datos["velocidad_llena_m_s"], limites["velocidad_alcantarillado"], "m/s (exigida / hay)"))
    if dato.get("material") is not None:
        maximas = limites["velocidad_maxima"]
        tope = maximas["valor"][opcion(dato, "material", donde, tuple(maximas["valor"]))]
        filas.append(comparar("Velocidad maxima", elemento,
                              max(datos["velocidad_llena_m_s"], datos["velocidad_m_s"] or 0), tope, maximas, "m/s"))
    if datos["arrastre_pa"] is not None and datos["arrastre_pa"] < ARRASTRE_MINIMO:
        filas.append(fila("Arrastre", elemento, AVISO, motivo="Tension de %.2f Pa con el caudal de punta; el criterio "
                          "habitual pide %g." % (datos["arrastre_pa"], ARRASTRE_MINIMO)))
    if longitud is not None:
        filas.append(_distancia(elemento, longitud, diametro, de_edificio, limites))
    resumen = dict(datos, nombre=elemento, unidades=unidades,
                   velocidad_llena_m_s=round(datos["velocidad_llena_m_s"], 3),
                   velocidad_m_s=None if datos["velocidad_m_s"] is None else round(datos["velocidad_m_s"], 3))
    return resumen, filas, caudal


def _colector(entrada, limites):
    crudos = lista(entrada, "tramos")
    nombres_unicos(crudos, "Tramo")
    curva = None if entrada.get("curva") is None else opcion(entrada, "curva", "Entrada", CURVAS)
    por_salida = _unidades_por_salida(entrada)
    ternas = [_chequeo_tramo(dato, por_salida, curva, limites) for dato in crudos]
    return ([resumen for resumen, _, _ in ternas], [f for _, filas, _ in ternas for f in filas],
            {resumen["nombre"]: caudal for resumen, _, caudal in ternas})


# ---------------------------------------------------------------- bombeo

def _impulsion(dato, caudal_l_s):
    donde = "bombeo.impulsion"
    objeto(dato, donde, ("diametro_mm", "longitud_m", "c_hazen_williams", "k_menores"))
    diametro = numero(dato, "diametro_mm", donde, 10, 3000, obligatorio=True) / 1000
    longitud = numero(dato, "longitud_m", donde, 0, 1e5, True, obligatorio=True)
    c = numero(dato, "c_hazen_williams", donde, 60, 160, obligatorio=True)
    k = numero(dato, "k_menores", donde, 0, 1000, obligatorio=True)
    caudal = caudal_l_s / LITROS_POR_M3
    velocidad = caudal / (math.pi * diametro ** 2 / 4)
    return {"velocidad_m_s": velocidad,
            "friccion_m": 10.67 * longitud * caudal ** 1.852 / (c ** 1.852 * diametro ** 4.87),
            "menores_m": k * velocidad ** 2 / (2 * GRAVEDAD)}


def _cotas(dato):
    donde = "bombeo"
    parada, arranque, descarga = (numero(dato, clave, donde, -500, 5000, obligatorio=True) for clave in
                                  ("cota_parada_m", "cota_arranque_m", "cota_descarga_m"))
    if arranque - parada < MINIMO_FISICO or descarga <= parada:
        raise ErrorEntrada("bombeo: el arranque y la descarga deben quedar por encima de la parada.")
    return parada, arranque, descarga


def _caudal_entrada(dato, caudales):
    directo, clave = numero(dato, "caudal_max_entrada_l_s", "bombeo", 0, 1e6, True), dato.get("tramo_de_llegada")
    if clave is None:
        return directo
    if directo is not None or not isinstance(clave, str) or clave not in caudales:
        raise ErrorEntrada("bombeo: 'tramo_de_llegada' debe existir (llego %r) y no combinarse con "
                           "'caudal_max_entrada_l_s'." % (clave,))
    return caudales[clave]


def _chequeo_capacidad(dato, caudal_bomba, caudales, limites):
    """7.4.6.4: con tres equipos o mas, dos cubren el maximo; con dos, cada uno."""
    limite = limites["equipos_bombeo"]
    bombas = numero(dato, "bombas", "bombeo", 1, 100, entero=True, obligatorio=True)
    entra = _caudal_entrada(dato, caudales)
    filas = [fila("Numero de bombas", "Carcamo", AVISO, limite, limite["valor"], bombas, "bombas (exigidas / hay)",
                  "Dos bombas solo valen en estaciones pequenas; en las demas, tres. El Codigo no dice cuales lo son.")
             if bombas == limite["valor"] else
             comparar("Numero de bombas", "Carcamo", limite["valor"], bombas, limite, "bombas (exigidas / hay)")]
    capacidad = caudal_bomba * (2 if bombas > 2 else 1)
    if entra is None:
        return filas + [fila("Capacidad de bombeo", "Carcamo", INCOMPLETO, limite, None, capacidad, "L/s",
                             "Falta 'caudal_max_entrada_l_s' o 'tramo_de_llegada'.")]
    return filas + [comparar("Capacidad de bombeo", "Carcamo", entra, capacidad, limite, "L/s")]


def _chequeo_alarma(dato, arranque, limites):
    limite, clave = limites["alarma"], "Nivel de alarma"
    alarma, llegada = (numero(dato, c, "bombeo", -500, 5000) for c in ("cota_alarma_m", "cota_llegada_m"))
    if alarma is None or llegada is None:
        return fila(clave, "Carcamo", INCOMPLETO, limite, motivo="Faltan 'cota_alarma_m' y 'cota_llegada_m'.")
    estado = CUMPLE if abs(alarma - arranque - limite["valor"]) <= HOLGURA_ALARMA + 1e-9 else AVISO
    return fila(clave, "Carcamo", estado if arranque < alarma < llegada else NO_CUMPLE, limite,
                motivo="A %.2f m del arranque (el Codigo dice unos %.2f) y a %.2f m por debajo de la entrada."
                       % (alarma - arranque, limite["valor"], llegada - alarma))


def _chequeo_volumen(agua, volumen, diario, limites):
    if agua == "tratada":
        return comparar("Dosis por dia", "Carcamo", round(diario / volumen, 6), limites["dosis_por_dia"]["valor"],
                        limites["dosis_por_dia"], "dosis/dia")
    return comparar("Detencion en el carcamo", "Carcamo", round(volumen / diario * 24 * 60, 6),
                    limites["detencion_maxima"]["valor"], limites["detencion_maxima"], "min",
                    "Tiempo en llenar el volumen util con el caudal medio; no cuenta el agua bajo la parada.")


def _bombeo(entrada, caudales, diario, limites):
    dato = entrada.get("bombeo")
    if dato is None:
        return None, []
    objeto(dato, "bombeo", CLAVES_BOMBEO, ("impulsion",))
    agua = opcion(dato, "agua", "bombeo", ("cruda", "tratada"))
    fraccion = numero(dato, "fraccion_caudal", "bombeo", 0, 1, True)
    propio = _diario(diario) * (1 if fraccion is None else fraccion)
    parada, arranque, descarga = _cotas(dato)
    volumen = numero(dato, "area_planta_m2", "bombeo", MINIMO_FISICO, 1e5, obligatorio=True) * (arranque - parada)
    caudal = numero(dato, "caudal_bomba_l_s", "bombeo", MINIMO_FISICO, 1e5, obligatorio=True)
    eficiencia = numero(dato, "eficiencia", "bombeo", MINIMO_FISICO, 1, obligatorio=True)
    linea = _impulsion(dato["impulsion"], caudal)
    altura = descarga - parada + linea["friccion_m"] + linea["menores_m"]
    potencia = PESO_AGUA * caudal / LITROS_POR_M3 * altura / eficiencia
    filas = _chequeo_capacidad(dato, caudal, caudales, limites)
    filas += [_chequeo_volumen(agua, volumen, propio, limites), _chequeo_alarma(dato, arranque, limites)]
    filas += _chequeo_linea(dato, agua, linea["velocidad_m_s"], potencia, limites)
    resumen = {"caudal_diario_m3": propio, "volumen_util_m3": volumen, "dosis_por_dia": propio / volumen,
               "minutos_por_dosis": volumen * LITROS_POR_M3 / caudal / 60, "estatica_m": descarga - parada, **linea,
               "altura_total_m": altura, "potencia_eje_kw": potencia,
               "arranques_max_h": 3600 * caudal / LITROS_POR_M3 / (4 * volumen)}
    return {clave: round(valor, 3) for clave, valor in resumen.items()}, filas


def _chequeo_linea(dato, agua, velocidad, potencia, limites):
    filas = []
    if agua == "tratada":  # 6.9.7 habla del efluente de los sistemas de distribucion
        filas.append(comparar("Velocidad en la impulsion", "Impulsion", velocidad,
                              limites["velocidad_impulsion"]["valor"], limites["velocidad_impulsion"], "m/s"))
    if velocidad < LIMPIEZA_IMPULSION:
        filas.append(fila("Velocidad de limpieza", "Impulsion", AVISO,
                          motivo="%.2f m/s; el criterio habitual pide %.2f." % (velocidad, LIMPIEZA_IMPULSION)))
    succion, motor = numero(dato, "succion_mm", "bombeo", 0, 3000, True), numero(dato, "motor_kw", "bombeo", 0, 1e5, True)
    if succion is not None:
        filas.append(comparar("Tubo de succion", "Bombas", limites["succion_minima"]["valor"], succion,
                              limites["succion_minima"], "mm (exigido / hay)"))
    if motor is not None:
        filas.append(comparar("Potencia del motor", "Bombas", potencia, motor, None, "kW"))
    return filas


# ---------------------------------------------------------------- pozos

def _diario(valor):
    if valor is None:
        raise ErrorEntrada("Entrada: falta 'caudal_diario_m3'.")
    return valor


def area_de_pozo(diametro_interior, profundidad):
    """(area util, area geometrica, origen). Usa la casilla de la Tabla 31 si existe; si no, pi D h.

    Fuera de las casillas, pi D h queda entre la mayor casilla de un pozo menor y la menor de uno
    mayor: asi un pozo mas pequeno nunca da mas area que uno mas grande.
    """
    tabla = cargar_limites("residuales")["limites"]["area_filtrante"]["valor"]
    exterior = diametro_interior + PARED_Y_ANULAR
    geometrica = round(math.pi * exterior * profundidad, 3)
    casillas = [(float(d), h, area) for d, fila_ in tabla["filas"].items()
                for h, area in zip(tabla["profundidades"], fila_)]
    exacta = next((a for d, h, a in casillas if abs(d - exterior) < 1e-6 and abs(h - profundidad) < 1e-6), None)
    if exacta is not None:
        return exacta, geometrica, "Tabla 31"
    menores = [a for d, h, a in casillas if d <= exterior + 1e-6 and h <= profundidad + 1e-6]
    mayores = [a for d, h, a in casillas if d >= exterior - 1e-6 and h >= profundidad - 1e-6]
    util = max(menores + [min(mayores + [geometrica])])
    return util, geometrica, "pi D h" if util == geometrica else "casilla vecina de la Tabla 31"


def _pozo(dato, indice, limites):
    donde = "Pozo %d" % indice
    objeto(dato, donde, CLAVES_POZO)
    elemento, grupo = nombre(dato, donde), nombre(dato, donde, "grupo")
    cantidad = numero(dato, "cantidad", donde, 1, 1e5, entero=True, obligatorio=True)
    interior = numero(dato, "diametro_interior_m", donde, 0, 20, True, obligatorio=True)
    util, geometrica, origen = area_de_pozo(interior, numero(dato, "profundidad_util_m", donde, 0, 100, True,
                                                             obligatorio=True))
    filas = [comparar("Diametro interior del pozo", elemento, limites["diametro_filtrante"]["valor"], interior,
                      limites["diametro_filtrante"], "m (exigido / hay)")]
    pares = [("Suelo bajo el fondo", "suelo_bajo_fondo_m", "suelo_bajo_fondo")]
    if cantidad > 1:
        pares.append(("Separacion entre pozos", "separacion_m", "separacion_filtrantes"))
    for clave, campo, cual in pares:
        valor = numero(dato, campo, donde, 0, 1000)
        filas.append(fila(clave, elemento, INCOMPLETO, limites[cual], motivo="Falta '%s'." % campo) if valor is None
                     else comparar(clave, elemento, limites[cual]["valor"], valor, limites[cual], "m (exigido / hay)"))
    return {"nombre": elemento, "grupo": grupo, "cantidad": cantidad, "area_por_pozo_m2": util, "origen": origen,
            "area_m2": util * cantidad, "area_geometrica_m2": geometrica * cantidad}, filas


def _escalon(limite, tasa):
    """Primera fila cuyo tope supera la tasa; la ultima incluye su tope."""
    return next((f for f in limite["valor"] if tasa < f[0]), limite["valor"][-1])


def _area_requerida(dato, diario, tasa, limites):
    """(area de un sistema simple, limite citado, filas de aviso)."""
    if opcion(dato, "metodo", "absorcion", ("tabla_34", "tabla_29")) == "tabla_29":
        unidades = numero(dato, "unidades_equivalentes", "absorcion", 0, 1e6, True, obligatorio=True)
        return unidades * _escalon(limites["area_por_unidad"], tasa)[1], limites["area_por_unidad"], []
    if dato.get("unidades_equivalentes") is not None:
        raise ErrorEntrada("absorcion: 'unidades_equivalentes' solo se usa con el metodo 'tabla_29'.")
    _, galones, impresa = _escalon(limites["carga"], tasa)
    carga = galones * GAL_PIE2_A_L_M2
    aviso = fila("Carga de la Tabla 34", "Terreno", AVISO, limites["carga"], motivo=(
        "Las dos columnas de la tabla no concuerdan: %g gal/pie2 dia son %.1f L/m2 dia y la metrica imprime %g. "
        "Se usa la de galones. Si %g fueran m3/m2 dia harian falta %.1f m2 en un sistema simple."
        % (galones, carga, impresa, impresa, diario / impresa)))
    return diario * LITROS_POR_M3 / carga, limites["carga"], [aviso]


def _chequeo_supuestos(dato, diario, tasa, limites):
    medida, justificada = (booleano(dato, c, "absorcion") for c in ("tasa_medida", "solucion_justificada"))
    prueba, aplicacion = limites["pruebas_infiltracion"], limites["aplicacion_sin_justificar"]
    filas = [fila("Prueba de infiltracion", "Terreno", CUMPLE if medida else INCOMPLETO, prueba,
                  motivo=None if medida else "La tasa de %g min no se declaro como medida: es un supuesto." % tasa),
             fila("Tasa de infiltracion", "Terreno", CUMPLE if tasa < limites["tasa_filtrantes"]["valor"] else NO_CUMPLE,
                  limites["tasa_filtrantes"], tasa, limites["tasa_filtrantes"]["valor"], "min por 2.5 cm")]
    if diario > aplicacion["valor"]:
        filas.append(fila("Aplicacion diaria", "Pozos", CUMPLE if justificada else INCOMPLETO, aplicacion, diario,
                          aplicacion["valor"], "m3/dia", "Por encima de este volumen el Codigo pide una solucion "
                          "justificada tecnicamente%s." % (", y se declara" if justificada else "")))
    return filas


def _chequeo_areas(grupos, diario, simple, limite, limites):
    umbral, dual = limites["caudal_un_sistema"], limites["fraccion_sistema_dual"]
    hacen_falta = SISTEMAS_DUALES if diario > umbral["valor"] else 1
    filas = [comparar("Numero de sistemas", "Pozos", hacen_falta, len(grupos), umbral, "sistemas (exigidos / hay)")]
    exigida = simple * (dual["valor"] if len(grupos) == SISTEMAS_DUALES else 1)
    for clave, areas in grupos.items():
        filas.append(comparar("Area de absorcion", clave, exigida, areas["area_m2"], limite, "m2",
                              "75 % del area de un sistema simple (6.7.2, p. 121); supone que los dos se alternan."
                              if len(grupos) == SISTEMAS_DUALES else None))
        if areas["area_geometrica_m2"] < exigida <= areas["area_m2"]:
            filas.append(fila("Margen del area", clave, AVISO, limites["area_filtrante"], exigida,
                              areas["area_geometrica_m2"], "m2",
                              "Solo alcanza por el redondeo de la Tabla 31: con pi D h faltarian %.1f m2."
                              % (exigida - areas["area_geometrica_m2"])))
    return exigida, filas + _chequeo_igualdad(grupos, umbral)


def _chequeo_igualdad(grupos, limite):
    """6.7.2 y 6.9.4: dos sistemas de igual tamano."""
    if len(grupos) != SISTEMAS_DUALES:
        return []
    menor, mayor = sorted(areas["area_m2"] for areas in grupos.values())
    diferencia = (mayor - menor) / mayor
    estado = CUMPLE if diferencia < 1e-6 else AVISO if diferencia <= DIFERENCIA_SISTEMAS else NO_CUMPLE
    return [fila("Igualdad de los dos sistemas", "Pozos", estado, limite, menor, mayor, "m2 (menor / mayor)",
                 None if estado == CUMPLE else "El Codigo pide dos sistemas de igual tamano; difieren %.1f %%. "
                 "Hasta %g %% solo se avisa: es un criterio de esta herramienta."
                 % (diferencia * 100, DIFERENCIA_SISTEMAS * 100))]


def _absorcion(entrada, diario, limites):
    dato, crudos = entrada.get("absorcion"), lista(entrada, "pozos")
    if dato is None:
        if crudos:
            raise ErrorEntrada("Hay 'pozos' pero falta 'absorcion'.")
        return None, []
    objeto(dato, "absorcion", CLAVES_ABSORCION)
    if not crudos:
        raise ErrorEntrada("Hay 'absorcion' pero falta la lista 'pozos'.")
    nombres_unicos(crudos, "Pozo")
    diario = _diario(diario)
    tasa = numero(dato, "tasa_min_por_pulgada", "absorcion", 0, 1e5, True, obligatorio=True)
    pares = [_pozo(p, i, limites) for i, p in enumerate(crudos, 1)]
    pozos, filas = [p for p, _ in pares], [f for _, fs in pares for f in fs]
    grupos = {}
    for pozo in pozos:
        previo = grupos.get(pozo["grupo"], {"area_m2": 0, "area_geometrica_m2": 0})
        grupos = dict(grupos, **{pozo["grupo"]: {c: previo[c] + pozo[c] for c in previo}})
    if len(grupos) > SISTEMAS_DUALES:
        raise ErrorEntrada("pozos: hay %d grupos y el Codigo solo regula uno o dos sistemas (6.7.2)." % len(grupos))
    filas = _chequeo_supuestos(dato, diario, tasa, limites) + filas
    simple, limite, avisos = _area_requerida(dato, diario, tasa, limites)
    if tasa >= limites["tasa_filtrantes"]["valor"]:
        return {"pozos": pozos, "area_simple_m2": None, "area_exigida_m2": None}, filas
    exigida, areas = _chequeo_areas(grupos, diario, simple, limite, limites)
    return {"pozos": pozos, "area_simple_m2": round(simple, 3), "area_exigida_m2": round(exigida, 3),
            "carga_l_m2_dia": round(diario * LITROS_POR_M3 / simple, 3)}, filas + avisos + areas


def verificar(entrada):
    documento = cargar_limites("residuales")
    limites = documento["limites"]
    objeto(entrada, "Entrada", ("id", "curva", "aparatos", "tramos", "caudal_diario_m3", "bombeo", "absorcion", "pozos"))
    diario = numero(entrada, "caudal_diario_m3", "Entrada", 0, 1e6, True)
    tramos, chequeos, caudales = _colector(entrada, limites)
    bombeo, filas_bombeo = _bombeo(entrada, caudales, diario, limites)
    absorcion, filas_pozos = _absorcion(entrada, diario, limites)
    chequeos = chequeos + filas_bombeo + filas_pozos
    if not chequeos:
        raise ErrorEntrada("La entrada no trae nada que revisar.")
    return salida(entrada, documento, chequeos, NO_COMPRUEBA, tramos=tramos, bombeo=bombeo, absorcion=absorcion,
                  curva_de_caudal=documento["curva_hunter"]["fuente"])


if __name__ == "__main__":
    sys.exit(ejecutar(sys.argv[1:], verificar, __doc__, "test_residuales", ("aparatos", "tramos", "pozos"), NUMERICAS))
