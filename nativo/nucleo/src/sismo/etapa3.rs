//! Diafragma de los niveles con losa e irregularidades de 2.10.4: reúne lo que sale de la
//! geometría (H-2 a H-5, V-3 y V-4), lo que sale del giro ya calculado (H-1), la rigidez de
//! cada piso (V-1 y V-2) y lo que declara el proyecto, y da lo que el Código exige por ello.
//! No cambia el giro ni las derivas: los lee.

use super::comprobaciones::Comprobacion;
use super::consecuencias;
use super::diafragma::{self, ClaseDeSistema, Condiciones};
use super::entrada::Proyecto;
use super::etapa2::GiroYDerivas;
use super::irreg_altura::{de_masa, geometrica, piso_debil, piso_suave};
use super::irreg_desfase::{desfases, Contexto};
use super::irreg_entrante::h2;
use super::irreg_planta::{h1, h3, h5};
use super::irregularidades::{Irregularidades, HAY};
use super::parametros::Diseno;
use super::pasos::Registro;
use super::peso::Nivel;
use super::planta::Geometria;
use super::rigidez::rigideces;
use super::torsion::unico;
use super::Direccion;
use crate::bloques::{Papel, Papeles};
use crate::etabs::{Etabs, Sismica};
use crate::verificaciones::umbrales_verticales;

pub(super) struct Entrada<'a> {
    pub p: &'a Proyecto,
    pub e: &'a Etabs,
    pub g: &'a Sismica,
    pub papeles: &'a Papeles,
    pub diseno: &'a Diseno,
    pub niveles: &'a [Nivel],
    pub giro_y_derivas: &'a GiroYDerivas,
}

pub(super) fn calcular(en: &Entrada, r: &mut Registro) -> (Irregularidades, Vec<Comprobacion>) {
    let umbrales = match umbrales_verticales() {
        Ok(umbrales) => umbrales,
        Err(causa) => {
            let _: Option<()> = r.falta(
                "irregularidades",
                format!("la Tabla 14 de datos/machine no se pudo leer: {causa}"),
                "datos/machine/irregularidades_verticales.json",
            );
            return (Irregularidades::default(), Vec::new());
        }
    };
    // La geometría ya dejó sus faltas en la etapa anterior: aquí se rehace sin repetirlas.
    let acepta_vigas = en.p.planta_por_vigas.is_some();
    let geo = Geometria::de(en.e, en.g, acepta_vigas, &mut Registro::default());
    let categoria = en.diseno.categoria_de_diseno_sismico.as_deref();
    let sistema = ClaseDeSistema::de(&en.diseno.sistema, &en.diseno.sistema_nombre);
    let c = Contexto {
        p: en.p,
        e: en.e,
        g: en.g,
        geo: geo.as_ref(),
        categoria,
        sistema,
    };
    let (de_h2, entrantes) = h2(&c, r);
    let (de_h3, aberturas) = h3(&c, r);
    let (de_h4, de_v4, muros_discontinuos) = desfases(&c, r);
    let de_h5 = h5(&c, r);
    let estaticos = [Papel::EstaticoX, Papel::EstaticoY].map(|papel| unico(en.papeles, papel));
    let con_entrante: Vec<String> = de_h2
        .medidas
        .iter()
        .filter(|m| m.pasa)
        .map(|m| m.nivel.clone())
        .collect();
    let diafragmas = geo.as_ref().map_or(Vec::new(), |geo| {
        let entrada = diafragma::Entrada {
            p: en.p,
            e: en.e,
            g: en.g,
            geo,
            sistema: (&en.diseno.sistema, sistema),
            estaticos,
        };
        let condiciones = Condiciones {
            con_entrante: &con_entrante,
            h2: if de_h2.estado == HAY {
                super::irregularidades::NO_HAY
            } else {
                de_h2.estado
            },
            h3: de_h3.estado,
            h4: de_h4.estado,
            h5: de_h5.estado,
        };
        entrada.de_losas(&condiciones, r)
    });
    let giro = [Direccion::X, Direccion::Y].map(|d| en.giro_y_derivas.giro_en(d));
    let de_h1 = h1(&c, giro, r);
    let medidas = geo.as_ref().map_or(
        Err("no se conoce la planta de los niveles con losa".to_owned()),
        |geo| rigideces(en.e, geo, estaticos),
    );
    let [de_v1, de_v2] = piso_suave(&c, &umbrales, &medidas, r);
    let de_v3 = geometrica(&c, &umbrales, r);
    let [de_v5, de_v6] = piso_debil(&c, &umbrales, r);
    let mut salida = Irregularidades {
        diafragmas,
        en_planta: vec![de_h1, de_h2, de_h3, de_h4, de_h5],
        verticales: vec![
            de_v1,
            de_v2,
            de_v3,
            de_v4,
            de_v5,
            de_v6,
            de_masa(&c, en.niveles),
        ],
        entrantes,
        aberturas,
        muros_discontinuos,
        rigideces: medidas.unwrap_or_default(),
        lecturas: consecuencias::lecturas(),
        ..Irregularidades::default()
    };
    salida.contar(r);
    salida.exigencias = consecuencias::exigencias(&salida, en.diseno.omega0);
    let comprobaciones = consecuencias::comprobar(&salida, en.p, categoria, &umbrales);
    (salida, comprobaciones)
}
