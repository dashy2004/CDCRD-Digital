# Planos de puentes desde CSiBridge

Lee el modelo abierto en CSiBridge y dibuja tres láminas A1 en DXF y DWG, acotadas y a escala:

| Lámina | Contenido |
|---|---|
| P-01 | Elevación, planta, sección tipo, materiales y volúmenes |
| P-02 | Sección tipo ampliada, sección de la viga y sus propiedades |
| P-03 | Trazado de los cables, cortes en anclaje y centro, tabla de alturas |

El dibujo es normal de AutoCAD: capas, cotas y textos editables, modelo en metros a tamaño real y
presentaciones con ventanas a escala. No usa internet ni servicios externos.

CSiBridge ya exporta DXF desde su menú, pero ese archivo es el esquema de análisis: puntos, líneas
y caras, sin cotas, textos, unidades ni láminas.

## Requisitos

- Python 3.11 o posterior.
- CSiBridge abierto, solo para el paso `leer`.
- [ODA File Converter](https://www.opendesign.com/guestfiles/oda_file_converter), solo para el DWG.

```powershell
pip install -e ".[leer,png]"
```

## Uso

```powershell
planos-csibridge leer datos.json
planos-csibridge dibujar datos.json puente.dxf --dwg --png
planos-csibridge contrastar datos.json puente.dwg
```

1. `leer` guarda en un JSON las tablas del modelo abierto, con su nombre y la hora. No modifica ni guarda
   el modelo, y se detiene si otro programa cambia de modelo durante la lectura.
2. `dibujar` trabaja solo con ese JSON; no necesita CSiBridge.
3. `contrastar` mide un plano ya hecho. Sirve para volver a comprobarlo después de editarlo.

`dibujar` no escribe encima de archivos existentes. Use otro nombre o añada `--reemplazar`.

El cajetín sale con campos en blanco. Se rellena con `--cajetin campos.json`:

```json
{"proyecto": "PUENTE DE EJEMPLO", "ubicacion": "", "dibujo": "", "reviso": "", "fecha": "2026-01-15", "revision": "0"}
```

## Contraste con el modelo

Antes de entregar, el programa vuelve a leer el DXF y el DWG y compara cada cota, los contornos, los
cables, los rótulos, las tablas y las escalas con las tablas del modelo. Si algo no coincide, no entrega
el plano y deja el informe `RECHAZADO-…-contraste-….md`.

El contraste comprueba que el plano dice lo mismo que el modelo. No comprueba que el diseño sea correcto.

## Qué puentes acepta

Un vano recto, a nivel y sin esviaje, con dos o más vigas I iguales y losa de espesor constante; cables
parabólicos de apoyo a apoyo, iguales en todas las vigas, o sin cables; apoyos fijos o libres.

Si el modelo se sale de ahí, el programa lo dice y no dibuja: curva, peralte, pendiente, esviaje,
varios vanos, vigas distintas, apoyos elastoméricos o un puente que no cabe en A1.

No se dibujan barreras, capa de rodadura, diafragmas, juntas, anclajes, vainas ni armadura pasiva.

## Pruebas

```powershell
pip install -e ".[dev,png]"
python -m pytest
```

Usan un puente inventado y no necesitan CSiBridge. La prueba del DWG se omite si falta el conversor de ODA.

Comprobado en Windows 11 con CSiBridge 27.1, Python 3.14, ezdxf 1.4.4, ODA File Converter 27.1 y
AutoCAD 2027 (abrir, revisar e imprimir el DWG). Otras versiones no se han probado.
