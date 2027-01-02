//! Vigila que cada paso escrito cuadre con su valor: recorre todos los `pasos` de la salida,
//! evalúa la sustitución y la compara con `valor`.
//!
//! La sustitución se lee así: lo que sigue a un punto y coma es comentario; «a = b» pide que
//! las dos partes den lo mismo; «cuenta → tope» da primero lo que sale de la cuenta y luego el
//! valor acotado, que es el que se compara. Las unidades pegadas a un número no cuentan.

use serde_json::Value;

use super::edificio_pruebas::{calculado, calcular_con_sismica};
use super::pruebas_alero::con_piso_de_techo;
use super::pruebas_quinta::{con_el_caso_mc, con_torsion_del_techo_aparte, dos_casos};
use super::Salida;

/// Pasos cuya sustitución no es una cuenta: dicen de qué tabla, de qué mapa o de qué
/// combinación modal sale el valor. Por su «que», entero o hasta el primer espacio que siga.
pub(super) const NO_ARITMETICOS: [&str; 5] = [
    // Del mapa de amenaza, o adoptado con su motivo.
    "Ss",
    "S1",
    // De las Tablas 6 y 7, por la clase de sitio.
    "Fa",
    "Fv",
    // Combinación modal (CQC o SRSS) de las formas de los modos.
    "Desplazamiento relativo elástico",
];

/// Diferencia admitida entre la cuenta con los números impresos y el valor: lo que da de sí el
/// redondeo de lo impreso.
const RELATIVA: f64 = 0.01;
const ABSOLUTA: f64 = 1e-4;

struct Lector<'a> {
    letras: std::iter::Peekable<std::str::Chars<'a>>,
}

impl Lector<'_> {
    fn espacios(&mut self) {
        while self.letras.peek().is_some_and(|c| c.is_whitespace()) {
            self.letras.next();
        }
    }

    /// Salta la unidad pegada a un número o a un paréntesis: «mm», «kN·m», «m/s²», «%».
    fn unidad(&mut self) {
        let es_de_unidad = |c: char| c.is_alphabetic() || c == '%' || c == '°';
        let mut copia = self.letras.clone();
        while copia.peek().is_some_and(|c| c.is_whitespace()) {
            copia.next();
        }
        let mut tras_parentesis = copia.clone();
        let es_rotulo = tras_parentesis.next() == Some('(')
            && tras_parentesis.peek().is_some_and(|c| c.is_alphabetic());
        if es_rotulo {
            self.letras = copia;
            self.rotulo();
            return;
        }
        if !copia.peek().is_some_and(|c| es_de_unidad(*c)) {
            return;
        }
        self.letras = copia;
        self.rotulo();
        loop {
            while self
                .letras
                .peek()
                .is_some_and(|c| es_de_unidad(*c) || *c == '²' || *c == '³')
            {
                self.letras.next();
            }
            // «kN·m» y «m/s²» siguen sin espacio; «a / b» es una división.
            let mut copia = self.letras.clone();
            let une = copia.next().is_some_and(|c| c == '·' || c == '/');
            if une && copia.peek().is_some_and(|c| c.is_alphabetic()) {
                self.letras.next();
            } else {
                break;
            }
        }
    }

    /// Salta un rótulo entre paréntesis que dice de qué es el número: «14000 (Dead)».
    fn rotulo(&mut self) {
        let mut copia = self.letras.clone();
        if copia.next() == Some('(') && copia.peek().is_some_and(|c| c.is_alphabetic()) {
            for c in self.letras.by_ref() {
                if c == ')' {
                    break;
                }
            }
        }
    }

    fn suma(&mut self) -> Option<f64> {
        let mut total = self.producto()?;
        loop {
            self.espacios();
            match self.letras.peek() {
                Some('+') => {
                    self.letras.next();
                    total += self.producto()?;
                }
                Some('-' | '−') => {
                    self.letras.next();
                    total -= self.producto()?;
                }
                _ => return Some(total),
            }
        }
    }

    fn producto(&mut self) -> Option<f64> {
        let mut total = self.factor()?;
        loop {
            self.espacios();
            match self.letras.peek() {
                Some('×' | '·' | '*') => {
                    self.letras.next();
                    total *= self.factor()?;
                }
                Some('/') => {
                    self.letras.next();
                    total /= self.factor()?;
                }
                _ => return Some(total),
            }
        }
    }

    fn factor(&mut self) -> Option<f64> {
        self.espacios();
        let base = match self.letras.peek()? {
            '-' | '−' => {
                self.letras.next();
                -self.factor()?
            }
            '√' => {
                self.letras.next();
                self.factor()?.sqrt()
            }
            '(' => {
                self.letras.next();
                let dentro = self.suma()?;
                self.espacios();
                (self.letras.next()? == ')').then_some(dentro)?
            }
            'm' => {
                // «mín(a, b)» y «máx(a, b)».
                let nombre: String = self.letras.by_ref().take(4).collect();
                let de_mayor = match nombre.as_str() {
                    "máx(" => true,
                    "mín(" => false,
                    _ => return None,
                };
                let mut elegido = self.suma()?;
                loop {
                    self.espacios();
                    match self.letras.next()? {
                        ',' => {
                            let otro = self.suma()?;
                            elegido = if de_mayor {
                                elegido.max(otro)
                            } else {
                                elegido.min(otro)
                            };
                        }
                        ')' => break elegido,
                        _ => return None,
                    }
                }
            }
            c if c.is_ascii_digit() => {
                let mut texto = String::new();
                while self
                    .letras
                    .peek()
                    .is_some_and(|c| c.is_ascii_digit() || *c == '.')
                {
                    texto.extend(self.letras.next());
                }
                texto.parse().ok()?
            }
            _ => return None,
        };
        let mut valor = base;
        loop {
            match self.letras.peek() {
                Some('²') => {
                    self.letras.next();
                    valor *= valor;
                }
                Some('^') => {
                    self.letras.next();
                    valor = valor.powf(self.factor()?);
                }
                _ => break,
            }
        }
        self.unidad();
        Some(valor)
    }
}

/// El valor de una expresión; `None` si no es una cuenta.
fn evaluar(texto: &str) -> Option<f64> {
    let mut lector = Lector {
        letras: texto.chars().peekable(),
    };
    let valor = lector.suma()?;
    lector.espacios();
    lector.letras.next().is_none().then_some(valor)
}

fn cuadran(a: f64, b: f64) -> bool {
    (a - b).abs() <= RELATIVA * a.abs().max(b.abs()) + ABSOLUTA * a.abs().max(b.abs()).min(1.0)
}

/// Por qué la sustitución no cuadra con el valor; `None` si cuadra. `Some("no es una cuenta")`
/// si no se puede evaluar.
pub(super) fn reparo(sustitucion: &str, valor: f64) -> Option<String> {
    let cuenta = sustitucion.split(';').next().unwrap_or("");
    let mut ultimo = None;
    for tramo in cuenta.split('→') {
        let partes: Vec<Option<f64>> = tramo.split('=').map(evaluar).collect();
        if partes.iter().any(Option::is_none) {
            return Some("no es una cuenta".to_owned());
        }
        let valores: Vec<f64> = partes.into_iter().flatten().collect();
        if let Some(par) = valores.windows(2).find(|par| !cuadran(par[0], par[1])) {
            return Some(format!("dice {} = {}", par[0], par[1]));
        }
        ultimo = valores.last().copied();
    }
    match ultimo {
        Some(sale) if cuadran(sale, valor) => None,
        Some(sale) => Some(format!("la cuenta da {sale} y el valor es {valor}")),
        None => Some("no es una cuenta".to_owned()),
    }
}

/// Todos los pasos de la salida, estén donde estén: (que, sustitución, valor).
pub(super) fn pasos_de(salida: &Value, hallados: &mut Vec<(String, String, f64)>) {
    match salida {
        Value::Object(campos) => {
            let de = |clave: &str| campos.get(clave);
            if let (Some(que), Some(sustitucion), Some(valor)) =
                (de("que"), de("sustitucion"), de("valor"))
            {
                let texto = |v: &Value| v.as_str().unwrap_or_default().to_owned();
                hallados.push((
                    texto(que),
                    texto(sustitucion),
                    valor.as_f64().unwrap_or(f64::NAN),
                ));
            }
            campos.values().for_each(|v| pasos_de(v, hallados));
        }
        Value::Array(lista) => lista.iter().for_each(|v| pasos_de(v, hallados)),
        _ => {}
    }
}

/// Si el paso es de los que no son una cuenta: su «que» es el de la lista o empieza por él.
pub(super) fn esta_en_la_lista(que: &str) -> bool {
    let es = |comienzo: &str| que == comienzo || que.starts_with(&format!("{comienzo} "));
    NO_ARITMETICOS.iter().any(|c| es(c))
}

fn reparos(s: &Salida) -> Vec<String> {
    let mut pasos = Vec::new();
    pasos_de(&serde_json::to_value(s).unwrap(), &mut pasos);
    assert!(pasos.len() > 20, "solo {} pasos", pasos.len());
    let mut malos = Vec::new();
    for (que, sustitucion, valor) in pasos {
        let exento = esta_en_la_lista(&que);
        match (reparo(&sustitucion, valor), exento) {
            (None, false) => {}
            (None, true) => malos.push(format!(
                "«{que}» está en la lista y es una cuenta: {sustitucion}"
            )),
            (Some(r), false) => malos.push(format!("«{que}»: {sustitucion} | valor {valor} | {r}")),
            (Some(r), true) if r != "no es una cuenta" => {
                malos.push(format!("«{que}»: {sustitucion} | valor {valor} | {r}"));
            }
            (Some(_), true) => {}
        }
    }
    malos
}

#[test]
fn el_lector_de_sustituciones_hace_las_cuentas() {
    assert_eq!(evaluar("2 × 3 + 4 / 2"), Some(8.0));
    assert_eq!(
        evaluar("(3.012 / (1.2 × 2.811))²").map(|v| (v * 1e4).round()),
        Some(7973.0)
    );
    assert_eq!(
        evaluar("4.5 × 1.25 × 2 mm / (4 m × 1000)"),
        Some(4.5 * 1.25 * 2.0 / 4000.0)
    );
    assert_eq!(evaluar("0.05 × 60 m × 100 kN·m"), Some(300.0));
    assert_eq!(evaluar("√(9 + 16) − 1"), Some(4.0));
    assert_eq!(evaluar("14000 (Dead) + 4500 (SDL)"), Some(18500.0));
    assert_eq!(evaluar("mín(0.3, 0.5466) s"), Some(0.3));
    assert_eq!(evaluar("máx(1, 3700 / 2960)"), Some(1.25));
    assert_eq!(evaluar("Tabla 11, fila M-1"), None);
    assert_eq!(reparo("(3.012 / (1.2 × 2.811))² = 0.7973 → 1", 1.0), None);
    assert!(reparo("(3.012 / (1.2 × 2.811))² = 1", 1.0).is_some());
    assert!(reparo("2 × 3", 7.0).is_some());
    assert_eq!(reparo("2 × 3; de la Tabla 4", 6.0), None);
}

#[test]
fn cada_paso_escrito_cuadra_con_su_valor() {
    let con_techo = calcular_con_sismica(dos_casos, con_el_caso_mc, con_torsion_del_techo_aparte);
    let con_un_caso = calcular_con_sismica(
        |_| {},
        con_piso_de_techo,
        |g| {
            con_torsion_del_techo_aparte(g);
            g.fuerzas_de_piso.retain(|f| f.caso != "MC");
        },
    );
    for s in [calculado(), con_techo.unwrap(), con_un_caso.unwrap()] {
        let malos = reparos(&s);
        assert!(
            malos.is_empty(),
            "{} pasos no cuadran:\n{}",
            malos.len(),
            malos.join("\n")
        );
    }
}

/// La misma vigilancia sobre salidas ya escritas, que no están en el repositorio: las rutas de
/// los `sismo.json` van en la variable `CDCRD_SISMO_JSON`, separadas por punto y coma. Sin la
/// variable no comprueba nada.
#[test]
fn los_pasos_de_las_salidas_que_se_le_den_cuadran() {
    let Ok(rutas) = std::env::var("CDCRD_SISMO_JSON") else {
        return;
    };
    let mut malos = Vec::new();
    for ruta in rutas.split(';').filter(|r| !r.trim().is_empty()) {
        let texto = std::fs::read_to_string(ruta.trim()).expect("se lee la salida");
        let salida: Value = serde_json::from_str(&texto).expect("es JSON");
        let mut pasos = Vec::new();
        pasos_de(&salida, &mut pasos);
        println!("{ruta}: {} pasos", pasos.len());
        for (que, sustitucion, valor) in pasos {
            match (reparo(&sustitucion, valor), esta_en_la_lista(&que)) {
                (Some(r), false) => {
                    malos.push(format!("{ruta} «{que}»: {sustitucion} | {valor} | {r}"))
                }
                (Some(r), true) if r != "no es una cuenta" => {
                    malos.push(format!("{ruta} «{que}»: {sustitucion} | {valor} | {r}"));
                }
                _ => {}
            }
        }
    }
    assert!(
        malos.is_empty(),
        "{} pasos no cuadran:\n{}",
        malos.len(),
        malos.join("\n")
    );
}
