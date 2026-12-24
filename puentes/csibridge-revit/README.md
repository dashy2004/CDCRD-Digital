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

La etapa `nuevo` crea un proyecto desde la plantilla métrica estructural y lo guarda en `salida`. No cierra ni
reemplaza documentos abiertos: si ya hay uno en esa ruta, se detiene.

## Datos

Ver [ejemplo.json](ejemplo.json) (valores inventados). Unidades en metros. Origen en la cara superior de la losa,
al inicio del puente, sobre el eje del tablero.

## Pruebas

La geometría (`puente_datos.py`) se prueba sin Revit:

```
python -m pytest puentes/csibridge-revit/tests -q
```
