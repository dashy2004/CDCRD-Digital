//! Los casos de cada papel, ya buscados en el modelo y con el tipo comprobado.
//!
//! El nombre no basta: un modelo puede llamar «EX» al sismo estático y de otro modo al espectral.
//! Lo que decide es el tipo que el libro da al caso.

use std::collections::BTreeSet;

use super::casos::{Asignado, Papel};
use super::Bloque;
use crate::etabs::{Etabs, Mapa, Modo};
use crate::{ErrorNucleo, Resultado};

/// Principio del tipo de los casos modales.
const TIPO_MODAL: &str = "Modal";
/// Papeles cuyo tipo se comprueba y, si el libro no lo trae, se avisa.
const SISMICOS: [Papel; 4] = [
    Papel::EspectralX,
    Papel::EspectralY,
    Papel::EstaticoX,
    Papel::EstaticoY,
];

/// Lo que el tipo de un caso dice de él.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clase {
    Estatico,
    Espectral,
    Modal,
    /// De otro análisis: por etapas, en el tiempo…
    Otro,
    /// El libro no trae su tipo.
    SinTipo,
}

/// El tipo que el libro da a un caso; vacío si no lo trae. Si se repite, vale el último.
pub(crate) fn tipo_de<'a>(e: &'a Etabs, caso: &str) -> &'a str {
    let mut iguales = e.cases.iter().rev().filter(|(n, _)| n == caso);
    iguales.next().map_or("", |(_, tipo)| tipo.trim())
}

pub(crate) fn clase_de(e: &Etabs, caso: &str) -> Clase {
    let tipo = tipo_de(e, caso).to_lowercase();
    if tipo.is_empty() {
        // Un patrón de sismo por coeficiente es estático aunque falte la tabla de casos.
        let es_patron = en_mapa(&e.auto_seis, caso).is_some();
        return if es_patron {
            Clase::Estatico
        } else {
            Clase::SinTipo
        };
    }
    if tipo.starts_with(&TIPO_MODAL.to_lowercase()) {
        Clase::Modal
    } else if tipo.contains("spectrum") || tipo.contains("espectr") {
        Clase::Espectral
    } else if tipo.contains("static") || tipo.contains("estátic") {
        Clase::Estatico
    } else {
        Clase::Otro
    }
}

/// Si un caso de esa clase puede hacer el papel. Sin tipo no se puede negar.
fn admite(papel: Papel, clase: Clase) -> bool {
    if papel.es_espectral() {
        matches!(clase, Clase::Espectral | Clase::SinTipo)
    } else if papel.es_estatico() {
        matches!(clase, Clase::Estatico | Clase::SinTipo)
    } else if matches!(papel, Papel::Modal | Papel::TorsionAccidental) {
        true
    } else {
        clase != Clase::Espectral
    }
}

/// Lo que se le pide al tipo de los casos de un papel.
fn exigido(papel: Papel) -> &'static str {
    if papel.es_espectral() {
        "debe ser un caso espectral (Response Spectrum)"
    } else if papel.es_estatico() {
        "debe ser un caso estático (Linear Static)"
    } else {
        "no puede ser un caso espectral"
    }
}

/// Los casos del modelo que hacen cada papel. Ninguno hace dos.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Papeles {
    casos: [Vec<String>; Papel::TODOS.len()],
    /// El factor de los casos que lo llevan declarado.
    factores: Vec<(String, f64)>,
    /// Lo que la búsqueda deja por revisar.
    avisos: Vec<String>,
}

impl Papeles {
    /// Vacío si no se declaró ninguno y el modelo no usa el nombre de costumbre.
    pub fn de(&self, papel: Papel) -> &[String] {
        &self.casos[papel as usize]
    }

    /// Cómo se nombra el papel en un encabezado.
    pub fn rotulo(&self, papel: Papel) -> &str {
        match (self.de(papel), papel) {
            ([], _) => papel.de_costumbre(),
            ([uno], _) => uno,
            (_, Papel::EspectralX) => "sismo X",
            (_, Papel::EspectralY) => "sismo Y",
            _ => papel.nombre(),
        }
    }

    /// El papel que hace un caso, si hace alguno.
    pub fn papel_de(&self, caso: &str) -> Option<Papel> {
        let suyo = |papel: &Papel| self.de(*papel).iter().any(|c| c == caso);
        Papel::TODOS.into_iter().find(suyo)
    }

    /// El factor declarado de un caso.
    pub fn factor_declarado(&self, caso: &str) -> Option<f64> {
        let mut suyos = self.factores.iter().filter(|(c, _)| c == caso);
        suyos.next().map(|(_, factor)| *factor)
    }

    /// Por lo que se multiplica lo leído de un caso: su factor declarado o, sin él, uno.
    pub fn factor(&self, caso: &str) -> f64 {
        self.factor_declarado(caso).unwrap_or(1.0)
    }

    /// Los casos con factor declarado, en el orden de los papeles.
    pub fn factores(&self) -> &[(String, f64)] {
        &self.factores
    }

    pub fn avisos(&self) -> &[String] {
        &self.avisos
    }
}

/// El nombre tal como está en `nombres`: primero idéntico y, si no, sin mirar las mayúsculas.
fn buscar<'a>(nombres: impl Iterator<Item = &'a str> + Clone, buscado: &str) -> Option<&'a str> {
    let igual = nombres.clone().find(|n| n.trim() == buscado);
    let minusculas = buscado.to_lowercase();
    let parecido = |n: &&str| n.trim().to_lowercase() == minusculas;
    igual.or_else(|| nombres.into_iter().find(parecido))
}

/// Lo que un mapa por caso guarda de `caso`; el patrón y su caso pueden diferir en mayúsculas.
pub(crate) fn en_mapa<'a, T>(mapa: &'a Mapa<T>, caso: &str) -> Option<&'a T> {
    mapa.get(buscar(mapa.keys().map(String::as_str), caso)?)
}

/// Los casos que se pueden asignar a un papel, en el orden del modelo.
pub fn casos_para(e: &Etabs, papel: Papel) -> Vec<String> {
    let es_modal = |tipo: &str| tipo.starts_with(TIPO_MODAL);
    let mut nombres: Vec<&str> = Vec::new();
    if papel == Papel::Modal {
        let definidos = e.cases.iter().filter(|(_, tipo)| es_modal(tipo));
        nombres.extend(e.casos_modales.iter().map(String::as_str));
        nombres.extend(definidos.map(|(n, _)| n.as_str()));
    } else {
        let definidos = e.cases.iter().filter(|(_, tipo)| !es_modal(tipo));
        if papel.es_estatico() {
            nombres.extend(e.auto_seis.keys().map(|n| n.trim()));
        }
        nombres.extend(definidos.map(|(n, _)| n.as_str()));
        let combinacion = |n: &&String| e.combos.contains_key(*n);
        let con_reacciones = e.base.keys().filter(|n| !combinacion(n));
        nombres.extend(con_reacciones.map(String::as_str));
    }
    let mut vistos = BTreeSet::new();
    // Los que empiezan con «~» los crea ETABS para sí.
    nombres.retain(|n| !n.is_empty() && !n.starts_with('~') && vistos.insert(*n));
    nombres.into_iter().map(str::to_owned).collect()
}

/// Los modos de un caso; todos si los datos no dicen de qué caso es cada uno.
pub(crate) fn modos_de<'a>(e: &'a Etabs, caso: Option<&String>) -> Vec<&'a Modo> {
    let con_caso = e.casos_modales.len() == e.modal.len();
    let suyo = |i: usize| match caso {
        Some(c) if con_caso => e.casos_modales[i] == *c,
        _ => true,
    };
    let modos = e.modal.iter().enumerate();
    modos.filter(|(i, _)| suyo(*i)).map(|(_, m)| m).collect()
}

/// El caso con modos que lleva el nombre de costumbre o, si no, el primero: con cualquier nombre,
/// los modos no se confunden con otra cosa.
fn modal_por_omision(e: &Etabs) -> Option<String> {
    let casos = e.casos_modales.iter().map(String::as_str);
    let de_costumbre = buscar(casos.clone(), Papel::Modal.de_costumbre());
    de_costumbre.or(casos.into_iter().next()).map(str::to_owned)
}

impl Bloque {
    /// Busca en el modelo los casos de cada papel: primero los declarados y luego, entre los que
    /// quedan libres, los de costumbre. Es un error que falte uno declarado, que su tipo no sea
    /// el de su papel o que haga dos papeles.
    pub(crate) fn papeles(&self) -> Resultado<Papeles> {
        let mut papeles = Papeles::default();
        for papel in Papel::TODOS {
            for asignado in self.casos.asignados(papel) {
                self.asignar(&mut papeles, papel, asignado)?;
            }
        }
        let por_costumbre = |p: &Papel| self.casos.asignados(*p).is_empty();
        for papel in Papel::TODOS.into_iter().filter(por_costumbre) {
            self.asignar_por_costumbre(&mut papeles, papel);
        }
        let sin_tipo = self.aviso_sin_tipo(&papeles);
        papeles.avisos.extend(sin_tipo);
        Ok(papeles)
    }

    fn asignar(&self, papeles: &mut Papeles, papel: Papel, asignado: &Asignado) -> Resultado<()> {
        let caso = self.declarado(papel, &asignado.caso)?;
        match papeles.papel_de(&caso) {
            Some(otro) if otro != papel => return Err(self.en_dos_papeles(&caso, otro, papel)),
            Some(_) => {}
            None => papeles.casos[papel as usize].push(caso.clone()),
        }
        let Some(factor) = asignado.factor else {
            return Ok(());
        };
        if papel == Papel::Modal {
            return Err(self.error_de_factor(&caso, "un caso modal no lleva factor"));
        }
        match papeles.factor_declarado(&caso) {
            Some(ya) if ya != factor => {
                Err(self.error_de_factor(&caso, "se declaró con dos factores distintos"))
            }
            Some(_) => Ok(()),
            None => {
                papeles.factores.push((caso, factor));
                Ok(())
            }
        }
    }

    /// El caso declarado, como lo llama el modelo.
    fn declarado(&self, papel: Papel, nombre: &str) -> Resultado<String> {
        let e = &self.etabs;
        let hay = casos_para(e, papel);
        let todos = hay.iter().map(String::as_str);
        let aptos = todos.clone().filter(|c| admite(papel, clase_de(e, c)));
        if let Some(caso) = buscar(aptos, nombre) {
            return Ok(caso.to_owned());
        }
        Err(match buscar(todos, nombre) {
            Some(caso) => self.de_otro_tipo(caso, papel),
            None => self.no_esta(nombre, papel, &hay),
        })
    }

    /// El caso libre que lleva el nombre de costumbre, si su tipo es el del papel.
    fn asignar_por_costumbre(&self, papeles: &mut Papeles, papel: Papel) {
        let e = &self.etabs;
        let hay = casos_para(e, papel);
        if papel == Papel::Modal {
            let caso = modal_por_omision(e).or_else(|| hay.first().cloned());
            papeles.casos[papel as usize] = caso.into_iter().collect();
            return;
        }
        let costumbre = papel.de_costumbre();
        if costumbre.is_empty() {
            return;
        }
        let todos = hay.iter().map(String::as_str);
        let libres = todos.filter(|c| papeles.papel_de(c).is_none());
        let aptos = libres.clone().filter(|c| admite(papel, clase_de(e, c)));
        let hallado = buscar(aptos, costumbre).map(str::to_owned);
        let de_otro_tipo = buscar(libres, costumbre).map(str::to_owned);
        match (hallado, de_otro_tipo) {
            (Some(caso), _) => papeles.casos[papel as usize] = vec![caso],
            (None, Some(caso)) => papeles.avisos.push(format!(
                "el caso «{caso}» es de tipo «{}» y no se toma como {}, aunque lleve su nombre de costumbre. Si lo \
                 es, corrija el tipo en el modelo; si no, declare en «casos» cuál hace ese papel.",
                tipo_de(e, &caso),
                papel.nombre()
            )),
            (None, None) => {}
        }
    }

    /// Los casos de sismo cuyo tipo no se pudo comprobar.
    fn aviso_sin_tipo(&self, papeles: &Papeles) -> Option<String> {
        let de_sismo = SISMICOS.iter().flat_map(|p| papeles.de(*p));
        let sin_tipo: Vec<&str> = de_sismo
            .filter(|c| clase_de(&self.etabs, c) == Clase::SinTipo)
            .map(String::as_str)
            .collect();
        let (ultimo, otros) = sin_tipo.split_last()?;
        let nombres = match otros {
            [] => (*ultimo).to_owned(),
            _ => format!("{} y {ultimo}", otros.join(", ")),
        };
        Some(format!(
            "el libro de ETABS no trae el tipo de {nombres}: no se comprobó que el sismo espectral y el estático \
             sean los casos asignados. Exporte también la tabla «Load Case Definitions - Summary»."
        ))
    }

    fn no_esta(&self, caso: &str, papel: Papel, hay: &[String]) -> ErrorNucleo {
        let propuestas = match hay {
            [] => "no hay ninguno".to_owned(),
            _ => format!("los que hay son: {}", hay.join(", ")),
        };
        ErrorNucleo::Entrada(format!(
            "«{}» asigna el caso «{caso}» a «{}» ({}), y el modelo de ETABS no lo tiene; {propuestas}",
            self.nombre,
            papel.clave(),
            papel.nombre()
        ))
    }

    fn de_otro_tipo(&self, caso: &str, papel: Papel) -> ErrorNucleo {
        ErrorNucleo::Entrada(format!(
            "«{}» asigna el caso «{caso}» a «{}» ({}), y en el modelo de ETABS es de tipo «{}»: {}",
            self.nombre,
            papel.clave(),
            papel.nombre(),
            tipo_de(&self.etabs, caso),
            exigido(papel)
        ))
    }

    fn en_dos_papeles(&self, caso: &str, uno: Papel, otro: Papel) -> ErrorNucleo {
        ErrorNucleo::Entrada(format!(
            "«{}» asigna el caso «{caso}» a dos papeles, «{}» y «{}»: cada caso hace uno solo",
            self.nombre,
            uno.clave(),
            otro.clave()
        ))
    }

    fn error_de_factor(&self, caso: &str, causa: &str) -> ErrorNucleo {
        ErrorNucleo::Entrada(format!(
            "«{}» declara un factor para el caso «{caso}»: {causa}",
            self.nombre
        ))
    }
}
