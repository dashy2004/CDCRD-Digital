# Instalar CDCRD-Digital con ayuda de una IA

Esta página está escrita para dos lectores: la persona que quiere usar el
repositorio sin pelearse con la consola, y el asistente de IA al que esa persona
le pasa el enlace.

---

## Si usted es la persona

1. Descargue el repositorio (botón verde **Code → Download ZIP**) y descomprímalo,
   o clónelo con `git clone https://github.com/dashy2004/CDCRD-Digital.git`.
2. Abra la carpeta, haga clic derecho en un espacio vacío y elija
   **Abrir en Terminal** (o abra PowerShell y escriba `cd` seguido de la ruta).
3. Escriba esto y pulse Enter:

   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1
   ```

4. Aparece un menú. Elija la **6**: lo deja todo listo de una vez. Si falta un
   programa (Python, `uv`, el SDK de .NET 10 para Civil 3D o pyRevit para Revit),
   le pregunta antes de instalarlo con `winget`.
5. Al terminar, haga los pasos que el instalador le lista al final: reiniciar
   Claude desde la bandeja, emparejar Revit (**MCP → Bridge → Connect**) y abrir
   sus programas.

No hace falta ser administrador para el instalador; Windows puede pedir permiso
para los programas que instale `winget`.

Si prefiere no escribir nada, péguele a su asistente de IA el enlace del
repositorio y este mensaje: *"instálame esto siguiendo INSTALAR-CON-IA.md"*.

---

## Si usted es el asistente de IA

El objetivo es dejar al usuario con las herramientas instaladas y su cliente MCP
conectado, sin romper configuraciones que ya existan.

### Reglas

- Todo corre en Windows, en PowerShell, sin privilegios de administrador.
- No modifique nada fuera de lo que hace el instalador: el repositorio, la carpeta
  instalada `%USERPROFILE%\.cdcrd-digital`, la configuración del cliente MCP, `%APPDATA%\Autodesk\ApplicationPlugins`
  (Civil 3D), la configuración de pyRevit y `%USERPROFILE%\.claude\skills`.
- `-InstalarRequisitos` instala programas con `winget`. Pásela solo si la persona
  aceptó que se instalen; sin ella el instalador informa qué falta y sigue.
- El emparejamiento de Revit (**MCP → Bridge → Connect**) es un consentimiento de
  la persona: no lo haga usted.
- El instalador ya respalda cada archivo antes de escribirlo y vuelve a leerlo
  para confirmarlo; no reimplemente esa lógica.
- No invente rutas de Revit, ETABS, SAFE o Civil 3D: el diagnóstico las reporta.
- Nada de este repositorio se sube a ningún servicio: el corpus y los ejemplos
  son locales.

### Secuencia

```powershell
# 1. Estado del equipo, en JSON para que usted lo lea
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion diagnostico -Json

# 2. Entorno de las herramientas locales (CLI + servidor MCP de 10 herramientas)
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion locales

# 2b. Programas que falten (Python, uv, SDK .NET 10 si hay Civil 3D, pyRevit si hay Revit)
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion requisitos -InstalarRequisitos -Json

# 3. Dependencias de los servidores BIM cuyo programa esté instalado
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion bim -Json

# 3b. Complementos dentro de los programas
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion civil3d -Json
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion revit -Json
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion skill -Json

# 4. Escribir la configuración MCP en los clientes detectados
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion clientes -Json

# Todo lo anterior de una sola vez
powershell -NoProfile -ExecutionPolicy Bypass -File .\instalar-cdcrd.ps1 -Accion todo -Cliente claude-desktop -InstalarRequisitos -Json
```

`-Accion todo` devuelve `pasos_usuario`: la lista de lo que solo la persona puede
hacer. Léasela tal cual al final.

`-Accion menu` (el valor por defecto) es interactivo: no lo use usted, úselo la
persona.

### Qué devuelve el diagnóstico

`-Accion diagnostico -Json` entrega un objeto con `Python` (ruta e indicador de
64 bits), `Uv`, `Git`, `DotNetSdk10`, `Complementos` (puente y módulos de Civil 3D,
pyRevit, extensión de Revit activa, Routes, `RevitEmparejado`, skill), `Locales.Instalado`, `Programas` (ETABS, SAFE, Revit, Tekla,
Civil3D con su ruta o `null`), `Clientes` (ruta de configuración de cada cliente
y si existe) y `Corpus`. Decida a partir de ahí; no deduzca de otra forma qué hay
instalado.

### Cómo se conectan los servidores

El instalador escribe una entrada por servidor, y solo los que correspondan:

| Servidor | Se escribe cuando | Qué aporta |
|---|---|---|
| `cdcrd-local` | el entorno local está instalado | Normativa, DXF, IFC/IDS, PDF: 10 herramientas sin programas de pago |
| `fea` | ETABS está instalado | Lectura y modelado en ETABS por la OAPI |
| `safe` | SAFE está instalado | Losas y fundaciones en SAFE |
| `civil3d` | AutoCAD/Civil 3D está instalado | Puntos COGO, superficies, perfiles y secciones |
| `tekla` | Tekla Structures está instalado | Piezas, placas, tornillos, despuntes, uniones del catálogo, numeración, planos y capturas |
| `revit` | Revit está instalado | Inventario, vistas y auditoría MEP |
| `revit-write` | Revit está instalado | Escritura en Revit (pilares, armaduras, MEP) |
| `csibridge` | CSiBridge está instalado y la versión trae `mcp\bridge` | Puentes en CSiBridge |

Las rutas que quedan escritas son las de la **carpeta instalada**
(`%USERPROFILE%\.cdcrd-digital\app`), no las de la carpeta descargada: el instalador
copia ahí la versión y registra desde ahí. Así una versión nueva, descargada en
cualquier carpeta, reemplaza a la anterior en todos los asistentes al instalarla.
La versión instalada queda en `%USERPROFILE%\.cdcrd-digital\version.json` y el
último informe en `ultima-instalacion.txt`, junto a ella.

Archivos de configuración por cliente:

| Cliente | Archivo | Clave |
|---|---|---|
| Claude Desktop | `%LOCALAPPDATA%\Claude-Data\<paquete>\claude_desktop_config.json` en las versiones actuales; antes `%LOCALAPPDATA%\Packages\Claude…\LocalCache\Roaming\Claude\` (MSIX) o `%APPDATA%\Claude\`. Si la carpeta MSIX tiene un archivo `.user-data-left…`, la app ya no la lee | `mcpServers` |
| Claude Code | `%USERPROFILE%\.claude.json` (ámbito de usuario: se ve en cualquier carpeta) | `mcpServers` |
| Codex CLI | `%USERPROFILE%\.codex\config.toml` | `[mcp_servers.<nombre>]` |
| Cursor | `%USERPROFILE%\.cursor\mcp.json` | `mcpServers` |
| VS Code | `%APPDATA%\Code\User\mcp.json` | `servers` |

Cómo fusiona, en cada cliente:

- Las entradas de otros programas se conservan. Si una ajena ocupa el nombre de un
  servidor de CDCRD (por ejemplo `revit` de Autodesk), no se pisa: la de CDCRD
  queda como `<nombre>-cdcrd`.
- Un registro anterior del mismo servidor, con su nombre o con otro (rutas de la
  estructura vieja como `servidor-mcp` o `revit-mcp-tools`, otra carpeta, otro
  worktree), se **reemplaza**: queda uno solo por servidor.
- Las variables propias de una entrada (por ejemplo `CDCRD_C3D_PORT`) se conservan.
- Un registro que apunta a una copia de git en una rama de trabajo (no `master`/`main`)
  se conserva: puede traer herramientas que la versión instalada aún no tiene.
  `-ReemplazarDesarrollo` lo cambia por la instalada.
- Si nada cambia, el archivo no se reescribe. Si cambia, antes queda un respaldo
  `<archivo>.bak-cdcrd-<fecha>`.
- Un registro de CDCRD que apunta a una ruta que ya no existe y que esta versión no
  reemplaza se avisa, no se borra.
- Un asistente que no está instalado se omite con un aviso.

`--dry-run` (o `-Simular`) muestra todo esto sin escribir nada; `-Silencioso` lo
hace sin preguntas ni texto en pantalla y sale con código 1 si algo falló.

### Después de instalar

El resumen final dice qué asistentes cambiaron y cuáles hay que reiniciar. Para
Claude: cerrarlo **desde el icono de la bandeja del sistema** (clic derecho → Salir)
y volver a abrirlo; cerrar la ventana no reinicia el proceso y las herramientas no
aparecen. Las sesiones de Claude Code ya abiertas tampoco las ven hasta reabrirlas.

Los plugins y skills que Cowork muestra llegan sincronizados desde la cuenta de
claude.ai: el instalador no puede actualizarlos. La skill de memoria de cálculo se
sube a mano con el `.zip` que deja el instalador.

Para comprobarlo, una consulta que no necesita ningún programa instalado:

```powershell
.\mcp\local\cdcrd.ps1 buscar "carga viva" --limite 3
```

### Fallos conocidos y su causa real

| Síntoma | Causa |
|---|---|
| `Python was not found; run without arguments to install from the Microsoft Store` | Es el alias de la Store, no Python. Instalar desde python.org y desactivar los alias en Configuración → Aplicaciones → Alias de ejecución. |
| El cliente MCP no encuentra los paquetes | Hay dos Python: el shim del launcher y el intérprete real. La configuración debe apuntar al real, nunca a `"python"` a secas. El instalador ya resuelve la ruta real. |
| `ModuleNotFoundError: No module named 'mcp.server.fastmcp'` | El SDK `mcp` 2.x eliminó ese módulo. El instalador reinstala `mcp>=1.10,<2`. |
| `GetActiveObject` falla con ETABS abierto | ETABS y el cliente corren con distinto nivel de privilegio; COM los aísla. Los dos como administrador, o ninguno. |
| JSON de configuración corrupto tras editarlo a mano | PowerShell 5.1 escribe BOM con `Set-Content`. El instalador escribe UTF-8 sin BOM. |
| El servidor BIM no aparece en una sesión en la nube | Estos servidores hablan por COM local: solo funcionan en un cliente que corra en la misma máquina que el programa. |
| Revit: no aparece la pestaña **MCP** tras instalar | La extensión `revit-mcp-python` viene desactivada de fábrica. `-Accion revit` la activa; después, **pyRevit → Reload** o reiniciar Revit. |
| Revit responde HTTP 401, o 500 con `pairing.dpapi` en el mensaje | Falta el emparejamiento: en Revit, **MCP → Bridge → Connect** y responder Sí. La extensión devuelve 500 en vez de 401 cuando nunca se emparejó. |
| Civil 3D: el puente no compila | Falta el SDK de .NET 10 (el runtime no basta). `-Accion requisitos -InstalarRequisitos` lo instala. El detalle de cada compilación queda en `.local\logs\civil3d-*.log`. |

Asistencia de código y documentación de esta guía: Claude. Procedimiento
reproducible con Claude o Codex.
