# CSiBridge MCP (etapa 3, v0.7.0)

Servidor MCP para CSiBridge 27 por COM. Se conecta al CSiBridge que ya esté abierto: no arranca otro ni lo cierra.
CSiBridge admite una sola instancia y un solo modelo abierto, así que **toda herramienta exige el turno** (ver Turno).

## Registrar

Desde la raíz del repositorio, en PowerShell, una sola vez:

```powershell
claude mcp add --scope user csibridge '--' python (Resolve-Path mcp\bridge\src\server.py).Path
```

Las comillas de `'--'` hacen falta: sin ellas PowerShell puede tragarse el separador. Dependencias en `requirements.txt`.

## Qué hace

| Grupo | Herramientas |
|---|---|
| Turno | `estado_turno`, `tomar_turno`, `soltar_turno` |
| Foto para trabajar sin CSiBridge | `exportar_puente_json`, `exportar_tablas` |
| Exportar por el menú (controlan la pantalla) | `exportar_ifc`, `exportar_dxf` |
| Modelo | `get_model_info`, `get_units`, `set_units`, `guardar_copia`, `abrir_modelo`, `desbloquear_modelo`, `desconectar` |
| Lectura | `get_points`, `get_frames`, `list_tables`, `get_table_data`, `listar_puente`, `perfil_carga` |
| Definiciones | `crear_eje`, `crear_tablero_vigas_t`, `crear_apoyo`, `crear_estribo`, `crear_pila`, `crear_diafragma` |
| Puente | `crear_puente`, `agregar_diafragma`, `actualizar_puente` |
| Carga viva | `crear_carril`, `crear_vehiculo`, `crear_vehiculo_dos_camiones`, `crear_caso_movil`, `crear_caso_movil_sobre_etapas` |
| Carga permanente | `crear_patron_carga_permanente`, `cargar_tablero_superficie`, `cargar_tablero_linea` |
| Viga I prefabricada | `crear_seccion_viga_i`, `crear_tablero_vigas_i` |
| Postensado | `crear_patron_pretensado`, `crear_tendon_parabolico`, `copiar_tendon_a_las_demas_vigas` |
| Etapas | `crear_grupo_etapa`, `cargar_losa_fresca`, `crear_caso_por_etapas` |
| Combinaciones y revisión | `crear_combinacion`, `diagnosticar_modelo` |
| Resultados | `analizar`, `leer_reaccion_base`, `leer_fuerzas_tablero`, `leer_fuerzas_por_viga`, `leer_tensiones_viga`, `leer_reacciones_apoyo` |

Orden habitual: definiciones → `crear_puente` → `agregar_diafragma` → `actualizar_puente` → carriles, vehículos y caso →
`analizar` → resultados. Materiales y secciones de barra deben existir ya en el modelo.

Viga I postensada por etapas: `crear_seccion_viga_i` → `crear_tablero_vigas_i` → eje, apoyos, estribo y `crear_puente` →
`crear_patron_pretensado` → un `crear_tendon_parabolico` por cable y `copiar_tendon_a_las_demas_vigas` →
`crear_grupo_etapa` (vigas con apoyos, tendones, losa) → `actualizar_puente` → `cargar_losa_fresca` →
`crear_caso_por_etapas` → `analizar` → `leer_tensiones_viga`, que da un valor por etapa. La carga posterior se define antes
de `actualizar_puente` y se aplica en una etapa más; la carga viva va en un caso móvil aparte.

## Turno

Cada sesión arranca su propio proceso de este servidor y todos se enganchan a la misma instancia de CSiBridge. Para que
dos sesiones no se pisen, el servidor hace cumplir un turno en cada llamada:

- **Antes de nada:** `tomar_turno(sesion, para, minutos_sin_uso=20, modelo_esperado="")`. **Al terminar:** `soltar_turno()`.
  `estado_turno()` dice quién lo tiene, quién espera y cuántas instancias hay, sin necesitar turno ni tocar CSiBridge.
- Sin turno, cualquier otra herramienta, también de lectura, responde «ocupado por X desde hh:mm» y no llega a CSiBridge.
- El turno es un mutex de Windows con nombre: no se puede fingir ni olvidar. Si el proceso muere, Windows lo suelta.
- El dueño, el PID de CSiBridge, el modelo y el último uso quedan en `C:\Documentos\AIQ-CSiBridge\_turno\csibridge.lock.json`.
  Ese archivo solo vale con el mutex tomado. `turno.log` guarda quién lo tomó, lo soltó o fue rechazado.
- Hay cola por orden de llegada: quien pide con el turno ocupado queda apuntado y debe volver a llamar; el puesto se pierde
  a los 10 minutos sin pedir. **Nadie roba un turno:** caduca solo, cuando su dueño pasa `minutos_sin_uso` sin llamadas y
  sin ninguna en curso.
- Cada llamada comprueba además que la instancia viva es la del turno (PID y hora de arranque), que es la única y que el
  modelo abierto es el del turno. Si alguien cambió el modelo por fuera, la llamada se niega y lo dice. Abrir, guardar copia
  o analizar con este servidor actualiza el modelo del turno.
- El servidor se engancha por PID y **nunca arranca una segunda instancia**. Con `auto_start` solo arranca una si no hay
  ninguna y tiene el turno; ese camino no está probado en vivo.
- Si se fija la variable de entorno `CSIBRIDGE_LOCK_MANUAL` con la ruta de un lock de texto, el servidor lo respeta
  mientras exista (no toma el turno) y, cuando el turno es suyo, lo escribe y lo borra él.
- Un guion que use `Bridge` directamente pasa por las mismas comprobaciones. Sin servidor: `python src\turno.py estado`.
- Límite: un programa que hable con CSiBridge por COM **sin** este código no pasa por el turno. No se puede impedir desde
  aquí; sí se detecta: la siguiente llamada con turno verá otro modelo u otra instancia y se negará.

## Foto del modelo

`exportar_puente_json(puente, ruta)` escribe un `puente.json` ([contrato](../../puentes/contrato-puente/README.md)) para que
planos, Revit, memoria y cómputos trabajen sin CSiBridge abierto. Solo lee; lo que no puede leer va en `null` y en
`no_leido`; no escribe una foto que no cumpla el contrato. `exportar_tablas(carpeta)` vuelca las tablas de definición del
modelo a CSV con un índice y la huella del archivo. Las dos escriben solo rutas nuevas dentro de la carpeta segura.

## Exportar IFC y DXF por el menú

La API no exporta ninguno de los dos: `cFile.ExportFile` solo da tablas y texto. `exportar_ifc(ruta)` y
`exportar_dxf(ruta, vista)` lo hacen por *File > Export*, enviando clics a la ventana de CSiBridge y contestando sus
diálogos (`exportar_menu.py`, `ventana.py`). **Controlan la pantalla: úselas solo con el permiso de la persona.**

- Piden lo mismo que cualquier herramienta, **antes del primer clic**: el turno, la instancia del turno (la ventana debe
  ser de ese PID) y el modelo del turno. Además el modelo debe ser una copia de la carpeta segura y la salida, una ruta
  nueva dentro de ella.
- Esperan a que nadie use el teclado, porque los diálogos modales lo toman.
- DXF: contestan «No» a tomar capas de otro archivo y aceptan las capas propuestas. IFC: modelo entero, IFC 4.
- Nunca sobrescriben. Un aviso inesperado se cancela («No» o «Cancel», nunca «Yes» ni «OK»), se anota en `dialogos` y la
  herramienta se detiene. Terminar con un diálogo abierto es un fallo.
- No guardan el modelo, y lo comprueban: la huella del archivo debe ser la misma antes y después.
- Las posiciones de menú son las de CSiBridge 27 a 96 ppp (100 %). En otra versión, idioma o escala se detienen en vez
  de pulsar a ciegas.
- El DXF es geometría de análisis (los cables salen rectos): no sustituye a un plano.
- Necesitan `pywin32` y `pywinauto`; para leer lo exportado, `ifcopenshell` y `ezdxf`. Se importan al usarlas.

Por línea de comandos pasan por el mismo turno:

```powershell
python mcp\bridge\src\exportar_menu.py dxf --salida C:\Documentos\AIQ-CSiBridge\exportar\puente.dxf --sesion "quien lo pide"
```

## Reglas

- Solo escribe si el modelo abierto está en `C:\Documentos\AIQ-CSiBridge\`, sin bloquear y en kN, m.
- Nunca sobrescribe un archivo ni una definición. `analizar` pide siempre una ruta nueva.
- `abrir_modelo` cambia el modelo que está en pantalla y pierde lo no guardado. Si ese modelo no es de la carpeta segura, se niega
  salvo con `reemplazar=True`.
- `desbloquear_modelo` borra los resultados del archivo abierto.
- Toda escritura comprueba el código de retorno y casi todas leen el dato de vuelta.
- Si algo falla a mitad de una creación, el error dice qué quedó a medias. No hay herramienta de borrado: reabra la copia sin guardar.
- El perfil de carga viva es obligatorio. `MOPC-U2` está **pendiente de confirmar con la DGRS** (vigencia y factor 1.6).
- Los anchos de rueda (1.8 m) y de carga de carril (3.0 m) salen del perfil, salvo que se den otros.
- En puentes continuos, cree `crear_vehiculo_dos_camiones` **antes** que el caso móvil: es el 90 % de dos camiones más el 90 %
  del carril (Unidad II, Art. 69). Sin él, en dos luces de 25 m el momento negativo sobre la pila queda un 29 % corto y la
  reacción de la pila un 12 %; `crear_caso_movil` lo incluye si existe y avisa si falta.
- La carga posterior entra como carga del objeto de puente: después de `cargar_tablero_superficie` o `cargar_tablero_linea`
  hay que llamar a `actualizar_puente`. En un caso por etapas se carga sobre el grupo de la losa, en una etapa posterior a ella.
- El reparto de la carga entre vigas lo hace el modelo: no es el reparto uniforme de un cálculo a mano.
- Para reacciones con carga móvil use `leer_reacciones_apoyo`. Da cada nudo de apoyo por separado; sumar los máximos de
  varios nudos sobrestima el total (21 % en una pila de dos columnas). Una pila de una columna es exacta.
- En el tendón, no declare la pérdida por acortamiento elástico: el análisis ya la calcula.
- `crear_combinacion` no pone factores de ningún reglamento: los da quien llama. En una combinación con un caso por etapas, el
  estado de servicio es el **último paso**; los anteriores suman la carga viva a etapas de construcción.
- `diagnosticar_modelo` solo lee. Avisa de trampas conocidas; que no dé avisos no prueba que el modelo esté bien.

- La fuerza de un tendón no es la del gato: descuente la fricción y lea el resto con `leer_fuerzas_por_viga`. Modelado como
  elemento, el cable pierde además del 4 al 10 % por acortamiento del hormigón.
- μ, K y el hundimiento de cuña del tendón son obligatorios: los valores por defecto de CSiBridge no son los de ninguna memoria.
- `cargar_losa_fresca` escribe en el modelo enlazado: después de `actualizar_puente` hay que repetirla.
- Sin etapas, CSiBridge aplica todo a la sección compuesta y reparte mal las tensiones entre viga y losa.
- Límites de las herramientas de viga I: una luz para los tendones, eje horizontal y según X, tablero constante, sin cartela
  entre viga y losa. Fuera de eso se niegan.

## Pruebas

```powershell
python -m pytest mcp/bridge/tests
```

Usan COM simulado y no equivalen a una verificación viva. El recorrido vivo es opcional y cambia el modelo abierto durante
medio minuto (lo reabre al terminar). Hay dos: el puente de vigas T con carga móvil y la viga I postensada por etapas.

```powershell
python -m pytest mcp/bridge/tests_vivos -m vivo -s
```

## Documentos

- [`docs/OAPI-BRIDGE-real.md`](docs/OAPI-BRIDGE-real.md): la API por áreas, qué funciona y qué no.
- [`docs/pruebas-vivas/BITACORA.md`](docs/pruebas-vivas/BITACORA.md): resultados PASA, FALLA y NO PROBADO.
- [`docs/BACKLOG-HERRAMIENTAS.md`](docs/BACKLOG-HERRAMIENTAS.md): lo que falta, por prioridad.
- [`docs/HUECOS-VINCULACION.md`](docs/HUECOS-VINCULACION.md): qué pide la vinculación con Civil 3D, AutoCAD y Revit, qué da la API y qué herramienta propia lo cubre.
- `docs/oapi-catalog.json`: 4832 firmas de la API instalada.
- `src/cargas_std.py`: cargas HS20-44 y HS25-44, todavía sin herramienta.

Regenerar el catálogo (PowerShell 7):

```powershell
pwsh mcp\bridge\tools\exportar_firmas.ps1 -Dll "C:\Program Files\Computers and Structures\CSiBridge 27\CSiAPIv1.dll" -Salida firmas.json
```

```powershell
python mcp\bridge\tools\build_bridge_catalog.py firmas.json mcp\bridge\src\server.py mcp\bridge\docs\oapi-catalog.json
```
