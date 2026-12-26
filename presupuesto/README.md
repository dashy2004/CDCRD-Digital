# Presupuesto: cantidades y precios con rastro

Herramientas de línea de órdenes en Python 3 para presupuestos de construcción.
Usan la biblioteca estándar y `openpyxl`. No traen datos de ningún proyecto: todo
lo propio entra por un JSON de configuración o por argumentos.

| Archivo | Qué hace |
|---|---|
| `precios.py` | Busca precios en libros xlsx y dice de qué celda sale cada uno. Audita un presupuesto contra esas celdas. Solo lee. |
| `cantidades.py` | Pasa las cantidades de tablas de planificación de Revit (CSV o TSV) a las partidas de un libro de Excel, en una copia. |
| `comun.py` | Texto normalizado, números escritos como texto y lectura del JSON. |
| `tests/` | Pruebas con `unittest`. Crean sus propios libros inventados en un directorio temporal. |
| `ejemplos/` | Configuraciones de ejemplo con datos inventados. |

## precios.py

Cada fuente de la configuración describe un libro: archivo, hoja, fecha del corte,
primera fila de datos y la letra de cada columna.

```json
{
  "fuentes": [
    {
      "nombre": "materiales (ejemplo)",
      "archivo": "precios/materiales_ejemplo.xlsx",
      "hoja": "Materiales",
      "fecha": "2001-02-03",
      "fila_inicial": 2,
      "columnas": {
        "codigo": "A",
        "descripcion": "B",
        "unidad": "C",
        "precio_sin_itbis": "D",
        "precio_con_itbis": "F"
      }
    }
  ]
}
```

- Obligatorias: `descripcion` y al menos una de `precio_sin_itbis` o
  `precio_con_itbis`. Opcionales: `codigo`, `unidad`, `itbis`.
- El ITBIS sale de dos columnas (sin y con, o sin e ITBIS) o de una columna más
  `tasa_itbis` (por ejemplo `0.18`). Si no hay con qué calcularlo, queda vacío;
  no se supone.
- Las rutas relativas parten de la carpeta del JSON.
- Una fila sin precio numérico no se indexa. Un precio escrito como texto
  (`"2,500.50"`) sí cuenta; `separador_decimal` indica si el decimal es `.`
  (por defecto) o `,`.
- La celda que se informa es la del precio sin ITBIS; si la fuente solo trae
  precio con ITBIS, la de esa columna.

Buscar: todas las palabras deben estar en la descripción o el código, sin
distinguir mayúsculas ni acentos. La unidad se compara entera (`m2`, `M2` y `m²`
son la misma).

```console
python presupuesto/precios.py buscar --config mi_config.json cemento gris
python presupuesto/precios.py buscar --config mi_config.json ceramica piso --unidad m2 --json
```

Cada resultado trae archivo, hoja, fila, celda, fecha, unidad, precio sin ITBIS,
ITBIS y precio con ITBIS.

Auditar: lee un CSV con las columnas `archivo,hoja,celda,precio` (coma o punto y
coma) y comprueba cada celda.

```console
python presupuesto/precios.py auditar auditoria.csv --base carpeta_de_los_libros --tolerancia 0.005
```

Devuelve 0 si todo coincide, 1 si alguna fila no coincide y 2 si la entrada no
sirve. Desde Python: `precios.verificar_celda(archivo, hoja, celda, esperado)`.

## cantidades.py

```json
{
  "tablas": {
    "columna_codigo": "Código de partida",
    "columna_unidad": "Unidad",
    "columna_cantidad": "Cantidad"
  },
  "libro": {
    "hoja": "Presupuesto",
    "fila_inicial": 3,
    "columna_codigo": "A",
    "columna_unidad": "C",
    "columna_cantidad": "D",
    "decimales": 2
  },
  "unidades": { "yd3": ["volumen", 0.764554857984] }
}
```

```console
python presupuesto/cantidades.py --config mi_config.json --libro presupuesto.xlsx --salida presupuesto_con_cantidades.xlsx --informe informe.json muros.txt pisos.csv
```

- **Tablas.** Acepta UTF-16 con tabuladores (lo que exporta Revit), UTF-8 y coma
  o punto y coma. La fila de encabezados es la primera que trae las columnas de
  código y cantidad; lo anterior se toma como título. Se saltan las filas vacías
  y las de total (`prefijos_total`).
- **Cantidad.** Admite la unidad al final: `12.50 m²`. La unidad de una fila es,
  en este orden: la que acompaña al número, la columna de unidad,
  `unidad_por_defecto`. Si no hay ninguna se asume la unidad de la partida y la
  fila sale en el informe como unidad asumida.
- **Unidades.** Convierte a la unidad de la partida: m2 y p2, m3 y p3, m o ml y
  pie, und. Se añaden otras en `unidades` como `"alias": ["familia", factor a la
  unidad base]`. Dos unidades desconocidas solo se aceptan si se escriben igual.
- **Escritura.** Suma por código y escribe en `--salida`. El libro de entrada no
  se abre para escribir y la salida no puede ser el mismo archivo. Si la salida
  ya existe hay que pasar `--sobrescribir`.
- **Fórmulas.** Una celda de cantidad con fórmula no se pisa: sale en el informe
  con la cantidad calculada. Lo mismo las celdas combinadas (la esquina superior
  izquierda de una combinación es la celda real y esa sí se escribe).
- **Sumas parciales.** Si un código tiene filas buenas y además filas no
  numéricas o de unidad incompatible, su suma estaría incompleta: no se escribe
  y sale en el informe como suma parcial no escrita.
- **Errores.** Un código repetido en el libro detiene todo y no se escribe nada.
  Los códigos se comparan como texto exacto, sin espacios en los extremos. La
  salida debe conservar la extensión del libro (`.xlsx` con `.xlsx`, `.xlsm` con
  `.xlsm`), y el `--informe` se niega a escribirse sobre el libro, la salida,
  las tablas o la configuración.
- **Informe.** Cantidades escritas (con el valor anterior), sumas parciales no
  escritas, fórmulas no pisadas, celdas combinadas, códigos de la tabla sin
  partida, partidas sin cantidad, unidades incompatibles, filas sin código,
  cantidades no numéricas y unidades asumidas.

## Límites que conviene saber

- **Valores de las fórmulas.** `openpyxl` no calcula. El libro que guarda
  `cantidades.py` conserva las fórmulas, pero pierde sus valores calculados
  hasta que Excel lo abra, recalcule y lo guarde. Hasta entonces, quien lea ese
  libro sin Excel (incluido `precios.py`) verá esas celdas vacías: una fila cuyo
  precio sea una fórmula sin valor guardado no se indexa y en la auditoría sale
  como celda vacía.
- `openpyxl` puede no conservar todo lo que no entiende de un libro (algunos
  gráficos, imágenes o controles). Por eso se escribe siempre en una copia;
  conviene revisarla en Excel.
- Las tablas se leen línea a línea: un campo con salto de línea dentro de
  comillas no se admite.
- Un código numérico en Excel (`101`) se compara como el texto `101`; `1.10`
  guardado como número se lee `1.1`. Es mejor que los códigos sean texto.
- **Números escritos como texto.** Un número con los miles mal agrupados para el
  separador declarado (`12,50` con decimal `.`, o `1.234,56` sin declarar la
  coma) no se acepta: en `cantidades.py` sale en el informe como cantidad no
  numérica y en `precios.py` la fila no se indexa. Así un `12,50` europeo nunca
  se convierte en 1250.
- Los JSON de `ejemplos/` muestran la forma de la configuración; apuntan a
  libros que no existen en el repositorio, así que no se pueden ejecutar tal
  cual. Las pruebas generan sus propios libros.

## Pruebas

Desde la raíz del repositorio:

```console
python -m unittest discover -s presupuesto/tests -v
```

con `PYTHONPATH=presupuesto` y `openpyxl` instalado. Las pruebas no tocan ningún
archivo fuera de su directorio temporal. Son pruebas offline con libros
inventados; el uso sobre libros reales de Excel se documenta en el registro del
proyecto que lo pruebe.
