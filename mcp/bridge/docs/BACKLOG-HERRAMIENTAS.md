# Herramientas pendientes

Nada de esta lista está expuesto en el servidor. Para entrar necesita una prueba viva con lectura de vuelta, pruebas con COM
simulado y su fila en [`pruebas-vivas/BITACORA.md`](pruebas-vivas/BITACORA.md).

Orden de la etapa 3, pensado para contrastar una viga I postensada de 40 m. "Preparado" es código o guion escrito sin prueba viva.

| Orden | Herramienta | Interfaz | Estado y qué falta comprobar |
|---|---|---|---|
| 1 | Fuerzas y tensiones por viga | `Results.BASConcTBeamResult`, `Results.BASPrecastCompResult` | Guion `06-por-viga.py` preparado. Suma de vigas contra total; σ = N/A + M·y/I |
| 2 | Tablero de viga I, también con sección dibujada | `cBMDeckSectionPrecastConcreteIGirder` | Área y peso a mano |
| 3 | Tendones | `cBMPrestressTendonAssign` | Trazado, fuerza tras la fricción, hundimiento de cuñas |
| 4 | Etapas constructivas | `cBMStagedConstructionGroup` | Viga sola, losa fresca, sección compuesta |
| 5 | Cargas HS20-44 y HS25-44 | `cBMVehicle.SetFloatingAxleLoadData` | `src/cargas_std.py` preparado y contrastado con otro cálculo. Falta el vehículo; impacto sin cotejar con la norma |
| 6 | Reacciones por apoyo con carga móvil | `Results.JointReact` | Nudos de apoyo correctos y suma contra líneas de influencia |
| 7 | Dos camiones al 90 % más carril al 90 % (Unidad II, Art. 69) | `cCaseMovingLoad` | Momento negativo sobre pilas y reacción de pilas interiores |
| 8 | Informe de interpretación | lo anterior | Valores esperados contra leídos, con capturas |
| 9 | Eje curvo, rasante y peralte | `cBMLayoutLine`, `cBMSuperelevationAssign` | Codificación de tramos y coordenadas |
| 10 | Diseño y evaluación de carga | `cBridgeDesignRequest`, `cBridgeDesign` | Peticiones, norma y lectura de resultados |
| 11 | Viento, temperatura y otras cargas | `cBMLoadAssign*` | Asignación y resultante |
| 12 | Resortes de cimentación | `cBMFoundationSpring` | Unidades y efecto en la reacción |

Se decidió no exponer una llamada genérica a cualquier método: la API devuelve 0 en escrituras que no guarda, y una llamada
genérica no puede leer de vuelta lo escrito.
