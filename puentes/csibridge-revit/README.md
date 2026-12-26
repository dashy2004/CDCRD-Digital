# Puente de vigas I: datos → Revit

Genera en Revit, desde un JSON, un puente de vigas I de luces rectas con elementos nativos editables y sus vistas
acotadas y láminas. No importa nada de CSiBridge: parte de los mismos datos con los que se armó el modelo de cálculo.

## Qué crea

| Elemento | Cómo |
|---|---|
| Niveles y ejes (vigas `V#`, apoyos `E1`, `E2`, `P#`) | nativos |
| Vigas I | familia de Revit `M_Precast-I Shaped Beam` (estructura, editable) |
| Losa y barandas | suelo y muros nativos |
| Apoyos | familia propia, categoría de apoyos de puente |
| Estribos y pilas | muros, suelos de cimentación, columnas y vigas nativas |
| Cables | `DirectShape` barrido sobre la parábola (**no editable**: se regenera desde los datos) |
| Vistas | planta de vigas, elevación, sección en centro y en apoyo, media viga, detalle de la viga, isométrica |
| Láminas | tres láminas A1 con cotas |

Las medidas de estribos, pilas y barandas no salen del modelo de cálculo: son supuestos del archivo de datos.
El armado (acero pasivo) no se modela.

## Uso

Se ejecuta dentro de Revit (pyRevit, IronPython 2.7 o 3) con las variables `DATOS`, `CODIGO` y `ETAPAS`.
Las etapas se pueden correr de una en una para que cada llamada dure poco.

```python
import io  # en IronPython 2.7 el open propio no acepta encoding
p = r"<repo>\puentes\csibridge-revit\puente_revit.py"
exec(compile(io.open(p, encoding="utf-8").read(), p, "exec"), dict(
    globals(), DATOS=r"<datos>.json", CODIGO=r"<repo>\puentes\csibridge-revit",
    ETAPAS=["nuevo", "base", "vigas", "tablero"]))
```

Etapas: `nuevo`, `base`, `vigas`, `tablero`, `apoyos`, `estribos`, `pilotes`, `pilas`, `cables`, `vistas`, `cotas`,
`tablas`, `laminas`, `exportar`, `comprobar`, `entregar`.

`comprobar` mide los sólidos del modelo y los contrasta con las cantidades que dan los datos (`*-resumen.json`; no cubre
pilas ni cables). `entregar` saca IFC4 con cantidades base y dos imágenes 3D.

Las etapas `vistas`, `tablas` y `laminas` se pueden repetir sobre el mismo proyecto (`cotas` va después de `vistas`,
que borra las vistas con sus cotas). La escala de planta y elevación sale del largo del puente; con más de una luz
se añade la sección en la pila.

La etapa `nuevo` crea un proyecto desde la plantilla métrica estructural y lo guarda en `salida`. No cierra ni
reemplaza documentos abiertos: si ya hay uno en esa ruta, se detiene.

## Datos

Ver [ejemplo.json](ejemplo.json) (valores inventados). Unidades en metros. Origen en la cara superior de la losa,
al inicio del puente, sobre el eje del tablero. La viga 1 es la de +Y (a la izquierda
mirando hacia estaciones crecientes), como en el contrato `puente.json`.

Opcionales: `vuelo_tablero_m` (losa y barandas pasan los ejes de apoyo), `apoyo.retiro_m` (del extremo de la viga al
centro del apoyo) y, en `estribo`, `atras_m` (del eje de apoyos a la cara trasera), `zapata_talon_m` +
`zapata_punta_m` + `zapata_ancho_m`, `aleta` (`largo_m`, `espesor_m`) y `pilotes` (dos filas: `diametro_m`, `largo_m`,
`por_fila`, `separacion_m`, `borde_m`). Las vigas que pasan del eje de apoyos se piden con `holgura_extremo_m`
negativa. Las cotas y láminas no acotan aletas ni pilotes.

## Entrada desde `puente.json`

`puente_contrato.desde_contrato(foto, complementos)` convierte una foto del contrato `puente 1.0`
(`puentes/contrato-puente`, todavía en borrador y en otra rama) en los datos del generador y devuelve
`(datos, avisos)`. `complementos` trae lo que el modelo de análisis no tiene: `salida`, `apoyo`, `estribo`,
`baranda`, `area_cordon_m2` y, si hay, `pila` y `holgura_extremo_m`. Rechaza planta curva, rasante inclinada,
tableros que no sean de vigas I, separación desigual y voladizos distintos. El eje se supone en la cara superior
de la losa. Probado con una foto real (una luz): reproduce los datos escritos a mano, sin avisos.

```powershell
python puente_contrato.py foto.puente.json complementos.json datos.json
```

## Pruebas

La geometría y el adaptador (`puente_datos.py`, `puente_contrato.py`) se prueban sin Revit:

```
python -m pytest puentes/csibridge-revit/tests -q
```

## Láminas

Las dos rutas rellenan el cajetín (campos opcionales en `"cajetin"`: `proyecto`, `numero`, `propietario`, `estado`,
`fecha`, `dibujo`, `reviso`), quitan los textos de relleno de la familia A1 de la biblioteca (sobre una copia propia)
y rotulan como **MEDIDA SUPUESTA** lo que no sale del cálculo (`"supuestos"`). Las utilidades comunes están en
`revit_comun.py`.

## Puentes sobre un eje: curva, peralte y esviaje

Parte de los mismos archivos `eje-puente` y `puente-obra` que dibuja `puentes/planos-csibridge`, y usa su geometría.
Por eso el primer paso corre fuera de Revit (CPython, con ese paquete en el `PYTHONPATH`):

```powershell
python puente_eje.py eje.json obra.json geometria.json C:\ruta\puente.rvt
```

Y el segundo dentro de Revit:

```python
exec(cod, dict(globals(), DATOS=r"...\geometria.json", CODIGO=r"...\csibridge-revit",
               ETAPAS=["nuevo", "solidos", "vistas", "controles", "laminas", "exportar"]))
```

Qué sale: losa, vigas (T, o I con su cartela), cabezales, estribos y columnas como sólidos `DirectShape`, con las
cotas, el peralte variable y el esviaje de los datos; planta, elevación proyectada sobre la cuerda, un corte por tramo
y por apoyo, isométrica y PDF. La etapa `controles` mide la losa en el modelo y la compara con el eje.

Límites: los sólidos no son paramétricos ni son vigas estructurales de Revit (para cambiar algo se cambian los datos y
se regenera); no hay cotas acotadas, cables, apoyos, barandas ni zapatas. Las secciones intermedias de losa y vigas en
curva se llevan a un plano vertical (mueve puntos unos centímetros en planta, no en cota). Si Revit no puede hacer el
sólido liso de una pieza, la levanta con triángulos y lo avisa. El hueco entre vigas y cabezal (pedestales) se calcula y
se anota: los datos de entrada no lo traen.

Pruebas: las de `tests/test_puente_eje.py` sobre los ejemplos se saltan si `planos_csibridge` no está instalado ni en el
`PYTHONPATH`.
