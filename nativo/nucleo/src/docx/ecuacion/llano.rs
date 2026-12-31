//! La fórmula en una línea de texto, para donde no cabe una ecuación: un título, una entrada
//! de índice o un mensaje.

use super::sintaxis::Nodo;

pub(super) fn llano(nodos: &[Nodo]) -> String {
    nodos.iter().map(uno).collect()
}

fn opcional(nodos: Option<&Vec<Nodo>>) -> String {
    nodos.map_or_else(String::new, |n| llano(n))
}

/// Entre paréntesis si es más que una palabra o un número: «(a+b)/2», pero «a/2».
fn agrupado(nodos: &[Nodo]) -> String {
    let s = llano(nodos);
    if s.chars()
        .all(|c| c.is_alphanumeric() || c == '.' || c == ',')
    {
        s
    } else {
        format!("({s})")
    }
}

fn uno(nodo: &Nodo) -> String {
    match nodo {
        Nodo::Texto(t) | Nodo::Normal(t) => t.clone(),
        Nodo::Grupo(dentro) | Nodo::Barra(dentro) => llano(dentro),
        Nodo::Fraccion(arriba, abajo) => format!("{}/{}", agrupado(arriba), agrupado(abajo)),
        Nodo::Raiz { radicando, .. } => format!("√{}", agrupado(radicando)),
        Nodo::Indices { base, sub, sup } => {
            let exponente = match sup {
                None => String::new(),
                // Las primas van pegadas; lo demás, tras un «^».
                Some(s) if llano(s).chars().all(|c| c == '′') => llano(s),
                Some(s) => format!("^{}", agrupado(s)),
            };
            format!("{}{}{exponente}", uno(base), opcional(sub.as_ref()))
        }
        Nodo::Delimitado {
            abre,
            cierra,
            dentro,
        } => format!("{abre}{}{cierra}", llano(dentro)),
        Nodo::Operador {
            simbolo, cuerpo, ..
        } => format!("{simbolo}{}", llano(cuerpo)),
        Nodo::Funcion {
            nombre,
            sub,
            argumento,
            ..
        } => {
            let argumento = llano(argumento);
            let separa = if argumento.is_empty() || argumento.starts_with('(') {
                ""
            } else {
                " "
            };
            format!("{nombre}{}{separa}{argumento}", opcional(sub.as_ref()))
        }
    }
}
