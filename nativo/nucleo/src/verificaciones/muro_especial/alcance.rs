//! Lo que se decide antes de los chequeos de norma: si el muro entra en el alcance, si las
//! fuerzas son las de la sección crítica, el concreto mínimo y los avisos del resultado.

use super::super::numeros::{mayor, num, Res};
use super::calculo::{no_mayor, FC_MAX_CORTANTE};
use super::coherencia::cuantias_holgadas;
use super::cortante::DatosCortante;
use super::entrada_seccion::TOLERANCIA_COTA;
use super::filas::{clausula, fila, incompleto, Geometria, CUMPLE};
use super::formato::{f, g, g_con};
use super::lectura::Objeto;
use super::modelo::Modelo;
use super::seccion::alfa_sh as alfa_sh_de_ala;
use super::tipos::{Entrada, Metodo};
use serde_json::{json, Value};

/// Motivos por los que el muro cae fuera de lo que se revisa (Tabla R18.10.1).
pub(super) fn fuera_de_alcance(v: &Entrada, k: &Geometria) -> Vec<String> {
    let (a, mut motivos) = (&v.alcance, Vec::new());
    let declaradas = [
        (
            "vaciado_en_sitio",
            a.vaciado_en_sitio,
            false,
            "muro prefabricado: rige ademas 18.11",
        ),
        (
            "vigas_de_acople",
            a.vigas_de_acople,
            true,
            "muro con vigas de acople: faltan 18.10.7 y 18.10.9",
        ),
    ];
    for (clave, valor, fuera, texto) in declaradas {
        match valor {
            None => motivos.push(format!("declare alcance.{clave}")),
            Some(valor) if valor == fuera => motivos.push(texto.to_owned()),
            Some(_) => {}
        }
    }
    match a.seccion_rectangular {
        None => motivos.push("declare alcance.seccion_rectangular".to_owned()),
        Some(false) if !v.con_ala() => motivos.push(
            "muro con alas o de seccion no rectangular: declare seccion.ala_1 o seccion.ala_2 \
             para el ancho efectivo (18.10.5.2)"
                .to_owned(),
        ),
        Some(_) => {}
    }
    for (numero, detalle) in v.borde.bordes() {
        let con_ala = numero.is_some_and(|n| v.alas[n - 1].is_some());
        let b = detalle.elemento.as_ref().and_then(|el| el.b);
        if b.is_some_and(|b| !con_ala && !no_mayor(b, v.bw)) {
            motivos.push(
                "borde.elemento.b es mayor que bw: es un muro con bulbos; declarelo como ala"
                    .to_owned(),
            );
        }
    }
    if k.razon_segmento >= 2.0 && no_mayor(v.lw / v.bw, 6.0) {
        motivos.push(format!(
            "hw/lw = {} >= 2 y lw/bw = {} <= 6: es un machon de muro y rige 18.10.8",
            g_con(k.razon_segmento, 3),
            g_con(v.lw / v.bw, 3)
        ));
    }
    motivos
}

/// Las fuerzas de la sección crítica se toman donde arranca el muro, no en la planta de
/// encima.
pub(super) fn cota(v: &Entrada) -> Res<Objeto> {
    let nombre = "Cota de la seccion critica";
    let clausula = clausula(
        "capitulo 2 (hwcs), p. 21; 18.10.6.2 y R18.10.6.2, p. 356; Fig. R18.10.3.3, p. 352",
    );
    let valor = |x: Option<f64>| x.map_or(Ok(Value::Null), num);
    let (demanda, capacidad) = (valor(v.cota_critica)?, valor(v.cota_arranque)?);
    let (Some(cota), Some(arranque)) = (v.cota_critica, v.cota_arranque) else {
        return Ok(incompleto(
            nombre,
            demanda,
            capacidad,
            "m",
            &clausula,
            "Declare muro.cota_arranque (donde arranca el muro: la cara de la cimentacion) y \
             seccion_critica.cota (donde se tomaron Mu, Vu y Pu).",
        ));
    };
    if !no_mayor((cota - arranque).abs(), TOLERANCIA_COTA) {
        let motivo = format!(
            "Mu, Vu y Pu se tomaron en la cota {} m y el muro arranca en {} m: no es la seccion \
             critica. Tome las fuerzas en el arranque; para revisar ademas una seccion mas alta, \
             declare `nivel`.",
            g(cota),
            g(arranque)
        );
        return Ok(incompleto(
            nombre, demanda, capacidad, "m", &clausula, &motivo,
        ));
    }
    let fila = json!({
        "chequeo": nombre,
        "demanda": demanda,
        "capacidad": capacidad,
        "unidad": "m",
        "ratio": null,
        "estado": CUMPLE,
        "clausula": clausula,
    });
    Ok(match fila {
        Value::Object(fila) => fila,
        _ => Objeto::new(),
    })
}

/// 18.10.4.4: con ala en los dos extremos, la de menor bcf tcf; con una sola o sin ala, 1.0.
pub(super) fn alfa_sh(k: &Geometria, m: &Modelo) -> f64 {
    let [Some(primera), Some(segunda)] = m.alas else {
        return 1.0;
    };
    let ala = if segunda.vuelo * segunda.tf < primera.vuelo * primera.tf {
        segunda
    } else {
        primera
    };
    alfa_sh_de_ala(k.bw, ala.vuelo, ala.tf, k.acv)
}

/// CDCRD T5 5.3.6, Tabla 1: 21 MPa, y 35 MPa en muros especiales con acero grado 690.
pub(super) fn materiales(v: &Entrada) -> Res<Objeto> {
    let minimo = if mayor(v.fy, v.fyt) > 550.0 {
        35.0
    } else {
        21.0
    };
    let clausula = "CDCRD T5 5.3.6, Tabla 1, p. 312";
    fila(
        "Resistencia minima del concreto",
        minimo,
        v.fc,
        "MPa",
        clausula,
    )
}

/// Avisos de lo que se supuso o se corrigió al calcular.
pub(super) fn avisos(v: &Entrada, d: &DatosCortante) -> Vec<String> {
    let mut avisos = Vec::new();
    if v.fc > FC_MAX_CORTANTE {
        avisos.push(
            "f'c supera 85 MPa: en cortante se usa raiz(85) (ACI 318-25 18.10.4.1, p. 354)."
                .to_owned(),
        );
    }
    if v.fuerzas.pu_min.is_some_and(|pu_min| pu_min < 0.0) {
        avisos.push(
            "Traccion axial neta: alfa_c se reduce con 0.17 (1 + Nu/(3.5 Ag)). La edicion SI de \
             ACI 318-25 imprime 2 en vez de 0.17 en la Ec. 11.5.4.4 (p. 184); CDCRD T5 \
             5.11.12.6.4 (p. 421) da 0.17."
                .to_owned(),
        );
    }
    if let (Some(hn_pies), Some(dinamico)) = (d.hn_pies, d.omega_dinamico) {
        if dinamico > 1.0 {
            avisos.push(format!(
                "La amplificacion dinamica usa hn en pies ({}), como pide ACI 318-25 tambien en \
                 la edicion SI (Tabla 18.10.3.3.3, p. 352; capitulo 2, p. 21).",
                f(hn_pies, 2)
            ));
        }
    }
    if v.cortante.conjunto.is_none() {
        avisos.push(
            "Sin cortante.conjunto, el tope de Vn es 0.66 raiz(f'c) Acv, el de un muro que \
             resiste solo (ACI 318-25 18.10.4.4, p. 354; CDCRD T5 5.11.12.6.2, p. 421)."
                .to_owned(),
        );
    }
    if v.borde.metodo == Some(Metodo::Desplazamiento) && v.nivel.is_none() {
        avisos.push(
            "La Ec. 18.10.6.2b sale impresa con un signo menos de mas; se usa (1/100)(4 - \
             (1/50)(lw/b)(c/b) - Ve/(0.66 raiz(f'c) Acv)), como en ACI 318-19 y en R18.10.6.2."
                .to_owned(),
        );
    }
    if let Some(nivel) = &v.nivel {
        avisos.push(format!(
            "Se revisa la seccion de la cota {} m, {} m sobre el arranque: muro, refuerzo, \
             cortante y fuerzas son los de ese nivel. La seccion critica se revisa aparte, sin \
             `nivel`.",
            g(nivel.cota),
            g(nivel.altura)
        ));
    }
    let del_cortante = [&d.aviso_mn, &d.aviso_contraste];
    avisos.extend(del_cortante.into_iter().flatten().cloned());
    avisos.extend(cuantias_holgadas(v));
    avisos
}
