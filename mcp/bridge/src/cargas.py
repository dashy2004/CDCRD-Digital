# Perfiles de carga viva vehicular, DECLARADOS y explicitos (buzon 1759).
# Nunca se escoge el perfil por el usuario: el llamador debe nombrarlo y cada
# resultado devuelve el perfil usado.
# Unidades: kN, m.
#
# [H] MOPC-U2: Reglamento para el Diseno de Puentes, Unidad II, Art. 66-68 y 74,
#     segun la lectura de la laptop (buzon 1759). Portada: aprobado por CONARTIA;
#     decreto que lo oficialice NO encontrado. Vigencia y factor 1.6 sin confirmar
#     con la DGRS del MOPC.
# [H] AASHTO: valores HL-93 de AASHTO LRFD (camion 35/145/145, tandem 2x110 a
#     1.20 m, carril 9.3 kN/m, IM 33 % para camion/tandem, 0 % carril).
# [H] Unidad II leida en el PDF oficial (docs/puentes/NORMATIVA-PUENTES.md de la rama
#     puentes/verificacion-hl93): ejes, separaciones, ruedas a 1.8 m y carril de 3.0 m
#     de ancho, Art. 68 (p. 46-48); IM 33 %, Art. 74, Tabla 8 (p. 52); presencia
#     multiple, Art. 66-67, Tabla 6 (p. 46). Cotejar con el PDF antes de disenar.
# [H] Regla del 90 % de dos camiones mas el 90 % del carril, para el momento negativo sobre pilas y la reaccion
#     de pilas interiores: U2 Art. 69 (p. 49), 15 m minimo entre camiones y ejes traseros a 4.30 m. En AASHTO,
#     lo mismo en el vehiculo HL-93S de la biblioteca de CSiBridge 27 (0.9, 50 pies y 14 pies).
# [H] Anchos de AASHTO: 6 y 10 pies en la biblioteca de vehiculos de CSiBridge 27 (HL-93).

PERFILES = {
    "MOPC-U2": {
        "camion_kN": [56.0, 232.0, 232.0],
        "camion_sep_m": [4.3, (4.3, 9.0)],   # 2.o espaciamiento variable 4.3-9.0 m
        "tandem_kN": [176.0, 176.0],
        "tandem_sep_m": 1.20,
        "carril_kN_m": 15.0,
        "ancho_eje_m": 1.8,
        "ancho_carril_m": 3.0,
        "IM": 0.33,
        "presencia_multiple": {1: 1.20, 2: 1.00, 3: 0.85, 4: 0.65},
        "dos_camiones": {"factor": 0.90, "separacion_min_m": 15.0},
        "fuente": "MOPC Reglamento Puentes Unidad II: Art. 68 (ejes, carril), Art. 74 Tabla 8 (IM), "
                  "Art. 66-67 Tabla 6 (presencia multiple)",
    },
    "AASHTO": {
        "camion_kN": [35.0, 145.0, 145.0],
        "camion_sep_m": [4.3, (4.3, 9.0)],
        "tandem_kN": [110.0, 110.0],
        "tandem_sep_m": 1.20,
        "carril_kN_m": 9.3,
        "ancho_eje_m": 1.8,
        "ancho_carril_m": 3.0,
        "IM": 0.33,
        "presencia_multiple": {1: 1.20, 2: 1.00, 3: 0.85, 4: 0.65},
        "dos_camiones": {"factor": 0.90, "separacion_min_m": 15.0},
        "fuente": "AASHTO LRFD HL-93 (3.6.1.2, 3.6.1.1.2, 3.6.2.1)",
    },
}

# Va en la respuesta de toda herramienta que aplique el perfil.
AVISOS = {
    "MOPC-U2": "PENDIENTE: vigencia del reglamento y factor 1.6 respecto de AASHTO sin confirmar con la DGRS del MOPC.",
}
# Los dos reglamentos lo piden aparte (U2 Art. 69, p. 49). En dos luces de 25 m, sin esa regla el momento negativo
# sobre la pila queda un 29 % corto y la reaccion de la pila un 12 % (docs/pruebas-vivas/BITACORA.md).
AVISO_DOS_CAMIONES = ("No incluye el 90 % de dos camiones mas el 90 % del carril: el momento negativo sobre pilas "
                      "y la reaccion de pilas interiores quedan cortos (29 % y 12 % en dos luces de 25 m).")


def obtener_perfil(nombre):
    """Devuelve (nombre, perfil). Sin nombre o desconocido: error, no hay defecto."""
    if not nombre or nombre not in PERFILES:
        raise ValueError(
            "perfil de carga viva obligatorio; opciones: %s" % ", ".join(sorted(PERFILES)))
    return nombre, PERFILES[nombre]
