# Herramientas pendientes

Nada de esta lista está expuesto en el servidor. Para entrar necesita una prueba viva con lectura de vuelta, pruebas con COM
simulado y su fila en [`pruebas-vivas/BITACORA.md`](pruebas-vivas/BITACORA.md).

Hecho y ya en el servidor: etapa 3 (sección de viga I, tablero de vigas I, tendón parabólico, copia de tendones, grupos de
etapa, losa fresca, caso por etapas, fuerzas y tensiones por viga) y, desde el 2026-12-21, la regla del 90 % de dos camiones,
la carga posterior de superficie y de línea, y la carga viva con la rigidez del final de las etapas.

| Orden | Herramienta | Interfaz | Qué falta comprobar |
|---|---|---|---|
| 1 | Reacciones por apoyo con carga móvil | `Results.JointReact` | Nudos de apoyo correctos; reacción de pila con la regla del 90 % contra 2606.8 kN |
| 2 | Informe de interpretación | lo ya hecho | Valores esperados contra leídos, con capturas; qué cumple y qué no |
| 3 | Pérdidas diferidas y cuñas | `cBMPrestressTendonAssign` | Fuerza tras cuñas contra cálculo a mano; fluencia y retracción en el tiempo |
| 4 | Combinaciones de servicio y resistencia | `cCombo` | Suma de etapas y envolvente móvil con los factores de la Unidad II, Art. 57 |
| 5 | Cargas HS20-44 y HS25-44 | `cBMVehicle.SetFloatingAxleLoadData` | `src/cargas_std.py` preparado. Falta el vehículo; impacto sin cotejar con la norma |
| 6 | Materiales | `cPropMaterial` | Hormigón y torón con sus datos; hoy se crean por la API directa |
| 7 | Sección maciza en el apoyo, cortante y flechas | `cBMVariationAssign`, `Results` | Variación del alma; cortante con la componente vertical del tendón |
| 8 | Sección de viga dibujada | `cPropFrame.SetSDSection` | Viga que no cabe en la forma paramétrica |
| 9 | Tendones como carga | `SetGeneralParameters` | Por qué devuelve 1 en las copias |
| 10 | Eje curvo, rasante y peralte | `cBMLayoutLine`, `cBMSuperelevationAssign` | Codificación de tramos y coordenadas |
| 11 | Diseño y evaluación de carga | `cBridgeDesignRequest`, `cBridgeDesign` | Peticiones, norma y lectura de resultados |
| 12 | Viento, temperatura y otras cargas | `cBMLoadAssign*` | Asignación y resultante |
| 13 | Resortes de cimentación | `cBMFoundationSpring` | Unidades y efecto en la reacción |

Se decidió no exponer una llamada genérica a cualquier método: la API devuelve 0 en escrituras que no guarda, y una llamada
genérica no puede leer de vuelta lo escrito.
