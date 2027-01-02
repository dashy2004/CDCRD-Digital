# Registro de cambios

Formato basado en [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/).
Cada entrada enlaza el pull request que la introdujo; el detalle técnico y las
pruebas están en la descripción del PR y en el README del módulo.

Las versiones se etiquetan en `master` con el prefijo `v` y se publican como releases de
GitHub con estas mismas notas. Lo que aún no tiene versión va bajo "Sin publicar".

## Sin publicar

### Aplicación nativa

- `nativo/`: aplicación de escritorio en Rust, con ventana y consola, que trabaja sin internet,
  sin Python y sin asistente de IA. Lee los listados de losas, corre siete verificaciones contra
  el CDCRD y escribe la memoria de cálculo en Word. Los límites normativos salen de
  `datos/machine/`. Aún no lleva a la memoria los resultados de SAFE.
- Orden `cdcrd sismo proyecto.json -o sismo.json`: cálculo sísmico con el CDCRD desde el libro de
  tablas de ETABS. Da el peso sísmico, Ta, Cu·Ta, el período usado, Cs con sus mínimos, el
  cortante en la base, el reparto por niveles con cortante de piso y vuelco, el factor de escala
  del análisis espectral y los factores de las combinaciones con sismo, cada uno con sus pasos,
  su numeral y su página. Lo que falta queda INCOMPLETO con la tabla que lo daría; lo adoptado
  lleva su motivo y el valor medido al lado. Tablas 3, 15 y 16 añadidas a `datos/machine`.
- `cdcrd sismo`, giro y derivas: CIT y Ax con los desplazamientos de los dos extremos de la losa
  de cada nivel, y no con las tablas «Max Over Avg» de ETABS, que promedian todo el diafragma;
  derivas de diseño por columna, entre nudos con piso, combinadas modo a modo, con la torsión
  accidental llevada al 5 % de la dimensión que toca y amplificada con Ax, contra la Tabla 19.
  El tramo termina donde termina la columna de hormigón. Lee Joint Displacements (también en
  `.csv.gz`), Response Spectrum Modal Info, las conectividades de nudos, columnas, vigas y losas,
  y Story Forces. Dependencia directa nueva: `flate2`, que ya estaba en el árbol por `zip`.
- `cdcrd sismo`, correcciones de la revisión: los umbrales de las Tablas 9 y 10 con holgura
  (SD1 = 0.19999999999999998 es 0.20); por debajo de T0 el cortante usa la meseta salvo que se
  declare la rampa; las filas de masa se reconocen sin mayúsculas y la que no es piso ni base no
  se suma a la base; una reacción negativa no resta de W; las combinaciones del libro se
  contrastan enteras y Ev = 0 solo vale en la 7 y en la 9; W y la masa que difieren más de 2 %,
  los casos espectrales cruzados y un período en empate dejan de pasar por buenos; el límite de
  altura y la masa modal son comprobaciones con veredicto; los números imposibles y las claves
  repetidas son errores. Citas corregidas: Tablas 9 y 10, p. 51; Tabla 11, pp. 53 a 58;
  escalamiento de derivas, p. 81.
- Lectores de las hojas de cargas, espesores, espectro, cuasi permanente y Art. 38 en `.xlsx`,
  `.xlsm` y `.xls`, sin Excel instalado.
- Lector de los resultados de ETABS desde el libro de tablas que exporta el programa, sin ETABS
  instalado y en cualquier sistema de unidades: definición, análisis y diseño de columnas, vigas,
  nudos y muros.
- Capítulo de cada edificio en la memoria: parámetros sísmicos con la gráfica del espectro, Art. 38,
  cortante basal, modelo, análisis y diseño. Sale del Excel de ETABS y de las hojas de cálculo
  declarados en `fuentes.json`, o de un `data.json` del motor en Python. Las hojas de cálculo son
  opcionales, y cada edificio puede declarar cómo se llaman sus casos de carga, con su factor de
  escala, el viento y la torsión accidental. Se comprueba el tipo de cada caso, las cargas de
  gravedad se suman por papel y lo que queda sin papel o sin comprobar se avisa. Una tabla de
  diseño toda en error o sin revisar no se imprime, y el sismo estático se contrasta con el
  espectral escalado. Los veredictos del Art. 38 y del escalado se calculan con los números. Con
  `"unidades": "SI"` esos capítulos, y los de cargas y de losas, se imprimen en kN, MPa y t.
- Capítulo del modelo de acero desde la lectura de Tekla Structures: resumen, peso por grupo y
  por perfil, materiales, uniones, láminas y fotos, con las sumas comprobadas. Un número que falta
  en el libro es un error o sale como «—», nunca como 0, y se avisa si la exportación quedó a
  medias. Por ahora, desde la consola.
- Correcciones de la revisión del cálculo, en la aplicación nativa y, las cuatro primeras, también
  en el motor en Python: un rótulo cuya celda trae un error ya no toma el número del rótulo
  vecino; la presión de la zapata con levantamiento usa el contacto parcial, también con sismo; el
  acero a flexión sale del bloque de compresión y no de un brazo fijo de 0.95 d, con φ = 0.90
  solo si la sección está controlada por tracción; y una deriva máxima menor que la promedio deja
  la irregularidad torsional INCOMPLETA. Solo en la nativa: el Art. 38 no da veredicto con un
  solo caso ni pierde el nivel cuya última relación está vacía; las cantidades de Tekla que
  faltan salen como «—»; los momentos de torsión en SI llevan tres decimales; el comentario del
  escalado se compara entero; las fotos de Tekla solo se abren por su nombre, sin carpetas; y un
  `.xls` entrega los lógicos y las fechas con su tipo.
- Capítulos propios en la memoria: texto, ecuaciones nativas de Word escritas en un subconjunto de
  LaTeX, figuras, tablas completas con anexo automático y ejemplos desarrollados, con los números
  tomados de archivos JSON o CSV. El veredicto de cada comprobación lo da el programa, y los
  errores de contenido se dicen todos juntos. Entrega académica con portada de asignatura, sin
  firmas ni hoja de control. Contrato en `nativo/docs/capitulos-propios.md` y plantilla en
  `nativo/ejemplos/capitulos/`.
- En los capítulos propios, todo texto visible pasa por el mismo lector (títulos, rótulos, fuente
  de las figuras, textos de `memoria.json`), y la memoria no se emite si queda un `{{…}}` o un
  `[[…]]` sin interpretar. Una columna de números escribe «—» donde no hay dato, y la fila de una
  comprobación a la que le falta un dato sale «sin comprobar». `omitir_descripcion` deja que la
  descripción del proyecto sea un capítulo propio, y sin capítulos del programa entre medias el
  orden lo da el `numero` de cada capítulo.
- Presentación de los capítulos propios: la portada académica cabe en una página, un ejemplo no
  se separa de sus datos ni un rótulo de su tabla o su figura, y una tabla larga puede seguir en
  la página siguiente con su encabezado. Una figura con menos de 150 puntos por pulgada queda
  como observación.
- Los archivos de un proyecto (capítulos, datos e imágenes) se buscan en su carpeta y no en la
  de trabajo, donde podía ganar otro con el mismo nombre. Un ejemplo no admite «cumple» escrito
  a mano en ninguno de sus textos; en un párrafo o una tabla escrita a mano queda como
  observación. Un número entre comillas en una columna que se resalta por su valor es un error.
- El libro de cargas de Excel entra en la memoria con su capítulo y se cruza con cada listado:
  luces, espesores y cargas que no cuadran quedan en las observaciones.
- `cdcrd comparar`: qué objetos faltan, son nuevos o cambian entre dos versiones de un DXF, con
  archivos de cientos de MB. Los sólidos se comparan por su forma, no por sus bytes.
- `cdcrd auditar`: revisa la tabla de piezas de un modelo sin abrir Revit (cortes por nivel, tipos,
  marcas y piezas repetidas entre modelos).
- Un proyecto se guarda en un solo archivo `.cdcrd`, con sus losas, verificaciones y textos. Las
  verificaciones se llenan en formularios o se pegan de Excel, y entran como capítulo en la memoria.
- Instalador para Windows (`nativo/instalador/`): por usuario, sin administrador, asocia `.cdcrd`
  y al desinstalar no toca proyectos ni documentos. Sin firmar.

### Verificaciones de edificio

- `verificacion_muro_especial.py`: muro estructural especial vaciado en sitio según ACI 318-25 18.10,
  al que remite el Volumen I, Título 5, 5.15.7.1: refuerzo distribuido, cortante amplificado con hn en
  pies, topes de resistencia y elementos de borde. Aún no está en `cdcrd_verificar`.
- `verificacion_muro_especial.py` calcula la flexocompresión y admite muros con ala (L, T, C, I en la
  dirección del alma): φMn por franjas con el Pu de cada combinación y en los dos sentidos del
  momento, eje neutro de cada extremo, ancho efectivo del ala, αsh y reglas de borde con ala
  comprimida. El cortante asociado a Mn se calcula y decide φ. Pide la cota donde arranca el muro y
  la cota de las fuerzas, y si no coinciden no aprueba. Las cuantías salen de la barra, la
  separación, las capas y el espesor, con barra distinta en cada dirección. Con `nivel` se revisa
  una sección por encima de la crítica. Ejemplo nuevo: `ejemplos/muro_especial_ala.json`.
  Cambio de entrada: sin `muro.cota_arranque` y `seccion_critica.cota` el veredicto es `INCOMPLETO`.
- `verificacion_muro_especial.py`: con `seccion_critica.combinaciones` la flexocompresión sale solo de
  ellas, que deben traer los dos signos y envolver a `seccion_critica`; sin ellas, un fallo en un solo
  sentido queda `INCOMPLETO`. `seccion_critica.x_referencia_momentos` traslada los momentos al
  centroide con cada axial. La salida trae cada demanda con su excentricidad y su momento trasladado,
  y avisa si la necesidad de elemento de borde se decide por menos de 5 %.
- `verificacion_muro_especial.py`: el cortante asociado a Mn se calcula caso por caso, con la parte
  sísmica de cada combinación (`Mu_Eh`, `Pu_Eh`, `Vu`, `Vu_Eh`) escalada hasta Mn y el axial de la
  combinación fijo; ya no depende del eje de los momentos. Sin esa separación no se calcula. Lleva un
  contraste con el axial creciendo con el sismo, que solo puede bajar φ a 0.60.
- Cuatro verificaciones nuevas en `calculo/verificaciones`, con entrada en JSON o CSV y salida en
  JSON o texto; cada límite cita su cláusula y la página del PDF oficial:
  - `verificacion_evacuacion.py`: ocupantes, número y capacidad de salidas, anchos y recorridos
    (Volumen V, Título 5).
  - `verificacion_rociadores.py`: área que carga cada rociador, tipo según el riesgo, repuestos,
    detector de flujo y pulsadores (Volumen V, Título 5).
  - `verificacion_pluvial.py`: bajantes, colectores y canaletas de techo, método racional, tubos y
    volumen de retención (Volumen II, Títulos 3 y 7).
  - `verificacion_residuales.py`: caudal de punta por unidades de aparato, colector, cárcamo con
    bombeo y pozos filtrantes (Volumen II, Títulos 4, 6 y 7).
- `cdcrd_verificar` (MCP `cdcrd-local`) y `cdcrd verificar` admiten `evacuacion`, `rociadores`,
  `pluvial` y `residuales`.
- La integración continua corre las pruebas de `calculo/verificaciones`.

### Corregido

- `verificacion_zapata.py` daba cerca del doble de la resistencia a cortante en una dirección que
  admite el Código en una zapata sin estribos y con cuantía cercana a la mínima. Ahora usa la
  Tabla 25 (c) del Volumen I, Título 5 (5.6.9.15, p. 352-353 del PDF), que depende del acero, y
  revisa las dos direcciones; antes solo una. **Conviene repetir las zapatas revisadas con la
  versión 0.2.0 o anterior.** El chequeo pasa a llamarse «Cortante en una direccion X» e «Y».
- `verificacion_zapata.py` ya no da CUMPLE cuando el modelo no alcanza; responde INCOMPLETO y dice
  por qué. **Conviene repetir también estas zapatas:**
  - Columna de borde o esquina: el perímetro de punzonamiento usa tres o dos lados, no cuatro. Las de
    borde piden `columna.borde_perpendicular_a`, y las dos, el momento de servicio en el centro.
  - Posición de columna desconocida: antes se tomaba como interior.
  - Momentos últimos distintos de cero: antes se ignoraban sin avisar.
  - Signos o magnitudes imposibles, o datos en otras unidades (mm, kg/cm²). Las cargas en toneladas no se detectan.
- El peralte de cada dirección es el de su capa de acero y el del punzonamiento, el promedio. Con
  `zapata.capa_inferior` se declara cuál va debajo; sin ella se usa el menor en las dos.
  Las zapatas que cumplían por muy poco pueden dejar de cumplir.

## [0.2.0] - 2026-12-24

### Portada y créditos

- La portada queda en una sola página: normativa por institución, instalación, programas y
  créditos. Las galerías y el detalle de pruebas pasan a `docs/EJEMPLOS.md`.
- `NOTICE` y `CITATION.cff` acreditan también al MOPC y al INAPA, y `NOTICE` cita el Decreto 42-05.

### CSiBridge y Tekla

- Servidor MCP de CSiBridge 27 (`mcp/bridge`): puentes de vigas T e I, postensado, etapas de
  construcción, carga móvil y lectura de resultados
  ([#105](https://github.com/dashy2004/CDCRD-Digital/pull/105)).
- Servidor MCP de Tekla Structures (`mcp/tekla`)
  ([#84](https://github.com/dashy2004/CDCRD-Digital/pull/84)).

### Dependencias

- Pillow 13, certifi 2026.10.18 y pypdf 7.3.1 corrigen avisos de seguridad (#92, #93, #94).
  Quedan dos avisos de gravedad media en Pillow, sin corrección publicada.
- Dependabot ya no propone `mcp` 2.x, incompatible con los servidores (#106).

### Instalador: actualizar de verdad los asistentes de IA

- Instalar copia la versión a una carpeta fija del usuario (`%USERPROFILE%\.cdcrd-digital\app`)
  y registra los servidores desde ahí. Antes cada asistente quedaba apuntando a la carpeta
  desde la que se corrió el instalador, y una versión nueva descargada en otra carpeta no
  llegaba a Claude/Cowork.
- Detecta la versión anterior (`version.json`, con versión, commit y huella de los
  servidores) y los registros viejos del mismo servidor, con su nombre o con otro
  (`servidor-mcp`, `revit-mcp-tools`, otros worktrees), y los reemplaza en vez de duplicarlos.
- Registra en todos los asistentes presentes: Claude (escritorio y Cowork), Claude Code
  en ámbito de usuario (`~/.claude.json`, antes un `.mcp.json` del repositorio), Codex
  (antes nunca actualizaba una entrada existente), Cursor y VS Code; omite con aviso los
  que no están. No pisa entradas ajenas con el mismo nombre y conserva variables propias
  como `CDCRD_C3D_PORT`.
- Nuevos `--dry-run`/`-Simular` y `-Silencioso`; resumen final en lenguaje simple con lo
  que hay que reiniciar. `revit-write` y `csibridge` entran en la lista de servidores.
- Un registro que apunta a una copia de git en una rama de trabajo (no `master`/`main`) se
  conserva y se avisa: puede traer herramientas que la versión instalada aún no tiene.
  `-ReemplazarDesarrollo` lo cambia por la instalada.
- Pruebas: `instalacion/pruebas/probar-registro-ia.ps1`.

### Memoria de cálculo

- Motor de memorias de cálculo en Word desde los archivos del proyecto (`calculo/memoria-diseno`)
  ([#79](https://github.com/dashy2004/CDCRD-Digital/pull/79)).
- `calculo/memoria-diseno/sin-internet/empaquetar.ps1` arma un zip con la pantalla de
  MemoriaPlus, el motor, un Python propio y el ejemplo, para usarlo en un equipo sin internet.
- `armar_datos.py` crea la carpeta de salida si no existe.

### Estructura del repositorio

- Las carpetas se agrupan por función: `mcp/` (servidores: `etabs`, `safe`, `civil3d`,
  `revit`, `revit-write`, `tekla`, `local`), `puentes/` (`beamng`, `puntos`, `terreno`,
  `losas`, `autocad-etabs`) y `calculo/` (`verificaciones`, `memoria-diseno`); la
  demostración ETABS y la validación pasan a `docs/revision-etabs/` y `docs/validacion/`.
  La raíz baja de 25 carpetas a 13.
- La normativa (`datos/`, `md/`, `corpus-reglamentos/`, `verificacion-vols/`) y su
  verificador (`tools/`) **no se mueven**: sus rutas están fijadas por `normativa-lock.json`
  y la CI las compara contra la rama base.
- Equivalencias: `servidor-mcp` → `mcp/etabs`, `servidor-mcp-safe` → `mcp/safe`,
  `servidor-mcp-civil3d` → `mcp/civil3d`, `servidor-mcp-tekla` → `mcp/tekla`,
  `revit-mcp-tools` → `mcp/revit`, `revit-mcp-write` → `mcp/revit-write`,
  `herramientas-locales` → `mcp/local`, `civil3d-beamng` → `puentes/beamng`,
  `civil3d-points-survey` → `puentes/puntos`, `civil3d-terrain-tools` → `puentes/terreno`,
  `puente-losas` → `puentes/losas`, `puente-autocad-etabs` → `puentes/autocad-etabs`,
  `herramientas` → `calculo/verificaciones`, `memoria-diseno` → `calculo/memoria-diseno`,
  `revision` → `docs/revision-etabs`, `validacion` → `docs/validacion`.
- **Para quien ya lo tenía instalado:** después de actualizar, vuelva a correr
  `instalar-cdcrd.ps1` (opción 6). Reescribe las rutas en la configuración del asistente,
  cambia en pyRevit la ruta de RevitWrite, reinstala la skill y avisa de las carpetas viejas
  que quedaron solo con archivos generados.
- Los nombres de paquete y los marcadores de datos no cambian (`puente-losas`,
  `cdcrd-civil3d-beamng`, `"origen_datos": "revit-mcp-tools/exportar_proyecto"`).

### Instalación

- `instalar-cdcrd.ps1` deja el equipo listo con la opción 6 (o `-Accion todo`): instala con
  `winget`, preguntando antes, lo que falte (Python, `uv`, SDK de .NET 10 si hay Civil 3D,
  pyRevit si hay Revit); compila e instala el puente de Civil 3D 2027 con todos sus módulos;
  en Revit instala y activa `mcp-server-for-revit-python` (viene desactivada de fábrica),
  registra RevitWrite y enciende Routes; instala la skill de memoria de cálculo y deja su
  `.zip` para Claude Desktop; y termina con la lista de lo que solo el usuario puede hacer.
  Acciones nuevas sin menú: `requisitos`, `civil3d`, `revit`, `skill`; `-InstalarRequisitos`
  autoriza las descargas. La salida de compiladores e instaladores va a `.local\logs`.
- El diagnóstico informa del SDK de .NET 10, el puente y los módulos de Civil 3D, pyRevit,
  la extensión de Revit, Routes, el emparejamiento y la skill.
- Civil 3D y Revit se detectan por `C3D\AeccDbMgd.dll` y `Revit.exe`: antes se tomaban
  carpetas vecinas como `AutoCAD Activity Insights` o `Revit Assistant 2027`.
- La salida de compilación de cualquier módulo de Civil 3D queda fuera de git.

### Civil 3D y AutoCAD

- Geotecnia 0.2.0: `gm_iniciar` arranca el Geotechnical Modeler en una sesión nueva sin abrir su panel; las demás herramientas `gm_*` ya no exigen haberlo abierto a mano.
- Recetas `generar_perfil_estratigrafico` e `isometrico_sondeos_3d` repetibles y coherentes: repetirlas ya no duplica leyenda, columnas ni sólidos; la vista de perfil sale sin las bandas por defecto del dibujo; el relleno por estrato queda visible aunque el estilo base no lo traiga; el isométrico exagera igual columnas y superficies y colorea cada superficie; los PNG salen apaisados.
- Documentos 0.2.0: `guardar_como` guarda un dibujo abierto en otra ruta y deja el documento con ese nombre, sin diálogos ni cerrar y reabrir.
- Proyectos del Geotechnical Modeler sin diálogos: listar, crear, importar los CSV de sondeos y vincular el proyecto al dibujo, con respaldo de la base antes de cada escritura (0.5.27, módulo opcional `Cdcrd.Geotecnia.V1`).
- Núcleo del puente 0.5.20 (AutoCAD 0.5.19): herramientas de escena `crear_bloque_3d`, `crear_dibujo` desde DWT, esfera en `crear_entidad`, giro explícito en `exportar_vista` y lectura de escena `scene.snapshot`. Ya estaba instalado desde una rama; con esto `master` vuelve a compilar la versión instalada.
- Documentos de la sesión (listar, abrir, activar y cerrar sin guardar, sin diálogos), cuencas de aportación (crear desde contorno y superficie, parámetros hidrológicos, estructura de descarga) y cierre de redes a presión: lectura de cualquier red, trazado desde polilínea o vértices con cobertura e inspección de conectividad y cobertura (0.5.26, módulos opcionales `Cdcrd.Documentos.V1`, `Cdcrd.Cuencas.V1` y `Cdcrd.Presion.V1` 0.2.0).
- Redes de tuberías a presión: catálogo de listas de presión, cotas sobre superficie, red explícita `PressurePipeNetwork` (tuberías, codos, tes, cruces, válvulas) con bocas alineadas y conectadas, tramo con codos automáticos y contrato verificable `CDCRD_PRESION_V1` (0.5.25, módulo opcional `Cdcrd.Presion.V1`).
- Drenaje de corredores: cunetas `Flowline_Gutter`, imbornales por método racional y red de tuberías de gravedad con catálogo métrico y contrato verificable (0.5.24, módulo opcional `Cdcrd.Drenaje.V1`).
- Espesores de pavimento en carriles, superficie Datum y cubicación de corredores (0.5.24),
  módulo opcional `Cdcrd.Cubicacion.V1`, con el hallazgo de que la reconstrucción dentro de
  la transacción que escribe los parámetros conserva los espesores anteriores.
- Clasificación de bordes de calzada y tipología por tramo con la paleta métrica (0.5.23),
  módulo opcional `Cdcrd.Tipologias.V1`, con la causa reproducida del aviso
  `Add param returned null` del visor de eventos.
- Redes a presión 0.2.1: cada codo de catálogo colocado en un quiebre de otro ángulo sale
  también como texto en `advertencias` de la inspección.
- Documentos: `cerrar_documento` reintenta una vez, activando antes el dibujo, cuando Civil
  responde «Drawing is busy» con un dibujo inactivo desde el que se abrió otro documento.

### Revit

- `mcp/revit` envía el token del emparejamiento (**MCP > Bridge > Connect**) que
  exigen las versiones actuales de `mcp-server-for-revit-python`; sin él, Revit responde
  HTTP 401 y ninguna herramienta llega a ejecutarse. El token se descifra en memoria con
  DPAPI del usuario de Windows y nunca se escribe en claro. Sin emparejar, el servidor
  se comporta como antes.

- MEP: el ensayo de `revit_mep_conectar` y `revit_mep_circuitos` hace `Commit` real dentro
  de un `TransactionGroup` que se revierte, para ver los fallos que Revit solo evalúa al
  confirmar (`commit_de_ensayo`, `ensayo_valido`); los fallos de Revit van a `errores` con
  su texto y `ok` es `false` si se pidió confirmar y la transacción no quedó `Committed`.

- Trazado MEP: la transición de diámetro junto al aparato va entre dos tuberías (Revit la
  rechaza contra el conector del aparato), el takeoff se verifica contra el ramal pedido y
  los ids `Int64` de `ElementId.Value` se aceptan. Probado en vivo con un lote de 32
  aparatos, takeoff, un conector suelto y las herramientas MCP `revit_mep_*`.

## [0.1.0] - 2026-10-31

Primera versión etiquetada. Reúne todo lo fusionado en `master` desde la apertura del
repositorio: la capa normativa con verificación de integridad, los servidores MCP de
Revit, ETABS, SAFE, Civil 3D y AutoCAD, el puente Civil 3D a BeamNG y la base documental
del repositorio. Los PRs abiertos en esta fecha (losas, memorias de diseño, estándar de
planos, README de instalación) quedan para la siguiente versión.

### Base del repositorio

- Licencia Apache 2.0 para el código, con NOTICE que separa el texto normativo del
  MIVHED; CITATION.cff; política de seguridad; plantillas de issue y PR; Dependabot;
  badges en el README; créditos de personas en CONTRIBUTORS.md.

### Civil 3D y AutoCAD

- Cubicaciones TIN y QTO nativo por regiones (0.5.22)
  ([#39](https://github.com/dashy2004/CDCRD-Digital/pull/39)).
- Targets de ancho y cota en corredor nuevo
  ([#38](https://github.com/dashy2004/CDCRD-Digital/pull/38)).
- Múltiples baselines, regiones y secciones por API
  ([#37](https://github.com/dashy2004/CDCRD-Digital/pull/37)).
- Espirales nativas SCS con pruebas y capturas reales
  ([#36](https://github.com/dashy2004/CDCRD-Digital/pull/36)).
- Peraltes por tabla, transporte corregido y evidencia nativa
  ([#35](https://github.com/dashy2004/CDCRD-Digital/pull/35)).
- Cunetas y bermas nativas con pruebas y capturas reales (0.5.17)
  ([#34](https://github.com/dashy2004/CDCRD-Digital/pull/34)).
- Validación de unidades métricas del dibujo y las secciones
  ([#4](https://github.com/dashy2004/CDCRD-Digital/pull/4)).
- API COGO, Survey, taludes y portada con evidencia
  ([#3](https://github.com/dashy2004/CDCRD-Digital/pull/3)).

### Civil 3D → BeamNG

- Recibos unificados de exportación
  ([#10](https://github.com/dashy2004/CDCRD-Digital/pull/10)).
- Validador de intercambios Civil 3D a BeamNG
  ([#8](https://github.com/dashy2004/CDCRD-Digital/pull/8)).

### ETABS

- Contratos corregidos tras captura nativa; informe admitido sin referencia de diseño
  ([#13](https://github.com/dashy2004/CDCRD-Digital/pull/13)).
- Captura de solo lectura e informe del auditor
  ([#11](https://github.com/dashy2004/CDCRD-Digital/pull/11)).

### Revit y losas

- UsoLosa sin regeneración explícita y con guardado verificado
  ([#12](https://github.com/dashy2004/CDCRD-Digital/pull/12)).
- Puente de losas Revit → motor FEM (EstructurasRD) → Excel/ETABS
  ([#5](https://github.com/dashy2004/CDCRD-Digital/pull/5)).
- Auditoría MEP de Revit e informe BIM con evidencia trazable
  ([#1](https://github.com/dashy2004/CDCRD-Digital/pull/1)).

### Transversal

- Catálogo de capacidades y diagnóstico unificado
  ([#7](https://github.com/dashy2004/CDCRD-Digital/pull/7)).
- Ejemplos de herramientas publicados; expedientes BIM privados separados del repo
  ([#2](https://github.com/dashy2004/CDCRD-Digital/pull/2)).

[0.2.0]: https://github.com/dashy2004/CDCRD-Digital/releases/tag/v0.2.0
[0.1.0]: https://github.com/dashy2004/CDCRD-Digital/releases/tag/v0.1.0
