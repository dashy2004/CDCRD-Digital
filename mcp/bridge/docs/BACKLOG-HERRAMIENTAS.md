# Herramientas pendientes

Nada de esta lista está expuesto en el servidor. Para entrar necesita una prueba viva con lectura de vuelta, pruebas con COM
simulado y su fila en [`pruebas-vivas/BITACORA.md`](pruebas-vivas/BITACORA.md).

Hecho y ya en el servidor: etapa 3 (sección de viga I, tablero de vigas I, tendón parabólico, copia de tendones, grupos de
etapa, losa fresca, caso por etapas, fuerzas y tensiones por viga) y, desde el 2026-12-21, la regla del 90 % de dos camiones,
la carga posterior de superficie y de línea, la carga viva con la rigidez del final de las etapas, las reacciones por apoyo, las combinaciones lineales y el diagnóstico.

| Orden | Herramienta | Interfaz | Qué falta comprobar |
|---|---|---|---|
| 1 | Informe de interpretación genérico | lo ya hecho | Hoy es un guion para una viga concreta, fuera del repositorio. Falta la herramienta, los límites de tensión de la Unidad II y las capturas |
| 2 | Pérdidas diferidas aplicadas y en el tiempo | caso por etapas con duración | Fluencia y retracción calculadas por el programa; efecto en servicio |
| 3 | Sección maciza en el apoyo, cortante y flechas | `cBMVariationAssign`, `Results` | Variación del alma; cortante con la componente vertical del tendón |
| 4 | Reacción simultánea de un apoyo de varios nudos | cortes de sección o grupos | Pila de varias columnas y estribos con carga móvil |
| 5 | Diafragmas en la viga I | `cBMDiaphragm` | Cómo cambian el reparto entre vigas |
| 6 | Combinaciones con los factores del reglamento | `cCombo` | Tabla de la Unidad II, Art. 57, leída del PDF y citada |
| 7 | Cargas HS20-44 y HS25-44 | `cBMVehicle.SetFloatingAxleLoadData` | `src/cargas_std.py` preparado. Falta el vehículo; impacto sin cotejar con la norma |
| 8 | Materiales | `cPropMaterial` | Hormigón y torón con sus datos; hoy se crean por la API directa |
| 9 | Sección de viga dibujada | `cPropFrame.SetSDSection` | Viga que no cabe en la forma paramétrica |
| 10 | Tendones como carga | `SetGeneralParameters` | Por qué devuelve 1 en las copias |
| 11 | Eje curvo, rasante y peralte | `cBMLayoutLine`, `cBMSuperelevationAssign` | Codificación de tramos y coordenadas |
| 12 | Diseño y evaluación de carga | `cBridgeDesignRequest`, `cBridgeDesign` | Peticiones, norma y lectura de resultados |
| 13 | Viento, temperatura y otras cargas | `cBMLoadAssign*` | Asignación y resultante |
| 14 | Resortes de cimentación | `cBMFoundationSpring` | Unidades y efecto en la reacción |

Se decidió no exponer una llamada genérica a cualquier método: la API devuelve 0 en escrituras que no guarda, y una llamada
genérica no puede leer de vuelta lo escrito.
