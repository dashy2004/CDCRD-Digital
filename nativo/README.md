# CDCRD nativo

Aplicación de escritorio en Rust para Windows: lee los listados de losas, corre las
verificaciones contra el CDCRD y escribe la memoria de cálculo en Word. Trabaja en el
equipo: no usa internet, ni Python, ni un asistente de IA, y no necesita Word para generar
el documento.

## Qué hace hoy

| Parte | Entrada | Salida |
|---|---|---|
| Losas | Listados `.TXT` de Losas.exe o LosasPlus y su `.DL` | Tabla de resultados y puntos que no cuadran |
| Cargas | Libro de Excel (`.xlsx`, `.xlsm`, `.xls`) con la sobrecarga y las hojas «Espesor …» y «Carga …» | Capítulo de cargas y cruce de cada losa con su listado |
| Verificaciones | Formularios, tablas pegadas de Excel o JSON | Chequeos con su cláusula y veredicto |
| Edificios de ETABS | El Excel que exporta ETABS y el libro con las hojas de espectro, cortante basal y Art. 38 | Un capítulo por bloque: sismo, modelo, análisis y diseño |
| Capítulos propios | Archivos JSON con texto, fórmulas, figuras, tablas y ejemplos, y sus datos en JSON o CSV | Capítulos con ecuaciones de Word, tablas completas y ejemplos paso a paso |
| Memoria | Lo anterior y los textos del documento | Word con portada, hoja de control, índice, capítulos y anexo |
| Proyecto | Todo lo anterior | Un solo archivo `.cdcrd` |

Verificaciones: derivas de piso, participación modal, escalado del cortante dinámico, zapata
aislada, irregularidad torsional, irregularidades verticales y muro estructural especial. Los
límites normativos se incrustan al compilar desde `datos/machine/`, que sigue siendo la única
fuente; el muro especial lleva sus fórmulas en el código, con artículo y página, como el guion
de Python del que es paridad (`calculo/verificaciones/verificacion_muro_especial.py`).

## Qué falta

- Las fundaciones de SAFE. Si los datos las traen, la aplicación se detiene y lo dice; para esas
  memorias use `calculo/memoria-diseno`.
- Cargar los edificios de ETABS desde la ventana. Hoy entran con un `fuentes.json`.
- Escribir los capítulos propios desde la ventana. Hoy son archivos JSON.
- El motor de elementos finitos de EstructurasRD.

### Edificios de ETABS

En `fuentes.json`, cada edificio es un elemento de `bloques`:

```json
{
  "bloques": [
    {
      "nombre": "Bloque A",
      "etabs_xlsx": "etabs/bloque_a.xlsx",
      "espectro": "hojas/bloque_a.xlsx",
      "art38": "hojas/bloque_a_art38.xlsx"
    }
  ],
  "bloques_json": ["leidos/bloque_b.json"]
}
```

- `etabs_xlsx`, obligatorio: el libro de tablas exportado por ETABS. La clave `etabs`, con la ruta
  del `.EDB`, es la del motor en Python: puede ir al lado, pero esta aplicación no abre modelos.
- `espectro`: libro con la hoja de parámetros sísmicos, la tabla de período y aceleración, y la de
  cortante basal cuasiestático. `art38`: libro con las hojas «Art.38(1)» y «Art.38(2)». Son
  opcionales: sin ellos, el capítulo no abre esas secciones ni las nombra. Si el libro declarado no
  trae una de las hojas, se avisa.
- `casos`, opcional: cómo llama el modelo a sus casos (vea abajo).
- `peso_en_la_base`, opcional: toneladas del peso sísmico que caen en el nivel de la base. Explica
  que el sismo estático dé menos que el espectral escalado; sin él, la diferencia se avisa.
- `bloques_json`: bloques ya leídos, con el formato de `data.json`.
- Las rutas son relativas al manifiesto. No puede haber dos bloques con el mismo nombre.

La memoria busca los casos por su nombre de costumbre, sin mirar las mayúsculas. Si el modelo usa
otros, se declaran en su bloque, uno o varios por papel:

```json
"casos": {"muerta": ["Dead", "ACAB"], "viva": "CV", "ex": "SISX", "ey": "SISY", "modal": "MODOS"}
```

| Clave | Papel | De costumbre | Con varios |
|---|---|---|---|
| `muerta`, `viva`, `viva_techo` | Cargas de gravedad | Dead, Live, LiveT | Una fila por caso |
| `ex`, `ey` | Sismo espectral en X y en Y | Ex, Ey | Una fila por caso; en cortantes y derivas, el mayor |
| `qx`, `qy` | Sismo estático por coeficiente: el patrón | Qx, QY | Una fila por patrón; el peso, el mayor |
| `viento`, `torsion_accidental` | Viento y torsión accidental | Solo declarados | Una fila por caso |
| `modal` | Caso modal | Modal o, si no está, el primero con modos | Una tabla por caso |

Un caso lleva factor de escala si se escribe `{"caso": "SISX", "factor": 1.23}`: multiplica sus
reacciones, cortantes y derivas, y la memoria lo dice; sin factor dice «sin escalar». El tipo del
caso manda sobre su nombre: `ex` y `ey` deben ser espectrales y `qx` y `qy` estáticos, y ningún
caso hace dos papeles. Con varios casos de gravedad en un papel, la tabla da su total. Los casos
con reacción en la base y sin papel salen en una observación.

Un caso declarado que no está en el modelo es un error que lista los que hay. Si no se declara y el
de costumbre no está, una observación propone los del modelo. Un modelo sin sismo estático es
normal y no avisa.

El capítulo del modelo de acero sale de la lectura de Tekla (`tekla.json`, contrato
`tekla-memoria/1`), que se declara en `memoria.json` con `"tekla": "tekla.json"`. Sus fotos van en
la misma carpeta, con el índice que la lectura nombra. Las sumas se comprueban contra el resumen.

Una cantidad que la lectura no trae sale como «—», igual que el total que depende de ella, y va a
las observaciones. El índice y las fotos se nombran sin carpeta: un nombre con `/`, `\`, `..` o
una unidad de disco no se abre.

La vista del modelo se pone en `memoria.json`:
`"vistas_bloque": {"Bloque A": "vista_a.png"}`.

### Capítulos propios

Lo que el programa no calcula se escribe en capítulos propios: explicación, regla con su
ecuación, ejemplo desarrollado, figura y tabla completa. Los números salen de archivos de datos,
y CUMPLE o NO CUMPLE lo decide el programa. Si el contenido tiene errores, los dice todos juntos
y no escribe el documento.

```powershell
cdcrd memoria ejemplos/capitulos/memoria.json memoria.docx
```

El contrato está en [docs/capitulos-propios.md](docs/capitulos-propios.md) y la plantilla, con
datos inventados, en [ejemplos/capitulos/](ejemplos/capitulos/). Con `"tipo_entrega": "academica"`
la portada lleva integrantes, profesor y asignatura, y no hay firmas ni hoja de control. Por
ahora, desde la consola; un `.cdcrd` conserva los capítulos.

### Qué exportar de ETABS

El lector usa el libro `.xlsx` que escribe ETABS, sin tener ETABS instalado. Con el modelo
analizado y diseñado (los muros también: su diseño no se guarda en el modelo), en
*Display > Show Tables* marque las tablas, seleccione todos los casos, combinaciones y modos, y
use *Export to Excel*. Sirve cualquier sistema de unidades: el lector toma las de cada columna.

| Tablas | Si faltan |
|---|---|
| Story Definitions, Base Reactions, Story Drifts, Story Forces, Modal Participating Mass Ratios | No se lee el libro |
| Program Control; Material Properties: General y Concrete Data; Frame y Area Section Property Definitions - Summary; Frame y Area Assignments - Section Properties; Load Pattern Definitions y su Auto Seismic - User Coefficient; Shell Uniform Load Sets; Mass Source Definition; Load Case Definitions - Summary; Load Combination Definitions; Mass Summary by Story; Concrete Column, Beam y Joint Design Summary | Se avisa y ese dato queda vacío |
| Con muros: Pier Label Definitions, Area Assignments - Pier Labels, Shear Wall Pier Design Summary, Shear Wall Design Preferences, Shear Wall Design Load Combination Data | Se avisa; sin el resumen, los muros quedan «sin diseño» |
| Project Information | El modelo toma el nombre del libro |

Son errores que dicen la tabla y la fila o la celda: un texto donde va un número, un número que
ETABS siempre da y viene vacío, una fórmula sin su valor guardado, una unidad desconocida, y filas,
celdas o tablas cortadas, repetidas o fuera de orden. Se avisa si un caso definido no tiene
resultados, si hay elementos de hormigón sin diseñar y si el diseño trae datos vacíos: esos salen
como «—», nunca como 0. Para ver lo leído:
`cargo run -p cdcrd-nucleo --example leer_etabs -- libro.xlsx`.

Falta probarlo con un libro exportado por ETABS: el formato se tomó de uno de SAFE, y los nombres
de las columnas, de ETABS 23.3.0.

## Límites conocidos de la zapata

Lo que el modelo no alcanza queda INCOMPLETO, no CUMPLE:

- El punzonamiento con columna de borde o de esquina, por el momento transferido.
- Cortante, punzonamiento y flexión cuando hay momentos últimos: `Pu` se reparte uniforme.
- La presión de servicio, con o sin sismo, cuando hay levantamiento y excentricidad en los dos
  sentidos a la vez. Si la presión lineal ya supera la admisible, es NO CUMPLE. Con excentricidad
  en un solo sentido se usa el contacto parcial, 2P / (3·b·(lado/2 − e)), y si la resultante cae
  fuera de la zapata es NO CUMPLE.
- La flexión cuando la sección no queda controlada por tracción con el mayor entre el acero
  requerido y el provisto: φ = 0.90 no vale (ACI 318-19 21.2.2). El acero sale del bloque de
  compresión, a = As·fy / (0.85·f'c·b); si ningún acero alcanza, es NO CUMPLE.

**Revise a mano estos dos puntos: la verificación puede dar CUMPLE sin mirarlos.**

- Núcleo central con sismo: el renglón de excentricidad solo mira las cargas de gravedad.
- Acero mínimo junto a la columna con cortante alto (Volumen I, T5 5.8.15.2).

## Diferencias con el motor en Python

- Avisa si el `.DL` y el listado traen valores distintos, si faltan o se repiten bordes y si una
  losa tiene armadura pero no momentos.
- Transcribe los tres decimales del listado; el Python redondea a dos.
- Con libro de cargas, la tabla de losas sigue usando las luces, el espesor y la carga del
  listado, que son los de sus momentos. Avisa si el libro trae otra carga u otro espesor, si falta una losa
  en la hoja de cargas, si un espesor es menor que el calculado y si una qu del resumen no sale de 1.2·qd + 1.6·ql.
- Empareja la carga muerta de entrepiso y techo por el espesor de losa, no por el orden.
- Si un nivel no tiene sus hojas en el libro, la ventana lo avisa y sigue; con un `fuentes.json`
  se detiene, como el Python.
- En un `.xls`, los valores lógicos y las fechas llegan con su tipo, como en el `.xlsx`; el Python
  los lee como 1 o 0 y como número de serie. Un nivel del Art. 38 con una relación vacía o que no
  es un número se conserva sin valor; el Python lo salta.

- En los edificios, lo que ETABS no da sale como «—» y no como 0, y una tabla sin filas se cambia por
  una frase. Faltar una hoja de cálculo no detiene la memoria: se omite su sección. Los nombres de
  los casos se pueden declarar. Llegan a las observaciones las columnas con P-M-M > 1.00, los
  niveles por revisar del Art. 38 y los mensajes de diseño de columnas y nudos. El espectro es una gráfica
  de Word, con sus datos. La lista completa está en `pruebas/paridad_bloques.py`.

## Uso

Para instalarla, vea [instalador/README.md](instalador/README.md).

`cdcrd-ventana.exe` abre la interfaz. En «Losas y memoria» suelte los `.TXT` y complete los
datos del documento; en «Verificaciones» agregue las que necesite. «Guardar» reúne todo en un
`.cdcrd`, y «Generar memoria en Word» escribe el documento. El proyecto guarda la última
lectura de cada listado: abre aunque los `.TXT` no viajen con él, y lo avisa.

Un número con coma («1,8») no se acepta: el campo queda en rojo y la verificación no se calcula
hasta corregirlo. Si un dato tiene valor por omisión, el campo y la memoria dicen cuál se usa.

El libro de cargas se suelta igual que los listados. Cada nivel toma las hojas que se llaman como
él («Espesor N1» y «Carga N1» para el nivel N1); si no coinciden, se eligen en la lista de la
izquierda, bajo «Libro de cargas».

### Una memoria desde `memoria.json`

Con capítulos propios, el modelo de acero y sin la descripción automática del proyecto:

```json
{
  "capitulos": ["capitulos/01_proyecto.json", "capitulos/02_cargas.json"],
  "omitir_descripcion": true,
  "tekla": "tekla/tekla.json",
  "unidades": "SI",
  "ppp_minimo": 200
}
```

```powershell
cdcrd memoria memoria.json memoria.docx
```

- Las rutas son relativas a `memoria.json`.
- `omitir_descripcion`: no escribe «Descripción del proyecto»; la trae un capítulo propio.
- `tekla`: la lectura del modelo de acero. Sus fotos van en la misma carpeta.
- `unidades`: `"SI"` imprime los capítulos de cargas, de losas y de edificio en kN, kN/m²,
  kN/m³, kN·m/m, MPa y t; sin la clave, en ton y kg/cm². Las secciones siguen en cm y el acero
  en cm². Solo cambia lo impreso: los listados, el libro de cargas y lo que se declara, como
  `peso_en_la_base`, van siempre en toneladas-fuerza.
- Con edificios de ETABS: `cdcrd memoria fuentes.json memoria.docx --memoria memoria.json`.

El espectro de diseño de un punto del mapa:

```powershell
cdcrd espectro --lat 18.47 --lon -69.90 --sitio d -o espectro.txt
```

`cdcrd.exe` hace lo mismo desde la consola:

```powershell
cdcrd datos fuentes.json data.json
cdcrd memoria fuentes.json memoria.docx --memoria memoria.json
cdcrd memoria edificio.cdcrd memoria.docx
cdcrd memoria memoria.json memoria.docx
cdcrd verificar zapata ejemplos/zapata.json
cdcrd verificar muro-especial ejemplos/muro-especial.json
cdcrd verificaciones
cdcrd comparar antes.dxf despues.dxf -o cambios.json
cdcrd auditar piezas.csv --niveles 0 4 7.5 --ajenos "Level 1" --otro otro-modelo.csv -o informe.json
```

`verificar` termina con 0 si cumple o no aplica, con 1 en los demás casos y con 2 si hubo un error.
`comparar` y `auditar` terminan con 0 si no encuentran nada, con 1 si hay algo que ver y con 2 si
hubo un error. Todavía no están en la ventana.

### Comparar dos dibujos

Empareja los objetos de dos DXF de texto por su identificador y dice cuáles faltan, cuáles son
nuevos y qué cambió en los demás. No carga los archivos en memoria: dos de 300 MB tardan unos
segundos. Un DWG se guarda antes como DXF. Límites:

- Solo sirve entre versiones del mismo archivo. Si se rehízo o se insertó en otro, los
  identificadores cambian; en ese caso avisa.
- Mira los objetos del dibujo y de los bloques. No mira las tablas de capas y estilos, las
  presentaciones, las unidades, los grupos, el orden de dibujo, las definiciones de imágenes ni los
  datos que un programa guarda fuera del objeto.
- `--tolerancia` vale para las posiciones, no para ángulos, escalas ni curvaturas.
- De los objetos de Civil 3D dice si difieren, no en qué.
- Los sólidos se comparan por su forma y su posición, no por sus bytes, que cambian al guardar.
  Los que solo se volvieron a guardar se cuentan aparte. Está probado con sólidos escritos por
  AutoCAD (ASM 232) y por ODA. Uno que no se pueda leer sale como cambio sin comprobar.
- Un valor por defecto escrito en un archivo y omitido en el otro cuenta como igual, solo en los
  más comunes: ancho de polilínea, elevación, grosor, color, escala de línea y normal.

### Auditar las piezas de un modelo

Lee una tabla con una fila por pieza, separada por «;», con esta cabecera:

```text
id;categoria;familia;tipo;nivel;marca;comentarios;volumen_m3;x_min;y_min;z_min;x_max;y_max;z_max
```

Las categorías pueden venir en inglés o en español. Va en m y m³, con las cotas en el mismo origen que las elevaciones de `--niveles`. Busca columnas y
muros que cruzan un nivel sin cortarse, piezas sin tipo, con tipo genérico, colgadas de un nivel
ajeno, sin marca o con nombres de herramientas, y las que se repiten en otro modelo. Mira la caja
que envuelve a la pieza, no su geometría: una columna inclinada junto a un piso sale como hallazgo.

### Cálculo sísmico

```
cdcrd sismo proyecto.json -o sismo.json
```

Con pocos datos del proyecto y el libro de tablas de ETABS calcula, con el CDCRD (Tomo I,
Título 2, edición de julio de 2026): el peso sísmico W, el período aproximado Ta, su límite
Cu·Ta y el período usado en cada dirección, Cs con sus mínimos, el cortante en la base, su
reparto por niveles con el cortante de piso y el vuelco, el factor de escala del análisis
espectral y los factores de las combinaciones con sismo. Termina con 0 si el cálculo queda
COMPLETO y con 1 si falta algún dato.

```json
{
  "nombre": "Edificio de ejemplo",
  "etabs_xlsx": "etabs/edificio.xlsx",
  "sitio": {"lat": 18.47, "lon": -69.90, "clase": "D"},
  "categoria_de_riesgo": "III",
  "sistema": "M-1",
  "casos": {
    "muerta": ["Dead", "SDL"],
    "ex": "SX", "ey": "SY",
    "qx": "EX", "qy": "EY",
    "torsion_accidental": "MT",
    "modal": "Modal"
  }
}
```

- `sitio`: latitud, longitud y clase de sitio. Ss y S1 se leen de las Figuras 4 y 5.
- `categoria_de_riesgo`: I a IV; da Ie (Tabla 3). `sistema`: la clave de la Tabla 11; da R, Ω0 y Cd.
- `casos`: el papel de cada caso, con las mismas claves que un bloque de `fuentes.json`. Son
  obligatorios `muerta` (las cargas del peso sísmico; `{"caso": "Almacén", "factor": 0.25}` para
  una fracción), `ex`, `ey` y `modal`. Se comprueba el tipo de cada caso en el libro.

Lo opcional que sustituye a un valor medido o deducido va como `{"valor": …, "motivo": "…"}`. Sin
motivo es un error, y la salida informa el valor medido junto al adoptado:

| Clave | Qué adopta | Sin ella |
|---|---|---|
| `sitio.ss`, `sitio.s1` | Aceleraciones de referencia, en g | Las del mapa |
| `hn` | Altura sísmica total, en m | La suma de alturas de «Story Definitions», con un aviso |
| `cu` | Coeficiente Cu | El de la Tabla 15; con SD1 < 0.2 g no lo hay y queda INCOMPLETO |
| `redundancia` | ρ, 1.0 o 1.3 | 1.0 en la categoría C (2.10.5.1.1) y 1.3 en las D, E y F (2.10.5.1.2). En las A y B el Código no lo fija: sin declararlo queda INCOMPLETO |
| `peso_en_la_base` | Peso que cae en el nivel de la base, en kN | La fila de la base de «Mass Summary by Story» |

Otras claves opcionales:

- `tabla_16`: la fila de la Tabla 16 (`porticos_acero`, `porticos_concreto`,
  `arriostramiento_excentrico`, `pandeo_restringido` u `otros`). Los sistemas de pórticos a
  momento la piden, porque su fila depende de la nota (a), que no sale del libro.
- `niveles`: los niveles que reciben fuerza, cada uno con `nombre`, `pisos` (los del modelo cuya
  masa suma) y, si se adopta, `altura_m` con su `motivo`. Sin ella, es nivel cada piso con masa, a
  la elevación del libro. Un piso con masa que quede fuera es un error.
- `sa_igual_a_sds`: toma Sa = SDS, que 2.10.8.1.2 permite, en vez de leer el espectro en el
  período. Solo cambia el resultado en la rampa inicial (T < T0) y pasado Ts.

`sismo.json` trae el estado, la edición del Código, de qué modelo salió, lo que falta (`faltas`,
con la tabla que lo daría), los avisos, lo adoptado, y cada resultado con sus `pasos`: fórmula,
números, numeral y página del PDF (la impresa más 3). Lo de cada dirección está en `direcciones`.
Además corre con esos números los verificadores `cortante-dinamico` y `masa-modal`.

Cómo se decide lo que el Código deja abierto:

- El período de cada dirección es el del modo que más masa mueve en ella, sin pasar de Cu·Ta
  (2.10.8.2.1.6). Si ese modo mueve menos de la mitad de la masa, se avisa.
- W es la suma de las reacciones verticales de los casos `muerta`. El peso de cada nivel es la
  masa de su piso por la gravedad. Si las dos cuentas difieren más de 0.5 %, se avisa.
- El peso del nivel de la base no recibe fuerza. Vb se calcula con W completo, que lo incluye,
  y se reparte entero entre los niveles; la salida da también lo que valdría sin ese peso.
- El factor de escala, máx(1, Vb/Vt), es solo para fuerzas. Las derivas se escalan solo con
  S1 ≥ 0.6 g (2.10.8.2.1.7).
- Las combinaciones del libro que llevan un caso espectral se contrastan con los factores
  calculados, con 0.5 % de tolerancia. Si lo traen dentro de otra combinación, se abre y los
  factores se multiplican; de una envolvente se revisa cada combinación que nombra. Las que no
  se pueden abrir se avisan.
- Si `hn` o la altura de un nivel se adopta y `hn` no coincide con el nivel más alto, un aviso
  da las dos cotas y la del piso más alto del modelo: pueden estar medidas desde bases distintas.

Tablas de ETABS que usa: Story Definitions, Base Reactions, Mass Summary by Story, Modal
Participating Mass Ratios, Load Case Definitions - Summary, Mass Source Definition y Load
Combination Definitions. Si falta la de masas o la reacción de un caso, dice cuál y qué cálculo se
queda sin hacer. Todavía no calcula el giro de la planta, las derivas, el diafragma ni las
irregularidades, y trabaja con un solo libro.

## Compilar

Con Rust 1.95 o posterior. En Windows, sin Visual Studio, sirve la variante GNU con
[WinLibs](https://winlibs.com) en la ruta; la biblioteca de la ventana necesita su `dlltool` y su `as`.

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\winlibs\mingw64\bin;$env:Path"
cargo build --release
```

La consola sola no necesita WinLibs: `cargo build --release -p cdcrd --no-default-features`.

## Comprobar

```powershell
cargo test
python pruebas/paridad_memoria.py target/release/cdcrd.exe
python pruebas/paridad_bloques.py target/release/cdcrd.exe
python pruebas/paridad_verificaciones.py
python pruebas/paridad_hojas.py
python pruebas/paridad_etabs.py
```

Los guiones comparan esta aplicación con los motores en Python; `paridad_memoria.py`,
`paridad_bloques.py` y `paridad_hojas.py` necesitan las dependencias de `calculo/memoria-diseno`. Los resultados son de apoyo: los revisa y firma el
ingeniero responsable.
