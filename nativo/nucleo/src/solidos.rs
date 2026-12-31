//! Compara la forma de dos sólidos de AutoCAD (datos SAB) sin fiarse de sus bytes.
//!
//! Los bytes cambian al guardar aunque nadie toque el sólido: la cabecera lleva programa, versión
//! y fecha, y la posición puede ir como números o como texto. Aquí se compara todo lo demás,
//! registro por registro. Lo que no se entiende no se da por igual.

/// Diferencia de una coordenada o un parámetro que no cuenta como cambio.
const TOLERANCIA: f64 = 1e-6;
const TOLERANCIA_DE_FACTOR: f64 = 1e-9;

/// Números de una transformación: matriz de 4 × 3 y escala. Lo que sigue son avisos para el
/// programa, que se deducen de ellos.
const NUMEROS_DE_POSICION: usize = 13;

const FIRMAS: [(&[u8], usize); 3] = [
    (b"ACIS BinaryFile", 4),
    (b"ASM BinaryFile4", 4),
    (b"ASM BinaryFile8", 8),
];

/// De menos a más grave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Diferencia {
    Ninguna,
    /// La forma es la misma y cambian los datos que un programa cuelga de ella.
    Atributos,
    /// Los bytes difieren y no se pudieron leer.
    SinEntender,
    Forma,
}

#[derive(Debug, Clone, PartialEq)]
enum Dato {
    Nombre(String),
    Texto(Vec<u8>),
    Entero(i64),
    Puntero(i64),
    /// Un puntero ya resuelto: clase del registro y su lugar entre los de esa clase.
    Enlace(usize, usize),
    Numero(f64),
    /// Número de una matriz, que multiplica a las coordenadas: pide más precisión.
    Factor(f64),
    Logico(bool),
    Abre,
    Cierra,
}

#[derive(Debug)]
struct Registro {
    nombre: String,
    datos: Vec<Dato>,
}

#[derive(Debug)]
struct Solido {
    /// Milímetros por unidad del modelo.
    unidad: f64,
    registros: Vec<Registro>,
}

/// Compara dos sólidos. `None` si alguno no es un SAB que se entienda entero.
pub fn comparar(a: &[u8], b: &[u8]) -> Option<Diferencia> {
    let (a, b) = (Solido::leer(a)?, Solido::leer(b)?);
    let misma_forma = cerca(a.unidad, b.unidad)
        && iguales(&a.con(Registro::es_forma), &b.con(Registro::es_forma));
    Some(if !misma_forma {
        Diferencia::Forma
    } else if iguales(&a.con(Registro::es_atributo), &b.con(Registro::es_atributo)) {
        Diferencia::Ninguna
    } else {
        Diferencia::Atributos
    })
}

fn iguales(a: &[Vec<Dato>], b: &[Vec<Dato>]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(x, y)| x.len() == y.len() && x.iter().zip(y).all(|(x, y)| mismo(x, y)))
}

fn mismo(a: &Dato, b: &Dato) -> bool {
    match (a, b) {
        (Dato::Numero(x), Dato::Numero(y)) => cerca(*x, *y),
        (Dato::Factor(x), Dato::Factor(y)) => (x - y).abs() <= TOLERANCIA_DE_FACTOR,
        // Un programa guarda los nombres con mayúsculas y otro sin ellas.
        (Dato::Nombre(x), Dato::Nombre(y)) => x.eq_ignore_ascii_case(y),
        _ => a == b,
    }
}

fn cerca(x: f64, y: f64) -> bool {
    x == y || (x - y).abs() <= TOLERANCIA
}

impl Registro {
    fn es_atributo(&self) -> bool {
        self.nombre.ends_with("attrib")
    }

    /// `asmheader` solo trae la versión del programa.
    fn es_cabecera(&self) -> bool {
        self.nombre == "asmheader"
    }

    fn es_forma(&self) -> bool {
        !self.es_atributo() && !self.es_cabecera()
    }
}

impl Solido {
    /// Los registros elegidos, con cada puntero dicho como clase y lugar dentro de ella. Así un
    /// atributo de más no corre los de la forma, y se sigue sabiendo de qué cara cuelga cada uno.
    fn con(&self, elegido: fn(&Registro) -> bool) -> Vec<Vec<Dato>> {
        let mut cuenta = [0; 3];
        let lugares: Vec<Dato> = self
            .registros
            .iter()
            .map(|r| {
                let clase = usize::from(r.es_atributo()) + 2 * usize::from(r.es_cabecera());
                cuenta[clase] += 1;
                Dato::Enlace(clase, cuenta[clase])
            })
            .collect();
        let elegidos = self.registros.iter().filter(|r| elegido(r));
        elegidos.map(|r| r.comparable(&lugares)).collect()
    }

    fn leer(bytes: &[u8]) -> Option<Self> {
        let (firma, ancho) = FIRMAS.iter().find(|(f, _)| bytes.starts_with(f))?;
        let mut l = Lector {
            bytes: &bytes[firma.len()..],
            ancho: *ancho,
        };
        // Versión, cantidades y banderas; luego programa, versión y fecha.
        l.tomar(4 * l.ancho)?;
        for _ in 0..3 {
            let Dato::Texto(_) = l.suelto()? else {
                return None;
            };
        }
        let Dato::Numero(unidad) = l.suelto()? else {
            return None;
        };
        l.suelto()?;
        l.suelto()?;
        let registros = l.registros()?;
        let existe = |p: i64| p == -1 || usize::try_from(p).is_ok_and(|p| p < registros.len());
        let todos_existen = registros.iter().flat_map(|r| &r.datos).all(|d| match d {
            Dato::Puntero(p) => existe(*p),
            _ => true,
        });
        todos_existen.then_some(Self { unidad, registros })
    }
}

impl Registro {
    /// Sin lo que cambia al guardar: el enlace a sus atributos y su número de historial.
    fn comparable(&self, lugares: &[Dato]) -> Vec<Dato> {
        let resto = match self.datos.as_slice() {
            [Dato::Puntero(_), Dato::Entero(_), resto @ ..] | [Dato::Puntero(_), resto @ ..] => {
                resto
            }
            todos => todos,
        };
        let mut datos = vec![Dato::Nombre(self.nombre.clone())];
        match posicion(&self.nombre, resto) {
            Some(numeros) => datos.extend(numeros),
            None => datos.extend(resto.iter().map(|d| {
                match d {
                    Dato::Puntero(p) => usize::try_from(*p)
                        .ok()
                        .and_then(|p| lugares.get(p).cloned())
                        .unwrap_or(Dato::Puntero(-1)),
                    _ => d.clone(),
                }
            })),
        }
        datos
    }
}

/// Los números de una transformación, vaya escrita como números o como texto.
fn posicion(nombre: &str, datos: &[Dato]) -> Option<Vec<Dato>> {
    if nombre != "transform" {
        return None;
    }
    let mut numeros = Vec::new();
    for d in datos {
        match d {
            Dato::Numero(x) => numeros.push(*x),
            Dato::Texto(t) => {
                let palabras = std::str::from_utf8(t).ok()?.split_whitespace();
                numeros.extend(palabras.map_while(|p| p.parse::<f64>().ok()));
            }
            _ => {}
        }
    }
    // Nueve de la matriz, tres del desplazamiento y la escala.
    let dato = |(i, x)| match i {
        9..=11 => Dato::Numero(x),
        _ => Dato::Factor(x),
    };
    let elegidos = numeros.get(..NUMEROS_DE_POSICION)?.iter().copied();
    Some(elegidos.enumerate().map(dato).collect())
}

struct Lector<'a> {
    bytes: &'a [u8],
    /// Bytes de un entero.
    ancho: usize,
}

impl<'a> Lector<'a> {
    fn tomar(&mut self, n: usize) -> Option<&'a [u8]> {
        let (antes, despues) = self.bytes.split_at_checked(n)?;
        self.bytes = despues;
        Some(antes)
    }

    fn entero(&mut self, ancho: usize) -> Option<i64> {
        let b = self.tomar(ancho)?;
        Some(match ancho {
            1 => i64::from(b[0]),
            2 => i64::from(u16::from_le_bytes(b.try_into().ok()?)),
            4 => i64::from(i32::from_le_bytes(b.try_into().ok()?)),
            _ => i64::from_le_bytes(b.try_into().ok()?),
        })
    }

    fn numero(&mut self) -> Option<f64> {
        Some(f64::from_le_bytes(self.tomar(8)?.try_into().ok()?))
    }

    /// Texto precedido de su largo, que ocupa `ancho` bytes.
    fn texto(&mut self, ancho: usize) -> Option<Vec<u8>> {
        let n = usize::try_from(self.entero(ancho)?).ok()?;
        Some(self.tomar(n)?.to_vec())
    }

    fn suelto(&mut self) -> Option<Dato> {
        let marca = self.tomar(1)?[0];
        let mut d = Vec::new();
        self.dato(marca, &mut d)?;
        d.pop()
    }

    /// Añade el dato de la marca dada; `None` si no se conoce.
    fn dato(&mut self, marca: u8, datos: &mut Vec<Dato>) -> Option<()> {
        let numeros = match marca {
            6 | 23 => 1,
            22 => 2,
            19 | 20 => 3,
            _ => 0,
        };
        for _ in 0..numeros {
            datos.push(Dato::Numero(self.numero()?));
        }
        if numeros > 0 {
            return Some(());
        }
        datos.push(match marca {
            2 => Dato::Entero(self.entero(1)?),
            3 => Dato::Entero(self.entero(2)?),
            4 | 21 => Dato::Entero(self.entero(self.ancho)?),
            12 => Dato::Puntero(self.entero(self.ancho)?),
            7 => Dato::Texto(self.texto(1)?),
            8 => Dato::Texto(self.texto(2)?),
            9 | 18 => Dato::Texto(self.texto(4)?),
            10 => Dato::Logico(true),
            11 => Dato::Logico(false),
            13 | 14 => Dato::Nombre(String::from_utf8(self.texto(1)?).ok()?),
            15 => Dato::Abre,
            16 => Dato::Cierra,
            _ => return None,
        });
        Some(())
    }

    fn registros(&mut self) -> Option<Vec<Registro>> {
        let mut registros = Vec::new();
        let mut datos = Vec::new();
        while let Some(marca) = self.tomar(1) {
            if marca[0] == FIN_DE_REGISTRO {
                registros.push(registro(std::mem::take(&mut datos)));
            } else {
                self.dato(marca[0], &mut datos)?;
            }
        }
        // La marca final («End of … data») no cierra su registro; sin ella, los datos están cortados.
        let fin = registro(datos).nombre;
        (fin.starts_with("End-of-") && fin.ends_with("-data")).then_some(registros)
    }
}

const FIN_DE_REGISTRO: u8 = 17;

/// El nombre del registro son sus primeras palabras: «plane», «surface» es «plane-surface».
fn registro(datos: Vec<Dato>) -> Registro {
    let mut nombre: Vec<String> = Vec::new();
    let mut resto = datos.into_iter().peekable();
    while let Some(Dato::Nombre(n)) = resto.next_if(|d| matches!(d, Dato::Nombre(_))) {
        nombre.push(n);
    }
    Registro {
        nombre: nombre.join("-"),
        datos: resto.collect(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn texto(marca: u8, s: &str) -> Vec<u8> {
        let mut b = vec![marca];
        match marca {
            18 => b.extend((s.len() as u32).to_le_bytes()),
            _ => b.push(s.len() as u8),
        }
        b.extend(s.as_bytes());
        b
    }

    fn numeros(marca: u8, v: &[f64]) -> Vec<u8> {
        let mut b = vec![marca];
        b.extend(v.iter().flat_map(|x| x.to_le_bytes()));
        b
    }

    fn entero(marca: u8, x: i32) -> Vec<u8> {
        [vec![marca], x.to_le_bytes().to_vec()].concat()
    }

    fn cabecera(programa: &str, unidad: f64) -> Vec<u8> {
        let cantidades = [223i32, 0, 1, 12].map(i32::to_le_bytes).concat();
        let tolerancias = [1e-6, 1e-10].map(|x| numeros(6, &[x])).concat();
        [
            b"ASM BinaryFile4".to_vec(),
            cantidades,
            texto(7, programa),
            texto(7, "ACIS 223.00 NT"),
            texto(7, "Sat Dec 26 04:47:46 2026"),
            numeros(6, &[unidad]),
            tolerancias,
        ]
        .concat()
    }

    /// Un cuerpo con su posición, un plano y un atributo delante, que corre los punteros.
    fn sab(programa: &str, x: f64, posicion: &[u8], atributo: Option<&str>) -> Vec<u8> {
        let mut b = cabecera(programa, 1.0);
        let corre = i32::from(atributo.is_some());
        if let Some(a) = atributo {
            b.extend(
                [
                    texto(14, "Nota"),
                    texto(13, "attrib"),
                    entero(12, -1),
                    texto(7, a),
                    vec![17],
                ]
                .concat(),
            );
        }
        let cabeza = |n: &str| [texto(13, n), entero(12, corre - 1), entero(4, -1)].concat();
        b.extend(
            [
                cabeza("body"),
                entero(12, corre + 1),
                entero(12, corre + 2),
                vec![17],
            ]
            .concat(),
        );
        b.extend(
            [
                texto(14, "plane"),
                cabeza("surface"),
                numeros(19, &[x, 0.0, 0.0]),
                vec![11, 17],
            ]
            .concat(),
        );
        b.extend([cabeza("transform"), posicion.to_vec(), vec![17]].concat());
        b.extend(
            [
                texto(14, "End"),
                texto(14, "of"),
                texto(14, "ASM"),
                texto(13, "data"),
            ]
            .concat(),
        );
        b
    }

    fn como_texto(dx: f64) -> Vec<u8> {
        texto(
            18,
            &format!("1 0 0 0 1 0 0 0 1 {dx} 0 0 1 no_rotate no_reflect no_shear "),
        )
    }

    fn como_numeros(dx: f64, escala: f64) -> Vec<u8> {
        let ejes = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|v| numeros(20, &v));
        let resto = [
            numeros(19, &[dx, 0.0, 0.0]),
            numeros(6, &[escala]),
            vec![11, 11, 11],
        ];
        [ejes.concat(), resto.concat()].concat()
    }

    #[test]
    fn regrabar_no_cambia_la_forma() {
        let a = sab("Autodesk AutoCAD", 2.0, &como_numeros(5.0, 1.0), None);
        let b = sab("Open Design Alliance", 2.0 + 1e-9, &como_texto(5.0), None);
        assert_eq!(comparar(&a, &b), Some(Diferencia::Ninguna));
    }

    #[test]
    fn ve_el_cambio_de_forma_de_posicion_y_de_escala() {
        let a = sab("x", 2.0, &como_numeros(5.0, 1.0), None);
        for b in [
            sab("x", 2.001, &como_numeros(5.0, 1.0), None),
            sab("x", 2.0, &como_numeros(5.001, 1.0), None),
            sab("x", 2.0, &como_texto(5.001), None),
            sab("x", 2.0, &como_numeros(5.0, 1.001), None),
        ] {
            assert_eq!(comparar(&a, &b), Some(Diferencia::Forma));
        }
    }

    #[test]
    fn un_atributo_de_mas_no_es_un_cambio_de_forma() {
        let sin = sab("x", 2.0, &como_texto(5.0), None);
        let con = |t| sab("x", 2.0, &como_texto(5.0), Some(t));
        assert_eq!(comparar(&sin, &con("a")), Some(Diferencia::Atributos));
        assert_eq!(comparar(&con("a"), &con("b")), Some(Diferencia::Atributos));
        assert_eq!(comparar(&con("a"), &con("a")), Some(Diferencia::Ninguna));
    }

    #[test]
    fn un_atributo_que_cambia_de_cara_se_nota() {
        let con = |cara: i32| {
            let mut b = cabecera("x", 1.0);
            b.extend([texto(13, "face"), entero(12, 2), entero(4, -1), vec![17]].concat());
            b.extend([texto(13, "face"), entero(12, -1), entero(4, -1), vec![17]].concat());
            let color = [
                texto(14, "Color"),
                texto(13, "attrib"),
                entero(12, -1),
                entero(4, -1),
            ];
            b.extend([color.concat(), entero(12, cara), entero(4, 3), vec![17]].concat());
            b.extend(
                [
                    texto(14, "End"),
                    texto(14, "of"),
                    texto(14, "ASM"),
                    texto(13, "data"),
                ]
                .concat(),
            );
            b
        };
        assert_eq!(comparar(&con(0), &con(0)), Some(Diferencia::Ninguna));
        assert_eq!(comparar(&con(0), &con(1)), Some(Diferencia::Atributos));
        assert_eq!(
            comparar(&con(0), &con(7)),
            None,
            "apunta a un registro que no existe"
        );
    }

    #[test]
    fn dos_textos_que_no_son_utf8_no_se_confunden() {
        let con = |letra: u8| {
            let mut b = sab("x", 2.0, &como_texto(5.0), Some("z"));
            let i = b.iter().rposition(|x| *x == b'z').unwrap();
            b[i] = letra;
            b
        };
        assert_eq!(
            comparar(&con(0xE1), &con(0xE9)),
            Some(Diferencia::Atributos)
        );
    }

    #[test]
    fn lo_que_no_se_entiende_no_se_da_por_igual() {
        let a = sab("x", 2.0, &como_texto(5.0), None);
        let rara = sab("x", 2.0, &[99], None);
        assert_eq!(comparar(&a, &rara), None);
        assert_eq!(comparar(&a, b"400 0 1 0"), None);
        for corte in 0..a.len() {
            assert_eq!(comparar(&a, &a[..corte]), None, "cortado en {corte}");
        }
    }
}
