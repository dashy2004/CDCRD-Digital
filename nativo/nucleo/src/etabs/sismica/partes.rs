//! Las tablas de geometría, de casos espectrales y de fuerzas de piso.

use std::collections::HashMap;

use crate::etabs::unidades::Magnitud;
use crate::hojas::Libro;
use crate::Resultado;

use super::hoja::{texto_en, Tabla};
use super::partes_muros::{leer_areas, leer_machones};
use super::{
    Barra, CasoEspectral, FuerzaDePiso, Losa, MaxSobrePromedio, ModoEspectral, Punto, Sismica,
    AREAS, COLUMNAS, DIAFRAGMAS, ESPECTRALES, FUERZAS, LOSAS, MACHONES, MASAS_DE_NUDO, MAX_DERIVAS,
    MAX_DESPLAZAMIENTOS, MODOS, PUNTOS, RIOSTRAS, SECCIONES, VIGAS,
};

/// Tipos de objeto de área que son piso, como los escribe ETABS.
const TIPOS_DE_LOSA: [&str; 2] = ["Slab", "Deck"];
const AL_PIE: &str = "Bottom";

pub(super) fn leer(libro: &Libro) -> Resultado<Sismica> {
    let mut s = Sismica::default();
    let mut con = |nombre: &'static str| -> Resultado<Option<Tabla>> {
        let tabla = Tabla::de(libro, nombre)?;
        if tabla.is_none() {
            s.ausentes.push(nombre);
        }
        Ok(tabla)
    };
    let puntos = con(PUNTOS)?;
    let columnas = con(COLUMNAS)?;
    let vigas = con(VIGAS)?;
    let losas = con(LOSAS)?;
    let secciones = con(SECCIONES)?;
    let areas = con(AREAS)?;
    let espectrales = con(ESPECTRALES)?;
    let modos = con(MODOS)?;
    let fuerzas = con(FUERZAS)?;
    let max_derivas = con(MAX_DERIVAS)?;
    let max_desplazamientos = con(MAX_DESPLAZAMIENTOS)?;
    let diafragmas = con(DIAFRAGMAS)?;
    let masas = con(MASAS_DE_NUDO)?;
    let riostras = con(RIOSTRAS)?;
    let machones = con(MACHONES)?;
    if let Some(t) = &puntos {
        s.puntos = leer_puntos(t)?;
    }
    let seccion_de = match &secciones {
        Some(t) => leer_secciones(t)?,
        None => HashMap::new(),
    };
    let mut largos = HashMap::new();
    if let Some(t) = &columnas {
        s.columnas = leer_barras(t, &seccion_de, &mut largos)?;
    }
    if let Some(t) = &vigas {
        s.vigas = leer_barras(t, &seccion_de, &mut largos)?;
    }
    if let Some(t) = &riostras {
        s.riostras = leer_barras(t, &seccion_de, &mut largos)?;
    }
    s.largos_de_barra = largos;
    s.machones = machones.as_ref().map(leer_machones).transpose()?;
    if let Some(t) = &areas {
        s.areas = leer_areas(t)?;
    }
    s.losas = losas.as_ref().map(leer_losas).transpose()?;
    s.pisos_con_losa = areas.as_ref().map(pisos_con_losa).transpose()?;
    if let Some(t) = &espectrales {
        s.espectrales = leer_espectrales(t)?;
    }
    if let Some(t) = &modos {
        s.modos = leer_modos(t)?;
    }
    if let Some(t) = &fuerzas {
        s.fuerzas_de_piso = leer_fuerzas(t)?;
    }
    for (tabla, de_derivas) in [(&max_derivas, true), (&max_desplazamientos, false)] {
        if let Some(t) = tabla {
            s.max_sobre_promedio.extend(leer_cocientes(t, de_derivas)?);
        }
    }
    if let Some(t) = &diafragmas {
        let (nombre, rigidez) = (
            t.texto(&["Name"])?,
            t.texto(&["Rigidity Type", "Rigidity"])?,
        );
        let filas = t.filas();
        s.diafragmas = filas
            .map(|f| (texto_en(f, nombre), texto_en(f, rigidez)))
            .collect();
    }
    s.masas_de_nudo = masas.as_ref().map(leer_masas).transpose()?;
    Ok(s)
}

fn leer_puntos(t: &Tabla) -> Resultado<HashMap<String, Punto>> {
    let (nombre, piso) = (t.texto(&["UniqueName"])?, t.texto(&["Story"])?);
    let x = t.numero(&["X"], Magnitud::Longitud)?;
    let y = t.numero(&["Y"], Magnitud::Longitud)?;
    let z = t.numero(&["Z"], Magnitud::Longitud)?;
    let mut puntos = HashMap::new();
    for f in t.filas() {
        let punto = Punto {
            x: x.exigido(f, t, "X")?,
            y: y.exigido(f, t, "Y")?,
            z: z.exigido(f, t, "Z")?,
            piso: texto_en(f, piso),
        };
        let suyo = texto_en(f, nombre);
        if puntos.insert(suyo.clone(), punto).is_some() {
            return Err(t.falla(format!("el nudo «{suyo}» está dos veces")));
        }
    }
    Ok(puntos)
}

/// La sección de cada barra, por su nombre único.
fn leer_secciones(t: &Tabla) -> Resultado<HashMap<String, String>> {
    let nombre = t.texto(&["UniqueName"])?;
    let seccion = t.texto(&["Section Property", "SectProp", "Analysis Section"])?;
    let filas = t.filas();
    Ok(filas
        .map(|f| (texto_en(f, nombre), texto_en(f, seccion)))
        .collect())
}

fn leer_barras(
    t: &Tabla,
    seccion_de: &HashMap<String, String>,
    largos: &mut HashMap<String, f64>,
) -> Resultado<Vec<Barra>> {
    let (nombre, piso) = (t.texto(&["UniqueName"])?, t.texto(&["Story"])?);
    let (i, j) = (t.texto(&["UniquePtI"])?, t.texto(&["UniquePtJ"])?);
    // El largo sirve para contrastar la tabla con los nudos; sin él, o sin su unidad, no hay
    // contraste.
    if let Ok(largo) = t.numero(&["Length"], Magnitud::Longitud) {
        for f in t.filas() {
            if let Some(valor) = largo.en(f, t)? {
                largos.insert(texto_en(f, nombre), valor);
            }
        }
    }
    let filas = t.filas();
    Ok(filas
        .map(|f| {
            let suyo = texto_en(f, nombre);
            Barra {
                seccion: seccion_de.get(&suyo).cloned().unwrap_or_default(),
                nombre: suyo,
                piso: texto_en(f, piso),
                i: texto_en(f, i),
                j: texto_en(f, j),
            }
        })
        .collect())
}

/// Los paños de piso. Un paño de más nudos que columnas tiene la tabla sigue en la fila
/// siguiente, que no repite su nombre.
fn leer_losas(t: &Tabla) -> Resultado<Vec<Losa>> {
    let (nombre, piso) = (t.texto(&["UniqueName"])?, t.texto(&["Story"])?);
    let vertices = t.posiciones_con_prefijo("UniquePt");
    if vertices.is_empty() {
        return Err(t.falla("no trae las columnas «UniquePt1», «UniquePt2»…"));
    }
    let mut losas: Vec<Losa> = Vec::new();
    for f in t.filas() {
        let suyos = vertices.iter().map(|v| texto_en(f, *v));
        let suyos: Vec<String> = suyos.filter(|p| !p.is_empty()).collect();
        match (texto_en(f, nombre).is_empty(), losas.last_mut()) {
            (true, Some(anterior)) => anterior.puntos.extend(suyos),
            (true, None) => return Err(t.falla("la primera fila no nombra su objeto")),
            (false, _) => losas.push(Losa {
                nombre: texto_en(f, nombre),
                piso: texto_en(f, piso),
                puntos: suyos,
            }),
        }
    }
    Ok(losas)
}

fn pisos_con_losa(t: &Tabla) -> Resultado<Vec<String>> {
    let (piso, tipo) = (
        t.texto(&["Story"])?,
        t.texto(&["Property Type", "PropType"])?,
    );
    let mut pisos: Vec<String> = Vec::new();
    for f in t.filas() {
        let (piso, tipo) = (texto_en(f, piso), texto_en(f, tipo));
        if TIPOS_DE_LOSA.contains(&tipo.as_str()) && !pisos.contains(&piso) {
            pisos.push(piso);
        }
    }
    Ok(pisos)
}

/// Un caso con varias cargas ocupa varias filas; las de continuación no repiten el nombre.
fn leer_espectrales(t: &Tabla) -> Resultado<Vec<CasoEspectral>> {
    let nombre = t.texto(&["Name"])?;
    let carga = t.texto(&["Load Name", "LoadName"])?;
    let modal = t.texto(&["Modal Case", "ModalCase"])?;
    let combinacion = t.texto(&["Modal Combo Method", "ModalComboMethod", "ModalCombo"])?;
    let excentricidad = t.texto_opcional(&["Eccentricity Ratio", "EccenRatio"]);
    let angulo = t.texto_opcional(&["Angle"]);
    let numero = |f, columna: Option<usize>, que: &str| -> Resultado<f64> {
        let texto = columna.map(|c| texto_en(f, c)).unwrap_or_default();
        if texto.is_empty() {
            return Ok(0.0);
        }
        let valor: f64 = texto
            .parse()
            .map_err(|_| t.falla(format!("«{texto}» no es un número en «{que}»")))?;
        Ok(valor)
    };
    let mut casos: Vec<CasoEspectral> = Vec::new();
    for f in t.filas() {
        let suyo = texto_en(f, nombre);
        match (suyo.is_empty(), casos.last_mut()) {
            (true, Some(anterior)) => anterior.cargas.push(texto_en(f, carga)),
            (true, None) => return Err(t.falla("la primera fila no nombra su caso")),
            (false, _) => casos.push(CasoEspectral {
                nombre: suyo,
                cargas: vec![texto_en(f, carga)],
                caso_modal: texto_en(f, modal),
                combinacion: texto_en(f, combinacion),
                excentricidad: numero(f, excentricidad, "Eccentricity Ratio")?,
                angulo: numero(f, angulo, "Angle")?,
            }),
        }
    }
    Ok(casos)
}

fn leer_modos(t: &Tabla) -> Resultado<Vec<ModoEspectral>> {
    let caso = t.texto(&["SpecCase"])?;
    let modo = t.numero(&["Mode"], Magnitud::Adimensional)?;
    let periodo = t.numero(&["Period"], Magnitud::Tiempo)?;
    let amortiguamiento = t.numero(&["DampRatio"], Magnitud::Adimensional)?;
    let aceleracion = [
        t.numero(&["U1Acc"], Magnitud::Aceleracion)?,
        t.numero(&["U2Acc"], Magnitud::Aceleracion)?,
    ];
    let amplitud = [
        t.numero(&["U1Amp"], Magnitud::Longitud)?,
        t.numero(&["U2Amp"], Magnitud::Longitud)?,
    ];
    let mut modos = Vec::new();
    for f in t.filas() {
        let o_cero = |columna: super::hoja::Numerica| {
            Ok::<f64, crate::ErrorNucleo>(columna.en(f, t)?.unwrap_or(0.0))
        };
        modos.push(ModoEspectral {
            caso: texto_en(f, caso),
            modo: modo.exigido(f, t, "Mode")? as i64,
            periodo: periodo.exigido(f, t, "Period")?,
            amortiguamiento: amortiguamiento.exigido(f, t, "DampRatio")?,
            aceleracion: [o_cero(aceleracion[0])?, o_cero(aceleracion[1])?],
            amplitud: [o_cero(amplitud[0])?, o_cero(amplitud[1])?],
        });
    }
    Ok(modos)
}

/// El cortante y el torsor al pie de cada piso. De un caso espectral queda su máximo. Una
/// columna que el libro no trae deja su dato en cero: lo que dependa de él lo dirá.
fn leer_fuerzas(t: &Tabla) -> Resultado<Vec<FuerzaDePiso>> {
    let (piso, caso) = (t.texto(&["Story"])?, t.texto(&["OutputCase"])?);
    let lugar = t.texto(&["Location"])?;
    let tipo = t.texto_opcional(&["StepType"]);
    let si_esta = |nombre: &str, magnitud: Magnitud| match t.texto_opcional(&[nombre]) {
        Some(_) => t.numero(&[nombre], magnitud).map(Some),
        None => Ok(None),
    };
    let vx = si_esta("VX", Magnitud::Fuerza)?;
    let vy = si_esta("VY", Magnitud::Fuerza)?;
    let torsor = si_esta("T", Magnitud::Momento)?;
    let mut fuerzas = Vec::new();
    for f in t.filas() {
        let paso = tipo.map(|c| texto_en(f, c)).unwrap_or_default();
        if texto_en(f, lugar) != AL_PIE || !(paso.is_empty() || paso == "Max") {
            continue;
        }
        let o_cero = |columna: Option<super::hoja::Numerica>| match columna {
            Some(c) => c.en(f, t).map(|x| x.unwrap_or(0.0)),
            None => Ok(0.0),
        };
        fuerzas.push(FuerzaDePiso {
            piso: texto_en(f, piso),
            caso: texto_en(f, caso),
            vx: o_cero(vx)?,
            vy: o_cero(vy)?,
            t: o_cero(torsor)?,
        });
    }
    Ok(fuerzas)
}

fn leer_cocientes(t: &Tabla, de_derivas: bool) -> Resultado<Vec<MaxSobrePromedio>> {
    let (piso, caso) = (t.texto(&["Story"])?, t.texto(&["OutputCase"])?);
    let direccion = t.texto(&["Direction"])?;
    let cociente = t.numero(&["Ratio"], Magnitud::Adimensional)?;
    let maximo = match (de_derivas, t.texto_opcional(&["Maximum"])) {
        (false, Some(_)) => Some(t.numero(&["Maximum"], Magnitud::Longitud)?),
        _ => None,
    };
    let mut cocientes = Vec::new();
    for f in t.filas() {
        if let Some(valor) = cociente.en(f, t)? {
            cocientes.push(MaxSobrePromedio {
                piso: texto_en(f, piso),
                caso: texto_en(f, caso),
                direccion: texto_en(f, direccion),
                cociente: valor,
                maximo: match maximo {
                    Some(columna) => columna.en(f, t)?,
                    None => None,
                },
                de_derivas,
            });
        }
    }
    Ok(cocientes)
}

fn leer_masas(t: &Tabla) -> Resultado<Vec<(String, f64)>> {
    let nombre = t.texto(&["UniqueName"])?;
    let ux = t.numero(&["UX"], Magnitud::Masa)?;
    let mut masas = Vec::new();
    for f in t.filas() {
        masas.push((texto_en(f, nombre), ux.en(f, t)?.unwrap_or(0.0)));
    }
    Ok(masas)
}
