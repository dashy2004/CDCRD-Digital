//! De las piezas al árbol de la fórmula.

use super::lexico::{partir, Pieza};
use super::simbolos::{delimitador, es_funcion, es_letra, operador, simbolo};
use super::ErrorDeEcuacion;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Nodo {
    /// Letras, cifras y signos, con la apariencia de las fórmulas.
    Texto(String),
    /// Texto derecho, como las unidades.
    Normal(String),
    Grupo(Vec<Nodo>),
    Fraccion(Vec<Nodo>, Vec<Nodo>),
    Raiz {
        indice: Option<Vec<Nodo>>,
        radicando: Vec<Nodo>,
    },
    Indices {
        base: Box<Nodo>,
        sub: Option<Vec<Nodo>>,
        sup: Option<Vec<Nodo>>,
    },
    /// Paréntesis que crecen con lo que encierran.
    Delimitado {
        abre: String,
        cierra: String,
        dentro: Vec<Nodo>,
    },
    /// Sumatoria, productoria o integral.
    Operador {
        simbolo: char,
        limites_encima: bool,
        sub: Option<Vec<Nodo>>,
        sup: Option<Vec<Nodo>>,
        cuerpo: Vec<Nodo>,
    },
    Funcion {
        nombre: String,
        sub: Option<Vec<Nodo>>,
        sup: Option<Vec<Nodo>>,
        argumento: Vec<Nodo>,
    },
    Barra(Vec<Nodo>),
}

/// Dónde termina la secuencia que se está leyendo.
#[derive(Clone, Copy, PartialEq)]
enum Fin {
    Entrada,
    /// La llave abierta en esa posición.
    Llave(usize),
    /// El `\left` de esa posición.
    Derecha(usize),
    Car(char),
}

pub(super) fn analizar(fuente: &str) -> Result<Vec<Nodo>, ErrorDeEcuacion> {
    let mut a = Analizador {
        piezas: partir(fuente)?,
        i: 0,
        largo: fuente.chars().count(),
    };
    Ok(a.secuencia(Fin::Entrada)?.0)
}

struct Analizador {
    piezas: Vec<(Pieza, usize)>,
    i: usize,
    largo: usize,
}

type Res<T> = Result<T, ErrorDeEcuacion>;

fn error<T>(posicion: usize, mensaje: impl Into<String>) -> Res<T> {
    Err(ErrorDeEcuacion::nuevo(posicion, mensaje))
}

impl Analizador {
    fn mira(&self) -> Option<&Pieza> {
        self.piezas.get(self.i).map(|p| &p.0)
    }

    /// Posición de la pieza que sigue, o la del final de la fórmula.
    fn posicion(&self) -> usize {
        self.piezas.get(self.i).map_or(self.largo + 1, |p| p.1)
    }

    fn toma(&mut self) -> Option<(Pieza, usize)> {
        let p = self.piezas.get(self.i).cloned();
        self.i += usize::from(p.is_some());
        p
    }

    /// Los nodos hasta el final pedido y si ese final llegó. Solo un paréntesis suelto puede
    /// quedar sin cerrar; lo demás es un error.
    fn secuencia(&mut self, fin: Fin) -> Res<(Vec<Nodo>, bool)> {
        let mut nodos = Vec::new();
        loop {
            let posicion = self.posicion();
            let sin_derecha = |abre| error(abre, "a este \\left le falta su \\right");
            match (self.mira(), fin) {
                (None, Fin::Entrada) => return Ok((nodos, true)),
                (None | Some(Pieza::Cierra), Fin::Car(_)) => return Ok((nodos, false)),
                (None, Fin::Llave(abre)) => return error(abre, "esta llave no se cierra"),
                (None | Some(Pieza::Cierra), Fin::Derecha(abre)) => return sin_derecha(abre),
                (Some(Pieza::Cierra), Fin::Llave(_)) => {
                    self.i += 1;
                    return Ok((nodos, true));
                }
                (Some(Pieza::Cierra), Fin::Entrada) => {
                    return error(posicion, "esta llave cierra sin haberse abierto")
                }
                (Some(Pieza::Orden(o)), fin) if o == "right" => {
                    return match fin {
                        Fin::Derecha(_) => Ok((nodos, true)),
                        Fin::Car(_) => Ok((nodos, false)),
                        _ => error(posicion, "este \\right no tiene su \\left"),
                    }
                }
                (Some(Pieza::Car(c)), Fin::Car(f)) if *c == f => {
                    self.i += 1;
                    return Ok((nodos, true));
                }
                _ => nodos.push(self.termino()?),
            }
        }
    }

    /// Un átomo con sus índices y, si es una función o una sumatoria, lo que la sigue.
    fn termino(&mut self) -> Res<Nodo> {
        let base = match self.mira() {
            Some(Pieza::Sub | Pieza::Sup | Pieza::Prima) => Nodo::Grupo(Vec::new()),
            _ => self.atomo()?,
        };
        let (sub, sup) = self.indices()?;
        Ok(match base {
            Nodo::Operador {
                simbolo,
                limites_encima,
                ..
            } => Nodo::Operador {
                simbolo,
                limites_encima,
                sub,
                sup,
                cuerpo: self.operando()?,
            },
            Nodo::Funcion { nombre, .. } => Nodo::Funcion {
                nombre,
                sub,
                sup,
                argumento: self.operando()?,
            },
            base if sub.is_none() && sup.is_none() => base,
            base => Nodo::Indices {
                base: Box::new(base),
                sub,
                sup,
            },
        })
    }

    /// Subíndice y superíndice que siguen a un átomo, en cualquier orden; las primas van arriba.
    #[allow(clippy::type_complexity)]
    fn indices(&mut self) -> Res<(Option<Vec<Nodo>>, Option<Vec<Nodo>>)> {
        let (mut sub, mut sup, mut con_exponente) = (None, None::<Vec<Nodo>>, false);
        loop {
            let posicion = self.posicion();
            match self.mira() {
                Some(Pieza::Prima) => {
                    self.i += 1;
                    sup.get_or_insert_with(Vec::new)
                        .push(Nodo::Texto("′".into()));
                }
                Some(Pieza::Sub) if sub.is_some() => {
                    return error(
                        posicion,
                        "hay dos subíndices seguidos; agrúpelos con llaves",
                    )
                }
                Some(Pieza::Sup) if con_exponente => {
                    return error(
                        posicion,
                        "hay dos exponentes seguidos; agrúpelos con llaves",
                    )
                }
                Some(Pieza::Sub) => {
                    self.i += 1;
                    sub = Some(self.argumento("el subíndice")?);
                }
                Some(Pieza::Sup) => {
                    self.i += 1;
                    con_exponente = true;
                    let exponente = self.argumento("el exponente")?;
                    sup.get_or_insert_with(Vec::new).extend(exponente);
                }
                _ => return Ok((sub, sup)),
            }
        }
    }

    /// El término que sigue, si es algo sobre lo que puede actuar una función.
    fn operando(&mut self) -> Res<Vec<Nodo>> {
        let sigue = match self.mira() {
            Some(Pieza::Abre | Pieza::Texto(_)) => true,
            Some(Pieza::Car(c)) => c.is_alphanumeric() || matches!(c, '(' | '['),
            Some(Pieza::Orden(o)) => {
                es_letra(o) || matches!(o.as_str(), "frac" | "dfrac" | "tfrac" | "sqrt" | "left")
            }
            _ => false,
        };
        Ok(if sigue {
            vec![self.termino()?]
        } else {
            Vec::new()
        })
    }

    /// Lo que va entre llaves, o un solo átomo.
    fn argumento(&mut self, de: &str) -> Res<Vec<Nodo>> {
        let posicion = self.posicion();
        match self.mira() {
            Some(Pieza::Abre) => {
                self.i += 1;
                Ok(self.secuencia(Fin::Llave(posicion))?.0)
            }
            Some(Pieza::Cierra | Pieza::Sub | Pieza::Sup | Pieza::Prima) | None => {
                error(posicion, format!("falta {de}"))
            }
            Some(Pieza::Orden(o)) if o == "right" => error(posicion, format!("falta {de}")),
            _ => Ok(vec![self.atomo()?]),
        }
    }

    fn atomo(&mut self) -> Res<Nodo> {
        let Some((pieza, posicion)) = self.toma() else {
            return error(self.largo + 1, "la fórmula termina antes de tiempo");
        };
        match pieza {
            Pieza::Abre => Ok(Nodo::Grupo(self.secuencia(Fin::Llave(posicion))?.0)),
            Pieza::Texto(s) => Ok(Nodo::Normal(s)),
            Pieza::Car(c) if c.is_ascii_digit() => Ok(Nodo::Texto(self.numero(c))),
            Pieza::Car(c @ ('(' | '[')) => {
                let cierra = if c == '(' { ')' } else { ']' };
                let (dentro, cerrado) = self.secuencia(Fin::Car(cierra))?;
                Ok(if cerrado {
                    Nodo::Delimitado {
                        abre: c.to_string(),
                        cierra: cierra.to_string(),
                        dentro,
                    }
                } else {
                    let suelto = std::iter::once(Nodo::Texto(c.to_string()));
                    Nodo::Grupo(suelto.chain(dentro).collect())
                })
            }
            Pieza::Car('&') => error(
                posicion,
                "no se admiten alineaciones ni matrices; escriba una ecuación por bloque",
            ),
            Pieza::Car('-') => Ok(Nodo::Texto("−".into())),
            Pieza::Car(c) => Ok(Nodo::Texto(c.to_string())),
            Pieza::Orden(o) => self.orden(&o, posicion),
            // `secuencia` y `termino` no dejan llegar aquí estas piezas.
            Pieza::Cierra | Pieza::Sub | Pieza::Sup | Pieza::Prima => {
                error(posicion, "signo fuera de lugar")
            }
        }
    }

    /// Las cifras seguidas, con los puntos y comas que queden pegados entre dos cifras.
    fn numero(&mut self, primera: char) -> String {
        let mut s = primera.to_string();
        loop {
            let anterior = self.piezas[self.i - 1].1;
            let pegada = |p: Option<&(Pieza, usize)>, tras: usize| match p {
                Some((Pieza::Car(c), posicion)) if *posicion == tras + 1 => Some(*c),
                _ => None,
            };
            match pegada(self.piezas.get(self.i), anterior) {
                Some(c) if c.is_ascii_digit() => {
                    s.push(c);
                    self.i += 1;
                }
                // «1, 2» son dos números; «1,2» y «1.2», uno.
                Some(c @ ('.' | ',')) => match pegada(self.piezas.get(self.i + 1), anterior + 1) {
                    Some(d) if d.is_ascii_digit() => {
                        s.push(c);
                        s.push(d);
                        self.i += 2;
                    }
                    _ => return s,
                },
                _ => return s,
            }
        }
    }

    fn orden(&mut self, o: &str, posicion: usize) -> Res<Nodo> {
        if let Some((simbolo, limites_encima)) = operador(o) {
            return Ok(Nodo::Operador {
                simbolo,
                limites_encima,
                sub: None,
                sup: None,
                cuerpo: Vec::new(),
            });
        }
        if es_funcion(o) {
            return Ok(Nodo::Funcion {
                nombre: o.to_owned(),
                sub: None,
                sup: None,
                argumento: Vec::new(),
            });
        }
        match o {
            "frac" | "dfrac" | "tfrac" => Ok(Nodo::Fraccion(
                self.argumento("el numerador de la fracción")?,
                self.argumento("el denominador de la fracción")?,
            )),
            "sqrt" => self.raiz(),
            "bar" | "overline" => Ok(Nodo::Barra(self.argumento("lo que va bajo la barra")?)),
            "left" => {
                let abre = self.delimitador("\\left")?;
                let dentro = self.secuencia(Fin::Derecha(posicion))?.0;
                self.i += 1; // el \right
                Ok(Nodo::Delimitado {
                    abre,
                    cierra: self.delimitador("\\right")?,
                    dentro,
                })
            }
            "right" => error(posicion, "este \\right no tiene su \\left"),
            _ => match simbolo(o) {
                Some(s) => Ok(Nodo::Texto(s.to_owned())),
                None => error(posicion, format!("orden desconocida «\\{o}»")),
            },
        }
    }

    fn raiz(&mut self) -> Res<Nodo> {
        let indice = match self.mira() {
            Some(Pieza::Car('[')) => {
                let abre = self.posicion();
                self.i += 1;
                let (indice, cerrado) = self.secuencia(Fin::Car(']'))?;
                if !cerrado {
                    return error(abre, "este corchete de la raíz no se cierra");
                }
                Some(indice)
            }
            _ => None,
        };
        Ok(Nodo::Raiz {
            indice,
            radicando: self.argumento("lo que va dentro de la raíz")?,
        })
    }

    /// El signo que sigue a `\left` o a `\right`; un punto es «ninguno».
    fn delimitador(&mut self, de: &str) -> Res<String> {
        let posicion = self.posicion();
        match self.toma() {
            Some((Pieza::Car('.'), _)) => Ok(String::new()),
            Some((Pieza::Car(c @ ('(' | ')' | '[' | ']' | '|' | '/')), _)) => Ok(c.to_string()),
            Some((Pieza::Orden(o), _)) if delimitador(&o).is_some() => {
                Ok(delimitador(&o).unwrap_or_default().to_owned())
            }
            _ => error(
                posicion,
                format!("después de {de} va un paréntesis, un corchete, una barra o un punto"),
            ),
        }
    }
}
