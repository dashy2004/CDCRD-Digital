# Ejemplos, capturas y pruebas

Lo que hace cada herramienta, qué se probó y cómo repetirlo. Salvo donde se indica, los
ejemplos usan geometría ficticia. Para instalar y empezar, vuelva a la [portada](../README.md).

## Dónde está cada dato de la norma

| Si usted busca... | Abra... |
|---|---|
| Por donde empezar cualquier busqueda | [datos/INDICE.md](../datos/INDICE.md) — mapa de los 5 volumenes, **6,580 clausulas** |
| Que dice la clausula X del Volumen I (estructural) | `datos/titulos/` — un archivo por Titulo (T02 = Cargas, T05 = Hormigon...) |
| Hidrosanitaria, electrica, mecanica o arquitectura (Vols II-V) | `datos/vol-2/` a `datos/vol-5/` (JSON) o `md/` (legible aqui mismo en GitHub) |
| La carga viva de un uso (oficina, aula, parqueo...) | `datos/machine/cargas_vivas.json` — los 45 usos de la Tabla 4 |
| Los factores R, Cd y limites de altura de su sistema | `datos/machine/sistemas_estructurales.json` — la Tabla 11 completa (44 sistemas) |
| Como armar el espectro de diseño de su proyecto | `datos/machine/espectro_diseno.json` + `factores_sitio.json` |
| Las combinaciones de carga LRFD y ASD | `datos/machine/combinaciones.json` |
| Conectar la IA con ETABS, SAFE o Revit | [ETABS](../mcp/etabs/), [SAFE](../mcp/safe/), [Revit](../mcp/revit/) + [instalacion](../instalacion/INSTALACION.md) |
| Conectar la IA con Civil 3D 2027 | [Civil 3D](../mcp/civil3d/) — puente .NET 10 propio, alineamientos, corredores, superficies, redes, planos |
| Que la IA modele un edificio en Revit desde cero y saque planos | `mcp/revit/ejemplos/residencial-4n/` — receta de 30 pasos, corrida verificada |
| Un edificio completo modelado y verificado por IA, paso a paso | `docs/revision-etabs/` — 10 bloques con capturas de pantalla de ETABS |
| Como se verifico la digitalizacion | `verificacion-vols/` |
| Reglamentos R-001, R-002, R-008, carreteras, geotecnia e INAPA | [Corpus complementario](../corpus-reglamentos/README.md) — 12 documentos, 1.370 páginas, texto/OCR con referencia; revisión numérica pendiente |
| Generar DXF, convertir previews, revisar IFC/IDS y consultar CDCRD localmente | [mcp/local/](../mcp/local/README.md) — CLI, entorno reproducible y MCP de 12 herramientas |
| Validar fuentes Civil 3D → BeamNG antes de convertir | [Validador de intercambios](../puentes/beamng/docs/VALIDACION-INTERCAMBIOS.md) — unidades, coordenadas, IDs y referencias; JSON sin activar aplicaciones |

Los `.json` se abren con cualquier editor de texto (Bloc de notas incluido) o se arrastran a
una conversacion con una IA. Cada valor trae su clausula, tomo y pagina de origen: **la cita
para su memoria de calculo viaja con el numero**.

## Cobertura de la capa normativa

| Vol | Contenido | Clausulas | Titulos |
|---|---|---|---|
| I | Estructural (cargas, suelos, hormigon, acero, madera, mamposteria...) | 3,492 | 11 |
| II | Instalaciones Hidrosanitarias | 465 | 8 |
| III | Instalaciones Electricas | 497 | 1 |
| IV | Instalaciones Mecanicas | 976 | 8 |
| V | Diseño Arquitectonico | 1,150 | 6 |
| | **Total** | **6,580** | **34** |

El Titulo 6 del Vol I (MHADL) figura "en desarrollo" en el propio codigo: no tiene clausulas.

**Como se verifico** (`verificacion-vols/`): el parser es determinista, sin IA en el camino
critico. El Vol I se volvio a procesar con el codigo nuevo y salio **bit a bit identico** al
que ya estaba en el repo, lo que descarta regresiones. El texto huerfano previo a la primera
clausula es de 28 a 106 caracteres por volumen (portadillas): todo lo demas queda asignado.
El muestreo se hizo contra la pagina renderizada a 110 dpi, no contra la extraccion.

Un hallazgo del metodo, por si sirve a quien digitalice normas: **la numeracion impresa no es
jerarquia confiable** — hay ids duplicados en el documento oficial —, asi que el Titulo se
asigna por posicion en el documento, no por el prefijo del id.

## Para que sirve en la practica

1. **Consultar el codigo con IA sin subir 1,800 paginas.** Suba solo el archivo del tema que
   necesita: la respuesta llega con clausula y pagina citadas, gastando ~70 veces menos.
2. **Modelar y diseñar con ayuda de la IA.** Los servidores MCP cubren el ciclo: geometria,
   materiales, secciones, apoyos, diafragmas, cargas, espectro, combinaciones, correr el
   analisis y leer derivas, reacciones y resultados de diseño. Los parametros del codigo
   (cargas por uso, espectro, R, Cd) salen de estos mismos archivos.
3. **Auditar sus plantillas de Excel contra el codigo nuevo.** Primer resultado real en
   `docs/validacion/`: una plantilla profesional en uso tenia la carga de escaleras **18% por
   debajo** del CDCRD (3.92 vs 4.79 kN/m²). Ese tipo de hallazgo es el objetivo del proyecto.
4. **Levantar un modelo BIM completo en Revit desde una descripcion.** `mcp/revit`
   cubre niveles y ejes, tipos, columnas, vigas, losas, muros, zapatas,
   plantas, tablas, laminas, PDF, IFC y la exportacion a `proyecto.json` para ETABS. Cada
   herramienta de escritura simula primero (`dry_run`), marca lo que crea para poder
   deshacerlo, y la salida grafica se exporta a PNG para que la IA la **mire** antes de
   entregarla. El ejemplo `ejemplos/residencial-4n` (edificio de 4 niveles y 8
   apartamentos, nombres inventados) corre de punta a punta en ~15 s.

## Civil 3D y AutoCAD: capturas y pruebas nativas

[Civil 3D 0.5.17: cunetas, bermas y secciones — 70 comprobaciones nativas y capturas crudas](../mcp/civil3d/docs/CUNETAS-BERMAS-0517.md).

[Civil 3D 0.5.16: calzada con capas, targets y daylight — capturas crudas](../mcp/civil3d/docs/CALZADA-0516.md).

[Civil 3D 0.5.15: ensamblaje, corredor y secciones — capturas crudas](../mcp/civil3d/docs/CORREDOR-0515.md).

[Civil 3D 0.5.14: arcos y curvas verticales — capturas crudas](../mcp/civil3d/docs/CURVAS-0514.md).

[Civil 3D 0.5.13: feature lines y plataforma — capturas crudas](../mcp/civil3d/docs/PLATAFORMAS-0513.md).

[Civil 3D 0.5.12: parcela, eje y rasante — capturas crudas](../mcp/civil3d/docs/SITIO-0512.md).

[Ver las capturas crudas y resultados de Civil 3D 0.5.11](../mcp/civil3d/docs/CIERRE-0511.md) · [Perfil de sondeos y recuperación](../mcp/civil3d/docs/RECUPERACION-GM-059.md) · [Adaptación común para AutoCAD](../mcp/civil3d/docs/AUTOCAD-0511.md).

![Superficies y fondo en Civil 3D, captura nativa sin retoque](../mcp/civil3d/docs/images/gm-surfaces-bottom-0511.png)

Pruebas sobre copias y datos hipotéticos. Capturas del área de dibujo; cada informe separa lo comprobado de lo pendiente.

## Civil 3D: resultados reproducibles

Una galería con el mismo formato permite ver **qué hace cada herramienta, qué se
probó y cómo repetirlo**. Todos estos ejemplos usan geometría ficticia.

### Puntos COGO y Survey

[Guía y ejemplos](../puentes/puntos/README.md) ·
[Entradas y resultados](../puentes/puntos/docs/VALIDACION.md)

| Inventario y exportación | Importación COGO |
|---|---|
| ![Inventario de puntos](../puentes/puntos/docs/images/audit.png) | ![Importación de puntos](../puentes/puntos/docs/images/import.png) |
| Coordenadas y descripciones para comparar antes/después. | 12 puntos ficticios en un dibujo vacío, en metros. |

| Grupos de puntos | Survey y persistencia |
|---|---|
| ![Grupo TN](../puentes/puntos/docs/images/group.png) | ![Base Survey](../puentes/puntos/docs/images/survey.png) |
| Selección explícita de seis puntos de terreno. | Base separada; coordenadas importadas, sin observaciones de campo. |

![Verificación de COGO y Survey](../puentes/puntos/docs/images/survey-read.png)

Relectura, comparación de coordenadas y controles tras guardar y reabrir.

### Superficies, taludes y secciones

[Instalación y API](../puentes/terreno/README.md) ·
[Verificaciones nativas](../puentes/terreno/docs/VALIDACION.md)

| Excavación | Relleno |
|---|---|
| ![Excavación con taludes](../puentes/terreno/docs/images/excavacion.png) | ![Plataforma de relleno](../puentes/terreno/docs/images/relleno.png) |
| Corte verificado: 276 m³. | Relleno verificado: 276 m³. |

| Caso mixto | Secciones |
|---|---|
| ![Corte y relleno](../puentes/terreno/docs/images/mixta.png) | ![Secciones nativas](../puentes/terreno/docs/images/secciones.png) |
| Corte y relleno separados: 6,444444 m³ cada uno. | Muestreo nativo y comparación con el volumen TIN. |

![Comparación de volúmenes y secciones](../puentes/terreno/docs/images/verificacion.png)

**Pendiente de cierre en terreno:** los valores numéricos de R2 están comparados,
pero falta verificar por separado las unidades de Civil y de las etiquetas de su
demostración histórica. INSUNITS por sí solo no basta; véase la
[limitación de unidades](../puentes/terreno/docs/VALIDACION.md#comprobación-de-unidades-pendiente-en-la-demostración-r2).

Las imágenes identifican su origen: exportación nativa del modelo o informe de
lecturas de la API. No se presentan como capturas de escritorio. Civil 3D 2027 es
la versión probada; cada módulo documenta sus límites.

## Los servidores MCP

| Servidor | Que opera | Estado |
|---|---|---|
| `mcp/local/` | Archivos DXF/IFC/IDS/PDF y corpus CDCRD, sin aplicaciones BIM vivas | CLI y **12 herramientas MCP stdio**, entorno Python aislado; [instalacion y ejemplos](../mcp/local/README.md) |
| `mcp/etabs/` | ETABS (OAPI 2.016) | Herramientas OAPI con pruebas sintéticas en ETABS 23.3.0: [evidencia y límites](../mcp/etabs/docs/VALIDACION-ETABS.md). Ocho herramientas adicionales de [procedimiento, cargas y revisión de acero](../mcp/etabs/docs/PROCEDIMIENTO-ETABS.md) trabajan con entradas explícitas, sin modificar el modelo. Dos herramientas de [captura e informe del auditor](../mcp/etabs/docs/AUDITOR-ETABS.md) agregan lectura por PID/EDB e informes HTML/JSON; pruebas sintéticas completas, aceptación nativa pendiente. Despiece integral e historia no lineal directa pendientes. |
| `mcp/safe/` | SAFE — losas, zapatas, franjas, punzonamiento, presion de suelo | v0.1.0, probado en vivo contra un modelo real de fundacion |
| [mcp/revit/](../mcp/revit/README.md) | Revit 2027 via pyRevit Routes — modelar, documentar, armado, exportacion a ETABS y auditoría MEP de solo lectura | Modelado y documentacion probados en la receta `residencial-4n`; [alcance y validación MEP](../mcp/revit/MEP.md) |
| `mcp/revit-write/` | Revit 2027 via pyRevit Routes — lectura e inventario, y escritura (pushbuttons) | 9 herramientas; las tres que **mutan** el modelo aun sin corridas reales |
| `mcp/civil3d/` | Civil 3D 2027 (serie R26.0) via puente .NET 10 propio en el proceso | v0.5.16; lectura y escritura **probadas en vivo** sobre copias sinteticas: sitio, plataformas, curvas, corredor, secciones y calzada con capas/targets/daylight ([evidencias](../mcp/civil3d/docs/CALZADA-0516.md)) |
| `corpus-inapa/` | Reglamento Tecnico INAPA DIG-PO-001 (2018) por pagina, con pagina impresa, estructura, hash y fuente; busqueda FTS5 y referencias `norma` vs `hipotesis` | corpus generado (414 pag.), 21 pruebas sinteticas; OCR sin revision humana |
| `puentes/autocad-etabs/` | Extraccion de geometria desde DWG por convencion de capas | Inventario y convencion definidos (`docs/CONVENCION-CAPAS-CAD.md`) |

Como encajan entre si: [arquitectura del ecosistema](ARQUITECTURA-ECOSISTEMA.md).
Capacidades pendientes y su estado: [huecos ETABS/SAFE](HUECOS-ETABS-SAFE.md).

## Ejemplos de herramientas

### Revisión BIM y auditoría MEP

[**Recorrer el ejemplo sintético de revisión BIM →**](ejemplos/revision-bim.md)

Un flujo didáctico muestra cómo reunir archivos por disciplina, leer el inventario,
examinar conectividad y registrar observaciones con evidencia. Sus entradas son ficticias;
no contiene datos, imágenes ni resultados de un proyecto en desarrollo.

| Ejemplo | Qué permite aprender |
|---|---|
| [Revisión BIM sintética](ejemplos/revision-bim.md) | Separar cobertura de modelos, hallazgos y criterios pendientes |
| [Auditoría MEP](../mcp/revit/MEP.md) | Inventariar categorías/sistemas y revisar conectores físicos abiertos |
| [Revit residencial de cuatro niveles](../mcp/revit/ejemplos/residencial-4n/) | Seguir una receta de modelado y documentación |
| [Planta CAD sintética](../mcp/local/README.md#ejemplo-de-plano-reproducible) | Generar DXF, inspeccionarlo y producir vistas previas |
| [Esquemas DXF de secciones y pórtico](../mcp/local/ejemplos/secciones-dxf/README.md) | Dibujar secciones acotadas y un pórtico tipo por código, con capas y cotas nativas |

El inventario y la conectividad ayudan a localizar omisiones; no sustituyen el cálculo de
caudales, cargas, ventilación, protección contra incendios ni una revisión normativa completa.
El estado de las pruebas de cada herramienta está documentado en su módulo.

### Esquemas DXF: secciones y pórtico

[Ejemplo y parámetros](../mcp/local/ejemplos/secciones-dxf/README.md) ·
[Operaciones de la CLI](../mcp/local/README.md#ejemplo-de-plano-reproducible)

Cuatro archivos `.dxf` generados por código y abiertos después en CAD. Unidades
en centímetros, capas separadas y cotas nativas. Geometría ficticia.

| Sección 35 × 35 | Sección 40 × 40 |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="../mcp/local/docs/images/seccion-c1-dark.png"><img alt="Sección de columna 35 x 35 con 12 barras No. 6" height="430" src="../mcp/local/docs/images/seccion-c1.png"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="../mcp/local/docs/images/seccion-c2-dark.png"><img alt="Sección de columna 40 x 40 con 14 barras No. 6" height="430" src="../mcp/local/docs/images/seccion-c2.png"></picture> |
| 12 barras No. 6; estribo No. 3 dibujado con su espesor. | 14 barras No. 6; separaciones acotadas a ejes de barra. |

| Sección 40 × 45 | Pórtico tipo |
|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="../mcp/local/docs/images/seccion-c3-dark.png"><img alt="Sección de columna 40 x 45 con 16 barras No. 6" height="430" src="../mcp/local/docs/images/seccion-c3.png"></picture> | <picture><source media="(prefers-color-scheme: dark)" srcset="../mcp/local/docs/images/portico-tipo-dark.png"><img alt="Pórtico tipo de tres niveles de 310 cm" height="430" src="../mcp/local/docs/images/portico-tipo.png"></picture> |
| 16 barras No. 6; dobleces redondeados y gancho a 135°. | Tres niveles de 310 cm con empotramientos y cotas. |

Son vistas directas de esos `.dxf`, sin rótulos ni montaje añadidos; cada una se
sirve en versión clara u oscura según el tema de quien lee. El ejemplo produce
esquemas acotados: no incluye cajetín, láminas de presentación ni despiece de
armadura, y no sustituye cálculo ni verificación normativa.

### Demostración ETABS — oficinas de tres niveles

**Demostración de herramientas.** El protocolo existente permite seguir la
geometría, las cargas, el análisis y la lectura de resultados de una demostración controlada.

| Recorrido visual y técnico | Evidencia existente |
|---|---|
| Geometría y secciones | [R02 · Geometría](revision-etabs/R02-geometria-niveles/README.md) / [R03 · Materiales y secciones](revision-etabs/R03-materiales-secciones/README.md) |
| Espectro y análisis | [R06 · Espectro](revision-etabs/R06-sismo-espectro/README.md) / [R08 · Análisis](revision-etabs/R08-analisis/README.md) |
| Derivas y equilibrio | [R09 · Derivas](revision-etabs/R09-derivas/README.md) / [R10 · Reacciones](revision-etabs/R10-reacciones/README.md) |

Las capturas históricas se consultan dentro de su protocolo. Los ejemplos visuales nuevos
deben seguir el [criterio de presentación y evidencia](PRESENTACION.md).

## El servidor de ETABS, probado de punta a punta

`docs/revision-etabs/` documenta un protocolo de 10 bloques ejecutado contra un edificio de oficinas de
3 niveles, 2x2 crujias de 6x6 m. Cada bloque tiene su criterio de aceptacion escrito **antes**
de ejecutarlo, la respuesta de la API, y capturas de la pantalla de ETABS que permiten cotejar
el numero de la API contra el que muestra el programa.

| Bloque | Que verifica | Resultado |
|---|---|---|
| R01 | Conexion OAPI y unidades | OK |
| R02 | Geometria: 36 puntos, 63 frames, 12 areas | OK — niveles: paso manual, ver abajo |
| R03 | Materiales y secciones | OK — E = 2.487e7 kN/m² |
| R04 | Apoyos empotrados y diafragmas rigidos | OK — 9 apoyos, 3 diafragmas |
| R05 | Patrones de carga y asignacion a losas | OK — 12/8/4 areas segun cota |
| R06 | Espectro CDCRD y casos Ex/Ey | PARCIAL — ver limitaciones |
| R07 | Combinaciones LRFD con Ev | OK — 7 combos, factores 1.2975 / 0.8025 |
| R08 | Ejecucion del analisis | OK — T₁ = 0.358 s, masa participante 1.0 |
| R09 | Derivas contra el limite del CDCRD | OK — cumple con ρ=1.0 y con ρ=1.3 |
| R10 | Reacciones y equilibrio | OK — ΣFz cierra al 0.65% |

**33 de 34 capturas** tomadas (`docs/revision-etabs/RESUMEN-CAPTURAS-2026-08-08.md`).

Despues del protocolo se corrio un caso de mayor escala (**TORRE A**, 51 niveles, 224 m,
4,529 objetos cargados por API en un modelo en blanco): la clasificacion automatica de ETABS
cuadro grupo por grupo con el dataset y los nudos coincidieron exactos a 1 mm. El equilibrio
cerro al **−0.24%**. Ese ejercicio destapo dos desconexiones de geometria que el dataset de
origen escondia y que se manifestaron como autovalores negativos: util como recordatorio de
que **el analisis es tambien un control de calidad del modelo**, no solo un resultado.

### Limitaciones conocidas

Se listan porque quien vaya a usarlo las va a encontrar, y porque un README que solo cuenta lo
que funciona no sirve para decidir si adoptarlo.

- **No redefine los niveles de un modelo que ya tiene objetos.** No es un defecto del servidor:
  la OAPI lo rechaza. **Definir los niveles antes de crear la geometria**, o hacerlo a mano en
  `Edit > Stories and Grid System Data`.
- **`define_cdcrd_spectrum` fallaba con `ret=-99`** en instalaciones donde `FuncRS.SetUser` no
  responde; el rodeo es escribir la funcion por la tabla `Functions - Response Spectrum - User
  Defined`. En el caso de 51 niveles la herramienta **si funciono** y `get_spectrum` releyo los
  12 puntos, que verifican contra el calculo manual.
- **Ningun `add_*` es idempotente.** Reejecutar un bloque sobre el mismo modelo falla si el
  nombre existe, y `SetCaseList` **agrega** factores en vez de reemplazarlos.
- **Tablas de diseño por API**: los lectores de columnas y juntas funcionan; el de vigas
  requirio corregir la firma (23 arrays, no 22).

### La regla de metodo que salio de estas corridas

El mensaje de retorno de una herramienta dice **lo que ella creo**, no **lo que hay en el
modelo**. ETABS aporta objetos por defecto que colisionan con el protocolo: aparecio con el
diafragma `D1`, con los patrones `Dead`/`Live` —y `Dead` traia peso propio = 1, que habria
duplicado la masa sismica sin ningun error visible— y con la losa `Slab1`. **Leer la tabla y
contar**, siempre. Por eso los servidores incluyen lectores dedicados (`get_load_patterns`,
`get_materials`, `get_area_sections`, `get_diaphragms`...) y no solo escritores.

La misma regla, en el puente Revit → ETABS: **un export a CSV es una proyeccion con perdida**.
Cruzando el CSV contra la API del modelo abierto aparecieron un tipo cuyo nombre mentia sobre
su geometria, y vigas que el export omitia por completo. Si el modelo origen esta abierto,
verificar contra su API antes de modelar.

## Estado y pendientes

- Capa normativa: **6,580 clausulas** en los 5 volumenes, con espejo legible en `md/`.
- Tablas listas para calculo: **8 archivos** que cubren el flujo sismico completo del Titulo 2
  (cargas → sitio → espectro → categoria de diseño → sistema → combinaciones → derivas).
- Pendiente: tablas de viento; pase de vision sobre tablas y formulas de los Vols II-V;
  formulas en notacion matematica limpia.

Advertencia honesta: las clausulas marcadas `"formula": true` y `"vision_ok": false` pueden
tener simbolos corruptos heredados del PDF — **no las cite sin verificar contra el original**.
