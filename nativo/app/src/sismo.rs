//! Orden de consola que hace el cálculo sísmico de un proyecto con su libro de ETABS.

use std::path::Path;
use std::process::ExitCode;

use cdcrd_nucleo::datos::guardar_json;
use cdcrd_nucleo::sismo::{self, EnDireccion, Salida};
use cdcrd_nucleo::{ErrorNucleo, Resultado};

use crate::comprobar_salida;

/// `cdcrd sismo <proyecto.json> [-o <sismo.json>]`. Termina con 0 si el cálculo está completo y
/// todo lo comprobado cumple, y con 1 si quedó INCOMPLETO o algo NO CUMPLE.
pub fn sismo(argumentos: &[&str]) -> Resultado<ExitCode> {
    let (proyecto, salida) = match argumentos {
        [proyecto] => (Path::new(proyecto), None),
        [proyecto, "-o", salida] => (Path::new(proyecto), Some(Path::new(salida))),
        _ => {
            return Err(ErrorNucleo::Entrada(
                "el uso es: cdcrd sismo <proyecto.json> [-o <sismo.json>]".to_owned(),
            ))
        }
    };
    if let Some(ruta) = salida {
        comprobar_salida(ruta, "json", proyecto)?;
    }
    let calculado = sismo::calcular_archivo(proyecto)?;
    println!("{}", resumen(&calculado));
    if let Some(ruta) = salida {
        guardar_json(ruta, &calculado)?;
        println!("Cálculo en {}", ruta.display());
    }
    let con_reparos = calculado.estado != sismo::COMPLETO || calculado.no_cumple();
    Ok(ExitCode::from(u8::from(con_reparos)))
}

fn o_falta(valor: Option<f64>, decimales: usize, unidad: &str) -> String {
    valor.map_or("falta".to_owned(), |x| format!("{x:.decimales$}{unidad}"))
}

fn renglon(d: &EnDireccion) -> String {
    let t = d.periodo.as_ref();
    let c = d.cortante.as_ref();
    let fuerzas: Vec<String> = d
        .reparto
        .iter()
        .flat_map(|r| &r.niveles)
        .map(|f| format!("{} {:.1}", f.nivel, f.fuerza_kn))
        .collect();
    format!(
        "{}: T modelo {} · T usado {} · Cs {} · Vb {} · Vt {} · escala {}\n   Fuerzas por nivel (kN): {}",
        d.direccion,
        o_falta(t.map(|t| t.t_modelo_s), 3, " s"),
        o_falta(t.map(|t| t.t_usado_s), 3, " s"),
        o_falta(c.map(|c| c.cs), 4, ""),
        o_falta(c.map(|c| c.v_kn), 1, " kN"),
        o_falta(d.escala.as_ref().map(|e| e.vu_kn), 1, " kN"),
        o_falta(d.escala.as_ref().map(|e| e.factor), 3, ""),
        if fuerzas.is_empty() { "falta".to_owned() } else { fuerzas.join(" · ") }
    )
}

fn resumen(s: &Salida) -> String {
    let p = &s.sitio.parametros;
    let t = s.periodo.as_ref();
    let categoria = s
        .diseno
        .categoria_de_diseno_sismico
        .as_deref()
        .unwrap_or("falta");
    let rho = s.diseno.rho.map_or("falta".to_owned(), |x| x.to_string());
    let veredicto = if s.no_cumple() {
        " · hay comprobaciones que NO CUMPLEN"
    } else {
        ""
    };
    let mut lineas = vec![
        format!(
            "Cálculo sísmico — {}, edición de {}: {}{veredicto}",
            s.codigo, s.edicion_del_codigo, s.estado
        ),
        format!("Modelo: {} ({})", s.modelo.nombre, s.modelo.archivo),
        format!(
            "Ss = {:.3} g · S1 = {:.3} g · SDS = {:.4} g · SD1 = {:.4} g · categoría de diseño sísmico {categoria}",
            s.sitio.ss, s.sitio.s1, p.sds, p.sd1
        ),
        format!(
            "Ie = {} · {}: R = {}, Ω0 = {}, Cd = {} · ρ = {}",
            s.diseno.ie, s.diseno.sistema, s.diseno.r, s.diseno.omega0, s.diseno.cd, rho
        ),
        format!(
            "W = {} · Ta = {} · Cu·Ta = {}",
            o_falta(s.peso.w_kn, 1, " kN"),
            o_falta(t.map(|t| t.ta_s), 3, " s"),
            o_falta(t.map(|t| t.cu_ta_s), 3, " s")
        ),
    ];
    lineas.extend(s.direcciones.iter().map(renglon));
    lineas.extend(s.giro_y_derivas.giro.iter().map(|g| {
        format!(
            "Giro en {}: CIT {:.4} en «{}» · {} · Ax {:.4}",
            g.direccion, g.cit, g.nivel, g.clasificacion, g.ax_que_se_aplica
        )
    }));
    lineas.extend(s.giro_y_derivas.derivas.iter().map(|d| {
        let mayor = d.mayor.as_ref().map_or("falta".to_owned(), |f| {
            format!(
                "{:.5} en x = {}, y = {}, de {} m a {} m (h = {:.2} m; sin torsión {:.5})",
                f.con_ax.or(f.con_torsion).unwrap_or(f.sin_torsion),
                f.x,
                f.y,
                f.z_abajo_m,
                f.z_arriba_m,
                f.altura_m,
                f.sin_torsion
            )
        });
        format!(
            "Deriva en {}: {mayor} · límite {}·h · {}",
            d.direccion, d.limite.fraccion, d.veredicto
        )
    }));
    let c = &s.combinaciones;
    lineas.push(format!(
        "Carga muerta con sismo: {:.4}·D y {:.4}·D (Ev = {:.4}·D)",
        c.muerta_con_ev_que_carga, c.muerta_con_ev_que_descarga, c.ev_sobre_d
    ));
    let comprobadas = s
        .comprobaciones
        .iter()
        .map(|c| format!("{}: {}. {}", c.veredicto, c.que, c.detalle));
    let comprobadas: Vec<String> = comprobadas.collect();
    let mut lista = |titulo: &str, textos: Vec<String>| {
        if !textos.is_empty() {
            lineas.push(format!("{titulo}: {}", textos.len()));
            lineas.extend(textos.into_iter().map(|t| format!("  - {t}")));
        }
    };
    let adoptados = s.adoptados.iter().map(|a| {
        let medido = a
            .medido
            .map_or("sin medida".to_owned(), |m| format!("medido {m}"));
        format!(
            "{} = {} {} ({medido}): {}",
            a.dato, a.adoptado, a.unidad, a.motivo
        )
    });
    lista("Comprobaciones", comprobadas);
    lista("Adoptados", adoptados.collect());
    let faltas = s
        .faltas
        .iter()
        .map(|f| format!("{}: {}. Lo daría: {}", f.dato, f.falta, f.lo_daria));
    lista("Falta", faltas.collect());
    lista("Avisos", s.avisos.clone());
    lineas.join("\n")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_uso_incorrecto_es_un_error_y_no_un_calculo() {
        for a in [
            &["p.json", "-o"][..],
            &["p.json", "s.json"],
            &["a", "-o", "b", "c"],
            &[],
        ] {
            let e = sismo(a).unwrap_err().to_string();
            assert!(e.contains("cdcrd sismo <proyecto.json>"), "{a:?}: {e}");
        }
    }

    #[test]
    fn la_salida_no_puede_ser_el_proyecto_ni_otra_cosa_que_un_json() {
        let e = sismo(&["p.json", "-o", "s.txt"]).unwrap_err().to_string();
        assert!(e.contains(".json"), "{e}");
    }

    #[test]
    fn un_proyecto_que_no_existe_es_un_error_con_su_ruta() {
        let e = sismo(&["no-existe-sismo.json"]).unwrap_err().to_string();
        assert!(e.contains("no-existe-sismo.json"), "{e}");
    }

    #[test]
    fn lo_que_falta_se_escribe_como_falta_y_no_como_cero() {
        assert_eq!(o_falta(None, 3, " s"), "falta");
        assert_eq!(o_falta(Some(0.54656), 3, " s"), "0.547 s");
    }
}
