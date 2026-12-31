//! Datos que pide cada verificación, con su rótulo y su unidad.
//!
//! De este catálogo salen el formulario de la ventana y las tablas de datos de la memoria.

use serde_json::{Map, Value};

/// Cómo se escribe un dato.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clase {
    Texto,
    Numero,
    /// Sí, no o sin declarar.
    SiNo,
    /// Valor admitido por el motor y su rótulo.
    Opcion(&'static [(&'static str, &'static str)]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Campo {
    /// Ruta dentro de la entrada, con puntos: `zapata.B`.
    pub clave: &'static str,
    pub rotulo: &'static str,
    pub unidad: &'static str,
    pub clase: Clase,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bloque {
    /// Datos sueltos.
    Ficha {
        titulo: &'static str,
        campos: &'static [Campo],
    },
    /// Lista de renglones guardada en `clave`.
    Tabla {
        titulo: &'static str,
        clave: &'static str,
        columnas: &'static [Campo],
    },
}

const fn campo(
    clave: &'static str,
    rotulo: &'static str,
    unidad: &'static str,
    clase: Clase,
) -> Campo {
    Campo {
        clave,
        rotulo,
        unidad,
        clase,
    }
}

const fn numero(clave: &'static str, rotulo: &'static str, unidad: &'static str) -> Campo {
    campo(clave, rotulo, unidad, Clase::Numero)
}

const fn si_no(clave: &'static str, rotulo: &'static str) -> Campo {
    campo(clave, rotulo, "", Clase::SiNo)
}

const CDS: Clase = Clase::Opcion(&[
    ("A", "A"),
    ("B", "B"),
    ("C", "C"),
    ("D", "D"),
    ("E", "E"),
    ("F", "F"),
]);
const DIRECCION: Clase = Clase::Opcion(&[("X", "X"), ("Y", "Y")]);
const PISO: Campo = campo("piso", "Piso", "", Clase::Texto);
const CASO: Campo = campo("caso", "Caso", "", Clase::Texto);
const EN_DIRECCION: Campo = campo("direccion", "Dirección", "", DIRECCION);

const DERIVA: &[Bloque] = &[
    Bloque::Ficha {
        titulo: "Edificio",
        campos: &[
            campo(
                "categoria_riesgo",
                "Categoría de riesgo",
                "",
                Clase::Opcion(&[("I_II", "I o II"), ("III", "III"), ("IV", "IV")]),
            ),
            campo("cds", "Categoría de diseño sísmico", "", CDS),
            campo(
                "tipo_estructura",
                "Tipo de estructura",
                "",
                Clase::Opcion(&[
                    (
                        "Estructuras <= 4 niveles, sin muros de mamposteria u hormigon, divisiones que acomodan desplazamientos",
                        "Hasta 4 niveles, sin muros, con divisiones que acomodan desplazamientos",
                    ),
                    (
                        "Estructuras basadas en muros de mamposteria en voladizo",
                        "Muros de mampostería en voladizo",
                    ),
                    (
                        "Estructuras basadas en muros de hormigon armado de ductilidad limitada",
                        "Muros de hormigón armado de ductilidad limitada",
                    ),
                    ("Todas las demas estructuras", "Todas las demás"),
                ]),
            ),
            si_no(
                "componentes_acomodan_desplazamiento",
                "Los componentes acomodan el desplazamiento",
            ),
            si_no(
                "sistema_exclusivamente_porticos_momento",
                "Sistema solo de pórticos a momento",
            ),
            numero("rho", "Redundancia ρ", ""),
        ],
    },
    Bloque::Tabla {
        titulo: "Pisos",
        clave: "pisos",
        columnas: &[
            PISO,
            EN_DIRECCION,
            CASO,
            numero("hpx_m", "Altura hpx", "m"),
            numero("deriva_diseno_m", "Deriva de diseño", "m"),
            si_no("dos_lineas_resistencia_2_10_11_2", "Dos líneas de resistencia"),
        ],
    },
];

const MASA_MODAL: &[Bloque] = &[Bloque::Tabla {
    titulo: "Modos, desde el 1 y sin saltos",
    clave: "modos",
    columnas: &[
        numero("modo", "Modo", ""),
        numero("sum_ux", "Suma UX (0 a 1)", ""),
        numero("sum_uy", "Suma UY (0 a 1)", ""),
    ],
}];

const CORTANTE_DINAMICO: &[Bloque] = &[Bloque::Tabla {
    titulo: "Direcciones X y Y",
    clave: "direcciones",
    columnas: &[
        EN_DIRECCION,
        numero("periodo_modelo_s", "Periodo del modelo", "s"),
        numero("periodo_limite_2_10_8_1_4_s", "Periodo límite Cu·Ta", "s"),
        numero("periodo_usado_vb_s", "Periodo usado en Vb", "s"),
        numero("vb_kn", "Vb estático", "kN"),
        numero("vu_kn", "Vu modal", "kN"),
    ],
}];

const ZAPATA: &[Bloque] = &[
    Bloque::Ficha {
        titulo: "Zapata",
        campos: &[
            numero("zapata.B", "Ancho B, en X", "m"),
            numero("zapata.L", "Largo L, en Y", "m"),
            numero("zapata.h", "Espesor h", "m"),
            numero("zapata.recubrimiento", "Recubrimiento", "m"),
            numero("zapata.db", "Diámetro de la barra", "m"),
            campo(
                "zapata.capa_inferior",
                "Barras que van debajo",
                "",
                Clase::Opcion(&[("X", "Las de X"), ("Y", "Las de Y")]),
            ),
            numero("zapata.As_provisto_X_mm2", "Acero provisto en X", "mm²"),
            numero("zapata.As_provisto_Y_mm2", "Acero provisto en Y", "mm²"),
        ],
    },
    Bloque::Ficha {
        titulo: "Columna",
        campos: &[
            numero("columna.cx", "Lado cx", "m"),
            numero("columna.cy", "Lado cy", "m"),
            campo(
                "columna.posicion",
                "Posición",
                "",
                Clase::Opcion(&[
                    ("interior", "Interior"),
                    ("borde", "Borde"),
                    ("esquina", "Esquina"),
                ]),
            ),
            campo(
                "columna.borde_perpendicular_a",
                "En borde, dirección que choca con él",
                "",
                Clase::Opcion(&[("X", "X"), ("Y", "Y")]),
            ),
        ],
    },
    Bloque::Ficha {
        titulo: "Materiales y suelo",
        campos: &[
            numero("materiales.fc", "Hormigón f'c", "MPa"),
            numero("materiales.fy", "Acero fy", "MPa"),
            numero("materiales.gamma_hormigon", "Peso del hormigón", "kN/m³"),
            numero("materiales.db_columna", "Barra de la columna", "m"),
            numero("suelo.sigma_adm", "Presión admisible", "kN/m²"),
            numero(
                "suelo.sigma_adm_control",
                "Presión admisible con control de asentamientos",
                "kN/m²",
            ),
        ],
    },
    Bloque::Ficha {
        titulo: "Cargas de servicio",
        campos: &[
            numero("cargas.P_serv", "P", "kN"),
            numero("cargas.Mx_serv", "Mx", "kN·m"),
            numero("cargas.My_serv", "My", "kN·m"),
            si_no("cargas.sismo_aplica", "Aplica el caso con sismo"),
            numero("cargas.P_serv_sismo", "P con sismo", "kN"),
            numero("cargas.Mx_serv_sismo", "Mx con sismo", "kN·m"),
            numero("cargas.My_serv_sismo", "My con sismo", "kN·m"),
        ],
    },
    Bloque::Ficha {
        titulo: "Cargas últimas",
        campos: &[
            numero("cargas.Pu", "Pu", "kN"),
            numero("cargas.Mux", "Mux", "kN·m"),
            numero("cargas.Muy", "Muy", "kN·m"),
        ],
    },
];

const COCIENTES: &[Campo] = &[
    PISO,
    CASO,
    EN_DIRECCION,
    numero("d_max", "Máximo", ""),
    numero("d_prom", "Promedio", ""),
];

const IRREGULARIDAD_TORSIONAL: &[Bloque] = &[
    Bloque::Ficha {
        titulo: "Edificio",
        campos: &[
            campo("cds", "Categoría de diseño sísmico", "", CDS),
            si_no(
                "ecc_accidental",
                "Excentricidad accidental de 5 % en ambos signos",
            ),
            si_no("diafragma_flexible", "Diafragma flexible"),
            si_no(
                "vivienda_unifamiliar_2_niveles",
                "Vivienda unifamiliar de hasta 2 niveles",
            ),
            si_no("h1_por_resistencia", "H-1 por resistencia"),
        ],
    },
    Bloque::Tabla {
        titulo: "Derivas (caso Ex, Ey, Sx o Sy)",
        clave: "derivas",
        columnas: COCIENTES,
    },
    Bloque::Tabla {
        titulo: "Desplazamientos (caso Ex, Ey, Sx o Sy)",
        clave: "desplazamientos",
        columnas: COCIENTES,
    },
];

const IRREGULARIDADES_VERTICALES: &[Bloque] = &[
    Bloque::Ficha {
        titulo: "Edificio",
        campos: &[
            campo(
                "cds",
                "Categoría de diseño sísmico",
                "",
                Clase::Opcion(&[("C", "C"), ("D", "D"), ("E", "E"), ("F", "F")]),
            ),
            campo(
                "orden_pisos",
                "Orden de los pisos",
                "",
                Clase::Opcion(&[("superior_a_inferior", "De arriba hacia abajo")]),
            ),
            si_no(
                "conexiones_diafragma_25pct_verificadas",
                "Conexiones del diafragma verificadas con +25 %",
            ),
            si_no(
                "colectores_25pct_verificados",
                "Colectores verificados con +25 %",
            ),
        ],
    },
    Bloque::Tabla {
        titulo: "Pisos, de arriba hacia abajo",
        clave: "pisos",
        columnas: &[
            PISO,
            numero("rigidez_x_kn_m", "Rigidez X", "kN/m"),
            numero("rigidez_y_kn_m", "Rigidez Y", "kN/m"),
            numero("resistencia_x_kn", "Resistencia X", "kN"),
            numero("resistencia_y_kn", "Resistencia Y", "kN"),
            numero("dimension_sistema_x_m", "Dimensión X", "m"),
            numero("dimension_sistema_y_m", "Dimensión Y", "m"),
            si_no("desfase_en_plano", "Desfase en el plano"),
            si_no("elemento_discontinuo_columna", "Discontinuo: columna"),
            si_no(
                "soporte_y_conexiones_omega0_verificados",
                "Soporte verificado con Ω0",
            ),
        ],
    },
];

/// Bloques de datos de la verificación `nombre`; vacío si no existe.
pub fn bloques(nombre: &str) -> &'static [Bloque] {
    match nombre {
        "deriva" => DERIVA,
        "masa-modal" => MASA_MODAL,
        "cortante-dinamico" => CORTANTE_DINAMICO,
        "zapata" => ZAPATA,
        "irregularidad-torsional" => IRREGULARIDAD_TORSIONAL,
        "irregularidades-verticales" => IRREGULARIDADES_VERTICALES,
        _ => &[],
    }
}

/// Entrada sin ningún dato, con un renglón en cada tabla.
pub fn entrada_vacia(nombre: &str) -> Value {
    let mut entrada = Value::Object(Map::new());
    for bloque in bloques(nombre) {
        match bloque {
            Bloque::Ficha { campos, .. } => {
                for c in *campos {
                    poner(&mut entrada, c.clave, Value::Null);
                }
            }
            Bloque::Tabla {
                clave, columnas, ..
            } => poner(
                &mut entrada,
                clave,
                Value::Array(vec![renglon_vacio(columnas)]),
            ),
        }
    }
    entrada
}

pub fn renglon_vacio(columnas: &[Campo]) -> Value {
    let mut fila = Value::Object(Map::new());
    for c in columnas {
        poner(&mut fila, c.clave, Value::Null);
    }
    fila
}

/// Valor en la ruta `clave`; nulo si no está.
pub fn leer<'a>(entrada: &'a Value, clave: &str) -> &'a Value {
    clave
        .split('.')
        .try_fold(entrada, |v, parte| v.get(parte))
        .unwrap_or(&Value::Null)
}

/// Escribe `nuevo` en la ruta `clave` y crea los objetos que falten.
pub fn poner(entrada: &mut Value, clave: &str, nuevo: Value) {
    let mut lugar = entrada;
    for parte in clave.split('.') {
        if !lugar.is_object() {
            *lugar = Value::Object(Map::new());
        }
        lugar = &mut lugar[parte];
    }
    *lugar = nuevo;
}

/// El dato como se muestra; vacío si no se declaró.
pub fn como_texto(valor: &Value, clase: Clase) -> String {
    match (valor, clase) {
        (Value::Null, _) => String::new(),
        (Value::Bool(b), _) => if *b { "Sí" } else { "No" }.to_owned(),
        (Value::String(s), Clase::Opcion(opciones)) => opciones
            .iter()
            .find(|(v, _)| v == s)
            .map_or_else(|| s.clone(), |(_, rotulo)| (*rotulo).to_owned()),
        (Value::String(s), _) => s.clone(),
        (otro, _) => otro.to_string(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::verificaciones::{ejemplo, NOMBRES};
    use serde_json::json;
    use std::collections::BTreeSet;

    /// Rutas de una entrada, con las listas como `pisos[].piso`.
    fn rutas(v: &Value, base: &str) -> BTreeSet<String> {
        match v {
            Value::Object(o) => o
                .iter()
                .flat_map(|(k, x)| {
                    let ruta = if base.is_empty() {
                        k.clone()
                    } else {
                        format!("{base}.{k}")
                    };
                    rutas(x, &ruta)
                })
                .collect(),
            Value::Array(a) => a
                .iter()
                .flat_map(|x| rutas(x, &format!("{base}[]")))
                .collect(),
            _ => BTreeSet::from([base.to_owned()]),
        }
    }

    #[test]
    fn el_formulario_pide_todo_lo_que_trae_cada_ejemplo() {
        for nombre in NOMBRES {
            let pedidas = rutas(&entrada_vacia(nombre), "");
            let mut del_ejemplo = rutas(&ejemplo(nombre).unwrap(), "");
            del_ejemplo.remove("id");
            let faltan: Vec<_> = del_ejemplo.difference(&pedidas).collect();
            assert!(faltan.is_empty(), "{nombre}: {faltan:?}");
        }
    }

    #[test]
    fn los_tipos_de_estructura_son_los_de_la_tabla_19() {
        let tabla: Value = serde_json::from_str(include_str!(
            "../../../../datos/machine/derivas_limites.json"
        ))
        .unwrap();
        let de_la_tabla: Vec<&str> = tabla["valores"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["tipo"].as_str().unwrap())
            .collect();
        let Bloque::Ficha { campos, .. } = DERIVA[0] else {
            unreachable!()
        };
        let Clase::Opcion(opciones) = campos[2].clase else {
            unreachable!()
        };
        let ofrecidos: Vec<&str> = opciones.iter().map(|(v, _)| *v).collect();
        assert_eq!(ofrecidos, de_la_tabla);
    }

    #[test]
    fn escribe_y_lee_rutas_aunque_la_entrada_no_tenga_esa_forma() {
        let mut v = json!({"zapata": 3});
        poner(&mut v, "zapata.B", json!(1.2));
        assert_eq!(leer(&v, "zapata.B"), &json!(1.2));
        assert_eq!(leer(&v, "columna.cx"), &Value::Null);
        assert_eq!(leer(&json!([1]), "zapata.B"), &Value::Null);
    }

    #[test]
    fn muestra_el_rotulo_y_no_el_codigo() {
        let Bloque::Ficha { campos, .. } = DERIVA[0] else {
            unreachable!()
        };
        assert_eq!(como_texto(&json!("I_II"), campos[0].clase), "I o II");
        assert_eq!(como_texto(&json!("otra"), campos[0].clase), "otra");
        assert_eq!(como_texto(&json!(false), Clase::SiNo), "No");
        assert_eq!(como_texto(&Value::Null, Clase::Numero), "");
        assert_eq!(como_texto(&json!(0.45), Clase::Numero), "0.45");
    }
}
