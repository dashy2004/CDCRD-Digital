<#
  Registro de CDCRD-Digital en los asistentes de IA y copia estable de la instalacion.

  Lo carga instalar-cdcrd.ps1. Sin acentos a proposito: PowerShell 5.1 lee UTF-8 sin
  BOM como ANSI.

  Por que existe: antes cada asistente quedaba apuntando a la carpeta desde la que se
  corrio el instalador. Una version nueva descargada en otra carpeta (o un checkout en
  otra rama) no cambiaba lo que el asistente abria. Ahora el instalador copia el
  repositorio a una carpeta fija del usuario y registra los servidores desde ahi,
  reemplazando los registros anteriores del mismo servidor en vez de duplicarlos.
#>

# Servidores propios: nombre en el asistente, carpeta bajo mcp\, programa que exige y
# nombres de carpeta de la estructura anterior del repositorio (para reconocer
# registros viejos).
$script:CatalogoCdcrd = @(
    @{ nombre = 'fea';         carpeta = 'etabs';       requiere = 'ETABS';    viejas = @('servidor-mcp') },
    @{ nombre = 'safe';        carpeta = 'safe';        requiere = 'SAFE';     viejas = @('servidor-mcp-safe') },
    @{ nombre = 'civil3d';     carpeta = 'civil3d';     requiere = 'Civil3D';  viejas = @('servidor-mcp-civil3d') },
    @{ nombre = 'revit';       carpeta = 'revit';       requiere = 'Revit';    viejas = @('revit-mcp-tools') },
    @{ nombre = 'revit-write'; carpeta = 'revit-write'; requiere = 'Revit';    viejas = @('revit-mcp-write') },
    @{ nombre = 'tekla';       carpeta = 'tekla';       requiere = 'Tekla';    viejas = @('servidor-mcp-tekla') },
    @{ nombre = 'csibridge';   carpeta = 'bridge';      requiere = 'CSiBridge'; viejas = @() }
)

# Carpetas que nunca se copian a la instalacion: entornos, compilados, salidas y
# material que el .gitignore deja fuera del repositorio publico.
$script:CarpetasExcluidas = @('.git', '.local', '.claude', '.venv', 'venv', '__pycache__', '.pytest_cache',
                              '.ruff_cache', 'node_modules', 'bin', 'obj', '_log', '_referencia', 'modelos')

# Compilados de este equipo que conviene llevar a la instalacion si ya existen.
$script:ArtefactosLocales = @('mcp\tekla\puente\TeklaPuente.exe', 'mcp\tekla\puente\TeklaPuente.exe.config')

$script:NombresClienteIA = @{
    'claude-desktop' = 'Claude (aplicacion de escritorio y Cowork)'
    'claude-code'    = 'Claude Code'
    'codex'          = 'Codex'
    'cursor'         = 'Cursor'
    'vscode'         = 'VS Code'
}

# ---------------------------------------------------------------- lectura comun

function Get-Campo {
    param($Objeto, [string]$Nombre)
    if ($null -eq $Objeto) { return $null }
    if ($Objeto -is [System.Collections.IDictionary]) {
        if ($Objeto.Contains($Nombre)) { return , $Objeto[$Nombre] }
        return $null
    }
    $p = $Objeto.PSObject.Properties[$Nombre]
    if ($p) { return , $p.Value }
    return $null
}

function ConvertTo-Ordenado {
    # Como ConvertTo-HashtableCompat, pero conserva el orden de las claves del archivo.
    param($Objeto)
    if ($null -eq $Objeto) { return $null }
    if ($Objeto -is [System.Collections.IDictionary]) {
        $h = [ordered]@{}
        foreach ($k in $Objeto.Keys) { $h[$k] = ConvertTo-Ordenado $Objeto[$k] }
        return $h
    }
    if ($Objeto -is [System.Management.Automation.PSCustomObject]) {
        $h = [ordered]@{}
        foreach ($p in $Objeto.PSObject.Properties) { $h[$p.Name] = ConvertTo-Ordenado $p.Value }
        return $h
    }
    if ($Objeto -is [System.Array]) {
        $lista = New-Object System.Collections.ArrayList
        foreach ($i in $Objeto) { [void]$lista.Add((ConvertTo-Ordenado $i)) }
        return , $lista.ToArray()
    }
    return $Objeto
}

function Read-JsonOrdenado {
    # Lee un JSON sin cambiar fechas ni orden. Un archivo invalido no se toca nunca.
    param([string]$Ruta)
    if (-not (Test-Path -LiteralPath $Ruta)) { return [ordered]@{} }
    $texto = [System.IO.File]::ReadAllText($Ruta)
    if (-not $texto.Trim()) { return [ordered]@{} }
    $opciones = @{}
    if ((Get-Command ConvertFrom-Json).Parameters.ContainsKey('DateKind')) { $opciones['DateKind'] = 'String' }
    try { $objeto = $texto | ConvertFrom-Json @opciones }
    catch { throw "El archivo $Ruta no es JSON valido o no se pudo leer ($($_.Exception.Message.Split([char]10)[0])); no se toco." }
    $r = ConvertTo-Ordenado $objeto
    if ($r -isnot [System.Collections.IDictionary]) { throw "El archivo $Ruta no contiene un objeto JSON; no se toco." }
    return $r
}

function Save-TextoConRespaldo {
    # Respaldo con fecha, escritura UTF-8 sin BOM en un temporal y reemplazo del original.
    param([string]$Ruta, [string]$Texto)
    $dir = Split-Path -Parent $Ruta
    if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
    $respaldo = $null
    if (Test-Path -LiteralPath $Ruta) {
        $respaldo = "$Ruta.bak-cdcrd-$(Get-Date -Format yyyyMMdd-HHmmss)"
        Copy-Item -LiteralPath $Ruta -Destination $respaldo -Force
    }
    $temporal = "$Ruta.tmp-cdcrd"
    [System.IO.File]::WriteAllText($temporal, $Texto, (New-Object System.Text.UTF8Encoding($false)))
    if (Test-Path -LiteralPath $Ruta) { [System.IO.File]::Replace($temporal, $Ruta, [NullString]::Value) }
    else { Move-Item -LiteralPath $temporal -Destination $Ruta -Force }
    return $respaldo
}

function Get-SelloArchivo {
    param([string]$Ruta)
    if (-not (Test-Path -LiteralPath $Ruta)) { return '' }
    $i = Get-Item -LiteralPath $Ruta
    return "$($i.LastWriteTimeUtc.Ticks)|$($i.Length)"
}

function Restore-Respaldo {
    param([string]$Ruta, [string]$Respaldo)
    if ($Respaldo -and (Test-Path -LiteralPath $Respaldo)) { Copy-Item -LiteralPath $Respaldo -Destination $Ruta -Force }
}

# ---------------------------------------------------------------- identificar servidores

function Test-RutaCdcrd {
    # Una ruta es de CDCRD si lo dice su nombre o si una carpeta superior tiene el instalador.
    param([string]$Ruta)
    # Con [IO.Path]: Join-Path falla si la ruta vieja esta en una unidad que ya no existe.
    if ($Ruta -match '(?i)cdcrd') { return $true }
    try { $dir = [System.IO.Path]::GetDirectoryName($Ruta) } catch { return $false }
    while ($dir) {
        if ([System.IO.File]::Exists([System.IO.Path]::Combine($dir, 'instalar-cdcrd.ps1'))) { return $true }
        $padre = [System.IO.Path]::GetDirectoryName($dir)
        if (-not $padre -or $padre -eq $dir) { break }
        $dir = $padre
    }
    return $false
}

function Get-TextosEntrada {
    param($Entrada)
    $textos = @()
    $comando = Get-Campo $Entrada 'command'
    if ($null -ne $comando) { $textos += [string]$comando }
    $argumentos = Get-Campo $Entrada 'args'
    if ($null -ne $argumentos) { $textos += @($argumentos | ForEach-Object { [string]$_ }) }
    return $textos
}

function Get-RutaServidor {
    param($Entrada)
    $py = @(Get-TextosEntrada $Entrada | Where-Object { $_ -match '(?i)\.py$' })
    if ($py.Count) { return $py[0] }
    return [string](Get-Campo $Entrada 'command')
}

function Get-IdServidorCdcrd {
    # Nombre canonico del servidor CDCRD al que apunta una entrada, o $null si es ajena.
    # Con el mismo nombre basta que la ruta tenga la forma de CDCRD (la carpeta vieja
    # puede haber desaparecido); con otro nombre ademas debe ser una ruta de CDCRD.
    param($Entrada, [string]$Nombre = '')
    $textos = @(Get-TextosEntrada $Entrada)
    if ($textos -match 'cdcrd_local\.server') { return 'cdcrd-local' }
    foreach ($s in $script:CatalogoCdcrd) {
        $carpetas = @('mcp[\\/]' + [regex]::Escape($s.carpeta)) + @($s.viejas | ForEach-Object { [regex]::Escape($_) })
        $patron = '(?i)[\\/](?:' + ($carpetas -join '|') + ')[\\/]src[\\/]server\.py$'
        foreach ($t in $textos) {
            if ($t -notmatch $patron) { continue }
            if ($Nombre -eq $s.nombre -or (Test-RutaCdcrd $t)) { return $s.nombre }
        }
    }
    return $null
}

# ---------------------------------------------------------------- fusionar

function New-Cambio {
    # base: entrada vieja con otro nombre de la que se heredaron los ajustes, si la hubo.
    param([string]$Accion, [string]$Nombre, [string]$Detalle = '', [string]$Base = '')
    [pscustomobject]@{ accion = $Accion; nombre = $Nombre; detalle = $Detalle; base = $Base }
}

function Get-FirmaEntrada {
    param($Entrada)
    $envOrdenado = [ordered]@{}
    $variables = Get-Campo $Entrada 'env'
    if ($variables) {
        $d = ConvertTo-Ordenado $variables
        foreach ($k in @($d.Keys | Sort-Object)) { $envOrdenado[$k] = [string]$d[$k] }
    }
    # args tal cual (sin pasarlo a texto): una lista anidada por error debe verse
    # distinta y repararse en la siguiente instalacion.
    $argumentos = Get-Campo $Entrada 'args'
    $lista = if ($null -eq $argumentos) { @() } else { $argumentos }
    $firma = [ordered]@{ command = [string](Get-Campo $Entrada 'command'); args = $lista; env = $envOrdenado }
    return ($firma | ConvertTo-Json -Compress -Depth 5)
}

function Get-ListaArgs {
    # Siempre una lista plana de textos. Get-Campo devuelve ", valor": envolverlo en @()
    # lo anidaba ([["ruta"]]) y el asistente no podia arrancar el servidor.
    param($Entrada)
    $a = Get-Campo $Entrada 'args'
    if ($null -eq $a) { return , [object[]]@() }
    return , [object[]]@($a | ForEach-Object { $_ })
}

function Join-Entrada {
    # La entrada final: lo que ya habia (claves extra y variables propias, p. ej. el
    # puerto de Civil 3D) con command, args y env de CDCRD encima.
    param($Previa, $Nueva)
    $final = [ordered]@{}
    if ($Previa) { $p = ConvertTo-Ordenado $Previa; foreach ($k in $p.Keys) { $final[$k] = $p[$k] } }
    $final['command'] = Get-Campo $Nueva 'command'
    $final['args'] = Get-ListaArgs $Nueva
    $variables = [ordered]@{}
    $viejas = Get-Campo $Previa 'env'
    if ($viejas) { $v = ConvertTo-Ordenado $viejas; foreach ($k in $v.Keys) { $variables[$k] = $v[$k] } }
    $nuevas = Get-Campo $Nueva 'env'
    if ($nuevas) { $n = ConvertTo-Ordenado $nuevas; foreach ($k in $n.Keys) { $variables[$k] = $n[$k] } }
    if ($variables.Count) { $final['env'] = $variables } elseif ($final.Contains('env')) { $final.Remove('env') }
    return $final
}

function Get-RamaDesarrollo {
    # Rama de trabajo de la copia de git donde esta una ruta, o $null si no es una copia
    # de desarrollo (sin git, en master/main o con HEAD suelto). El instalador no
    # reemplaza esas copias: pueden traer herramientas que master aun no tiene.
    param([string]$Ruta)
    if (-not $Ruta -or -not (Test-Path -LiteralPath $Ruta)) { return $null }
    $dir = [System.IO.Path]::GetDirectoryName($Ruta)
    while ($dir) {
        if (Test-Path -LiteralPath ([System.IO.Path]::Combine($dir, '.git'))) {
            $rama = Invoke-GitTexto $dir @('symbolic-ref', '--short', 'HEAD')
            if (-not $rama -or $rama -in 'master', 'main') { return $null }
            return $rama.Trim()
        }
        $padre = [System.IO.Path]::GetDirectoryName($dir)
        if (-not $padre -or $padre -eq $dir) { break }
        $dir = $padre
    }
    return $null
}

function Merge-ServidoresCdcrd {
    # Decide, sin escribir nada, como queda la lista de servidores de un asistente.
    # Reemplaza registros viejos del mismo servidor (con su nombre o con otro), respeta
    # entradas ajenas y avisa de registros de CDCRD que apuntan a rutas que ya no existen.
    param([System.Collections.IDictionary]$Actuales, [System.Collections.IDictionary]$Nuevas)
    $resultado = [ordered]@{}
    foreach ($k in $Actuales.Keys) { $resultado[$k] = $Actuales[$k] }
    $ids = @{}
    foreach ($k in $Actuales.Keys) { $ids[$k] = Get-IdServidorCdcrd -Entrada $Actuales[$k] -Nombre $k }
    $cambios = New-Object System.Collections.ArrayList

    foreach ($n in $Nuevas.Keys) {
        if (-not $script:ReemplazarDesarrollo) {
            $desarrollo = @($Actuales.Keys | Where-Object { $ids[$_] -eq $n } | ForEach-Object {
                $rama = Get-RamaDesarrollo (Get-RutaServidor $Actuales[$_])
                if ($rama) { "'$_' en la rama $rama" } })
            if ($desarrollo.Count) {
                [void]$cambios.Add((New-Cambio 'desarrollo' $n "se conserva la copia de desarrollo ($($desarrollo -join '; ')); -ReemplazarDesarrollo la cambia por la instalada"))
                continue
            }
        }
        $destino = $n
        if ($Actuales.Contains($n) -and $ids[$n] -ne $n) {
            $destino = "$n-cdcrd"
            [void]$cambios.Add((New-Cambio 'conservada' $n "es de otro programa; la de CDCRD queda como '$destino'"))
        }
        $base = if ($Actuales.Contains($destino)) { $Actuales[$destino] } else { $null }
        $nombreBase = ''
        foreach ($k in @($Actuales.Keys)) {
            if ($k -eq $destino -or $ids[$k] -ne $n) { continue }
            if ($null -eq $base) { $base = $Actuales[$k]; $nombreBase = $k }
            $resultado.Remove($k)
            [void]$cambios.Add((New-Cambio 'reemplazada' $k "registro anterior ($(Get-RutaServidor $Actuales[$k])) sustituido por '$destino'"))
        }
        $final = Join-Entrada $base $Nuevas[$n]
        if (-not $Actuales.Contains($destino)) {
            [void]$cambios.Add((New-Cambio 'agregada' $destino (Get-RutaServidor $final) $nombreBase))
        } elseif ((Get-FirmaEntrada $Actuales[$destino]) -eq (Get-FirmaEntrada $final)) {
            [void]$cambios.Add((New-Cambio 'al-dia' $destino (Get-RutaServidor $final)))
        } else {
            [void]$cambios.Add((New-Cambio 'actualizada' $destino "$(Get-RutaServidor $Actuales[$destino]) -> $(Get-RutaServidor $final)"))
        }
        $resultado[$destino] = $final
    }

    foreach ($k in $Actuales.Keys) {
        if (-not $resultado.Contains($k) -or -not $ids[$k] -or $Nuevas.Contains($ids[$k])) { continue }
        $ruta = Get-RutaServidor $Actuales[$k]
        if ($ruta -and -not (Test-Path -LiteralPath $ruta)) {
            [void]$cambios.Add((New-Cambio 'rota' $k "apunta a $ruta, que ya no existe"))
        }
    }
    return [pscustomobject]@{ servidores = $resultado; cambios = $cambios.ToArray() }
}

function Test-HayEscritura {
    param($Cambios)
    return @($Cambios | Where-Object { $_.accion -in 'agregada', 'actualizada', 'reemplazada' }).Count -gt 0
}

function Update-ConfigJson {
    # Claude Desktop/Cowork, Claude Code (~/.claude.json), Cursor y VS Code.
    param([string]$Ruta, [System.Collections.IDictionary]$Nuevas, [string]$Clave = 'mcpServers', [switch]$Simular,
          [int]$Intento = 1)
    # Claude Code reescribe ~/.claude.json a menudo: si el archivo cambia entre la
    # lectura y la escritura, se vuelve a leer y a fusionar en vez de pisar su cambio.
    $sello = Get-SelloArchivo $Ruta
    $raiz = Read-JsonOrdenado $Ruta
    $actuales = [ordered]@{}
    if ($raiz.Contains($Clave) -and $raiz[$Clave] -is [System.Collections.IDictionary]) { $actuales = $raiz[$Clave] }
    $plan = Merge-ServidoresCdcrd -Actuales $actuales -Nuevas $Nuevas
    $escribir = (Test-HayEscritura $plan.cambios) -and -not $Simular
    $respaldo = $null
    if ($escribir) {
        $nuevaRaiz = [ordered]@{}
        foreach ($k in $raiz.Keys) { $nuevaRaiz[$k] = $raiz[$k] }
        $nuevaRaiz[$Clave] = $plan.servidores
        $texto = $nuevaRaiz | ConvertTo-Json -Depth 100
        if ((Get-SelloArchivo $Ruta) -ne $sello) {
            if ($Intento -ge 3) { throw "El archivo $Ruta cambio mientras se instalaba. Cierre ese asistente y vuelva a intentarlo; no se toco." }
            return Update-ConfigJson -Ruta $Ruta -Nuevas $Nuevas -Clave $Clave -Intento ($Intento + 1)
        }
        $respaldo = Save-TextoConRespaldo -Ruta $Ruta -Texto $texto
        try {
            $releido = Read-JsonOrdenado $Ruta
            foreach ($n in $plan.servidores.Keys) {
                if (-not $releido[$Clave].Contains($n)) { throw "No quedo escrito '$n' en $Ruta" }
            }
        } catch { Restore-Respaldo $Ruta $respaldo; throw }
    }
    return [pscustomobject]@{ ruta = $Ruta; cambios = $plan.cambios; escrito = $escribir; respaldo = $respaldo }
}

# ---------------------------------------------------------------- Codex (TOML)

function Get-CadenasToml {
    param([string]$Texto)
    $valores = @()
    foreach ($m in [regex]::Matches($Texto, "'([^']*)'|`"((?:[^`"\\]|\\.)*)`"")) {
        if ($m.Groups[1].Success) { $valores += $m.Groups[1].Value }
        else { $valores += ($m.Groups[2].Value -replace '\\"', '"' -replace '\\\\', '\') }
    }
    return $valores
}

function Read-BloquesToml {
    # Secciones [mcp_servers.<nombre>] de config.toml con sus subtablas, sus lineas y
    # lo que se sabe leer de ellas (command, args, env). Lo demas se conserva tal cual.
    param([string[]]$Lineas)
    $bloques = [ordered]@{}
    $actual = $null; $sub = ''; $pendiente = $null
    for ($i = 0; $i -lt $Lineas.Count; $i++) {
        $l = $Lineas[$i]
        if ($null -ne $pendiente) {
            [void]$actual.lineas.Add($i)
            $pendiente += " $l"
            if ($l -match '\]') { $actual.entrada['args'] = @(Get-CadenasToml $pendiente); $pendiente = $null }
            continue
        }
        if ($l -match '^\s*\[') {
            $m = [regex]::Match($l, '^\s*\[\s*mcp_servers\.(?:"([^"]+)"|''([^'']+)''|([A-Za-z0-9_-]+))(\.[^\]]+)?\s*\]\s*(#.*)?$')
            if (-not $m.Success) { $actual = $null; continue }
            $nombre = $m.Groups[1].Value + $m.Groups[2].Value + $m.Groups[3].Value
            if (-not $bloques.Contains($nombre)) {
                $bloques[$nombre] = [pscustomobject]@{
                    lineas = New-Object System.Collections.ArrayList
                    extras = New-Object System.Collections.ArrayList
                    subtablas = New-Object System.Collections.ArrayList
                    entrada = [ordered]@{}
                }
            }
            $actual = $bloques[$nombre]; $sub = $m.Groups[4].Value.Trim()
            [void]$actual.lineas.Add($i)
            if ($sub -and $sub -ne '.env') { [void]$actual.subtablas.Add($l) }
            continue
        }
        if (-not $actual) { continue }
        [void]$actual.lineas.Add($i)
        if ($sub -eq '.env') {
            $kv = [regex]::Match($l, '^\s*"?([A-Za-z0-9_]+)"?\s*=\s*(.+)$')
            if ($kv.Success) {
                if (-not $actual.entrada.Contains('env')) { $actual.entrada['env'] = [ordered]@{} }
                $actual.entrada['env'][$kv.Groups[1].Value] = @(Get-CadenasToml $kv.Groups[2].Value)[0]
            }
            continue
        }
        if ($sub) { [void]$actual.subtablas.Add($l); continue }
        if ($l -match '^\s*command\s*=') { $actual.entrada['command'] = @(Get-CadenasToml $l)[0]; continue }
        if ($l -match '^\s*args\s*=') {
            if ($l -match '\]') { $actual.entrada['args'] = @(Get-CadenasToml $l) } else { $pendiente = $l }
            continue
        }
        if ($l -match '^\s*env\s*=\s*\{(.*)\}') {
            $actual.entrada['env'] = [ordered]@{}
            foreach ($kv in [regex]::Matches($Matches[1], '([A-Za-z0-9_]+)\s*=\s*(''[^'']*''|"(?:[^"\\]|\\.)*")')) {
                $actual.entrada['env'][$kv.Groups[1].Value] = @(Get-CadenasToml $kv.Groups[2].Value)[0]
            }
            continue
        }
        if ($l.Trim()) { [void]$actual.extras.Add($l) }
    }
    return $bloques
}

function ConvertTo-CadenaToml {
    param([string]$Valor)
    if ($Valor -notmatch "['\r\n]") { return "'$Valor'" }
    return '"' + ($Valor -replace '\\', '\\' -replace '"', '\"') + '"'
}

function Format-BloqueToml {
    param([string]$Nombre, $Entrada, $Previo)
    $clave = if ($Nombre -match '^[A-Za-z0-9_-]+$') { $Nombre } else { '"' + $Nombre + '"' }
    $lineas = @("[mcp_servers.$clave]",
                "command = $(ConvertTo-CadenaToml $Entrada['command'])",
                "args = [$((@($Entrada['args']) | ForEach-Object { ConvertTo-CadenaToml $_ }) -join ', ')]")
    if ($Previo) { $lineas += @($Previo.extras) }
    $variables = $Entrada['env']
    if ($variables -and $variables.Count) {
        $lineas += '', "[mcp_servers.$clave.env]"
        foreach ($k in $variables.Keys) { $lineas += "$k = $(ConvertTo-CadenaToml ([string]$variables[$k]))" }
    }
    if ($Previo -and $Previo.subtablas.Count) { $lineas += '' ; $lineas += @($Previo.subtablas) }
    return $lineas
}

function Get-AjustesHeredables {
    # Ajustes de una entrada vieja con otro nombre que pasan a la nueva (tiempos de
    # espera, subtablas), salvo enabled_tools: una lista de la version vieja ocultaria
    # las herramientas nuevas del servidor.
    param($Bloque)
    $extras = New-Object System.Collections.ArrayList
    $dentro = $false
    foreach ($l in $Bloque.extras) {
        if ($dentro) { if ($l -match '\]') { $dentro = $false }; continue }
        if ($l -match '^\s*enabled_tools\s*=') { if ($l -notmatch '\]') { $dentro = $true }; continue }
        [void]$extras.Add($l)
    }
    [pscustomobject]@{ extras = $extras; subtablas = $Bloque.subtablas }
}

function Update-ConfigToml {
    # Codex. Antes una seccion existente se saltaba y nunca se actualizaba.
    param([string]$Ruta, [System.Collections.IDictionary]$Nuevas, [switch]$Simular)
    $texto = if (Test-Path -LiteralPath $Ruta) { [System.IO.File]::ReadAllText($Ruta) } else { '' }
    $lineas = @($texto -split "\r?\n")
    if ($texto -eq '') { $lineas = @() }
    $salto = if ($texto -match "\r\n") { "`r`n" } else { "`n" }
    if (@($lineas | Where-Object { $_ -match '^\s*\[\s*mcp_servers\s*\]\s*(#.*)?$' }).Count) {
        throw "El archivo $Ruta usa una tabla [mcp_servers] en linea, que el instalador no sabe fusionar; no se toco."
    }
    $bloques = Read-BloquesToml $lineas
    $actuales = [ordered]@{}
    foreach ($k in $bloques.Keys) { $actuales[$k] = $bloques[$k].entrada }
    $plan = Merge-ServidoresCdcrd -Actuales $actuales -Nuevas $Nuevas
    $escribir = (Test-HayEscritura $plan.cambios) -and -not $Simular
    $respaldo = $null
    if ($escribir) {
        $tocados = @($plan.cambios | Where-Object { $_.accion -in 'actualizada', 'reemplazada' } | ForEach-Object nombre)
        $saltar = @{}
        foreach ($n in $tocados) { foreach ($i in $bloques[$n].lineas) { $saltar[$i] = $n } }
        $salida = New-Object System.Collections.ArrayList
        $escritos = @{}
        for ($i = 0; $i -lt $lineas.Count; $i++) {
            if (-not $saltar.ContainsKey($i)) { [void]$salida.Add($lineas[$i]); continue }
            $n = $saltar[$i]
            if ($escritos.ContainsKey($n) -or -not $plan.servidores.Contains($n)) { continue }
            foreach ($x in (Format-BloqueToml $n $plan.servidores[$n] $bloques[$n])) { [void]$salida.Add($x) }
            [void]$salida.Add('')
            $escritos[$n] = $true
        }
        # Solo se tocan las costuras: el resto del archivo queda igual, linea por linea.
        while ($salida.Count -and $salida[$salida.Count - 1] -eq '') { $salida.RemoveAt($salida.Count - 1) }
        foreach ($c in @($plan.cambios | Where-Object accion -eq 'agregada')) {
            if ($salida.Count) { [void]$salida.Add('') }
            $previo = if ($c.base) { Get-AjustesHeredables $bloques[$c.base] } else { $null }
            foreach ($x in (Format-BloqueToml $c.nombre $plan.servidores[$c.nombre] $previo)) { [void]$salida.Add($x) }
        }
        while ($salida.Count -and $salida[$salida.Count - 1] -eq '') { $salida.RemoveAt($salida.Count - 1) }
        $final = ($salida -join $salto) + $salto
        $respaldo = Save-TextoConRespaldo -Ruta $Ruta -Texto $final
        try {
            $releido = Read-BloquesToml @([System.IO.File]::ReadAllText($Ruta) -split "\r?\n")
            foreach ($n in $plan.servidores.Keys) { if (-not $releido.Contains($n)) { throw "No quedo escrito '$n' en $Ruta" } }
        } catch { Restore-Respaldo $Ruta $respaldo; throw }
    }
    return [pscustomobject]@{ ruta = $Ruta; cambios = $plan.cambios; escrito = $escribir; respaldo = $respaldo }
}

# ---------------------------------------------------------------- copia estable

function Get-CarpetaInstalacion {
    # Fuera de AppData a proposito: lo que escribe una app empaquetada (Store/MSIX) en
    # AppData puede quedar virtualizado y otras apps no lo verian.
    if ($env:CDCRD_INSTALL_DIR) { return $env:CDCRD_INSTALL_DIR }
    return (Join-Path $HOME '.cdcrd-digital\app')
}

function Get-RutaVersionInstalada {
    param([string]$Destino)
    return (Join-Path (Split-Path -Parent $Destino) 'version.json')
}

function Read-VersionInstalada {
    param([string]$Destino)
    $ruta = Get-RutaVersionInstalada $Destino
    if (-not (Test-Path -LiteralPath $ruta)) { return $null }
    try { return ([System.IO.File]::ReadAllText($ruta) | ConvertFrom-Json) } catch { return $null }
}

function Invoke-GitTexto {
    # git sin que un error en stderr corte el instalador (PowerShell 5.1 con 'Stop').
    param([string]$Repo, [string[]]$Argumentos)
    if (-not (Get-Command git -ErrorAction SilentlyContinue)) { return $null }
    if (-not (Test-Path -LiteralPath (Join-Path $Repo '.git'))) { return $null }
    $ErrorActionPreference = 'Continue'
    $codificacion = [Console]::OutputEncoding
    try {
        [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
        $salida = & git -C $Repo @Argumentos 2>$null
        if ($LASTEXITCODE -ne 0) { return $null }
        return ($salida -join "`n")
    } catch { return $null }
    finally { [Console]::OutputEncoding = $codificacion }
}

function Get-ArchivosFuente {
    # Rutas relativas de lo que forma la version. Con git: lo versionado y lo nuevo que
    # .gitignore no excluye. Sin git (ZIP de GitHub): todo, salvo las carpetas excluidas.
    param([string]$Origen, [string[]]$CarpetasRaizExcluidas = @())
    $excluidas = $script:CarpetasExcluidas
    $conGit = Test-Path -LiteralPath (Join-Path $Origen '.git')
    $lista = if ($conGit) { Invoke-GitTexto $Origen @('ls-files', '-z', '-c', '-o', '--exclude-standard') } else { $null }
    if ($conGit -and $null -eq $lista) {
        # Recorrer la carpeta copiaria lo que .gitignore deja fuera (salidas, .env, modelos).
        throw "git no pudo listar los archivos de $Origen; no se copio nada. Compruebe que git funciona en esa carpeta."
    }
    if ($conGit) {
        $rel = @($lista -split "`0" | Where-Object { $_ } | ForEach-Object { $_ -replace '/', '\' })
        $excluidas = @('.git', '.local', '.claude')
    } else {
        $rel = @()
        $pila = New-Object System.Collections.Stack
        $pila.Push($Origen)
        $largo = $Origen.TrimEnd('\').Length + 1
        while ($pila.Count) {
            $dir = $pila.Pop()
            foreach ($f in [System.IO.Directory]::EnumerateFiles($dir)) { $rel += $f.Substring($largo) }
            foreach ($d in [System.IO.Directory]::EnumerateDirectories($dir)) {
                if ($excluidas -notcontains (Split-Path -Leaf $d)) { $pila.Push($d) }
            }
        }
    }
    return @($rel | Where-Object {
        $partes = @($_ -split '\\')
        $carpetas = if ($partes.Count -gt 1) { @($partes[0..($partes.Count - 2)]) } else { @() }
        (Test-Path -LiteralPath (Join-Path $Origen $_) -PathType Leaf) -and
        -not @($carpetas | Where-Object { $excluidas -contains $_ }).Count -and
        $CarpetasRaizExcluidas -notcontains $partes[0]
    } | Sort-Object -Unique)
}

function Get-HuellaArchivos {
    # Huella de la version: hash de las rutas y contenidos de los servidores MCP.
    param([string]$Raiz, [string[]]$Relativas)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $texto = New-Object System.Text.StringBuilder
    foreach ($r in @($Relativas | Where-Object { $_ -like 'mcp\*' })) {
        [void]$texto.Append($r).Append('|').Append((Get-FileHash -LiteralPath (Join-Path $Raiz $r) -Algorithm SHA256).Hash).Append("`n")
    }
    $bytes = $sha.ComputeHash([System.Text.Encoding]::UTF8.GetBytes($texto.ToString()))
    return (($bytes | ForEach-Object { $_.ToString('x2') }) -join '').Substring(0, 12)
}

function Get-VersionFuente {
    param([string]$Raiz, [string[]]$Relativas)
    $version = '0.0.0'
    $log = Join-Path $Raiz 'CHANGELOG.md'
    if (Test-Path -LiteralPath $log) {
        $m = Select-String -LiteralPath $log -Pattern '^##\s*\[(\d+\.\d+\.\d+[^\]]*)\]' | Select-Object -First 1
        if ($m) { $version = $m.Matches[0].Groups[1].Value }
    }
    [pscustomobject]@{
        version = $version
        commit  = Invoke-GitTexto $Raiz @('rev-parse', '--short', 'HEAD')
        rama    = Invoke-GitTexto $Raiz @('rev-parse', '--abbrev-ref', 'HEAD')
        huella  = Get-HuellaArchivos $Raiz $Relativas
        fecha   = (Get-Date).ToString('yyyy-MM-dd HH:mm')
    }
}

function Install-CopiaEstable {
    # Copia la version a la carpeta fija. Solo borra archivos que puso una instalacion
    # anterior y que la nueva ya no trae: lo generado alli (.venv, compilados, salidas)
    # no se toca.
    param([string]$Origen, [string]$Destino, [string[]]$CarpetasRaizExcluidas = @(), [switch]$Simular)
    $origenN = [System.IO.Path]::GetFullPath($Origen).TrimEnd('\')
    $destinoN = [System.IO.Path]::GetFullPath($Destino).TrimEnd('\')
    $res = [pscustomobject]@{ destino = $destinoN; previa = (Read-VersionInstalada $destinoN); nueva = $null
                              copiado = $false; ok = $true; archivos = 0; retirados = 0; detalle = '' }
    if ($origenN -ieq $destinoN) {
        $res.detalle = 'el instalador ya corre desde la carpeta instalada'
        return $res
    }
    if ($destinoN.StartsWith($origenN + '\', [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "La carpeta de instalacion ($destinoN) no puede estar dentro del repositorio."
    }
    $archivos = @(Get-ArchivosFuente -Origen $origenN -CarpetasRaizExcluidas $CarpetasRaizExcluidas)
    if ($archivos -notcontains 'instalar-cdcrd.ps1') {
        throw "$origenN no parece una copia completa de CDCRD-Digital (falta instalar-cdcrd.ps1); no se copio nada."
    }
    $res.nueva = Get-VersionFuente $origenN $archivos
    $res.archivos = $archivos.Count
    $manifiesto = Join-Path (Split-Path -Parent $destinoN) 'archivos.txt'
    $anteriores = if (Test-Path -LiteralPath $manifiesto) { @(Get-Content -LiteralPath $manifiesto) } else { @() }
    # Solo rutas relativas limpias: una linea alterada del manifiesto no puede borrar fuera.
    $sobran = @($anteriores | Where-Object {
        $_ -and $archivos -notcontains $_ -and $_ -notmatch '(^|\\)\.\.(\\|$)' -and -not [System.IO.Path]::IsPathRooted($_) })
    $res.retirados = $sobran.Count
    if ($Simular) { $res.detalle = "se copiarian $($archivos.Count) archivos a $destinoN"; return $res }

    foreach ($r in $archivos) {
        $de = Join-Path $origenN $r; $a = Join-Path $destinoN $r
        $dir = Split-Path -Parent $a
        if (-not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
        $fuente = Get-Item -LiteralPath $de
        if (Test-Path -LiteralPath $a) {
            $copia = Get-Item -LiteralPath $a
            if ($copia.Length -eq $fuente.Length -and $copia.LastWriteTimeUtc -eq $fuente.LastWriteTimeUtc) { continue }
        }
        Copy-Item -LiteralPath $de -Destination $a -Force
    }
    foreach ($r in $script:ArtefactosLocales) {
        $de = Join-Path $origenN $r
        $a = Join-Path $destinoN $r
        if ((Test-Path -LiteralPath $de) -and (-not (Test-Path -LiteralPath $a) -or
            (Get-Item -LiteralPath $de).LastWriteTimeUtc -gt (Get-Item -LiteralPath $a).LastWriteTimeUtc)) {
            Copy-Item -LiteralPath $de -Destination (Join-Path $destinoN $r) -Force
        }
    }
    foreach ($r in $sobran) {
        $a = Join-Path $destinoN $r
        if (Test-Path -LiteralPath $a -PathType Leaf) { Remove-Item -LiteralPath $a -Force }
    }
    [System.IO.File]::WriteAllLines($manifiesto, [string[]]$archivos, (New-Object System.Text.UTF8Encoding($false)))
    $datos = $res.nueva | Select-Object *, @{ n = 'origen'; e = { $origenN } }
    [System.IO.File]::WriteAllText((Get-RutaVersionInstalada $destinoN), ($datos | ConvertTo-Json),
                                   (New-Object System.Text.UTF8Encoding($false)))
    $res.copiado = $true
    return $res
}

# ---------------------------------------------------------------- informe

function Format-Cambios {
    # Resumen de una linea en lenguaje simple. En una simulacion el titulo ya lo dice.
    param($Cambios, [bool]$Simular)
    $textos = [ordered]@{
        'agregada'    = @('herramienta nueva', 'herramientas nuevas')
        'actualizada' = @('actualizada', 'actualizadas')
        'reemplazada' = @('registro viejo reemplazado', 'registros viejos reemplazados')
        'al-dia'      = @('ya al dia', 'ya al dia')
        'desarrollo'  = @('copia de desarrollo conservada', 'copias de desarrollo conservadas')
    }
    $partes = @()
    foreach ($a in $textos.Keys) {
        $n = @($Cambios | Where-Object accion -eq $a).Count
        if ($n) { $partes += "$n $($textos[$a][[int]($n -ne 1)])" }
    }
    if (-not $partes) { return 'sin herramientas de CDCRD' }
    return ($partes -join ', ')
}
