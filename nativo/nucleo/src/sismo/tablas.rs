//! Las tablas del Código que usa el cálculo sísmico, leídas de `datos/machine`: la 3 (Ie), la 11
//! (R, Ω0 y Cd), la 15 (Cu) y la 16 (Ct y x). Ningún valor normativo está escrito aquí.

use super::publico::Opcion;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;

use crate::sitio::{alcanza, HOLGURA_DE_UMBRAL};
use crate::{ErrorNucleo, Resultado};

const TABLA_3: &str = include_str!("../../../../datos/machine/factores_importancia.json");
const TABLA_11: &str = include_str!("../../../../datos/machine/sistemas_estructurales.json");
const TABLA_15: &str = include_str!("../../../../datos/machine/periodo_limite_superior.json");
const TABLA_16: &str = include_str!("../../../../datos/machine/periodo_aproximado.json");

/// Holgura para reconocer el valor exacto de una fila: la misma de todos los umbrales.
const IGUAL: f64 = HOLGURA_DE_UMBRAL;

fn error<T>(mensaje: impl Into<String>) -> Resultado<T> {
    Err(ErrorNucleo::Entrada(mensaje.into()))
}

fn leer<T: DeserializeOwned>(texto: &str, nombre: &str) -> Resultado<T> {
    serde_json::from_str(texto).map_err(|e| {
        ErrorNucleo::Entrada(format!("no se pudo leer la {nombre} de datos/machine: {e}"))
    })
}

#[derive(Deserialize)]
struct Valores<T> {
    valores: Vec<T>,
}

#[derive(Deserialize)]
struct FilaDeImportancia {
    categoria_de_riesgo: String,
    #[serde(rename = "Ie")]
    ie: f64,
}

/// La categoría de riesgo como la escribe la Tabla 3 y su factor de importancia.
pub(super) fn importancia(categoria: &str) -> Resultado<(String, f64)> {
    let tabla: Valores<FilaDeImportancia> = leer(TABLA_3, "Tabla 3")?;
    let buscada = categoria.trim().to_uppercase();
    match tabla
        .valores
        .into_iter()
        .find(|f| f.categoria_de_riesgo == buscada)
    {
        Some(f) => Ok((f.categoria_de_riesgo, f.ie)),
        None => error(format!(
            "categoría de riesgo «{categoria}» no reconocida; son I, II, III y IV (Tabla 3)"
        )),
    }
}

/// Un sistema de la Tabla 11.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Sistema {
    pub id: String,
    pub nombre: String,
    pub r: f64,
    pub omega0: f64,
    pub cd: f64,
    /// Límite de altura por categoría de diseño sísmico: un número de metros, «SL» o «NP».
    limites: Value,
}

/// Lo que la Tabla 11 dice de la altura para una categoría de diseño sísmico.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum LimiteDeAltura {
    SinLimite,
    NoPermitido,
    Metros(f64),
    /// La tabla no trae esa categoría.
    NoConsta,
}

#[derive(Deserialize)]
struct FilaDeSistema {
    id: String,
    sistema: String,
    #[serde(rename = "R")]
    r: Option<f64>,
    #[serde(rename = "Omega0")]
    omega0: Option<f64>,
    #[serde(rename = "Cd")]
    cd: Option<f64>,
    #[serde(default)]
    hn: Value,
}

/// Todos los sistemas de la Tabla 11, con su clave y su nombre.
pub(super) fn sistemas() -> Resultado<Vec<Opcion>> {
    let tabla: Valores<FilaDeSistema> = leer(TABLA_11, "Tabla 11")?;
    let filas = tabla.valores.into_iter();
    Ok(filas
        .map(|f| Opcion {
            clave: f.id,
            nombre: f.sistema,
        })
        .collect())
}

/// Todas las filas de la Tabla 16, con su clave y su nombre.
pub(super) fn filas_de_periodo() -> Resultado<Vec<Opcion>> {
    let tabla: Valores<FilaDePeriodo> = leer(TABLA_16, "Tabla 16")?;
    let filas = tabla.valores.into_iter();
    Ok(filas
        .map(|f| Opcion {
            clave: f.clave,
            nombre: f.tipo,
        })
        .collect())
}

pub(super) fn sistema(clave: &str) -> Resultado<Sistema> {
    let tabla: Valores<FilaDeSistema> = leer(TABLA_11, "Tabla 11")?;
    let buscada = clave.trim().to_uppercase();
    let Some(f) = tabla.valores.into_iter().find(|f| f.id == buscada) else {
        return error(format!(
            "el sistema «{clave}» no está en la Tabla 11; las claves son como P-4, M-1, PA-2 o D-4"
        ));
    };
    match (f.r, f.omega0, f.cd) {
        (Some(r), Some(omega0), Some(cd)) if r > 0.0 && omega0 > 0.0 && cd > 0.0 => Ok(Sistema {
            id: f.id,
            nombre: f.sistema,
            r,
            omega0,
            cd,
            limites: f.hn,
        }),
        _ => error(format!(
            "la Tabla 11 no da R, Ω0 y Cd para el sistema {} ({}): no se puede calcular con él",
            f.id, f.sistema
        )),
    }
}

impl Sistema {
    pub fn limite_de_altura(&self, categoria: &str) -> LimiteDeAltura {
        match &self.limites[categoria] {
            Value::String(s) if s == "SL" => LimiteDeAltura::SinLimite,
            Value::String(s) if s == "NP" => LimiteDeAltura::NoPermitido,
            Value::Number(n) => n
                .as_f64()
                .map_or(LimiteDeAltura::NoConsta, LimiteDeAltura::Metros),
            _ => LimiteDeAltura::NoConsta,
        }
    }
}

/// Lo que la Tabla 15 da para un SD1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Cu {
    /// El valor de una fila.
    DeFila(f64),
    /// Entre las dos filas: la interpolación lineal que permite la nota al pie.
    Interpolado(f64),
    /// Por debajo de la última fila la tabla no dice nada.
    NoConsta { sd1_minimo: f64 },
}

#[derive(Deserialize)]
struct FilaDeCu {
    #[serde(rename = "SD1")]
    sd1: f64,
    comparacion: String,
    #[serde(rename = "Cu")]
    cu: f64,
}

pub(super) fn cu(sd1: f64) -> Resultado<Cu> {
    let tabla: Valores<FilaDeCu> = leer(TABLA_15, "Tabla 15")?;
    let fila = |comparacion: &str| {
        let hallada = tabla.valores.iter().find(|f| f.comparacion == comparacion);
        hallada.map(|f| (f.sd1, f.cu)).ok_or_else(|| {
            ErrorNucleo::Entrada(format!(
                "la Tabla 15 de datos/machine no trae la fila «SD1 {comparacion}»"
            ))
        })
    };
    let (alto, cu_alto) = fila(">=")?;
    let (bajo, cu_bajo) = fila("=")?;
    if alto <= bajo {
        return error("la Tabla 15 de datos/machine tiene las filas en desorden");
    }
    Ok(if alcanza(sd1, alto) {
        Cu::DeFila(cu_alto)
    } else if (sd1 - bajo).abs() <= IGUAL {
        Cu::DeFila(cu_bajo)
    } else if sd1 > bajo {
        Cu::Interpolado(cu_bajo + (sd1 - bajo) / (alto - bajo) * (cu_alto - cu_bajo))
    } else {
        Cu::NoConsta { sd1_minimo: bajo }
    })
}

/// Una fila de la Tabla 16.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(super) struct FilaDePeriodo {
    pub clave: String,
    pub tipo: String,
    /// «a» si la fila lleva la nota de los pórticos que aportan toda la rigidez.
    pub nota: Option<String>,
    #[serde(rename = "Ct")]
    pub ct: f64,
    pub x: f64,
    sistemas_tabla_11: Vec<String>,
}

/// La fila de la Tabla 16 para un sistema, o por qué no se puede elegir.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum EleccionDePeriodo {
    Declarada(FilaDePeriodo),
    /// El nombre del sistema coincide con una fila sin nota, o con ninguna.
    Deducida(FilaDePeriodo),
    /// El sistema es de pórticos a momento: la nota (a) solo la puede afirmar quien calcula.
    PideDeclarar(FilaDePeriodo),
}

const CLAVE_DE_LOS_DEMAS: &str = "otros";

pub(super) fn fila_de_periodo(
    sistema: &str,
    declarada: Option<&str>,
) -> Resultado<EleccionDePeriodo> {
    let tabla: Valores<FilaDePeriodo> = leer(TABLA_16, "Tabla 16")?;
    let con_clave = |clave: &str| tabla.valores.iter().find(|f| f.clave == clave).cloned();
    if let Some(clave) = declarada {
        return match con_clave(clave.trim()) {
            Some(fila) => Ok(EleccionDePeriodo::Declarada(fila)),
            None => {
                error(format!(
                "«tabla_16» vale «{clave}», que no es una fila de la Tabla 16; las claves son: {}",
                tabla.valores.iter().map(|f| f.clave.as_str()).collect::<Vec<_>>().join(", ")
            ))
            }
        };
    }
    let propia = tabla
        .valores
        .iter()
        .find(|f| f.sistemas_tabla_11.iter().any(|s| s == sistema));
    match propia {
        Some(fila) if fila.nota.is_some() => Ok(EleccionDePeriodo::PideDeclarar(fila.clone())),
        Some(fila) => Ok(EleccionDePeriodo::Deducida(fila.clone())),
        None => match con_clave(CLAVE_DE_LOS_DEMAS) {
            Some(fila) => Ok(EleccionDePeriodo::Deducida(fila)),
            None => error("la Tabla 16 de datos/machine no trae la fila de los demás sistemas"),
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_tabla_3_da_el_factor_de_importancia() {
        // Tabla 3, página 32 del PDF: I 1.00, II 1.00, III 1.25 y IV 1.50.
        for (categoria, ie) in [("I", 1.0), ("ii", 1.0), (" III ", 1.25), ("IV", 1.5)] {
            assert_eq!(importancia(categoria).unwrap().1, ie, "{categoria}");
        }
        assert!(importancia("V")
            .unwrap_err()
            .to_string()
            .contains("Tabla 3"));
    }

    #[test]
    fn la_tabla_11_da_r_omega_y_cd_y_el_limite_de_altura() {
        let s = sistema("m-1").unwrap();
        assert_eq!((s.r, s.omega0, s.cd), (4.5, 2.5, 4.5));
        assert_eq!(s.limite_de_altura("C"), LimiteDeAltura::SinLimite);
        assert_eq!(s.limite_de_altura("D"), LimiteDeAltura::Metros(50.0));
        assert_eq!(s.limite_de_altura("B"), LimiteDeAltura::NoConsta);
        let ordinario = sistema("M-2").unwrap();
        assert_eq!(ordinario.limite_de_altura("D"), LimiteDeAltura::NoPermitido);
    }

    #[test]
    fn un_sistema_desconocido_o_sin_factores_es_un_error() {
        assert!(sistema("Z-9").unwrap_err().to_string().contains("Tabla 11"));
        // La Tabla 11 remite los muros de ductilidad limitada a otro título y no les da R.
        assert!(sistema("M-4").unwrap_err().to_string().contains("no da R"));
    }

    #[test]
    fn la_tabla_15_da_cu_en_sus_filas_interpola_entre_ellas_y_calla_debajo() {
        // Tabla 15, página 74 del PDF: SD1 ≥ 0.3 → 1.4 y SD1 = 0.2 → 1.5.
        assert_eq!(cu(0.36).unwrap(), Cu::DeFila(1.4));
        assert_eq!(cu(0.30).unwrap(), Cu::DeFila(1.4));
        assert_eq!(cu(0.20).unwrap(), Cu::DeFila(1.5));
        // A mitad de camino: 1.5 + (0.25 − 0.20)/(0.30 − 0.20)·(1.4 − 1.5) = 1.45.
        let Cu::Interpolado(medio) = cu(0.25).unwrap() else {
            panic!("entre las filas se interpola");
        };
        assert!((medio - 1.45).abs() < 1e-12, "{medio}");
        assert_eq!(cu(0.15).unwrap(), Cu::NoConsta { sd1_minimo: 0.2 });
    }

    #[test]
    fn la_fila_de_la_tabla_16_se_deduce_solo_cuando_no_depende_de_la_nota_a() {
        // Tabla 16, página 75 del PDF.
        let EleccionDePeriodo::Deducida(muros) = fila_de_periodo("M-1", None).unwrap() else {
            panic!("un sistema de muros va con los demás sistemas");
        };
        assert_eq!((muros.ct, muros.x), (0.0488, 0.75));
        let EleccionDePeriodo::Deducida(excentrico) = fila_de_periodo("PA-1", None).unwrap() else {
            panic!("el arriostramiento excéntrico tiene fila propia y sin nota");
        };
        assert_eq!((excentrico.ct, excentrico.x), (0.0731, 0.75));
        let EleccionDePeriodo::PideDeclarar(porticos) = fila_de_periodo("P-4", None).unwrap()
        else {
            panic!("los pórticos a momento dependen de la nota (a)");
        };
        assert_eq!((porticos.ct, porticos.x), (0.0466, 0.9));
        let EleccionDePeriodo::Declarada(acero) =
            fila_de_periodo("P-1", Some("porticos_acero")).unwrap()
        else {
            panic!("la fila declarada se respeta");
        };
        assert_eq!((acero.ct, acero.x), (0.0724, 0.8));
        let e = fila_de_periodo("P-1", Some("marcos"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("porticos_concreto"), "{e}");
    }
}
