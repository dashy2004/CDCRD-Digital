//! Lo que se calcula en cada dirección: período, cortante en la base, reparto, factor de escala
//! y contraste con el sismo estático del modelo.

use serde::Serialize;

use super::cortante::{self, Cortante, LecturaDeSa, Reparto};
use super::entrada::Proyecto;
use super::escala::{self, Escala, EscalaDeDerivas, Estatico};
use super::parametros::{Diseno, Sitio};
use super::pasos::{n, Registro};
use super::periodo::{self, Periodo, PeriodoDeDireccion};
use super::peso::Peso;
use super::{techo, Direccion};
use crate::bloques::Papeles;
use crate::etabs::Etabs;
use crate::Resultado;

/// Lo calculado en una dirección. Cada parte es `None` si le faltó un dato, que está en `faltas`.
#[derive(Debug, Clone, Serialize)]
pub struct EnDireccion {
    pub direccion: &'static str,
    pub periodo: Option<PeriodoDeDireccion>,
    pub cortante: Option<Cortante>,
    pub reparto: Option<Reparto>,
    pub escala: Option<Escala>,
    pub escala_de_derivas: Option<EscalaDeDerivas>,
    /// El caso estático del modelo, si el proyecto lo declara.
    pub estatico: Option<Estatico>,
}

/// Lo que cada dirección necesita de lo ya calculado.
pub(super) struct Entorno<'a> {
    pub p: &'a Proyecto,
    pub e: &'a Etabs,
    pub papeles: &'a Papeles,
    pub sitio: &'a Sitio,
    pub diseno: &'a Diseno,
    pub peso: &'a Peso,
    pub periodo: Option<&'a Periodo>,
}

impl Entorno<'_> {
    /// Con qué ordenada del espectro se calcula el cortante, según lo que declara el proyecto.
    fn lectura_de_sa(&self) -> LecturaDeSa {
        if self.p.sa_igual_a_sds {
            LecturaDeSa::Meseta
        } else if self.p.usar_la_rampa.is_some() {
            LecturaDeSa::ConRampa
        } else {
            LecturaDeSa::SinRampa
        }
    }

    fn cortante(&self, t_s: f64, w_kn: f64) -> Cortante {
        let lectura = self.lectura_de_sa();
        cortante::cortante(self.sitio, self.diseno, t_s, lectura, self.peso, w_kn)
    }

    pub fn en_direccion(&self, d: Direccion, r: &mut Registro) -> Resultado<EnDireccion> {
        let lectura = self.lectura_de_sa();
        let sa = |t: f64| cortante::ordenada(self.sitio, t, lectura).0;
        let periodo = periodo::de_direccion(self.e, self.papeles, d, self.periodo, &sa, r)?;
        let cortante = match (&periodo, self.peso.w_kn) {
            (Some(t), Some(w)) => Some(self.cortante(t.t_usado_s, w)),
            _ => None,
        };
        if let Some(nota) = cortante.as_ref().and_then(|c| c.nota_de_sa.as_ref()) {
            r.avisar(format!("Cortante en {}: {nota}", d.letra()));
        }
        if let (Some(t), Some(c)) = (&periodo, &cortante) {
            self.avisar_de_lo_declarado(d, t, c, r);
            techo::avisar_de_la_cota(self.peso, d, t.t_usado_s, c, r);
        }
        let reparto = match (&periodo, &cortante) {
            (Some(t), Some(c)) => self.reparto(d, t.t_usado_s, c, r),
            _ => None,
        };
        let escala = cortante
            .as_ref()
            .and_then(|c| escala::escala(self.e, self.papeles, d, c, r));
        let escala_de_derivas = match (&cortante, &escala) {
            (Some(c), Some(f)) => Some(escala::escala_de_derivas(
                self.sitio,
                self.diseno,
                c.w_kn,
                f,
                d,
            )),
            _ => None,
        };
        let estatico = cortante
            .as_ref()
            .and_then(|c| escala::estatico(self.e, self.papeles, d, c, r));
        Ok(EnDireccion {
            direccion: d.letra(),
            periodo,
            cortante,
            reparto,
            escala,
            escala_de_derivas,
            estatico,
        })
    }

    /// Si el proyecto declara un Cu o una fila de la Tabla 16 que no son los de la tabla, dice
    /// los dos límites del período y cuánto cambia el cortante.
    fn avisar_de_lo_declarado(
        &self,
        d: Direccion,
        t: &PeriodoDeDireccion,
        c: &Cortante,
        r: &mut Registro,
    ) {
        let Some(periodo) = self.periodo else {
            return;
        };
        for otro in &periodo.sin_lo_declarado {
            let v_otro = self.cortante(t.t_modelo_s.min(otro.cu_ta_s), c.w_kn).v_kn;
            r.avisar(format!(
                "Lo declarado no es lo de la tabla: con {}, el límite del período sería {} s en \
                 vez de {} s, y Vb en {} sería {} kN en vez de {} kN ({} %).",
                otro.que,
                n(otro.cu_ta_s),
                n(periodo.cu_ta_s),
                d.letra(),
                n(v_otro),
                n(c.v_kn),
                n(100.0 * (v_otro / c.v_kn - 1.0))
            ));
        }
    }

    fn reparto(&self, d: Direccion, t_s: f64, c: &Cortante, r: &mut Registro) -> Option<Reparto> {
        if self.peso.niveles.is_empty() {
            // La falta de las masas o de los pisos ya está anotada.
            return None;
        }
        let reparto = cortante::reparto(self.peso, d, t_s, c);
        if reparto.is_none() {
            return r.falta(
                &format!("reparto del cortante en {}", d.letra()),
                "los niveles no tienen peso por altura con que repartir",
                "tablas «Mass Summary by Story» y «Story Definitions» de ETABS",
            );
        }
        reparto
    }
}
