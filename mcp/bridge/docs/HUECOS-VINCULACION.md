# Huecos de la vinculación de CSiBridge con Civil 3D, AutoCAD y Revit

Qué necesita la cadena, qué da la API de CSiBridge 27 y qué herramienta propia cubre lo que falta. Regla de trabajo: que
la API no traiga algo no es la respuesta final, es el inicio de una herramienta. Se busca en este orden:

1. **API** (`CSiAPIv1.dll`), también lo que se ve por reflexión y no está en el manual ([`oapi-catalog.json`](oapi-catalog.json)).
2. **Archivos** que el programa lee o escribe: tablas de la base de datos, texto del modelo, DXF, IFC, LandXML.
3. **Interfaz** automatizada, para lo que solo existe en menús.
4. **Reconstrucción** desde los datos con código propio (`ezdxf`, `ifcopenshell`, API de Revit).

Toda herramienta es determinista, corre sin internet y sin asistente, y se prueba contra el programa y contra una cuenta a mano.

Estado: **[H]** probado en vivo en CSiBridge 27.1.0 · **[S]** probado solo con el modelo simulado · **[T]** existe en la
biblioteca de tipos, sin probar · **[X]** probado y no hace lo que dice · **[—]** sin empezar.

## Tabla

| # | Qué necesita la vinculación | Qué da la API | Vía | Herramienta propia | Estado |
|---|---|---|---|---|---|
| 1 | Que dos sesiones no usen a la vez la única instancia | Nada: cualquiera se engancha con `GetObject` | — | `turno.py` y `tomar_turno`, `soltar_turno`, `estado_turno` | [H] tomar, soltar, engancharse por PID y respetar un lock ajeno; [S] dos clientes a la vez, cola, caducidad |
| 2 | No arrancar una segunda instancia | `ApplicationStart` existe y arranca otra | 1 | El servidor no la expone; solo arranca con `auto_start`, turno y cero instancias | [S] |
| 3 | Engancharse a una instancia concreta | `cHelper.GetObjectProcess(typeName, pid)`, fuera del manual | 1 | `Bridge._conectar` | [H] |
| 4 | Trabajar sin CSiBridge abierto | Lecturas sueltas, unas cuarenta | 1 y 2 | `exportar_puente_json` → [`puente.json`](../../../puentes/contrato-puente/README.md) | [H] una luz de vigas I postensada: la foto cumple el contrato y sus datos coinciden con las tablas y con la cuenta a mano; [S] pilas, diafragmas, vigas T, combinaciones |
| 5 | Todas las tablas del modelo en disco | `GetAllTables`, `GetTableForDisplayArray` | 2 | `exportar_tablas` | [H] todas las tablas de definición con datos, en menos de medio minuto; cinco devuelven 1 |
| 6 | Contorno real de la sección del tablero y de las vigas | Sin lectura directa | 2 | Tabla `Frame Section Properties 06 - Polygon Data` → `tableros[].contornos` | [H] un polígono para la losa y uno por viga |
| 7 | Módulos resistentes, desfase del tablero respecto al eje | `GetSectProps` da un solo módulo | 2 | Tablas `Frame Section Properties 01` y `Bridge Section Definitions 09` | [H] |
| 8 | Cómputos de hormigón y de acero de tendones | Nada | 4 | `python -m puente_json computos` | [H] el peso de vigas y losa da la reacción de peso propio del modelo |
| 9 | Saber qué cambió entre dos versiones de un modelo | Nada | 4 | `python -m puente_json comparar`; para tablas, dos carpetas de `exportar_tablas` | fotos: probado con datos inventados; tablas: [—] |
| 10 | Saber si la foto sigue al día | Nada | 4 | Huella sha256 del `.bdb` en la foto; `python -m puente_json al-dia` | probado con archivos |
| 11 | Exportar DXF del modelo | `cFile.ExportFile` solo admite tablas y texto | 3 o 4 | `exportar_dxf`, por menú y bajo el turno; para planos acotados, `ezdxf` desde la foto (otra rama) | [H] bajo el turno, sola y a continuación de un IFC en el mismo proceso |
| 12 | Exportar IFC | No | 3 o 4 | `exportar_ifc`, por menú y bajo el turno | [H] bajo el turno, en dos modelos; el IFC trae vigas, losas y columnas, pero no cables ni apoyos |
| 13 | Vistas y capturas | Solo `RefreshView` y `RefreshWindow` | 3 | Captura de la ventana por Win32 | en curso, en otra rama |
| 14 | Gráfico de una sección | `cBridgeDesignCallBack.ExportSectionDesignerGraphics` | 1 | Probarla; si no sirve, dibujar desde `contornos` | [T] |
| 15 | Eje curvo, rasante y peralte desde Civil 3D | `SetHorizontalLayoutData`, `SetVerticalLayoutData`, `cBMSuperelevationAssign` | 1 | Conversor `eje-puente` (otra rama); la foto ya devuelve los tramos tal como quedan | recto [H]; en curva, escrito y analizado en vivo en otra rama, con el defecto de lectura de la fila 24 |
| 16 | Leer un peralte que no sea cero | `GetOption`, `GetConstant`, `GetUser` | 1 | La foto lo deja en `no_leido` hasta comprobar la codificación | [T] |
| 17 | Puente en Revit | No hay complemento instalado | 4 | Revit lee `puente.json` (otra rama) | en curso |
| 18 | Lista de clases de vehículo | `VehicleClass.GetNameList` pide un argumento sin documentar | 1 o 2 | Tabla de asignación de carriles, como ya hace el caso móvil | [—]; la foto lo anota en `no_leido` |
| 19 | Separación de las vigas T | Sin lectura | 2 | Tabla de la sección | [—] |
| 20 | Diámetro de vaina, tipo de adherencia | Solo en tabla | 2 | `extra.tablas_csibridge` de la foto | [H] |
| 21 | Evaluación de carga (rating) | `cBridgeDesignRequest`, `cBridgeDesign` | 1 | — | [T] |
| 22 | Esfuerzos de la subestructura | `FrameForce` y otras de `Results` | 1 | — | [—] |
| 23 | Medidas de aparatos de apoyo, estribos, zapatas, barandas, extremos de viga | No están en el modelo | — | Complemento de quien dibuja | fuera del modelo |
| 24 | Leer de vuelta la geometría de un eje curvo | `GetLayoutLineAtStations` y `GetDiscretizedLayoutLine` dan X e Y equivocadas en el tramo que sigue a un arco definido por radio (tipos de tramo 7 y 8); con un solo arco ya ocurre. El puente generado queda bien: falla la lectura | 1 | Escribir los arcos por rumbo final (tipos 5 y 6), que leen y generan igual; o comprobar el eje con la integración propia, no con esa lectura | [X] visto en vivo en otra rama, CSiBridge 27.1.0; el tipo 6 (a la izquierda) sin probar. Mientras tanto, `eje.puntos[]` no entra en la foto |

## Lo aprendido al cubrirlos

- **La segunda vía rinde mucho.** Lo que la API no lee directo casi siempre está en una tabla: contornos, módulos,
  desfases, dirección de apoyos. `Lector.tabla` en [`foto.py`](../src/foto.py) lo vuelve una línea.
- **Las lecturas no siguen a las escrituras.** `GetHorizontalLayoutData` devuelve una lista de textos que la escritura no
  pide; `GetVerticalLayoutData` devuelve la cota dos veces (local y global). Las formas están en `tests/foto_falso.py`.
- **Una lectura que no aplica devuelve 1**, no un valor vacío: `GetMPIsotropic` en un acero de armar, `GetUser` de un
  peralte sin tabla, cinco tablas de cargas. Por eso la foto anota lo que falla en vez de detenerse.
- **Un turno que no se hace cumplir no es un turno.** El lock de texto lo tomó una sesión sin prioridad y la instancia
  cambió de proceso mientras otras la daban por abierta. El mutex lo hace cumplir sin depender de que cada sesión se acuerde.
