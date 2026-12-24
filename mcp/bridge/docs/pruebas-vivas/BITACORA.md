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

## Regla del 90 % de dos camiones (Unidad II, Art. 69)

2026-12-21. El caso móvil de la primera tabla lleva un camión o un tándem por carril. Los dos reglamentos piden además, para
el momento negativo sobre pilas y la reacción de pilas interiores, el 90 % de dos camiones a 15 m o más, con el 90 % del carril.

Dos cálculos independientes del mismo puente (2 × 25 m, dos carriles), que coinciden entre sí: `comprobacion_influencia.py`
de esta carpeta y el verificador `puentes_hl93` del proyecto de puentes. kN·m y kN.

| Perfil | Resultado | Un camión | Regla del 90 % | CSiBridge con la regla |
|---|---|---|---|---|
| MOPC-U2 | Momento sobre la pila | −5485.0 | −7714.7 | −7623.2 (−1.2 %) |
| MOPC-U2 | Reacción de la pila | 2295.2 | 2606.8 | 2587.5 (−0.7 %) |
| AASHTO | Momento sobre la pila | −3416.4 | −4811.1 | −4754.1 (−1.2 %) |
| AASHTO | Reacción de la pila | 1429.8 | 1625.0 | 1613.0 (−0.7 %) |

Sin la regla, CSiBridge daba −5417.8 y −3374.5 kN·m sobre la pila: el 70 % de lo que pide.

| Nivel | Estado | Valor leído |
|---|---|---|
| Vehículo de dos camiones (`crear_vehiculo_dos_camiones`) | PASA | tramos 1, 3, 3, 4, 3, 3, 2; separación de 15 m sin máximo; uso leído de vuelta |
| Caso móvil con la regla | PASA | momento sobre la pila a −1.2 % del cálculo; momento del vano sin cambio |
| Reacción de pila interior con la regla, pila de una columna | PASA | 2587.5 kN (MOPC-U2) y 1613.0 (AASHTO); cálculo 2606.8 y 1625.0 (−0.7 %) |
| Reacción de pila sin la regla | PASA | 2281.4 y 1421.2 kN; cálculo 2295.2 y 1429.8 (−0.6 %) |
| Reacciones por apoyo en peso propio | PASA | la suma de todos los nudos da la reacción de base, exacta |
| Leer la reacción vertical como F3 en un nudo del puente | **FALLA** | en los nudos que genera el Bridge Modeler la vertical es F1 (ejes locales 90, −90, 0) |
| Pila de dos columnas, suma de máximos | PASA con aviso | 3163 kN contra 2607: un 21 % de más, porque los máximos no son simultáneos |

Prueba: `tests_vivos/test_humo_vivo.py::test_regla_del_90_por_ciento_de_dos_camiones`.

## Carga posterior y carga viva sobre la sección compuesta

2026-12-21, sobre el recorrido de datos inventados de `tests_vivos/test_humo_viga_i.py` (una luz de 30 m, 5 vigas I).

| Nivel | Estado | Valor leído |
|---|---|---|
| Patrón permanente DC y DW con su caso | PASA | tipos 2 y 40 |
| Carga de superficie sobre una franja del tablero | PASA | reacción 405.00 kN; carga puesta 405.00 |
| Carga lineal junto a cada borde | PASA | reacción 360.00 kN; carga puesta 360.00 |
| Carga posterior como quinta etapa, sobre el grupo de la losa | PASA | la losa pasa de 0 a compresión y el fondo de la viga sube |
| Identificar un caso por etapas con `GetTypeOAPI_1` | **FALLA** | devuelve tipo 2 y subtipo 2, no el 16 de la enumeración |
| Salida paso a paso tras reiniciar CSiBridge | PASA con rodeo | la opción vuelve a «envolvente»; se fija y se lee en cada lectura |
| Caso móvil con la rigidez del final de las etapas | PASA | momentos por viga iguales a los del caso sin etapas (1e-6) |
| `File.Save` mientras otra sesión llama al mismo CSiBridge | **FALLA** | devolvió 1 una vez y el archivo sí se creó; no se repitió a solas |

En la viga de 40 m (fuera de este repositorio): reacción de la carga posterior igual a la puesta; en el fondo de la viga
interior, la tensión de esa etapa coincide con N/A + M·y/I de la sección compuesta dentro de 0.3 %, con las fuerzas leídas.
El momento del tablero que da el corte queda un 6.3 % por debajo del total, tanto en carga posterior como en carga viva: es
la parte que toman los tendones, que el corte no incluye.

## Combinaciones de servicio y diagnóstico

2026-12-21, en `tests_vivos/test_humo_viga_i.py` y sobre cinco modelos guardados.

| Nivel | Estado | Valor leído |
|---|---|---|
| Combinación lineal de un caso por etapas y 0.8 de carga viva | PASA | fondo de la viga, último paso: 11 621 kPa; suma a mano 11 621 |
| Definir una combinación con el modelo bloqueado | PASA | queda en memoria; no pide volver a analizar |
| Leer la combinación con la opción por defecto (envolvente) | **FALLA** | mezcla la viga sola de la etapa 1 con la carga viva: valor sin sentido físico |
| Etiquetas «Max Step» y «Min Step» de la combinación | **FALLA** | vienen cruzadas con los valores; se toma el mayor y el menor de cada par |
| `diagnosticar_modelo` en el modelo de la etapa 2 | PASA | avisa de cabezales a −2.4384 m, vehículos HL-93 de biblioteca y casos sin la regla del 90 % |
| `diagnosticar_modelo` en un modelo con tendones y sin etapas | PASA | avisa de pretensado sin caso por etapas |
| `diagnosticar_modelo` en el modelo completo por etapas | PASA | sin avisos |

## Pérdidas del tendón

2026-12-21, `07-perdidas-del-tendon.py` y su registro. Modelo de ensayo con el hormigón mil veces más rígido, para que el
acortamiento elástico no se mezcle; una luz de 30 m, un cable por viga. Fuerza por cable en siete estaciones contra la fórmula.

| Nivel | Estado | Diferencia máxima |
|---|---|---|
| Fricción sola, T₀·e^−(K·x + μ·α) | PASA | 0.53 % (en el anclaje; 0.15 % en el resto) |
| Hundimiento de cuña de 6 mm | PASA | 0.33 %; afecta a 21.6 m, como la fórmula |
| Fluencia, retracción y relajación declaradas | PASA | 0.53 %; se restan uniformes, tensión × área |
| Acortamiento elástico declarado | PASA con aviso | se resta igual: con el cable como elemento queda contado dos veces |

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

- Combinaciones que no sean suma lineal; combinaciones de combinaciones; factores de la Unidad II aplicados por el servidor.
- La regla del 90 % en más de dos luces o con luces desiguales; reacción simultánea de un apoyo de varios nudos.
- Tesado desde el final o desde los dos extremos; cuña que afecta a todo el cable.
- Carga posterior en tableros de vigas T; cargas de superficie o de línea en solo una parte de la longitud.
- Etapa 3: pérdidas que dependen del tiempo (fluencia y retracción calculadas, no declaradas); tendones no parabólicos;
  cartela entre viga y losa; más de una luz con tendones; fluencia y retracción en el tiempo; diafragmas en la viga I.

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

## Turno, foto y tablas (2026-12-24)

CSiBridge 27.1.0, una sola instancia. Modelo: una copia ya analizada de la viga I postensada de una luz (fuera de este
repositorio), con caso por etapas y casos móviles. Nada se guardó: la huella sha256 del archivo del modelo es la misma
antes y después de cada corrida. Los valores leídos y el contraste numérico están en el registro privado de la prueba,
fuera del repositorio.

| Qué | Estado | Qué enseña |
|---|---|---|
| Tomar y soltar el turno contra la instancia real | PASA | engancha por PID con `GetObjectProcess`; fija instancia y modelo |
| Abrir una copia con el turno | PASA | el modelo del turno pasa a ser el abierto; la llamada siguiente no se niega |
| Otra sesión con un lock escrito a mano | PASA | responde «ocupado según el lock escrito a mano…» y no hace ninguna llamada a CSiBridge |
| Modelo abierto distinto del esperado | PASA | responde «se esperaba … y el abierto es …» y no toma el turno |
| `exportar_tablas` | PASA con avisos | todas las tablas de definición con datos en menos de medio minuto; cinco devuelven 1 y quedan en el índice |
| `exportar_puente_json` | PASA | menos de un cuarto de minuto; la foto cumple el contrato y trae cortes, fuerzas, tensiones y tablas crudas |
| Lecturas que devuelven 1 | anotadas | `GetMPIsotropic` de un acero de armar; la lista de clases de vehículo no tiene lectura |

Contraste de la foto, dato por dato, contra las tablas del modelo volcadas en otra corrida y contra cuentas a mano:

| Dato | Contra qué | Resultado |
|---|---|---|
| Luz, número de vigas y ancho del tablero | tablas | igual |
| Voladizos más separaciones | suma a mano | igual al ancho |
| Área de la viga | cálculo por partes y tabla | igual |
| Tendones: número, área, tensión de gato y fricción | tabla | igual |
| Cota de apoyo y fondo de viga | tabla; rasante menos canto total | igual |
| Longitud de un cable | parábola, L + 8f²/(3L) | igual |
| Peso de vigas y losa (cómputos) | cuenta a mano y reacción del caso de peso propio | igual |
| Reacción de la carga posterior | carpeta y barandas, leídas de la foto | igual |
| Reacción al final de la etapa de vigas | volumen de vigas por peso específico | igual |
| Momento de peso propio en el centro | wL²/8 | **no coincide, y es correcto** |

El momento del corte es solo el del hormigón. Con los cables modelados como elementos, bajo peso propio toman fuerza,
que el hormigón equilibra en compresión; sumado ese axil por su brazo, el momento total queda a menos del 1 % de la
cuenta a mano. Quien use `fuerzas_tablero` para un momento total tiene que sumar el de los cables.

No probado en vivo: dos clientes MCP reales contra CSiBridge (se probó con el modelo simulado), `auto_start`, la foto de
un puente con pila, diafragmas, vigas T, peralte, eje curvo o combinaciones.

## Exportar IFC y DXF por el menú, bajo el turno (2026-12-24)

CSiBridge 27.1.0 a 96 ppp, con permiso de la persona para controlar la pantalla. Dos copias de trabajo (fuera de este
repositorio): una viga I postensada ya analizada y un puente de vigas T sin analizar. Las herramientas corren dentro del
hilo COM del servidor. Nada se guardó: la huella del archivo del modelo es la misma antes y después de cada corrida.

| Corrida | Estado | Qué enseña |
|---|---|---|
| IFC, primera vez | **FALLA, de forma segura** | el archivo se escribe, pero CSiBridge termina con un cuadro «<ruta> written out.» que no se conocía y deja abierto el diálogo de exportar. La herramienta canceló, lo anotó, no dejó nada abierto y la API siguió respondiendo |
| IFC, con ese aviso ya conocido | PASA | IFC 4 legible con `ifcopenshell`; trae vigas y losas, **no** los cables ni los apoyos |
| DXF inmediatamente después de un IFC | **FALLA, de forma segura** | «no se abrió el menú»: ningún diálogo abierto. **Causa sin determinar.** No fue otra sesión: los dos registros muestran que la siguiente tomó el turno cinco segundos después de que esta corrida lo soltara. Después la ventana apareció minimizada |
| DXF sola, con la ventana minimizada al empezar | PASA | la restaura sin activarla; contesta «No» a tomar capas de otro DXF y acepta las propuestas; solo salen las capas esperadas |
| IFC y DXF seguidos en el mismo proceso | PASA | sin reintento del menú; en este modelo el IFC terminó sin el cuadro «written out.» |

- `pywinauto` avisa «Revert to STA COM threading mode» por la salida de errores al cargarse dentro del hilo COM, y funciona.
- La exportación espera a que el teclado esté quieto: con la persona escribiendo, una corrida tardó casi tres minutos.
- El reintento del menú *File* y la negativa con la ventana deshabilitada no llegaron a ejercitarse en vivo: solo simulados.
- El turno hizo su trabajo dos veces más: negó la entrada mientras otra sesión tenía un lock de texto, y exportó del
  modelo que estaba abierto sin cambiarlo.

