//! Lo que la ventana tiene abierto: niveles de losas, verificaciones y textos de la memoria.

use std::path::{Path, PathBuf};

use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{
    leer_json, niveles_cambiados, niveles_del_manifiesto, Datos, FuenteNivel,
};
use cdcrd_nucleo::losas::Nivel;
use cdcrd_nucleo::proyecto::{Contenido, EXTENSION};
use cdcrd_nucleo::verificaciones::Verificacion;
use cdcrd_nucleo::{memoria, ErrorNucleo, Resultado};

#[derive(Default, Clone)]
pub struct Proyecto {
    pub niveles: Vec<FuenteNivel>,
    pub datos: Option<Datos>,
    pub cfg: Memoria,
    pub verificaciones: Vec<Verificacion>,
    /// Archivo `.cdcrd` abierto o donde se guardó por última vez.
    pub ruta: Option<PathBuf>,
    /// Carpeta del último archivo abierto; ahí se propone guardar.
    pub carpeta: Option<PathBuf>,
    /// Carpeta de donde salió `cfg`; ahí se buscan primero sus imágenes.
    carpeta_cfg: Option<PathBuf>,
    /// Lo último guardado, para saber si hay cambios.
    guardado: Contenido,
}

fn con_extension(ruta: &Path, extension: &str) -> bool {
    ruta.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// Archivo del mismo nombre y otra extensión, sin distinguir mayúsculas.
fn hermano(ruta: &Path, extension: &str) -> Option<PathBuf> {
    [extension.to_uppercase(), extension.to_lowercase()]
        .iter()
        .map(|e| ruta.with_extension(e))
        .find(|p| p.is_file())
}

/// Windows no distingue mayúsculas en las rutas; al resolverlas quedan escritas igual.
fn es_el_mismo(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

impl Proyecto {
    /// Abre un proyecto, que sustituye a todo lo abierto, o añade a este listados `.TXT`, sus
    /// `.DL`, un manifiesto o un `memoria.json`. Devuelve un aviso si hay algo que revisar.
    pub fn abrir(&mut self, rutas: &[PathBuf]) -> Resultado<Option<String>> {
        if let [ruta] = rutas {
            if es_proyecto(ruta) {
                let (abierto, aviso) = Self::del_archivo(ruta)?;
                *self = abierto;
                return Ok(aviso);
            }
        }
        if rutas.iter().any(|r| es_proyecto(r)) {
            return Err(ErrorNucleo::Entrada(
                "abra el proyecto solo y añada después los demás archivos".into(),
            ));
        }
        // Se trabaja en una copia: si un archivo falla, lo que estaba abierto queda como estaba.
        let mut nuevo = self.clone();
        // Primero los `.json`: un manifiesto sustituye los niveles, y borraría los recién puestos.
        let (json, listados): (Vec<&PathBuf>, Vec<_>) =
            rutas.iter().partition(|r| con_extension(r, "json"));
        for ruta in json {
            nuevo.abrir_json(ruta)?;
        }
        for ruta in listados {
            nuevo.agregar_nivel(ruta)?;
        }
        let previos = nuevo.contenido();
        nuevo.datos = previos.datos()?;
        nuevo.carpeta = rutas.last().and_then(|r| r.parent()).map(Path::to_path_buf);
        // Un nivel al que se le acaba de añadir su `.DL` cambia porque se pidió.
        let igual_que_antes = |n: &&Nivel| {
            let mut fuentes = self.niveles.iter().filter(|f| previos.niveles.contains(f));
            fuentes.any(|f| f.nombre == n.nombre)
        };
        let leidos: Vec<Nivel> = nuevo.leidos().filter(igual_que_antes).cloned().collect();
        let cambiados = niveles_cambiados(&leidos, &previos.lecturas);
        *self = nuevo;
        Ok((!cambiados.is_empty()).then(|| {
            format!(
                "Mientras estaba abierto cambió el listado de {}. Ya se muestra el nuevo: revíselo.",
                cambiados.join(", ")
            )
        }))
    }

    /// Lo que ya está escrito y se perdería al abrir `rutas`, para preguntarlo antes.
    pub fn se_perderia(&self, rutas: &[PathBuf]) -> Vec<&'static str> {
        let trae = |clave: &str| {
            let mut json = rutas.iter().filter(|r| con_extension(r, "json"));
            json.any(|r| leer_json(r).is_ok_and(|v| v.get(clave).is_some()))
        };
        let textos = self.cfg != Memoria::default() && trae("portada");
        let niveles = !self.niveles.is_empty() && trae("niveles");
        [
            (textos, "los textos del documento"),
            (niveles, "los niveles de losas"),
        ]
        .into_iter()
        .filter_map(|(si, que)| si.then_some(que))
        .collect()
    }

    fn del_archivo(ruta: &Path) -> Resultado<(Self, Option<String>)> {
        let c = Contenido::abrir(ruta)?;
        let carpeta = ruta.parent().map(Path::to_path_buf);
        let datos = c.datos()?;
        let leidos = datos.as_ref().map_or(&[][..], |d| &d.niveles);
        let cambiados = niveles_cambiados(leidos, &c.lecturas);
        let mut p = Self {
            datos,
            niveles: c.niveles,
            cfg: c.memoria,
            verificaciones: c.verificaciones,
            ruta: Some(ruta.to_path_buf()),
            carpeta: carpeta.clone(),
            carpeta_cfg: carpeta,
            guardado: Contenido::default(),
        };
        p.guardado = p.contenido();
        if cambiados.is_empty() {
            return Ok((p, None));
        }
        // Lo que hay en pantalla ya no es lo guardado.
        p.guardado.lecturas = c.lecturas;
        let aviso = format!(
            "Desde que se guardó el proyecto cambió el listado de {}. Ya se muestra el nuevo: \
             revíselo y guarde.",
            cambiados.join(", ")
        );
        Ok((p, Some(aviso)))
    }

    fn contenido(&self) -> Contenido {
        Contenido {
            niveles: self.niveles.clone(),
            lecturas: self.leidos().cloned().collect(),
            memoria: self.cfg.clone(),
            verificaciones: self.verificaciones.clone(),
        }
    }

    pub fn sin_guardar(&self) -> bool {
        // Sin copiar nada: la ventana lo pregunta en cada cuadro.
        let g = &self.guardado;
        self.niveles != g.niveles
            || self.cfg != g.memoria
            || self.verificaciones != g.verificaciones
            || !self.leidos().eq(&g.lecturas)
    }

    pub fn guardar(&mut self, ruta: &Path) -> Resultado<()> {
        let contenido = self.contenido();
        contenido.guardar(ruta)?;
        self.guardado = contenido;
        self.ruta = Some(ruta.to_path_buf());
        self.carpeta = ruta.parent().map(Path::to_path_buf);
        Ok(())
    }

    /// Nombre para el título de la ventana.
    pub fn nombre(&self) -> String {
        self.ruta
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(|| "Sin título".into(), |n| n.to_string_lossy().into_owned())
    }

    fn abrir_json(&mut self, ruta: &Path) -> Resultado<()> {
        let v = leer_json(ruta)?;
        if v.get("portada").is_some() {
            let carpeta = ruta.parent().unwrap_or(Path::new("")).to_path_buf();
            self.cfg = Memoria::leer(ruta)?.con_imagenes_de(&carpeta);
            self.carpeta_cfg = Some(carpeta);
        } else if v.get("niveles").is_some() {
            self.niveles = niveles_del_manifiesto(ruta)?;
            // Son otros niveles: las lecturas de los anteriores no les sirven de respaldo.
            self.datos = None;
        } else {
            return Err(ErrorNucleo::formato(
                ruta,
                "no es un fuentes.json ni un memoria.json",
            ));
        }
        Ok(())
    }

    fn agregar_nivel(&mut self, ruta: &Path) -> Resultado<()> {
        let (txt, dl) = if con_extension(ruta, "txt") {
            (Some(ruta.to_path_buf()), hermano(ruta, "dl"))
        } else if con_extension(ruta, "dl") {
            (hermano(ruta, "txt"), Some(ruta.to_path_buf()))
        } else {
            return Err(ErrorNucleo::Entrada(format!(
                "{} no es un listado .TXT, un .DL ni un .json",
                ruta.display()
            )));
        };
        let Some(txt) = txt else {
            return Err(ErrorNucleo::Entrada(format!(
                "falta el listado .TXT de {}; expórtelo desde Losas.exe en la misma carpeta",
                ruta.display()
            )));
        };
        let abierto = |n: &&mut FuenteNivel| n.txt.as_deref().is_some_and(|t| es_el_mismo(t, &txt));
        if let Some(n) = self.niveles.iter_mut().find(abierto) {
            n.dl = dl.or(n.dl.take());
            return Ok(());
        }
        let nombre = self.nombre_libre(&txt);
        self.niveles.push(FuenteNivel {
            nombre,
            txt: Some(txt),
            dl,
        });
        Ok(())
    }

    /// Nombre del archivo; si ya hay un nivel así, se le añade la carpeta o un número.
    fn nombre_libre(&self, txt: &Path) -> String {
        let texto =
            |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
        let nombre = texto(txt.file_stem());
        let carpeta = texto(txt.parent().and_then(Path::file_name));
        let libre = |x: &String| {
            let ocupado = |n: &FuenteNivel| n.nombre.to_lowercase() == x.to_lowercase();
            !self.niveles.iter().any(ocupado)
        };
        [nombre.clone(), format!("{nombre} ({carpeta})")]
            .into_iter()
            .chain((2..).map(|i| format!("{nombre} {i}")))
            .find(libre)
            .unwrap_or(nombre)
    }

    pub fn quitar(&mut self, i: usize) -> Resultado<()> {
        if i >= self.niveles.len() {
            return Ok(());
        }
        let restantes = self
            .leidos()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, n)| n.clone());
        let datos = Datos::de_niveles(restantes.collect())?;
        self.niveles.remove(i);
        self.datos = (!self.niveles.is_empty()).then_some(datos);
        Ok(())
    }

    /// Cambia el nombre del nivel y lo lleva a los datos y a sus avisos.
    pub fn renombrar(&mut self, i: usize, nombre: &str) -> Resultado<()> {
        let nombre = nombre.trim();
        if nombre.is_empty() || i >= self.niveles.len() {
            return Ok(());
        }
        let mut leidos: Vec<_> = self.leidos().cloned().collect();
        if let Some(n) = leidos.get_mut(i) {
            nombre.clone_into(&mut n.nombre);
        }
        self.datos = Some(Datos::de_niveles(leidos)?);
        nombre.clone_into(&mut self.niveles[i].nombre);
        Ok(())
    }

    fn leidos(&self) -> impl Iterator<Item = &Nivel> {
        self.datos.iter().flat_map(|d| &d.niveles)
    }

    /// Hay algo que escribir en la memoria.
    pub fn hay_contenido(&self) -> bool {
        self.datos.is_some() || self.verificaciones.iter().any(|v| v.en_memoria)
    }

    /// Escribe el Word; devuelve las observaciones que deja en él.
    pub fn generar(&mut self, salida: &Path) -> Resultado<Vec<String>> {
        if !self.hay_contenido() {
            return Err(ErrorNucleo::Entrada(
                "agregue un nivel de losas o marque una verificación para la memoria".into(),
            ));
        }
        let en_disco = self.contenido().datos()?;
        if en_disco != self.datos {
            let previos: Vec<Nivel> = self.leidos().cloned().collect();
            self.datos = en_disco;
            let leidos: Vec<Nivel> = self.leidos().cloned().collect();
            let que = if niveles_cambiados(&leidos, &previos).is_empty() {
                "cambió lo que se pudo leer de los listados; vea los avisos sobre la tabla"
            } else {
                "los listados cambiaron desde que se abrieron; la tabla ya muestra los nuevos"
            };
            return Err(ErrorNucleo::Entrada(format!(
                "{que}. Revísela y vuelva a generar"
            )));
        }
        let carpetas: Vec<PathBuf> = [
            self.carpeta_cfg.as_deref(),
            self.carpeta.as_deref(),
            salida.parent(),
        ]
        .into_iter()
        .flatten()
        .map(Path::to_path_buf)
        .collect();
        let entrada = memoria::Entrada {
            cfg: &self.cfg,
            datos: &en_disco.unwrap_or_default(),
            verificaciones: &self.verificaciones,
            carpetas_imagenes: &carpetas,
        };
        Ok(memoria::generar_archivo(entrada, salida)?.observaciones)
    }
}

pub fn es_proyecto(ruta: &Path) -> bool {
    con_extension(ruta, EXTENSION)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ejemplo(archivo: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../calculo/memoria-diseno/ejemplo")
            .join(archivo)
    }

    #[test]
    fn empareja_el_listado_con_su_archivo_de_datos() {
        let mut p = Proyecto::default();
        p.abrir(&[
            ejemplo("sistema_demo_27_losas.TXT"),
            ejemplo("sistema_demo_27_losas.DL"),
        ])
        .unwrap();
        assert_eq!(p.niveles.len(), 1);
        assert_eq!(p.datos.as_ref().unwrap().niveles[0].esp.len(), 27);
        p.renombrar(0, "Entrepiso").unwrap();
        assert_eq!(p.datos.as_ref().unwrap().niveles[0].nombre, "Entrepiso");
        p.quitar(0).unwrap();
        assert!(p.datos.is_none());
    }

    #[test]
    fn un_archivo_malo_no_borra_lo_abierto() {
        let mut p = Proyecto::default();
        p.abrir(&[ejemplo("fuentes.json")]).unwrap();
        assert!(p.abrir(&["plano.dwg".into()]).is_err());
        assert_eq!(p.niveles.len(), 1);
        assert!(p.datos.is_some());
    }

    /// Carpeta temporal propia de cada prueba; se borra al terminar.
    struct Temporal(PathBuf);

    impl Temporal {
        fn nueva(nombre: &str) -> Self {
            let c = std::env::temp_dir().join(format!("cdcrd-{nombre}-{}", std::process::id()));
            std::fs::create_dir_all(&c).unwrap();
            Self(c)
        }

        fn copiar(&self, de: &str, a: &str) -> PathBuf {
            let destino = self.0.join(a);
            std::fs::create_dir_all(destino.parent().unwrap()).unwrap();
            std::fs::copy(ejemplo(de), &destino).unwrap();
            destino
        }
    }

    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const TXT: &str = "sistema_demo_27_losas.TXT";
    const DL: &str = "sistema_demo_27_losas.DL";

    #[test]
    fn el_mismo_nivel_no_entra_dos_veces_y_admite_su_dl_despues() {
        let c = Temporal::nueva("nivel");
        let txt = c.copiar(TXT, "a.txt");
        let mut p = Proyecto::default();
        p.abrir(std::slice::from_ref(&txt)).unwrap();
        assert!(p.niveles[0].dl.is_none());
        let dl = c.copiar(DL, "a.DL");
        p.abrir(&[dl, txt]).unwrap();
        assert_eq!(p.niveles.len(), 1);
        assert_eq!(p.datos.as_ref().unwrap().niveles[0].esp.len(), 27);
    }

    #[test]
    fn dos_listados_con_el_mismo_nombre_se_distinguen() {
        let c = Temporal::nueva("nombres");
        let rutas = [c.copiar(TXT, "N1/LOSAS.TXT"), c.copiar(TXT, "N2/LOSAS.TXT")];
        let mut p = Proyecto::default();
        p.abrir(&rutas).unwrap();
        assert_eq!(p.niveles[1].nombre, "LOSAS (N2)");
        assert!(p.renombrar(1, "losas").is_err());
        assert_eq!(p.niveles[1].nombre, "LOSAS (N2)");
        // Quitar y renombrar no dependen de que los archivos sigan ahí.
        std::fs::remove_file(&rutas[0]).unwrap();
        p.renombrar(1, "Techo").unwrap();
        p.quitar(0).unwrap();
        assert_eq!(p.datos.as_ref().unwrap().niveles[0].nombre, "Techo");
    }

    #[test]
    fn rechaza_un_manifiesto_que_pide_lo_que_no_lee() {
        let c = Temporal::nueva("manifiesto");
        let man = c.0.join("fuentes.json");
        std::fs::write(&man, r#"{"niveles": [], "bloques": [{"etabs": "a.EDB"}]}"#).unwrap();
        let e = Proyecto::default().abrir(&[man]).unwrap_err().to_string();
        assert!(e.contains("ETABS"), "{e}");
    }

    #[test]
    fn no_escribe_el_word_con_una_lectura_vieja() {
        let c = Temporal::nueva("vieja");
        let txt = c.copiar(TXT, "a.TXT");
        let mut p = Proyecto::default();
        p.abrir(std::slice::from_ref(&txt)).unwrap();
        let bytes = std::fs::read(&txt).unwrap();
        let texto: String = bytes.iter().map(|&b| char::from(b)).collect();
        let nuevo: Vec<u8> = texto
            .replace("4.413", "5.555")
            .chars()
            .map(|c| c as u8)
            .collect();
        std::fs::write(&txt, nuevo).unwrap();
        let salida = c.0.join("m.docx");
        assert!(p
            .generar(&salida)
            .unwrap_err()
            .to_string()
            .contains("cambiaron"));
        assert!(!salida.exists());
        assert_eq!(p.datos.as_ref().unwrap().niveles[0].mom[&2].msy, "5.555");
        p.generar(&salida).unwrap();
    }

    #[test]
    fn se_guarda_y_se_vuelve_a_abrir() {
        let c = Temporal::nueva("guardar");
        let ruta = c.0.join("edificio.cdcrd");
        let mut p = Proyecto::default();
        assert!(!p.sin_guardar());
        p.abrir(&[c.copiar(TXT, "a.TXT")]).unwrap();
        p.cfg.portada.titulo = "Edificio de prueba".into();
        assert!(p.sin_guardar());
        p.guardar(&ruta).unwrap();
        assert!(!p.sin_guardar());
        assert_eq!(p.nombre(), "edificio");

        let mut otro = Proyecto::default();
        otro.abrir(std::slice::from_ref(&ruta)).unwrap();
        assert!(!otro.sin_guardar());
        assert_eq!(otro.cfg.portada.titulo, "Edificio de prueba");
        assert_eq!(otro.datos, p.datos);
        assert!(otro.abrir(&[ruta, c.0.join("a.TXT")]).is_err());
        assert_eq!(otro.niveles.len(), 1);
    }

    /// El listado con un valor cambiado, en Latin-1 como lo escribe Losas.exe.
    fn cambiar(txt: &Path) {
        let bytes = std::fs::read(txt).unwrap();
        let texto: String = bytes.iter().map(|&b| char::from(b)).collect();
        let nuevo = texto.replace("4.413", "5.555");
        std::fs::write(txt, nuevo.chars().map(|c| c as u8).collect::<Vec<_>>()).unwrap();
    }

    #[test]
    fn un_manifiesto_no_hereda_las_lecturas_de_otro_edificio() {
        let c = Temporal::nueva("hereda");
        let mut p = Proyecto::default();
        p.abrir(&[c.copiar(TXT, "a.TXT")]).unwrap();
        p.renombrar(0, "Nivel 1").unwrap();
        let man = c.0.join("fuentes.json");
        std::fs::write(
            &man,
            r#"{"niveles": [{"nombre": "Nivel 1", "txt": "otro.TXT"}]}"#,
        )
        .unwrap();
        assert_eq!(
            p.se_perderia(std::slice::from_ref(&man)),
            ["los niveles de losas"]
        );
        let e = p.abrir(&[man]).unwrap_err().to_string();
        assert!(e.contains("no existe el listado"), "{e}");
        assert_eq!(p.datos.as_ref().unwrap().niveles.len(), 1);
    }

    #[test]
    fn avisa_si_el_listado_cambio_entre_sesiones() {
        let c = Temporal::nueva("sesiones");
        let (txt, ruta) = (c.copiar(TXT, "a.TXT"), c.0.join("p.cdcrd"));
        let mut p = Proyecto::default();
        p.abrir(std::slice::from_ref(&txt)).unwrap();
        p.guardar(&ruta).unwrap();
        cambiar(&txt);
        let mut otro = Proyecto::default();
        let aviso = otro.abrir(std::slice::from_ref(&ruta)).unwrap();
        assert!(aviso.unwrap().contains("cambió el listado de a"));
        assert!(otro.sin_guardar());
        // Si solo falta, no hay cambio que guardar: los datos son los mismos.
        p.abrir(&[txt.clone(), c.copiar(TXT, "a.TXT")]).unwrap();
        p.guardar(&ruta).unwrap();
        std::fs::remove_file(&txt).unwrap();
        assert!(otro.abrir(&[ruta]).unwrap().is_none());
        assert!(!otro.sin_guardar());
        assert_eq!(otro.datos.unwrap().avisos.len(), 1);
    }

    #[test]
    fn las_imagenes_de_otra_carpeta_no_se_pierden_al_reabrir() {
        let c = Temporal::nueva("imagenes");
        let logo = c.copiar(TXT, "textos/logo.png");
        let json = c.0.join("textos/memoria.json");
        std::fs::write(
            &json,
            r#"{"portada": {"logo": "logo.png", "imagen": "falta.png"}}"#,
        )
        .unwrap();
        let mut p = Proyecto::default();
        p.abrir(&[json]).unwrap();
        assert_eq!(Path::new(&p.cfg.portada.logo), logo);
        assert_eq!(p.cfg.portada.imagen, "falta.png");
        let ruta = c.0.join("p.cdcrd");
        p.guardar(&ruta).unwrap();
        let texto = std::fs::read_to_string(&ruta).unwrap();
        assert!(texto.contains(r#""logo": "textos/logo.png""#));
    }

    #[test]
    fn avisa_si_un_listado_cambio_con_el_proyecto_abierto() {
        let c = Temporal::nueva("abierto");
        let (a, b) = (c.copiar(TXT, "a.TXT"), c.copiar(TXT, "b.TXT"));
        let mut p = Proyecto::default();
        assert!(p.abrir(std::slice::from_ref(&a)).unwrap().is_none());
        assert!(p.abrir(std::slice::from_ref(&b)).unwrap().is_none());
        cambiar(&a);
        let aviso = p.abrir(&[c.copiar(TXT, "c.TXT")]).unwrap().unwrap();
        assert!(aviso.contains("cambió el listado de a."), "{aviso}");
        // Si solo falta, no se dice que haya datos nuevos.
        std::fs::remove_file(&b).unwrap();
        let e = p.generar(&c.0.join("m.docx")).unwrap_err().to_string();
        assert!(e.contains("vea los avisos"), "{e}");
        assert!(p.generar(&c.0.join("m.docx")).is_ok());
    }

    #[test]
    fn un_listado_junto_a_un_manifiesto_no_se_pierde() {
        let c = Temporal::nueva("juntos");
        let (a, _) = (c.copiar(TXT, "a.TXT"), c.copiar(TXT, "b.TXT"));
        let man = c.0.join("fuentes.json");
        std::fs::write(
            &man,
            r#"{"niveles": [{"nombre": "Techo", "txt": "b.TXT"}]}"#,
        )
        .unwrap();
        let mut p = Proyecto::default();
        p.abrir(&[a, man]).unwrap();
        let nombres: Vec<_> = p.niveles.iter().map(|n| n.nombre.as_str()).collect();
        assert_eq!(nombres, ["Techo", "a"]);
    }

    #[test]
    fn guardar_como_en_otra_carpeta_conserva_las_imagenes() {
        let c = Temporal::nueva("otra-carpeta");
        let logo = c.copiar(TXT, "A/textos/logo.png");
        let mut p = Proyecto::default();
        p.cfg.portada.logo = "textos/logo.png".into();
        p.guardar(&c.0.join("A/p.cdcrd")).unwrap();
        let mut q = Proyecto::default();
        q.abrir(&[c.0.join("A/p.cdcrd")]).unwrap();
        assert!(!q.sin_guardar());
        std::fs::create_dir_all(c.0.join("B")).unwrap();
        q.guardar(&c.0.join("B/p.cdcrd")).unwrap();
        let mut r = Proyecto::default();
        r.abrir(&[c.0.join("B/p.cdcrd")]).unwrap();
        assert_eq!(Path::new(&r.cfg.portada.logo), logo);
    }

    #[test]
    fn hay_memoria_solo_con_verificaciones() {
        let c = Temporal::nueva("solo-verificaciones");
        let salida = c.0.join("m.docx");
        let mut p = Proyecto::default();
        assert!(p.generar(&salida).is_err());
        p.verificaciones
            .push(crate::interfaz::verificaciones::nueva("zapata"));
        let observaciones = p.generar(&salida).unwrap();
        assert!(salida.is_file());
        assert_eq!(observaciones.len(), 1, "{observaciones:?}");
        p.verificaciones[0].en_memoria = false;
        assert!(p.generar(&salida).is_err());
    }
}
