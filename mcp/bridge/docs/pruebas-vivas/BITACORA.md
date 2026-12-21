# Bitácora de pruebas vivas del Bridge Modeler

2026-12-17, CSiBridge 27.1.0 ya abierto, sobre copias en `C:\Documentos\AIQ-CSiBridge\copias\`. El modelo de control no se
modificó. Puente inventado: dos luces de 25 m, tablero de 4 vigas T de 10 m de ancho, una pila, dos carriles.

Cada `.ps1` deja su `.log` con el valor leído. El `.log` manda sobre este resumen.

## Resultado por nivel

| Nivel | Estado | Valor leído | Registro |
|---|---|---|---|
| (a) Eje | PASA | estaciones 0 a 50, rumbo N900000E | 01, A2 |
| (b) Objeto de puente y luces | PASA | 25 + 25 m, fin en 25 y 50 | 01, B1 y B2 |
| (c) Tablero de vigas T | PASA | 4 vigas, 10 × 1.6 m, revisión sin avisos | 01, C1 y C2 |
| (d) Apoyos, estribos, pila, diafragmas | PASA | cotas y propiedades leídas de vuelta | 01, D1 a D6; 02, D7 y D8 |
| (d) Modelo enlazado de áreas | PASA | 504 áreas, 2 barras, 32 enlaces, 0 pendientes | 02, F1 |
| (e) Carriles | PASA | desfase ±1.8 m, ancho 3.6 m | 02, E1 |
| (e) Vehículos MOPC-U2 y AASHTO | PASA con rodeo | ejes ya multiplicados por 1.33; factores leídos 1/1 | 03, E4 y E5 |
| (e) Factores de escala del vehículo | **FALLA** | escrito 1.10/1.33, leído 1/1, devuelve 0 | 05, H1 y H2 |
| (e) Editar un vehículo importado | **FALLA** | `SetVerticalLoads` devuelve 1 | 05, H3 |
| (e) Leer la clase con `Moving.GetLoads` | **FALLA** | devuelve 1 y la clase vacía; la tabla sí la muestra | humo del servidor |
| (f) Análisis | PASA | 40.7 s; estado 4 en DEAD y en los dos móviles | 03, F2 |
| (f) Reacción de peso propio | PASA | 5698.7 kN; a mano 5665.9 (+0.58 %) | 03, F3 |
| (f) Reacción de base con carga móvil | **FALLA** | filas con FZ=0 y sin error | 03, F4 |
| (f) Fuerzas en cortes del tablero | PASA | 40 cortes | 03, F5 |

En el registro 03, F4 figura como PASA porque el paso comprueba que el 0 se repite. El hallazgo es un fallo de la API.

## Momentos contra líneas de influencia

Cálculo independiente en [`comprobacion_influencia.py`](comprobacion_influencia.py): viga continua, dos carriles cargados. kN·m.

| Perfil | Sección | Cálculo | Guion 03 | Servidor MCP |
|---|---|---|---|---|
| AASHTO | x = 10 m, máximo | 4642.4 | 4674.3 (+0.7 %) | 4656.2 (+0.3 %) |
| AASHTO | x = 25 m, mínimo | −3416.4 | −3312.5 (−3.0 %) | −3374.5 (−1.2 %) |
| MOPC-U2 | x = 10 m, máximo | 7442.1 | 7493.2 (+0.7 %) | 7464.7 (+0.3 %) |
| MOPC-U2 | x = 25 m, mínimo | −5485.0 | −5318.2 (−3.0 %) | −5423.7 (−1.2 %) |

Las dos columnas no son el mismo modelo: el guion usa una columna y deja los cabezales en la cota por defecto; el servidor
usa dos columnas y cotas declaradas. Vigencia y factor del MOPC: **pendientes de confirmar con la DGRS**.

## Humo del servidor

`tests_vivos/test_humo_vivo.py` recorre las herramientas en Python y pasa en 30 s. Peso propio: 12800.2 kN contra 12743.0 a
mano (+0.45 %), con las barras del modelo de control incluidas. Los anchos de rueda y
de carga de carril que se le dan al vehículo se leen igual de vuelta. El servidor también respondió por el protocolo MCP (28 herramientas).

El guion 04 aisló el camión para entender una diferencia y se corrió contra la primera versión del 03. El 05 encontró la causa.

## Regla del 90 % de dos camiones (Unidad II, Art. 69): calculado, sin prueba viva

2026-12-21. El caso móvil de la tabla anterior lleva un camión o un tándem por carril. Los dos reglamentos piden además, para
el momento negativo sobre pilas y la reacción de pilas interiores, el 90 % de dos camiones a 15 m o más, con el 90 % del carril.

Dos cálculos independientes del mismo puente (2 × 25 m, dos carriles), que coinciden entre sí: `comprobacion_influencia.py`
de esta carpeta y el verificador `puentes_hl93` del proyecto de puentes. kN·m y kN.

| Perfil | Resultado | Un camión | Regla del 90 % | Lo que faltaba |
|---|---|---|---|---|
| MOPC-U2 | Momento sobre la pila | −5485.0 | −7714.7 | 29 % |
| MOPC-U2 | Momento a 2.5 m de la pila | −4207.3 | −4782.0 | 12 % |
| MOPC-U2 | Reacción de la pila | 2295.2 | 2606.8 | 12 % |
| AASHTO | Momento sobre la pila | −3416.4 | −4811.1 | 29 % |
| AASHTO | Reacción de la pila | 1429.8 | 1625.0 | 12 % |

CSiBridge dio −5417.8 y −3374.5 kN·m sobre la pila con el caso de un camión: es el 70 % de lo que pide la regla.

| Nivel | Estado | Nota |
|---|---|---|
| Vehículo de dos camiones (`crear_vehiculo_dos_camiones`) | **NO PROBADO** | Escrito con la codificación del HL-93S de la biblioteca de CSI; pruebas simuladas |
| Caso móvil con la regla | **NO PROBADO** | `crear_caso_movil` lo incluye si el vehículo existe |
| Caso móvil con la rigidez del final de las etapas | **NO PROBADO** | `crear_caso_movil_sobre_etapas` |

La prueba viva está escrita y sin correr: `tests_vivos/test_humo_vivo.py::test_regla_del_90_por_ciento_de_dos_camiones`.
Ninguna de las dos herramientas está en el servidor.

## Etapa 3: viga I prefabricada postensada

Misma fecha y versión. Los resultados de esta tabla salen de `tests_vivos/test_humo_viga_i.py`, con datos inventados: una luz
de 30 m, 5 vigas I de 1.50 m a 2.00 m y losa de 0.20 m. La exploración previa de la API se hizo con otra viga, de 40 m, cuyos
guiones y registros están fuera de este repositorio.

| Nivel | Estado | Valor leído |
|---|---|---|
| Sección de viga I | PASA | área e inercia iguales al cálculo por partes (1e-4) |
| Tablero de vigas I (tipo 11) | PASA | ancho 10.0 m; revisión de CSiBridge sin avisos |
| Peso propio | PASA | 3412.8 kN; a mano 3412.8 (0.000 %) |
| Tendón parabólico | PASA | perfil igual a la parábola pedida (error menor de 1e-6 m) |
| `AddNew` de tendón devuelve el nombre real | **FALLA** | devuelve el nombre que se le pasó; el real se lee con `Count` |
| `SetVerticalLayout` en un tendón nuevo | **FALLA** | devuelve 0 y guarda dos puntos: perfil casi recto |
| Copia a las demás vigas | PASA | 4 copias, un tendón por viga |
| Modelar el tendón como carga | **FALLA** | `SetGeneralParameters` devolvió 1 en 40 de 50 tendones (viga de 40 m) |
| Fricción | PASA | T₀·e^−(K·x + μ·α) dentro de 0.17 % a lo largo de la viga (viga de 40 m, torón de ensayo) |
| Fuerza del tendón tras el tesado | PASA con aviso | 1691.2 kN; por fricción sola 1765.3 (−4.2 %, acortamiento elástico) |
| Fuerzas por viga | PASA | la suma de las vigas da el total del tablero, exacto, en casos estáticos |
| Tensión por viga con `StressAveraging = 1` | PASA | fondo de la viga a +7319 kPa con la viga sola; a mano 7319 |
| Tensión por viga con `StressAveraging = 0` | **FALLA** | sale multiplicada por el número de vigas |
| Grupos de etapa | PASA | `<puente>grupo`, con barras, enlaces, tendones o áreas |
| Losa fresca como carga lineal | PASA | suma igual al peso de la losa |
| Caso por etapas | PASA | 4 etapas guardadas; fondo de la viga: 7319, −1050, 4106 y 4106 kPa |
| Losa activada después de cargar | PASA | tensión de la losa menor de 1 kPa en todas las etapas |

En la viga de 40 m, la tensión en el fondo y en la cara superior de una viga interior coincidió con el cálculo a mano dentro de
0.05 % al final de cada etapa, usando la fuerza de tendón leída. Las herramientas respondieron también por el protocolo MCP,
llamadas por nombre (38 herramientas).

`06-por-viga.py` es la primera sonda de fuerzas por viga, sobre el puente de vigas T de la etapa 2; su registro está al lado.

## NO PROBADO

- Etapa 3: pérdidas diferidas y hundimiento de cuña distintos de cero; tesado desde los dos extremos; tendones no parabólicos;
  cartela entre viga y losa; más de una luz con tendones; fluencia y retracción en el tiempo; carga viva tras las etapas;
  carga muerta posterior sobre la sección compuesta; diafragmas en la viga I.

- Ejes curvos, rasantes, peralte y esviaje.
- Otros tableros: cajón, losa, preesforzado, acero.
- Tendones, etapas constructivas, articulaciones, empalmes y secciones variables.
- Resortes de cimentación; cargas de viento, temperatura y otras sobre el objeto de puente.
- Modelos enlazados de barras y de sólidos.
- Diseño, evaluación de carga, modos, desplazamientos y tensiones.
- Reacciones de apoyo con carga móvil. `JointReact` da filas, pero no se revisaron los nudos de apoyo.
- Tres carriles o más, y más de dos luces.
- El 90 % de dos camiones más el 90 % del carril (Unidad II, Art. 69): las herramientas no lo arman y avisan de ello. Las
  líneas de influencia de arriba tampoco lo llevan, así que la coincidencia en x = 25 m no cubre ese caso.
