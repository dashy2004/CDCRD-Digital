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
# [P] Las separaciones de eje del camion MOPC (4.3 y 4.3 a 9.0 m) y el IM 33 % se
#     toman tal cual del mensaje 1759; no releidos en el PDF por la desktop.

PERFILES = {
    "MOPC-U2": {
        "camion_kN": [56.0, 232.0, 232.0],
        "camion_sep_m": [4.3, (4.3, 9.0)],   # 2.o espaciamiento variable 4.3-9.0 m
        "tandem_kN": [176.0, 176.0],
        "tandem_sep_m": 1.20,
        "carril_kN_m": 15.0,
        "IM": 0.33,
        "presencia_multiple": {1: 1.20, 2: 1.00, 3: 0.85, 4: 0.65},
        "fuente": "MOPC Reglamento Puentes Unidad II Art. 66-68, 74 (lectura laptop, 1759)",
    },
    "AASHTO": {
        "camion_kN": [35.0, 145.0, 145.0],
        "camion_sep_m": [4.3, (4.3, 9.0)],
        "tandem_kN": [110.0, 110.0],
        "tandem_sep_m": 1.20,
        "carril_kN_m": 9.3,
        "IM": 0.33,
        "presencia_multiple": {1: 1.20, 2: 1.00, 3: 0.85, 4: 0.65},
        "fuente": "AASHTO LRFD HL-93 (3.6.1.2, 3.6.1.1.2, 3.6.2.1)",
    },
}

# Va en la respuesta de toda herramienta que aplique el perfil.
AVISOS = {
    "MOPC-U2": "PENDIENTE: vigencia del reglamento y factor 1.6 respecto de AASHTO sin confirmar con la DGRS del MOPC. "
               "Separaciones de eje e IM sin releer en el PDF; presencia multiple igual a la de AASHTO, sin fuente propia.",
}


def obtener_perfil(nombre):
    """Devuelve (nombre, perfil). Sin nombre o desconocido: error, no hay defecto."""
    if not nombre or nombre not in PERFILES:
        raise ValueError(
            "perfil de carga viva obligatorio; opciones: %s" % ", ".join(sorted(PERFILES)))
    return nombre, PERFILES[nombre]
