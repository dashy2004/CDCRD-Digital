# Herramientas locales AI + BIM + CDCRD

Núcleo gratuito ejecutable en Windows, separado de las sesiones Revit/ETABS/SAFE.
Incluye una CLI y un servidor MCP de 12 herramientas para que un cliente de IA
trabaje con archivos del repo. No incluye un modelo de IA ni una interfaz web.

## Instalación

Se requiere [uv](https://docs.astral.sh/uv/getting-started/installation/).
Desde la raíz del repositorio, en PowerShell:

```powershell
.\mcp\local\instalar.ps1 -Pruebas
.\mcp\local\cdcrd.ps1 doctor
```

El instalador crea `mcp/local/.venv`, usa Python 3.13 y las versiones
de `uv.lock`. No cambia los paquetes globales. Si la política de PowerShell
bloquea el script, puede ejecutarse en un proceso temporal:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\mcp\local\instalar.ps1 -Pruebas
```

Para otros sistemas, desde esta carpeta: `uv sync --locked --python 3.13`,
seguido de `uv run --frozen cdcrd-local doctor`. La instalación y las pruebas
registradas en [VERIFICACION.md](VERIFICACION.md) corresponden a Windows.

## Catalogo y diagnostico del ecosistema

`capacidades` y `estado` comparten contratos de 12 modulos y reutilizan `doctor`.
El diagnostico es offline: no activa aplicaciones ni declara conexiones vivas.
[Comandos, estados, configuracion y limites](CAPACIDADES.md).

```powershell
.\mcp\local\cdcrd.ps1 capacidades --modulo civil3d
.\mcp\local\cdcrd.ps1 estado --json
```

## Funciones disponibles

La CLI también ofrece `validar-intercambio --modulo beamng` para comprobar las
fuentes Civil 3D → BeamNG sin crear un mapa. Reutiliza el conversor del repositorio;
sus dependencias deben estar disponibles en este mismo entorno Python:

```powershell
uv pip install --python .\mcp\local\.venv\Scripts\python.exe .\puentes\beamng
.\mcp\local\cdcrd.ps1 validar-intercambio --modulo beamng `
  --snapshot .\puentes\beamng\examples\snapshot-synthetic.json --json
```

Las opciones `--terrain-landxml`, `--terrain-surface`, `--road-landxml`,
`--road-surface` y `--road-guide` conservan el contrato del conversor.
[Comprobaciones y límites](../../puentes/beamng/docs/VALIDACION-INTERCAMBIOS.md).

Añada `--recibo RUTA.json` para guardar un recibo nuevo de la validación, con
archivos, hashes y resultado. `--evidencia ARCHIVO` adjunta evidencia existente
con comprobación de hash, sin certificar sus afirmaciones.
[Formato y límites de los recibos](../../puentes/beamng/docs/RECIBOS.md).

| Operación | Implementación y alcance |
|---|---|
| JSON → DXF | ezdxf: polígonos, capas, cotas nativas y notas; unidades `m` o `mm` |
| Inspección DXF | Entidades, capas, unidades, límites y auditoría |
| Lectura de láminas DXF | Textos, cotas y cadenas, rectángulos por tamaño y recorte a PNG; solo CLI |
| DXF → SVG/PNG/PDF | Vista del espacio modelo mediante Matplotlib sin interfaz gráfica |
| Inspección IFC | IfcOpenShell: esquema, clases, inventario y unidades declaradas |
| IFC + IDS → HTML | IfcTester: requisitos de información; estados passed/failed/incomplete |
| PDF → PNG | PDFium: una página elegida; 36–300 DPI, máximo 50 millones de píxeles |
| Inspección PDF | Páginas, medidas en puntos y texto inicial; sin OCR |
| Búsqueda CDCRD | SQLite FTS5 sobre los cinco volúmenes; cláusula, título, volumen, páginas y archivo |
| Verificadores CDCRD | Adaptadores a seis scripts existentes con sus fuentes y resultados originales |

Las salidas se crean exclusivamente: un archivo existente produce un error.
IfcClash, Pint, Pydantic y Shapely también están instalados; IfcClash queda
disponible como biblioteca, sin flujo de interferencias añadido en esta versión.

## Lectura de láminas DXF

Las órdenes `lamina …` leen un plano ajeno sin abrir un programa de CAD:
textos con su posición, cotas rotuladas frente a lo que mide su geometría,
cadenas de cotas con su suma y su cierre, elementos por tamaño con los
duplicados aparte, y un recorte en PNG para mirar una zona.

```powershell
.\mcp\local\cdcrd.ps1 lamina buscar .\planos "ESCALERA|RAMPA"
.\mcp\local\cdcrd.ps1 lamina cadenas .\planos\planta.dxf --tabla
.\mcp\local\cdcrd.ps1 lamina recorte .\planos\planta.dxf zona.png --ventana 0 0 12 8
```

[Órdenes, qué comprueba cada una y límites](docs/LECTURA-LAMINAS.md).

## Ejemplo de plano reproducible

Desde la raíz del repo:

```powershell
.\mcp\local\cdcrd.ps1 generar-dxf .\mcp\local\ejemplos\planta-ejemplo.json .\mcp\local\salidas\planta.dxf
.\mcp\local\cdcrd.ps1 inspeccionar-dxf .\mcp\local\salidas\planta.dxf
.\mcp\local\cdcrd.ps1 preview-dxf .\mcp\local\salidas\planta.dxf .\mcp\local\salidas\planta.png
.\mcp\local\cdcrd.ps1 preview-dxf .\mcp\local\salidas\planta.dxf .\mcp\local\salidas\planta.pdf
.\mcp\local\cdcrd.ps1 preview-pdf .\mcp\local\salidas\planta.pdf .\mcp\local\salidas\pagina.png
```

El JSON de entrada declara `name`, `units`, `outlines`, `dimensions` y `notes`.
Cada contorno tiene `id`, `points` y una capa opcional; las cotas tienen `p1`,
`p2` y `offset`; las notas tienen `text` y `position`. Se rechazan números no
finitos, polígonos inválidos, IDs repetidos y campos desconocidos. Las cotas
utilizan los extremos recibidos, sin inferir ajustes a los contornos.

Este esquema describe primitivas 2D y es distinto de `proyecto.json` de Revit.
El ejemplo es una planta sintética de 6 × 4 m con anotación prevista para 1:50;
el preview ajusta el encuadre, sin garantizar escala de impresión. No incorpora
cajetín, láminas ni dimensionamiento de armaduras. La apariencia y las cotas
deben revisarse también en el CAD destinatario antes de entregar un plano.

## Ejemplo de secciones y pórtico en DXF

[`ejemplos/secciones-dxf/`](ejemplos/secciones-dxf/README.md) genera cuatro
archivos `.dxf` con ezdxf —tres secciones de columna armadas y un pórtico tipo
de tres niveles— con capas separadas, estribo dibujado con su espesor y cotas
nativas en centímetros.

```powershell
python .\mcp\local\ejemplos\secciones-dxf\generar_secciones.py
```

Ese script usa la biblioteca directamente y no pasa por `generar-dxf`: el
esquema JSON de la CLI describe polígonos, cotas y notas, sin círculos ni
sombreados. Su geometría es ficticia y no sustituye cálculo ni verificación
normativa.

## Consulta y verificación normativa

```powershell
.\mcp\local\cdcrd.ps1 buscar "2.10.11" --volumen 1
.\mcp\local\cdcrd.ps1 buscar "cargas vivas" --limite 5
.\mcp\local\cdcrd.ps1 verificar masa_modal .\mcp\local\ejemplos\masa-modal.json
```

Una consulta numérica recupera coincidencias exactas; las palabras usan búsqueda
AND con ranking textual. Los IDs duplicados se conservan por volumen, archivo
y ocurrencia. El texto puede truncarse a 2,500 caracteres, con indicador
explícito. `fuente_pdf` y `version_codigo` conservan los metadatos del corpus;
pueden ser nulos cuando el archivo no los declara. La búsqueda no selecciona
el régimen normativo de un expediente ni inventa fuentes ausentes.

Chequeos disponibles: `deriva`, `escalado_cortante`, `torsion`,
`irregularidades_verticales`, `masa_modal`, `zapata`. Cada entrada debe seguir
el contrato del script correspondiente en `calculo/verificaciones/`. Los adaptadores
conservan sus límites; no convierten esos chequeos en una revisión integral.
La CLI devuelve 0 para una operación de archivos exitosa y 2 ante errores
de entrada/ejecución. IDS devuelve 1 para fallo o resultado incompleto.
Los verificadores CDCRD conservan el código de salida del script original:
hay que leer su resultado y alcance; en particular, el script de zapatas
devuelve 0 al ejecutarse incluso si reporta chequeos incompletos o fallidos.

Para IFC/IDS:

```powershell
.\mcp\local\cdcrd.ps1 inspeccionar-ifc .\modelo.ifc
.\mcp\local\cdcrd.ps1 validar-ids .\modelo.ifc .\mcp\local\salidas\ids.html --ids .\requisitos.ids
```

## Conectar un cliente de IA

El instalador genera `mcp/local/.local/mcp-config.json` con rutas de
esta máquina. Añadir la entrada `cdcrd-local` a la configuración MCP del cliente
que utilice servidores **stdio**, conservando sus entradas existentes. Esta
instalación genera el fragmento; no activa automáticamente todos los clientes.

Herramientas: `ecosistema_capacidades`, `ecosistema_estado`,
`entorno_diagnosticar`, `cdcrd_buscar`, `cdcrd_verificar`,
`cad_generar_plano`, `cad_inspeccionar`, `cad_previsualizar`, `ifc_inspeccionar`,
`ifc_validar_ids`, `pdf_inspeccionar`, `pdf_previsualizar`.

El servidor acepta entradas dentro del repo y escribe exclusivamente bajo
`mcp/local/salidas`. Las rutas de salida MCP son relativas a esa
carpeta. La CLI permite rutas explícitas. Ni el entorno, ni las salidas, ni la
configuración local se publican en Git. Para iniciar manualmente:

```powershell
.\mcp\local\cdcrd.ps1 mcp
```

## Próximas incorporaciones

La [investigación](../../docs/INVESTIGACION-HERRAMIENTAS-2026-10-08.md) y la
[matriz](../../docs/MATRIZ-HERRAMIENTAS.csv) distinguen opciones evaluadas de
funciones instaladas. Ubuntu/WSL2, una VM completa, ODA para DWG, LibreCAD,
OCR y Ollama requieren instalaciones adicionales y quedan para una etapa
posterior. RVT y archivos nativos CSI siguen usando las aplicaciones y
conectores existentes. PDF→CAD/BIM y DWG→DXF no se implementan aquí.
