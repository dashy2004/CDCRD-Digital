//! Ejemplos desarrollados: datos, pasos, una comprobación cuyo veredicto da el programa y el
//! cotejo con un valor guardado.

use serde_json::Value;

use super::bloques::{clave_de, con_formato, sobran, texto, titulo_obligado, Objeto};
use super::citas::llano;
use super::comprobar::{afirma_que_cumple, Operador};
use super::lector::{Lector, Numero};
use super::{Clase, Comprobacion, Cotejo, Dato, Ejemplo, Paso, Tramo};
use crate::docx::Ecuacion;

/// Tolerancia del cotejo si no se da otra: el 1 %.
const TOLERANCIA: f64 = 0.01;
/// Para que una diferencia igual a la tolerancia no la supere por el último bit.
const HOLGURA_DE_REDONDEO: f64 = 1e-12;
/// Por debajo de este valor se escriben tres decimales; desde él, uno.
const CAMBIO_DE_DECIMALES: f64 = 10.0;

/// Decimales con que se escriben dos números que se comparan, si no se dijo otra cosa.
fn decimales_para(a: f64, b: f64) -> usize {
    if a.abs().max(b.abs()) < CAMBIO_DE_DECIMALES {
        3
    } else {
        1
    }
}

impl Lector<'_> {
    pub fn ejemplo(&mut self, o: &Objeto) -> Option<Ejemplo> {
        let admitidas = [
            "titulo",
            "clausula",
            "clave",
            "datos",
            "pasos",
            "comprobacion",
            "comparar_con",
        ];
        sobran(self, o, &admitidas, "el ejemplo");
        let (titulo, titulo_escrito) = titulo_obligado(self, o, "titulo", "el ejemplo");
        self.sin_veredicto(&titulo);
        let datos = self.lista_de(o, "datos", Self::dato);
        let pasos = self.lista_de(o, "pasos", Self::paso);
        let con = |clave: &str| o.get(clave).is_some_and(|v| !v.is_null());
        if pasos.is_empty() && !con("comprobacion") && !con("comparar_con") {
            self.error("el ejemplo no tiene «pasos», «comprobacion» ni «comparar_con»");
        }
        let comprobada = match o.get("comprobacion") {
            None | Some(Value::Null) => None,
            Some(Value::Object(c)) => self.comprobacion(c),
            Some(otro) => {
                self.error(format!("«comprobacion» debe ser un objeto y llegó {otro}"));
                None
            }
        };
        let cotejo = match o.get("comparar_con") {
            None | Some(Value::Null) => None,
            Some(Value::Object(c)) => self.cotejo(c, comprobada.as_ref()),
            Some(otro) => {
                self.error(format!("«comparar_con» debe ser un objeto y llegó {otro}"));
                None
            }
        };
        let clausula = con_formato(self, o, "clausula");
        self.sin_veredicto(&llano(&clausula));
        Some(Ejemplo {
            titulo,
            titulo_escrito,
            clausula,
            clave: clave_de(self, o, Clase::Ejemplo),
            datos,
            pasos,
            comprobacion: comprobada.map(|c| c.escrita),
            cotejo,
        })
    }

    /// En un ejemplo ningún texto da el veredicto: ni el título, ni la cláusula, ni un dato,
    /// ni un paso con su resultado y su unidad, ni lo que acompaña a la comprobación.
    fn sin_veredicto(&mut self, escrito: &str) {
        if afirma_que_cumple(escrito) {
            self.error(format!(
                "«{escrito}» dice que cumple; en un ejemplo el veredicto lo escribe el programa con la \
                 «comprobacion»: quítelo del texto"
            ));
        }
    }

    /// Los elementos de la lista `clave`, cada uno leído con `leer`; sin ella, ninguno.
    fn lista_de<T>(
        &mut self,
        o: &Objeto,
        clave: &str,
        leer: fn(&mut Self, &Value, usize) -> Option<T>,
    ) -> Vec<T> {
        match o.get(clave) {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => {
                let mut leidos = Vec::with_capacity(a.len());
                for (i, v) in a.iter().enumerate() {
                    leidos.extend(leer(self, v, i + 1));
                }
                leidos
            }
            Some(otro) => {
                self.error(format!("«{clave}» debe ser una lista y llegó {otro}"));
                Vec::new()
            }
        }
    }

    /// `[nombre, valor, unidad]`; la unidad puede faltar. El nombre admite el formato del texto.
    fn dato(&mut self, v: &Value, n: usize) -> Option<Dato> {
        let Some(a) = v.as_array().filter(|a| (2..=3).contains(&a.len())) else {
            self.error(format!(
                "el dato {n} debe ser [nombre, valor, unidad] y llegó {v}"
            ));
            return None;
        };
        let escrito = |l: &mut Self, i: usize| match a.get(i) {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::String(s)) => l.tramos(s),
            Some(Value::Number(x)) => vec![Tramo::texto(l.formato.tal_cual(&x.to_string()))],
            Some(otro) => {
                l.error(format!(
                    "dato {n}: se esperaba un texto o un número y llegó {otro}"
                ));
                Vec::new()
            }
        };
        let nombre = match &a[0] {
            Value::String(s) => {
                self.sin_veredicto(s);
                self.tramos(s)
            }
            otro => {
                self.error(format!(
                    "dato {n}: el nombre debe ser un texto y llegó {otro}"
                ));
                Vec::new()
            }
        };
        let (valor, unidad) = (escrito(self, 1), escrito(self, 2));
        if llano(&valor).trim().is_empty() {
            self.error(format!("dato {n}: falta el valor"));
        }
        self.sin_veredicto(&llano(&valor));
        self.sin_veredicto(&llano(&unidad));
        Some(Dato {
            nombre,
            valor,
            unidad,
        })
    }

    /// Texto, fórmula, sustitución y resultado: todos opcionales, pero alguno debe haber. El
    /// resultado, con su unidad, se añade al último renglón.
    fn paso(&mut self, v: &Value, n: usize) -> Option<Paso> {
        let Some(p) = v.as_object() else {
            self.error(format!("el paso {n} debe ser un objeto y llegó {v}"));
            return None;
        };
        let admitidas = ["texto", "formula", "sustitucion", "resultado", "unidad"];
        sobran(self, p, &admitidas, &format!("el paso {n}"));
        let escrito = match p.get("texto") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::String(s)) => {
                self.sin_veredicto(s);
                self.tramos(s)
            }
            Some(otro) => {
                self.error(format!(
                    "paso {n}: «texto» debe ser un texto y llegó {otro}"
                ));
                Vec::new()
            }
        };
        let mut renglones = Vec::new();
        for clave in ["formula", "sustitucion"] {
            match p.get(clave) {
                None | Some(Value::Null) => {}
                Some(Value::String(f)) => renglones.extend(self.formula(f)),
                Some(otro) => self.error(format!(
                    "paso {n}: «{clave}» debe ser un texto y llegó {otro}"
                )),
            }
        }
        let unidad = texto(self, p, "unidad").unwrap_or_default();
        self.sin_veredicto(&unidad);
        match texto(self, p, "resultado") {
            Some(valor) => {
                self.sin_veredicto(&valor);
                let ultimo = match renglones.pop() {
                    Some(e) => e.con_resultado(&valor, &unidad),
                    None => Ecuacion::valor(&valor, &unidad),
                };
                renglones.push(ultimo);
            }
            None if !unidad.is_empty() => {
                self.error(format!("paso {n}: hay «unidad» pero no «resultado»"));
            }
            None => {}
        }
        if escrito.is_empty() && renglones.is_empty() {
            self.error(format!(
                "el paso {n} no dice nada: lleva «texto», «formula», «sustitucion» o «resultado»"
            ));
        }
        Some(Paso {
            texto: escrito,
            renglones,
        })
    }

    fn comprobacion(&mut self, c: &Objeto) -> Option<Comprobada> {
        let admitidas = [
            "nombre",
            "valor",
            "operador",
            "limite",
            "unidad",
            "decimales",
        ];
        sobran(self, c, &admitidas, "la comprobación");
        let nombre = c.get("nombre").and_then(Value::as_str).unwrap_or("");
        self.sin_veredicto(nombre);
        let operador = c
            .get("operador")
            .and_then(Value::as_str)
            .and_then(Operador::de);
        if operador.is_none() {
            self.error(format!(
                "comprobación: «operador» es uno de {}",
                Operador::ADMITIDOS
            ));
        }
        let decimales = match c.get("decimales") {
            None | Some(Value::Null) => None,
            Some(v) => match v.as_u64().filter(|n| *n <= 10) {
                Some(n) => Some(n as usize),
                None => {
                    self.error(format!(
                        "comprobación: «decimales» va de 0 a 10 y llegó {v}"
                    ));
                    None
                }
            },
        };
        let (valor, limite) = (
            self.numero_de(c, "valor", "la comprobación"),
            self.numero_de(c, "limite", "la comprobación"),
        );
        let unidad = texto(self, c, "unidad").unwrap_or_default();
        self.sin_veredicto(&unidad);
        let (valor, limite, operador) = (valor?, limite?, operador?);
        let decimales = decimales.unwrap_or_else(|| decimales_para(valor.x, limite.x));
        let escrita = Comprobacion {
            nombre: self.tramos(nombre),
            valor: self.con_decimales(&valor, decimales),
            limite: self.con_decimales(&limite, decimales),
            unidad,
            operador,
            cumple: operador.cumple(valor.x, limite.x),
        };
        Some(Comprobada {
            escrita,
            valor: valor.x,
            limite: limite.x,
        })
    }

    /// El número de `clave`, que es obligatorio.
    fn numero_de(&mut self, o: &Objeto, clave: &str, de: &str) -> Option<Numero> {
        match o.get(clave) {
            Some(v) => self.numero(v, &format!("{de}, «{clave}»")),
            None => {
                self.error(format!("a {de} le falta «{clave}»"));
                None
            }
        }
    }

    /// El número con los decimales de su marca o, si no los pide, con los dados.
    fn con_decimales(&self, n: &Numero, decimales: usize) -> String {
        match n.decimales {
            Some(_) => n.texto.clone(),
            None => self.formato.fijo(n.x, decimales),
        }
    }

    /// Coteja lo calculado con un valor guardado. La tolerancia es relativa al valor guardado.
    /// Que no coincida no detiene la memoria: sale en el ejemplo y en las observaciones.
    fn cotejo(&mut self, c: &Objeto, comprobada: Option<&Comprobada>) -> Option<Cotejo> {
        let admitidas = ["nombre", "calculado", "valor", "tolerancia"];
        sobran(self, c, &admitidas, "comparar_con");
        let tolerancia = match c.get("tolerancia") {
            None | Some(Value::Null) => Some(TOLERANCIA),
            Some(v) => {
                let t = v.as_f64().filter(|t| (0.0..1.0).contains(t));
                if t.is_none() {
                    self.error(format!(
                        "comparar_con: «tolerancia» es la diferencia relativa que se admite, de 0 a menos de 1 \
                         (0.01 es el 1 %), y llegó {v}"
                    ));
                }
                t
            }
        };
        let guardado = self.numero_de(c, "valor", "comparar_con");
        // Sin «calculado» se coteja el uso que resulta de la comprobación: valor entre límite.
        let calculado = match (c.get("calculado"), comprobada) {
            (Some(v), _) => self.numero(v, "comparar_con, «calculado»").map(|n| n.x),
            (None, Some(k)) if k.limite != 0.0 => Some(k.valor / k.limite),
            (None, Some(_)) => {
                self.error("comparar_con: sin «calculado» se coteja valor entre límite, y el límite es cero");
                None
            }
            (None, None) => {
                self.error(
                    "comparar_con: diga qué se coteja con «calculado», o dé al ejemplo una «comprobacion» \
                     para cotejar su valor entre su límite",
                );
                None
            }
        };
        let nombre = match c.get("nombre") {
            None | Some(Value::Null) => self.tramos("Uso"),
            Some(Value::String(s)) => {
                self.sin_veredicto(s);
                self.tramos(s)
            }
            Some(otro) => {
                self.error(format!(
                    "comparar_con: «nombre» debe ser un texto y llegó {otro}"
                ));
                Vec::new()
            }
        };
        let (tolerancia, guardado, calculado) = (tolerancia?, guardado?, calculado?);
        let diferencia = match guardado.x {
            g if g != 0.0 => (calculado - g).abs() / g.abs(),
            _ => calculado.abs(),
        };
        let decimales = decimales_para(calculado, guardado.x);
        Some(Cotejo {
            nombre,
            calculado: self.formato.fijo(calculado, decimales),
            guardado: self.formato.fijo(guardado.x, decimales),
            diferencia: self.formato.fijo(100.0 * diferencia, 2),
            tolerancia: self.formato.fijo(100.0 * tolerancia, 1),
            coincide: diferencia <= tolerancia + HOLGURA_DE_REDONDEO,
        })
    }
}

/// La comprobación como se escribe y sus números, para cotejarlos.
struct Comprobada {
    escrita: Comprobacion,
    valor: f64,
    limite: f64,
}

#[cfg(test)]
#[path = "ejemplo_pruebas.rs"]
mod pruebas;
