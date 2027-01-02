# AutoRebar MCP (`autorebar`)

Servidor MCP para manejar **AutoRebar 2027 v3.5** (extensión de AutoCAD de Paolo Locatelli para
dibujar y despiezar acero de refuerzo) desde un asistente: crear barras, estribos y marcas,
editarlas, sacar la planilla de despiece, leer cantidades y pesos y exportarlos.

Probado el 1-ene-2027 contra AutoCAD 2027 (R26.0) con AutoRebar **sin activar** (versión gratuita).

## Cómo funciona

AutoRebar no publica API, LISP ni .NET. El servidor usa solo vías públicas:

| Para | Vía |
|---|---|
| Lanzar comandos | ActiveX de AutoCAD: `AcadDocument.PostCommand` con el comando y sus respuestas, como si se teclearan |
| Saber qué contestó AutoCAD | `LOGFILEMODE`: la línea de comandos copiada a un `.log` |
| Señalar un objeto en un aviso `Select ...` | `(handent "HANDLE")` tecleado en el aviso |
| Rellenar los formularios (Edit, arSettings) | Accesibilidad de Windows (UI Automation), sin foco ni ratón: [`src/formulario.ps1`](src/formulario.ps1) |
| Leer barras y marcas | `GetXData` sobre entidades normales (polilíneas y líneas) |
| Cantidades y pesos oficiales | El CSV del comando `BarList` |

No se carga ni se llama `areb.dll`. La lista completa de comandos, con la vía de cada uno y lo que
no se pudo automatizar, está en [docs/COMANDOS.md](docs/COMANDOS.md).

## Herramientas

| Herramienta | Qué hace |
|---|---|
| `ar_estado` | AutoCAD abierto, dibujo activo, AutoRebar cargado; opcionalmente lee el estado de la licencia |
| `ar_nuevo_dibujo`, `ar_guardar` | Dibujo nuevo (plantilla métrica) y guardar / guardar como |
| `ar_ajustes` | Tipo de acero de las barras nuevas, criterio de mandril, escala de la planilla |
| `ar_crear_barra` | Barra por puntos (`Rebar`; con recubrimiento, `offRebar`) |
| `ar_barra_desde_polilinea` | Convierte una polilínea en barra (`polRebar`) |
| `ar_crear_estribo` | Estribo rectangular con ganchos a 135° (`Stirrup`) |
| `ar_crear_barra_en_seccion` | Barra vista en sección (`Crosshair`) |
| `ar_crear_marca` | Marca de una barra con etiqueta, cantidad, separación, rango y nota (`Mark` + `Edit`) |
| `ar_editar_marca`, `ar_editar_barra`, `ar_borrar` | Cambiar datos por el formulario `Edit`; borrar |
| `ar_listar` | Barras y marcas con su longitud de corte calculada a mano |
| `ar_planilla`, `ar_leer_planilla` | Crear/actualizar la planilla (`BBS`) y leer sus textos |
| `ar_exportar_csv` | Lista de barras a CSV (`BarList`), ya leída |
| `ar_verificar_pesos` | Compara el peso de AutoRebar con el cálculo a mano |
| `ar_dibujar_armado` | Dibuja vigas y columnas ya armadas (enlace con ETABS) |
| `ar_cerrar_dialogos` | Cierra con la X las ventanas modales que estorben |
| `ar_comando` | Cualquier otro comando, con transcripción (`confirmar=True`) |

Unidades: **mm** en el dibujo y en los diámetros (ajuste por defecto de AutoRebar), **kg** en pesos.
Los diámetros admiten mm (`16`), pulgadas (`'3/4"'`) o número de barra (`'#6'`).

## Instalar

```powershell
python -m pip install -r mcp/autorebar/requirements.txt
```

```powershell
claude mcp add autorebar -- python "RUTA\AL\REPO\mcp\autorebar\src\server.py"
```

AutoCAD tiene que estar abierto y con el **mismo nivel de privilegio** que el asistente: si uno
corre como administrador y el otro no, Windows no deja que se vean por COM (`ar_estado` lo dice).

## Licencia de AutoRebar: qué cambia

Sin activar, AutoRebar funciona en modo gratuito. En la prueba funcionó todo lo de la tabla de
arriba. Lo que **no** funciona sin licencia de pago: `ExplodeSel` y `ExplodeAll` (abren un aviso y
luego la ventana `Login`). La web del autor dice además que varios comandos (`Mark`, `BBS`,
`BarList`, `offRebar`, `offStirrup`, `Loop`, espirales, grupos de barras en sección…) tienen en la
versión gratuita un límite de objetos por dibujo, sin decir cuántos; con 7 marcas no se alcanzó.
Si se alcanza, el comando abre una ventana y la herramienta devuelve `dialogo_inesperado` sin
tocarla. Comprar, activar o iniciar sesión lo hace la persona: el servidor nunca pulsa `Manage`
ni `Login`.

## Formato de armado (`ar_dibujar_armado`)

Es el enlace con las skills `armado-porticos-desde-etabs` y `porticos-autocad-desde-etabs`: ellas
deciden, desde ETABS, cuántas barras y de qué diámetro; esta herramienta solo las dibuja y las
cuenta. Ejemplo completo en [ejemplos/armado_viga_columna.json](ejemplos/armado_viga_columna.json).

```json
{"tipo": "viga", "nombre": "V1", "x": 0, "y": 0, "largo": 6000, "b": 300, "h": 500, "recubrimiento": 40,
 "superior": {"cantidad": 3, "diametro": "3/4\""},
 "inferior": {"cantidad": 2, "diametro": "3/4\""},
 "adicionales": [{"cara": "sup", "cantidad": 2, "diametro": "3/4\"", "desde": 40, "hasta": 2000}],
 "estribo": {"diametro": "3/8\"", "separacion": 150}}
```

```json
{"tipo": "columna", "nombre": "C1", "x": 9000, "y": 0, "b": 400, "h": 400, "altura": 3000,
 "longitudinal": {"cantidad": 8, "diametro": "3/4\"", "empalme": 900},
 "estribo": {"diametro": "3/8\"", "separacion": 100}}
```

- `superior`/`inferior`: corridos de cara a cara menos el recubrimiento, con gancho a 90° de
  `gancho` mm (por defecto 12 diámetros; `0` = recta).
- `adicionales`: barras rectas entre `desde` y `hasta`, medidos desde `x`.
- `estribo`: con `separacion` la cantidad es `largo_confinado / separacion + 1`
  (`longitud`, por defecto el largo menos 100 mm); o se da `cantidad` directamente.
- Con `solo_plan=True` devuelve las operaciones sin tocar AutoCAD.

Cómo se pasa de la salida de las skills a este formato: [docs/ENLACE-ARMADO-ETABS.md](docs/ENLACE-ARMADO-ETABS.md).

## Pruebas

```powershell
python -m pytest mcp/autorebar/tests -q
```

Sin AutoCAD: diámetros, longitudes de corte, pesos y despiece (9 pruebas).

```powershell
python mcp/autorebar/pruebas/prueba_herramientas.py
```

Con AutoCAD abierto: cada herramienta en un dibujo temporal que no se guarda (22 pasos).

```powershell
python mcp/autorebar/pruebas/prueba_viga_columna.py
```

Con AutoCAD abierto: la viga y la columna del ejemplo, planilla, CSV y comparación de pesos.
Resultado en [docs/PRUEBA-VIGA-COLUMNA.md](docs/PRUEBA-VIGA-COLUMNA.md).

## Límites conocidos

- El orden de los datos extendidos (XData) de AutoRebar no está documentado por el autor. Se dedujo
  comparándolo con los formularios y **solo se lee**; si una versión nueva lo cambia, `ar_listar` y
  `ar_verificar_pesos` darán datos raros, pero el CSV de `BarList` seguirá siendo correcto.
- La longitud de corte a mano solo se calcula para barras de tramos rectos (no arcos, lazos ni espirales).
- Los formularios se localizan por el título en inglés de AutoRebar 3.5.
- Un Enter de más repite el último comando de AutoCAD: en `ar_comando` la lista de respuestas debe ser exacta.
- `BarList` abre el CSV en Excel; la herramienta cierra esa ventana (y solo esa).
- No se añadió al catálogo de `instalacion/registro-ia.ps1`: falta decidir cómo detectar AutoRebar.
