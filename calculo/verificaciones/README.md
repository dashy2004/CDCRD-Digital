# Verificaciones

Guiones de Python sin dependencias. Leen un JSON, comparan con los límites del CDCRD y devuelven un
JSON con cada chequeo, su cláusula y su resultado. No abren ETABS, Revit ni Civil 3D.

| Guion | Qué revisa | Límites |
|---|---|---|
| `verificacion_deriva.py`, `_escalado_cortante_dinamico`, `_irregularidad_torsional`, `_irregularidades_verticales`, `_masa_modal`, `_zapata` | Estructura. El esquema está en la cabecera de cada guion | `datos/machine/` |
| [`verificacion_muro_especial.py`](#muros-estructurales-especiales) | Muro especial vaciado en sitio, rectangular o con alas: refuerzo, cortante, flexocompresión y elementos de borde | ACI 318-25 18.10, en `muro_especial_calculo.py` y `muro_especial_seccion.py` |
| [`verificacion_evacuacion.py`](#evacuación) | Medios de egreso | `limites/evacuacion.json` |
| [`verificacion_rociadores.py`](#rociadores-y-pulsadores) | Rociadores automáticos y pulsadores | `limites/rociadores.json` |
| [`verificacion_pluvial.py`](#drenaje-pluvial) | Techo, caudales, tubos y retención | `limites/pluvial.json` |
| [`verificacion_residuales.py`](#aguas-residuales) | Caudal de punta, colector, bombeo y pozos filtrantes | `limites/residuales.json` |

El resto de esta guía trata de los cuatro últimos y, al final, del muro especial.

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

## Muros estructurales especiales

CDCRD Volumen I, Título 5, 5.15.7.1 (p. 479 del PDF del Tomo 1), que remite entero a la sección 18.10
de ACI 318-25. Páginas impresas de la edición SI de ACI. Unidades: kN, m, MPa y mm²; cuantías como
razón. El esquema de la entrada está en la cabecera del guion y en los dos ejemplos:
`ejemplos/muro_especial.json` (rectangular) y `ejemplos/muro_especial_ala.json` (en L).

```powershell
python calculo/verificaciones/verificacion_muro_especial.py calculo/verificaciones/ejemplos/muro_especial_ala.json
```

Código de salida: 0 si el veredicto es `CUMPLE`, 1 si es `NO CUMPLE` o `INCOMPLETO`, 2 si no se pudo
leer el archivo. Aún no está en `cdcrd_verificar` ni en `cdcrd verificar`.

| Chequeo | Regla | Artículo |
|---|---|---|
| Resistencia mínima del concreto | 21 MPa; 35 MPa con acero de grado 690 | CDCRD T5 5.3.6, Tabla 1, p. 312 |
| Cota de la sección crítica | Mu, Vu y Pu se toman en la cota donde arranca el muro | capítulo 2 (hwcs), p. 21; R18.10.6.2, p. 356 |
| Cuantías distribuidas | ρℓ y ρt de 0.0025 o más; ρt baja a la Tabla 11.6.1 con cortante bajo | 18.10.2.1, p. 347; 11.6.1, p. 184-185 |
| ρℓ no menor que ρt | Si hw/ℓw no pasa de 2.0 | 18.10.4.3, p. 354 |
| Separaciones | 450 mm y 3 espesores; ℓw/3 y ℓw/5 si el cortante exige refuerzo | 18.10.2.1, p. 347; 11.7.2.1 y 11.7.3.1, p. 185-186 |
| Capas | Dos si Vu > 0.17λ√f'c·Acv, si hw/ℓw ≥ 2.0 o si el espesor pasa de 250 mm | 18.10.2.2, p. 347; 11.7.2.3, p. 185 |
| Refuerzo en los extremos | 0.5√f'c/fy en 0.15ℓw, en muros esbeltos continuos | 18.10.2.4(a), p. 350 |
| Cortante de diseño | Ve = Vu no sísmico + Ωv·ωv·VuEh; o Ω0; o el del análisis no lineal | 18.10.3.3, p. 352-353 |
| Resistencia al cortante | Vn = (αc·λ·√f'c + ρt·fyt)·Acv, con f'c hasta 85 MPa | 18.10.4.1 y 18.10.4.2, p. 354 |
| Topes | αsh·0.66√f'c por el área del conjunto; αsh·0.83√f'c·Acw en un segmento | 18.10.4.4, p. 354 |
| αsh | 0.7(1 + (bw + bcf)·tcf/Acx)², entre 1.0 y 1.2, con ala en los dos extremos | Ec. 18.10.4.4, p. 354 |
| φ de cortante | 0.75, o 0.60 si Vn es menor que el cortante asociado a Mn, que se calcula | 21.2.4.1, p. 435; CDCRD T5 5.5.5.1, p. 344-345 |
| Ancho efectivo del ala | Desde la cara del alma, el menor de media distancia al alma vecina y 25 % de la altura sobre la sección | 18.10.5.2, p. 355 |
| Cuantía del ala | 0.0025 o más | 18.10.2.1, p. 347 |
| Flexocompresión | Mu ≤ φMn con el Pu de cada combinación, en los dos sentidos | 18.10.5.1, p. 355; 22.2, p. 438-439; 22.4, p. 440 |
| φ de flexocompresión | Por la deformación del acero extremo, con el tope entre 0.1f'c·Ag y Pn,bal | Tabla 21.2.2, p. 432; 21.2.2.3, p. 433; CDCRD T5 Tabla 21, p. 343 |
| Compresión axial máxima | Pu ≤ φ·0.80·Po | 22.4.2.1 y Tabla 22.4.2.1, p. 440 |
| Necesidad de elemento de borde | 1.5δu/hwcs ≥ ℓw/(600c), o compresión mayor que 0.2f'c, en cada extremo | 18.10.6.2(a), p. 356; 18.10.6.3, p. 357 |
| Ancho o capacidad de deriva | b ≥ √(c·ℓw/40), o δc/hwcs ≥ 1.5δu/hwcs | 18.10.6.2(b), p. 356 |
| Elemento especial | Longitud, b ≥ hu/16, 300 mm si c/ℓw ≥ 3/8, separación, hx, Ash y altura confinada | 18.10.6.4(a) a (g), p. 357-358 |
| Elemento en el ala | Abarca el ancho efectivo del ala comprimida y entra 300 mm en el alma | 18.10.6.4(d), p. 357 |
| Sin elemento especial | Ganchos del refuerzo horizontal; estribos si la cuantía de borde pasa de 2.8/fy | 18.10.6.5, p. 363 |

**Sección y flexocompresión**

- **Extremos y sentidos.** El extremo 1 está en x = 0 y el 2 en x = ℓw; ℓw va de cara a cara, con las
  alas dentro. El sentido 1 comprime el extremo 1. Un muro con ala no es simétrico: cada sentido tiene
  su φMn, su eje neutro y su deformación del acero, y salen en `seccion.sentidos`.
- **Franjas.** La sección es el alma más el vuelo efectivo de cada ala (`seccion.ala_1`, `ala_2`).
  Cada pieza se corta en franjas; en cada una el bloque de 0.85f'c y el acero repartido se integran
  exactos y el brazo del acero es el centro de la franja. El axial no depende del número de franjas y
  el momento converge al refinarlas. El acero concentrado va en `seccion.concentrado` (o en
  `borde.armado_para_c`, si es igual en los dos extremos). El momento se toma respecto al centroide de
  la sección bruta con los anchos efectivos.
- **Sin acero concentrado declarado no se calcula.** Queda la fila «Flexocompresión (dato externo)» con
  `flexocompresion.dc` y su fuente, como antes. Con el acero declarado, el dato externo solo se
  contrasta: se avisa si difiere más de 10 % y, si dice que no cumple donde el cálculo dice que sí,
  `INCOMPLETO`.
- **Demandas.** Con `seccion_critica.combinaciones` la flexocompresión y el esfuerzo de 18.10.6.3 salen
  solo de ellas; llevan signo: Mu positivo comprime el extremo 1. Tienen que cubrir los dos sentidos y
  envolver a `seccion_critica`: el mayor |Mu| no baja de `Mu` (1 % de holgura), el mayor Pu llega a `Pu`
  y el menor a `Pu_min`; cordura: en el centroide, el mayor momento de cada sentido no baja de la mitad
  del mayor de todos. Si no, `INCOMPLETO`. Sin combinaciones, `Mu` se aplica en los dos sentidos con Pu y Pu_min; si así falla en
  un solo sentido, `INCOMPLETO` pidiendo combinaciones, porque el momento de cada sentido no es el mismo.
- **Eje de los momentos.** `seccion_critica.x_referencia_momentos` (m desde el extremo 1) es el eje en
  que el programa da los momentos. Se trasladan al centroide con cada axial:
  M = M_ref + Pu·(x_centroide − x_ref), con compresión positiva; una compresión aplicada entre el
  extremo 1 y el centroide comprime el extremo 1. Sin el dato, en una sección asimétrica se suponen en
  el centroide y se avisa. La altura confinada (Mu/4Vu) usa, con combinaciones, el mayor momento de
  ellas en el centroide, que no depende del eje. Sin combinaciones usa `seccion_critica.Mu`, que no
  lleva signo, trasladado con Pu y Pu_min en los dos sentidos: ahí sí depende del eje, y se avisa. La
  cordura Mu/(Vu·h) se mira con el Mu declarado, en su eje.
- **Dónde está cada cosa en la salida.** `seccion.centroide_desde_extremo_1_m`, `seccion.area_m2` e
  `inercia_m4` son de la sección bruta con anchos efectivos. `seccion.excentricidad_m` es
  x_centroide − x_ref. `seccion.demandas` trae cada caso con `Mu_declarado_kNm`, `excentricidad_m`,
  `Mu_centroide_kNm`, el sentido, `phiMn_kNm` y `ratio`. `seccion.sentidos[].casos` trae, por axial,
  φ, φMn, c y εt con las dos lecturas de φ, y Mn y c nominales. La fila «Flexocompresión» repite en
  `detalle` el caso que gobierna.
- **Eje neutro c.** Es el del axial mayor con la resistencia nominal, en el sentido que comprime cada
  extremo (18.10.6.2(a) y 18.10.6.4(a)). Si además se declara `borde.c`, se usa el mayor y se avisa si
  difieren más de 5 %. En un muro con ala no basta `borde.c`.
- **Decisión al borde.** Si 1.5δu/hwcs y ℓw/(600c) quedan a menos de 5 % uno de otro, un aviso dice
  cuánto falta y con qué c cambiaría la respuesta: c sale del armado supuesto y un cambio pequeño del
  acero puede hacer que el elemento especial haga falta o no. El veredicto no cambia por el aviso.
- **Cortante asociado a Mn** (21.2.4.1, p. 435; CDCRD T5 5.5.5.1, p. 344-345). Se calcula caso por
  caso, solo si cada combinación trae, juntos, `Mu_Eh`, `Pu_Eh`, `Vu` y `Vu_Eh`: la parte sísmica
  horizontal de su momento y de su axial, su cortante total y la parte sísmica de su cortante.
  Convenio: Mu positivo comprime el extremo 1, compresión positiva y Vu positivo es el cortante que
  acompaña a un Mu positivo; las partes sísmicas llevan el signo que tienen en esa combinación y no se
  inventan las combinaciones que falten. Gravedad y sismo se llevan al centroide cada uno con su axial:
  M_g = (Mu − Mu_Eh) + (Pu − Pu_Eh)·e, M_E = Mu_Eh + Pu_Eh·e, V_g = Vu − Vu_Eh, V_E = Vu_Eh. Con el
  axial total de la combinación fijo, que es lo que pide la norma, λ = (±Mn − M_g)/M_E con el Mn del
  sentido de M_E y V = |V_g| + λ·|V_E|; gobierna el mayor V. Que el cortante de gravedad se sume
  siempre, vaya o no contra el del sismo, es decisión nuestra y del lado seguro: así un `Vu` mal
  declarado no puede bajar el resultado. No depende del eje en que se declaren los
  momentos. Sin esa separación no se calcula, tampoco en secciones simétricas: φ queda como cuando no
  se conoce (0.60 en la lectura exigente), salvo `Vn_menor_que_cortante_de_Mn` declarado con su fuente.
- **Contraste del cortante asociado a Mn, que no es de norma.** El mismo caso con el axial creciendo
  con el sismo: se busca la primera λ ≥ 1 en que el punto (P_g + λ·P_E, M_g + λ·M_E) toca la curva
  nominal, recorriéndola desde el eje neutro de la combinación. Con P_E = 0 es el mismo número. Si los
  dos cortantes caen a lados distintos de Vn, φ = 0.60 y un aviso con los dos; si no se encuentra
  cruce, φ = 0.60 y se dice; si caen al mismo lado, φ sale del principal. En `cortante` salen
  `cortante_de_Mn_kN` (el de la norma), `cortante_de_Mn_contraste_kN`, `cortante_de_Mn_metodo` y
  `cortante_de_Mn_casos`, con M_g, M_E, V_g, V_E, Mn, las dos λ, los dos V y cuál gobierna.
- **λ grande.** Si el caso que gobierna (o el del contraste, cuando decide φ) tiene λ > 3, un aviso da
  ese caso y el mayor V entre los de λ ≤ 3; el 3 es criterio nuestro y el aviso no cambia nada más.
- **Separación que se contradice.** La resistencia al cortante queda `INCOMPLETO` si unas combinaciones
  la traen y otras no; si el mayor |Vu_Eh| de cada sentido del momento sísmico no es `cortante.VuEh` o el mayor |Vu| no es
  `seccion_critica.Vu` (1 %); si Vu_Eh lleva el signo contrario al de su momento sísmico, o es cero con
  un momento sísmico que no lo es; si |Pu_Eh|
  pasa de la diferencia entre el mayor y el menor Pu; o, como cordura, si un M_E pasa de diez veces el
  mayor momento de las combinaciones. El axial sísmico puede llevar cualquier signo respecto al
  momento, como en las combinaciones de un análisis espectral.
- **Caso que no se puede calcular con sentido.** No es un error de la entrada: M_E casi nulo (menos
  de 1 % de Mn) o una combinación que ya supera Mn (λ < 1). Los demás casos se calculan, pero no se
  sigue con 0.75: φ = 0.60 con un aviso que dice el caso, y la fila solo queda `INCOMPLETO` si con
  0.60 no alcanza. La fila del 30 % o una gravedad que domine el cortante se calculan como las demás.
- **Ala.** Cada lado con vuelo declara `alma_vecina_x` (distancia libre al alma del muro vecino) o
  `sin_alma_vecina_x = true`; sin eso, o sin `hwcs`, el ancho no se supone y queda `INCOMPLETO`. αsh
  solo sube de 1.0 con ala en los dos extremos, y manda la de menor bcf·tcf (R18.10.4, p. 353-354).
- **Borde por extremo.** Con ala, con acero distinto en cada extremo o con `borde.extremo_1` y
  `borde.extremo_2`, cada extremo se revisa con su c y sus filas llevan `[extremo n]`. En el extremo
  con ala, b de 18.10.6.2(b) es el ancho medio de la zona comprimida (R18.10.6.2) y b de 18.10.6.4(b) y
  (c), el menor ancho dentro de la longitud de 18.10.6.4(a). El confinamiento de un elemento que abarca
  ala y alma no se revisa: `INCOMPLETO`.

**Cotas, cuantías y niveles**

- **Cota.** `muro.cota_arranque` es donde arranca el muro (la cara de la cimentación) y
  `seccion_critica.cota`, donde se tomaron Mu, Vu y Pu. Si falta alguna o difieren más de 1 cm,
  `INCOMPLETO`: comprobar la flexión en la planta baja de un muro que arranca más abajo no es
  comprobar la sección crítica.
- **Cuantías.** Se calculan con `db` (o `db_l` vertical y `db_t` horizontal), la separación, las capas
  y el espesor. `rho_l` y `rho_t` son opcionales: si se declaran y pasan de la calculada en más de 5 %,
  la entrada no vale (es lo que ocurre al engrosar el muro y dejar la cuantía vieja); si son menores,
  se calcula con la declarada y se avisa.
- **Nivel por encima de la sección crítica.** Con `nivel` {cota, Mu, Vu, Pu, Pu_min,
  elemento_especial_en_seccion_critica, fuente}, `muro`, `refuerzo` y `cortante` son los de ese nivel y
  `seccion_critica` sigue siendo la del arranque. La regla Vu ≤ Ve se aplica al Vu del nivel y
  Mu/(Vu·h) a la altura sobre él. Por desplazamiento, el elemento especial sigue hasta el mayor de ℓw y
  Mu/(4Vu) sobre la sección crítica (18.10.6.2(b)(i)), con el c de la sección crítica declarado; por
  esfuerzo, hace falta sobre 0.2f'c y puede dejarse bajo 0.15f'c (18.10.6.3). El cortante asociado a Mn
  no se calcula en un nivel.

**Cortante**

- **hn va en pies.** La Tabla 18.10.3.3.3 da ωv = 0.8 + 0.09·hn^(1/3) y el capítulo 2 (p. 21) define hn
  en pies también en la edición SI. La entrada va en metros y el guion convierte. Con metros, ωv de un
  muro de 30 m sale 1.08 en vez de 1.22.
- **Solo se amplifica VuEh**, la parte sísmica horizontal del cortante. No se amplifica con análisis no
  lineal (Apéndice A) y los factores valen 1.0 con hwcs/ℓw hasta 1.0. Ωv = Mpr/Mu no se calcula: se
  declara con su fuente o se usa la tabla.
- **Un muro solo** usa el tope de 0.66. Con `cortante.conjunto` su tope sube a 0.83 y aparece el chequeo
  del conjunto; los demás segmentos llevan αsh = 1.0.
- **Cortante de la sección crítica:** `seccion_critica.Vu` va sin amplificar, como lo usa 18.10.6.2(b)(i).
  Si supera el cortante de diseño ya amplificado, `INCOMPLETO`.

**Datos**

- **Fuera del alcance**, con veredicto `INCOMPLETO`: machones (hw/ℓw ≥ 2 con ℓw/bw ≤ 6, Tabla R18.10.1),
  vigas de acople y prefabricados. La lista `no_comprueba` dice lo demás que no revisa.
- **Dato ausente o `null`:** el chequeo queda `INCOMPLETO`. Un número en otra unidad, un texto o una
  clave mal escrita dejan toda la salida `INCOMPLETO`, con el dato que falla.
- **Datos externos con su fuente:** `c`, `Ve_no_lineal`, `omega_v`, la relación de flexocompresión, la
  declaración sobre el cortante asociado a Mn y, en un nivel, lo que pasó en la sección crítica.

Un dato que se contradice con los demás tampoco aprueba (`muro_especial_coherencia.py`). Los topes
marcados como cordura no son de norma:

| Contraste | Regla |
|---|---|
| Alturas | hwcs y hu no pasan de la altura del muro entero; hn no es menor que hwcs. No se exige hn ≥ hw: el muro puede seguir bajo la base sísmica (ACI 318-25, capítulo 2, p. 21) |
| Cuantías | ρℓ y ρt declaradas, y la del ala, no pasan de lo que dan la barra, la separación, las capas y el espesor, con 5 % de holgura. Sin las dos barras no hay conformidad |
| Borde | `rho_extremo` y `rho_borde` no son menores que ρℓ; `As_extremo_mm2` concuerda con `rho_extremo` en 0.15ℓw·bw |
| Axial | Pu, Pu_min y el de cada combinación caben entre −ρ·fy·Ag y Ag(0.85f'c + ρ·fy), con la mayor cuantía declarada (0.08 si faltan) y el área con las alas. Cordura: Pu no es menor que medio peso propio sobre la sección. Ninguna combinación baja de Pu_min |
| Momento y cortante | Cordura: Mu/(Vu·h) entre 0.05 y 2, con h la altura del muro sobre la sección revisada |
| Eje neutro | c declarado no es menor que Pu/(0.85f'c·bw·β1), válido con armado simétrico y c < ℓw/2; c no pasa de ℓw |
| Elemento de borde | b igual a bw (mayor, sin ala declarada, es un bulbo); ℓbe y la longitud estribada hasta ℓw/2; núcleo con 20 mm de recubrimiento por cara y Ash/(s·bc) hasta 0.04 (cordura); `ancho_en_ala` solo donde hay ala y sin pasar de ella |
| Ala | Los dos vuelos se declaran; cordura: un vuelo entre 0 y 5 cm no vale. El espesor no pasa de ℓw/2. `seccion_rectangular = true` no admite alas |
| Combinaciones y eje | Las combinaciones traen los dos signos y envuelven Mu, Pu y Pu_min de `seccion_critica`; `x_referencia_momentos` queda dentro de ℓw |
| Cotas y nivel | El nivel queda por encima del arranque y por debajo del tope; con `nivel` se declaran las dos cotas y Mu, Vu y Pu del nivel |
| Amplificación | Ω0 no baja de 2.5 (tabla de sistemas de CDCRD T2 para muros especiales); Ωv declarado no baja de 1/0.9 |
| Tracción axial | αc reducido también en los umbrales de cortante bajo; cada segmento del conjunto lleva su `Pu_min` |

`tests/test_muro_especial_coherencia.py` recorre cada dato de diez muros (ausente, nulo, no finito, de
otro signo y ×1000, ×100, ÷100, ÷1000) y fija la lista de los que pueden seguir en `CUMPLE`, con su motivo.
`tests/test_muro_especial_compatibilidad.py` comprueba que seis entradas de la versión anterior dan las
mismas filas; lo único que les falta ahora es la cota.

Puntos que conviene consultar. Donde el resultado depende de ellos, el chequeo queda `INCOMPLETO` y la
fila trae `lectura_favorable`:

| Punto | Tratamiento |
|---|---|
| ACI 318-25 21.2.4.1 excluye del φ = 0.60 a los muros con Ωv ≥ 1.5 o con Ω0. CDCRD T5 5.5.5.1 no trae esa salvedad | No se elige: `CUMPLE` solo si pasa con 0.60, o si Vn no es menor que el cortante asociado a Mn |
| 21.2.4.1 y 5.5.5.1 piden Mn con los axiales mayorados de las combinaciones con sismo, y no dicen cómo llevarlo a cortante | Se escala solo la parte sísmica, con el axial de la combinación fijo; el contraste con el axial creciente solo puede bajar φ a 0.60 |
| CDCRD T5, Tabla 21 (p. 343) imprime 0.75 + 0.15(εt − εty)/0.003 en la transición también con estribos; ACI 318-25, Tabla 21.2.2 (p. 432), 0.65 + 0.25(εt − εty)/0.003. Y ACI 318-25 21.2.2.3 (p. 433) limita φ entre 0.1f'c·Ag y Pn,bal; el Código no lo trae | No se elige: la flexocompresión es `CUMPLE` solo si pasa con el φ de ACI 318-25 |
| Cortante bajo: ACI 318-25 11.6.1 pone 0.5φαcλ√f'c·Acv; CDCRD T5 5.11.13.1 (p. 422), 0.042φαcλ√f'c·Acv | No se elige. Afecta a la reducción de ρt y a ℓw/3 y ℓw/5 |
| La Ec. 18.10.6.2b sale impresa con un signo menos entre 1/50 y (ℓw/b)(c/b) | Se usa el producto, como en ACI 318-19 y como pide la deducción de R18.10.6.2; se avisa |
| La Ec. 11.5.4.4 de la edición SI imprime 2 en vez de 0.17 | Con tracción axial neta se usa 0.17, como CDCRD T5 5.11.12.6.4 (p. 421); se avisa |
| 18.10.2.1, 18.10.2.2 y 18.10.6.5 comparan «Vu» con un umbral | Se compara el cortante de diseño ya amplificado, que es lo exigente |
| εty del acero de grado 420: 21.2.2.1 (p. 433) permite 0.002 | Se usa fy/Es = 0.0021, que es lo exigente |
| Acero extremo en tracción sin barras concentradas en ese extremo | Se supone a 75 mm de la cara; con barras concentradas, en su centro |

El cálculo está en `muro_especial_calculo.py` y `muro_especial_seccion.py` (franjas, alas y φ), sin
lectura ni textos; la validación, en `muro_especial_lectura.py`, `muro_especial_entrada.py` y
`muro_especial_entrada_seccion.py`; las filas, en `muro_especial_chequeos.py`, `muro_especial_flexion.py`,
`muro_especial_borde.py` y `muro_especial_extremos.py`.

## Límites y procedencia

Los valores están en `limites/*.json` con cláusula y página, leídos en la imagen del PDF oficial.
Ninguna de esas cláusulas tiene `vision_ok` en el corpus. El campo `corpus` de cada límite dice cómo
está el dato allí:

| Valor | Significado |
|---|---|
| `coincide` | El corpus trae el mismo texto; una prueba lo compara |
| `cortado` | La cláusula del corpus se interrumpe antes del valor (los recorridos por grupo) |
| `ausente` | El valor no está en el corpus (Tabla 8 del Volumen V; Tablas 16, 17, 18, 19, 29, 31, 34, 47, 49 y 51 y la fórmula de 7.5.4 del Volumen II) |
