# CDCRD-Digital

![CDCRD Digital: normativa trazable y herramientas para Revit, ETABS, SAFE, Civil 3D y AutoCAD](docs/assets/banner-cdcrd-digital.png)

[![Última versión](https://img.shields.io/github/v/release/dashy2004/CDCRD-Digital?label=versi%C3%B3n&color=informational)](https://github.com/dashy2004/CDCRD-Digital/releases/latest)
[![Verificación](https://github.com/dashy2004/CDCRD-Digital/actions/workflows/verify.yml/badge.svg?branch=master)](https://github.com/dashy2004/CDCRD-Digital/actions/workflows/verify.yml)
[![Licencia Apache 2.0](https://img.shields.io/badge/licencia-Apache%202.0-blue.svg)](LICENSE)

**La normativa dominicana de construcción, consultable con su página de origen y conectada
con los programas de ingeniería.** Pregunte a su asistente de IA por una cláusula, o pídale
que modele, calcule y documente en Revit, ETABS, SAFE, CSiBridge, Civil 3D o Tekla.

## Normativa incluida

| Institución | Qué está digitalizado | Alcance | Abrir |
|---|---|---|---|
| **MIVHED** · Ministerio de la Vivienda, Habitat y Edificaciones | Código de Construcción (CDCRD) | 5 volúmenes, 34 títulos, 6,580 cláusulas | [Índice](datos/INDICE.md) |
| **MOPC** · Ministerio de Obras Públicas y Comunicaciones | 9 reglamentos de edificaciones y carreteras, y un documento de referencia | 854 páginas | [Reglamentos](corpus-reglamentos/README.md) |
| **INAPA** · Instituto Nacional de Aguas Potables y Alcantarillados | Reglamento técnico hidrosanitario (2018) | 414 páginas | [Reglamento](corpus-inapa/README.md) |
| **Poder Ejecutivo** | Decreto 42-05, aguas para consumo humano | 102 páginas | [Texto](corpus-reglamentos/data/DEC-42-05.md) |

<details>
<summary><b>Ver los reglamentos del MOPC</b></summary>

| Código | Reglamento | Páginas |
|---|---|---:|
| [R-001](corpus-reglamentos/data/R-001.md) | Análisis y diseño sísmico de estructuras | 65 |
| [R-002](corpus-reglamentos/data/R-002.md) | Estacionamiento vehicular en edificaciones | 80 |
| [R-008](corpus-reglamentos/data/R-008.md) | Instalaciones sanitarias en edificaciones | 102 |
| [R-012](corpus-reglamentos/data/R-012.md) | Diseño geométrico de carreteras (la portada indica M-012) | 53 |
| [R-013](corpus-reglamentos/data/R-013.md) | Presentación de estudios y proyectos de carreteras | 77 |
| [R-014](corpus-reglamentos/data/R-014.md) | Especificaciones generales para construir carreteras | 208 |
| [R-024](corpus-reglamentos/data/R-024.md) | Estudios geotécnicos en edificaciones | 60 |
| [R-026](corpus-reglamentos/data/R-026.md) | Excavaciones en vías públicas | 27 |
| [R-033](corpus-reglamentos/data/R-033.md) | Estructuras de hormigón armado | 171 |
| [Referencia](corpus-reglamentos/data/REF-TUNEL.md) | Obras próximas al túnel Ortega y Gasset–UASD; decreto sin número, no se presenta como norma promulgada | 11 |

Varios los emitió la antigua Secretaría de Estado de Obras Públicas y Comunicaciones (SEOPC).

</details>

> **No es una publicación oficial.** Ante cualquier diferencia, manda el documento de la
> institución que lo emitió. Los reglamentos del MOPC, el del INAPA y el decreto son texto
> extraído del PDF o por OCR, sin cotejo profesional de tablas y fórmulas, y no se ha evaluado
> si siguen vigentes. En el CDCRD, las cláusulas con `"vision_ok": false` se verifican contra
> el original antes de citarlas.

## Instalar

Para Windows. Descargue el ZIP de la [última versión](https://github.com/dashy2004/CDCRD-Digital/releases/latest),
extráigalo, abra PowerShell en esa carpeta y ejecute:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1
```

Elija la opción **6**. El instalador detecta sus programas, pregunta antes de descargar lo que
falte y conecta las herramientas con Claude, Codex, Cursor o VS Code. Para actualizar, repita
los mismos pasos con la versión nueva.

¿Prefiere que lo haga su asistente? Pásele [INSTALAR-CON-IA.md](INSTALAR-CON-IA.md).

## Qué puede hacer con cada programa

| Programa | Qué hace el asistente |
|---|---|
| [Sin programas](mcp/local/README.md) | Consulta la normativa, genera DXF y revisa archivos IFC, IDS y PDF |
| [ETABS](mcp/etabs/) | Modela, carga, analiza y lee derivas, reacciones y diseño |
| [SAFE](mcp/safe/README.md) | Losas y cimentaciones: franjas, punzonamiento y presión de suelo |
| [CSiBridge](mcp/bridge/README.md) | Puentes de vigas, postensado, etapas de construcción y carga móvil |
| [Revit](mcp/revit/README.md) | Modela, arma, documenta y exporta; revisa instalaciones |
| [Civil 3D y AutoCAD](mcp/civil3d/README.md) | Superficies, corredores, drenaje, cubicación y geotecnia |
| [Tekla](mcp/tekla/README.md) | Piezas, uniones y planos de acero |
| [Word y Excel](calculo/memoria-diseno/README.md) | Memorias de cálculo a partir de los archivos del proyecto |
| [Excel de presupuesto](presupuesto/README.md) | Vuelca cantidades de Revit a las partidas y rastrea cada precio hasta su celda |

Cada guía indica qué se probó y qué falta. Hay capturas y casos resueltos en
[Ejemplos y pruebas](docs/EJEMPLOS.md).

## Créditos

- **Emil Guillen De la Cruz** ([@dashy2004](https://github.com/dashy2004)): autor del proyecto.
  Digitalización y verificación de la normativa, herramientas y pruebas en los programas.
- **Ing. Arlette Ramírez**: reglas de modelado de losas entre AutoCAD, Excel y ETABS que aplica
  el [puente de losas](puentes/losas/README.md).
- **Guillen Rosa & Associados**: constructora que confía en el programa.
- **Asistencia de desarrollo:** OpenAI Codex y Anthropic Claude.

Detalle en [CONTRIBUTORS.md](CONTRIBUTORS.md). Para participar, lea [CONTRIBUTING.md](CONTRIBUTING.md).

## Licencia y cita

El código es [Apache 2.0](LICENSE). Los textos normativos pertenecen a las instituciones que los
emitieron y se reproducen citando la fuente, conforme al artículo 41 de la Ley 65-00
([NOTICE](NOTICE)). Para citar el proyecto, use [CITATION.cff](CITATION.cff).

[Novedades](CHANGELOG.md) · [Documentación técnica](docs/TECNICO.md) · [Arquitectura](docs/ARQUITECTURA-ECOSISTEMA.md) · [Seguridad](SECURITY.md)
