//! Dónde están los archivos que nombra `memoria.json`.

use std::path::{Path, PathBuf};

/// Archivo `nombre`. Una ruta completa vale tal cual. Una relativa se busca en las carpetas
/// del proyecto, en orden, y puede salir de ellas con `..`. No se busca en el directorio de
/// trabajo: allí ganaría, sin aviso, un archivo de otro proyecto con el mismo nombre. Solo
/// cuando no se dio ninguna carpeta la ruta se toma como está escrita.
pub(crate) fn hallar(nombre: &str, carpetas: &[PathBuf]) -> Option<PathBuf> {
    let escrita = Path::new(nombre);
    if es_completa(escrita) || carpetas.is_empty() {
        return escrita.is_file().then(|| escrita.to_path_buf());
    }
    carpetas
        .iter()
        .map(|c| c.join(escrita))
        .find(|p| p.is_file())
}

fn es_completa(ruta: &Path) -> bool {
    ruta.is_absolute() || ruta.has_root()
}

/// Lo que se añade al error de un archivo que no está en el proyecto cuando hay otro con ese
/// nombre en el directorio de trabajo: se dice, y no se usa.
pub(crate) fn si_esta_fuera(nombre: &str, carpetas: &[PathBuf]) -> &'static str {
    let escrita = Path::new(nombre);
    if es_completa(escrita) || carpetas.is_empty() || !escrita.is_file() {
        return "";
    }
    "; hay uno con ese nombre en el directorio de trabajo, que no es la carpeta del proyecto y no se usa: si es \
     ese, escriba su ruta completa"
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Carpeta temporal, que se borra sola, con un proyecto dentro.
    struct Carpeta(PathBuf);

    impl Carpeta {
        fn nueva(nombre: &str) -> Self {
            let c =
                std::env::temp_dir().join(format!("cdcrd-arch-{nombre}-{}", std::process::id()));
            std::fs::create_dir_all(c.join("proyecto")).unwrap();
            Self(c)
        }

        fn proyecto(&self) -> PathBuf {
            self.0.join("proyecto")
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Un archivo que está en el directorio de trabajo de las pruebas.
    const DE_AQUI: &str = "Cargo.toml";

    #[test]
    fn lo_del_directorio_de_trabajo_no_gana_ni_se_usa_sin_decirlo() {
        assert!(
            Path::new(DE_AQUI).is_file(),
            "las pruebas corren junto a {DE_AQUI}"
        );
        let c = Carpeta::nueva("fuera");
        let carpetas = [c.proyecto()];
        // No está en el proyecto: no se encuentra, y el error puede decir dónde sí hay uno.
        assert_eq!(hallar(DE_AQUI, &carpetas), None);
        assert!(si_esta_fuera(DE_AQUI, &carpetas).contains("no es la carpeta del proyecto"));
        // Con uno propio, gana el del proyecto.
        std::fs::write(c.proyecto().join(DE_AQUI), "x").unwrap();
        assert_eq!(hallar(DE_AQUI, &carpetas), Some(c.proyecto().join(DE_AQUI)));
        assert_eq!(si_esta_fuera("no-existe.json", &carpetas), "");
    }

    #[test]
    fn las_carpetas_se_miran_en_orden_y_se_puede_salir_del_proyecto_a_proposito() {
        let c = Carpeta::nueva("orden");
        let otra = c.0.join("otra");
        std::fs::create_dir_all(&otra).unwrap();
        std::fs::write(otra.join("d.json"), "1").unwrap();
        std::fs::write(c.0.join("fuera.json"), "1").unwrap();
        let carpetas = [c.proyecto(), otra.clone()];
        assert_eq!(hallar("d.json", &carpetas), Some(otra.join("d.json")));
        std::fs::write(c.proyecto().join("d.json"), "1").unwrap();
        assert_eq!(
            hallar("d.json", &carpetas),
            Some(c.proyecto().join("d.json"))
        );
        // Con «..» respecto del proyecto, o con la ruta completa.
        let con_puntos = hallar("../fuera.json", &carpetas);
        assert_eq!(con_puntos, Some(c.proyecto().join("../fuera.json")));
        let completa = c.0.join("fuera.json");
        let escrita = completa.to_string_lossy();
        assert_eq!(hallar(&escrita, &carpetas), Some(completa.clone()));
        assert_eq!(si_esta_fuera(&escrita, &carpetas), "");
        assert_eq!(
            hallar(&c.0.join("nada.json").to_string_lossy(), &carpetas),
            None
        );
    }

    #[test]
    fn sin_carpetas_la_ruta_se_toma_como_esta_escrita() {
        assert_eq!(hallar(DE_AQUI, &[]), Some(PathBuf::from(DE_AQUI)));
        assert_eq!(hallar("no-existe.json", &[]), None);
        assert_eq!(si_esta_fuera(DE_AQUI, &[]), "");
    }
}
