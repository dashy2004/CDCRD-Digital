<#
.SYNOPSIS
    Instalador y panel de control de CDCRD-Digital.

.DESCRIPTION
    Menu interactivo para Windows PowerShell que diagnostica el equipo, instala
    las herramientas locales, conecta los servidores MCP de ETABS, SAFE, Revit,
    Civil 3D y Tekla Structures, comprueba el corpus normativo y deja configurado el asistente de IA
    que el usuario ya tenga instalado.

    Todo lo que escribe se respalda antes y se vuelve a leer para confirmarlo.
    Lo que falta en el equipo (Python, uv, SDK de .NET 10 para Civil 3D, pyRevit
    para Revit) se instala con winget solo con permiso: en el menu se pregunta
    programa por programa; sin menu hace falta -InstalarRequisitos. Windows puede
    pedir confirmacion de administrador para esos instaladores.

.PARAMETER Accion
    menu (por defecto) abre el panel. Las demas corren sin preguntar nada, para
    que un asistente de IA o un script pueda encadenarlas:
    diagnostico, requisitos, locales, bim, civil3d, revit, skill, corpus,
    clientes, todo.

.PARAMETER InstalarRequisitos
    Permite instalar con winget los programas que falten, sin preguntar.
    Solo tiene efecto fuera del menu.

.PARAMETER Cliente
    Que asistentes configurar con -Accion clientes|todo:
    claude-desktop, claude-code, codex, cursor, vscode. Vacio = los detectados.

.PARAMETER Json
    Imprime el resultado como JSON y suprime el texto decorativo.

.PARAMETER Simular
    Muestra lo que haria sin cambiar nada (tambien -DryRun o --dry-run). Sin -Accion
    simula la instalacion completa.

.PARAMETER Silencioso
    Sin menu, sin preguntas y sin texto en pantalla (tambien --silencioso o --quiet).
    Sin -Accion hace la instalacion completa. El informe queda en
    %USERPROFILE%\.cdcrd-digital\ultima-instalacion.txt y el codigo de salida es 1 si
    algo fallo.

.PARAMETER ReemplazarDesarrollo
    Sin esta opcion, un registro que apunta a una copia de git en una rama de trabajo
    (no master/main) se conserva: puede traer herramientas que master aun no tiene.

.PARAMETER Destino
    Carpeta fija donde queda instalado CDCRD-Digital y desde la que se registran las
    herramientas. Por defecto %USERPROFILE%\.cdcrd-digital\app.

.EXAMPLE
    .\instalar-cdcrd.ps1
.EXAMPLE
    .\instalar-cdcrd.ps1 --dry-run
.EXAMPLE
    .\instalar-cdcrd.ps1 -Silencioso
.EXAMPLE
    .\instalar-cdcrd.ps1 -Accion diagnostico -Json
.EXAMPLE
    .\instalar-cdcrd.ps1 -Accion todo -Cliente claude-desktop,codex
.EXAMPLE
    .\instalar-cdcrd.ps1 -Accion todo -Cliente claude-desktop -InstalarRequisitos
#>
[CmdletBinding(PositionalBinding = $false)]
param(
    [ValidateSet('menu', 'diagnostico', 'requisitos', 'locales', 'bim', 'civil3d', 'revit', 'skill', 'corpus', 'clientes', 'todo')]
    [string]$Accion = 'menu',
    [string[]]$Cliente,
    [switch]$Json,
    [switch]$SinColor,
    [switch]$InstalarRequisitos,
    [Alias('DryRun')][switch]$Simular,
    [Alias('Quiet')][switch]$Silencioso,
    [string]$Destino,
    [switch]$ReemplazarDesarrollo,
    [Parameter(ValueFromRemainingArguments = $true)][string[]]$Resto
)

$ErrorActionPreference = 'Stop'
# Opciones al estilo de otras herramientas, para quien las escriba asi.
foreach ($r in @($Resto)) {
    switch -Regex ($r) {
        '^$' { }
        '^--?(dry-run|simular)$' { $Simular = [switch]$true }
        '^--?(silencioso|quiet|silent)$' { $Silencioso = [switch]$true }
        default { throw "Opcion no reconocida: $r. Validas: --dry-run, --silencioso (o vea Get-Help .\instalar-cdcrd.ps1)" }
    }
}
if (($Simular -or $Silencioso) -and $Accion -eq 'menu') { $Accion = 'todo' }
$script:Simular = [bool]$Simular
$script:Silencioso = [bool]$Silencioso
$script:ReemplazarDesarrollo = [bool]$ReemplazarDesarrollo
$script:Raiz = $PSScriptRoot
$script:BaseRegistro = $null   # carpeta fija desde la que se registran los servidores
. (Join-Path $PSScriptRoot 'instalacion\registro-ia.ps1')
$script:ClientesValidos = @('claude-desktop', 'claude-code', 'codex', 'cursor', 'vscode')
if ($Cliente) {
    $Cliente = @($Cliente -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    $malos = @($Cliente | Where-Object { $script:ClientesValidos -notcontains $_ })
    if ($malos) { throw "Cliente no reconocido: $($malos -join ', '). Validos: $($script:ClientesValidos -join ', ')" }
}
$script:Color = -not $SinColor -and -not $Json
$script:Interactivo = ($Accion -eq 'menu')
$script:PermitirDescargas = [bool]$InstalarRequisitos
$script:RevitExtensionUrl = 'https://github.com/mcp-servers-for-revit/mcp-server-for-revit-python.git'
$script:RevitRoutesPuerto = 48884

# ---------------------------------------------------------------- presentacion

function Write-Linea {
    param([string]$Texto, [string]$Color = 'Gray')
    if ($script:Json -or $script:Silencioso) { return }
    if ($script:Color) { Write-Host $Texto -ForegroundColor $Color } else { Write-Host $Texto }
}

function Show-Banner {
    if ($script:Json -or $script:Silencioso) { return }
    Clear-Host
    $arte = @(
        '   ####  ####   ####  ####   ####  ',
        '  ##     ##  ## ##     ##  ## ##  ##',
        '  ##     ##  ## ##     ####   ##  ##',
        '  ##     ##  ## ##     ##  ## ##  ##',
        '   ####  ####   ####  ##  ## ####  ',
        '  ----------------------------------'
    )
    foreach ($l in $arte) { Write-Linea $l 'Cyan' }
    Write-Linea '   C D C R D - D I G I T A L   |   normativa trazable + BIM' 'DarkCyan'
    Write-Linea ''
}

function Write-Titulo {
    param([string]$Texto)
    Write-Linea ''
    Write-Linea "-- $Texto" 'White'
}

function Write-Estado {
    param([string]$Etiqueta, [bool]$Ok, [string]$Detalle = '')
    $marca = if ($Ok) { '[ OK ]' } else { '[ -- ]' }
    $color = if ($Ok) { 'Green' } else { 'DarkYellow' }
    $texto = '{0} {1} ' -f $marca, $Etiqueta.PadRight(39)
    if ($Detalle) { $texto += $Detalle }
    Write-Linea $texto $color
}

# ---------------------------------------------------------------- utilidades

function Get-PythonReal {
    # El interprete real, no el shim del launcher: el cliente MCP no hereda PATH.
    foreach ($cmd in @('py', 'python')) {
        $exe = Get-Command $cmd -ErrorAction SilentlyContinue
        if (-not $exe) { continue }
        try {
            $ruta = & $exe.Source -c "import sys;print(sys.executable)" 2>$null
            $bits = & $exe.Source -c "import struct;print(struct.calcsize('P')*8)" 2>$null
            if ($ruta -and (Test-Path -LiteralPath $ruta)) {
                return [pscustomobject]@{ Ruta = $ruta.Trim(); Bits = [int]$bits }
            }
        } catch { }
    }
    return $null
}

function Find-Programa {
    param([string]$Patron)
    $bases = @("$env:ProgramFiles", "${env:ProgramFiles(x86)}")
    foreach ($b in $bases) {
        if (-not $b -or -not (Test-Path -LiteralPath $b)) { continue }
        $hit = Get-ChildItem -LiteralPath $b -Directory -Recurse -Depth 1 -ErrorAction SilentlyContinue |
               Where-Object { $_.FullName -like $Patron } |
               Sort-Object FullName -Descending | Select-Object -First 1
        if ($hit) { return $hit.FullName }
    }
    return $null
}

function Find-Civil3D {
    # Carpeta "AutoCAD 20xx" que trae Civil 3D (C3D\AeccDbMgd.dll). Buscar solo
    # '*Autodesk\AutoCAD*' devolvia carpetas como "AutoCAD Activity Insights".
    $base = Join-Path $env:ProgramFiles 'Autodesk'
    if (-not (Test-Path -LiteralPath $base)) { return $null }
    $hit = Get-ChildItem -LiteralPath $base -Directory -Filter 'AutoCAD 20*' -ErrorAction SilentlyContinue |
           Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'C3D\AeccDbMgd.dll') } |
           Sort-Object Name -Descending | Select-Object -First 1
    if ($hit) { return $hit.FullName }
    return $null
}

function Find-Revit {
    # "Revit 20xx" con Revit.exe; '*Autodesk\Revit*' tambien casaba "Revit Assistant 2027".
    $base = Join-Path $env:ProgramFiles 'Autodesk'
    if (-not (Test-Path -LiteralPath $base)) { return $null }
    $hit = Get-ChildItem -LiteralPath $base -Directory -Filter 'Revit 20*' -ErrorAction SilentlyContinue |
           Where-Object { Test-Path -LiteralPath (Join-Path $_.FullName 'Revit.exe') } |
           Sort-Object Name -Descending | Select-Object -First 1
    if ($hit) { return $hit.FullName }
    return $null
}

function Update-RutaProceso {
    # Lo recien instalado con winget no aparece en el PATH de esta sesion sin esto.
    $maquina = [Environment]::GetEnvironmentVariable('Path', 'Machine')
    $usuario = [Environment]::GetEnvironmentVariable('Path', 'User')
    $env:Path = (@($maquina, $usuario) | Where-Object { $_ }) -join ';'
}

function Test-DotNetSdk10 {
    $dotnet = Get-Command dotnet -ErrorAction SilentlyContinue
    if (-not $dotnet) { return $false }
    $sdks = & $dotnet.Source --list-sdks 2>$null
    return @($sdks | Where-Object { $_ -match '^10\.' }).Count -gt 0
}

function Find-PyRevit {
    $cmd = Get-Command pyrevit -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    foreach ($r in @("$env:ProgramFiles\pyRevit-Master\bin\pyrevit.exe", "$env:APPDATA\pyRevit-Master\bin\pyrevit.exe")) {
        if (Test-Path -LiteralPath $r) { return $r }
    }
    return $null
}

function Get-EstadoComplementos {
    $plugins = Join-Path $env:APPDATA 'Autodesk\ApplicationPlugins'
    $modulos = @(Get-ChildItem -LiteralPath $plugins -Directory -Filter 'CDCRD-*.bundle' -ErrorAction SilentlyContinue |
                 Where-Object { $_.Name -notin 'CDCRD-Civil3D.bundle', 'CDCRD-AutoCAD.bundle' })
    $ini = Join-Path $env:APPDATA 'pyRevit\pyRevit_config.ini'
    $iniTexto = if (Test-Path -LiteralPath $ini) { Get-Content -LiteralPath $ini -Raw } else { '' }
    $extension = Join-Path $env:APPDATA 'pyRevit\Extensions\revit-mcp-python.extension'
    $skill = Join-Path $env:USERPROFILE '.claude\skills\memoria-de-calculo\SKILL.md'
    [pscustomobject]@{
        Civil3DPuente      = Test-Path -LiteralPath (Join-Path $plugins 'CDCRD-Civil3D.bundle\PackageContents.xml')
        Civil3DModulos     = $modulos.Count
        PyRevit            = Find-PyRevit
        RevitExtension     = Test-Path -LiteralPath $extension
        # La extension viene desactivada de fabrica (default_enabled False).
        RevitExtensionActiva = $iniTexto -match '(?ms)^\[revit-mcp-python\.extension\][^\[]*?^disabled\s*=\s*false'
        RevitRoutes        = $iniTexto -match '(?ms)^\[routes\][^\[]*?^enabled\s*=\s*true'
        RevitEmparejado    = Test-Path -LiteralPath (Join-Path $env:LOCALAPPDATA 'RevitMCPPython\pairing.dpapi')
        Skill              = Test-Path -LiteralPath $skill
    }
}

function Invoke-Registrado {
    # Corre un script hijo y guarda su salida (compiladores, pip, winget) en .local\logs.
    param([string]$Nombre, [scriptblock]$Bloque)
    $logs = Join-Path $script:Raiz '.local\logs'
    if (-not (Test-Path -LiteralPath $logs)) { New-Item -ItemType Directory -Path $logs -Force | Out-Null }
    $log = Join-Path $logs ($Nombre + '.log')
    $global:LASTEXITCODE = 0
    # En PowerShell 5.1 una linea en stderr de un programa (el aviso de pip, por ejemplo)
    # es un error terminante con 'Stop'. Aqui manda el codigo de salida.
    $ErrorActionPreference = 'Continue'
    try { & $Bloque *>&1 | Out-File -LiteralPath $log -Encoding utf8; $ok = ($LASTEXITCODE -eq 0) }
    catch { $_ | Out-File -LiteralPath $log -Append -Encoding utf8; $ok = $false }
    return [pscustomobject]@{ ok = $ok; log = $log }
}

function Confirm-Descarga {
    param([string]$Que)
    if ($script:PermitirDescargas) { return $true }
    if (-not $script:Interactivo) { return $false }
    $r = Read-Host "  Falta $Que. Instalarlo ahora con winget? (S/n)"
    return ($r -eq '' -or $r -match '^[sSyY]')
}

function Install-ConWinget {
    param([string]$Id, [string]$Que)
    if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
        Write-Estado $Que $false 'winget no esta disponible: instalelo a mano y vuelva a entrar'
        return $false
    }
    if (-not (Confirm-Descarga $Que)) {
        Write-Estado $Que $false 'sin instalar (use -InstalarRequisitos o instalelo a mano)'
        return $false
    }
    Write-Linea "Descargando e instalando $Que (puede tardar varios minutos; Windows puede pedir permiso)..." 'Cyan'
    $r = Invoke-Registrado ("winget-" + $Id) {
        winget install --id $Id --exact --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity
    }
    Update-RutaProceso
    Write-Estado $Que $r.ok $(if ($r.ok) { 'instalado' } else { "fallo: ver $($r.log)" })
    return $r.ok
}

function Get-RutaClaudeDesktop {
    # La app de Claude ha guardado su configuracion en tres sitios segun la version:
    #   1. %LOCALAPPDATA%\Claude-Data\<paquete>\   (versiones actuales de la Store)
    #   2. %LOCALAPPDATA%\Packages\Claude*\LocalCache\Roaming\Claude\   (MSIX anterior)
    #   3. %APPDATA%\Claude\   (instalador clasico)
    # Cuando la app migra a (1) deja en (2) un marcador ".user-data-left*" y ya no lee esa
    # carpeta: escribir ahi "funciona" pero la app nunca ve los servidores.
    param([string]$LocalAppData = $env:LOCALAPPDATA, [string]$AppData = $env:APPDATA)
    $nombre = 'claude_desktop_config.json'
    if ($LocalAppData) {
        $datos = Join-Path $LocalAppData 'Claude-Data'
        if (Test-Path -LiteralPath $datos) {
            $nuevo = Get-ChildItem -LiteralPath $datos -Directory -ErrorAction SilentlyContinue |
                     Sort-Object @{ Expression = { Test-Path -LiteralPath (Join-Path $_.FullName $nombre) }; Descending = $true },
                                 @{ Expression = { $_.LastWriteTime }; Descending = $true } |
                     Select-Object -First 1
            if ($nuevo) { return (Join-Path $nuevo.FullName $nombre) }
        }
        $paquetes = Join-Path $LocalAppData 'Packages'
        if (Test-Path -LiteralPath $paquetes) {
            foreach ($p in @(Get-ChildItem -LiteralPath $paquetes -Directory -Filter 'Claude*' -ErrorAction SilentlyContinue)) {
                $carpeta = Join-Path $p.FullName 'LocalCache\Roaming\Claude'
                if (-not (Test-Path -LiteralPath $carpeta)) { continue }
                $abandonada = @(Get-ChildItem -LiteralPath $carpeta -Force -Filter '.user-data-left*' -ErrorAction SilentlyContinue).Count -gt 0
                if (-not $abandonada) { return (Join-Path $carpeta $nombre) }
            }
        }
    }
    if ($AppData) { return (Join-Path $AppData (Join-Path 'Claude' $nombre)) }
    return $nombre
}

function Get-RutasClienteIA {
    # Claude Code va en el ambito de usuario (~/.claude.json): antes se escribia un
    # .mcp.json en el repositorio y solo se veia abriendo Claude Code en esa carpeta.
    param([string]$Hogar = $HOME, [string]$LocalAppData = $env:LOCALAPPDATA, [string]$AppData = $env:APPDATA)
    [pscustomobject]@{
        'claude-desktop' = Get-RutaClaudeDesktop -LocalAppData $LocalAppData -AppData $AppData
        'claude-code'    = Join-Path $Hogar '.claude.json'
        'codex'          = Join-Path $Hogar '.codex\config.toml'
        'cursor'         = Join-Path $Hogar '.cursor\mcp.json'
        'vscode'         = if ($AppData) { Join-Path $AppData 'Code\User\mcp.json' } else { Join-Path $Hogar '.config/Code/User/mcp.json' }
    }
}

function Test-ClienteIAPresente {
    # Instalado = su carpeta de configuracion existe. Claude Code guarda ~/.claude.json
    # junto a la carpeta ~/.claude; la carpeta de usuario por si sola no prueba nada.
    param([string]$Cliente, [string]$Ruta)
    if (Test-Path -LiteralPath $Ruta) { return $true }
    $carpeta = Split-Path -Parent $Ruta
    if ($Cliente -eq 'claude-code') { return Test-Path -LiteralPath (Join-Path $carpeta '.claude') }
    return Test-Path -LiteralPath $carpeta
}

function ConvertTo-HashtableCompat {
    # ConvertFrom-Json -AsHashtable no existe en Windows PowerShell 5.1.
    param($Objeto)
    if ($null -eq $Objeto) { return $null }
    if ($Objeto -is [System.Collections.IDictionary]) {
        $h = @{}
        foreach ($k in $Objeto.Keys) { $h[$k] = ConvertTo-HashtableCompat $Objeto[$k] }
        return $h
    }
    if ($Objeto -is [System.Management.Automation.PSCustomObject]) {
        $h = @{}
        foreach ($p in $Objeto.PSObject.Properties) { $h[$p.Name] = ConvertTo-HashtableCompat $p.Value }
        return $h
    }
    if ($Objeto -is [System.Array]) {
        $lista = New-Object System.Collections.ArrayList
        foreach ($i in $Objeto) { [void]$lista.Add((ConvertTo-HashtableCompat $i)) }
        return , $lista.ToArray()
    }
    return $Objeto
}

function Save-Texto {
    # Escribe UTF-8 SIN BOM: Set-Content en PowerShell 5.1 mete BOM y rompe JSON/py.
    param([string]$Ruta, [string]$Texto)
    $dir = Split-Path -Parent $Ruta
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    if (Test-Path -LiteralPath $Ruta) {
        Copy-Item -LiteralPath $Ruta -Destination "$Ruta.bak-$(Get-Date -Format yyyyMMdd-HHmmss)"
    }
    [System.IO.File]::WriteAllText($Ruta, $Texto, (New-Object System.Text.UTF8Encoding($false)))
}

# ---------------------------------------------------------------- diagnostico

function Get-Diagnostico {
    $py = Get-PythonReal
    $uv = Get-Command uv -ErrorAction SilentlyContinue
    $git = Get-Command git -ErrorAction SilentlyContinue
    $venv = Join-Path $script:Raiz 'mcp\local\.venv\Scripts\python.exe'
    $rutas = Get-RutasClienteIA

    $clientes = @{}
    foreach ($n in 'claude-desktop', 'claude-code', 'codex', 'cursor', 'vscode') {
        $r = $rutas.$n
        $clientes[$n] = [pscustomobject]@{
            Ruta      = $r
            Instalado = Test-ClienteIAPresente $n $r
        }
    }

    [pscustomobject]@{
        Repo       = $script:Raiz
        Windows    = [string][System.Environment]::OSVersion.Version
        PowerShell = [string]$PSVersionTable.PSVersion
        Python     = $py
        Uv         = if ($uv) { $uv.Source } else { $null }
        Git        = if ($git) { $git.Source } else { $null }
        DotNetSdk10 = Test-DotNetSdk10
        Complementos = Get-EstadoComplementos
        Locales    = [pscustomobject]@{
            Instalado = Test-Path -LiteralPath $venv
            Python    = $venv
        }
        Programas  = [pscustomobject]@{
            ETABS    = Find-Programa '*Computers and Structures\ETABS*'
            SAFE     = Find-Programa '*Computers and Structures\SAFE*'
            Revit    = Find-Revit
            Civil3D  = Find-Civil3D
            Tekla    = Find-Programa '*\Tekla Structures*'
            CSiBridge = Find-Programa '*Computers and Structures\CSiBridge*'
        }
        Instalacion = [pscustomobject]@{
            Carpeta = Get-CarpetaInstalacion
            Version = Read-VersionInstalada (Get-CarpetaInstalacion)
        }
        Clientes   = [pscustomobject]$clientes
        Corpus     = [pscustomobject]@{
            Indice    = Test-Path -LiteralPath (Join-Path $script:Raiz 'datos\INDICE.md')
            Maquina   = Test-Path -LiteralPath (Join-Path $script:Raiz 'datos\machine')
            Reglamentos = Test-Path -LiteralPath (Join-Path $script:Raiz 'corpus-reglamentos')
        }
    }
}

function Show-Diagnostico {
    param($D)
    Write-Titulo 'Que hay en este equipo'
    Write-Estado 'Windows / PowerShell' $true "$($D.Windows)  |  PS $($D.PowerShell)"
    Write-Estado 'Python 64 bits' ($null -ne $D.Python -and $D.Python.Bits -eq 64) $(if ($D.Python) { "$($D.Python.Bits) bits  |  $($D.Python.Ruta)" } else { 'no encontrado: instalar desde python.org' })
    Write-Estado 'uv (gestor del entorno local)' ($null -ne $D.Uv) $(if ($D.Uv) { $D.Uv } else { 'falta: https://docs.astral.sh/uv/' })
    Write-Estado 'git' ($null -ne $D.Git) $D.Git
    Write-Estado 'Herramientas locales instaladas' $D.Locales.Instalado $(if ($D.Locales.Instalado) { $D.Locales.Python } else { 'opcion 2 del menu' })

    Write-Titulo 'Programas de calculo y BIM'
    foreach ($p in 'ETABS', 'SAFE', 'Revit', 'Civil3D', 'Tekla', 'CSiBridge') {
        $v = $D.Programas.$p
        Write-Estado $p ($null -ne $v) $(if ($v) { $v } else { 'no instalado en este equipo' })
    }

    $c = $D.Complementos
    Write-Titulo 'Complementos dentro de los programas'
    if ($D.Programas.Civil3D) {
        Write-Estado 'SDK de .NET 10 (compila Civil 3D)' $D.DotNetSdk10 $(if (-not $D.DotNetSdk10) { 'falta: opcion 6 lo instala' })
        Write-Estado 'Puente de Civil 3D' $c.Civil3DPuente $(if ($c.Civil3DPuente) { "$($c.Civil3DModulos) modulos" } else { 'opcion 3' })
    }
    if ($D.Programas.Revit) {
        Write-Estado 'pyRevit' ($null -ne $c.PyRevit) $(if ($c.PyRevit) { $c.PyRevit } else { 'falta: opcion 6 lo instala' })
        Write-Estado 'Extension revit-mcp-python activa' ($c.RevitExtension -and $c.RevitExtensionActiva)
        Write-Estado 'pyRevit Routes encendido' $c.RevitRoutes
        Write-Estado 'Revit emparejado con el asistente' $c.RevitEmparejado $(if (-not $c.RevitEmparejado) { 'en Revit: MCP > Bridge > Connect' })
    }
    Write-Estado 'Skill de memoria de calculo' $c.Skill $(if (-not $c.Skill) { 'opcion 8' })

    Write-Titulo 'Version instalada de CDCRD-Digital'
    $v = $D.Instalacion.Version
    Write-Estado 'Instalacion anterior' ($null -ne $v) $(if ($v) { "$($v.version) ($($v.commit)) del $($v.fecha) en $($D.Instalacion.Carpeta)" } else { 'ninguna: esta sera la primera' })

    Write-Titulo 'Asistentes de IA detectados'
    foreach ($n in 'claude-desktop', 'claude-code', 'codex', 'cursor', 'vscode') {
        $c = $D.Clientes.$n
        Write-Estado $n $c.Instalado $c.Ruta
    }

    Write-Titulo 'Corpus normativo en el repositorio'
    Write-Estado 'Indice de los 5 volumenes' $D.Corpus.Indice 'datos\INDICE.md'
    Write-Estado 'Tablas listas para calculo' $D.Corpus.Maquina 'datos\machine\'
    Write-Estado 'Reglamentos complementarios' $D.Corpus.Reglamentos 'corpus-reglamentos\'
    Write-Linea ''
}

# ---------------------------------------------------------------- instalacion

function Install-Locales {
    $script = Join-Path $script:Raiz 'mcp\local\instalar.ps1'
    if (-not (Test-Path -LiteralPath $script)) { throw "No existe $script" }
    if (-not (Get-Command uv -ErrorAction SilentlyContinue)) {
        Install-ConWinget 'astral-sh.uv' 'uv (gestor del entorno local)' | Out-Null
    }
    if (-not (Get-Command uv -ErrorAction SilentlyContinue)) {
        Write-Linea 'Falta uv. Instalelo con este comando y vuelva a entrar:' 'Yellow'
        Write-Linea '  winget install --id astral-sh.uv --exact' 'Yellow'
        return [pscustomobject]@{ ok = $false; motivo = 'falta uv' }
    }
    Write-Linea 'Creando el entorno bloqueado y corriendo las pruebas...' 'Cyan'
    & powershell -NoProfile -ExecutionPolicy Bypass -File $script -Pruebas
    $ok = $LASTEXITCODE -eq 0
    Write-Estado 'Herramientas locales' $ok
    return [pscustomobject]@{ ok = $ok }
}

function Get-ServidoresMcp {
    # $Base es la carpeta que queda escrita en el asistente (la instalacion fija); los
    # archivos se comprueban en la carpeta desde la que corre el instalador.
    param($D, [string]$Base = $(if ($script:BaseRegistro) { $script:BaseRegistro } else { $script:Raiz }))
    $servidores = [ordered]@{}

    if ($D.Locales.Instalado) {
        $servidores['cdcrd-local'] = [pscustomobject]@{
            command = Join-Path $Base 'mcp\local\.venv\Scripts\python.exe'
            args    = @('-m', 'cdcrd_local.server')
            env     = @{ CDCRD_REPO_ROOT = $Base; PYTHONUTF8 = '1' }
            motivo  = 'CLI y 10 herramientas locales (normativa, DXF, IFC, PDF)'
        }
    }
    if ($D.Python) {
        foreach ($m in $script:CatalogoCdcrd) {
            $ruta = "mcp\$($m.carpeta)\src\server.py"
            if (-not (Test-Path -LiteralPath (Join-Path $script:Raiz $ruta))) { continue }
            if (-not $D.Programas.($m.requiere)) { continue }
            $servidores[$m.nombre] = [pscustomobject]@{
                command = $D.Python.Ruta
                args    = @(Join-Path $Base $ruta)
                env     = @{ PYTHONUTF8 = '1' }
                motivo  = "$($m.requiere) detectado en este equipo"
            }
        }
    }
    return $servidores
}

function Install-DependenciasBim {
    param($D, $Servidores)
    if (-not $D.Python) { return }
    $reqs = @{}
    foreach ($m in $script:CatalogoCdcrd) { $reqs[$m.nombre] = "mcp\$($m.carpeta)\requirements.txt" }
    foreach ($n in $Servidores.Keys) {
        if (-not $reqs.ContainsKey($n)) { continue }
        $r = Join-Path $script:Raiz $reqs[$n]
        if (-not (Test-Path -LiteralPath $r)) { continue }
        Write-Linea "Instalando dependencias de $n ..." 'Cyan'
        & $D.Python.Ruta -m pip install -r $r --quiet
        Write-Estado "dependencias $n" ($LASTEXITCODE -eq 0)
    }
    if ($Servidores.Contains('tekla')) { Install-PuenteTekla | Out-Null }
    # El fallo numero uno de la instalacion original: SDK mcp 2.x sin fastmcp.
    & $D.Python.Ruta -c "from mcp.server.fastmcp import FastMCP" 2>$null
    if ($LASTEXITCODE -ne 0) {
        Write-Linea 'El paquete mcp instalado no trae fastmcp (SDK 2.x). Corrigiendo a 1.x...' 'Yellow'
        & $D.Python.Ruta -m pip install "mcp>=1.10,<2" --force-reinstall --quiet
    }
}

function Install-PuenteTekla {
    # El servidor de Tekla habla con Open API por un puente .NET que se compila en cada equipo.
    $compilar = Join-Path $script:Raiz 'mcp\tekla\puente\compilar.ps1'
    Write-Linea 'Compilando el puente de Tekla ...' 'Cyan'
    $detalle = ''
    try { & $compilar | Out-Null } catch { $detalle = $_.Exception.Message }
    $exe = Join-Path $script:Raiz 'mcp\tekla\puente\TeklaPuente.exe'
    $ok = (Test-Path -LiteralPath $exe) -and -not $detalle
    Write-Estado 'puente de Tekla' $ok $detalle
    return $ok
}

function Install-Requisitos {
    # Solo lo que hace falta para lo que este equipo tiene instalado.
    param($D)
    Write-Titulo 'Programas que faltan'
    $hizo = $false
    if (-not $D.Python -or $D.Python.Bits -ne 64) {
        Install-ConWinget 'Python.Python.3.13' 'Python 3.13 de 64 bits' | Out-Null; $hizo = $true
    }
    if (-not $D.Uv) { Install-ConWinget 'astral-sh.uv' 'uv (gestor del entorno local)' | Out-Null; $hizo = $true }
    if ($D.Programas.Civil3D -and -not $D.DotNetSdk10) {
        Install-ConWinget 'Microsoft.DotNet.SDK.10' 'SDK de .NET 10 (compila el puente de Civil 3D)' | Out-Null; $hizo = $true
    }
    if ($D.Programas.Revit -and -not $D.Complementos.PyRevit) {
        Install-ConWinget 'pyRevit.pyRevit' 'pyRevit (canal entre Revit y el asistente)' | Out-Null; $hizo = $true
    }
    if (-not $hizo) { Write-Estado 'Nada que instalar' $true }
}

function Install-Civil3D {
    param($D)
    Write-Titulo 'Civil 3D: puente y modulos'
    $c3d = $D.Programas.Civil3D
    if (-not $c3d) { Write-Estado 'Civil 3D' $false 'no instalado en este equipo'; return @() }
    if ((Split-Path $c3d -Leaf) -ne 'AutoCAD 2027') {
        Write-Estado 'Civil 3D 2027' $false "encontrado $c3d; el puente se compila solo para 2027"
        return @()
    }
    if (-not (Test-DotNetSdk10)) {
        Write-Estado 'SDK de .NET 10' $false 'falta para compilar: opcion 6 o -Accion requisitos -InstalarRequisitos'
        return @()
    }
    $dir = Join-Path $script:Raiz 'mcp\civil3d'
    # Primero el puente (los modulos se cargan dentro de el); AutoCAD solo carga en AutoCAD sin Civil.
    $scripts = @('instalar.ps1', 'instalar-autocad.ps1') +
               @(Get-ChildItem -LiteralPath $dir -Filter 'instalar-*.ps1' | Where-Object Name -ne 'instalar-autocad.ps1' |
                 Sort-Object Name | ForEach-Object Name)
    Write-Linea "Compilando $($scripts.Count) componentes; tarda un par de minutos..." 'Cyan'
    $resultado = @()
    foreach ($s in $scripts) {
        $ruta = Join-Path $dir $s
        $parametro = if ($s -eq 'instalar-autocad.ps1') { '-AutoCADPath' } else { '-Civil3DPath' }
        $r = Invoke-Registrado ("civil3d-" + [IO.Path]::GetFileNameWithoutExtension($s)) {
            & powershell -NoProfile -ExecutionPolicy Bypass -File $ruta $parametro $c3d
        }
        $etiqueta = if ($s -eq 'instalar.ps1') { 'puente' } else { $s -replace '^instalar-|\.ps1$', '' }
        Write-Estado "civil3d $etiqueta" $r.ok $(if (-not $r.ok) { "ver $($r.log)" })
        $resultado += [pscustomobject]@{ componente = $etiqueta; ok = $r.ok; log = $r.log }
    }
    Write-Linea 'Se activan la proxima vez que abra Civil 3D (CDCRDMCPINFO muestra el estado).' 'Cyan'
    return $resultado
}

function Install-Revit {
    param($D)
    Write-Titulo 'Revit: pyRevit, extensiones y Routes'
    if (-not $D.Programas.Revit) { Write-Estado 'Revit' $false 'no instalado en este equipo'; return $null }
    $pyrevit = Find-PyRevit
    if (-not $pyrevit) {
        Write-Estado 'pyRevit' $false 'falta: opcion 6 o -Accion requisitos -InstalarRequisitos'
        return $null
    }
    $extension = Join-Path $env:APPDATA 'pyRevit\Extensions\revit-mcp-python.extension'
    $pasos = [ordered]@{}
    if (-not (Test-Path -LiteralPath $extension)) {
        $pasos['extension revit-mcp-python'] = (Invoke-Registrado 'revit-extension' {
            & $pyrevit extend ui revit-mcp-python $script:RevitExtensionUrl }).ok
    }
    # Viene con default_enabled False: sin esto Revit no carga el boton Connect ni el endpoint.
    $pasos['extension activada'] = (Invoke-Registrado 'revit-activar' { & $pyrevit extensions enable revit-mcp-python }).ok
    $write = Join-Path $script:Raiz 'mcp\revit-write'
    $rutas = & $pyrevit extensions paths 2>$null
    # Antes de reorganizar el repositorio RevitWrite estaba en <repo>\revit-mcp-write:
    # esa ruta ya no existe y pyRevit la seguiria buscando.
    foreach ($vieja in @($rutas | Where-Object { $_ -match '(?i)\\revit-mcp-write\s*$' } | ForEach-Object { $_.Trim() })) {
        if (-not (Test-Path -LiteralPath $vieja)) {
            $pasos['ruta vieja de RevitWrite retirada'] = (Invoke-Registrado 'revit-ruta-vieja' { & $pyrevit extensions paths forget $vieja }).ok
        }
    }
    # Si ya hay otra copia de RevitWrite registrada y existe, no se agrega una segunda:
    # Revit mostraria la pestana dos veces. Se avisa de donde sigue cargando.
    $otras = @($rutas | ForEach-Object { "$_".Trim() } |
               Where-Object { $_ -match '(?i)\\(mcp\\revit-write|revit-mcp-write)$' -and $_ -ne $write -and (Test-Path -LiteralPath $_) })
    if ($otras) {
        Write-Estado 'botones RevitWrite' $true "siguen cargando desde $($otras -join '; ')"
    } elseif (-not ($rutas -match [regex]::Escape($write))) {
        $pasos['botones RevitWrite'] = (Invoke-Registrado 'revit-revitwrite' { & $pyrevit extensions paths add $write }).ok
    }
    $pasos['Routes encendido'] = (Invoke-Registrado 'revit-routes' {
        & $pyrevit configs routes enable
        & $pyrevit configs routes port $script:RevitRoutesPuerto }).ok
    foreach ($k in $pasos.Keys) { Write-Estado $k $pasos[$k] }
    $emparejado = (Get-EstadoComplementos).RevitEmparejado
    Write-Estado 'Revit emparejado con el asistente' $emparejado $(if (-not $emparejado) { 'falta un paso suyo, ver el final' })
    return [pscustomobject]@{ pasos = $pasos; emparejado = $emparejado }
}

function Install-Skill {
    Write-Titulo 'Memoria de calculo (skill)'
    $script = Join-Path $script:Raiz 'calculo\memoria-diseno\instalar-skill.ps1'
    $r = Invoke-Registrado 'skill-memoria' { & powershell -NoProfile -ExecutionPolicy Bypass -File $script }
    Write-Estado 'motor y skill para Claude Code' $r.ok $(if (-not $r.ok) { "ver $($r.log)" })
    $skill = Join-Path $env:USERPROFILE '.claude\skills\memoria-de-calculo\SKILL.md'
    if (-not (Test-Path -LiteralPath $skill)) { return [pscustomobject]@{ ok = $false } }
    # Claude Desktop (chat) no lee ~/.claude/skills: se sube un .zip con separadores "/".
    $zip = Join-Path $script:Raiz '.local\memoria-de-calculo.zip'
    New-Item -ItemType Directory -Path (Split-Path $zip) -Force | Out-Null
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $archivo = [IO.Compression.ZipFile]::Open($zip, 'Create')
    try { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archivo, $skill, 'memoria-de-calculo/SKILL.md') }
    finally { $archivo.Dispose() }
    Write-Estado 'paquete para subir a Claude Desktop' $true $zip
    return [pscustomobject]@{ ok = $r.ok; zip = $zip }
}

function Get-RestosEstructuraAnterior {
    # Carpetas de antes de la reorganizacion que git no borra porque solo guardan
    # archivos ignorados (.venv, bin, obj, salidas, _log). No se borran solas: pueden
    # tener salidas del usuario.
    $viejas = 'servidor-mcp', 'servidor-mcp-safe', 'servidor-mcp-civil3d', 'servidor-mcp-tekla',
              'revit-mcp-tools', 'revit-mcp-write', 'herramientas-locales', 'civil3d-beamng',
              'civil3d-points-survey', 'civil3d-terrain-tools', 'puente-losas', 'puente-autocad-etabs',
              'herramientas', 'memoria-diseno', 'revision', 'validacion'
    @($viejas | ForEach-Object { Join-Path $script:Raiz $_ } | Where-Object { Test-Path -LiteralPath $_ })
}

function Show-PasosFinales {
    # Lo que ningun script puede ni debe hacer por el usuario.
    param($D, $Clientes = @())
    $c = Get-EstadoComplementos
    $pasos = @(Get-PasosReinicio $Clientes)
    $restos = Get-RestosEstructuraAnterior
    if ($restos) {
        $pasos += "Quedan carpetas de la estructura anterior del repositorio (solo archivos generados). Revise si guardan algo suyo (salidas, _log) y borrelas: $($restos -join '; ')"
    }
    if ($D.Programas.Revit) {
        if (Get-Process -Name Revit -ErrorAction SilentlyContinue) {
            $pasos += 'Revit esta abierto: guarde y reinicielo (o pyRevit > Reload) para cargar lo instalado.'
        }
        if (-not $c.RevitEmparejado) {
            $pasos += 'En Revit: MCP > Bridge > Connect y responda Si. Debe aparecer "Paired."'
        }
    }
    if ($c.Civil3DPuente) { $pasos += 'Abra Civil 3D: el puente arranca solo. CDCRDMCPINFO muestra su estado.' }
    if ($D.Programas.ETABS -or $D.Programas.SAFE) {
        $pasos += 'ETABS y SAFE: abralos con el mismo nivel de permisos que Claude (los dos como administrador, o ninguno).'
    }
    $zip = Join-Path $script:Raiz '.local\memoria-de-calculo.zip'
    if (Test-Path -LiteralPath $zip) {
        $pasos += "Para la memoria de calculo en el chat de Claude: Configuracion > Capacidades > Skills > subir $zip"
    }
    return $pasos
}

# ---------------------------------------------------------------- clientes IA

function Merge-JsonMcp {
    # Agrega o actualiza entradas en un JSON de asistente; devuelve los nombres que quedaron.
    param([string]$Ruta, [System.Collections.IDictionary]$Entradas, [string]$Clave = 'mcpServers')
    Update-ConfigJson -Ruta $Ruta -Nuevas $Entradas -Clave $Clave | Out-Null
    return @((Read-JsonOrdenado $Ruta)[$Clave].Keys)
}

function Set-ClientesIA {
    # Registra los servidores en todos los asistentes presentes. Los que no estan se
    # omiten con un aviso (Cursor y VS Code, en silencio: son opcionales).
    param($D, $Servidores, [string[]]$Objetivo, [switch]$Simular, $Rutas = (Get-RutasClienteIA))
    $limpias = [ordered]@{}
    foreach ($n in $Servidores.Keys) {
        $s = $Servidores[$n]
        $limpias[$n] = [ordered]@{ command = $s.command; args = @($s.args); env = $s.env }
    }
    if (-not $limpias.Count) {
        Write-Linea 'No hay servidores que conectar todavia: instale primero las herramientas locales (opcion 2).' 'Yellow'
        return @()
    }

    Write-Titulo $(if ($Simular) { 'Asistentes de IA (simulacion: no se escribe nada)' } else { 'Asistentes de IA' })
    $resultado = @()
    foreach ($n in $script:ClientesValidos) {
        if ($Objetivo -and $Objetivo -notcontains $n) { continue }
        $ruta = $Rutas.$n
        $nombre = $script:NombresClienteIA[$n]
        if (-not $Objetivo -and -not (Test-ClienteIAPresente $n $ruta)) {
            if ($n -in 'claude-desktop', 'claude-code', 'codex') {
                Write-Estado $nombre $false 'no esta instalado en este equipo: se omitio'
                $resultado += [pscustomobject]@{ cliente = $n; nombre = $nombre; ruta = $ruta; presente = $false; ok = $true
                                                 escrito = $false; cambios = @(); respaldo = $null; error = $null }
            }
            continue
        }
        try {
            $r = switch ($n) {
                'codex'  { Update-ConfigToml -Ruta $ruta -Nuevas $limpias -Simular:$Simular }
                'vscode' { Update-ConfigJson -Ruta $ruta -Nuevas $limpias -Clave 'servers' -Simular:$Simular }
                default  { Update-ConfigJson -Ruta $ruta -Nuevas $limpias -Simular:$Simular }
            }
            Write-Estado $nombre $true (Format-Cambios $r.cambios $Simular)
            foreach ($c in @($r.cambios | Where-Object { $_.accion -in 'reemplazada', 'actualizada', 'conservada', 'rota', 'desarrollo' })) {
                Write-Linea "         $($c.nombre): $($c.detalle)" $(if ($c.accion -eq 'rota') { 'Yellow' } else { 'DarkGray' })
            }
            if ($r.respaldo) { Write-Linea "         respaldo: $($r.respaldo)" 'DarkGray' }
            $resultado += [pscustomobject]@{ cliente = $n; nombre = $nombre; ruta = $ruta; presente = $true; ok = $true
                                             escrito = $r.escrito; cambios = $r.cambios; respaldo = $r.respaldo; error = $null }
        } catch {
            Write-Estado $nombre $false $_.Exception.Message
            $resultado += [pscustomobject]@{ cliente = $n; nombre = $nombre; ruta = $ruta; presente = $true; ok = $false
                                             escrito = $false; cambios = @(); respaldo = $null; error = $_.Exception.Message }
        }
    }
    return $resultado
}

function Get-PasosReinicio {
    # Lo que hay que reiniciar segun lo que de verdad cambio.
    param($Clientes)
    $textos = @{
        'claude-desktop' = 'Cierre Claude por completo (clic derecho en su icono junto al reloj > Salir) y vuelva a abrirlo. Asi Claude y Cowork cargan las herramientas nuevas.'
        'claude-code'    = 'Cierre y vuelva a abrir Claude Code: las sesiones que ya estaban abiertas no ven las herramientas nuevas.'
        'codex'          = 'Cierre y vuelva a abrir Codex.'
        'cursor'         = 'Cierre y vuelva a abrir Cursor.'
        'vscode'         = 'Cierre y vuelva a abrir VS Code.'
    }
    return @($Clientes | Where-Object { $_.escrito } | ForEach-Object { $textos[$_.cliente] })
}

function Invoke-CopiaEstable {
    # Deja la version en la carpeta fija y hace que todo lo que sigue se instale y se
    # registre desde ahi.
    Write-Titulo 'Instalacion en una carpeta fija'
    $destino = if ($script:Destino) { $script:Destino } else { Get-CarpetaInstalacion }
    $viejas = @(Get-RestosEstructuraAnterior | ForEach-Object { Split-Path -Leaf $_ })
    try {
        $r = Install-CopiaEstable -Origen $script:Raiz -Destino $destino -CarpetasRaizExcluidas $viejas -Simular:$script:Simular
    } catch {
        Write-Estado 'Copia de CDCRD-Digital' $false $_.Exception.Message
        return [pscustomobject]@{ ok = $false; destino = $destino; detalle = $_.Exception.Message; previa = $null; nueva = $null; copiado = $false }
    }
    if ($r.previa) {
        Write-Estado 'Version anterior encontrada' $true "$($r.previa.version) ($($r.previa.commit), huella $($r.previa.huella)) del $($r.previa.fecha)"
    } else {
        Write-Estado 'Version anterior encontrada' $true 'ninguna: primera instalacion'
    }
    if ($r.nueva) {
        Write-Estado 'Version que se instala' $true "$($r.nueva.version) ($($r.nueva.commit), huella $($r.nueva.huella))"
    }
    $detalle = if ($r.detalle) { $r.detalle } else { "$($r.archivos) archivos en $($r.destino)" }
    if ($r.retirados) { $detalle += "; $($r.retirados) archivos de la version anterior retirados" }
    Write-Estado 'Copia de CDCRD-Digital' $r.ok $detalle
    $script:BaseRegistro = $r.destino
    if ($r.ok -and -not $script:Simular) { $script:Raiz = $r.destino }
    return $r
}

function Write-InformeFinal {
    # Resumen en lenguaje simple; tambien queda en un archivo junto a la instalacion.
    param($Copia, $Clientes, [string[]]$Pasos)
    $lineas = @()
    $lineas += $(if ($script:Simular) { 'SIMULACION: no se cambio nada en este equipo.' } else { 'Resultado de la instalacion de CDCRD-Digital' })
    if ($Copia -and $Copia.nueva) {
        $antes = if ($Copia.previa) { "antes: $($Copia.previa.version) ($($Copia.previa.commit))" } else { 'no habia una version anterior' }
        $lineas += "Version $($Copia.nueva.version) ($($Copia.nueva.commit)) en $($Copia.destino); $antes."
    } elseif ($Copia) { $lineas += "Carpeta instalada: $($Copia.destino)." }
    foreach ($c in @($Clientes)) {
        if (-not $c.presente) { $lineas += "- $($c.nombre): no esta instalado en este equipo; se omitio." }
        elseif (-not $c.ok) { $lineas += "- $($c.nombre): NO se pudo configurar ($($c.error))." }
        else { $lineas += "- $($c.nombre): $(Format-Cambios $c.cambios $script:Simular)." }
    }
    if ($Pasos) {
        $lineas += 'Ahora haga esto:'
        $i = 1
        foreach ($p in $Pasos) { $lineas += "  $i. $p"; $i++ }
    }
    Write-Titulo 'Resumen'
    foreach ($l in $lineas) { Write-Linea "  $l" 'White' }
    if (-not $script:Simular -and $Copia -and $Copia.destino) {
        $archivo = Join-Path (Split-Path -Parent $Copia.destino) 'ultima-instalacion.txt'
        try {
            [System.IO.File]::WriteAllLines($archivo, [string[]](@("$(Get-Date -Format 'yyyy-MM-dd HH:mm')") + $lineas),
                                            (New-Object System.Text.UTF8Encoding($false)))
        } catch { }
    }
    return $lineas
}

# ---------------------------------------------------------------- corpus

function Test-Corpus {
    param($D)
    Write-Titulo 'Corpus normativo'
    $indice = Join-Path $script:Raiz 'datos\INDICE.md'
    Write-Estado 'Indice de volumenes' (Test-Path -LiteralPath $indice) $indice
    $maquina = Get-ChildItem -LiteralPath (Join-Path $script:Raiz 'datos\machine') -Filter *.json -ErrorAction SilentlyContinue
    Write-Estado 'Tablas para calculo' ($null -ne $maquina) "$(@($maquina).Count) archivos .json"
    if ($D.Locales.Instalado) {
        Write-Linea 'Probando una consulta real al corpus...' 'Cyan'
        & (Join-Path $script:Raiz 'mcp\local\cdcrd.ps1') buscar 'carga viva' --limite 3
        Write-Estado 'Consulta de prueba' ($LASTEXITCODE -eq 0)
    } else {
        Write-Linea 'Para consultar el corpus desde la consola, instale antes las herramientas locales (opcion 2).' 'Yellow'
    }
}

# ---------------------------------------------------------------- faq

function Show-Faq {
    Write-Titulo 'Preguntas frecuentes'
    $faq = @(
        @('No se que es MCP',
          'Es el canal por el que su asistente de IA usa programas de su equipo. Si el asistente aparece conectado, ya funciona.'),
        @('El asistente no ve las herramientas',
          'Cierrelo desde el icono de la bandeja del sistema (clic derecho > Quit) y reabralo. Cerrar la ventana no reinicia el proceso.'),
        @('Dice que falta Python',
          'Instale Python 64 bits desde python.org y desactive los alias de la Microsoft Store en Configuracion > Aplicaciones > Alias de ejecucion.'),
        @('ETABS/SAFE abiertos pero el servidor no conecta',
          'El programa y el asistente deben correr con el mismo nivel de privilegio: los dos como administrador, o ninguno.'),
        @('Puedo usar esto sin tener Revit o ETABS',
          'Si. Las herramientas locales y el corpus normativo funcionan solos; los servidores BIM solo aparecen si el programa esta instalado.'),
        @('Revit no responde al asistente',
          'Haga en Revit MCP > Bridge > Connect y responda Si. Sin ese emparejamiento la extension rechaza todas las peticiones.'),
        @('Donde quedan mis archivos',
          'Sus modelos no salen del equipo. El instalador escribe en el repositorio, en %USERPROFILE%\.cdcrd-digital (la version instalada), en la configuracion de sus asistentes (con respaldo), en %APPDATA%\Autodesk\ApplicationPlugins (Civil 3D), en la configuracion de pyRevit y en %USERPROFILE%\.claude\skills. Los registros quedan en .local\logs.')
    )
    foreach ($f in $faq) {
        Write-Linea ''
        Write-Linea ("  " + $f[0]) 'White'
        Write-Linea ("  " + $f[1]) 'Gray'
    }
    Write-Linea ''
}

# ---------------------------------------------------------------- acciones

function Invoke-Todo {
    param([string[]]$Objetivo)
    $d = Get-Diagnostico
    Show-Diagnostico $d
    $copia = Invoke-CopiaEstable
    if ($script:Simular) { return Invoke-Simulacion -D $d -Copia $copia -Objetivo $Objetivo }
    if (-not $copia.ok) { return [pscustomobject]@{ ok = $false; copia = $copia } }
    Install-Requisitos $d
    Install-Locales | Out-Null
    $d = Get-Diagnostico
    $srv = Get-ServidoresMcp $d
    Install-DependenciasBim -D $d -Servidores $srv | Out-Detalle
    $civil = Install-Civil3D $d
    $revit = Install-Revit $d
    $skill = Install-Skill
    Test-Corpus $d | Out-Detalle
    $clientes = Set-ClientesIA -D $d -Servidores $srv -Objetivo $Objetivo
    $pasos = Show-PasosFinales -D $d -Clientes $clientes
    $informe = Write-InformeFinal -Copia $copia -Clientes $clientes -Pasos $pasos
    return [pscustomobject]@{ ok = Test-InstalacionOk $copia $clientes; copia = $copia; clientes = $clientes; civil3d = $civil
                              revit = $revit; skill = $skill; pasos_usuario = $pasos; informe = $informe }
}

function Out-Detalle {
    # Salida de programas (pip, consultas de prueba) a pantalla, no al resultado.
    process { if (-not ($script:Json -or $script:Silencioso)) { $_ | Out-Host } }
}

function Invoke-ActualizarClientes {
    # -Accion clientes: deja la version en la carpeta fija y la registra en los asistentes,
    # sin compilar ni instalar dependencias (eso es -Accion todo).
    param([string[]]$Objetivo)
    $copia = Invoke-CopiaEstable
    if (-not $copia.ok) { return [pscustomobject]@{ ok = $false; copia = $copia } }
    $d = Get-Diagnostico
    $srv = Get-ServidoresMcp $d
    # Sin el puente compilado el servidor de Tekla queda registrado pero no responde.
    if ($srv.Contains('tekla') -and -not $script:Simular -and
        -not (Test-Path -LiteralPath (Join-Path $script:Raiz 'mcp\tekla\puente\TeklaPuente.exe'))) {
        Install-PuenteTekla | Out-Null
    }
    $clientes = Set-ClientesIA -D $d -Servidores $srv -Objetivo $Objetivo -Simular:$script:Simular
    $pasos = @(Get-PasosReinicio $clientes)
    $informe = Write-InformeFinal -Copia $copia -Clientes $clientes -Pasos $pasos
    return [pscustomobject]@{ ok = Test-InstalacionOk $copia $clientes; copia = $copia; clientes = $clientes; informe = $informe }
}

function Invoke-Simulacion {
    # Lo que haria -Accion todo, sin instalar, compilar ni escribir nada.
    param($D, $Copia, [string[]]$Objetivo)
    Write-Titulo 'Pasos que se harian'
    if (-not $D.Python -or -not $D.Uv) { Write-Linea '  - instalar los programas que faltan (Python, uv) si usted lo permite' 'Gray' }
    Write-Linea '  - preparar las herramientas locales (entorno de Python) en la carpeta fija' 'Gray'
    foreach ($p in 'Civil3D', 'Revit', 'Tekla') {
        if ($D.Programas.$p) { Write-Linea "  - preparar el complemento de $p" 'Gray' }
    }
    $clientes = Set-ClientesIA -D $D -Servidores (Get-ServidoresMcp $D) -Objetivo $Objetivo -Simular
    $informe = Write-InformeFinal -Copia $Copia -Clientes $clientes -Pasos @()
    return [pscustomobject]@{ ok = $true; simulacion = $true; copia = $Copia; clientes = $clientes; informe = $informe }
}

function Test-InstalacionOk {
    param($Copia, $Clientes)
    return ($Copia.ok -and -not @($Clientes | Where-Object { -not $_.ok }).Count)
}

function Show-Menu {
    while ($true) {
        Show-Banner
        Write-Linea '  1  Ver que hay en este equipo (diagnostico)' 'White'
        Write-Linea '  2  Instalar las herramientas locales' 'White'
        Write-Linea '  3  Conectar ETABS, SAFE, Revit, Civil 3D y Tekla' 'White'
        Write-Linea '  4  Comprobar el corpus normativo' 'White'
        Write-Linea '  5  Configurar mi asistente de IA' 'White'
        Write-Linea '  6  Instalarlo todo de una vez (recomendado)' 'White'
        Write-Linea '  7  Preguntas frecuentes' 'White'
        Write-Linea '  8  Memoria de calculo para Claude (skill)' 'White'
        Write-Linea '  0  Salir' 'White'
        Write-Linea ''
        $op = Read-Host '  Elija una opcion'
        switch ($op) {
            '1' { Show-Diagnostico (Get-Diagnostico) }
            '2' { Install-Locales | Out-Null }
            '3' {
                $d = Get-Diagnostico
                $srv = Get-ServidoresMcp $d
                if (-not $srv.Count) { Write-Linea 'No se detecto ningun programa BIM en este equipo.' 'Yellow' }
                else {
                    Install-DependenciasBim -D $d -Servidores $srv
                    Install-Civil3D $d | Out-Null
                    Install-Revit $d | Out-Null
                    foreach ($n in $srv.Keys) { Write-Estado "servidor $n" $true $srv[$n].motivo }
                    Write-Linea 'Use la opcion 5 para escribirlos en su asistente.' 'Cyan'
                }
            }
            '4' { Test-Corpus (Get-Diagnostico) }
            '5' { Invoke-ActualizarClientes -Objetivo $Cliente | Out-Null }
            '6' { Invoke-Todo -Objetivo $Cliente | Out-Null }
            '7' { Show-Faq }
            '8' { Install-Skill | Out-Null; Write-InformeFinal -Copia $null -Clientes @() -Pasos (Show-PasosFinales (Get-Diagnostico)) | Out-Null }
            '0' { return }
            default { Write-Linea '  Opcion no reconocida.' 'Yellow' }
        }
        Write-Linea ''
        Read-Host '  Enter para volver al menu' | Out-Null
    }
}

# ---------------------------------------------------------------- entrada

# Las pruebas (instalacion\pruebas) cargan las funciones sin ejecutar ninguna accion.
if ($env:CDCRD_INSTALADOR_SOLO_FUNCIONES -eq '1') { return }

$salida = switch ($Accion) {
    'menu'        { Show-Banner; Show-Menu; $null }
    'diagnostico' { $d = Get-Diagnostico; if (-not $Json) { Show-Banner; Show-Diagnostico $d }; $d }
    'requisitos'  { Install-Requisitos (Get-Diagnostico); (Get-Diagnostico) | Select-Object Python, Uv, DotNetSdk10, Complementos }
    'locales'     { Install-Locales }
    'bim'         { $d = Get-Diagnostico; $srv = Get-ServidoresMcp $d; Install-DependenciasBim -D $d -Servidores $srv; $srv }
    'civil3d'     { Install-Civil3D (Get-Diagnostico) }
    'revit'       { $d = Get-Diagnostico; $r = Install-Revit $d; Write-InformeFinal -Copia $null -Clientes @() -Pasos (Show-PasosFinales $d) | Out-Null; $r }
    'skill'       { Install-Skill }
    'corpus'      { $d = Get-Diagnostico; Test-Corpus $d; $d.Corpus }
    'clientes'    { Invoke-ActualizarClientes -Objetivo $Cliente }
    'todo'        { Invoke-Todo -Objetivo $Cliente }
}

if ($Json) { $salida | ConvertTo-Json -Depth 10 }
$final = @($salida | Where-Object { $_ -and $_.PSObject.Properties['ok'] }) | Select-Object -Last 1
if (($Accion -in @('clientes', 'todo')) -and $final -and -not $final.ok) { exit 1 }
