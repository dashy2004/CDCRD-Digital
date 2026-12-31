//! Peso sísmico, cortante basal cuasiestático y escalado del análisis espectral.

use super::super::numeros::{fijo, o_falta, Hoja, Sistema, FALTA};
use super::super::piezas::Columna;
use super::super::Generador;
use super::{centradas, geometria, leida_en_la_base, peso_sismico, Edificio, FICHA};
use crate::bloques::{Campos, Papel};
use crate::docx::Alineacion::{Centro, Izquierda};
use crate::etabs::Reaccion;
use crate::hojas::normalizar;

/// Comentarios con que la hoja da por bueno el cortante dinámico, ya normalizados.
const CONFORMES: [&str; 2] = ["ok", "cumple"];

/// Lo que dice el comentario de la hoja: `None` si está vacío, que es no decir nada. Se compara
/// entero: «No OK» no es «OK».
fn dice_que_cumple(comentario: &str) -> Option<bool> {
    let dicho = normalizar(comentario);
    (!dicho.is_empty()).then(|| CONFORMES.contains(&dicho.as_str()))
}

/// Diferencias relativas a partir de las cuales dos fuentes no dicen lo mismo.
const TOLERANCIA_CORTANTE: f64 = 0.005;
const TOLERANCIA_PESO: f64 = 0.02;

impl Generador<'_> {
    pub(super) fn cuasiestatico(&mut self, ed: &Edificio) {
        let cu = Hoja(&ed.bloque.cuasi);
        let detallado = self.peso_sismico(&cu, ed.s);
        self.ficha_del_cuasiestatico(&cu, detallado, ed.s);
        self.escalado(&cu, ed.s);
        self.contrastar_escalado(ed, &cu);
        self.contrastar_con_el_modelo(ed, &cu);
    }

    /// Carga muerta más cada carga viva por su participación; `false` si la hoja no las separa.
    fn peso_sismico(&mut self, cu: &Hoja, s: Sistema) -> bool {
        let ton = s.fuerza();
        let vivas = [
            (
                "Carga viva de entrepisos",
                "viva_entrepiso",
                "phi_entrepiso",
            ),
            ("Carga viva de áreas comunes", "viva_comun", "phi_comun"),
            ("Carga viva de techo", "viva_techo", "phi_techo"),
        ]
        .map(|(rotulo, carga, phi)| (rotulo, cu.numero(carga), cu.numero(phi)));
        if cu.numero("muerta").is_none() || vivas.iter().all(|v| v.1.is_none()) {
            return false;
        }
        let muerta = cu.en("muerta", 2, ton);
        let mut filas = vec![vec![
            "Carga muerta".to_owned(),
            muerta.clone(),
            "1.00".to_owned(),
            muerta,
        ]];
        filas.extend(vivas.map(|(rotulo, carga, phi)| {
            let participa = carga.zip(phi).map(|(c, f)| c * f);
            vec![
                rotulo.to_owned(),
                ton.o_falta(carga, 2),
                o_falta(phi, 2),
                ton.o_falta(participa, 2),
            ]
        }));
        filas.push(vec![
            "Peso sísmico total W".to_owned(),
            String::new(),
            String::new(),
            cu.en("total", 2, ton),
        ]);
        let titulos = [
            format!("Total del edificio ({})", ton.unidad),
            format!("Entra en W ({})", ton.unidad),
        ];
        let columnas: [Columna; 4] = [
            ("Carga", 5.6, Izquierda),
            (&titulos[0], 4.0, Centro),
            ("Factor de participación φ", 4.0, Centro),
            (&titulos[1], 3.6, Centro),
        ];
        self.tabla(
            "Peso sísmico: cargas muertas y vivas consideradas",
            &columnas,
            &filas,
            9.0,
        );
        self.nota(
            "W = carga muerta + Σ φ · carga viva. La carga muerta entra completa; de cada carga viva solo participa la \
             fracción φ. «—»: la hoja no trae carga para ese uso.",
        );
        true
    }

    fn ficha_del_cuasiestatico(&mut self, cu: &Hoja, detallado: bool, s: Sistema) {
        let f = |clave| cu.fijo(clave, 2);
        let ton = s.fuerza();
        let peso = |clave| format!("{} {}", cu.en(clave, 2, ton), ton.unidad);
        let participacion = if detallado {
            String::new()
        } else {
            format!(
                " (φ: entrepisos {} · común {} · techo {})",
                f("phi_entrepiso"),
                f("phi_comun"),
                f("phi_techo")
            )
        };
        self.ficha_de(
            &[
                ("Geometría declarada", geometria(cu)),
                ("Carga muerta", peso("muerta")),
                (
                    "Carga viva participante",
                    format!("{}{participacion}", peso("viva_part")),
                ),
                ("Peso sísmico total W", peso("total")),
                (
                    "Período aproximado",
                    format!(
                        "Ta = Ct·H^x = {} s (Ct = {}, x = {})",
                        periodo_aproximado(cu),
                        cu.fijo("Ct", 3),
                        cu.fijo("X", 1)
                    ),
                ),
                (
                    "Períodos del modelo",
                    format!("Tx = {} s · Ty = {} s", cu.fijo("Tx", 3), cu.fijo("Ty", 3)),
                ),
                (
                    "Coeficiente de cortante basal",
                    format!("CBx = {} · CBy = {}", cu.fijo("CBX", 3), cu.fijo("CBY", 3)),
                ),
                (
                    "Cortante basal estático",
                    format!("Vx = {} · Vy = {}", peso("Vx"), peso("Vy")),
                ),
                (
                    "Mínimo para el análisis espectral (65 %)",
                    format!("Vx = {} · Vy = {}", peso("Vx65"), peso("Vy65")),
                ),
            ],
            FICHA,
            9.0,
        );
    }

    fn escalado(&mut self, cu: &Hoja, s: Sistema) {
        let ton = s.fuerza();
        let titulos = [
            format!("Cortante dinámico ({})", ton.unidad),
            format!("65 % del estático ({})", ton.unidad),
        ];
        let filas: Vec<Vec<String>> = DIRECCIONES
            .iter()
            .filter_map(|d| {
                let (fuerza, _, factor) = fila_de_escalado(cu, d.caso)?;
                let comprobacion = cumple_el_minimo(cu, d).map_or(FALTA, comprobacion_de);
                Some(vec![
                    d.rotulo.to_owned(),
                    ton.fijo(fuerza, 2),
                    cu.en(d.minimo, 2, ton),
                    comprobacion.to_owned(),
                    fijo(factor, 4),
                ])
            })
            .collect();
        let columnas = centradas([
            ("Caso espectral", 3.2),
            (&titulos[0], 4.0),
            (&titulos[1], 4.0),
            ("Comprobación", 3.0),
            ("Factor a usar", 3.0),
        ]);
        self.tabla_o(
            "Escalado del análisis espectral",
            &columnas,
            &filas,
            9.0,
            "La hoja no trae el escalado del análisis espectral (filas «Ex-x» y «Ey-y»).",
        );
    }

    /// La comprobación se calcula con los números de la hoja; si su comentario o su factor dicen
    /// otra cosa, se anota.
    fn contrastar_escalado(&mut self, ed: &Edificio, cu: &Hoja) {
        for d in &DIRECCIONES {
            let Some((fuerza, comentario, factor)) = fila_de_escalado(cu, d.caso) else {
                continue;
            };
            let (Some(cumple), Some(minimo)) = (cumple_el_minimo(cu, d), cu.numero(d.minimo))
            else {
                continue;
            };
            let dicho = dice_que_cumple(comentario);
            let necesario = minimo / fuerza;
            let otro_factor =
                !cumple && (factor - necesario).abs() > TOLERANCIA_CORTANTE * necesario;
            if dicho.is_none_or(|dice| dice == cumple) && !otro_factor {
                continue;
            }
            let comenta = match dicho {
                Some(_) => format!("comenta «{}»", comentario.trim()),
                None => "no comenta nada".to_owned(),
            };
            self.observar(ed, format!(
                "en {}, la hoja de cortante basal {comenta} y usa el factor {}; con sus números, el \
                 cortante dinámico ({}) frente al mínimo ({}) da «{}»{}.",
                d.rotulo,
                fijo(factor, 4),
                en_fuerza(ed, fuerza),
                en_fuerza(ed, minimo),
                comprobacion_de(cumple),
                if cumple { String::new() } else { format!(", con factor {}", fijo(necesario, 4)) }
            ));
        }
    }

    /// Anota en qué no coinciden la hoja y el modelo.
    fn contrastar_con_el_modelo(&mut self, ed: &Edificio, cu: &Hoja) {
        for d in &DIRECCIONES {
            let hoja = fila_de_escalado(cu, d.caso).map(|f| f.0);
            // La hoja parte del cortante sin escalar: se contrasta con lo leído, sin el factor declarado.
            let base = leida_en_la_base(ed.e, ed.papeles, d.papel, d.componente);
            let (Some(hoja), Some(base)) = (hoja, base) else {
                continue;
            };
            if base > 0.0 && (base - hoja).abs() / base > TOLERANCIA_CORTANTE {
                self.observar(ed, format!(
                    "la hoja cuasiestática toma {} como cortante dinámico de {}, y el reporte de ETABS da {} \
                     en la base para ese caso.",
                    en_fuerza(ed, hoja), ed.papeles.rotulo(d.papel), en_fuerza(ed, base)
                ));
            }
        }
        let del_modelo = peso_sismico(ed.e, ed.papeles);
        if let (Some(w), Some(total)) = (del_modelo, cu.numero("total")) {
            if w != 0.0 && total != 0.0 && (w - total).abs() / total > TOLERANCIA_PESO {
                self.observar(ed, format!(
                    "el peso sísmico de la hoja cuasiestática ({}) difiere del W que ETABS usa en los patrones \
                     {}/{} ({}).",
                    en_fuerza(ed, total),
                    ed.papeles.rotulo(Papel::EstaticoX),
                    ed.papeles.rotulo(Papel::EstaticoY),
                    en_fuerza(ed, w)
                ));
            }
        }
        self.contrastar_pisos(ed, cu);
    }

    fn contrastar_pisos(&mut self, ed: &Edificio, cu: &Hoja) {
        let Some(pisos) = cu.numero("pisos") else {
            return;
        };
        if (pisos - ed.con_masa as f64).abs() < 1.0 {
            return;
        }
        // Lo que dice la hoja de espectro solo se cita si coincide.
        let espectro = Hoja(&ed.bloque.espectro);
        let coincide = ["pisos", "htotal"]
            .iter()
            .all(|k| espectro.fijo(k, 2) == cu.fijo(k, 2));
        let quien = if coincide {
            "las hojas de espectro y cuasiestático declaran"
        } else {
            "la hoja de cortante cuasiestático declara"
        };
        self.observar(ed, format!(
            "{quien} {} piso(s) y altura total {} m, pero el modelo de ETABS tiene {} niveles con masa. El período \
             Ta = {} s y el coeficiente CB = {} dependen de esa altura.",
            fijo(pisos, 0),
            cu.fijo("htotal", 2),
            ed.con_masa,
            periodo_aproximado(cu),
            cu.fijo("CBX", 3)
        ));
    }
}

/// Una fuerza con su unidad, como se escribe en una frase.
fn en_fuerza(ed: &Edificio, valor: f64) -> String {
    let fuerza = ed.s.fuerza();
    format!("{} {}", fuerza.fijo(valor, 2), fuerza.unidad)
}

/// El primero de los dos que trae la hoja.
fn periodo_aproximado(cu: &Hoja) -> String {
    let primero = cu.0.get("Ta").and_then(|t| t.get(0)?.as_f64());
    o_falta(primero, 3)
}

/// Una dirección del análisis espectral: qué caso del modelo es y sus claves en la hoja.
struct Direccion {
    papel: Papel,
    caso: &'static str,
    rotulo: &'static str,
    minimo: &'static str,
    componente: fn(&Reaccion) -> f64,
}

const DIRECCIONES: [Direccion; 2] = [
    Direccion {
        papel: Papel::EspectralX,
        caso: "Ex",
        rotulo: "Ex (X-X)",
        minimo: "Vx65",
        componente: |r| r.fx,
    },
    Direccion {
        papel: Papel::EspectralY,
        caso: "Ey",
        rotulo: "Ey (Y-Y)",
        minimo: "Vy65",
        componente: |r| r.fy,
    },
];

/// Las direcciones en que la hoja no compara el cortante dinámico con el mínimo.
pub(super) fn direcciones_sin_escalado(cuasi: &Campos) -> Vec<&'static str> {
    let sin_fila = DIRECCIONES
        .iter()
        .zip(["X", "Y"])
        .filter(|(d, _)| fila_de_escalado(&Hoja(cuasi), d.caso).is_none());
    sin_fila.map(|(_, eje)| eje).collect()
}

/// Si el cortante dinámico de la hoja llega al mínimo; `None` si falta uno de los dos.
fn cumple_el_minimo(cu: &Hoja, d: &Direccion) -> Option<bool> {
    let (fuerza, _, _) = fila_de_escalado(cu, d.caso)?;
    Some(fuerza >= cu.numero(d.minimo)?)
}

fn comprobacion_de(cumple: bool) -> &'static str {
    if cumple {
        "OK"
    } else {
        "Escalar"
    }
}

/// Cortante, comentario y factor de la fila de escalado de un caso.
fn fila_de_escalado<'a>(cu: &'a Hoja, caso: &str) -> Option<(f64, &'a str, f64)> {
    let fila = cu.0.get(caso)?.as_array()?;
    let comentario = fila.get(1)?.as_str().unwrap_or_default();
    Some((fila.first()?.as_f64()?, comentario, fila.get(2)?.as_f64()?))
}
