# Herramientas pendientes

Nada de esta lista está expuesto en el servidor. Para entrar necesita una prueba viva con lectura de vuelta, pruebas con COM
simulado y su fila en [`pruebas-vivas/BITACORA.md`](pruebas-vivas/BITACORA.md).

Hecho en la etapa 3 y ya en el servidor: sección de viga I, tablero de vigas I, tendón parabólico, copia de tendones, grupos de
etapa, losa fresca, caso por etapas, y fuerzas y tensiones por viga.

| Orden | Herramienta | Interfaz | Estado y qué falta comprobar |
|---|---|---|---|
| 1 | Dos camiones al 90 % más carril al 90 % (Unidad II, Art. 69) | `cBMVehicle.SetUsage` | **Escrito, sin prueba viva.** Que el momento sobre la pila suba al valor calculado y el del vano no cambie |
| 2 | Carga viva sobre la sección compuesta | `cCaseMovingLoad.SetInitialCase` | **Escrito, sin prueba viva.** Que el caso móvil use la rigidez del final de las etapas |
| 3 | Carga posterior (carpeta y barandas) | `cBMLoadDistributionArea`, `cBMLoadDistributionLine`, `cBMLoadAssign*` | Sin código. A qué objetos llega la carga, resultante y etapa en que se aplica |
| 4 | Informe de interpretación | lo ya hecho | Valores esperados contra leídos, con capturas; qué cumple y qué no |
| 5 | Cargas HS20-44 y HS25-44 | `cBMVehicle.SetFloatingAxleLoadData` | `src/cargas_std.py` preparado. Falta el vehículo; impacto sin cotejar con la norma |
| 6 | Reacciones por apoyo con carga móvil | `Results.JointReact` | Nudos de apoyo correctos y suma contra líneas de influencia |
| 7 | Materiales | `cPropMaterial` | Hormigón y torón con sus datos; hoy se crean por la API directa |
| 8 | Pérdidas diferidas y cuñas | `cBMPrestressTendonAssign` | Fuerza tras cuñas contra cálculo a mano; fluencia y retracción en el tiempo |
| 9 | Sección de viga dibujada | `cPropFrame.SetSDSection` | Viga que no cabe en la forma paramétrica |
| 10 | Tendones como carga | `SetGeneralParameters` | Por qué devuelve 1 en las copias |
| 11 | Eje curvo, rasante y peralte | `cBMLayoutLine`, `cBMSuperelevationAssign` | Codificación de tramos y coordenadas |
| 12 | Diseño y evaluación de carga | `cBridgeDesignRequest`, `cBridgeDesign` | Peticiones, norma y lectura de resultados |
| 13 | Viento, temperatura y otras cargas | `cBMLoadAssign*` | Asignación y resultante |
| 14 | Resortes de cimentación | `cBMFoundationSpring` | Unidades y efecto en la reacción |

Se decidió no exponer una llamada genérica a cualquier método: la API devuelve 0 en escrituras que no guarda, y una llamada
genérica no puede leer de vuelta lo escrito.
