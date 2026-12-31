//! Símbolos que el proyecto declara en `simbolos` para que su subíndice salga como tal en el
//! texto corriente: con `S_DS` declarado, «SDS» se escribe con «DS» abajo.
//!
//! Solo valen los declarados: el programa no adivina qué es un símbolo.

/// Un símbolo, partido en lo que va arriba y lo que va de subíndice.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Simbolo {
    base: String,
    subindice: String,
}

/// Los símbolos de la lista, del más largo al más corto. Cada uno se escribe `base_subíndice`.
pub(super) fn declarados(lista: &[String], errores: &mut Vec<String>) -> Vec<Simbolo> {
    let mut simbolos = Vec::new();
    for escrito in lista {
        let partes: Vec<&str> = escrito.split('_').collect();
        match partes.as_slice() {
            [base, subindice]
                if !base.is_empty()
                    && !subindice.is_empty()
                    && !escrito.contains(char::is_whitespace) =>
            {
                simbolos.push(Simbolo {
                    base: (*base).to_owned(),
                    subindice: (*subindice).to_owned(),
                });
            }
            _ => errores.push(format!(
                "memoria.json, simbolos: «{escrito}» debe llevar un solo guion bajo entre el símbolo y su \
                 subíndice, como «S_DS», y ningún espacio"
            )),
        }
    }
    simbolos.sort_by_key(|s| std::cmp::Reverse(s.base.len() + s.subindice.len()));
    simbolos
}

/// Una letra o cifra que, pegada a un símbolo, lo vuelve parte de otra palabra. Las letras
/// griegas no cuentan: «φVn» es φ por Vn.
fn pega(c: char) -> bool {
    c.is_alphanumeric() && !('\u{0370}'..='\u{03FF}').contains(&c)
}

/// El texto en trozos, cada uno con si es un subíndice.
pub(super) fn partir(texto: &str, simbolos: &[Simbolo]) -> Vec<(String, bool)> {
    let mut trozos: Vec<(String, bool)> = Vec::new();
    let mut corriente = String::new();
    let mut resto = texto;
    let mut anterior: Option<char> = None;
    while let Some(c) = resto.chars().next() {
        let libre = !anterior.is_some_and(pega);
        let hallado = simbolos.iter().find(|s| {
            let sigue = resto
                .strip_prefix(s.base.as_str())
                .and_then(|r| r.strip_prefix(s.subindice.as_str()));
            libre && sigue.is_some_and(|r| !r.chars().next().is_some_and(char::is_alphanumeric))
        });
        match hallado {
            Some(s) => {
                corriente.push_str(&s.base);
                trozos.push((std::mem::take(&mut corriente), false));
                trozos.push((s.subindice.clone(), true));
                resto = &resto[s.base.len() + s.subindice.len()..];
                anterior = s.subindice.chars().last();
            }
            None => {
                corriente.push(c);
                resto = &resto[c.len_utf8()..];
                anterior = Some(c);
            }
        }
    }
    if !corriente.is_empty() {
        trozos.push((corriente, false));
    }
    trozos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn simbolos(lista: &[&str]) -> Vec<Simbolo> {
        let lista: Vec<String> = lista.iter().map(|s| (*s).to_owned()).collect();
        let mut errores = Vec::new();
        let s = declarados(&lista, &mut errores);
        assert_eq!(errores, [] as [&str; 0]);
        s
    }

    /// Los subíndices entre corchetes.
    fn marcado(texto: &str, lista: &[&str]) -> String {
        let trozos = partir(texto, &simbolos(lista));
        let uno = |(t, sub): &(String, bool)| {
            if *sub {
                format!("[{t}]")
            } else {
                t.clone()
            }
        };
        trozos.iter().map(uno).collect()
    }

    #[test]
    fn baja_el_subindice_de_los_simbolos_declarados() {
        let lista = ["S_DS", "S_D1", "S_s", "T_s", "V_n", "f'_c", "A_s"];
        assert_eq!(
            marcado("Con SDS de 0.54 g y SD1 de 0.32 g, Ts = 0.589 s.", &lista),
            "Con S[DS] de 0.54 g y S[D1] de 0.32 g, T[s] = 0.589 s."
        );
        assert_eq!(
            marcado("φVn ≥ Vu, con f'c = 28 MPa (As)", &lista),
            "φV[n] ≥ Vu, con f'[c] = 28 MPa (A[s])"
        );
        assert_eq!(marcado("Ss", &lista), "S[s]");
        assert_eq!(marcado("", &lista), "");
    }

    #[test]
    fn no_toca_lo_que_es_parte_de_otra_palabra() {
        let lista = ["T_s", "A_s", "S_D"];
        for texto in [
            "Tsunami", "LTs", "Asfalto", "Ts2", "aTs", "SDS", "T s", "ts",
        ] {
            assert_eq!(marcado(texto, &lista), texto);
        }
        assert_eq!(
            marcado("sin símbolos declarados: Ts", &[]),
            "sin símbolos declarados: Ts"
        );
    }

    #[test]
    fn prefiere_el_simbolo_mas_largo() {
        assert_eq!(marcado("Tcr y Tc", &["T_c", "T_cr"]), "T[cr] y T[c]");
    }

    #[test]
    fn rechaza_un_simbolo_mal_declarado() {
        let lista: Vec<String> = ["SDS", "S_D_S", "_s", "S_", "S _s", "S_DS"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        let mut errores = Vec::new();
        let buenos = declarados(&lista, &mut errores);
        assert_eq!((buenos.len(), errores.len()), (1, 5));
        assert!(errores[0].contains("«SDS» debe llevar un solo guion bajo"));
    }
}
