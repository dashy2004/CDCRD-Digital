//! Capítulo de verificaciones: los datos con que se hizo cada una, sus chequeos y sus notas.

use serde_json::Value;

use super::piezas::Columna;
use super::Generador;
use crate::docx::Alineacion::{Centro, Izquierda};
use crate::docx::{estilo, Parrafo, Trazo};
use crate::verificaciones::campos::{bloques, como_texto, leer, supuesto, Bloque, Campo};
use crate::verificaciones::presentacion::{
    conclusion, incumplidos, limites, notas, renglones, Renglon,
};
use crate::verificaciones::Verificacion;
use crate::Resultado;

const FALTA: &str = "—";

const COLUMNAS_CHEQUEOS: [Columna; 6] = [
    ("Comprobación", 5.0, Izquierda),
    ("Demanda", 2.3, Centro),
    ("Capacidad", 2.3, Centro),
    ("Relación", 1.5, Centro),
    ("Estado", 2.1, Centro),
    ("Cláusula", 4.0, Izquierda),
];

impl Generador<'_> {
    /// Escribe las verificaciones marcadas para la memoria; devuelve si hubo capítulo.
    pub(super) fn capitulo_verificaciones(
        &mut self,
        n: u32,
        todas: &[Verificacion],
    ) -> Resultado<bool> {
        let elegidas: Vec<&Verificacion> = todas.iter().filter(|v| v.en_memoria).collect();
        if elegidas.is_empty() {
            return Ok(false);
        }
        self.abrir_capitulo(&n.to_string(), &format!("{n}  Verificaciones normativas"));
        self.parrafo(
            "Cada verificación compara los datos declarados con los límites del Código de Construcción de la \
             República Dominicana y de las normas que indica cada cláusula. «INCOMPLETO» significa que falta un dato \
             o que el punto debe revisarlo el ingeniero responsable; no equivale a cumplir.",
        );
        for (i, v) in elegidas.into_iter().enumerate() {
            self.verificacion(&format!("{n}.{}", i + 1), v)?;
        }
        Ok(true)
    }

    fn verificacion(&mut self, numero: &str, v: &Verificacion) -> Resultado<()> {
        // Las verificaciones del proyecto se escribieron en la ventana.
        let resultado = v.resultado_de_formulario()?;
        let rotulo = v.rotulo();
        let conclusion = conclusion(&resultado);
        self.doc.titulo(2, &format!("{numero}  {rotulo}"));
        self.conclusion(&conclusion);
        for bloque in bloques(&v.tipo) {
            self.datos_de_entrada(bloque, &v.entrada);
        }
        let filas = renglones(&resultado);
        let celdas: Vec<Vec<String>> = filas.iter().map(celdas).collect();
        self.tabla("Comprobaciones", &COLUMNAS_CHEQUEOS, &celdas, 8.0);
        self.vinetas(&observaciones(&filas, &resultado), 10.0);
        if !limites(&v.tipo).is_empty() {
            self.parrafo("Queda fuera de esta verificación y se revisa aparte:");
            self.vinetas(limites(&v.tipo), 10.0);
        }
        let fallas = match incumplidos(&resultado).join("; ") {
            f if f.is_empty() => f,
            f if conclusion == "NO APLICA" => {
                format!(" Confirme que no aplica: si aplicara, no cumpliría {f}.")
            }
            f => format!(" No cumple: {f}."),
        };
        if !conclusion.starts_with("CUMPLE") && (conclusion != "NO APLICA" || !fallas.is_empty()) {
            self.observaciones
                .push(format!("Verificación «{rotulo}»: {conclusion}.{fallas}"));
        }
        Ok(())
    }

    /// Va pegada a la tabla que sigue, para no quedar sola al pie de una página.
    fn conclusion(&mut self, texto: &str) {
        let p = Parrafo::nuevo()
            .alinear(Izquierda)
            .espaciar(0.0, 4.0)
            .con_siguiente(true)
            .trazo(Trazo::nuevo(
                "Resultado: ",
                estilo::INTERFAZ,
                10.0,
                estilo::TINTA,
            ))
            .trazo(Trazo::nuevo(
                texto,
                estilo::INTERFAZ_FUERTE,
                10.0,
                estilo::ACENTO,
            ));
        self.doc.parrafo(&p);
    }

    fn datos_de_entrada(&mut self, bloque: &Bloque, entrada: &Value) {
        match bloque {
            Bloque::Ficha { titulo, campos } => {
                let filas: Vec<Vec<String>> = campos
                    .iter()
                    .filter_map(|c| Some(vec![c.rotulo.to_owned(), valor(entrada, c)?]))
                    .collect();
                if !filas.is_empty() {
                    let columnas = [("Dato", 8.6, Izquierda), ("Valor", 8.6, Izquierda)];
                    self.tabla(titulo, &columnas, &filas, 8.5);
                }
            }
            Bloque::Tabla {
                titulo,
                clave,
                columnas,
            } => {
                let filas: Vec<Vec<String>> = leer(entrada, clave)
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|fila| columnas.iter().map(|c| celda(fila, c)).collect())
                    .collect();
                if !filas.is_empty() {
                    let titulos: Vec<String> = columnas.iter().map(Campo::con_unidad).collect();
                    let columnas: Vec<Columna> =
                        titulos.iter().map(|t| (t.as_str(), 1.0, Centro)).collect();
                    self.tabla(titulo, &columnas, &filas, 8.0);
                }
            }
        }
    }
}

fn celda(fila: &Value, c: &Campo) -> String {
    match como_texto(leer(fila, c.clave), c.clase) {
        t if t.is_empty() => FALTA.to_owned(),
        t => t,
    }
}

/// El dato con su unidad, o el que supone el motor; `None` si no hay ninguno.
fn valor(entrada: &Value, c: &Campo) -> Option<String> {
    let texto = match supuesto(entrada, c) {
        Some(s) => format!("No declarado; se usa {s} {}", c.unidad),
        None if leer(entrada, c.clave).is_null() => return None,
        None => format!("{} {}", celda(entrada, c), c.unidad),
    };
    Some(texto.trim_end().to_owned())
}

fn celdas(r: &Renglon) -> Vec<String> {
    [
        &r.nombre,
        &r.demanda,
        &r.capacidad,
        &r.relacion,
        &r.estado,
        &r.clausula,
    ]
    .map(Clone::clone)
    .to_vec()
}

/// Las notas de cada chequeo, con su nombre delante, y las del conjunto.
fn observaciones(filas: &[Renglon], resultado: &Value) -> Vec<String> {
    let de_chequeos = filas
        .iter()
        .flat_map(|f| f.notas.iter().map(move |n| format!("{}: {n}", f.nombre)));
    de_chequeos.chain(notas(resultado)).collect()
}
