//! Formulario de una verificación, armado con el catálogo de campos del núcleo.

use std::collections::BTreeMap;

use cdcrd_nucleo::verificaciones::campos::{
    bloques, como_texto, leer, lugar, poner, renglon_vacio, se_entiende, supuesto, Bloque, Campo,
    Clase,
};
use eframe::egui::{self, ComboBox, Grid, Id, RichText, TextEdit, Ui};
use serde_json::{Number, Value};

use super::{estilo, Turno};

/// Textos a medio escribir, por ruta del campo: «1.» ya vale 1, pero se sigue viendo «1.».
/// Lo que no se entiende no está aquí, sino en la entrada tal como se escribió: así se guarda,
/// se duplica y deja la verificación INCOMPLETA hasta que se corrija.
#[derive(Default)]
pub struct Borradores {
    textos: BTreeMap<String, String>,
    /// Cambia con cada verificación que se muestra: sin él, Ctrl+Z traería el valor de otra.
    turno: Turno,
}

const SIN_DECLARAR: &str = "—";
const ANCHO_ROTULO: f32 = 290.0;
const ANCHO_CAMPO: f32 = 150.0;
const ANCHO_CELDA: f32 = 84.0;

impl Borradores {
    pub fn turno(&self) -> Turno {
        self.turno
    }
}

/// Dibuja el formulario; devuelve un aviso si lo pegado no cupo.
pub fn mostrar(
    ui: &mut Ui,
    tipo: &str,
    entrada: &mut Value,
    borradores: &mut Borradores,
) -> Option<String> {
    let mut aviso = None;
    for bloque in bloques(tipo) {
        match bloque {
            Bloque::Ficha { titulo, campos } => {
                subtitulo(ui, titulo);
                Grid::new(*titulo)
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        for c in *campos {
                            ui.vertical(|ui| {
                                ui.set_min_width(ANCHO_ROTULO);
                                ui.label(c.con_unidad());
                            });
                            let celda = Celda::de_ficha(c);
                            control(ui, entrada, &celda, borradores);
                            ui.end_row();
                        }
                    });
            }
            Bloque::Tabla {
                titulo,
                clave,
                columnas,
            } => {
                subtitulo(ui, titulo);
                aviso = tabla(ui, entrada, clave, columnas, borradores).or(aviso);
            }
        }
        ui.add_space(12.0);
    }
    aviso
}

fn subtitulo(ui: &mut Ui, texto: &str) {
    ui.label(RichText::new(texto).strong().color(estilo::ACENTO));
}

fn tabla(
    ui: &mut Ui,
    entrada: &mut Value,
    clave: &str,
    columnas: &[Campo],
    borradores: &mut Borradores,
) -> Option<String> {
    let aviso = pegar_si_procede(ui, entrada, clave, columnas, borradores);
    let cuantas = leer(entrada, clave).as_array().map_or(0, Vec::len);
    let mut quitar = None;
    Grid::new(clave)
        .num_columns(columnas.len() + 1)
        .spacing([6.0, 4.0])
        .show(ui, |ui| {
            for c in columnas {
                ui.vertical(|ui| {
                    ui.set_min_width(ANCHO_CELDA);
                    ui.label(RichText::new(c.con_unidad()).size(12.0).color(estilo::GRIS));
                });
            }
            ui.end_row();
            for fila in 0..cuantas {
                for c in columnas {
                    let celda = Celda::de_tabla(clave, fila, c);
                    // La lista existe: `cuantas` salió de ella.
                    let renglon = &mut lugar(entrada, clave)[fila];
                    control(ui, renglon, &celda, borradores);
                }
                if ui
                    .small_button("×")
                    .on_hover_text("Quitar renglón")
                    .clicked()
                {
                    quitar = Some(fila);
                }
                ui.end_row();
            }
        });
    if let Some(fila) = quitar {
        if let Some(filas) = lugar(entrada, clave).as_array_mut() {
            filas.remove(fila);
        }
        // Los renglones se corren: ni los textos a medias ni Ctrl+Z valen ya para su sitio.
        *borradores = Borradores::default();
    }
    ui.horizontal(|ui| {
        if ui.button("Agregar renglón").clicked() {
            agregar_renglon(entrada, clave, columnas);
        }
        ui.label(
            RichText::new("Para pegar de Excel o ETABS, haga clic en una celda y use Ctrl+V.")
                .size(12.0)
                .color(estilo::GRIS),
        );
    });
    aviso
}

fn ruta_de_celda(clave: &str, fila: usize, c: &Campo) -> String {
    format!("{clave}/{fila}/{}", c.clave)
}

fn agregar_renglon(entrada: &mut Value, clave: &str, columnas: &[Campo]) {
    let nuevo = renglon_vacio(columnas);
    if !leer(entrada, clave).is_array() {
        poner(entrada, clave, Value::Array(vec![nuevo]));
    } else if let Some(filas) = lugar(entrada, clave).as_array_mut() {
        filas.push(nuevo);
    }
}

/// Un campo en su sitio del formulario.
struct Celda<'a> {
    campo: &'a Campo,
    ruta: String,
    /// Nombre para lectores de pantalla, único en el formulario.
    nombre: String,
    ancho: f32,
}

impl<'a> Celda<'a> {
    fn de_ficha(campo: &'a Campo) -> Self {
        Self {
            campo,
            ruta: campo.clave.to_owned(),
            nombre: campo.con_unidad(),
            ancho: ANCHO_CAMPO,
        }
    }

    fn de_tabla(clave: &str, fila: usize, campo: &'a Campo) -> Self {
        Self {
            campo,
            ruta: ruta_de_celda(clave, fila, campo),
            nombre: format!("{}, renglón {}", campo.con_unidad(), fila + 1),
            ancho: ANCHO_CELDA,
        }
    }

    fn nombrar(&self, ui: &Ui, id: Id) {
        ui.ctx()
            .accesskit_node_builder(id, |n| n.set_label(self.nombre.as_str()));
    }
}

/// Dibuja el control de una celda de `dueno` y escribe lo que se cambie.
fn control(ui: &mut Ui, dueno: &mut Value, celda: &Celda, borradores: &mut Borradores) {
    let c = celda.campo;
    let opciones: &[(&str, &str)] = match c.clase {
        Clase::Opcion(o) => o,
        Clase::SiNo => &[("true", "Sí"), ("false", "No")],
        Clase::Texto | Clase::Numero => {
            texto(ui, dueno, celda, borradores);
            return;
        }
    };
    let valor = leer(dueno, c.clave);
    let actual = como_texto(valor, c.clase);
    let visible = match supuesto(dueno, c) {
        Some(s) => RichText::new(format!("{SIN_DECLARAR} se usa {s}")).color(estilo::GRIS),
        None if actual.is_empty() => RichText::new(SIN_DECLARAR),
        None if se_entiende(valor, c.clase) => RichText::new(&actual),
        None => RichText::new(&actual).color(estilo::MAL),
    };
    let mut nuevo = None;
    let lista = ComboBox::from_id_salt(&celda.ruta)
        .width(celda.ancho)
        .truncate()
        .selected_text(visible)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(actual.is_empty(), "Sin declarar")
                .clicked()
            {
                nuevo = Some(Value::Null);
            }
            for (_, rotulo) in opciones {
                if ui.selectable_label(actual == *rotulo, *rotulo).clicked() {
                    nuevo = interpretar(rotulo, c.clase).ok();
                }
            }
        });
    celda.nombrar(ui, lista.response.id);
    if let Some(v) = nuevo {
        poner(dueno, c.clave, v);
    }
}

fn texto(ui: &mut Ui, dueno: &mut Value, celda: &Celda, borradores: &mut Borradores) {
    let (c, ruta) = (celda.campo, celda.ruta.as_str());
    let mut escrito = borradores
        .textos
        .get(ruta)
        .cloned()
        .unwrap_or_else(|| como_texto(leer(dueno, c.clave), c.clase));
    let malo = interpretar(&escrito, c.clase).is_err();
    let color = if malo { estilo::MAL } else { estilo::TINTA };
    let hueco = supuesto(dueno, c).map_or_else(String::new, |s| format!("se usa {s}"));
    let campo = ui.add(
        TextEdit::singleline(&mut escrito)
            .id(id_de_texto(borradores, ruta))
            .hint_text(hueco)
            .text_color(color)
            .desired_width(celda.ancho),
    );
    celda.nombrar(ui, campo.id);
    if campo.changed() {
        poner(dueno, c.clave, valor_de(&escrito, c.clase));
        borradores.textos.insert(ruta.to_owned(), escrito);
    } else if campo.lost_focus() {
        borradores.textos.remove(ruta);
    }
    if malo {
        campo.on_hover_text("No es un número. Use punto decimal y ningún separador de miles.");
    }
}

fn id_de_texto(borradores: &Borradores, ruta: &str) -> Id {
    Id::unique((borradores.turno, ruta))
}

/// Lo que se guarda en la entrada: el dato, o el texto tal cual si no se entiende.
fn valor_de(escrito: &str, clase: Clase) -> Value {
    interpretar(escrito, clase).unwrap_or_else(|()| Value::String(escrito.trim().to_owned()))
}

/// Lee lo escrito según la clase del campo. Vacío es «sin declarar».
fn interpretar(escrito: &str, clase: Clase) -> Result<Value, ()> {
    let t = escrito.trim();
    if t.is_empty() || t == SIN_DECLARAR {
        return Ok(Value::Null);
    }
    match clase {
        Clase::Texto => Ok(Value::String(t.to_owned())),
        // Sin comas: «1,200» podría ser mil doscientos o uno con dos décimas.
        Clase::Numero => match t.parse::<i64>() {
            Ok(n) => Ok(n.into()),
            Err(_) => t
                .parse::<f64>()
                .ok()
                .and_then(Number::from_f64)
                .map(Value::Number)
                .ok_or(()),
        },
        Clase::SiNo => match t.to_lowercase().as_str() {
            "sí" | "si" | "yes" | "true" | "verdadero" => Ok(Value::Bool(true)),
            "no" | "false" | "falso" => Ok(Value::Bool(false)),
            _ => Err(()),
        },
        Clase::Opcion(opciones) => opciones
            .iter()
            .find(|(valor, rotulo)| {
                valor.to_lowercase() == t.to_lowercase()
                    || rotulo.to_lowercase() == t.to_lowercase()
            })
            .map(|(valor, _)| Value::String((*valor).to_owned()))
            .ok_or(()),
    }
}

/// Si se pega más de una celda dentro de la tabla, se reparte en renglones y columnas.
fn pegar_si_procede(
    ui: &mut Ui,
    entrada: &mut Value,
    clave: &str,
    columnas: &[Campo],
    borradores: &mut Borradores,
) -> Option<String> {
    let con_foco = ui.memory(egui::Memory::focused)?;
    let cuantas = leer(entrada, clave).as_array().map_or(0, Vec::len);
    let celda = (0..cuantas)
        .flat_map(|f| (0..columnas.len()).map(move |c| (f, c)))
        .find(|(f, c)| {
            id_de_texto(borradores, &ruta_de_celda(clave, *f, &columnas[*c])) == con_foco
        })?;
    let mut pegado = None;
    ui.input_mut(|i| {
        i.events.retain(|e| match e {
            egui::Event::Paste(t) if t.contains('\t') || t.trim_end().contains('\n') => {
                pegado = Some(t.clone());
                false
            }
            _ => true,
        });
    });
    let sobran = pegar(entrada, clave, columnas, celda, &pegado?);
    // Con otro turno, Ctrl+Z no devuelve a una sola celda el valor que tenía antes de pegar.
    *borradores = Borradores::default();
    let ruta = ruta_de_celda(clave, celda.0, &columnas[celda.1]);
    ui.memory_mut(|m| m.request_focus(id_de_texto(borradores, &ruta)));
    (sobran > 0).then(|| {
        format!("Lo pegado trae {sobran} columna(s) más de las que caben; esas no se usaron.")
    })
}

/// Reparte el texto en la tabla. Lo que venga vacío vacía su celda, para que nunca quede un
/// valor anterior entre los pegados. Devuelve cuántas columnas no cupieron.
fn pegar(
    entrada: &mut Value,
    clave: &str,
    columnas: &[Campo],
    (fila, columna): (usize, usize),
    texto: &str,
) -> usize {
    let ancho = |linea: &str| linea.split('\t').count();
    let pegadas = texto.lines().map(ancho).max().unwrap_or(0);
    let destino = &columnas[columna..];
    for (i, linea) in texto.lines().enumerate() {
        let f = fila + i;
        if leer(entrada, clave).as_array().map_or(0, Vec::len) <= f {
            agregar_renglon(entrada, clave, columnas);
        }
        let celdas = linea.split('\t').chain(std::iter::repeat(""));
        for (c, escrito) in destino.iter().take(pegadas).zip(celdas) {
            poner(
                &mut lugar(entrada, clave)[f],
                c.clave,
                valor_de(escrito, c.clase),
            );
        }
    }
    pegadas.saturating_sub(destino.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use cdcrd_nucleo::verificaciones::campos::entrada_vacia;
    use serde_json::json;

    fn columnas_de(tipo: &str) -> &'static [Campo] {
        bloques(tipo)
            .iter()
            .find_map(|b| match b {
                Bloque::Tabla { columnas, .. } => Some(*columnas),
                Bloque::Ficha { .. } => None,
            })
            .unwrap()
    }

    #[test]
    fn un_numero_dudoso_no_se_acepta() {
        for malo in ["1,200", "1.2.3", "abc", "nan", "inf", "3 m"] {
            assert!(interpretar(malo, Clase::Numero).is_err(), "{malo}");
        }
        assert_eq!(interpretar(" 0.45 ", Clase::Numero), Ok(json!(0.45)));
        assert_eq!(interpretar("3", Clase::Numero), Ok(json!(3)));
        assert_eq!(interpretar("", Clase::Numero), Ok(Value::Null));
    }

    #[test]
    fn las_opciones_se_reconocen_por_codigo_o_por_rotulo() {
        let clase = Clase::Opcion(&[("I_II", "I o II")]);
        assert_eq!(interpretar("i o ii", clase), Ok(json!("I_II")));
        assert_eq!(interpretar("I_II", clase), Ok(json!("I_II")));
        assert!(interpretar("V", clase).is_err());
        assert_eq!(interpretar("Sí", Clase::SiNo), Ok(json!(true)));
        assert!(interpretar("tal vez", Clase::SiNo).is_err());
    }

    #[test]
    fn pegar_una_tabla_crea_los_renglones_que_falten() {
        let mut e = entrada_vacia("masa-modal");
        let texto = "1\t0.70\t0.30\r\n2\t0.90\tN/D\r\n";
        pegar(&mut e, "modos", columnas_de("masa-modal"), (0, 0), texto);
        assert_eq!(
            e["modos"],
            json!([{"modo": 1, "sum_ux": 0.7, "sum_uy": 0.3},
                   {"modo": 2, "sum_ux": 0.9, "sum_uy": "N/D"}])
        );
    }

    #[test]
    fn pegar_vacia_las_celdas_que_llegan_vacias() {
        let columnas = columnas_de("masa-modal");
        let llena = json!({"modos": vec![json!({"modo": 9, "sum_ux": 0.9, "sum_uy": 0.95}); 4]});
        let limpio = |modo: u8, x: f64| json!({"modo": modo, "sum_ux": x, "sum_uy": null});
        // Celda vacía al final de cada fila, y última fila más corta que las demás.
        for texto in ["1\t0.4\t\r\n2\t0.6\t", "1\t0.4\t\n2\t0.6\n"] {
            let mut e = llena.clone();
            assert_eq!(pegar(&mut e, "modos", columnas, (0, 0), texto), 0);
            assert_eq!(e["modos"][0], limpio(1, 0.4), "{texto:?}");
            assert_eq!(e["modos"][1], limpio(2, 0.6), "{texto:?}");
            assert_eq!(e["modos"][2], llena["modos"][2], "{texto:?}");
        }
    }

    #[test]
    fn pegar_desde_una_columna_no_se_sale_de_la_tabla() {
        let mut e = entrada_vacia("masa-modal");
        let columnas = columnas_de("masa-modal");
        let sobran = pegar(&mut e, "modos", columnas, (0, 2), "0.5\t9\t9");
        assert_eq!(sobran, 2);
        assert_eq!(
            e["modos"],
            json!([{"modo": null, "sum_ux": null, "sum_uy": 0.5}])
        );
    }

    #[test]
    fn agrega_renglones_aunque_la_lista_no_exista() {
        let mut e = json!({"modos": "x"});
        agregar_renglon(&mut e, "modos", columnas_de("masa-modal"));
        agregar_renglon(&mut e, "modos", columnas_de("masa-modal"));
        assert_eq!(e["modos"].as_array().unwrap().len(), 2);
    }
}
