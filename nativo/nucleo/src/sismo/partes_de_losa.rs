//! Las losas separadas de un nivel: los grupos de nudos de la planta que no están unidos entre
//! sí por una viga del nivel ni por un paño.

use std::collections::HashMap;

/// Los grupos de nudos unidos, cada uno ordenado, y los grupos por su primer nudo.
pub(super) fn grupos(nudos: &[String], uniones: &[Vec<&String>]) -> Vec<Vec<String>> {
    let indice: HashMap<&str, usize> = nudos
        .iter()
        .enumerate()
        .map(|(k, n)| (n.as_str(), k))
        .collect();
    let mut jefe: Vec<usize> = (0..nudos.len()).collect();
    fn raiz(jefe: &mut [usize], mut k: usize) -> usize {
        while jefe[k] != k {
            jefe[k] = jefe[jefe[k]];
            k = jefe[k];
        }
        k
    }
    for union in uniones {
        let suyos: Vec<usize> = union
            .iter()
            .filter_map(|n| indice.get(n.as_str()).copied())
            .collect();
        for par in suyos.windows(2) {
            let (a, b) = (raiz(&mut jefe, par[0]), raiz(&mut jefe, par[1]));
            jefe[a.max(b)] = a.min(b);
        }
    }
    let mut por_raiz: HashMap<usize, Vec<String>> = HashMap::new();
    for (k, nudo) in nudos.iter().enumerate() {
        por_raiz
            .entry(raiz(&mut jefe, k))
            .or_default()
            .push(nudo.clone());
    }
    let mut salida: Vec<Vec<String>> = por_raiz.into_values().collect();
    salida.sort();
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_nudos_unidos_por_vigas_forman_un_grupo_y_los_demas_otro() {
        let nudos: Vec<String> = ["a", "b", "c", "d", "e"].map(str::to_owned).to_vec();
        let uniones = vec![
            vec![&nudos[0], &nudos[1]],
            vec![&nudos[1], &nudos[2]],
            vec![&nudos[3], &nudos[4]],
        ];
        assert_eq!(
            grupos(&nudos, &uniones),
            vec![vec!["a", "b", "c"], vec!["d", "e"]]
        );
    }
}
