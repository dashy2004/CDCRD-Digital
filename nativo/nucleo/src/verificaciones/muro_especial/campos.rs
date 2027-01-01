//! Datos que pide el muro especial, con su rótulo y su unidad: de aquí salen el formulario de
//! la ventana y las tablas de datos de la memoria.

use super::super::campos::{Bloque, Clase};
use super::campos_partes::{
    campo, numero, si_no, texto, ALA_1, ALA_2, ELEMENTO, ELEMENTO_1, ELEMENTO_2, SIN_ELEMENTO,
    SIN_ELEMENTO_1, SIN_ELEMENTO_2,
};

const ALCANCE: Bloque = Bloque::Ficha {
    titulo: "Alcance",
    campos: &[
        si_no("alcance.vaciado_en_sitio", "Vaciado en sitio"),
        si_no(
            "alcance.seccion_rectangular",
            "Sección rectangular, sin alas",
        ),
        si_no("alcance.vigas_de_acople", "Con vigas de acople"),
        si_no(
            "alcance.continuo_base_a_tope",
            "Continuo de la base al tope",
        ),
        si_no("alcance.seccion_critica_unica", "Una sola sección crítica"),
    ],
};

const MURO: Bloque = Bloque::Ficha {
    titulo: "Muro",
    campos: &[
        numero("muro.lw", "Longitud lw, de cara a cara", "m"),
        numero("muro.bw", "Espesor bw", "m"),
        numero("muro.hw", "Altura hw del segmento", "m"),
        numero(
            "muro.hw_muro",
            "Altura del muro entero, si hay aberturas",
            "m",
        ),
        numero(
            "muro.lw_muro",
            "Longitud del muro entero, si hay aberturas",
            "m",
        ),
        numero("muro.hwcs", "Altura sobre la sección crítica hwcs", "m"),
        numero("muro.hn", "Altura de la estructura hn", "m"),
        numero("muro.hu", "Altura sin apoyo lateral hu", "m"),
        numero("muro.cota_arranque", "Cota donde arranca el muro", "m"),
    ],
};

const MATERIALES: Bloque = Bloque::Ficha {
    titulo: "Materiales",
    campos: &[
        numero("materiales.fc", "Hormigón f'c", "MPa"),
        numero("materiales.fy", "Acero fy", "MPa"),
        numero("materiales.fyt", "Acero transversal fyt", "MPa"),
        numero("materiales.lambda", "Factor λ de hormigón liviano", "").si_falta("1"),
    ],
};

const REFUERZO: Bloque = Bloque::Ficha {
    titulo: "Refuerzo distribuido del alma",
    campos: &[
        numero("refuerzo.rho_l", "Cuantía vertical, si se declara", ""),
        numero("refuerzo.rho_t", "Cuantía horizontal, si se declara", ""),
        numero("refuerzo.s_l", "Separación de la barra vertical", "m"),
        numero("refuerzo.s_t", "Separación de la barra horizontal", "m"),
        numero("refuerzo.capas", "Capas", ""),
        numero(
            "refuerzo.db",
            "Barra, si es la misma en las dos direcciones",
            "m",
        ),
        numero("refuerzo.db_l", "Barra vertical", "m"),
        numero("refuerzo.db_t", "Barra horizontal", "m"),
        numero(
            "refuerzo.rho_extremo",
            "Cuantía en 0.15 lw desde cada extremo",
            "",
        ),
    ],
};

const CORTANTE: Bloque = Bloque::Ficha {
    titulo: "Cortante",
    campos: &[
        campo(
            "cortante.analisis",
            "Análisis",
            "",
            Clase::Opcion(&[("lineal", "Lineal"), ("no_lineal", "No lineal")]),
        ),
        numero("cortante.VuEh", "Parte sísmica horizontal VuEh", "kN"),
        numero("cortante.Vu_no_sismico", "Resto de la combinación", "kN"),
        numero("cortante.Ve_no_lineal", "Ve del análisis no lineal", "kN"),
        texto("cortante.fuente_Ve", "De dónde sale Ve"),
        numero("cortante.omega_v", "Ωv = Mpr/Mu, si se declara", ""),
        texto("cortante.fuente_omega_v", "De dónde sale Ωv"),
        numero("cortante.omega_0", "Ω0, en lugar de Ωv", ""),
        si_no(
            "cortante.Vn_menor_que_cortante_de_Mn",
            "Vn es menor que el cortante asociado a Mn",
        ),
        texto(
            "cortante.fuente_Mn",
            "De dónde sale el cortante asociado a Mn",
        ),
        numero(
            "cortante.conjunto.Ve_total",
            "Ve del conjunto, ya amplificado",
            "kN",
        ),
    ],
};

const SECCION_CRITICA: Bloque = Bloque::Ficha {
    titulo: "Sección crítica",
    campos: &[
        numero(
            "seccion_critica.cota",
            "Cota donde se tomaron las fuerzas",
            "m",
        ),
        numero("seccion_critica.Mu", "Mu", "kN·m"),
        numero("seccion_critica.Vu", "Vu, sin amplificar", "kN"),
        numero("seccion_critica.Pu", "Pu, el axial mayor", "kN"),
        numero("seccion_critica.Pu_min", "Pu_min, el axial menor", "kN"),
        numero(
            "seccion_critica.x_referencia_momentos",
            "Eje de los momentos, desde el extremo 1",
            "m",
        ),
    ],
};

const NIVEL: Bloque = Bloque::Ficha {
    titulo: "Nivel por encima de la sección crítica, si es el que se revisa",
    campos: &[
        numero("nivel.cota", "Cota del nivel", "m"),
        numero("nivel.Mu", "Mu del nivel", "kN·m"),
        numero("nivel.Vu", "Vu del nivel", "kN"),
        numero("nivel.Pu", "Pu del nivel", "kN"),
        numero("nivel.Pu_min", "Pu_min del nivel", "kN"),
        si_no(
            "nivel.elemento_especial_en_seccion_critica",
            "La sección crítica pide elemento especial",
        ),
        texto("nivel.fuente", "De dónde sale ese dato"),
    ],
};

const BORDE: Bloque = Bloque::Ficha {
    titulo: "Borde",
    campos: &[
        campo(
            "borde.metodo",
            "Método",
            "",
            Clase::Opcion(&[
                ("desplazamiento", "Por desplazamiento"),
                ("esfuerzo", "Por esfuerzo"),
            ]),
        ),
        numero("borde.delta_u", "Desplazamiento de diseño δu", "m"),
        numero("borde.c", "Eje neutro c, si se declara", "m"),
        texto("borde.fuente_c", "De dónde sale c"),
        numero(
            "borde.armado_para_c.As_extremo_mm2",
            "Acero concentrado en cada extremo",
            "mm²",
        ),
        numero(
            "borde.armado_para_c.d_extremo",
            "Distancia de ese acero al extremo",
            "m",
        ),
    ],
};

/// Bloques del formulario, en el orden en que se presentan.
pub(in crate::verificaciones) const BLOQUES: &[Bloque] = &[
    ALCANCE,
    MURO,
    MATERIALES,
    REFUERZO,
    Bloque::Ficha {
        titulo: "Ala del extremo 1",
        campos: ALA_1,
    },
    Bloque::Ficha {
        titulo: "Ala del extremo 2",
        campos: ALA_2,
    },
    Bloque::Tabla {
        titulo: "Acero concentrado, a x del extremo 1",
        clave: "seccion.concentrado",
        columnas: &[numero("x", "x", "m"), numero("As_mm2", "As", "mm²")],
    },
    CORTANTE,
    Bloque::Tabla {
        titulo: "Otros segmentos que comparten el cortante",
        clave: "cortante.conjunto.otros",
        columnas: &[
            texto("id", "Segmento"),
            numero("lw", "lw", "m"),
            numero("bw", "bw", "m"),
            numero("hw", "hw", "m"),
            numero("rho_t", "Cuantía horizontal", ""),
            numero("Pu_min", "Pu_min", "kN"),
        ],
    },
    SECCION_CRITICA,
    Bloque::Tabla {
        titulo: "Combinaciones con signo: Mu positivo comprime el extremo 1",
        clave: "seccion_critica.combinaciones",
        columnas: &[
            texto("id", "Combinación"),
            numero("Pu", "Pu", "kN"),
            numero("Mu", "Mu", "kN·m"),
            numero("Mu_Eh", "Parte sísmica de Mu", "kN·m"),
            numero("Pu_Eh", "Parte sísmica de Pu", "kN"),
            numero("Vu", "Vu", "kN"),
            numero("Vu_Eh", "Parte sísmica de Vu", "kN"),
        ],
    },
    NIVEL,
    BORDE,
    Bloque::Ficha {
        titulo: "Elemento especial de borde, los dos extremos iguales",
        campos: ELEMENTO,
    },
    Bloque::Ficha {
        titulo: "Borde sin elemento especial, los dos extremos iguales",
        campos: SIN_ELEMENTO,
    },
    Bloque::Ficha {
        titulo: "Elemento especial del extremo 1",
        campos: ELEMENTO_1,
    },
    Bloque::Ficha {
        titulo: "Sin elemento especial en el extremo 1",
        campos: SIN_ELEMENTO_1,
    },
    Bloque::Ficha {
        titulo: "Elemento especial del extremo 2",
        campos: ELEMENTO_2,
    },
    Bloque::Ficha {
        titulo: "Sin elemento especial en el extremo 2",
        campos: SIN_ELEMENTO_2,
    },
    Bloque::Ficha {
        titulo: "Flexocompresión, dato del programa de análisis",
        campos: &[
            numero("flexocompresion.dc", "Demanda/capacidad", ""),
            texto("flexocompresion.fuente", "De dónde sale"),
        ],
    },
];
