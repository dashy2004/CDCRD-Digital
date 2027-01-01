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
    /// Lo que toma el motor si no se declara; vacío si el dato queda pendiente.
    pub omision: &'static str,
}

impl Campo {
    pub(super) const fn si_falta(self, omision: &'static str) -> Self {
        Self { omision, ..self }
    }

    pub fn con_unidad(&self) -> String {
        match self.unidad {
            "" => self.rotulo.to_owned(),
            u => format!("{} ({u})", self.rotulo),
        }
    }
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
        omision: "",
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
            numero("zapata.recubrimiento", "Recubrimiento", "m").si_falta("0.075"),
            numero("zapata.db", "Diámetro de la barra", "m").si_falta("0.016"),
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
            )
            .si_falta("Interior"),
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
            numero("materiales.gamma_hormigon", "Peso del hormigón", "kN/m³").si_falta("23.536"),
            numero("materiales.db_columna", "Barra de la columna", "m").si_falta("0.01905"),
            numero("suelo.sigma_adm", "Presión admisible", "kN/m²"),
            campo(
                "suelo.sigma_adm_control",
                "Qué limita la presión admisible",
                "",
                Clase::Opcion(&[
                    ("corte", "La falla por corte"),
                    ("asentamiento", "El asentamiento"),
                ]),
            ),
        ],
    },
    Bloque::Ficha {
        titulo: "Cargas de servicio, en el centro de la zapata",
        campos: &[
            numero("cargas.P_serv", "P, sin el peso de la zapata", "kN"),
            numero("cargas.Mx_serv", "Mx", "kN·m").si_falta("0"),
            numero("cargas.My_serv", "My", "kN·m").si_falta("0"),
            si_no("cargas.sismo_aplica", "Aplica el caso con sismo"),
            numero(
                "cargas.P_serv_sismo",
                "P con sismo, sin el peso de la zapata",
                "kN",
            ),
            numero("cargas.Mx_serv_sismo", "Mx con sismo", "kN·m").si_falta("0"),
            numero("cargas.My_serv_sismo", "My con sismo", "kN·m").si_falta("0"),
        ],
    },
    Bloque::Ficha {
        titulo: "Cargas últimas",
        campos: &[
            numero("cargas.Pu", "Pu", "kN"),
            numero("cargas.Mux", "Mux", "kN·m").si_falta("0"),
            numero("cargas.Muy", "Muy", "kN·m").si_falta("0"),
        ],
    },
];

const COCIENTES: &[Campo] = &[
    PISO,
    CASO,
    EN_DIRECCION,
    numero("d_max", "Máximo", ""),
    numero("d_prom", "Promedio", ""),
    campo(
        "direccion_caso",
        "Dirección del sismo, si el caso no es Ex, Ey, Sx o Sy",
        "",
        DIRECCION,
    ),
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
        titulo: "Derivas",
        clave: "derivas",
        columnas: COCIENTES,
    },
    Bloque::Tabla {
        titulo: "Desplazamientos",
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
            numero("resistencia_x_kn", "Resistencia lateral X, capacidad", "kN"),
            numero("resistencia_y_kn", "Resistencia lateral Y, capacidad", "kN"),
            numero("dimension_sistema_x_m", "Dimensión X", "m"),
            numero("dimension_sistema_y_m", "Dimensión Y", "m"),
            si_no("desfase_en_plano", "Desfase en el plano"),
            si_no(
                "elemento_discontinuo_columna",
                "El desfase es de una columna",
            ),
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
        "muro-especial" => super::muro_especial::BLOQUES,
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

/// Si la entrada trae el dato, aunque sea en nulo.
fn trae(entrada: &Value, clave: &str) -> bool {
    let partes = &mut clave.split('.');
    partes.try_fold(entrada, |v, parte| v.get(parte)).is_some()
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

/// El sitio de la ruta `clave`, para escribir en él; crea los objetos que falten.
pub fn lugar<'a>(entrada: &'a mut Value, clave: &str) -> &'a mut Value {
    let mut lugar = entrada;
    for parte in clave.split('.') {
        if !lugar.is_object() {
            *lugar = Value::Object(Map::new());
        }
        lugar = &mut lugar[parte];
    }
    lugar
}

/// Si el dato tiene la forma que pide su clase. Lo que falta sí la tiene: queda sin declarar.
pub fn se_entiende(valor: &Value, clase: Clase) -> bool {
    match (valor, clase) {
        (Value::Null, _) | (_, Clase::Texto) => true,
        (Value::String(s), _) if s.trim().is_empty() => true,
        (v, Clase::Numero) => match v {
            Value::Number(_) => true,
            Value::String(s) => s.trim().parse::<f64>().is_ok_and(f64::is_finite),
            _ => false,
        },
        (v, Clase::SiNo) => v.is_boolean(),
        (v, Clase::Opcion(opciones)) => v.as_str().is_some_and(|s| {
            let s = s.trim().to_lowercase();
            opciones.iter().any(|(valor, _)| valor.to_lowercase() == s)
        }),
    }
}

/// Lo escrito que no se entiende, con el nombre de su campo. Mientras quede algo, la
/// verificación no se calcula: el motor podría tomarlo por un dato sin declarar.
pub fn no_entendidos(nombre: &str, entrada: &Value) -> Vec<String> {
    let malo = |dueno: &Value, c: &Campo, sitio: &str| {
        let v = leer(dueno, c.clave);
        (!se_entiende(v, c.clase))
            .then(|| format!("«{}» en {}{sitio}", como_texto(v, c.clase), c.rotulo))
    };
    bloques(nombre)
        .iter()
        .flat_map(|bloque| match bloque {
            Bloque::Ficha { campos, .. } => campos
                .iter()
                .filter_map(|c| malo(entrada, c, ""))
                .collect::<Vec<_>>(),
            Bloque::Tabla {
                clave, columnas, ..
            } => leer(entrada, clave)
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .flat_map(|(i, fila)| {
                    let sitio = format!(", renglón {}", i + 1);
                    columnas.iter().filter_map(move |c| malo(fila, c, &sitio))
                })
                .collect(),
        })
        .collect()
}

/// Cuántos campos de la verificación `nombre` trae la entrada, aunque estén en nulo.
fn campos_presentes(nombre: &str, entrada: &Value) -> usize {
    let de_bloque = |bloque: &Bloque| match bloque {
        Bloque::Ficha { campos, .. } => campos.iter().filter(|c| trae(entrada, c.clave)).count(),
        Bloque::Tabla {
            clave, columnas, ..
        } => {
            let fila = &leer(entrada, clave)[0];
            columnas.iter().filter(|c| trae(fila, c.clave)).count()
        }
    };
    bloques(nombre).iter().map(de_bloque).sum()
}

/// Si la entrada es de la verificación `nombre` y no de otra.
pub fn parece_de(nombre: &str, entrada: &Value) -> bool {
    let propios = campos_presentes(nombre, entrada);
    let otros = super::NOMBRES.iter().map(|n| campos_presentes(n, entrada));
    propios > 0 && otros.max().is_none_or(|n| propios >= n)
}

/// La entrada sin los campos en blanco para los que el motor tiene un valor: él solo lo usa si
/// la clave no está. Una lista en blanco se deja: el motor pide elegir.
pub fn sin_blancos(nombre: &str, entrada: &Value) -> Value {
    let mut limpia = entrada.clone();
    let fichas = bloques(nombre).iter().filter_map(|b| match b {
        Bloque::Ficha { campos, .. } => Some(*campos),
        Bloque::Tabla { .. } => None,
    });
    for c in fichas.flatten() {
        if supuesto(entrada, c).is_none() {
            continue;
        }
        let (dueno, clave) = c.clave.rsplit_once('.').unwrap_or(("", c.clave));
        let puntero = format!("/{}", dueno.replace('.', "/"));
        if let Some(Value::Object(o)) = limpia.pointer_mut(&puntero) {
            o.shift_remove(clave);
        }
    }
    limpia
}

/// Valor supuesto de un campo sin declarar, si el motor usa uno. Los momentos con sismo solo
/// cuentan cuando hay carga con sismo; una lista, solo si la entrada no la trae.
pub fn supuesto(entrada: &Value, c: &Campo) -> Option<&'static str> {
    let falta = match c.clase {
        Clase::Opcion(_) => !trae(entrada, c.clave),
        _ => leer(entrada, c.clave).is_null(),
    };
    let sin_uso = c.clave.ends_with("_sismo") && leer(entrada, "cargas.P_serv_sismo").is_null();
    (falta && !sin_uso && !c.omision.is_empty()).then_some(c.omision)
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
    use crate::verificaciones::{ejemplo, Verificacion, NOMBRES};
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
    fn senala_lo_que_no_se_entiende_y_acepta_lo_que_falta() {
        for nombre in NOMBRES {
            assert!(no_entendidos(nombre, &entrada_vacia(nombre)).is_empty());
            assert!(no_entendidos(nombre, &ejemplo(nombre).unwrap()).is_empty());
        }
        let mut e = ejemplo("zapata").unwrap();
        poner(&mut e, "cargas.Mx_serv", json!("450,5"));
        poner(&mut e, "columna.posicion", json!("rincón"));
        poner(&mut e, "zapata.db", json!("0.016"));
        assert_eq!(
            no_entendidos("zapata", &e),
            ["«rincón» en Posición", "«450,5» en Mx"]
        );
        let modos = json!({"modos": [{"modo": 1}, {"sum_ux": "N/D"}]});
        assert_eq!(
            no_entendidos("masa-modal", &modos),
            ["«N/D» en Suma UX (0 a 1), renglón 2"]
        );
    }

    #[test]
    fn distingue_de_que_verificacion_es_una_entrada() {
        for de in NOMBRES {
            for para in NOMBRES {
                let entrada = ejemplo(de).unwrap();
                assert_eq!(parece_de(para, &entrada), de == para, "{de} en {para}");
            }
            assert!(!parece_de(de, &json!([1])) && !parece_de(de, &json!({"id": "x"})));
        }
    }

    #[test]
    fn dice_que_se_supone_si_un_dato_falta() {
        let Bloque::Ficha { campos, .. } = ZAPATA[3] else {
            unreachable!()
        };
        let de = |clave: &str| campos.iter().find(|c| c.clave == clave).unwrap();
        let sin_sismo = json!({"cargas": {"P_serv": 1}});
        assert_eq!(supuesto(&sin_sismo, de("cargas.Mx_serv")), Some("0"));
        assert_eq!(supuesto(&sin_sismo, de("cargas.Mx_serv_sismo")), None);
        assert_eq!(supuesto(&sin_sismo, de("cargas.P_serv_sismo")), None);
        let con_sismo = json!({"cargas": {"Mx_serv": 2, "P_serv_sismo": 1}});
        assert_eq!(supuesto(&con_sismo, de("cargas.Mx_serv")), None);
        assert_eq!(supuesto(&con_sismo, de("cargas.Mx_serv_sismo")), Some("0"));
    }

    #[test]
    fn lo_que_se_dice_que_se_usa_es_lo_que_usa_el_motor() {
        let calcular = |e: &Value| {
            let v = Verificacion {
                tipo: "zapata".into(),
                nombre: String::new(),
                en_memoria: true,
                entrada: e.clone(),
            };
            v.resultado().unwrap()
        };
        let base = ejemplo("zapata").unwrap();
        let fichas = ZAPATA.iter().filter_map(|b| match b {
            Bloque::Ficha { campos, .. } => Some(*campos),
            Bloque::Tabla { .. } => None,
        });
        for c in fichas.flatten().filter(|c| !c.omision.is_empty()) {
            let mut en_blanco = base.clone();
            poner(&mut en_blanco, c.clave, Value::Null);
            let Some(s) = supuesto(&en_blanco, c) else {
                assert!(matches!(c.clase, Clase::Opcion(_)) || c.clave.ends_with("_sismo"));
                continue;
            };
            let mut escrito = base.clone();
            poner(&mut escrito, c.clave, json!(s.parse::<f64>().unwrap()));
            let (a, b) = (calcular(&en_blanco), calcular(&escrito));
            assert_eq!(a["chequeos"], b["chequeos"], "{}", c.clave);
            assert_ne!(a["chequeos"][0]["chequeo"], "Entrada", "{}", c.clave);
        }
        // La posición en blanco no se supone interior.
        let mut sin_posicion = base;
        poner(&mut sin_posicion, "columna.posicion", Value::Null);
        assert_eq!(
            crate::verificaciones::veredicto(&calcular(&sin_posicion)),
            Some("INCOMPLETO")
        );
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
