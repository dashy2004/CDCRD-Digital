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

Se ejecuta dentro de Revit (pyRevit, IronPython 3) con las variables `DATOS`, `CODIGO` y `ETAPAS`.
Las etapas se pueden correr de una en una para que cada llamada dure poco.

```python
p = r"<repo>\puentes\csibridge-revit\puente_revit.py"
exec(compile(open(p, encoding="utf-8").read(), p, "exec"), dict(
    globals(), DATOS=r"<datos>.json", CODIGO=r"<repo>\puentes\csibridge-revit",
    ETAPAS=["nuevo", "base", "vigas", "tablero"]))
```

Etapas: `nuevo`, `base`, `vigas`, `tablero`, `apoyos`, `estribos`, `pilas`, `cables`, `vistas`, `cotas`,
`tablas`, `laminas`, `exportar`.

Las etapas `vistas`, `tablas` y `laminas` se pueden repetir sobre el mismo proyecto (`cotas` va después de `vistas`,
que borra las vistas con sus cotas). La escala de planta y elevación sale del largo del puente; con más de una luz
se añade la sección en la pila.

La etapa `nuevo` crea un proyecto desde la plantilla métrica estructural y lo guarda en `salida`. No cierra ni
reemplaza documentos abiertos: si ya hay uno en esa ruta, se detiene.

## Datos

Ver [ejemplo.json](ejemplo.json) (valores inventados). Unidades en metros. Origen en la cara superior de la losa,
al inicio del puente, sobre el eje del tablero. La viga 1 es la de +Y (a la izquierda
mirando hacia estaciones crecientes), como en el contrato `puente.json`.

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
