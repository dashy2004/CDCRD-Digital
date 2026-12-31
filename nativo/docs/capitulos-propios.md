# Capítulos propios de la memoria — contrato v1

Un capítulo propio es un archivo JSON con texto, ecuaciones, figuras, tablas y ejemplos
desarrollados. Sus números salen de archivos de datos aparte. Al cambiar los datos, el documento
se rehace con un comando:

```powershell
cdcrd memoria memoria.json memoria.docx          # solo capítulos propios
cdcrd memoria fuentes.json memoria.docx --memoria memoria.json
cdcrd memoria edificio.cdcrd memoria.docx
```

Plantilla completa, con datos inventados: [`ejemplos/capitulos/`](../ejemplos/capitulos/).

## 1. Qué se declara en `memoria.json`

```json
{
  "capitulos": ["capitulos/muros.json", "capitulos/vigas.json"],
  "datos_capitulos": {
    "m": "datos/muro.json",
    "mt": {"ruta": "datos/muros.csv", "decimal": ",", "miles": "."}
  },
  "formato_datos": {"decimal": ",", "miles": "."},
  "formato_numeros": {"decimal": ".", "miles": ","},
  "simbolos": ["V_u", "S_DS"],
  "indices": {"figuras": true, "tablas": true}
}
```

| Clave | Qué es |
|---|---|
| `capitulos` | Archivos de los capítulos, en el orden en que se escriben. |
| `datos_capitulos` | Archivos de datos. El nombre (`m`) es el que se cita en `{{m.…}}`; no lleva puntos, llaves, `\|` ni `#`. |
| `formato_datos` | Cómo vienen los números en **todos** los CSV. Un archivo puede declarar el suyo con `{"ruta", "decimal", "miles"}`. |
| `formato_numeros` | Cómo se escriben los números en el documento. Por defecto `1,234.5`, como el resto de la memoria. `miles` admite `","`, `"."`, `" "` y `""`. |
| `simbolos` | Símbolos cuyo subíndice sale como tal en el texto corriente (apartado 4). |
| `omitir_descripcion` | `true` no escribe el capítulo «Descripción del proyecto» del programa, porque lo trae un capítulo propio. Solo vale con capítulos propios. |
| `indices` | Añade tras el contenido un índice de figuras, uno de tablas o los dos. |

Las rutas son relativas a `memoria.json`, o al `.cdcrd` si el proyecto se guardó desde la
ventana. Las figuras se buscan primero junto al archivo del capítulo y luego ahí mismo.

Un archivo se busca solo en el proyecto, nunca en la carpeta desde la que se ejecuta el
programa: allí podría haber otro con el mismo nombre, de otro proyecto. Para usar uno de fuera
se escribe su ruta completa o con `..` desde el proyecto. Si no está en el proyecto y sí en esa
otra carpeta, el error lo dice.

Los textos de `memoria.json` que se imprimen (portada, control, proyecto, materiales, normas,
observaciones…) pasan por el mismo lector cuando la memoria tiene capítulos propios o datos:
admiten `{{…}}`, `[[citas]]` y `$…$`. Salen como texto corrido, sin negritas ni subíndices. Las
rutas de archivos no se tocan.

## 2. El archivo de un capítulo

```json
{
  "titulo": "Cortante en los muros",
  "numero": 8,
  "lugar": "despues_de_edificio",
  "estado": "provisional",
  "contenido": [ … ]
}
```

- `titulo`: obligatorio.
- `numero`: opcional. Sin él, el capítulo toma el número siguiente al anterior. Con él, debe ser
  mayor que el del capítulo anterior; si no, la memoria no se genera y el error dice qué
  capítulo ocupa ya ese número. El 1 es de «Descripción del proyecto», salvo con
  `"omitir_descripcion": true`.
- Si el programa no escribe ningún capítulo entre los propios (sin cargas, losas, edificios,
  fundaciones ni verificaciones), `lugar` no separa nada: los capítulos van por su `numero`, y
  el que no lo tiene sigue al que tenía delante.
- `lugar`: dónde va entre los capítulos que escribe el programa. Por defecto,
  `despues_de_edificio`.

  | Valor | Sitio |
  |---|---|
  | `despues_de_proyecto` | Tras «Descripción del proyecto». |
  | `antes_de_edificio` | Tras cargas y losas, antes del primer edificio de ETABS. |
  | `despues_de_edificio` | Tras el último edificio. |
  | `al_final` | Tras fundaciones y verificaciones, antes de las observaciones. |

- `estado`: `provisional` pone un rótulo bajo el título y una observación. `definitivo`, o nada,
  no pone nada.
- `contenido`: los bloques, en orden.

## 3. Bloques

Uno por objeto. Un texto suelto en la lista vale como párrafo.

```json
{"seccion": "Regla del Código"}
{"subseccion": "Ejemplo"}
{"parrafo": "Texto con **negrita**, *cursiva*, $V_u$ y {{m.Vu_kN|1}} kN. Ver [[ec-vn]]."}
{"lista": ["uno", "dos"]}
{"nota": "Letra pequeña."}
{"aviso": "Recuadro para lo que no debe pasar inadvertido."}
{"ecuacion": "\\phi V_n \\geq V_u", "numero": true, "clave": "ec-vn"}
{"figura": {"ruta": "img/muro.png", "titulo": "Muro", "ancho_cm": 12, "fuente": "Propia", "clave": "muro"}}
{"tabla": { … }}
{"ejemplo": { … }}
```

- `seccion` y `subseccion` se numeran solas (`3.1`, `3.1.1`) y entran en el índice hasta el
  segundo nivel. Una subsección necesita una sección antes.
- `ecuacion`: con `"numero": true` lleva su número a la derecha, `(3.1)`. Con `clave` se numera
  siempre.
- `figura`: `ruta` y `titulo` son obligatorios. `ancho_cm`, por defecto 14 y como máximo 17.2.
  `fuente` sale bajo el rótulo y es texto como cualquier otro: puede citar otra figura o llevar
  un dato. Si la imagen falta o no es PNG ni JPEG, queda un espacio reservado y una
  observación; no detiene la memoria. Tampoco la detiene una imagen con menos de 200 puntos
  por pulgada al tamaño con que se imprime: queda una observación con lo que mide y los
  píxeles que harían falta. Ese mínimo se cambia en `memoria.json` con `"ppp_minimo": 300`; un
  valor que no sea un número mayor que cero es un error. La imagen va con su rótulo, y el rótulo con su fuente.
- En `figura`, `tabla` y `ejemplo` la `clave` va dentro del objeto o a su lado.
- Una clave desconocida en cualquier objeto es un error: suele ser una errata.

## 4. Texto

Todo texto que se ve pasa por el mismo lector: párrafos, listas, notas, avisos, títulos de
capítulo, de sección, de figura, de tabla y de ejemplo, la fuente de una figura, la cláusula,
los datos y los pasos de un ejemplo, los nombres de las comprobaciones, las notas, los
encabezados y las celdas escritas de las tablas. Donde solo cabe texto corrido (títulos de
capítulo y de sección, entradas de los índices) los datos y las citas salen completos, una
fórmula sale en una línea y la negrita, la cursiva y los subíndices se pierden.

Como comprobación final, si en el documento queda un `{{` o un `[[` sin interpretar, la memoria
no se genera y el error dice en qué capítulo y en qué párrafo está. Pasa, por ejemplo, cuando
un dato trae esas marcas dentro de su texto.

| Se escribe | Sale |
|---|---|
| `**texto**` | negrita |
| `*texto*` | cursiva |
| `$V_u \leq \phi V_n$` | una fórmula dentro del renglón (apartado 6) |
| `{{m.Vu_kN\|1}}` | el dato, con un decimal (apartado 5) |
| `[[clave]]` | la cita de una ecuación, figura, tabla o ejemplo |
| `\*`, `\$`, `\[` | el signo, sin su efecto |

Un asterisco de multiplicar o un signo de dólar sueltos quedan como texto. Lo que viene de los
datos nunca se toma por formato.

**Citas.** `[[clave]]` se cambia por el nombre con su artículo y su número: «la ecuación (3.2)»,
«la Figura 3.1», «la Tabla 3.1», «el Ejemplo 3.4». Al comienzo de una frase lleva mayúscula, y
«de [[ej:x]]» sale «del Ejemplo 3.4». Una cita sola en una celda no lleva artículo. Los prefijos
`ec:`, `fig:`, `tab:` y `ej:` son opcionales; si se ponen, la clave debe ser de esa clase. Se
puede citar hacia delante y de un capítulo a otro. Una clave repetida o una cita sin destino son
errores. Cada clase tiene sus claves: una figura y un ejemplo pueden llamarse igual, y entonces
se citan con su prefijo. Sin prefijo, la cita es de una ecuación si hay una con esa clave; si no,
de lo único que se llame así, y si hay dos es un error que pide el prefijo.

**Símbolos.** Con `"simbolos": ["S_DS", "V_u"]` en `memoria.json`, «SDS» y «Vu» escritos en el
texto, en un encabezado o en una celda salen con su subíndice. Solo los declarados, enteros y
sin otra letra pegada; las letras griegas no cuentan como pegadas («φVn»). Para una expresión,
use `$…$`.

## 5. Datos

`{{nombre.ruta|decimales}}`.

- `nombre` es el de `datos_capitulos`. La ruta baja por claves separadas con puntos:
  `{{m.muros.M3.Vu}}`. Una clave con puntos también vale.
- En una lista de filas, `#2` es la segunda y cualquier otro tramo es el valor de la primera
  columna: en un CSV que empieza con `viga;Mu`, `{{v.V-2.Mu}}`.
- `|n` escribe el número con `n` decimales y separador de miles. Los decimales son de cada dato,
  no del documento. Sin `|n`, sale como está en el archivo.
- Dentro de una fórmula, `\sqrt{{{m.fc}}}` funciona: las dos últimas llaves son las del dato.
  Si una fórmula necesita dos llaves seguidas que no son un dato, sepárelas: `{ {`.

Es un error, con el archivo, el capítulo y el bloque: un dato que no existe o está vacío, pedir
decimales de un texto, apuntar a un grupo en vez de a un valor y una marca sin cerrar. Nunca se
imprime la marca ni un cero en lugar de lo que falta.

**JSON.** Los números son números de JSON; un `"12.5"` entre comillas es un texto.

**CSV.** Primera línea, los nombres de las columnas. Separador `;` o `,`, el que tenga esa
línea. Comillas dobles para un campo con el separador. UTF-8 o Windows-1252.

- El decimal, coma o punto, se deduce del archivo.
- `1,250` solo no se sabe si es 1250 o 1.25. Se resuelve si otra celda del archivo no deja duda
  (`12,5`, `0,125`); si no, es un error.
- Un número con separador de miles (`1,234.5`), o un archivo que mezcla coma y punto, es un
  error hasta que se declare su formato en `datos_capitulos` o en `formato_datos`.

## 6. Fórmulas

Subconjunto de LaTeX que sale como ecuación nativa de Word, editable.

| Clase | Órdenes |
|---|---|
| Fracciones y raíces | `\frac{a}{b}`, `\sqrt{x}`, `\sqrt[3]{x}` |
| Índices | `x_a`, `x^b`, `x_a^b`, `f'_c`, `A_{cv}` |
| Paréntesis que crecen | `\left( … \right)`, con `( ) [ ] \{ \} \| .`; los `( )` y `[ ]` corrientes también crecen |
| Griegas | `\alpha` … `\omega`, `\Delta`, `\Omega`, `\varepsilon`, `\varphi`; `\phi` es ϕ |
| Relaciones y operadores | `\le \leq \ge \geq \ne \neq \approx \pm \mp \cdot \times \div \to \infty` |
| Sumas | `\sum_{i=1}^{n}`, `\prod`, `\int` |
| Funciones | `\min \max \sin \cos \tan \log \ln \exp`, con subíndice debajo: `\max_{i}` |
| Texto y unidades | `\text{kN·m}`, `\mathrm{…}` |
| Otros | `\bar{y}`, `\ell`, `\partial`, `\ldots`, `\degree` |
| Espacios | `\,` `\:` `\;` `\ ` `\quad` `\qquad` `\!` |

Los caracteres escritos directamente (`≤`, `φ`, `·`, `²`) también valen. No hay matrices ni
alineaciones: una ecuación por bloque. Una orden desconocida, una llave sin cerrar o un `\left`
sin `\right` son errores que citan la fórmula y la posición.

## 7. Tablas

Escrita en el capítulo:

```json
{"tabla": {
  "titulo": "Cortante de los muros", "clave": "muros",
  "encabezados": ["Muro", "$V_u$ (kN)", "Uso"],
  "filas": [["M-1", 1180.5, 0.807], ["M-2", "{{m.M2.Vu}}", "—"]],
  "decimales": [null, 1, 3], "anchos": [3, 2, 2], "alineacion": ["l", "c", "c"],
  "resaltar": {"columna": "Uso", "mayor_que": 1.0},
  "nota": "…", "anexo": "auto", "letra": 8
}}
```

Sacada de un archivo, una fila por elemento:

```json
{"tabla": {
  "titulo": "Flexión de las vigas", "datos": "vt",
  "columnas": [
    ["viga", "Viga"],
    ["Mu_kNm", "Mu (kN·m)", 1],
    {"campo": "nota", "titulo": "Acero", "vacio": "—", "ancho": 2, "alineacion": "l"},
    {"titulo": "Estado", "comprobacion": {"valor": "Mu_kNm", "operador": "<=", "limite": "phiMn_kNm"}}
  ]
}}
```

- `datos`: una fuente, o una ruta dentro de ella (`"r.muros"`). Debe ser una lista de filas (un
  CSV lo es) o un grupo con un grupo por fila. Sin `columnas`, salen todas.
- Una columna es `"campo"`, `["campo", "Título", decimales]` o un objeto. El campo `"#"` es el
  nombre de la fila: su clave o su posición.
- `decimales`: por columna; `null` deja el número como viene. En una tabla escrita, una celda
  con una sola marca toma los decimales de su columna si no trae los suyos.
- En una columna con decimales, un dato `null`, vacío o que sea una raya («—») sale «—». Otro
  texto ahí es un error.
- En una columna sin decimales, un dato vacío es un error, salvo que la columna diga qué poner
  con `vacio`. Un campo que la fila no tiene es siempre un error: suele ser una errata.
- `comprobacion`: el programa escribe CUMPLE o NO CUMPLE en cada fila. `valor` y `limite` son
  cada uno un campo de la fila o un número fijo (`"limite": 1.4`). Si a una fila le falta uno
  de los dos datos, sale «sin comprobar», nunca CUMPLE. Las filas que no cumplen y las que
  quedan sin comprobar se resaltan y se cuentan en las observaciones.
- `resaltar`: una regla o una lista. `columna` es el título, el campo o el número **contado
  desde 0**. Condiciones: `mayor_que`, `mayor_o_igual`, `menor_que`, `menor_o_igual`, `igual_a`.
  Una condición numérica necesita números: una celda escrita entre comillas (`"1.07"`) es un
  error, porque no se compararía y la fila quedaría sin resaltar. Una raya (`"—"`) o una celda
  vacía dicen «no hay» y se saltan.
- `anchos`: relativos; la tabla ocupa siempre el ancho útil. `alineacion`: `l`, `c` o `r`. Por
  defecto la primera columna va a la izquierda y las demás, centradas.
- `letra`: tamaño en puntos, de 6 a 11. Por defecto, 8.5.
- El encabezado se repite en cada página y ninguna fila se parte. Una tabla de hasta 6 filas va
  entera en una página. Una más larga puede seguir en la página siguiente: van juntos el
  rótulo, el encabezado y las dos primeras filas, y también las dos últimas.
- En una tabla escrita a mano, una celda que diga «cumple» no detiene la memoria, pero queda
  como observación: eso no lo comprobó el programa. Para que lo compruebe, use `comprobacion`.
- `anexo`: `"auto"` (por defecto), `true` o `false`. Con `auto` pasa al anexo la tabla de más de
  120 filas. Es una estimación por filas: unas 40 por página carta con la letra por defecto y
  sin celdas de dos renglones, y tres páginas de margen. Una tabla con letra menor o celdas
  largas puede ocupar otra cosa; fuerce entonces `true` o `false`. En el capítulo queda una frase
  que remite al anexo, y la tabla conserva el número con que se la cita.

## 8. Ejemplos

```json
{"ejemplo": {
  "titulo": "cortante del muro M-1", "clausula": "5.11.12.6.3", "clave": "muro",
  "datos": [["Cortante último, $V_u$", "{{m.Vu_kN|1}}", "kN"]],
  "pasos": [{
    "texto": "Resistencia nominal con [[ec-vn]].",
    "formula": "V_n = (\\alpha_c \\lambda \\sqrt{f'_c} + \\rho_t f_{yt}) A_{cv}",
    "sustitucion": "V_n = ({{m.alfa_c|2}} \\times \\sqrt{ {{m.fc_MPa|0}} } + {{m.rho_t|4}} \\times {{m.fyt_MPa|0}}) \\times {{m.Acv_mm2|0}} / 1,000",
    "resultado": "{{m.Vn_kN|1}}", "unidad": "kN"
  }],
  "comprobacion": {"nombre": "$V_u \\leq \\phi V_n$", "valor": "{{m.Vu_kN|1}}", "operador": "<=",
                   "limite": "{{m.phiVn_kN|1}}", "unidad": "kN", "decimales": 1},
  "comparar_con": {"nombre": "Uso contra el del programa", "calculado": "{{m.uso}}",
                   "valor": "{{m.uso_del_programa}}", "tolerancia": 0.01}
}}
```

Sale como una tarjeta: cabecera con «Ejemplo 3.1», el título y la cláusula; los datos en dos
columnas; los pasos numerados; y al final la comprobación y el cotejo, cada uno con su veredicto.

- `datos`: `[nombre, valor, unidad]`. La unidad es texto libre y puede faltar.
- `pasos`: `texto`, `formula`, `sustitucion` y `resultado` son opcionales; alguno debe haber.
  La fórmula va en un renglón y la sustitución debajo. El resultado, con su `unidad`, se añade
  tras un «=» al final del último renglón; si no hay fórmula ni sustitución, sale solo.
- `comprobacion`: `valor`, `operador` (`<=`, `<`, `>=`, `>`) y `limite` son obligatorios;
  `nombre`, `unidad` y `decimales`, opcionales. Valor y límite son un número o una sola marca.
  **CUMPLE o NO CUMPLE lo decide el programa** con los números completos, no con los
  redondeados. Se escriben con los decimales de su marca; si no los trae, con `decimales`; y si
  tampoco, con tres por debajo de 10 y con uno desde ahí.
- `comparar_con`: coteja una cuenta del ejemplo con un valor guardado.

  | Campo | | |
  |---|---|---|
  | `valor` | obligatorio | El valor guardado: un número o una marca. |
  | `calculado` | opcional | Lo que se coteja. Sin él, el valor de la comprobación entre su límite; entonces hace falta `comprobacion`. |
  | `tolerancia` | opcional | Diferencia relativa al valor guardado que se admite. `0.01` es el 1 %, y es el valor por defecto. |
  | `nombre` | opcional | Cómo se llama lo cotejado. Por defecto, «Uso». |

  Que no coincida no detiene la memoria: sale NO COINCIDE en el ejemplo y pasa a las
  observaciones, igual que un NO CUMPLE.
- Un ejemplo no puede decir «cumple» en ninguno de sus textos: título, cláusula, datos con su
  valor y su unidad, pasos con su resultado y su unidad, y nombres. Es un error. El veredicto
  solo lo escribe el programa, y solo si hay `comprobacion`.
- La franja del ejemplo, sus datos y su primer paso no se separan entre páginas.

## 9. Entrega académica

```json
{
  "tipo_entrega": "academica",
  "academica": {
    "institucion": "Universidad …", "facultad": "Escuela …", "asignatura": "Hormigón Armado II",
    "integrantes": [["Ana Pérez", "2021-0001"], "Luis Gómez"],
    "profesor": "Ing. María Santos",
    "pie": "Hormigón Armado II · Grupo 1",
    "hoja_de_control": false
  }
}
```

- La portada conserva título, subtítulo, documento, alcance, imagen (`portada.imagen`), logo
  (`portada.logo`) y fecha. En lugar del responsable y su credencial lleva «Preparado por» con
  los integrantes y su matrícula, el profesor y la línea de institución, facultad y asignatura.
- La portada cabe en una página. Si el título, el subtítulo o la lista de integrantes son
  largos, se estrechan los espacios y se reduce la imagen, hasta 3 cm de alto. El alto se
  estima por la cantidad de letras, no se mide.
- `profesor` sale como «Profesor: …», salvo que ya traiga su cargo («Asesor: …»).
- No hay firmas. Tampoco hoja de control, salvo con `"hoja_de_control": true`.
- El pie de página es `pie` o, si falta, la asignatura y la institución.
- La revisión (`control.revision`) sigue en el encabezado y la marca de agua
  (`control.marca_de_agua`), en todas las páginas. El índice no cambia.
- `portada.titulo_corto`, en cualquier entrega, es el título que va en el encabezado.

Sin `tipo_entrega`, o con `"profesional"`, la memoria es la de siempre.

## 10. Numeración, índices y observaciones

- Capítulos, secciones, ecuaciones, figuras, tablas y ejemplos se numeran por capítulo, también
  entre capítulos del programa. Las tablas del anexo se numeran `A.1`, `A.2`… El anexo de
  tablas es el A, o el B si hay anexo de figuras.
- El índice lleva capítulos y secciones. Las páginas las pone Word al abrir el documento o al
  convertirlo con `calculo/memoria-diseno/word_pdf.ps1`.
- La tabla «Origen de cada parte de la memoria» lista cada capítulo propio y cada archivo de
  datos.
- Pasan a «Observaciones para revisión»: los capítulos provisionales, las comprobaciones que
  dan NO CUMPLE, los cotejos que no coinciden, las tablas con filas que no cumplen, las
  imágenes que faltan o tienen poca resolución, y los párrafos, notas, listas y celdas escritas
  a mano que dicen que algo cumple.

## 11. Errores

Todo lo que está mal en el contenido se dice junto y numerado, y la memoria no se escribe:

```text
Error: los capítulos propios tienen 2 errores; la memoria no se generó:
  1. muros.json, capítulo «Cortante en los muros», bloque 4 (parrafo): {{m.M9.Vu}}: en muro.json, no existe «M9»; hay: M1, M3
  2. muros.json, capítulo «Cortante en los muros», bloque 9 (ejemplo «muro M-1»): la fórmula «\frac{a}{» no se entiende: esta llave no se cierra (posición 9)
```

## 12. Lo que no hace

- No calcula: los números de los pasos vienen de los datos. El programa solo compara
  (`comprobacion`, `comparar_con`, columnas de comprobación). Que la sustitución y el resultado
  correspondan lo garantiza quien genera los datos.
- No comprueba lo que afirme un párrafo corriente ni una tabla escrita a mano: si dicen que
  algo cumple, queda una observación. Solo los ejemplos lo tienen vedado.
- Las citas son texto, no campos de Word: al mover un bloque se rehace el documento.
- No hay todavía pantalla para esto en la ventana. Un `.cdcrd` conserva los capítulos y los
  genera; para editarlos se usa el JSON.

## 13. Cambios desde el borrador

El borrador se llamaba «contrato v1 (borrador)». Lo escrito con él sigue valiendo, con estas
precisiones:

| Tema | Borrador | Ahora |
|---|---|---|
| `resaltar.columna` | Un número, sin decir desde dónde se cuenta. | Se cuenta desde 0, como lo usó el primer proyecto. Se recomienda el título o el campo. |
| `comparar_con` | `valor` y `tolerancia`. | Además `calculado` y `nombre`, opcionales. La tolerancia es relativa al valor guardado. |
| `anexo: "auto"` | «más de tres páginas». | Más de 120 filas: es una estimación, y se dice. |
| Citas | `[[ec-vn]]`, `[[fig:clave]]`, `[[tab:clave]]`. | Además `[[ej:clave]]` y `ec:`. Salen con artículo: «la ecuación (3.2)». |
| `clave` | Solo en `ecuacion`. | También en `figura`, `tabla` y `ejemplo`, dentro o al lado. Cada clase tiene sus claves, como las usó el primer proyecto. |
| Datos de un ejemplo | `["Vu", valor, unidad]`. | El nombre es texto con formato; para un símbolo, `$V_u$` o `simbolos`. |
| Resultado de un paso | No decía dónde iba. | Al final del último renglón, tras «=». |
| Capítulo | `titulo`, `lugar`, `estado`, `contenido`. | Además `numero`, y dos lugares más: `despues_de_proyecto` y `al_final`. |
| Números entre comillas | No se decía. | Valen en `valor`, `limite` y `calculado` de un capítulo (`"0.90"`). En los archivos de datos, no. |
| Dato vacío en una tabla | Detenía la emisión. | En una columna con decimales sale «—»; en una comprobación, la fila queda «sin comprobar». |
| Orden de los capítulos | Por `lugar`. | Sin capítulos del programa entre ellos, por `numero`. |
| Dónde se buscan los archivos | Primero en la carpeta de trabajo. | Solo en el proyecto. De fuera, con ruta completa o `..`. |
| «Cumple» en un ejemplo | Vedado en título, datos, pasos y nombres. | También en cláusula, valores, resultados y unidades. |
| Número entre comillas en una celda con `resaltar` numérico | Se saltaba sin aviso. | Es un error, salvo raya o vacío. |
| Tablas de 7 a 14 filas | Enteras en una página. | Pueden seguir en la página siguiente. |

Añadido sin cambiar nada de lo anterior: `$…$` en el texto, `simbolos`, `formato_numeros`,
`formato_datos`, `indices`, columnas con `comprobacion`, `vacio`, `letra`, marcas en
`memoria.json`, `tipo_entrega` con `academica`, `portada.titulo_corto`, `omitir_descripcion`,
números fijos en la `comprobacion` de una columna y la comprobación final de marcas sin
interpretar.

No hubo que cambiar ningún nombre del borrador.
