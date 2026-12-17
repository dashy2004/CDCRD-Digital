# Herramientas pendientes

Nada de esta lista está expuesto en el servidor. Para entrar necesita una prueba viva con lectura de vuelta, pruebas con COM
simulado y su fila en [`pruebas-vivas/BITACORA.md`](pruebas-vivas/BITACORA.md).

| Prioridad | Herramienta | Interfaz | Qué falta comprobar |
|---|---|---|---|
| 1 | Reacciones por apoyo con carga móvil | `Results.JointReact` | nudos de apoyo correctos y suma contra líneas de influencia |
| 2 | Tablero de vigas preesforzadas | `cBMDeckSectionPrecastConcreteIGirder` | sección de viga, losa y peso a mano |
| 3 | Tendones | `cBMPrestressTendonAssign` | trazado, fuerza y pérdidas contra cálculo a mano |
| 4 | Eje curvo, rasante y peralte | `cBMLayoutLine`, `cBMSuperelevationAssign` | codificación de tramos y coordenadas |
| 5 | Etapas constructivas | `cBMStagedConstructionGroup` | grupos y caso por etapas |
| 6 | Diseño y evaluación de carga | `cBridgeDesignRequest`, `cBridgeDesign` | peticiones, norma y lectura de resultados |
| 7 | Viento, temperatura y otras cargas | `cBMLoadAssign*` | asignación y resultante |
| 8 | Resortes de cimentación | `cBMFoundationSpring` | unidades y efecto en la reacción |
| 9 | Carga viva de la biblioteca de CSI | `cBMVehicle` | importación desde una herramienta y trazabilidad del vehículo |

Se decidió no exponer una llamada genérica a cualquier método: la API devuelve 0 en escrituras que no guarda, y una llamada
genérica no puede leer de vuelta lo escrito.
