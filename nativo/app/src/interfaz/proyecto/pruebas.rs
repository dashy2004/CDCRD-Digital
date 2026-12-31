//! Abrir, guardar y generar desde la ventana, sin mostrarla.

use super::super::pruebas::libros::{libro_con_hojas, libro_del_nivel};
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
    assert_eq!(p.fuentes.niveles.len(), 1);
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
    assert_eq!(p.fuentes.niveles.len(), 1);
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
    assert!(p.fuentes.niveles[0].dl.is_none());
    let dl = c.copiar(DL, "a.DL");
    p.abrir(&[dl, txt]).unwrap();
    assert_eq!(p.fuentes.niveles.len(), 1);
    assert_eq!(p.datos.as_ref().unwrap().niveles[0].esp.len(), 27);
}

#[test]
fn dos_listados_con_el_mismo_nombre_se_distinguen() {
    let c = Temporal::nueva("nombres");
    let rutas = [c.copiar(TXT, "N1/LOSAS.TXT"), c.copiar(TXT, "N2/LOSAS.TXT")];
    let mut p = Proyecto::default();
    p.abrir(&rutas).unwrap();
    assert_eq!(p.fuentes.niveles[1].nombre, "LOSAS (N2)");
    assert!(p.renombrar(1, "losas").is_err());
    assert_eq!(p.fuentes.niveles[1].nombre, "LOSAS (N2)");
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
        .contains("cambió el listado de a"));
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
    assert_eq!(otro.fuentes.niveles.len(), 1);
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

/// Un listado y un libro con las hojas «Espesor N1» y «Carga N1».
fn con_libro(c: &Temporal) -> (Proyecto, PathBuf) {
    let mut p = Proyecto::default();
    p.abrir(&[c.copiar(TXT, "a.TXT")]).unwrap();
    let libro = c.0.join("cargas.xlsx");
    libro_del_nivel(&libro, "N1", &p.lectura.niveles[0]);
    p.abrir(std::slice::from_ref(&libro)).unwrap();
    (p, libro)
}

fn hojas(p: &Proyecto) -> Option<&str> {
    let nivel = &p.datos.as_ref().unwrap().niveles[0];
    nivel.hojas.as_ref().map(|h| h.espesor.as_str())
}

#[test]
fn el_nivel_toma_las_hojas_de_su_nombre_y_las_conserva_al_renombrarlo() {
    let c = Temporal::nueva("libro");
    let (mut p, _) = con_libro(&c);
    assert!(hojas(&p).is_none());
    assert!(p.datos.as_ref().unwrap().avisos[0].contains("no tiene la hoja «Espesor a»"));
    p.renombrar(0, "N1").unwrap();
    assert_eq!(hojas(&p), Some("Espesor N1"));
    assert!(p.datos.as_ref().unwrap().avisos.is_empty());
    p.renombrar(0, "Entrepiso").unwrap();
    assert_eq!(hojas(&p), Some("Espesor N1"));
    p.usar_hojas(0, &Hojas::Ninguna).unwrap();
    assert!(hojas(&p).is_none() && p.datos.as_ref().unwrap().avisos.is_empty());
    p.usar_hojas(0, &Hojas::De("N1".into())).unwrap();
    assert_eq!(hojas(&p), Some("Espesor N1"));
    p.quitar(0).unwrap();
    assert_eq!(p.datos.as_ref().unwrap().sobrecarga.len(), 2);
    p.quitar_libro().unwrap();
    assert!(p.datos.is_none());
}

#[test]
fn el_libro_se_guarda_y_avisa_si_cambia() {
    let c = Temporal::nueva("libro-cambia");
    let (mut p, libro) = con_libro(&c);
    p.renombrar(0, "N1").unwrap();
    let (ruta, salida) = (c.0.join("p.cdcrd"), c.0.join("m.docx"));
    p.guardar(&ruta).unwrap();
    assert!(!p.sin_guardar());
    p.cfg.portada.titulo = "Edificio".into();
    assert_eq!(p.generar(&salida).unwrap(), Vec::<String>::new());
    let otro_dia = |p: &Proyecto| {
        let mut nivel = p.lectura.niveles[0].clone();
        nivel.mom.get_mut(&1).unwrap().q = "9.000".into();
        libro_del_nivel(&libro, "N1", &nivel);
    };
    otro_dia(&p);
    let e = p.generar(&salida).unwrap_err().to_string();
    assert!(e.contains("cambió el libro de cargas"), "{e}");
    let avisos = &p.datos.as_ref().unwrap().avisos;
    assert!(avisos.iter().any(|a| a.contains("carga última distinta")));
    let mut otro = Proyecto::default();
    let aviso = otro.abrir(&[ruta]).unwrap().unwrap();
    assert!(aviso.contains("cambió el libro de cargas"), "{aviso}");
    assert!(otro.sin_guardar());
}

#[test]
fn dejar_de_usar_una_hoja_no_parece_un_cambio_del_libro() {
    let c = Temporal::nueva("hoja-propia");
    let (mut p, libro) = con_libro(&c);
    let nivel = p.lectura.niveles[0].clone();
    libro_con_hojas(&libro, "Losas PB", "Peso PB", &nivel);
    let man = c.0.join("fuentes.json");
    std::fs::write(
        &man,
        r#"{"niveles": [{"nombre": "PB", "txt": "a.TXT", "hoja_espesor": "Losas PB",
            "hoja_carga": "Peso PB"}], "cargas": {"libro": "cargas.xlsx"}}"#,
    )
    .unwrap();
    p.abrir(&[man]).unwrap();
    assert_eq!(hojas(&p), Some("Losas PB"));
    p.renombrar(0, "Planta baja").unwrap();
    assert_eq!(hojas(&p), Some("Losas PB"));
    p.usar_hojas(0, &Hojas::Ninguna).unwrap();
    assert!(p.generar(&c.0.join("m.docx")).is_ok());
}

#[test]
fn renombrar_no_cambia_las_hojas_elegidas_a_mano() {
    let c = Temporal::nueva("a-mano");
    let (mut p, libro) = con_libro(&c);
    p.usar_hojas(0, &Hojas::De("N1".into())).unwrap();
    let nivel = p.lectura.niveles[0].clone();
    // Un libro distinto deja sin efecto lo elegido en el anterior.
    let otro = c.0.join("otro.xlsx");
    libro_del_nivel(&otro, "a", &nivel);
    let mut q = p.clone();
    q.abrir(&[otro]).unwrap();
    assert_eq!(hojas(&q), Some("Espesor a"));
    libro_del_nivel(&libro, "N1", &nivel);
    p.renombrar(0, "Techo").unwrap();
    assert_eq!(hojas(&p), Some("Espesor N1"));
}

#[test]
fn otro_libro_sustituye_al_anterior_y_no_hereda_su_lectura() {
    let c = Temporal::nueva("otro-libro");
    let (mut p, libro) = con_libro(&c);
    let malo = c.copiar(TXT, "otro.xlsx");
    assert_eq!(
        p.se_perderia(std::slice::from_ref(&malo)),
        ["el libro de cargas"]
    );
    assert!(p.se_perderia(std::slice::from_ref(&libro)).is_empty());
    assert!(p.abrir(std::slice::from_ref(&malo)).is_err());
    assert_eq!(p.fuentes.cargas.as_ref(), Some(&libro));
    assert!(p
        .abrir(&[libro, malo])
        .unwrap_err()
        .to_string()
        .contains("un solo libro"));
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
    let nombres: Vec<_> = p
        .fuentes
        .niveles
        .iter()
        .map(|n| n.nombre.as_str())
        .collect();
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
