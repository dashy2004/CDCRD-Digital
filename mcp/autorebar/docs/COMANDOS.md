# Comandos de AutoRebar 2027 v3.5 y cómo se automatiza cada uno

Inventario sacado de `PackageContents.xml` y del `.cuix` del bundle
(`%APPDATA%\Autodesk\ApplicationPlugins\AutoRebar2027.bundle`) y comprobado contra AutoCAD 2027
el 1-ene-2027, con AutoRebar sin activar. `PackageContents.xml` declara 38 comandos; el `.cuix`
añade dos que no están en esa lista (`Loop` y `SpiReb`) y que también responden.

Qué significa cada vía:

- **Línea**: el comando pide todo por la línea de comandos; se lanza con `PostCommand` y sus respuestas.
- **Formulario**: abre una ventana de Windows Forms; se rellena por accesibilidad (UI Automation).
- **Pago**: sin licencia abre un aviso y la ventana `Login`.

"Probado entero" = se ejecutó hasta el final y se comprobó el resultado en el dibujo.
"Primer aviso" = solo se comprobó que arranca por línea de comandos y qué pide primero.

## Dibujo

| Comando | Vía | Avisos, en orden | Estado | Herramienta |
|---|---|---|---|---|
| `Rebar` | Línea | `Specify diameter (Millimeters) <16>:` → `Specify start point:` → `Specify next point [1PArc/2PArc/Tangent/Bend/Hook/Undo]:` … Enter | Probado entero | `ar_crear_barra` |
| `offRebar` | Línea | diámetro → `Specify concrete cover (Millimeters) <30>:` → puntos … Enter | Probado entero | `ar_crear_barra(recubrimiento=…)` |
| `polRebar` | Línea | diámetro → `Select polyline:` | Probado entero | `ar_barra_desde_polilinea` |
| `Stirrup` | Línea | diámetro → recubrimiento → `Specify concrete corner with hook:` → `Specify opposite corner:` | Probado entero | `ar_crear_estribo` |
| `Crosshair` | Línea | diámetro → `Specify insertion point:` (repite) … Enter | Probado entero | `ar_crear_barra_en_seccion` |
| `linCrosshairs` | Línea | diámetro → `Specify spacing (Millimeters) [Number] <150>:` → `Specify start point:` … | Primer aviso y dos más | `ar_comando` |
| `Crosstie` | Línea | diámetro → `Specify 1st crosshair:` (hay que señalar dos barras en sección) | Primer aviso y uno más | `ar_comando` |
| `offStirrup`, `Loop`, `SpiReb`, `Chair`, `arcCrosshairs`, `cirCrosshairs`, `offLinCrosshairs` | Línea | `Specify diameter (Millimeters) <…>:` | Primer aviso | `ar_comando` |
| `offArcCrosshairs`, `offCirCrosshairs` | Línea (por analogía) | — | Sin probar | `ar_comando` |

Las opciones de arco de `Rebar` (`1PArc`, `2PArc`, `Tangent`) y las de `Bend`/`Hook` no se probaron.

## Marcas, rótulos y enlaces

| Comando | Vía | Avisos | Estado | Herramienta |
|---|---|---|---|---|
| `Mark` | Línea | `Select Rebar:` → `Specify insertion point of Mark (or 'V' for Variable Mark) [Variable]:` → `Specify end point of Mark (or press Enter/Spacebar to accept):` | Probado entero | `ar_crear_marca` |
| `Callout_` | Línea | `Select Mark:` | Primer aviso | `ar_comando` |
| `LinkDimension` | Línea | `Select dimension to link:` | Primer aviso | `ar_comando` |
| `LinkCrosshairs` | Línea | `Select Crosshairs to link:` | Primer aviso | `ar_comando` |
| `TraceLinks`, `HideLinks`, `TraceConflicts`, `HideConflicts` | Línea, sin preguntas | `TraceConflicts` responde p. ej. `No conflicts where found.` | Probado entero | `ar_comando` |
| `RemoveGaps` | Línea | — | Sin comprobar su efecto | `ar_comando` |

La marca variable (`Variable`, barras de longitud variable) no se probó.

## Edición

| Comando | Vía | Qué abre | Estado | Herramienta |
|---|---|---|---|---|
| `Edit` sobre una marca | Formulario `Edit Mark` | Etiqueta, número, `n × (a + b)`, separación, rango, nota, escala, 8 casillas de qué mostrar, enlaces opcionales | Probado entero (etiqueta, número, n, separación, rango, nota) | `ar_crear_marca`, `ar_editar_marca` |
| `Edit` sobre una barra | Formulario `Edit Rebar` | Tipo de acero, diámetro, modalidad, recubrimiento, extremos especiales, escala, cotas | Probado entero (diámetro y acero) | `ar_editar_barra` |
| `Edit` sobre estribos circulares, espirales, barras en sección, cotas, rótulos | Formulario | — | Sin probar | — |
| `Append`, `Remove` | Línea | `Select rebar:` | Primer aviso | `ar_comando` |
| `EditScale` | Línea | `Select AutoRebar objects:` | Primer aviso | `ar_comando` |
| `ExplodeSel`, `ExplodeAll` | **Pago** | `AutoCAD Message` y luego `Login` | No disponible sin licencia | — |

## Planilla y exportación

| Comando | Vía | Avisos | Estado | Herramienta |
|---|---|---|---|---|
| `BBS` | Línea | `Specify insertion point of global BBS:` la primera vez; después actualiza sin preguntar | Probado entero | `ar_planilla` |
| `BarList` | Línea con `FILEDIA=0` | `Export Bar List to CSV file:` (con `FILEDIA=1` abre el diálogo de guardar) | Probado entero | `ar_exportar_csv` |
| `selBBS` | Línea | `Select Marks to include in the BBS:` → `Specify insertion point of BBS:` | Primeros avisos | `ar_comando` |
| `selBarList` | Línea con `FILEDIA=0` | `Select Marks to include in the BarList:` → `Export Bar List to CSV file:` | Primeros avisos | `ar_comando` |

## Programa

| Comando | Vía | Notas | Herramienta |
|---|---|---|---|
| `AutoRebar` | Línea | Carga la extensión en el dibujo y regenera: `AutoRebar found N custom entities.` | `ar_estado`, `ar_nuevo_dibujo` |
| `arSettings` | Formulario `AutoRebar Settings` | 11 pestañas: Units, Digits, Scale, Layers, Rebars, Dimensions, Stirrups, Spirals, Marks, Callouts, BBS. Automatizado: tipo de acero, mandril y escala de la planilla | `ar_ajustes` |
| `arLicense` | Formulario `license monitor` | Solo se lee el estado y se cierra con la X | `ar_estado(leer_licencia=True)` |
| `Palette` | Paleta | Muestra la paleta de botones; no hace falta para automatizar | — |
| `Upgrade` | Línea | No preguntó ni escribió nada en un dibujo nuevo; la web del autor no lo documenta | — |

## Cómo guarda AutoRebar sus objetos

No son entidades propias: son entidades normales de AutoCAD con datos extendidos (XData), y el
texto de los rótulos lo pinta la extensión encima. Por eso un DWG de AutoRebar se abre en
cualquier AutoCAD, pero sin la extensión cargada las marcas se ven como simples líneas.

| Objeto | Entidad | Capa | Aplicación XData |
|---|---|---|---|
| Barra y estribo rectangular | `LWPOLYLINE` abierta por el eje, con esquinas vivas | `AutoRebar - Rebars` | `AReb.RebarX` |
| Marca | `LINE` | `AutoRebar - Marks` | `AReb.MarkX` |
| Barra en sección | `POINT` | `AutoRebar - Crosshairs` | `AReb.Crosshair` |
| Planilla | Bloque `AutoRebar_BBS_Global` con `TEXT` y `LWPOLYLINE` | `AutoRebar - BBS text`, `- BBS frame`, `- BBS bar shape`… | — |
| Ajustes del dibujo | Diccionario `AREB_OPTIONS` (149 entradas) | — | — |

Otras aplicaciones registradas, sin explorar: `AReb.Crosshairs`, `AReb.Stirrup`, `AReb.Loop`,
`AReb.Spiral`, `AReb.Callout`, `AReb.Dimension`, `AReb.BBS`.

Orden observado del XData (no documentado por el autor; aquí solo se lee):

- `AReb.RebarX`: tipo de acero, diámetro, …, escala (6.º valor), …, recubrimiento al eje, …, y al
  final el handle de cada marca enlazada.
- `AReb.MarkX`: etiqueta, número, `n`, `a`, `b`, handle de la barra, …, separación, patrón, rango
  (en mm), …, nota, escala y 8 casillas.

Cantidad de una marca: `n × (a + b + rango/separación)`. Comprobado con `4 × (1 + 5 m / 200 mm) = 104`
y con `1 × (1 + 25) = 26`, que coincide con el ejemplo de la web del autor.

## Longitud de corte y peso

AutoRebar calcula por defecto la "longitud real": suma de tramos rectos del eje menos, en cada
doblez de ángulo θ, `2·r·tan(θ/2) − r·θ`, con `r` el radio al eje. El mandril por defecto es el del
Eurocódigo 2 (8.3): `D = 4∅` si `∅ ≤ 16 mm`, `D = 7∅` si es mayor, así que `r = D/2 + ∅/2`.
El peso sale con 7850 kg/m³. `src/calculo.py` reproduce las dos cosas y coincide al milímetro.

El criterio de mandril **no** es el del ACI 318 (6∅ hasta 1", 8∅ para 1 1/8" a 1 3/8"; 4∅ en
estribos hasta 5/8"). Se puede cambiar con `ar_ajustes(mandril_n1, mandril_n2, mandril_limite_mm)`,
pero AutoRebar solo admite un límite y dos multiplicadores, no una regla distinta para estribos.

## Lo que no se pudo automatizar o no se probó

1. `ExplodeSel` y `ExplodeAll`: piden licencia de pago.
2. Los límites de la versión gratuita: la web dice que existen para varios comandos pero no da la
   cifra, y en las pruebas (hasta 7 marcas por dibujo) no se alcanzaron.
3. Barras con arcos, lazos, espirales, sillas, grupos de barras en sección (`lin/arc/cirCrosshairs`),
   ganchos transversales (`Crosstie`), rótulos sin despiece (`Callout_`), marcas variables y los
   enlaces con cotas: arrancan por línea de comandos, pero no tienen herramienta propia ni prueba completa.
4. El resto de `arSettings` (unidades, dígitos, capas, formato de la marca y de la planilla, fuente):
   el formulario se lee por accesibilidad, pero solo se automatizaron tres ajustes.
5. La vista previa del formulario `Edit Mark` muestra `N=0` cuando se rellena por accesibilidad; el
   rótulo del dibujo, la planilla y el CSV sí salen con la cantidad correcta.
6. El texto de los rótulos no se puede leer del dibujo (lo pinta la extensión); se lee su contenido del XData.
