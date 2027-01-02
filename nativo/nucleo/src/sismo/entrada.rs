//! El `proyecto.json` de la orden `cdcrd sismo`: lo poco que el libro de ETABS no puede decir.
//!
//! Lo opcional que sustituye a un valor medido o deducido va siempre como
//! `{"valor": …, "motivo": "…"}`: sin motivo escrito es un error.

use serde::Deserialize;

use super::entrada_irregular::{Declaradas, DiafragmaDeclarado, Resistencias};
use crate::bloques::Casos;
use crate::{ErrorNucleo, Resultado};

/// Un valor que el proyecto adopta en lugar del medido, con su porqué.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adopcion {
    pub valor: f64,
    pub motivo: String,
}

/// Algo que el proyecto afirma y el libro no puede comprobar: vale por su porqué.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motivo {
    pub motivo: String,
}

/// Casos o pisos que el proyecto aparta de la regla general, con su porqué.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Excepcion {
    /// Nombres de casos o de pisos del modelo, según la clave.
    pub nombres: Vec<String>,
    pub motivo: String,
}

/// Archivos con la tabla «Joint Displacements» fuera del libro, uno o varios casos en cada uno.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArchivosDeDesplazamientos {
    /// Rutas de los `.csv` o `.csv.gz`, relativas a la carpeta del proyecto.
    pub archivos: Vec<String>,
    /// Unidad de longitud de los desplazamientos: un CSV no trae la fila de unidades.
    pub unidad: String,
}

/// Tablas de geometría de ETABS fuera del libro, una por archivo y con el nombre de la tabla.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TablasSueltasDeclaradas {
    /// Carpeta con los `.csv` o `.csv.gz`, relativa a la del proyecto: se toman los que llevan
    /// el nombre de una tabla de geometría.
    #[serde(default)]
    pub carpeta: Option<String>,
    /// Archivos sueltos, relativos a la carpeta del proyecto.
    #[serde(default)]
    pub archivos: Vec<String>,
    /// Unidad de longitud de las coordenadas: un CSV no trae la fila de unidades.
    pub unidad_de_longitud: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitioDeclarado {
    /// Grados decimales; la longitud, negativa al oeste.
    pub lat: f64,
    pub lon: f64,
    /// Clase de sitio, de la A a la E.
    pub clase: String,
    /// Aceleraciones de referencia adoptadas, en g, en vez de las leídas del mapa.
    #[serde(default)]
    pub ss: Option<Adopcion>,
    #[serde(default)]
    pub s1: Option<Adopcion>,
}

/// Un caso de torsión accidental y los pisos del modelo cuya torsión lleva.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TorsionDeclarada {
    pub caso: String,
    pub pisos: Vec<String>,
}

/// Un nivel que recibe fuerza: uno o varios pisos del modelo a una altura.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NivelDeclarado {
    pub nombre: String,
    /// Pisos de «Story Definitions» cuya masa se suma en este nivel.
    pub pisos: Vec<String>,
    /// Altura sobre la base sísmica, en m; sin ella vale la del libro, si el piso es uno solo.
    #[serde(default)]
    pub altura_m: Option<f64>,
    #[serde(default)]
    pub motivo: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proyecto {
    #[serde(default)]
    pub nombre: String,
    /// Ruta del libro de tablas de ETABS, relativa a la carpeta del proyecto.
    #[serde(default)]
    pub etabs_xlsx: Option<String>,
    pub sitio: SitioDeclarado,
    /// I, II, III o IV (Tabla 3).
    pub categoria_de_riesgo: String,
    /// Clave del sistema en la Tabla 11, como «M-1».
    pub sistema: String,
    /// Fila de la Tabla 16, por su clave en `datos/machine/periodo_aproximado.json`.
    #[serde(default)]
    pub tabla_16: Option<String>,
    /// Qué caso del modelo hace cada papel. `muerta` son las cargas del peso sísmico.
    pub casos: Casos,
    /// Altura sísmica total, en m.
    #[serde(default)]
    pub hn: Option<Adopcion>,
    /// Coeficiente Cu, cuando la Tabla 15 no lo da.
    #[serde(default)]
    pub cu: Option<Adopcion>,
    /// Factor de redundancia ρ: 1.0 o 1.3.
    #[serde(default)]
    pub redundancia: Option<Adopcion>,
    /// Peso sísmico que cae en el nivel de la base, en kN.
    #[serde(default)]
    pub peso_en_la_base: Option<Adopcion>,
    /// Los niveles que son piso; sin declararlos, lo es cada piso del modelo que tenga masa.
    #[serde(default)]
    pub niveles: Vec<NivelDeclarado>,
    /// Tomar Sa = SDS, que 2.10.8.1.2 permite, en vez de leer el espectro en el período.
    #[serde(default)]
    pub sa_igual_a_sds: bool,
    /// Usar la rama ascendente del espectro cuando T < T0. Sin declararlo se usa la meseta.
    #[serde(default)]
    pub usar_la_rampa: Option<Motivo>,
    /// Casos de carga muerta cuya reacción vertical es de signo contrario y se acepta que reste.
    #[serde(default)]
    pub muertas_que_restan: Option<Excepcion>,
    /// Pisos de «Story Definitions» que no tienen fila de masa y se acepta que no pesen.
    #[serde(default)]
    pub pisos_sin_masa: Option<Excepcion>,
    /// La tabla «Joint Displacements», si no va dentro del libro.
    #[serde(default)]
    pub desplazamientos: Option<ArchivosDeDesplazamientos>,
    /// Tablas de geometría que vienen en archivos sueltos además del libro.
    #[serde(default)]
    pub tablas_sueltas: Option<TablasSueltasDeclaradas>,
    /// El diafragma es rígido: vale el cociente de las tablas «Max Over Avg» de ETABS.
    #[serde(default)]
    pub diafragma_rigido: Option<Motivo>,
    /// Si en alguna dirección hay solo dos líneas de resistencia (2.10.11.2). Hace falta
    /// decirlo cuando el límite de la Tabla 19 pasa de 0.010·hpx.
    #[serde(default)]
    pub dos_lineas_de_resistencia: Option<bool>,
    /// Fila de la Tabla 19, por su clave: «hasta_4_niveles_sin_muros»,
    /// «mamposteria_en_voladizo», «muros_de_ductilidad_limitada» o «demas».
    #[serde(default)]
    pub tabla_19: Option<String>,
    /// Se acepta la planta deducida de las vigas aunque haya nudos de columna sin viga a la
    /// cota de un piso: ahí no hay losa.
    #[serde(default)]
    pub planta_por_vigas: Option<Motivo>,
    /// Por qué la fila declarada en «tabla_16» no es la del sistema de la Tabla 11.
    #[serde(default)]
    pub tabla_16_motivo: Option<String>,
    /// Qué niveles cubre cada caso de torsión accidental, cuando hay más de uno.
    #[serde(default)]
    pub torsion_por_niveles: Vec<TorsionDeclarada>,
    /// El diafragma de los pisos que el libro no deja clasificar, o su dimensión en planta.
    #[serde(default)]
    pub diafragmas: Vec<DiafragmaDeclarado>,
    /// Irregularidades de las Tablas 12 y 14 que solo puede afirmar una persona, por su clave.
    #[serde(default)]
    pub irregularidades: Declaradas,
    /// Resistencia a cargas laterales de cada piso, para el piso débil (V-5 y V-6).
    #[serde(default)]
    pub resistencia_de_piso: Option<Resistencias>,
}

impl Proyecto {
    /// Lee el proyecto del texto de su archivo. Una clave desconocida o repetida y un texto
    /// donde va un número son errores, con el sitio en que están.
    pub fn de_texto(texto: &str) -> Resultado<Self> {
        let proyecto: Self = serde_json::from_str(texto.trim_start_matches('\u{FEFF}'))
            .map_err(|e| ErrorNucleo::Entrada(format!("el proyecto no se entiende: {e}")))?;
        proyecto.comprobar()?;
        Ok(proyecto)
    }

    /// Lee el proyecto de un JSON ya abierto. Una clave desconocida o un texto donde va un
    /// número son errores, con el sitio en que están.
    pub fn de_json(valor: serde_json::Value) -> Resultado<Self> {
        let proyecto: Self = serde_json::from_value(valor)
            .map_err(|e| ErrorNucleo::Entrada(format!("el proyecto no se entiende: {e}")))?;
        proyecto.comprobar()?;
        Ok(proyecto)
    }
}
