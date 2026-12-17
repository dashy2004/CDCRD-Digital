# Herramientas pendientes

Nada de esta lista está expuesto en el servidor. Para entrar necesita una prueba viva con lectura de vuelta, pruebas con COM
simulado y su fila en [`pruebas-vivas/BITACORA.md`](pruebas-vivas/BITACORA.md).

Hecho en la etapa 3 y ya en el servidor: sección de viga I, tablero de vigas I, tendón parabólico, copia de tendones, grupos de
etapa, losa fresca, caso por etapas, y fuerzas y tensiones por viga.

| Orden | Herramienta | Interfaz | Qué falta comprobar |
|---|---|---|---|
| 1 | Carga posterior y carga viva sobre la sección compuesta | `cBMLoadAssignArea`, `cCaseMovingLoad.SetInitialCase` | Que el caso móvil parta de la rigidez final de las etapas; suma de tensiones |
| 2 | Informe de interpretación | lo ya hecho | Valores esperados contra leídos, con capturas; qué cumple y qué no |
| 3 | Cargas HS20-44 y HS25-44 | `cBMVehicle.SetFloatingAxleLoadData` | `src/cargas_std.py` preparado. Falta el vehículo; impacto sin cotejar con la norma |
| 4 | Dos camiones al 90 % más carril al 90 % (Unidad II, Art. 69) | `cCaseMovingLoad` | Momento negativo sobre pilas y reacción de pilas interiores |
| 5 | Reacciones por apoyo con carga móvil | `Results.JointReact` | Nudos de apoyo correctos y suma contra líneas de influencia |
| 6 | Materiales | `cPropMaterial` | Hormigón y torón con sus datos; hoy se crean por la API directa |
| 7 | Pérdidas diferidas y cuñas | `cBMPrestressTendonAssign` | Fuerza tras cuñas contra cálculo a mano; fluencia y retracción en el tiempo |
| 8 | Sección de viga dibujada | `cPropFrame.SetSDSection` | Viga que no cabe en la forma paramétrica |
| 9 | Tendones como carga | `SetGeneralParameters` | Por qué devuelve 1 en las copias |
| 10 | Eje curvo, rasante y peralte | `cBMLayoutLine`, `cBMSuperelevationAssign` | Codificación de tramos y coordenadas |
| 11 | Diseño y evaluación de carga | `cBridgeDesignRequest`, `cBridgeDesign` | Peticiones, norma y lectura de resultados |
| 12 | Viento, temperatura y otras cargas | `cBMLoadAssign*` | Asignación y resultante |
| 13 | Resortes de cimentación | `cBMFoundationSpring` | Unidades y efecto en la reacción |

Se decidió no exponer una llamada genérica a cualquier método: la API devuelve 0 en escrituras que no guarda, y una llamada
genérica no puede leer de vuelta lo escrito.
