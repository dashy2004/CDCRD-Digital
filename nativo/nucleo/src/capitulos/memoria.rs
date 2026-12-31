//! Las marcas `{{…}}` de los textos de `memoria.json`: la portada o la hoja de control pueden
//! citar los mismos datos que los capítulos.

use serde_json::Value;

use super::lector::Lector;
use crate::config::Memoria;

impl Lector<'_> {
    /// `memoria.json` con sus marcas cambiadas por los datos. `None` si no lleva ninguna, si no
    /// declara datos o si alguna falló; en ese caso queda anotada.
    pub fn memoria(&mut self, cfg: &Memoria) -> Option<Memoria> {
        if cfg.datos_capitulos.is_empty() {
            return None;
        }
        let mut v = serde_json::to_value(cfg).ok()?;
        self.en("memoria.json");
        let antes = self.errores.len();
        let cambiadas = self.cambiar_marcas(&mut v);
        if cambiadas == 0 || self.errores.len() > antes {
            return None;
        }
        Memoria::desde_json(v).ok()
    }

    /// Cambia las marcas de todos los textos y dice cuántos textos las llevaban.
    fn cambiar_marcas(&mut self, v: &mut Value) -> usize {
        match v {
            Value::String(s) if s.contains("{{") => {
                *s = self.sustituir(s);
                1
            }
            Value::Array(a) => a.iter_mut().map(|x| self.cambiar_marcas(x)).sum::<usize>(),
            Value::Object(o) => o
                .values_mut()
                .map(|x| self.cambiar_marcas(x))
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
    use crate::config::Memoria;

    fn leer(v: serde_json::Value) -> (Option<Memoria>, Vec<String>) {
        let f = Fuentes::de_ejemplo();
        let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
        let m = l.memoria(&Memoria::desde_json(v).unwrap());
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
    fn sin_marcas_o_sin_datos_declarados_no_toca_nada() {
        assert_eq!(
            leer(json!({"datos_capitulos": {"m": "m.json"}})),
            (None, Vec::new())
        );
        // Sin datos declarados, unas llaves dobles son texto: así era antes de los capítulos.
        let (m, errores) = leer(json!({"portada": {"alcance": "{{sin datos}}"}}));
        assert_eq!((m, errores), (None, Vec::new()));
    }

    #[test]
    fn una_marca_rota_en_la_memoria_tambien_es_un_error() {
        let (m, errores) = leer(json!({"datos_capitulos": {"m": "m.json"},
                                       "control": {"estado": "caso {{m.M9.caso}}"}}));
        assert!(m.is_none());
        assert_eq!(
            errores,
            ["memoria.json: {{m.M9.caso}}: en m.json, no existe «M9»; hay: M3, M4"]
        );
    }
}
