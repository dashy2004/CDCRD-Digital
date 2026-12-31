//! Lectura de las tablas de derivas y desplazamientos de la entrada.

use super::super::cadenas::a_texto_mayusculas;
use super::super::numeros::{
    a_flotante, copia, dividir, es_verdadero, flotante_de, malformada, mayor, menor, num,
    num_redondeado, Res,
};
use super::umbrales::Umbrales;
use serde_json::{json, Map, Value};

type Objeto = Map<String, Value>;

/// Dirección de análisis que se infiere del nombre del caso si no se declara.
const DIRECCION_DE_CASO: [(&str, &str); 4] = [("EX", "X"), ("EY", "Y"), ("SX", "X"), ("SY", "Y")];

/// Renglón de deriva cuya dirección coincide con la del caso.
pub(super) struct FilaPiso {
    pub piso: Value,
    pub caso: Value,
    pub direccion: String,
    pub d_max: Value,
    pub d_prom: Value,
    /// Dmax/Dprom (2.10.8.1.13 Ec. 30); `None` si no se puede calcular.
    pub cit: Option<f64>,
    /// Por qué no hay CIT, si no lo hay.
    pub motivo: &'static str,
}

const MOTIVO_SIN_CIT: &str = "deriva maxima/promedio ausente, no finita o promedio no \
     positivo: CIT indefinido (2.10.8.1.13)";
const MOTIVO_CRUZADA: &str = "deriva maxima menor que la promedio: los valores estan \
     intercambiados o mal leidos; CIT indefinido (2.10.8.1.13)";

impl FilaPiso {
    fn base(&self) -> Value {
        json!({
            "piso": self.piso,
            "caso": self.caso,
            "direccion": self.direccion,
            "d_max": self.d_max,
            "d_prom": self.d_prom,
        })
    }

    pub(super) fn a_json(&self) -> Res<Value> {
        let mut fila = self.base();
        match self.cit {
            Some(cit) => fila["CIT"] = num(cit)?,
            None => {
                fila["CIT"] = Value::Null;
                fila["motivo"] = json!(self.motivo);
            }
        }
        Ok(fila)
    }

    fn descartada(&self, motivo: &str) -> Value {
        let mut fila = self.base();
        fila["motivo"] = json!(motivo);
        fila
    }
}

pub(super) struct Derivas {
    pub pisos: Vec<FilaPiso>,
    pub descartados: Vec<Value>,
}

/// Los renglones de una tabla. Python recorre con `for`: una lista se recorre,
/// lo ausente y lo vacío no aportan renglones y cualquier otra cosa es un error.
fn renglones<'a>(entrada: &'a Objeto, clave: &str) -> Res<Vec<&'a Objeto>> {
    let filas: &[Value] = match entrada.get(clave) {
        None => &[],
        Some(Value::Array(filas)) => filas,
        Some(Value::String(texto)) if texto.is_empty() => &[],
        Some(Value::Object(objeto)) if objeto.is_empty() => &[],
        Some(_) => return malformada(format!("{clave} debe ser una lista de renglones")),
    };
    filas
        .iter()
        .map(|fila| match fila.as_object() {
            Some(objeto) => Ok(objeto),
            None => malformada(format!("cada renglon de {clave} debe ser un objeto JSON")),
        })
        .collect()
}

/// La dirección declarada del caso si viene; si no, la que se infiere de su
/// nombre. `None` si no se puede decidir.
fn direccion_del_caso(renglon: &Objeto) -> Res<Option<String>> {
    if let Some(declarada) = renglon.get("direccion_caso").filter(|v| es_verdadero(v)) {
        return a_texto_mayusculas(declarada).map(Some);
    }
    let caso = a_texto_mayusculas(renglon.get("caso").unwrap_or(&Value::Null))?.replace(' ', "");
    Ok(DIRECCION_DE_CASO
        .iter()
        .find(|(nombre, _)| *nombre == caso)
        .map(|(_, d)| (*d).to_owned()))
}

fn direccion_del_resultado(renglon: &Objeto) -> Res<String> {
    match renglon.get("direccion") {
        Some(direccion) => a_texto_mayusculas(direccion),
        None => Ok(String::new()),
    }
}

/// Dmax/Dprom, o el motivo por el que no se puede calcular. Una máxima menor que su promedio
/// no existe: con los valores intercambiados saldría un CIT menor que 1 y un CUMPLE falso.
fn cit(renglon: &Objeto) -> Result<f64, &'static str> {
    let leidos = flotante_de(renglon.get("d_prom")).zip(flotante_de(renglon.get("d_max")));
    let Some((d_prom, d_max)) = leidos else {
        return Err(MOTIVO_SIN_CIT);
    };
    let valido = d_prom.is_finite() && d_max.is_finite() && d_prom > 0.0 && d_max >= 0.0;
    if !valido {
        return Err(MOTIVO_SIN_CIT);
    }
    if d_max < d_prom {
        return Err(MOTIVO_CRUZADA);
    }
    Ok(d_max / d_prom)
}

/// Solo cuentan los renglones cuya dirección coincide con la del caso
/// (2.10.7.2); los cruzados se descartan y se reportan aparte.
pub(super) fn leer_derivas(entrada: &Objeto) -> Res<Derivas> {
    let mut derivas = Derivas {
        pisos: Vec::new(),
        descartados: Vec::new(),
    };
    for renglon in renglones(entrada, "derivas")? {
        let del_caso = direccion_del_caso(renglon)?;
        let mut fila = FilaPiso {
            piso: copia(renglon.get("piso")),
            caso: copia(renglon.get("caso")),
            direccion: direccion_del_resultado(renglon)?,
            d_max: copia(renglon.get("d_max")),
            d_prom: copia(renglon.get("d_prom")),
            cit: None,
            motivo: MOTIVO_SIN_CIT,
        };
        match del_caso {
            None => derivas
                .descartados
                .push(fila.descartada("no se pudo determinar la direccion de analisis del caso")),
            Some(del_caso) if del_caso != fila.direccion => derivas
                .descartados
                .push(fila.descartada("resultado en direccion ortogonal al caso; 2.10.7.2")),
            Some(_) => {
                match cit(renglon) {
                    Ok(valor) => fila.cit = Some(valor),
                    Err(motivo) => fila.motivo = motivo,
                }
                derivas.pisos.push(fila);
            }
        }
    }
    Ok(derivas)
}

/// Factor de amplificación de la torsión accidental, 2.10.8.1.14 Ec. 31:
/// Ax = (dmax / (1.2 dprom))^2, acotado entre el mínimo y el máximo.
fn ax(d_max: f64, d_prom: f64, limites: &Umbrales) -> Res<Option<f64>> {
    if d_prom == 0.0 {
        return Ok(None);
    }
    let base = dividir(d_max, limites.ax_divisor * d_prom)?;
    let cuadrado = base * base;
    if cuadrado.is_infinite() && base.is_finite() {
        return malformada("el cuadrado de dmax/dprom desborda el rango numerico");
    }
    Ok(Some(mayor(limites.ax_min, menor(limites.ax_max, cuadrado))))
}

/// Mayor Ax por dirección, en el orden en que aparece cada dirección.
pub(super) fn leer_ax(entrada: &Objeto, limites: &Umbrales) -> Res<Objeto> {
    let mut por_direccion = Objeto::new();
    for renglon in renglones(entrada, "desplazamientos")? {
        let Some(del_caso) = direccion_del_caso(renglon)? else {
            continue;
        };
        if direccion_del_resultado(renglon)? != del_caso {
            continue;
        }
        let numero = |clave: &str| match renglon.get(clave).map(a_flotante) {
            Some(Some(valor)) => Ok(valor),
            _ => malformada(format!("{clave} de desplazamientos ausente o no numerico")),
        };
        let Some(valor) = ax(numero("d_max")?, numero("d_prom")?, limites)? else {
            continue;
        };
        let previo = por_direccion.get(&del_caso).and_then(|v| v["Ax"].as_f64());
        if previo.is_none_or(|previo| valor > previo) {
            por_direccion.insert(
                del_caso,
                json!({
                    "Ax": num_redondeado(valor, 3)?,
                    "piso": copia(renglon.get("piso")),
                    "caso": copia(renglon.get("caso")),
                    "clausula": "CDCRD T2 2.10.8.1.14 Ec. 31",
                }),
            );
        }
    }
    Ok(por_direccion)
}
