//! Lectura y validación de la entrada. Se rechaza lo ausente, lo que no es un número finito,
//! los signos imposibles y lo que por su tamaño viene casi seguro en otra unidad.

use super::super::numeros::{a_flotante, malformada, menor, Res};
use super::Objeto;
use serde_json::Value;

// Valores por omisión de la entrada, los mismos del motor en Python.
const RECUBRIMIENTO_M: f64 = 0.075;
const DB_ZAPATA_M: f64 = 0.016;
const GAMMA_HORMIGON_KN_M3: f64 = 23.536;
const DB_COLUMNA_M: f64 = 0.01905;
/// Tope de raíz(f'c) en cortante, MPa: CDCRD T5 5.6.9.12, p. 351, y 5.6.10.10, p. 358.
const RAIZ_FC_MAX: f64 = 8.3;

/// Límites de cordura en kN, m y MPa, no de norma: detectan mm, kg/cm² o kg/m³, pero no
/// cargas en toneladas.
const RANGOS: [(&str, f64, f64); 12] = [
    ("B", 0.1, 100.0),
    ("L", 0.1, 100.0),
    ("h", 0.05, 10.0),
    ("recubrimiento", 0.0, 0.5),
    ("db", 0.005, 0.06),
    ("db_columna", 0.005, 0.06),
    ("cx", 0.05, 10.0),
    ("cy", 0.05, 10.0),
    ("fc", 10.0, 100.0),
    ("fy", 200.0, 1000.0),
    ("gamma_hormigon", 10.0, 40.0),
    ("sigma_adm", 10.0, 20000.0),
];
/// Cargas en kN, momentos en kN·m y acero en mm².
const RANGO_CARGA: (f64, f64) = (-1e7, 1e7);

/// Dirección de la zapata: X es la de B, cx y My; Y, la de L, cy y Mx.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Eje {
    X,
    Y,
}

impl Eje {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
        }
    }
}

/// Posición de la columna en la zapata.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Posicion {
    Interior,
    Borde,
    Esquina,
}

#[derive(Clone, Copy, PartialEq)]
enum Signo {
    Positivo,
    NoNegativo,
    Libre,
}

/// Entrada ya validada, más las magnitudes que comparten los chequeos.
pub(super) struct Zapata<'a> {
    pub suelo: &'a Objeto,
    pub cargas: &'a Objeto,
    pub b: f64,
    pub l: f64,
    pub h: f64,
    pub cx: f64,
    pub cy: f64,
    pub fc: f64,
    pub fy: f64,
    pub db_columna: f64,
    pub sigma_adm: f64,
    pub p_serv: f64,
    pub pu: f64,
    /// Puede ser tracción.
    pub p_serv_sismo: Option<f64>,
    pub mx_serv: f64,
    pub my_serv: f64,
    pub mx_serv_sismo: f64,
    pub my_serv_sismo: f64,
    pub mux: f64,
    pub muy: f64,
    as_provisto_x: Option<f64>,
    as_provisto_y: Option<f64>,
    pub capa_inferior: Option<Eje>,
    pub d_x: f64,
    pub d_y: f64,
    /// Punzonamiento: promedio de las dos capas, CDCRD T5 5.6.10.8 y ACI 318-19 22.6.2.1.
    pub d: f64,
    pub raiz_fc: f64,
    /// `None` si no se reconoce.
    pub posicion: Option<Posicion>,
    pub borde_perpendicular_a: Option<Eje>,
    pub area: f64,
    /// Módulos de sección para My (con B) y para Mx (con L).
    pub sx: f64,
    pub sy: f64,
    pub peso_propio: f64,
}

impl Zapata<'_> {
    pub fn as_provisto(&self, eje: Eje) -> Option<f64> {
        match eje {
            Eje::X => self.as_provisto_x,
            Eje::Y => self.as_provisto_y,
        }
    }

    /// Lado de la zapata y de la columna en `eje`, ancho perpendicular y peralte de su capa.
    pub fn direccion(&self, eje: Eje) -> (f64, f64, f64, f64) {
        match eje {
            Eje::X => (self.b, self.cx, self.l, self.d_x),
            Eje::Y => (self.l, self.cy, self.b, self.d_y),
        }
    }
}

fn numero_con(objeto: &Objeto, clave: &str, omision: Option<f64>, signo: Signo) -> Res<f64> {
    let n = match (objeto.get(clave), omision) {
        (None, Some(valor)) => valor,
        (None | Some(Value::Null), _) => return malformada(format!("falta {clave}")),
        (Some(valor), _) => a_flotante(valor).unwrap_or(f64::NAN),
    };
    if !n.is_finite() {
        return malformada(format!("{clave} no es un numero finito"));
    }
    if signo == Signo::Positivo && n <= 0.0 {
        return malformada(format!("{clave} debe ser mayor que cero"));
    }
    if signo == Signo::NoNegativo && n < 0.0 {
        return malformada(format!("{clave} no puede ser negativo"));
    }
    let (minimo, maximo) = RANGOS
        .iter()
        .find(|(nombre, ..)| *nombre == clave)
        .map_or(RANGO_CARGA, |(_, a, b)| (*a, *b));
    if !(minimo..=maximo).contains(&n) {
        return malformada(format!(
            "{clave} = {} esta fuera de {} a {}: revise las unidades (kN, m, MPa)",
            formato_g(n),
            formato_g(minimo),
            formato_g(maximo)
        ));
    }
    Ok(n)
}

fn numero(objeto: &Objeto, clave: &str) -> Res<f64> {
    numero_con(objeto, clave, None, Signo::Positivo)
}

/// Dato que puede faltar o ser nulo.
fn opcional(objeto: &Objeto, clave: &str, signo: Signo) -> Res<Option<f64>> {
    match objeto.get(clave) {
        None | Some(Value::Null) => Ok(None),
        Some(_) => numero_con(objeto, clave, None, signo).map(Some),
    }
}

/// Momento con su signo; ausente o nulo cuenta como cero.
fn momento(cargas: &Objeto, clave: &str) -> Res<f64> {
    Ok(opcional(cargas, clave, Signo::Libre)?.unwrap_or(0.0))
}

fn eje(objeto: &Objeto, clave: &str) -> Res<Option<Eje>> {
    match objeto.get(clave) {
        None | Some(Value::Null) => Ok(None),
        Some(v) if v == "X" => Ok(Some(Eje::X)),
        Some(v) if v == "Y" => Ok(Some(Eje::Y)),
        Some(_) => malformada(format!("{clave} debe ser \"X\" o \"Y\"")),
    }
}

fn posicion(columna: &Objeto) -> Option<Posicion> {
    match columna.get("posicion") {
        None => Some(Posicion::Interior),
        Some(v) if v == "interior" => Some(Posicion::Interior),
        Some(v) if v == "borde" => Some(Posicion::Borde),
        Some(v) if v == "esquina" => Some(Posicion::Esquina),
        Some(_) => None,
    }
}

// El orden de las lecturas es el del Python: decide qué error se informa primero.
pub(super) fn leer(entrada: &Value) -> Res<Zapata<'_>> {
    if !entrada.is_object() {
        return malformada("la entrada debe ser un objeto JSON");
    }
    let seccion = |clave: &str| match entrada.get(clave) {
        Some(Value::Object(objeto)) => Ok(objeto),
        _ => malformada(format!("falta {clave} o no es un objeto JSON")),
    };
    let (zapata, columna) = (seccion("zapata")?, seccion("columna")?);
    let (materiales, suelo) = (seccion("materiales")?, seccion("suelo")?);
    let cargas = seccion("cargas")?;

    let b = numero(zapata, "B")?;
    let l = numero(zapata, "L")?;
    let h = numero(zapata, "h")?;
    let cx = numero(columna, "cx")?;
    let cy = numero(columna, "cy")?;
    let fc = numero(materiales, "fc")?;
    let fy = numero(materiales, "fy")?;
    let con_omision =
        |objeto, clave, valor| numero_con(objeto, clave, Some(valor), Signo::Positivo);
    let gamma = con_omision(materiales, "gamma_hormigon", GAMMA_HORMIGON_KN_M3)?;
    let db_columna = con_omision(materiales, "db_columna", DB_COLUMNA_M)?;
    let sigma_adm = numero(suelo, "sigma_adm")?;
    let p_serv = numero(cargas, "P_serv")?;
    let pu = numero(cargas, "Pu")?;
    let p_serv_sismo = opcional(cargas, "P_serv_sismo", Signo::Libre)?;
    let mx_serv = momento(cargas, "Mx_serv")?;
    let my_serv = momento(cargas, "My_serv")?;
    let mx_serv_sismo = momento(cargas, "Mx_serv_sismo")?;
    let my_serv_sismo = momento(cargas, "My_serv_sismo")?;
    let mux = momento(cargas, "Mux")?;
    let muy = momento(cargas, "Muy")?;
    let as_provisto_x = opcional(zapata, "As_provisto_X_mm2", Signo::NoNegativo)?;
    let as_provisto_y = opcional(zapata, "As_provisto_Y_mm2", Signo::NoNegativo)?;

    let db = con_omision(zapata, "db", DB_ZAPATA_M)?;
    let recubrimiento = numero_con(
        zapata,
        "recubrimiento",
        Some(RECUBRIMIENTO_M),
        Signo::NoNegativo,
    )?;
    let abajo = h - recubrimiento - db / 2.0;
    let arriba = abajo - db;
    if arriba <= 0.0 {
        return malformada(
            "el peralte efectivo de la capa de arriba, h - recubrimiento - 1.5 db, no es positivo",
        );
    }
    let capa_inferior = eje(zapata, "capa_inferior")?;
    // Sin declarar la capa, las dos direcciones usan el peralte menor.
    let peralte = |e: Eje| {
        if capa_inferior == Some(e) {
            abajo
        } else {
            arriba
        }
    };
    if cx > b || cy > l {
        return malformada("la columna (cx, cy) es mayor que la zapata (B, L)");
    }
    let borde_perpendicular_a = eje(columna, "borde_perpendicular_a")?;
    let area = b * l;
    Ok(Zapata {
        suelo,
        cargas,
        b,
        l,
        h,
        cx,
        cy,
        fc,
        fy,
        db_columna,
        sigma_adm,
        p_serv,
        pu,
        p_serv_sismo,
        mx_serv,
        my_serv,
        mx_serv_sismo,
        my_serv_sismo,
        mux,
        muy,
        as_provisto_x,
        as_provisto_y,
        capa_inferior,
        d_x: peralte(Eje::X),
        d_y: peralte(Eje::Y),
        d: (abajo + arriba) / 2.0,
        raiz_fc: menor(fc.sqrt(), RAIZ_FC_MAX),
        posicion: posicion(columna),
        borde_perpendicular_a,
        area,
        sx: l * b * b / 6.0,
        sy: b * l * l / 6.0,
        peso_propio: area * h * gamma,
    })
}

/// `"%g" % x` de Python: seis cifras significativas, sin ceros sobrantes.
fn formato_g(x: f64) -> String {
    const CIFRAS: i32 = 6;
    let sin_ceros = |t: &str| match t.contains('.') {
        true => t.trim_end_matches('0').trim_end_matches('.').to_owned(),
        false => t.to_owned(),
    };
    let cientifico = format!("{x:.5e}");
    let Some((mantisa, exponente)) = cientifico.split_once('e') else {
        return cientifico;
    };
    let e: i32 = exponente.parse().unwrap_or(0);
    if (-4..CIFRAS).contains(&e) {
        let decimales = usize::try_from(CIFRAS - 1 - e).unwrap_or(0);
        return sin_ceros(&format!("{x:.decimales$}"));
    }
    let signo = if e < 0 { '-' } else { '+' };
    format!("{}e{signo}{:02}", sin_ceros(mantisa), e.abs())
}

#[cfg(test)]
mod pruebas {
    use super::formato_g;

    #[test]
    fn formato_g_escribe_como_python() {
        for (x, texto) in [
            (0.0, "0"),
            (0.1, "0.1"),
            (2200.0, "2200"),
            (-3.0, "-3"),
            (0.00012345678, "0.000123457"),
            (0.00001, "1e-05"),
            (999_999.5, "1e+06"),
            (123_456.0, "123456"),
            (1e7, "1e+07"),
            (-12_345_678.0, "-1.23457e+07"),
        ] {
            assert_eq!(formato_g(x), texto);
        }
    }
}
