//! Los textos de `memoria.json` pasan por el mismo lector que los capítulos: la portada o la
//! hoja de control pueden llevar datos `{{…}}`, citas `[[…]]` y fórmulas `$…$`.
//!
//! Se escriben como texto corrido: los datos y las citas salen completos; la negrita, la
//! cursiva y los subíndices no tienen dónde ir.

use serde_json::Value;

use super::citas::en_texto;
use super::lector::Lector;
use crate::config::Memoria;

/// Claves cuyos textos son rutas de archivo: no se leen como texto del documento.
const RUTAS: [&str; 6] = [
    "capitulos",
    "datos_capitulos",
    "imagen",
    "logo",
    "ruta",
    "vistas_bloque",
];

/// El texto lleva algo que el lector cambia.
fn lleva_marcas(texto: &str) -> bool {
    texto.contains("{{") || texto.contains("[[") || texto.contains('$')
}

impl Lector<'_> {
    /// `memoria.json` con sus datos, citas y fórmulas ya escritos. `None` si no lleva ninguno,
    /// si la memoria no tiene capítulos propios ni datos, o si algo falló; en ese caso queda
    /// anotado.
    pub fn memoria(&mut self, cfg: &Memoria) -> Option<Memoria> {
        if cfg.datos_capitulos.is_empty() && cfg.capitulos.is_empty() {
            return None;
        }
        let mut v = serde_json::to_value(cfg).ok()?;
        self.en("memoria.json");
        let antes = self.errores.len();
        let cambiados = self.escribir_textos(&mut v);
        if cambiados == 0 || self.errores.len() > antes {
            return None;
        }
        Memoria::desde_json(v).ok()
    }

    /// Escribe todos los textos que llevan marcas y dice cuántos eran.
    fn escribir_textos(&mut self, v: &mut Value) -> usize {
        match v {
            Value::String(s) if lleva_marcas(s) => {
                let tramos = self.tramos(s);
                *s = en_texto(&tramos, &self.claves());
                1
            }
            Value::Array(a) => a.iter_mut().map(|x| self.escribir_textos(x)).sum::<usize>(),
            Value::Object(o) => o
                .iter_mut()
                .filter(|(clave, _)| !RUTAS.contains(&clave.as_str()))
                .map(|(_, x)| self.escribir_textos(x))
                .sum::<usize>(),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use crate::capitulos::fuentes::Fuentes;
    use crate::capitulos::lector::Lector;
    use crate::capitulos::numeros::Formato;
    use crate::capitulos::Clase;
    use crate::config::Memoria;

    fn leer(v: serde_json::Value) -> (Option<Memoria>, Vec<String>) {
        let f = Fuentes::de_ejemplo();
        let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
        l.declarar("vn", Clase::Ecuacion);
        let m = l.memoria(&Memoria::desde_json(v).unwrap());
        l.comprobar_citas();
        (m, l.errores)
    }

    #[test]
    fn cambia_las_marcas_de_los_textos_de_la_memoria() {
        let (m, errores) = leer(json!({
            "datos_capitulos": {"m": "m.json"},
            "portada": {"alcance": "Muro {{m.M3.nombre}}"},
            "control": {"estado": "Vu = {{m.M3.Vu|1}} kN"},
            "proyecto": [["Cortante", "{{m.M3.phiVn|0}} kN"]],
            "otra_clave": ["{{m.M3.fc}} MPa"]
        }));
        assert_eq!(errores, [] as [&str; 0]);
        let m = m.unwrap();
        assert_eq!(m.portada.alcance, "Muro Muro norte");
        assert_eq!(m.control.estado, "Vu = 1,180.0 kN");
        assert_eq!(m.proyecto[0].1, "1,462 kN");
        assert_eq!(m.otros["otra_clave"][0], "28 MPa");
        assert_eq!(m.datos_capitulos["m"].ruta, "m.json");
    }

    #[test]
    fn escribe_las_citas_y_las_formulas_como_texto_corrido() {
        let (m, errores) = leer(json!({
            "capitulos": ["c/[[vn]].json"],
            "portada": {"alcance": "Según [[vn]], con $\\phi V_n \\geq V_u$", "imagen": "img/$a$.png"},
            "observaciones_extra": ["Cuesta RD$ 100."]
        }));
        assert_eq!(errores, [] as [&str; 0]);
        let m = m.unwrap();
        assert_eq!(
            m.portada.alcance,
            "Según la ecuación \u{E000}ec:vn\u{E001}, con ϕVn≥Vu"
        );
        assert_eq!(m.observaciones_extra, ["Cuesta RD$ 100."]);
        // Las rutas no son texto del documento.
        assert_eq!(m.capitulos, ["c/[[vn]].json"]);
        assert_eq!(m.portada.imagen, "img/$a$.png");
    }

    #[test]
    fn sin_marcas_o_sin_capitulos_ni_datos_no_toca_nada() {
        assert_eq!(
            leer(json!({"datos_capitulos": {"m": "m.json"}})),
            (None, Vec::new())
        );
        // Sin capítulos propios ni datos, unas llaves dobles son texto: así era antes.
        let (m, errores) = leer(json!({"portada": {"alcance": "{{sin datos}} y [[sin cita]]"}}));
        assert_eq!((m, errores), (None, Vec::new()));
    }

    #[test]
    fn una_marca_o_una_cita_rotas_en_la_memoria_tambien_son_errores() {
        let (m, errores) = leer(json!({"datos_capitulos": {"m": "m.json"},
                                       "control": {"estado": "caso {{m.M9.caso}}"}}));
        assert!(m.is_none());
        assert_eq!(
            errores,
            ["memoria.json: {{m.M9.caso}}: en m.json, no existe «M9»; hay: M3, M4"]
        );
        let (_, errores) =
            leer(json!({"capitulos": ["c.json"], "control": {"estado": "ver [[nada]]"}}));
        assert_eq!(
            errores,
            ["memoria.json: [[nada]]: ningún bloque tiene esa clave"]
        );
    }
}
