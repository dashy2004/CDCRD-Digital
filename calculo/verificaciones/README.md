# Verificaciones

Guiones de Python sin dependencias. Leen un JSON, comparan con los límites del CDCRD y devuelven un
JSON con cada chequeo, su cláusula y su resultado. No abren ETABS, Revit ni Civil 3D.

| Guion | Qué revisa | Límites |
|---|---|---|
| `verificacion_deriva.py`, `_escalado_cortante_dinamico`, `_irregularidad_torsional`, `_irregularidades_verticales`, `_masa_modal`, `_zapata` | Estructura. El esquema está en la cabecera de cada guion | `datos/machine/` |
| [`verificacion_evacuacion.py`](#evacuación) | Medios de egreso | `limites/evacuacion.json` |
| [`verificacion_rociadores.py`](#rociadores-y-pulsadores) | Rociadores automáticos y pulsadores | `limites/rociadores.json` |
| [`verificacion_pluvial.py`](#drenaje-pluvial) | Techo, caudales, tubos y retención | `limites/pluvial.json` |
| [`verificacion_residuales.py`](#aguas-residuales) | Caudal de punta, colector, bombeo y pozos filtrantes | `limites/residuales.json` |

El resto de esta guía trata de los cuatro últimos.

## Uso

```powershell
python calculo/verificaciones/verificacion_evacuacion.py calculo/verificaciones/ejemplos/evacuacion.json --texto
```

- Sin `--texto` la salida es JSON. `-o archivo` la guarda.
- `--csv tabla=archivo.csv` añade las filas de un CSV a esa tabla. Con `;` como separador se admite
  coma decimal; un área como `1,500` se rechaza porque puede ser 1.5 o 1500. Los nombres de columna son los del JSON.
- `--test` corre las pruebas del guion; `python correr_pruebas.py`, las de todos.
- Desde el MCP `cdcrd-local`: `cdcrd_verificar` con `evacuacion`, `rociadores`, `pluvial` o `residuales`.

| Código de salida | Significado |
|---|---|
| 0 | Ningún incumplimiento en lo revisado |
| 1 | Algún incumplimiento, o falta un dato para decidir |
| 2 | La entrada no es válida; el mensaje dice qué fila y qué dato |

Cada chequeo sale como `CUMPLE`, `NO CUMPLE`, `INCOMPLETO` (falta un dato o el Código no define el
caso) o `AVISO`. El mejor veredicto posible es **«SIN INCUMPLIMIENTOS EN LO REVISADO»**: el guion no
declara que un proyecto cumple el Código. La lista `no_comprueba` dice qué queda fuera.

Una clave mal escrita, un número en texto o un nombre repetido detienen el cálculo con un mensaje.

## Evacuación

CDCRD Volumen V, Título 5. Páginas del PDF oficial (la impresa es la del PDF menos 176).

| Chequeo | Regla | Cláusula |
|---|---|---|
| Ocupantes | Área / factor de la Tabla 1, hacia arriba en cada recinto; o asientos, metros de grada o personas | 5.4.2.1.1, p. 239-241 |
| Capacidad | Ancho / factor de la Tabla 2, hacia abajo en cada salida | 5.4.2.1.2, p. 241-242 |
| Ancho mínimo | Puerta 0.90 m; escalera 1.10 m (1.00 m hasta 50 personas); rampa 1.10 m | 5.4.2.1.2, p. 242; 5.4.3.3.2, p. 253 |
| Número de salidas | 2; más de 500 personas, 3; más de 1,000, 4 | 5.3.1.2, p. 208-209 |
| Recorrido máximo | Por grupo, riesgo y rociadores | 5.3.2 a 5.3.11, p. 211-236 |

- **Salidas en serie:** repita nivel y nombre para la puerta y la escalera de una misma salida. Manda
  el componente de menor capacidad.
- **Escaleras que descargan por otro nivel:** ponga esas personas en `personas_de_otros_niveles`
  (5.4.1.4, p. 239).
- **Factores de la Tabla 2:** salen de los datos. Riesgo alto en el edificio o en algún nivel, Grupo S
  sin rociadores y asilos tienen fila propia; si caben dos, manda la más exigente.
- **Salida única:** solo hasta 10 personas en todo el edificio, con riesgo bajo en todos los niveles y
  sin Grupo H.
- **Área:** bruta o neta según el uso; la salida indica cuál pide la Tabla 1.
- **Número de salidas:** se cuenta con la carga propia del nivel. Si con la del edificio harían falta
  más, sale un aviso, porque 5.3.1.2 no dice cuál usar.
- **1,000 personas justas:** el Código no define el caso; se exigen 4 salidas.

No mide recorridos en planta: el valor se declara. Tampoco revisa separación entre salidas, pasillos,
huellas, barandas, resistencia al fuego ni iluminación.

## Rociadores y pulsadores

CDCRD Volumen V, Título 5.

| Chequeo | Regla | Cláusula |
|---|---|---|
| Cobertura | m² por rociador según tipo, posición y riesgo | 5.6.7.1.2, p. 279-280 |
| Tipo | Tabla 8, según riesgo y grupo | 5.6.7.1.2, p. 280-281 |
| Rociador de pared | Solo en riesgo ligero con cielo liso y plano | 5.6.7.2.4, p. 281 |
| Detector de flujo | Con más de 20 rociadores | 5.6.7.3.4, p. 283 |
| Repuestos | 6, 12 o 24 según el total | 5.6.7.6.1, p. 284 |
| Pulsadores | De 1.50 a 2.00 m de altura, uno por salida, hasta 60 m de recorrido | 5.5.1.1.2, p. 259 |

- **Con posiciones y contorno** calcula el piso que carga cada rociador: la parte del recinto más
  cercana a él que a los demás. **Sin ellos**, solo revisa la media del recinto, que puede esconder un
  mal reparto, y lo avisa. Con posiciones y sin contorno responde `INCOMPLETO`.
- **Contorno:** un solo polígono, sin huecos ni lados que se toquen. Si el recinto tiene un hueco, el
  área sale mayor que la real.
- Pasar este chequeo es **necesario, no suficiente**: el Código remite a NFPA 13 para separaciones y
  obstáculos, y esa norma no está en el repositorio.
- **Pulsadores:** cada nivel de `niveles` debe traer sus pulsadores y sus salidas.
- **Muros interiores:** no se ven. Declare cada espacio cerrado como un recinto.

El Código deja tres puntos sin cerrar. El guion los trata así:

| Punto | Tratamiento |
|---|---|
| No da cobertura propia para respuesta rápida (QR), CMSA ni ESFR | `INCOMPLETO`, salvo que se declare `cobertura_listada_m2` del producto |
| 5.6.7.2.3 admite el convencional colgante o montante en todo riesgo; la Tabla 8 no lo lista en riesgo ordinario (salvo Grupo A) ni alto | `AVISO` |
| 5.6.7.1.2 da 9.3 m² al de pared en riesgo ordinario; 5.6.7.2.4 lo limita a riesgo ligero | `NO CUMPLE` |

## Drenaje pluvial

CDCRD Volumen II, Títulos 3 y 7. Páginas del PDF oficial (la impresa es la del PDF menos 1).

| Chequeo | Regla | Cláusula |
|---|---|---|
| Lluvia de techo | 100 mm/h, o la que fije la autoridad para 10 años | 3.3.2, p. 83 |
| Área de cálculo | Techo + mitad del muro + 9 m² por gpm de descarga continua (a 25 mm/h) | 3.3.3 y 3.3.5, p. 83-84 |
| Bajantes, colectores y canaletas | Tablas 16, 17 y 18 | 3.3.2 y 3.3.4, p. 82-83 |
| Diámetro mínimo | 76.2 mm en techo; 300 mm en la red | 3.3.6, p. 84; 7.5.6, p. 158 |
| Caudal | Q = C·I·A/3600, hasta 10 km² | 7.5.3 y 7.5.4, p. 157 |
| Coeficiente C | Tabla 51; con `tipo` y sin `c`, el extremo alto | 7.5.2, p. 157 |
| Velocidad | 0.60 m/s o más a caudal máximo | 7.5.7, p. 158 |
| Capacidad del tubo, tirante y volumen de retención | Manning y racional modificado: V = C·A·i·t − Qs·t | Cálculo; no salen de un artículo |

- **Tablas:** no interpola. Toma la columna de lluvia superior, la pendiente inferior y el diámetro
  tabulado inferior. Por encima de 150 mm/h responde `INCOMPLETO`.
- **Posibles erratas de la Tabla 17:** algunas casillas pasan de la proporción de su fila (15" al 1 %
  desde 100 mm/h, 9 %). Se usa el valor impreso y se avisa.
- **Retención:** entre dos duraciones de la curva supone que la lámina sigue una recta en escala
  logarítmica y busca ahí el máximo. Responde `INCOMPLETO` si el máximo cae en un extremo de la curva o
  junto a un salto de más de 4 veces entre duraciones.
- **C fuera de la Tabla 51:** por debajo del rango, `INCOMPLETO`; por encima, `AVISO`.

No trae curvas de lluvia: use las aprobadas. No calcula tiempo de concentración, remanso, pérdidas en
pozos, infiltración ni rebosaderos.

## Aguas residuales

CDCRD Volumen II, Títulos 4, 6 y 7. Páginas del PDF oficial (la impresa es una menos).

| Chequeo | Regla | Cláusula |
|---|---|---|
| Colector del edificio | 101.6 mm; 2 %, o la pendiente que garantice 0.60 m/s; cajas cada 15 m | 4.2.1.1, p. 87-88; 4.3.1, p. 91 |
| Alcantarillado | 200 mm; 0.60 m/s a tubo lleno; Tablas 47 y 49 | 7.4.2.2 a 7.4.5.6, p. 150-154 |
| Bombas | Tres, dos de ellas para el caudal máximo; o dos en estaciones pequeñas | 7.4.6.4, p. 155 |
| Cárcamo de agua cruda | No más de 30 min de detención | 7.4.6.1, p. 154 |
| Cárcamo de agua tratada | Hasta 4 dosis al día; alarma bajo la entrada; impulsión hasta 1.5 m/s | 6.9.7 a 6.9.12, p. 129-130 |
| Pozos: área | Tabla 34 (carga) o Tabla 29 (A = U × FC × AA) | 6.9.3, p. 128; 6.7.5, p. 122 |
| Pozos: sistemas | Con más de 18,925 L al día, dos, cada uno con el 75 % del área | 6.7.2, p. 121 |
| Pozos: terreno | Menos de 30 min por 2.5 cm; 3 m de suelo bajo el fondo | 6.5.2 y 6.5.4, p. 118-119 |
| Pozos: forma | 1.50 m por dentro; 1.50 m entre pozos | 6.8.3 y 6.8.5, p. 124-125 |

- **Unidades de aparato:** el Volumen II no las da para el desagüe. Se escriben en la entrada, y el
  caudal sale de la curva de Hunter del IPC. Es un criterio externo y la salida lo declara.
- **Encadenado:** un tramo suma las salidas que se le indiquen. El cárcamo toma el caudal máximo de un
  tramo con `tramo_de_llegada`, y la parte del caudal diario que le toque con `fraccion_caudal`.
- **Área del pozo:** la casilla de la Tabla 31 si existe; si no, π·D·h, con D igual al diámetro interior
  más 0.60 m, sin salirse de las casillas vecinas. La casilla de 2.1 × 0.9 m imprime 4.4 m² y la geometría
  da 5.9; se usa la impresa. Avisa si el área solo alcanza por el redondeo de la tabla.
- **Dos sistemas:** el Código los pide de igual tamaño. Si sus áreas difieren hasta un 5 % avisa; más, no
  cumple. El 5 % es criterio de la herramienta.
- **Suelo sin ensayo:** con `tasa_medida` en `false` el resultado queda `INCOMPLETO`.
- **Arrastre y velocidad de limpieza:** son criterios habituales, no artículos; solo dan avisos.

Dos puntos del Código que conviene consultar:

- **Tabla 34:** las dos columnas de carga no concuerdan. 1.2 gal/pie²·día son 48.9 L/m²·día y la
  columna métrica imprime 0.03. Se usa la de galones y se avisa en cada resultado.
- **6.8.5** remite a la Tabla 33 para el área de los pozos; la que la trae es la 31.

## Límites y procedencia

Los valores están en `limites/*.json` con cláusula y página, leídos en la imagen del PDF oficial.
Ninguna de esas cláusulas tiene `vision_ok` en el corpus. El campo `corpus` de cada límite dice cómo
está el dato allí:

| Valor | Significado |
|---|---|
| `coincide` | El corpus trae el mismo texto; una prueba lo compara |
| `cortado` | La cláusula del corpus se interrumpe antes del valor (los recorridos por grupo) |
| `ausente` | El valor no está en el corpus (Tabla 8 del Volumen V; Tablas 16, 17, 18, 19, 29, 31, 34, 47, 49 y 51 y la fórmula de 7.5.4 del Volumen II) |
