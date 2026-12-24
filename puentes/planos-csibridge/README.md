# Planos de puentes

Dibuja láminas A1 en DXF y DWG, acotadas y a escala, de dos clases de puente:

- **Un vano recto, desde CSiBridge.** Lee el modelo abierto. Órdenes `leer` y `dibujar`.
- **Uno o varios vanos sobre un eje, con curva, peralte y esviaje.** Lee el eje de la carretera y las medidas
  de la obra, en dos archivos JSON. Orden `dibujar-eje`. No necesita CSiBridge.

## Un vano recto, desde CSiBridge

| Lámina | Contenido |
|---|---|
| P-01 | Elevación, planta, sección tipo, materiales y volúmenes |
| P-02 | Sección tipo ampliada, sección de la viga y sus propiedades |
| P-03 | Trazado de los cables, cortes en anclaje y centro, tabla de alturas |

## Varios vanos sobre un eje

| Lámina | Contenido |
|---|---|
| P-01 | Planta sobre el eje real, en sus coordenadas; elevación desarrollada con estaciones, rasante, peraltes y bordes |
| P-02 | Replanteo de las líneas de apoyo, elementos del eje, cotas del fondo y largo de cada viga |
| P-03… | Sección en el centro de cada vano |
| P-04… | Sección por la línea de cada pila y estribo |

Si la planta y la elevación no caben juntas, van en láminas separadas; las secciones ocupan las que necesiten.

```powershell
planos-csibridge dibujar-eje ejemplos/curvo-eje.json ejemplos/curvo-obra.json curvo.dxf --dwg --png
planos-csibridge contrastar-eje ejemplos/curvo-eje.json ejemplos/curvo-obra.json curvo.dwg
```

El archivo del eje es un `eje-puente` 1.0: planta, rasante, peraltes, sección y apoyos. El de la obra es un
`puente-obra` 1.0: tablero, estribos y pilas. En `ejemplos` hay dos puentes inventados, uno en curva con
vigas T y otro esviado con vigas I.

| Convenio | |
|---|---|
| Rasante | Cara superior de la losa en el eje; el tablero va centrado en el eje |
| Peralte | De cada lado, desde el eje hacia afuera, en m/m; positivo si sube. En un corte esviado se escribe la pendiente del corte, y lo dice |
| Esviaje | Giro de la línea de apoyo respecto a la normal al eje, en grados; positivo en sentido horario visto desde arriba |
| `desfase` | Cuánto se corre el cabezal o el estribo hacia la derecha del avance |
| Voladizo | En vigas T, hasta la cara del alma; en vigas I, hasta el eje de la viga |
| `altura` de columna | De la cara superior del cabezal a la base de la columna |

Falta un dato: el programa lo pide, no lo supone.

### Desde una foto del modelo

`separar` saca los dos archivos de una foto `puente` 1.0, que es el modelo de CSiBridge guardado en un JSON:

```powershell
planos-csibridge separar puente.json eje.json obra.json --complemento datos.json --omitir
```

La foto debe traer el eje completo en `eje.eje_puente`. No trae el cuerpo de los estribos ni si las vigas van
paralelas al eje en curva; eso se escribe en el complemento, que tiene la forma de la obra y solo rellena huecos:

```json
{"tablero": {"vigas_en_planta": "paralelas-al-eje"},
 "apoyos": [{"nombre": "E-1", "estribo": {"largo": 10.5, "espesor": 1.4, "cota_base": 54}}]}
```

El formato `puente` 1.0 no define el signo del esviaje y del desfase ni la orientación de una columna
rectangular. Si aparecen, `separar` los rechaza y hay que escribir el archivo de la obra. Con diafragmas o
tendones se detiene, porque el plano no los dibuja; `--omitir` continúa sin ellos.

## El dibujo

El dibujo es normal de AutoCAD: capas, cotas y textos editables, modelo en metros a tamaño real y
presentaciones con ventanas a escala. No usa internet ni servicios externos.

CSiBridge ya exporta DXF desde su menú, pero ese archivo es el esquema de análisis: puntos, líneas
y caras, sin cotas, textos, unidades ni láminas.

## Requisitos

- Python 3.11 o posterior.
- CSiBridge abierto y el servidor `mcp/bridge` de este repositorio, solo para la orden `leer`.
- [ODA File Converter](https://www.opendesign.com/guestfiles/oda_file_converter), solo para el DWG.

```powershell
pip install -e ".[leer,png]"
```

Instálelo siempre así, en modo editable y desde la copia del repositorio con la que trabaja. Sin `-e` queda en
`site-packages` una copia fija, sin ejemplos, que tapa la del repositorio. Para ver cuál se está usando:

```powershell
python -c "import planos_csibridge; print(planos_csibridge.__file__)"
```

## Uso con CSiBridge

Lo normal es dibujar desde una foto del modelo, sin tocar CSiBridge:

```powershell
planos-csibridge dibujar puente.json puente.dxf --dwg --png
planos-csibridge contrastar puente.json puente.dwg
```

Para leer en vivo, indique antes dónde está el lock de texto de CSiBridge. Sin esa variable
la orden no se conecta, y si el lock existe termina diciendo de quién es:

```powershell
$env:CSIBRIDGE_LOCK_MANUAL = "C:\ruta\csibridge.lock"
```

```powershell
planos-csibridge leer datos.json --modelo viga.bdb --sesion "quien lee"
```

1. `leer` guarda en un JSON las tablas del modelo abierto, con su nombre y la hora. No modifica ni guarda
   el modelo, y se detiene si otro programa cambia de modelo durante la lectura.
   Toma el turno del servidor `mcp/bridge` y lo suelta al acabar. En cada acceso comprueba el turno, el
   proceso y el modelo. Si está ocupado, dice por quién y termina; no espera ni se conecta por otra vía.
   Busca el servidor en el repositorio, en `--servidor` o en la variable `CSIBRIDGE_SERVIDOR`.
2. `dibujar` trabaja solo con ese JSON; no necesita CSiBridge.
   También acepta una foto `puente` 1.0 que lleve las tablas crudas en `extra.tablas_csibridge`.
3. `contrastar` mide un plano ya hecho. Sirve para volver a comprobarlo después de editarlo.

`dibujar` y `dibujar-eje` no escriben encima de archivos existentes. Use otro nombre o añada `--reemplazar`.

El cajetín sale con campos en blanco. Se rellena con `--cajetin campos.json`:

```json
{"proyecto": "PUENTE DE EJEMPLO", "ubicacion": "", "dibujo": "", "reviso": "", "fecha": "2026-01-15", "revision": "0"}
```

## Contraste

Antes de entregar, el programa vuelve a leer el DXF y el DWG y compara cada cota, los contornos, los
cables, los rótulos, las tablas y las escalas con los datos. Si algo no coincide, no entrega el plano y deja
el informe `RECHAZADO-…-contraste-….md`.

En los puentes sobre eje, los valores de comparación se calculan aparte (`referencia.py`), por otro camino:
el eje se integra a pasos cortos y cada punto del plano se devuelve a su estación y su distancia al eje.

En esos puentes también se comprueba que cada cota mida los puntos que le tocan, que los contornos estén
cerrados, que no haya trazos de más o de menos y que ninguna capa esté apagada.

No compara el marco, las notas, los campos del cajetín, los símbolos ni el sitio exacto de los trazos sin
medida, como las líneas de los cuadros.

El contraste comprueba que el plano dice lo mismo que los datos. No comprueba que el diseño sea correcto.

## Qué puentes acepta

**`dibujar`**: un vano recto, a nivel y sin esviaje, con dos o más vigas I iguales y losa de espesor constante; cables
parabólicos de apoyo a apoyo, iguales en todas las vigas, o sin cables; apoyos fijos o libres.

**`dibujar-eje`**: uno o más vanos con estribo en cada extremo; tangentes, arcos y espirales; vigas T
hormigonadas en sitio o vigas I prefabricadas, paralelas al eje y de canto constante; estribos de cuerpo
rectangular; pilas de cabezal rectangular con columnas circulares o rectangulares; esviaje distinto en cada apoyo.

Si el puente se sale de ahí, el programa lo dice y no dibuja. Por ejemplo: vigas prefabricadas que no serían
rectas por la curva, zapatas, un cajón o un puente que no cabe en A1.

No se dibujan barreras, aceras, capa de rodadura, diafragmas, juntas, anclajes, vainas ni armadura pasiva. En
los puentes sobre eje tampoco cables, zapatas, aletas ni espaldones, y el aparato de apoyo va sin detalle.

## Pruebas

```powershell
pip install -e ".[dev,png]"
python -m pytest
```

Usan puentes inventados y no necesitan CSiBridge. Las pruebas del DWG se omiten si falta el conversor de ODA.

Comprobado en Windows 11 con CSiBridge 27.1, Python 3.14, ezdxf 1.4.4, ODA File Converter 27.1 y
AutoCAD 2027 (abrir y revisar el DXF y el DWG, e imprimir el DWG). Otras versiones no se han probado.
