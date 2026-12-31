//! Que las sumas de la lectura cierren, y que un peso neto mayor que el de catálogo tenga
//! explicación.
//!
//! Los dos pesos de Tekla no salen de la misma geometría: `peso_kg` usa el área que trae el
//! catálogo y `peso_neto_kg`, el sólido que Tekla dibuja. En un tubo el catálogo da el área con el
//! espesor de cálculo de la pared (0.93 del nominal) y, si es rectangular, con las esquinas
//! redondeadas; el sólido lleva el espesor nominal y las esquinas vivas. Por eso el neto de un
//! tubo puede superar al de catálogo.

use super::{suma, suma_de_cuentas, Perfil, Placa, Tekla};

/// Los pesos se guardan al gramo: cada fila puede apartarse medio gramo de su valor.
const MEDIO_GRAMO: f64 = 0.0005;
/// Espesor de cálculo de la pared de un tubo frente al nominal, en el catálogo estadounidense.
const ESPESOR_DE_CALCULO: f64 = 0.93;
/// Lo que un perfil laminado puede pesar de más en su sólido: los radios de acuerdo y el
/// redondeo del área del catálogo.
const MARGEN_LAMINADO: f64 = 1.02;
/// Holgura al comparar con el límite, por el redondeo del área del catálogo.
const HOLGURA: f64 = 1.005;
const ACERO_KG_M3: f64 = 7850.0;
const M2_POR_PULGADA2: f64 = 0.000_645_16;
/// Principio del nombre de los tubos rectangulares y redondos del catálogo estadounidense.
const TUBO_RECTANGULAR: &str = "HSS";
const TUBO_REDONDO: &str = "PIPE";
const TIPO_REDONDO: &str = "RO";

/// Un número del nombre de un perfil: «8», «0.375», «3/8» o «1-1/2».
fn medida(texto: &str) -> Option<f64> {
    let fraccion = |t: &str| match t.split_once('/') {
        Some((a, b)) => Some(a.trim().parse::<f64>().ok()? / b.trim().parse::<f64>().ok()?),
        None => t.trim().parse::<f64>().ok(),
    };
    let valor = match texto.split_once('-') {
        Some((entero, resto)) => fraccion(entero)? + fraccion(resto)?,
        None => fraccion(texto)?,
    };
    (valor.is_finite() && valor > 0.0).then_some(valor)
}

/// Área (m²) de un tubo rectangular con el espesor nominal y las esquinas vivas, por su nombre:
/// «HSS8X8X3/8», en pulgadas.
fn area_de_esquinas_vivas(nombre: &str) -> Option<f64> {
    let medidas = nombre.trim().to_uppercase();
    let medidas = medidas.strip_prefix(TUBO_RECTANGULAR)?;
    let partes: Vec<f64> = medidas.split('X').map(medida).collect::<Option<_>>()?;
    let [alto, ancho, espesor] = partes.as_slice() else {
        return None;
    };
    let hueco = (alto - 2.0 * espesor) * (ancho - 2.0 * espesor);
    (hueco > 0.0).then(|| (alto * ancho - hueco) * M2_POR_PULGADA2)
}

/// Hasta cuánto puede el peso neto de una fila superar al de catálogo y tener explicación, como
/// relación entre los dos. En un tubo rectangular sale de su nombre y de su peso por metro.
pub fn exceso_admitido(p: &Perfil) -> f64 {
    let nombre = p
        .perfil
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_uppercase();
    let por_metro = p.peso_kg.zip(p.longitud_m).filter(|(_, l)| *l > 0.0);
    let rectangular = area_de_esquinas_vivas(&nombre)
        .zip(por_metro)
        .map(|(area, (peso, largo))| area * ACERO_KG_M3 / (peso / largo));
    let redondo =
        p.tipo_perfil.as_deref() == Some(TIPO_REDONDO) || nombre.starts_with(TUBO_REDONDO);
    match rectangular {
        Some(relacion) => relacion.max(1.0),
        None if redondo || nombre.starts_with(TUBO_RECTANGULAR) => 1.0 / ESPESOR_DE_CALCULO,
        None => MARGEN_LAMINADO,
    }
}

/// Compara una suma con el total del resumen.
struct Cierre<'a> {
    que: &'a str,
    suma: Option<f64>,
    total: Option<f64>,
    /// Filas sumadas: cada una aporta su medio gramo de redondeo.
    filas: usize,
    decimales: usize,
}

impl Cierre<'_> {
    fn aviso(&self) -> Option<String> {
        let (suma, total) = (self.suma?, self.total?);
        let tolerancia = MEDIO_GRAMO * (self.filas + 1) as f64;
        let (d, que) = (self.decimales, self.que);
        ((suma - total).abs() > tolerancia).then(|| {
            format!("{que} suma {suma:.d$} y el resumen del modelo dice {total:.d$}: no cuadra")
        })
    }
}

/// El peso de todas las piezas; `None` si una lista no se leyó o a una fila le falta el suyo.
fn peso_de_piezas(
    piezas: Option<(&[Perfil], &[Placa])>,
    de_perfil: fn(&Perfil) -> Option<f64>,
    de_placa: fn(&Placa) -> Option<f64>,
) -> Option<f64> {
    let (perfiles, placas) = piezas?;
    let de_perfiles = perfiles.iter().map(de_perfil);
    suma(de_perfiles.chain(placas.iter().map(de_placa)))
}

fn cuenta(n: Option<u64>) -> Option<f64> {
    n.map(|n| n as f64)
}

impl Tekla {
    /// Las sumas que no cierran con el resumen. Una lista sin leer o con un peso que falta no se
    /// comprueba: no hay con qué.
    pub fn descuadres(&self) -> Vec<String> {
        let r = &self.resumen;
        let perfiles = self.perfiles.as_deref();
        let placas = self.placas.as_deref();
        let piezas = perfiles.zip(placas);
        let filas_de_piezas = piezas.map_or(0, |(pf, pl)| pf.len() + pl.len());
        // Con una cantidad que falta no hay total que comparar.
        let cantidad_de_piezas = piezas.and_then(|(pf, pl)| {
            let de_perfiles = pf.iter().map(|p| p.cantidad);
            cuenta(suma_de_cuentas(
                de_perfiles.chain(pl.iter().map(|p| p.cantidad)),
            ))
        });
        let de_lista = |que, suma, total, filas, decimales| Cierre {
            que,
            suma,
            total,
            filas,
            decimales,
        };
        let materiales = self.materiales.as_deref().unwrap_or_default();
        let fases = self.fases.as_deref().unwrap_or_default();
        let conjuntos = self.conjuntos.as_deref().unwrap_or_default();
        let soldaduras = self.soldaduras.as_deref();
        let tornillos = self.tornillos.as_deref();
        let hay = |vacia: bool, valor: Option<f64>| valor.filter(|_| !vacia);
        let cierres = [
            de_lista(
                "El peso de perfiles y placas (kg)",
                peso_de_piezas(piezas, |p| p.peso_kg, |p| p.peso_kg),
                r.peso_kg,
                filas_de_piezas,
                3,
            ),
            de_lista(
                "El peso neto de perfiles y placas (kg)",
                peso_de_piezas(piezas, |p| p.peso_neto_kg, |p| p.peso_neto_kg),
                r.peso_neto_kg,
                filas_de_piezas,
                3,
            ),
            de_lista(
                "La cantidad de perfiles y placas",
                cantidad_de_piezas,
                cuenta(r.piezas),
                0,
                0,
            ),
            de_lista(
                "El peso por material (kg)",
                hay(
                    self.materiales.is_none(),
                    suma(materiales.iter().map(|m| m.peso_kg)),
                ),
                r.peso_kg,
                materiales.len(),
                3,
            ),
            de_lista(
                "El peso por fase (kg)",
                hay(self.fases.is_none(), suma(fases.iter().map(|f| f.peso_kg))),
                r.peso_kg,
                fases.len(),
                3,
            ),
            de_lista(
                "El peso de los conjuntos (kg)",
                hay(
                    self.conjuntos.is_none(),
                    suma(conjuntos.iter().map(|c| c.peso_total_kg)),
                ),
                r.peso_kg,
                conjuntos.len(),
                3,
            ),
            de_lista(
                "La cantidad de conjuntos",
                hay(
                    self.conjuntos.is_none(),
                    cuenta(suma_de_cuentas(conjuntos.iter().map(|c| c.cantidad))),
                ),
                cuenta(r.conjuntos),
                0,
                0,
            ),
            de_lista(
                "La cantidad de soldaduras",
                soldaduras.and_then(|s| cuenta(suma_de_cuentas(s.iter().map(|x| x.cantidad)))),
                cuenta(r.soldaduras),
                0,
                0,
            ),
            de_lista(
                "La cantidad de tornillos",
                tornillos.and_then(|t| cuenta(suma_de_cuentas(t.iter().map(|x| x.cantidad)))),
                cuenta(r.tornillos),
                0,
                0,
            ),
            de_lista(
                "La cantidad de láminas",
                self.planos.as_ref().map(|p| p.len() as f64),
                cuenta(r.planos),
                0,
                0,
            ),
        ];
        cierres.iter().filter_map(Cierre::aviso).collect()
    }

    /// Las listas con una cantidad que falta, o cuya suma no cabe: salen como «—» y su total
    /// tampoco se da.
    pub fn cantidades_sin_total(&self) -> Vec<String> {
        fn de<T>(
            que: &str,
            lista: Option<&[T]>,
            cantidad: fn(&T) -> Option<u64>,
        ) -> Option<String> {
            let lista = lista?;
            let faltan = lista.iter().filter(|x| cantidad(x).is_none()).count();
            if faltan > 0 {
                return Some(format!(
                    "a {faltan} fila(s) de {que} les falta la cantidad: salen como «—», y el total que depende \
                     de ellas también"
                ));
            }
            suma_de_cuentas(lista.iter().map(cantidad))
                .is_none()
                .then(|| format!("la suma de las cantidades de {que} no cabe en un entero: el total sale como «—»"))
        }
        [
            de("perfiles", self.perfiles.as_deref(), |p| p.cantidad),
            de("placas", self.placas.as_deref(), |p| p.cantidad),
            de("materiales", self.materiales.as_deref(), |m| m.cantidad),
            de("fases", self.fases.as_deref(), |f| f.cantidad),
            de("soldaduras", self.soldaduras.as_deref(), |s| s.cantidad),
            de("conjuntos", self.conjuntos.as_deref(), |c| c.cantidad),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Las filas de perfiles cuyo peso neto supera al de catálogo más de lo que su geometría
    /// explica, con su relación y el límite.
    pub fn netos_sin_explicar(&self) -> Vec<String> {
        let perfiles = self.perfiles.as_deref().unwrap_or_default();
        perfiles
            .iter()
            .filter_map(|p| {
                let (neto, bruto) = p.peso_neto_kg.zip(p.peso_kg).filter(|(_, b)| *b > 0.0)?;
                let (relacion, limite) = (neto / bruto, exceso_admitido(p));
                (relacion > limite * HOLGURA).then(|| {
                    format!(
                        "{} ({}): el neto es {:.1} % mayor que el de catálogo y su geometría explica hasta {:.1} %",
                        p.perfil.as_deref().unwrap_or("perfil sin nombre"),
                        p.material.as_deref().unwrap_or("sin material"),
                        (relacion - 1.0) * 100.0,
                        (limite - 1.0) * 100.0
                    )
                })
            })
            .collect()
    }

    /// Cuántas filas de perfiles traen un neto mayor que el de catálogo.
    pub fn netos_mayores(&self) -> usize {
        let perfiles = self.perfiles.as_deref().unwrap_or_default();
        let mayor = |p: &&Perfil| p.peso_neto_kg.zip(p.peso_kg).is_some_and(|(n, b)| n > b);
        perfiles.iter().filter(mayor).count()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_medidas_del_nombre() {
        for (texto, valor) in [("8", 8.0), ("3/8", 0.375), ("0.25", 0.25), ("1-1/2", 1.5)] {
            assert_eq!(medida(texto), Some(valor), "{texto}");
        }
        for texto in ["", "x", "3/0", "-2"] {
            assert_eq!(medida(texto), None, "{texto}");
        }
    }

    #[test]
    fn el_tubo_rectangular_admite_lo_que_dan_su_espesor_y_sus_esquinas() {
        // 6 × 6 × 1/4 con esquinas vivas: 36 − 30.25 = 5.75 in², 29.12 kg/m.
        let tubo = Perfil {
            perfil: Some("HSS6X6X1/4".into()),
            longitud_m: Some(20.0),
            peso_kg: Some(530.8),
            ..Perfil::default()
        };
        let admitido = exceso_admitido(&tubo);
        assert!((admitido - 1.0973).abs() < 0.0005, "{admitido}");
        let redondo = Perfil {
            tipo_perfil: Some("RO".into()),
            ..Perfil::default()
        };
        assert!((exceso_admitido(&redondo) - 1.0 / 0.93).abs() < 1e-12);
        assert_eq!(exceso_admitido(&Perfil::default()), MARGEN_LAMINADO);
    }
}
