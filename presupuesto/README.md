# Presupuesto: precios con rastro

Herramientas de línea de órdenes en Python 3 para presupuestos de construcción.
Usan la biblioteca estándar y `openpyxl`. No traen datos de ningún proyecto: todo
lo propio entra por un JSON de configuración o por argumentos.

| Archivo | Qué hace |
|---|---|
| `precios.py` | Busca precios en libros xlsx y dice de qué celda sale cada uno. Audita un presupuesto contra esas celdas. Solo lee. |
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

## Límites que conviene saber

- **Valores de las fórmulas.** `openpyxl` no calcula. Una celda cuyo precio sea
  una fórmula sin valor guardado (un libro que Excel no ha recalculado y
  guardado) no se indexa, y en la auditoría sale como celda vacía.
- Las tablas CSV se leen línea a línea: un campo con salto de línea dentro de
  comillas no se admite.

## Pruebas

Desde la raíz del repositorio:

```console
python -m unittest discover -s presupuesto/tests -v
```

con `PYTHONPATH=presupuesto` y `openpyxl` instalado. Las pruebas no tocan ningún
archivo fuera de su directorio temporal. Son pruebas offline con libros
inventados; el uso sobre libros reales de Excel se documenta en el registro del
proyecto que lo pruebe.
