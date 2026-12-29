# Lectura de láminas DXF

Órdenes `lamina …` de `cdcrd-local`. Leen una lámina DXF sin abrir AutoCAD,
Revit ni ningún programa de CAD, y sin modificar el archivo. Sirven para
sacar de un juego de planos lo que rotula y lo que mide, y para mirar una
zona antes de dar un dato por bueno.

Sustituyen a los guiones de `ezdxf` que se escriben a mano en cada trabajo:
volcar textos, medir cadenas de cotas, buscar elementos de un tamaño y
dibujar un recorte.

```powershell
.\mcp\local\cdcrd.ps1 lamina <orden> ...
```

Todas devuelven JSON. Las que listan filas admiten `--tabla`, que da un
resumen y una fila por línea: ocupa mucho menos y es lo que conviene cuando
quien lee es un asistente de IA. Los errores salen por `stderr` como
`{"ok": false, "error": ...}` con código 2.

## Órdenes

| Orden | Qué da |
|---|---|
| `textos LAMINA` | Textos de arriba abajo, con posición, altura, capa y bloque |
| `estructura LAMINA` | Capas con su recuento por tipo y su extensión; bloques insertados |
| `buscar CARPETA PATRON` | Qué láminas de una carpeta contienen un texto, y cuáles no |
| `cotas LAMINA` | Cotas rotuladas y lo que mide su geometría |
| `cadenas LAMINA` | Cadenas de cotas, su suma y la cota total que las cierra |
| `segmentos LAMINA` | Segmentos por largo y dirección, con histograma de largos |
| `rectangulos LAMINA` | Rectángulos por tamaño, duplicados y corridas |
| `recorte LAMINA SALIDA.png` | Una zona dibujada en PNG, para mirarla |

Opciones comunes: `--capa PATRON` (comodines `*` y `?`, sin distinguir
mayúsculas, repetible), `--ventana X0 Y0 X1 Y1` en unidades del dibujo y
`--sin-bloques`.

## Lámina de ejemplo

`ejemplos/lectura-laminas/generar_lamina.py` escribe una lámina con datos
inventados que tiene lo que suele traer un plano real. Es la misma que usan
las pruebas.

```powershell
python .\mcp\local\ejemplos\lectura-laminas\generar_lamina.py ejemplo.dxf
.\mcp\local\cdcrd.ps1 lamina cadenas ejemplo.dxf --origen dimension --tabla
```

```text
# dimensions=6  mismatches=1  unreadable_labels=0  count=1  warnings=  path=...\ejemplo.dxf
orientation  line  from  to   count  sum  coherent  closes_with  unreadable_labels  values
horizontal   -1    0.2   7.7  4      10   True      10           0                  0.4 | 4.6 | 0.4 | 4.6
```

Cuatro cotas en cadena suman 10.00 y cierran con la cota total de 10.00.
`mismatches=1` avisa de que en la lámina hay una cota cuyo rótulo no coincide
con su geometría; `lamina cotas` dice cuál.

## Qué comprueba cada una

**Textos.** Abre los bloques insertados hasta cuatro niveles y lee sus
atributos; un bloque en matriz se abre copia a copia. Lo dibujado en la capa
0 dentro de un bloque toma la capa del bloque, como en el programa de CAD, y
lo espejado sale en el lado en que se ve. `--espacios todos` incluye las
presentaciones.

**Buscar.** Devuelve la carpeta entera: láminas con resultado, sin
resultado, leídas a medias e ilegibles. Antes de decidir entre dos fuentes
conviene saber qué más hay en la carpeta, y una búsqueda que solo enseña los
aciertos no lo dice. Una lámina sin resultado pero con avisos va a
`incomplete`: no encontrar nada donde no se pudo leer todo no es lo mismo
que no haberlo.

**Cotas.** Una cota llega como entidad `DIMENSION` o, en láminas explotadas
o convertidas desde PDF, como un texto numérico suelto. Se leen las dos
(`--origen dimension|texto|todas`). En una entidad de cota se devuelven tres
números distintos:

- `geometry`: la distancia en unidades de dibujo;
- `measured`: lo que la cota imprime por sí sola (geometría por el factor de
  escala de su estilo);
- `value`: lo que la lámina rotula.

`mismatch` marca el rótulo escrito a mano que no coincide con `measured`;
admite «2.50 m» y «3,00». `unreadable_label` marca el que no es un número
(«VAR.», «2½»): ahí `value` es la medida, no lo rotulado. El factor de escala
se toma de la propia cota antes que de su estilo, y uno negativo solo vale en
las presentaciones.
Los textos sin decimales no se toman por cotas salvo con `--enteros`, para no
confundir marcas de eje o cantidades.

**Cadenas.** Agrupa las cotas que comparten línea y las parte donde el salto
dibujado no corresponde a lo rotulado, de modo que dos cadenas en la misma
línea no se sumen juntas. De cada cadena da:

- `sum`: la suma de lo rotulado;
- `closes_with`: las cotas de la misma dirección cuyo valor iguala la suma;
- `drawing_scale`: unidades de dibujo por unidad rotulada;
- `coherent`: si la separación dibujada sigue a los valores rotulados. Una
  cadena no coherente tiene un rótulo corrido o mezcla dos cadenas.

**Rectángulos.** Reconoce poligonales cerradas de cuatro vértices con sus
lados en ángulo recto, en cualquier giro; tres lados sin cerrar o cuatro
vértices cruzados no cuentan. Con `--lados EN_X EN_Y` busca además rectángulos armados
con líneas sueltas, alineados con los ejes. Contar por geometría tiene una
trampa: dos poligonales superpuestas dan dos elementos donde hay uno. Por
eso `duplicates` agrupa las que coinciden en sitio, tamaño y dirección, y
`unique` cuenta cada grupo una vez. Dos barras en cruz no son un duplicado. `rows_of_runs` ordena los únicos en filas y
corridas contiguas, con el paso entre elementos.

**Recorte.** Negro sobre blanco, o con `--color CAPA=COLOR` (repetible) esas
capas en su color y el resto en gris. Solo dibuja lo que toca la ventana y
nunca sobrescribe un archivo.

## Límites

- Una cota de texto suelto no se distingue por sí sola de cualquier otro
  número con decimales: use `--capa` con la capa de cotas o `--ventana`.
- Las cadenas se forman con cotas horizontales o verticales. Las cotas
  angulares, radiales y de ordenada no entran.
- En los rectángulos armados con líneas, cada lado debe ser un segmento
  propio. Un paño cuyo borde es parte de una línea más larga no se reconoce.
- El recorte es una ayuda para la vista hecha con ezdxf y Matplotlib. Tipos
  de letra, sombreados y referencias externas pueden diferir del programa
  de CAD.
- Un DWG hay que convertirlo antes a DXF.
- No están expuestas como herramientas MCP: el servidor limita sus entradas
  a archivos del repositorio y las láminas de un trabajo viven fuera.

## Pruebas

```powershell
.\mcp\local\instalar.ps1 -Pruebas
```

`tests/test_sheets.py`: 44 pruebas sobre la lámina de ejemplo, sin abrir
ningún programa.
