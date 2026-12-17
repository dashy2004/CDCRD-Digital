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

## NO PROBADO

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
