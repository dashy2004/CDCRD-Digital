# Servidores MCP

Cada carpeta es un servidor que conecta un asistente de IA con un programa de este equipo.
`instalar-cdcrd.ps1` (opción 6) instala y registra solo los que corresponden a lo instalado,
desde la carpeta fija `%USERPROFILE%\.cdcrd-digital\app`. Un servidor nuevo se añade al
catálogo `$script:CatalogoCdcrd` de `instalacion/registro-ia.ps1`.

| Carpeta | Nombre en el asistente | Programa | Guía |
|---|---|---|---|
| [etabs/](etabs/) | `fea` | ETABS (OAPI) | [instalación](../instalacion/INSTALACION.md), [validación](etabs/docs/VALIDACION-ETABS.md), [errores conocidos](etabs/ERRORES.md) |
| [safe/](safe/README.md) | `safe` | SAFE (OAPI) | [README](safe/README.md) |
| [bridge/](bridge/README.md) | `csibridge` | CSiBridge 27 (OAPI) | [README](bridge/README.md) |
| [civil3d/](civil3d/README.md) | `civil3d` | Civil 3D / AutoCAD 2027, con puente .NET dentro del programa | [README](civil3d/README.md) |
| [autorebar/](autorebar/README.md) | `autorebar` | AutoRebar 2027 sobre AutoCAD (acero de refuerzo y planilla de despiece), por ActiveX y accesibilidad | [README](autorebar/README.md), [comandos](autorebar/docs/COMANDOS.md) |
| [revit/](revit/README.md) | `revit` | Revit 2027 vía pyRevit Routes (requiere emparejar: **MCP → Bridge → Connect**) | [README](revit/README.md) |
| [revit-write/](revit-write/README.md) | `revit-write` | Escritura en Revit y botones de pyRevit (RevitWrite) | [README](revit-write/README.md) |
| [tekla/](tekla/README.md) | `tekla` | Tekla Structures (Open API) | [README](tekla/README.md) |
| [local/](local/README.md) | `cdcrd-local` | Ninguno: normativa, DXF, IFC/IDS y PDF | [README](local/README.md) |
