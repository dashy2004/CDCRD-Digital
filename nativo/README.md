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
espectral, los factores de las combinaciones con sismo, el giro de la planta (CIT y Ax) y las
derivas de diseño por columna. Termina con 0 si el cálculo queda COMPLETO y todo lo comprobado
cumple, y con 1 si falta algún dato o algo NO CUMPLE.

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
  },
  "desplazamientos": {"archivos": ["etabs/nudos EX.csv.gz", "etabs/nudos Modal.csv.gz"], "unidad": "m"}
}
```

- `sitio`: latitud, longitud y clase de sitio. Ss y S1 se leen de las Figuras 4 y 5.
- `categoria_de_riesgo`: I a IV; da Ie (Tabla 3). `sistema`: la clave de la Tabla 11; da R, Ω0 y Cd.
- `casos`: el papel de cada caso, con las mismas claves que un bloque de `fuentes.json`. Son
  obligatorios `muerta` (las cargas del peso sísmico; `{"caso": "Almacén", "factor": 0.25}` para
  una fracción), `ex`, `ey` y `modal`. Se comprueba el tipo de cada caso en el libro. El giro y
  la torsión accidental de las derivas piden además `qx`, `qy` y `torsion_accidental`, uno solo
  de cada uno.

Lo opcional que sustituye a un valor medido o deducido va como `{"valor": …, "motivo": "…"}`. Sin
motivo es un error, y la salida informa el valor medido junto al adoptado:

| Clave | Qué adopta | Sin ella |
|---|---|---|
| `sitio.ss`, `sitio.s1` | Aceleraciones de referencia, en g | Las del mapa |
| `hn` | Altura sísmica total, en m | La suma de alturas de «Story Definitions», con un aviso |
| `cu` | Coeficiente Cu | El de la Tabla 15; con SD1 < 0.2 g no lo hay y queda INCOMPLETO |
| `redundancia` | ρ, 1.0 o 1.3 | 1.0 en la categoría C (2.10.5.1.1) y 1.3 en las D, E y F (2.10.5.1.2). En las A y B el Código no lo fija: sin declararlo queda INCOMPLETO |
| `peso_en_la_base` | Peso que cae en el nivel de la base, en kN | La fila «Base» de «Mass Summary by Story» |

Otras claves opcionales:

- `tabla_16`: la fila de la Tabla 16 (`porticos_acero`, `porticos_concreto`,
  `arriostramiento_excentrico`, `pandeo_restringido` u `otros`). Los sistemas de pórticos a
  momento la piden, porque su fila depende de la nota (a), que no sale del libro.
- `niveles`: los niveles que reciben fuerza, cada uno con `nombre`, `pisos` (los del modelo cuya
  masa suma) y, si se adopta, `altura_m` con su `motivo`. Sin ella, es nivel cada piso con masa, a
  la elevación del libro. Un piso con masa que quede fuera es un error.
- `sa_igual_a_sds`: toma Sa = SDS para cualquier período, que 2.10.8.1.2 permite.
- `usar_la_rampa`, con `motivo`: usa la rama ascendente del espectro cuando T < T0.
- `muertas_que_restan` y `pisos_sin_masa`, con `nombres` y `motivo`: los casos de carga muerta
  cuya reacción es de signo contrario y se acepta que reste, y los pisos sin fila de masa que se
  acepta que no pesen.
- `tablas_sueltas`: tablas de geometría de ETABS que vienen fuera del libro, una por archivo
  `.csv` o `.csv.gz` con el nombre de la tabla («Floor Object Connectivity.csv»). Lleva
  `carpeta` o `archivos`, y `unidad_de_longitud`, porque un CSV no trae la fila de unidades.
  Valen «Point Object Connectivity», «Column», «Beam», «Brace» y «Floor Object Connectivity»,
  «Frame Assignments - Section Properties», «Area Assignments - Section Properties» y
  «Diaphragm Definitions»; las de fuerzas y resultados van en el libro. Una tabla que está en el
  libro y suelta tiene que decir lo mismo en los dos sitios, y un paño o una barra que nombre
  un nudo que no está es un error: las tablas no son del mismo modelo. Con los paños de
  «Floor Object Connectivity» la planta es la real, con sus aberturas y sus losas separadas, y
  `giro_y_derivas.plantas[].contorno` da su borde para dibujarla.
  Entre el libro y el archivo las coordenadas de un nudo pueden diferir hasta 2 mm, con aviso;
  el largo de cada columna, viga y riostra se contrasta con la distancia entre sus nudos, y si
  no casan las tablas son de otra versión del modelo.
  Un paño cuya sección es «Opening», «None» o «Null» se toma como una abertura dibujada sobre
  la losa: se resta de ella y cuenta en H-3. Un paño sin sección de losa reconocida no cuenta
  como piso, con aviso. **No comprobado:** no se ha visto todavía cómo exporta ETABS una
  abertura dibujada como objeto; esos tres nombres son los que se esperan.
- `desplazamientos`: los archivos `.csv` o `.csv.gz` con la tabla «Joint Displacements» y su
  `unidad` de longitud, cuando no va en el libro.
- `diafragma_rigido`, con `motivo`: deja usar las tablas «Max Over Avg» de ETABS para el giro si
  no hay desplazamientos de los nudos.
- `tabla_19`: la fila de la Tabla 19 (`hasta_4_niveles_sin_muros`, `mamposteria_en_voladizo`,
  `muros_de_ductilidad_limitada` o `demas`, que es la que se toma sin declararla).
  `dos_lineas_de_resistencia`: `true` o `false`; hace falta cuando el límite pasa de 0.010·hpx
  en las categorías D, E y F (2.10.11.2). Con un sistema de muros de mampostería o de ductilidad
  limitada la fila no se supone: hay que declararla.
- `planta_por_vigas`, con `motivo`: acepta la planta de cada nivel deducida de sus vigas cuando el
  libro no trae «Floor Object Connectivity». Sin ella, un nudo de columna sin viga a la cota de
  un piso (puede ser una losa plana) o unas vigas que no unen todo el nivel (pueden ser dos
  losas) dejan el resultado INCOMPLETO.
- `tabla_16_motivo`: por qué la fila declarada en `tabla_16` no es la del sistema, cuando da un
  período mayor. Sin él, falta. Un `cu` mayor que el de la Tabla 15 es NO CUMPLE.
- `diafragmas`: una lista con lo que el libro no dice del diafragma de un nivel. Cada entrada
  lleva `pisos` (los de «Story Definitions»), su `motivo` y al menos una de estas: `lamina_metalica`
  (`true` si es una lámina acanalada sin losa de concreto, 2.10.3.2), `clase` (`flexible`,
  `rigido` o `semirrigido`, que se adopta tal cual; `clase_x` y `clase_y` si no es la misma con
  el sismo en cada dirección) o `dimension_x_m` y `dimension_y_m` (lo que
  mide en planta un nivel sin losa, en vez de lo medido en sus barras).

Un número que no puede ser (una altura de 1e300, una masa negativa, una participación modal mayor
que 1) es un error que nombra el dato. Los topes son físicos y amplios, no del Código. Una clave
repetida en el `proyecto.json` también es un error.

`sismo.json` trae el estado, la edición del Código, de qué modelo salió, lo que falta (`faltas`,
con la tabla que lo daría), los avisos, lo adoptado, las `comprobaciones` con su veredicto
(CUMPLE o NO CUMPLE) y cada resultado con sus `pasos`: fórmula, números, numeral y página del PDF
(la impresa más 3). Lo de cada dirección está en `direcciones`, y el giro y las derivas, en
`giro_y_derivas`. Además corre con esos números los verificadores `cortante-dinamico` y
`masa-modal`.

Cómo se decide lo que el Código deja abierto:

- El período de cada dirección es el del modo que más masa mueve en ella, sin pasar de Cu·Ta
  (2.10.8.2.1.6). Si ese modo mueve menos de la mitad de la masa, se avisa. Si otro modo mueve al
  menos el 90 % de lo que mueve él, se dan los dos y se usa el que da más cortante.
- Por debajo de T0, el cortante estático se calcula con la meseta, Sa = SDS, y no con la rama
  ascendente de la ecuación 11. **Es una decisión del programa hacia el lado seguro, no una
  exigencia del Código**: la salida lo dice, con el valor de la ecuación al lado y cuánto cambia.
  Quien quiera la rampa declara `usar_la_rampa`.
- Los umbrales de SDS, SD1 y S1 (Tablas 9, 10 y 15, ecuación 24 y 2.10.8.2.1.7) se leen con una
  holgura de 1e-9: 2/3 × 0.30 es 0.20.
- W es la suma de las reacciones verticales de los casos `muerta`. El peso de cada nivel es la
  masa de su piso por la gravedad. Si las dos cuentas difieren más de 0.5 %, se avisa; si más de
  2 %, el resultado queda INCOMPLETO: falta o sobra un patrón de carga, y el factor de escala
  hereda la diferencia entera. Olvidar el peso propio deja W en una fracción y la escala en
  1.000. Una reacción de signo contrario no resta en silencio.
- Cada fila de «Mass Summary by Story» tiene que ser un piso o «Base», sin mirar mayúsculas. Una
  fila que no es ninguno, un piso sin fila y un nombre repetido (más de una torre) dejan el
  resultado INCOMPLETO.
- El peso del nivel de la base no recibe fuerza. Vb se calcula con W completo, que lo incluye,
  y se reparte entero entre los niveles; la salida da también lo que valdría sin ese peso. Si el
  caso estático del modelo concuerda con ese otro valor, se explica: no es un fallo.
- La masa del nivel más alto se pone en la cota del piso. Si sus nudos están a cotas distintas
  (una cubierta con cumbrera) y el libro trae «Assembled Joint Masses», se usa la cota media
  pesada con la masa; si no la trae, un aviso da la cota más baja y la más alta y las fuerzas por
  nivel con cada una. Una altura adoptada en `niveles` manda sobre las dos.
- El factor de escala, máx(1, Vb/Vt), es solo para fuerzas. Las derivas se escalan solo con
  S1 ≥ 0.6 g (2.10.8.2.1.7). Un caso espectral que da más cortante en la otra dirección que en
  la suya deja el resultado INCOMPLETO: los casos están cruzados.
- Pasar del límite de altura de la Tabla 11, una masa modal menor que el 90 % y una deriva mayor
  que la admisible son comprobaciones con veredicto NO CUMPLE, no avisos.
- Las combinaciones del libro que llevan un caso espectral se contrastan enteras, con 0.5 % de
  tolerancia: todas las cargas muertas con un mismo factor, que es el de la 6 (1.2 + 0.2·SDS) o
  el de la 7 (0.9 − 0.2·SDS) según lleve otras cargas, y el sismo con una dirección al 100 % y la
  otra al 30 %. Sin Ev solo vale en la 7 y en la 9, para la interfaz entre el suelo y la
  estructura (2.10.6.3.1, p. 72). Cada desacuerdo lleva su razón, y se avisa si el conjunto no
  cubre la 6 y la 7 con cada dirección al 100 %. El factor declarado de un caso va dentro del
  factor esperado. Las anidadas se abren; de una envolvente se revisa cada una que nombra.

#### Giro de la planta y derivas

- **Dónde hay piso.** Con «Floor Object Connectivity», la planta de cada nivel es la de sus
  paños. Sin ella se deduce, y se dice: el nivel tiene losa si algún objeto de área suyo es losa,
  y hay piso en un nudo si a él llega una viga del nivel a la cota del piso. ETABS parte las
  columnas en cada piso aunque allí no haya losa.
- **CIT** (2.10.8.1.13, ecuación 30) con las derivas, y **Ax** (2.10.8.1.14, ecuación 31) con los
  desplazamientos, entre 1 y 3. Se miden con el caso estático más y menos la torsión accidental,
  en las esquinas de los dos bordes extremos de la losa de cada nivel: Δmáx es la mayor de las
  cuatro y Δprom, su promedio con la menor. Al lado va la lectura con el promedio de todos los
  nudos de cada borde; para clasificar manda la mayor. Las tablas «Max Over Avg» de ETABS
  promedian todos los puntos del diafragma: solo se usan con `diafragma_rigido`, y solas dejan
  el giro INCOMPLETO.
- **Torsión accidental** (2.10.8.1.10 y 2.10.8.1.11). La que se pide al pie de un nivel es la
  suma, de ese nivel hacia arriba, de la fuerza de cada nivel por el 5 % de la dimensión de ese
  nivel perpendicular al sismo. Las fuerzas salen de «Story Forces», del caso estático, y se
  compara con el torsor acumulado que el caso de torsión del modelo deja en ese mismo pie: el
  caso se multiplica por el cociente. En el giro, el de cada nivel; en las derivas, el del pie del
  nivel con losa más bajo. La salida da la torsión de cada piso (`torsion_accidental.por_piso`)
  y el resultado con el caso tal como está.
- **Niveles sin losa** (una cubierta de correas). Entran con su propia dimensión, que sale de los
  nudos de sus vigas y riostras o se declara. Si «Story Forces» no trae su fila, su fuerza se
  separa de la del nivel de abajo con la proporción del reparto calculado, y se dice. Su torsión
  se suma mientras su diafragma no sea flexible: la salida da siempre las dos lecturas del CIT
  (`cit_con_la_fuerza_de_encima` y `cit_sin_la_fuerza_de_encima`) y dice cuál rige y por qué.
- **Diafragma de un nivel sin losa** (`giro_y_derivas.diafragmas`). Es flexible si se declara de
  lámina metálica, el sistema es de muros de corte o de pórticos de acero arriostrados y no
  tiene riostras en su plano ni vigas diagonales (2.10.3.2, condición 1). Si las tiene, trabaja
  como una cercha y decide la ecuación 13 (2.10.3.2.1), δMD / ΔPD > 2 con el caso estático, que
  se mide de dos maneras porque el Código no dice entre qué puntos: entre los dos extremos del
  diafragma y respecto de la recta por los muros. Si las dos no coinciden, queda semirrígido.
- **Con signo.** Las derivas y los desplazamientos de las esquinas van con su signo: un borde que
  retrocede resta en el promedio. Si el promedio no queda del lado del máximo, la irregularidad
  es extrema, el CIT se escribe 999 y Ax vale 3.
- **Sin declaración, lo más desfavorable.** La torsión de un nivel sin losa solo deja de sumarse
  si está declarado en `diafragmas` y resulta flexible, y solo en la dirección en que lo es. Si
  no es flexible, tiene además su propio CIT (`giro[].de_cubierta`), medido en los bordes
  extremos de sus barras: cada esquina contra el nudo de la losa más alta que esté en su
  vertical y, si no lo hay, desde la base (la fila lo dice en `desde`). Va aparte: no entra en
  el CIT de la dirección ni en Ax, ni pasa a las derivas. Si la clase está sin decidir (nadie la
  declara y la ecuación 13 no decide, o solo hay la lectura entre extremos), la comprobación es
  HAY QUE DECIDIR, con lo que pasa en cada caso, y el resultado queda INCOMPLETO.
- **Ecuación 13.** De cada línea de nudos se toma la mediana, para que un nudo que se mueve
  solo (una correa, un alero) no pase por deflexión del diafragma; el nudo que más se aparta se
  da aparte y se avisa. Si el diafragma vuela más allá de la última línea de muros en más de un
  10 % de la distancia entre las líneas de muro extremas, la lectura entre extremos no vale.
- **Dos losas en un nivel.** Con los paños, los grupos de paños sin nudos en común son losas
  separadas y el CIT se da en cada una («N2, losa 1 de 2»), con el factor de torsión del nivel.
- **Sin quitar nudos.** Un nudo de borde, o un tramo, sin desplazamiento en alguno de los casos
  es una falta que nombra el nudo, el caso y la tabla; no sale de la cuenta.
- **Unidad de los desplazamientos.** Si vienen de archivos, la unidad declarada se contrasta con
  «Story Max Over Avg Displacements» del libro, piso a piso, o, si no está, con «Story Drifts»
  (la mayor deriva de las columnas de cada piso): si no cuadra es un error; si el libro no trae
  ninguna de las dos con esos casos, falta.
- **Cerca de un límite** (a menos del 2 % de 1.20 o de 1.40) la salida da cuatro cifras y avisa
  de que el resultado cambia de lado con una diferencia muy pequeña.
- **Derivas de diseño**, δ = Cd·δe/Ie (ecuación 32), por columna y entre nudos con piso. Un tramo
  que atraviesa un nivel sin losa sigue hasta la losa siguiente o la cima. Si dentro del tramo
  cambia la sección sin que haya piso (acaba la columna de hormigón y sigue un poste), se dan los
  dos finales y manda el mayor. El tramo que arranca en la base se mide desde el terreno.
- δe se combina **modo a modo** (CQC o SRSS, como corrió el caso) con «Response Spectrum Modal
  Info» y los desplazamientos modales de «Joint Displacements». La unidad de las formas modales
  se mide: el cortante en la base combinado de las reacciones modales tiene que ser el del caso,
  salvo una potencia de diez. Las amplitudes se llevan al espectro de diseño del cálculo. La
  salida dice cuánto difiere el CQC propio del caso espectral del libro.
- La torsión accidental entra una sola vez, por el mayor de dos caminos: la deriva del caso de
  torsión, por la proporción entre el cortante de piso del caso espectral y el del estático
  (2.10.8.2.1.9), con la de desplazamientos del nudo de arriba al lado
  (`con_ax_por_desplazamientos`); o, si el caso espectral de ETABS lleva su propia excentricidad,
  lo que sus desplazamientos pasan del CQC sin torsión, llevado al 5 %. Con H-1, esa parte se
  multiplica por Ax.
- Cada tramo dice qué camino de la torsión rige (`camino_de_la_torsion`) y da al lado la deriva
  solo por fuerzas (`con_ax_por_fuerzas`) y solo por desplazamientos.
- Sin H-1 se da también la deriva entre centros de masa (2.10.8.1.18), `entre_centros_de_masa`,
  con el centro de cada losa tomado como la media de sus nudos. No sustituye a la de las
  columnas, que es la que se compara con el límite.
- Los modos son los del caso modal declarado: si un caso espectral corrió con otro, falta.
- Una riostra que sube al menos el doble de lo que se corre en planta es una columna inclinada:
  su deriva se mide como la de una columna, con su altura vertical. Una pieza cuyo pie queda por
  debajo de la losa más baja y no es de la base del modelo se mide desde ese pie.
- Con S1 ≥ 0.6 g, δe lleva el factor de escala de las derivas de 2.10.8.2.1.7.
- Con H-1 se miden también los nudos de los bordes extremos de cada losa que no tienen columna
  (2.10.8.1.19), contra el nudo de la losa de abajo que está en su vertical o, si no lo hay,
  contra el movimiento interpolado entre los dos nudos de esa losa que lo flanquean en el borde.
- Sin H-1, 2.10.8.1.18 permite medir entre centros de masa; aquí se mide siempre en todas las
  columnas, que incluyen los bordes (2.10.8.1.19), y se dice.

Tablas de ETABS que usa. Con el modelo analizado, en *Display > Show Tables*, con todos los casos
y todos los modos:

| Para | Tablas |
|---|---|
| Cortante, reparto, escala y combinaciones | Story Definitions, Base Reactions (con los modos del caso modal), Mass Summary by Story, Modal Participating Mass Ratios, Load Case Definitions - Summary, Mass Source Definition, Load Combination Definitions |
| Planta de cada nivel | Point Object Connectivity, Beam Object Connectivity, Area Assignments - Section Properties; mejor, Floor Object Connectivity |
| Giro | Joint Displacements de los casos estáticos y del de torsión; Story Forces; Story Max Over Avg Displacements, para contrastar la unidad |
| Diafragma | Brace Object Connectivity, Pier Section Properties, Area Assignments - Section Properties |
| Derivas | Column Object Connectivity, Frame Assignments - Section Properties, Load Case Definitions - Response Spectrum, Response Spectrum Modal Info, Joint Displacements del caso modal (todos los modos) y de los espectrales |
| Cota de una cubierta inclinada | Assembled Joint Masses |

La tabla que falta deja INCOMPLETO solo lo que depende de ella, y la salida dice cuál es.
«Joint Displacements» puede ir en el libro o en archivos `.csv` o `.csv.gz` con sus mismos
encabezados; de un caso modal tiene cientos de miles de filas y se lee fila a fila, guardando
solo los casos con papel. Todavía no escribe el capítulo de la memoria, y trabaja con un solo
libro.

#### Diafragma de las losas e irregularidades

`sismo.json` trae en `irregularidades` el diafragma de cada nivel con losa (`diafragmas`), las
de planta (`en_planta`, H-1 a H-5, Tabla 12) y las verticales (`verticales`, V-1 a V-6, Tabla
14), cada una en **hay**, **no hay** o **no se pudo comprobar**, con lo medido, el límite, el
nivel, las tablas de ETABS de las que sale y el numeral. Lo que no se pudo comprobar es una
falta, dice qué tabla lo daría y deja el resultado INCOMPLETO; `recuento` lo cuenta a la vista.
Lo que solo puede afirmar una persona se declara en `irregularidades`, por su clave, con `hay` y
`motivo`; la resistencia de cada piso, en `resistencia_de_piso`. `exigencias` da lo que el Código
pide por lo hallado, y cada irregularidad tiene su comprobación: CUMPLE si se permite en la
categoría de diseño sísmico y NO CUMPLE si está prohibida.

- H-2 con paños da tres salidas. Se mide en los ejes de la planta y con las aberturas cerradas
  rellenas. La medida **firme** es la mayor entre el mayor rectángulo vacío pegado a cada
  esquina de la caja y las proyecciones de cada esquina cóncava: si pasa del 20 % en las dos
  direcciones, HAY. La **envolvente** de cada entrante es su ancho y su fondo totales si toca
  una esquina de la caja y, si está en medio de un lado, su fondo y el mayor entre su ancho y
  el ala contigua más ancha: si no pasa en alguna dirección, NO HAY. Entre las dos queda
  **por decidir**, con las dos medidas y la posición, y entra en las faltas; se cierra
  declarando `irregularidades.H-2` con su motivo. Un vacío que cruza la planta de lado a lado
  separa dos losas y no cuenta como entrante.
  En un nivel con varias losas separadas, cada una se mide con su propia caja, sus ejes y
  sus dimensiones, y manda la peor; el detalle dice cuál es. Dos grupos de paños sin nudo
  común cuentan como una sola losa si uno se apoya en el lado del otro; una junta los separa.
  Una rendija de menos de 5 cm se rellena antes de medir, con aviso.
  Si dos losas quedan a menos de 5 cm una de otra (la distancia real entre ellas, la vea o no
  la retícula; también si solo se tocan sin unirse) y losa a losa no hay entrante,
  se mide también el nivel entero con la junta rellena: si así lo habría, queda por decidir,
  con las dos lecturas.
- Si «Area Assignments - Section Properties» no nombra ningún paño de un piso, no se sabe
  cuáles son losa: se avisa y H-3 queda en falta aunque se declare.
- H-2 y las aberturas de H-3 salen de los paños de «Floor Object Connectivity»; sin ellos, H-2
  se mide con los nudos con viga y las aberturas no se pueden medir.
- H-4, V-4, H-5 y V-3 salen de «Pier Section Properties»: dónde está cada muro en cada piso.
- V-1 y V-2, de la rigidez de cada piso entre losas, K = V / Δ, con el caso estático.
- Un nivel sin losa no es un piso: no entra en las verticales. La Tabla 14 no trae irregularidad
  de masa; se da la relación de pesos solo para información.
- El diafragma se mide en su cuerpo apoyado, la caja de sus apoyos verticales; un alero o un ala
  en voladizo va aparte y no decide la clase. Una clase declarada «flexible» se contrasta con la
  ecuación 13: si no la respalda es NO CUMPLE, y si no se puede medir, falta.
- Las combinaciones del libro con sismo tienen su comprobación, «Combinaciones sísmicas».
- Un CIT que sale de multiplicar el caso de torsión por un factor es una estimación: a menos
  del 5 % de 1.20, 1.40 o 1.60 no se clasifica en firme y queda como falta.

El escalado del cortante dinámico está entre las `comprobaciones`: CUMPLE si no hace falta o si
todas las combinaciones del libro con el caso llevan el factor, NO CUMPLE si alguna no lo lleva, y
HAY QUE APLICAR si el libro no trae combinaciones con que verlo.

Sin probar con un libro real: «Floor Object Connectivity», «Assembled Joint Masses» y «Joint
Displacements» dentro del `.xlsx`. Sus columnas se tomaron de los nombres de ETABS.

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
