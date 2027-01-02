//! Lo que fija el sitio y el sistema antes de mirar el modelo: el espectro de diseño, Ie, R, Ω0,
//! Cd, la categoría de diseño sísmico y el factor de redundancia.

use serde::Serialize;

use super::entrada::{Proyecto, SitioDeclarado};
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::tablas::{self, LimiteDeAltura, Sistema};
use crate::sitio::{
    categorias, factores, parametros, ubicar, ClaseSitio, Codigo, Parametros, Punto, Ubicacion,
};
use crate::Resultado;

const MAPAS: Cita = cita("2.9.4.2", "Figuras 4 y 5", 46);
const FACTORES_DE_SITIO: Cita = cita("2.9.2", "Tablas 7 y 8", 44);
const ACELERACIONES: Cita = cita("2.9.4.4", "ecuaciones 7 a 10", 46);
const CATEGORIA: Cita = cita("2.9.5", "Tablas 9 y 10", 49);
const IMPORTANCIA: Cita = cita("2.5.1.2", "Tabla 3", 32);
const SISTEMAS: Cita = cita("2.10.2", "Tabla 11", 54);
const RHO_UNO: Cita = cita("2.10.5.1.1", "", 70);
const RHO_EVALUADO: Cita = cita("2.10.5.1.2", "", 70);

/// Categoría en que 2.10.5.1.1 permite ρ = 1.0 sin más.
const CATEGORIA_SIN_REDUNDANCIA: &str = "C";
const RHO_POR_OMISION: f64 = 1.3;
const ORIGEN_DEL_MAPA: &str = "leído de las Figuras 4 y 5 en la latitud y la longitud del proyecto";

/// El espectro de diseño del sitio, con las aceleraciones que rigen.
#[derive(Debug, Clone, Serialize)]
pub struct Sitio {
    pub clase_sitio: &'static str,
    pub ubicacion: Ubicacion,
    /// Aceleraciones de referencia usadas, en g: las del mapa o las adoptadas.
    pub ss: f64,
    pub s1: f64,
    pub fa: f64,
    pub fv: f64,
    #[serde(flatten)]
    pub parametros: Parametros,
    pub pasos: Vec<Paso>,
}

pub(super) fn sitio(declarado: &SitioDeclarado, r: &mut Registro) -> Resultado<Sitio> {
    let clase = ClaseSitio::leer(&declarado.clase)?;
    let ubicacion = ubicar(Punto {
        lat: declarado.lat,
        lon: declarado.lon,
    })?;
    r.avisos.extend(ubicacion.avisos.iter().cloned());
    let regir = |r: &mut Registro, dato: &str, mapa: f64, adopcion| {
        let valor = r.adoptar(dato, "g", Some(mapa), ORIGEN_DEL_MAPA, adopcion);
        valor.unwrap_or(mapa)
    };
    let ss = regir(r, "Ss", ubicacion.ss_mapa, declarado.ss.as_ref());
    let s1 = regir(r, "S1", ubicacion.s1_mapa, declarado.s1.as_ref());
    let (fa, fv) = factores(Codigo::Cdcrd, clase, ss, s1)?;
    let p = parametros(ss, s1, fa, fv, ubicacion.campo_cercano);
    let pasos = pasos_del_sitio(&ubicacion, clase, [ss, s1, fa, fv], &p);
    Ok(Sitio {
        clase_sitio: clase.letra(),
        ubicacion,
        ss,
        s1,
        fa,
        fv,
        parametros: p,
        pasos,
    })
}

fn pasos_del_sitio(u: &Ubicacion, clase: ClaseSitio, datos: [f64; 4], p: &Parametros) -> Vec<Paso> {
    let [ss, s1, fa, fv] = datos;
    let letra = clase.letra();
    let (fraccion, texto) = if u.campo_cercano {
        (1.0, "1")
    } else {
        (2.0 / 3.0, "2/3")
    };
    let del_mapa = |valor: f64, mapa: f64| {
        if valor == mapa {
            format!("mapa: {} g", n(mapa))
        } else {
            format!("adoptado {} g; el mapa da {} g", n(valor), n(mapa))
        }
    };
    vec![
        paso(
            "Ss",
            "Ss, del mapa",
            del_mapa(ss, u.ss_mapa),
            ss,
            "g",
            MAPAS,
        ),
        paso(
            "S1",
            "S1, del mapa",
            del_mapa(s1, u.s1_mapa),
            s1,
            "g",
            MAPAS,
        ),
        paso(
            "Fa",
            "Fa, de la Tabla 7",
            format!("clase de sitio {letra}, Ss = {} g", n(ss)),
            fa,
            "",
            FACTORES_DE_SITIO,
        ),
        paso(
            "Fv",
            "Fv, de la Tabla 8",
            format!("clase de sitio {letra}, S1 = {} g", n(s1)),
            fv,
            "",
            FACTORES_DE_SITIO,
        ),
        paso(
            "SDS",
            &format!("SDS = {texto}·Fa·Ss"),
            format!("{texto} × {} × {}", n(fa), n(ss)),
            fraccion * fa * ss,
            "g",
            ACELERACIONES,
        ),
        paso(
            "SD1",
            &format!("SD1 = {texto}·Fv·S1"),
            format!("{texto} × {} × {}", n(fv), n(s1)),
            fraccion * fv * s1,
            "g",
            ACELERACIONES,
        ),
        paso(
            "Ts",
            "Ts = SD1/SDS",
            format!("{} / {}", n(p.sd1), n(p.sds)),
            p.ts,
            "s",
            cita("2.9.4.5", "", 47),
        ),
    ]
}

/// Los factores del proyecto que no dependen del modelo.
#[derive(Debug, Clone, Serialize)]
pub struct Diseno {
    pub categoria_de_riesgo: String,
    pub ie: f64,
    pub sistema: String,
    pub sistema_nombre: String,
    pub r: f64,
    pub omega0: f64,
    pub cd: f64,
    /// `None` si las Tablas 9 y 10 no la dan para este sitio.
    pub categoria_de_diseno_sismico: Option<String>,
    /// Factor de redundancia; el mismo en las dos direcciones mientras no se evalúe cada una.
    /// `None` si el Código no lo fija para la categoría y el proyecto no lo declara.
    pub rho: Option<f64>,
    pub rho_origen: String,
    pub citas: Vec<Cita>,
}

pub(super) fn diseno(p: &Proyecto, s: &Sitio, r: &mut Registro) -> Resultado<(Diseno, Sistema)> {
    let (riesgo, ie) = tablas::importancia(&p.categoria_de_riesgo)?;
    let sistema = tablas::sistema(&p.sistema)?;
    let categoria = categoria_de_diseno(&riesgo, s, r);
    let (rho, rho_origen) = redundancia(p, categoria.as_deref(), r);
    let diseno = Diseno {
        categoria_de_riesgo: riesgo,
        ie,
        sistema: sistema.id.clone(),
        sistema_nombre: sistema.nombre.clone(),
        r: sistema.r,
        omega0: sistema.omega0,
        cd: sistema.cd,
        categoria_de_diseno_sismico: categoria,
        rho,
        rho_origen,
        citas: vec![IMPORTANCIA, SISTEMAS, CATEGORIA, RHO_UNO, RHO_EVALUADO],
    };
    Ok((diseno, sistema))
}

fn categoria_de_diseno(riesgo: &str, s: &Sitio, r: &mut Registro) -> Option<String> {
    let c = categorias(s.parametros.sds, s.parametros.sd1, s.s1);
    let letra = if riesgo == "IV" {
        c.riesgo_iv
    } else {
        c.riesgo_i_ii_iii
    };
    if letra.len() == 1 && letra.chars().all(|l| ('A'..='F').contains(&l)) {
        return Some(letra);
    }
    r.falta(
        "categoría de diseño sísmico",
        format!(
            "las Tablas 9 y 10 no dan categoría para SDS = {} g y SD1 = {} g",
            n(s.parametros.sds),
            n(s.parametros.sd1)
        ),
        "CDCRD 2.9.5, Tablas 9 y 10",
    )
}

fn redundancia(p: &Proyecto, categoria: Option<&str>, r: &mut Registro) -> (Option<f64>, String) {
    let (deducido, origen) = match categoria {
        Some(CATEGORIA_SIN_REDUNDANCIA) => (
            Some(1.0),
            "ρ = 1.0: categoría de diseño sísmico C (2.10.5.1.1, caso 1)".to_owned(),
        ),
        Some("D" | "E" | "F") => (
            Some(RHO_POR_OMISION),
            "ρ = 1.3: es el valor de 2.10.5.1.2 mientras no se demuestre que se cumple alguna de \
             sus dos condiciones; el libro de ETABS no permite comprobarlas"
                .to_owned(),
        ),
        Some(_) => (
            None,
            "el Código no dice qué ρ corresponde a las categorías de diseño sísmico A y B: \
             2.10.5.1.1 solo exime a la C, y 2.10.5.1.2 da 1.3 sin nombrar categoría"
                .to_owned(),
        ),
        None => (
            None,
            "sin categoría de diseño sísmico no se puede asignar ρ".to_owned(),
        ),
    };
    if let Some(adopcion) = &p.redundancia {
        let rho = r.adoptar("ρ", "", deducido, &origen, Some(adopcion));
        let declarado = format!(
            "ρ = {}, declarado: {}",
            n(adopcion.valor),
            adopcion.motivo.trim()
        );
        return (rho, declarado);
    }
    if deducido.is_none() && categoria.is_some() {
        let _: Option<()> = r.falta(
            "factor de redundancia ρ",
            origen.clone(),
            "«redundancia» en el proyecto, 1.0 o 1.3, con su motivo",
        );
    }
    (deducido, origen)
}

/// Avisa si la Tabla 11 no permite el sistema, o esa altura, en la categoría del proyecto.
pub(super) fn revisar_altura(
    sistema: &Sistema,
    categoria: Option<&str>,
    hn: f64,
    r: &mut Registro,
) {
    let Some(categoria) = categoria else {
        return;
    };
    match sistema.limite_de_altura(categoria) {
        LimiteDeAltura::NoPermitido => r.avisar(format!(
            "La Tabla 11 no permite el sistema {} en la categoría de diseño sísmico {categoria} \
             (2.10.2, p. 54 del PDF).",
            sistema.id
        )),
        LimiteDeAltura::Metros(limite) if hn > limite => r.avisar(format!(
            "La altura sísmica, {} m, pasa del límite de {} m que la Tabla 11 da al sistema {} en \
             la categoría de diseño sísmico {categoria} (2.10.2, p. 54 del PDF).",
            n(hn),
            n(limite),
            sistema.id
        )),
        LimiteDeAltura::Metros(_) | LimiteDeAltura::SinLimite | LimiteDeAltura::NoConsta => {}
    }
}
