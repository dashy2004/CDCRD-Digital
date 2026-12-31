//! Capítulos de la memoria: proyecto, losas, fundaciones y anexo de figuras.

use std::collections::BTreeSet;

use super::bloque::origen;
use super::numeros::{Magnitud, Sistema};
use super::piezas::Columna;
use super::{Generador, ANCHO_CM};
use crate::docx::{estilo, Alineacion, Borde, Celda, Fila, Parrafo, Tabla, Trazo};
use crate::imagenes::Imagen;
use crate::losas::{Apoyo, Meta, Nivel};

use Alineacion::{Centro, Izquierda};

const FALTA: &str = "—";

/// Programa que produjo los resultados de un nivel, según lo que declara la fuente.
fn herramienta(m: &Meta) -> String {
    match (&m.motor, &m.version) {
        (Some(motor), _) => format!("LosasPlus ({motor})"),
        (None, Some(v)) => format!("Losas.exe v{v} (F. Perdomo)"),
        (None, None) => "Losas.exe (F. Perdomo)".to_owned(),
    }
}

impl Generador<'_> {
    pub(super) fn capitulo_proyecto(&mut self, n: u32) {
        let cfg = self.cfg;
        self.abrir_capitulo(&n.to_string(), &format!("{n}  Descripción del proyecto"));
        let pares: Vec<(&str, &str)> = cfg
            .proyecto
            .iter()
            .map(|p| (p.0.as_str(), p.1.as_str()))
            .collect();
        self.ficha(&pares, (6.0, 11.2), 9.5);
        let mut k = 0;
        if !cfg.materiales.is_empty() {
            k += 1;
            self.doc.titulo(2, &format!("{n}.{k}  Materiales"));
            let filas: Vec<Vec<String>> = cfg
                .materiales
                .iter()
                .map(|m| vec![m.0.clone(), m.1.clone()])
                .collect();
            let columnas = [
                ("Material", 10.0, Izquierda),
                ("Resistencia especificada", 7.2, Izquierda),
            ];
            self.tabla("Materiales del proyecto", &columnas, &filas, 9.5);
        }
        if !cfg.normas.is_empty() {
            k += 1;
            self.doc
                .titulo(2, &format!("{n}.{k}  Normas y reglamentos"));
            self.vinetas(&cfg.normas, 11.0);
        }
        self.doc
            .titulo(2, &format!("{n}.{}  Herramientas y trazabilidad", k + 1));
        self.trazabilidad();
        if !self.datos.bloques.is_empty() {
            let titulo = "Resumen de resultados por bloque";
            self.doc.titulo(2, &format!("{n}.{}  {titulo}", k + 2));
            self.resumen_de_bloques();
        }
    }

    fn trazabilidad(&mut self) {
        self.parrafo(
            "Cada capítulo indica la herramienta y el archivo de los que proviene. Los valores se transcriben tal como \
             los entrega cada programa; las conversiones de unidades se señalan en cada tabla.",
        );
        let cargas = (!self.datos.sobrecarga.is_empty()).then(|| {
            let meta = self.datos.cargas_meta.as_ref();
            let archivo = meta.and_then(|m| m.archivo.as_deref());
            [
                "Cargas y espesores de losas",
                "Hoja de cálculo (Excel)",
                archivo.unwrap_or(FALTA),
            ]
            .map(str::to_owned)
            .to_vec()
        });
        let niveles = self.datos.niveles.iter().map(|nv| {
            let archivo = nv.meta.archivo.as_deref().unwrap_or(&nv.fuente);
            vec![
                format!("Losas — nivel {}", nv.nombre),
                herramienta(&nv.meta),
                archivo.to_owned(),
            ]
        });
        let bloques = self.datos.bloques.iter().flat_map(origen);
        let filas = cargas.into_iter().chain(niveles).chain(bloques);
        let filas: Vec<Vec<String>> = filas.chain(self.origen_de_los_propios()).collect();
        if filas.is_empty() {
            return;
        }
        let columnas = [
            ("Contenido", 8.0, Izquierda),
            ("Herramienta", 5.4, Izquierda),
            ("Archivo fuente", 3.8, Centro),
        ];
        self.tabla("Origen de cada parte de la memoria", &columnas, &filas, 8.5);
    }

    pub(super) fn capitulo_losas(&mut self, n: u32) {
        self.abrir_capitulo(&n.to_string(), &format!("{n}  Diseño de losas"));
        let programas: BTreeSet<String> = self
            .datos
            .niveles
            .iter()
            .map(|nv| herramienta(&nv.meta))
            .collect();
        let programas: Vec<String> = programas.into_iter().collect();
        self.parrafo(&format!(
            "Las losas se diseñan con {} por el método de Pieper-Martens.",
            programas.join(" y ")
        ));
        let mut espesores = self.datos.niveles.iter().flat_map(|nv| nv.esp.values());
        if espesores.any(|e| e.hcalc.is_some()) {
            self.parrafo(
                "El espesor mínimo se verifica según ACI 318-08, artículo 9.5.2.1 para losas en una dirección y \
                 9.5.3.3 para losas en dos direcciones.",
            );
        }
        let momento = self.sistema().momento_por_metro();
        self.parrafo(&format!(
            "Para cada nivel se presenta una tabla con la geometría, la carga última, los momentos y la armadura de \
             vano de cada losa y, a continuación, la armadura negativa sobre los apoyos. Los momentos están en {} \
             y la armadura dispuesta es la que entrega el programa.",
            momento.unidad
        ));
        let niveles = &self.datos.niveles;
        for (i, nivel) in niveles.iter().enumerate() {
            self.nivel_de_losas(&format!("{n}.{}", i + 1), nivel);
        }
    }

    fn nivel_de_losas(&mut self, numero: &str, nv: &Nivel) {
        let nombre = if nv.nombre.to_lowercase().starts_with("nivel") {
            nv.nombre.clone()
        } else {
            format!("Nivel {}", nv.nombre)
        };
        self.doc.titulo(2, &format!("{numero}  {nombre}"));
        self.ficha_del_nivel(&nv.meta);
        let s = self.sistema();
        let momento = s.momento_por_metro();
        let de_carga = format!("qu ({})", s.carga_de_losa().unidad);
        self.tabla(
            &format!("{nombre} — geometría, carga, momentos y armadura de vano"),
            &columnas_de_losas(&de_carga),
            &filas_de_losas(nv, s),
            7.5,
        );
        self.nota(
            "Cond.: 2D = armada en dos direcciones, 1D = en una dirección. Tipo: caso de apoyo de Pieper-Martens. \
             «—»: el listado no trae el dato para esa losa.",
        );
        for (direccion, apoyos) in [("X", &nv.apx), ("Y", &nv.apy)] {
            let titulo = format!(
                "{nombre} — armadura negativa sobre apoyos, dirección {direccion} ({} bordes)",
                apoyos.len()
            );
            let filas = filas_de_apoyos(apoyos, momento);
            self.tabla(&titulo, &COLUMNAS_APOYOS, &filas, 7.5);
        }
        self.nota(&format!(
            "Mu: momento de diseño del borde, a partir de los de las dos losas que concurren ({}). \
             DAs: acero sobre el apoyo con el que el programa elige la barra dispuesta.",
            momento.unidad
        ));
    }

    fn ficha_del_nivel(&mut self, m: &Meta) {
        let programa = herramienta(m);
        // El listado da f'c en kg/cm² y fy en ton/cm². En MPa, f'c lleva un decimal más.
        let s = self.sistema();
        let (tension, fluencia) = (s.tension(), s.fluencia());
        let materiales = format!(
            "f'c = {} {} · fy = {} {}",
            m.fc.as_deref()
                .map_or_else(|| FALTA.to_owned(), |fc| tension.de_texto(fc, 1)),
            tension.unidad,
            m.fy.as_deref()
                .map_or_else(|| FALTA.to_owned(), |fy| fluencia.de_texto(fy, 0)),
            fluencia.unidad
        );
        let campos = [
            ("Programa", Some(programa.as_str())),
            ("Archivo de datos", m.archivo.as_deref()),
            ("Sistema", m.sistema.as_deref()),
            ("Reglamento del programa", m.reglamento.as_deref()),
            ("Materiales", Some(materiales.as_str())),
            ("Fecha de la corrida", m.fecha.as_deref()),
        ];
        let pares: Vec<(&str, &str)> = campos
            .iter()
            .filter_map(|(k, v)| v.map(|v| (*k, v)))
            .collect();
        self.ficha(&pares, (5.8, 11.4), 9.0);
    }

    /// Escribe el texto y las figuras de `memoria.json`; devuelve si hubo capítulo.
    pub(super) fn capitulo_fundaciones(&mut self, n: u32) -> bool {
        let f = &self.cfg.fundaciones;
        if f.texto.is_empty() && f.figuras.is_empty() {
            return false;
        }
        self.abrir_capitulo(&n.to_string(), &format!("{n}  Fundaciones"));
        if !f.texto.is_empty() {
            self.parrafo(&f.texto);
        }
        for figura in &f.figuras {
            let imagen = self.imagen(&figura.ruta);
            self.figura(&figura.titulo, imagen, (9.5, 8.0));
        }
        true
    }

    /// Imagen con su rótulo, o el espacio reservado. `altos`: máximo de la imagen y del espacio, en cm.
    fn figura(&mut self, titulo: &str, imagen: Option<Imagen>, altos: (f64, f64)) {
        match imagen {
            Some(i) => self.imagen_centrada(i, ANCHO_CM, altos.0, titulo),
            None => self.espacio_reservado(titulo, altos.1),
        }
        self.rotulo_figura(titulo);
    }

    /// Lee las figuras antes del capítulo de observaciones, para que las que falten salgan en él.
    pub(super) fn imagenes_del_anexo(&mut self) -> Vec<(String, Option<Imagen>)> {
        let figuras = &self.cfg.anexo_figuras;
        figuras
            .iter()
            .map(|f| (f.titulo.clone(), self.imagen(&f.ruta)))
            .collect()
    }

    pub(super) fn anexo_de_figuras(&mut self, figuras: Vec<(String, Option<Imagen>)>) {
        if figuras.is_empty() {
            return;
        }
        self.abrir_capitulo("A", "Anexo A  Planos y vistas complementarias");
        self.parrafo(
            "Planos y vistas de apoyo a la memoria. Los espacios reservados se completan indicando la ruta de la \
             imagen en memoria.json o insertándola directamente en este documento.",
        );
        for (titulo, imagen) in figuras {
            self.figura(&titulo, imagen, (10.5, 8.6));
        }
    }

    pub(super) fn espacio_reservado(&mut self, titulo: &str, alto_cm: f64) {
        let insertar = format!("Insertar: {titulo}");
        let p = Parrafo::nuevo()
            .alinear(Centro)
            .con_siguiente(true)
            .trazo(Trazo::nuevo(
                "Espacio reservado",
                estilo::INTERFAZ_FUERTE,
                10.0,
                estilo::GRIS,
            ))
            .salto_de_linea()
            .trazo(Trazo::nuevo(&insertar, estilo::INTERFAZ, 9.0, estilo::GRIS).cursiva());
        let bordes = ["top", "left", "bottom", "right"]
            .map(|lado| Borde::nuevo(lado, 6, estilo::RESERVA).discontinuo())
            .to_vec();
        let celda = Celda::nueva(p, ANCHO_CM).bordes(bordes);
        self.doc
            .tabla(&Tabla::nueva(vec![Fila::nueva(vec![celda]).alto(alto_cm)]).sin_lineas());
    }
}

/// Las columnas de la tabla de un nivel; `de_carga` es el título de la carga última, con su
/// unidad.
fn columnas_de_losas(de_carga: &str) -> [Columna<'_>; 13] {
    [
        ("Losa", 0.9, Centro),
        ("Lx (m)", 1.1, Centro),
        ("Ly (m)", 1.1, Centro),
        ("Cond.", 1.0, Centro),
        ("h (m)", 1.0, Centro),
        ("Tipo", 0.9, Centro),
        (de_carga, 1.3, Centro),
        ("Mfx", 1.2, Centro),
        ("Mfy", 1.2, Centro),
        ("−Msx", 1.2, Centro),
        ("−Msy", 1.2, Centro),
        ("Acero X", 2.6, Centro),
        ("Acero Y", 2.6, Centro),
    ]
}

const COLUMNAS_APOYOS: [Columna; 8] = [
    ("Borde", 1.7, Centro),
    ("Mu", 1.6, Centro),
    ("DAs (cm²/m)", 2.0, Centro),
    ("Disponer", 3.3, Centro),
    ("Borde", 1.7, Centro),
    ("Mu", 1.6, Centro),
    ("DAs (cm²/m)", 2.0, Centro),
    ("Disponer", 3.3, Centro),
];

fn filas_de_losas(nv: &Nivel, s: Sistema) -> Vec<Vec<String>> {
    let con_acero = nv.ax.keys().chain(nv.ay.keys());
    let ids: BTreeSet<u32> = nv
        .esp
        .keys()
        .chain(nv.mom.keys())
        .chain(con_acero)
        .copied()
        .collect();
    ids.into_iter().map(|id| fila_de_losa(nv, id, s)).collect()
}

/// Geometría y carga salen del listado, que es con lo que se calcularon los momentos; el
/// `.DL` solo cubre las losas que no están en él. La carga y los momentos llegan escritos por el
/// listado: se convierten al imprimir, sin tocar lo leído.
fn fila_de_losa(nv: &Nivel, id: u32, s: Sistema) -> Vec<String> {
    let (carga, momento) = (s.carga_de_losa(), s.momento_por_metro());
    let (e, m) = (nv.esp.get(&id), nv.mom.get(&id));
    let primero = |a: Option<&String>, b: Option<&String>| {
        a.or(b).cloned().unwrap_or_else(|| FALTA.to_owned())
    };
    let del_listado = |campo: fn(&crate::losas::Momentos) -> &String| primero(m.map(campo), None);
    let del_momento =
        |campo: fn(&crate::losas::Momentos) -> &String| momento.de_texto(&del_listado(campo), 0);
    let condicion = e
        .map(|e| e.cond.replace("id", "1D"))
        .filter(|c| !c.is_empty());
    let espesor = m
        .and_then(|m| m.h_cm.parse::<f64>().ok())
        .map(|cm| format!("{:.3}", cm / 100.0));
    vec![
        id.to_string(),
        primero(m.map(|m| &m.lx), e.map(|e| &e.lx)),
        primero(m.map(|m| &m.ly), e.map(|e| &e.ly)),
        condicion.unwrap_or_else(|| FALTA.to_owned()),
        primero(espesor.as_ref(), e.map(|e| &e.h)),
        del_listado(|m| &m.tipo),
        carga.de_texto(
            &primero(m.map(|m| &m.q), nv.carga.get(&id).map(|c| &c.qu)),
            0,
        ),
        del_momento(|m| &m.mfx),
        del_momento(|m| &m.mfy),
        del_momento(|m| &m.msx),
        del_momento(|m| &m.msy),
        primero(nv.ax.get(&id).map(|a| &a.barra), None),
        primero(nv.ay.get(&id).map(|a| &a.barra), None),
    ]
}

/// Los bordes en dos mitades, una al lado de la otra.
fn filas_de_apoyos(apoyos: &[Apoyo], momento: Magnitud) -> Vec<Vec<String>> {
    let (izquierda, derecha) = apoyos.split_at(apoyos.len().div_ceil(2));
    let celdas = |a: Option<&Apoyo>| match a {
        Some(a) => [
            format!("{}–{}", a.i, a.j),
            momento.de_texto(&a.mu, 0),
            a.acero_adicional.clone(),
            a.barra.clone(),
        ],
        None => std::array::from_fn(|_| FALTA.to_owned()),
    };
    izquierda
        .iter()
        .enumerate()
        .map(|(i, a)| [celdas(Some(a)), celdas(derecha.get(i))].concat())
        .collect()
}
