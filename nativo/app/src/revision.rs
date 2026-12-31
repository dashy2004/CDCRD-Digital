//! Órdenes de consola que revisan modelos y dibujos.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use cdcrd_nucleo::datos::guardar_json;
use cdcrd_nucleo::dibujos::{self, Comparacion, Objeto};
use cdcrd_nucleo::piezas::{self, Auditoria, Repetidas};
use cdcrd_nucleo::{ErrorNucleo, Resultado};
use serde::Serialize;

use crate::comprobar_salida;

/// Renglones de detalle por apartado; el informe JSON los lleva todos.
const RENGLONES: usize = 15;

/// Reparte los argumentos entre las opciones que se admiten; cada una recibe los que la siguen.
pub(crate) fn opciones<'a>(
    argumentos: &[&'a str],
    admitidas: &[&str],
) -> Resultado<BTreeMap<String, Vec<&'a str>>> {
    let mut m: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    let mut actual: Option<String> = None;
    for a in argumentos {
        if admitidas.contains(a) {
            if m.insert((*a).to_owned(), Vec::new()).is_some() {
                return Err(ErrorNucleo::Entrada(format!("{a} está repetida")));
            }
            actual = Some((*a).to_owned());
        } else if let (Some(o), false) = (&actual, a.starts_with('-') && a.parse::<f64>().is_err())
        {
            m.entry(o.clone()).or_default().push(a);
        } else {
            return Err(ErrorNucleo::Entrada(format!("opción no reconocida: {a}")));
        }
    }
    match m.iter().find(|(_, valores)| valores.is_empty()) {
        Some((o, _)) => Err(ErrorNucleo::Entrada(format!("{o} necesita un valor"))),
        None => Ok(m),
    }
}

/// El único valor de una opción, si se dio.
fn uno<'a>(m: &BTreeMap<String, Vec<&'a str>>, opcion: &str) -> Resultado<Option<&'a str>> {
    match m.get(opcion).map(Vec::as_slice) {
        None => Ok(None),
        Some([v]) => Ok(Some(v)),
        Some(_) => Err(ErrorNucleo::Entrada(format!(
            "{opcion} lleva un solo valor"
        ))),
    }
}

fn numero(s: &str) -> Resultado<f64> {
    s.parse()
        .map_err(|_| ErrorNucleo::Entrada(format!("«{s}» no es un número")))
}

/// Ruta del informe, comprobada antes de empezar para no perder el trabajo.
fn salida_de<'a>(
    m: &BTreeMap<String, Vec<&'a str>>,
    entradas: &[&Path],
) -> Resultado<Option<&'a Path>> {
    let salida = uno(m, "-o")?.map(Path::new);
    if let Some(s) = salida {
        for e in entradas {
            comprobar_salida(s, "json", e)?;
        }
    }
    Ok(salida)
}

fn guardar(salida: Option<&Path>, informe: &impl Serialize) -> Resultado<()> {
    if let Some(ruta) = salida {
        guardar_json(ruta, informe)?;
        println!("Informe completo en {}", ruta.display());
    }
    Ok(())
}

pub fn comparar(antes: &str, despues: &str, argumentos: &[&str]) -> Resultado<ExitCode> {
    let o = opciones(argumentos, &["--tolerancia", "-o"])?;
    let tolerancia = uno(&o, "--tolerancia")?.map_or(Ok(dibujos::TOLERANCIA), numero)?;
    let rutas = [Path::new(antes), Path::new(despues)];
    let salida = salida_de(&o, &rutas)?;
    let r = dibujos::comparar(rutas[0], rutas[1], tolerancia)?;
    mostrar_comparacion(&r);
    guardar(salida, &r)?;
    Ok(ExitCode::from(u8::from(!r.son_iguales())))
}

fn mostrar_comparacion(r: &Comparacion) {
    println!(
        "Objetos: {} antes, {} después",
        r.objetos_antes, r.objetos_despues
    );
    por_grupo("Faltan", &r.faltan);
    por_grupo("Nuevos", &r.nuevos);
    let cambios: Vec<String> = r
        .cambian
        .iter()
        .map(|c| format!("{}: {}", rotulo(&c.objeto), c.cambios.join(", ")))
        .collect();
    contados("Cambian", &cambios);
    por_grupo(
        "Objetos de otro programa que difieren",
        &r.propios_distintos,
    );
    por_grupo("Solo cambian enlaces internos", &r.solo_enlaces);
    por_grupo(
        "Solo cambia el espacio modelo o presentación",
        &r.solo_espacio,
    );
    lista("Avisos", &r.avisos);
    if r.solidos_regrabados > 0 {
        println!(
            "Sólidos regrabados con la misma forma: {}",
            r.solidos_regrabados
        );
    }
    if r.son_iguales() {
        println!("No hay diferencias.");
    }
    println!("{}", dibujos::ALCANCE);
}

fn rotulo(o: &Objeto) -> String {
    let donde = if o.en_bloque { ", en un bloque" } else { "" };
    format!("{} en la capa «{}»{donde}", o.tipo, o.capa)
}

fn por_grupo(titulo: &str, objetos: &[Objeto]) {
    contados(titulo, &objetos.iter().map(rotulo).collect::<Vec<_>>());
}

/// Muestra cada texto una vez con las que se repite, de más a menos.
fn contados(titulo: &str, textos: &[String]) {
    let mut veces: BTreeMap<&str, usize> = BTreeMap::new();
    for t in textos {
        *veces.entry(t).or_default() += 1;
    }
    let mut orden: Vec<_> = veces.into_iter().collect();
    orden.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let renglones: Vec<String> = orden.iter().map(|(t, n)| format!("{n} × {t}")).collect();
    renglones_de(titulo, textos.len(), &renglones);
}

fn lista(titulo: &str, textos: &[String]) {
    renglones_de(titulo, textos.len(), textos);
}

fn renglones_de(titulo: &str, total: usize, renglones: &[String]) {
    if total == 0 {
        return;
    }
    println!("{titulo}: {total}");
    for r in renglones.iter().take(RENGLONES) {
        println!("  - {r}");
    }
    if renglones.len() > RENGLONES {
        println!(
            "  … y {} renglones más; el informe de -o los lleva todos",
            renglones.len() - RENGLONES
        );
    }
}

#[derive(Serialize)]
struct Informe {
    #[serde(flatten)]
    auditoria: Auditoria,
    #[serde(skip_serializing_if = "Option::is_none")]
    entre_modelos: Option<Repetidas>,
}

pub fn auditar(tabla: &str, argumentos: &[&str]) -> Resultado<ExitCode> {
    let o = opciones(argumentos, &["--niveles", "--ajenos", "--otro", "-o"])?;
    let niveles = o.get("--niveles").into_iter().flatten();
    let niveles: Vec<f64> = niveles.map(|z| numero(z)).collect::<Resultado<_>>()?;
    let ajenos = o.get("--ajenos").map(Vec::as_slice).unwrap_or_default();
    let otro = uno(&o, "--otro")?.map(Path::new);
    let entradas: Vec<&Path> = std::iter::once(Path::new(tabla)).chain(otro).collect();
    let salida = salida_de(&o, &entradas)?;
    let piezas = piezas::leer(Path::new(tabla))?;
    let informe = Informe {
        auditoria: piezas::auditar(&piezas, &niveles, ajenos)?,
        entre_modelos: match otro {
            Some(r) => Some(piezas::repetidas(&piezas, &piezas::leer(r)?)),
            None => None,
        },
    };
    for ajeno in ajenos {
        if !piezas
            .iter()
            .any(|p| p.nivel.trim().eq_ignore_ascii_case(ajeno))
        {
            println!("Ninguna pieza cuelga de «{ajeno}».");
        }
    }
    mostrar_auditoria(&informe);
    guardar(salida, &informe)?;
    Ok(ExitCode::from(u8::from(!sin_hallazgos(&informe))))
}

fn metros(niveles: &[f64]) -> String {
    let textos: Vec<String> = niveles.iter().map(|z| format!("{z:.2}")).collect();
    textos.join(", ")
}

fn sin_hallazgos(i: &Informe) -> bool {
    i.auditoria.limpia() && i.entre_modelos.as_ref().is_none_or(Repetidas::ninguna)
}

fn mostrar_auditoria(i: &Informe) {
    let a = &i.auditoria;
    println!(
        "Piezas: {}, de ellas {} columnas y muros",
        a.piezas, a.verticales
    );
    if a.verticales == 0 {
        println!("No hay columnas ni muros en la tabla: no se comprobó si cruzan niveles.");
    }
    println!("Niveles comprobados: {} m", metros(&a.niveles));
    let otras: Vec<String> = a
        .otras_categorias
        .iter()
        .map(|(c, n)| format!("{n} × {c}"))
        .collect();
    renglones_de(
        "Piezas de otras categorías, no se miran sus cruces",
        a.otras_categorias.values().sum(),
        &otras,
    );
    if !a.niveles_fuera.is_empty() {
        println!(
            "Niveles fuera de la altura del modelo (¿otro origen?): {} m",
            metros(&a.niveles_fuera)
        );
    }
    let cruces: Vec<String> = a
        .cruzan_niveles
        .iter()
        .map(|c| {
            format!(
                "{} ({}, {}): {} m",
                c.id,
                c.categoria,
                c.tipo,
                metros(&c.niveles)
            )
        })
        .collect();
    lista("Cruzan un nivel sin cortarse", &cruces);
    lista(
        "Columnas o muros sin cotas, sin comprobar",
        &a.verticales_sin_cotas,
    );
    lista("Sin tipo", &a.sin_tipo);
    let genericos: Vec<String> = a
        .tipo_generico
        .iter()
        .map(|(t, n)| format!("{n} × {t}"))
        .collect();
    renglones_de(
        "Con tipo genérico",
        a.tipo_generico.values().sum(),
        &genericos,
    );
    lista("Colgadas de un nivel ajeno", &a.nivel_ajeno);
    lista("Sin marca", &a.sin_marca);
    lista("Con marcas internas en los nombres", &a.marcas_internas);
    lista("Sin volumen", &a.sin_volumen);
    lista("Identificador repetido en la tabla", &a.id_repetido);
    if let Some(r) = &i.entre_modelos {
        println!("Piezas del otro modelo: {}", r.piezas_del_otro);
        if r.sin_cotas > 0 {
            println!(
                "Sin cotas entre los dos modelos, no se buscaron por sitio: {}",
                r.sin_cotas
            );
        }
        lista("En los dos modelos, en el mismo sitio", &r.mismo_id);
        lista(
            "En los dos modelos, en otro sitio",
            &r.mismo_id_en_otro_sitio,
        );
        lista(
            "En los dos modelos, sin cotas para comparar",
            &r.mismo_id_sin_cotas,
        );
        let pares: Vec<String> = r
            .mismo_sitio
            .iter()
            .map(|[a, b]| format!("{a} y {b}"))
            .collect();
        lista("Mismo sitio con otro identificador", &pares);
    }
    if sin_hallazgos(i) {
        println!("Sin hallazgos.");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_opciones_reciben_varios_valores_y_rechazan_lo_demas() {
        let o = opciones(
            &["--niveles", "-3.2", "0", "-o", "x.json"],
            &["--niveles", "-o"],
        )
        .unwrap();
        assert_eq!(o["--niveles"], ["-3.2", "0"]);
        assert_eq!(uno(&o, "-o").unwrap(), Some("x.json"));
        assert!(uno(&o, "--niveles").is_err());
        assert!(opciones(
            &["--ajenos", "N0", "-otro", "b.csv"],
            &["--ajenos", "--otro"]
        )
        .is_err());
        assert!(opciones(&["--ajenos"], &["--ajenos"]).is_err());
        assert!(opciones(&["suelto"], &["-o"]).is_err());
        assert!(opciones(&["-o", "x", "--otra"], &["-o"]).is_err());
        assert!(opciones(&["-o", "x", "-o", "y"], &["-o"]).is_err());
        assert!(numero("cuatro").is_err());
    }
}
