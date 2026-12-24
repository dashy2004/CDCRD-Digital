<#
  Pruebas del registro en asistentes de IA y de la copia estable (instalacion\registro-ia.ps1).
  No tocan la configuracion real: todo ocurre en una carpeta temporal que se borra al final.
  Sin acentos a proposito (PowerShell 5.1 lee UTF-8 sin BOM como ANSI).

      powershell -NoProfile -ExecutionPolicy Bypass -File instalacion\pruebas\probar-registro-ia.ps1

  Sale con 1 si algo falla.
#>
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$repoReal = $raiz   # $raiz y $script:Raiz son la misma variable: la seccion 7 la cambia
$env:CDCRD_INSTALADOR_SOLO_FUNCIONES = '1'
try { . (Join-Path $raiz 'instalar-cdcrd.ps1') } finally { Remove-Item Env:\CDCRD_INSTALADOR_SOLO_FUNCIONES }
$script:Raiz = $raiz
$script:Json = $true

$fallos = 0
function Assert-Igual {
    param([string]$Caso, $Obtenido, $Esperado)
    if ("$Obtenido" -eq "$Esperado") { Write-Host "[ OK ] $Caso" -ForegroundColor Green }
    else { Write-Host "[FALLA] $Caso`n        obtenido: $Obtenido`n        esperado: $Esperado" -ForegroundColor Red; $script:fallos++ }
}
function Write-Utf8 { param($Ruta, $Texto)
    $d = Split-Path -Parent $Ruta; if (-not (Test-Path $d)) { New-Item -ItemType Directory -Path $d -Force | Out-Null }
    [System.IO.File]::WriteAllText($Ruta, $Texto, (New-Object System.Text.UTF8Encoding($false))) }
function Get-Acciones { param($Cambios, $Accion) @($Cambios | Where-Object accion -eq $Accion | ForEach-Object nombre | Sort-Object) -join ',' }

$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("cdcrd-ia-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    # Una instalacion nueva y una version vieja del repositorio, ambas inventadas.
    $nueva = Join-Path $tmp 'home\.cdcrd-digital\app'
    $vieja = Join-Path $tmp 'Descargas\CDCRD-Digital-master'
    $py = 'C:\Python\python.exe'
    $nuevas = [ordered]@{}
    foreach ($s in @(@('fea', 'etabs'), @('civil3d', 'civil3d'), @('revit', 'revit'), @('tekla', 'tekla'))) {
        $nuevas[$s[0]] = [ordered]@{ command = $py; args = @("$nueva\mcp\$($s[1])\src\server.py"); env = [ordered]@{ PYTHONUTF8 = '1' } }
    }

    # ---- 1. Config vacia o inexistente ------------------------------------------
    $cfg = Join-Path $tmp 'vacia\claude_desktop_config.json'
    $r = Update-ConfigJson -Ruta $cfg -Nuevas $nuevas
    Assert-Igual 'config inexistente: se agregan los cuatro' (Get-Acciones $r.cambios 'agregada') 'civil3d,fea,revit,tekla'
    Assert-Igual 'config inexistente: sin respaldo (no habia nada)' $r.respaldo ''
    Write-Utf8 $cfg '   '
    $r = Update-ConfigJson -Ruta $cfg -Nuevas $nuevas
    Assert-Igual 'config en blanco: se trata como vacia' (Get-Acciones $r.cambios 'agregada') 'civil3d,fea,revit,tekla'

    # ---- 2. Version antigua, duplicados y entradas ajenas -------------------------
    $cfg = Join-Path $tmp 'claude\claude_desktop_config.json'
    $previo = [ordered]@{
        preferences = [ordered]@{ tema = 'oscuro'; lista = @(1) }
        mcpServers  = [ordered]@{
            ajeno   = [ordered]@{ command = 'x.exe'; args = @('a') }
            fea     = [ordered]@{ command = $py; args = @("$vieja\servidor-mcp\src\server.py") }
            etabs   = [ordered]@{ command = $py; args = @("$vieja\mcp\etabs\src\server.py"); type = 'stdio' }
            civil3d = [ordered]@{ command = $py; args = @("$vieja\.local\worktrees\cowork-master\servidor-mcp-civil3d\src\server.py"); env = [ordered]@{ CDCRD_C3D_PORT = '8761' } }
            'tekla-viejo' = [ordered]@{ command = $py; args = @("$vieja\servidor-mcp-tekla\src\server.py") }
            revit   = [ordered]@{ command = 'C:\Program Files\Autodesk\Revit MCP\Server.Stdio.exe'; args = @() }
            safe    = [ordered]@{ command = $py; args = @("$vieja\servidor-mcp-safe\src\server.py") }
        }
        coworkUserFilesPath = 'C:\algo'
    }
    Write-Utf8 $cfg ($previo | ConvertTo-Json -Depth 10)
    $r = Update-ConfigJson -Ruta $cfg -Nuevas $nuevas
    $leido = Read-JsonOrdenado $cfg
    $srv = $leido['mcpServers']
    Assert-Igual 'version vieja: fea y civil3d se actualizan' (Get-Acciones $r.cambios 'actualizada') 'civil3d,fea'
    Assert-Igual 'duplicados con otro nombre se reemplazan' (Get-Acciones $r.cambios 'reemplazada') 'etabs,tekla-viejo'
    Assert-Igual 'fea apunta a la instalacion nueva' $srv['fea']['args'][0] "$nueva\mcp\etabs\src\server.py"
    Assert-Igual 'tekla queda con su nombre canonico' $srv['tekla']['args'][0] "$nueva\mcp\tekla\src\server.py"
    Assert-Igual 'civil3d conserva su puerto propio' $srv['civil3d']['env']['CDCRD_C3D_PORT'] '8761'
    Assert-Igual 'civil3d recibe PYTHONUTF8' $srv['civil3d']['env']['PYTHONUTF8'] '1'
    Assert-Igual 'la entrada revit de otro programa no se pisa' $srv['revit']['command'] 'C:\Program Files\Autodesk\Revit MCP\Server.Stdio.exe'
    Assert-Igual 'la de CDCRD queda como revit-cdcrd' $srv['revit-cdcrd']['args'][0] "$nueva\mcp\revit\src\server.py"
    Assert-Igual 'la ajena sigue igual' $srv['ajeno']['command'] 'x.exe'
    Assert-Igual 'safe vieja y rota se avisa y no se borra' "$(Get-Acciones $r.cambios 'rota')|$($srv.Contains('safe'))" 'safe|True'
    Assert-Igual 'un solo registro por servidor' (@($srv.Keys | Where-Object { $_ -match 'tekla|etabs' }) -join ',') 'tekla'
    Assert-Igual 'preferencias y lista de un elemento intactas' "$($leido['preferences']['tema'])|$($leido['preferences']['lista'] -is [array])" 'oscuro|True'
    Assert-Igual 'el orden de las claves raiz se conserva' (@($leido.Keys) -join ',') 'preferences,mcpServers,coworkUserFilesPath'
    Assert-Igual 'queda un respaldo' (@(Get-ChildItem (Split-Path $cfg) -Filter '*.bak-cdcrd-*').Count) 1

    # args debe quedar como lista plana de textos en el JSON (antes salia [["ruta"]]).
    $textoCfg = [System.IO.File]::ReadAllText($cfg)
    $esperado = '"args":["' + ("$nueva\mcp\etabs\src\server.py" -replace '\\', '\\') + '"]'
    Assert-Igual 'args de fea es una lista plana en el archivo' ((($textoCfg -replace '\s', '')).Contains($esperado)) $true
    $anidada = Join-Path $tmp 'anidada\claude_desktop_config.json'
    Write-Utf8 $anidada ('{"mcpServers":{"fea":{"command":"' + ($py -replace '\\', '\\') + '","args":[["' + ("$nueva\mcp\etabs\src\server.py" -replace '\\', '\\') + '"]],"env":{"PYTHONUTF8":"1"}}}}')
    $r = Update-ConfigJson -Ruta $anidada -Nuevas ([ordered]@{ fea = $nuevas['fea'] })
    Assert-Igual 'una entrada con args anidados se repara' "$(Get-Acciones $r.cambios 'actualizada')|$((([System.IO.File]::ReadAllText($anidada)) -replace '\s', '').Contains($esperado))" 'fea|True'

    # ---- 3. Idempotencia y simulacion -----------------------------------------
    $antes = [System.IO.File]::ReadAllBytes($cfg)
    $r = Update-ConfigJson -Ruta $cfg -Nuevas $nuevas
    Assert-Igual 'segunda vez: nada que escribir' $r.escrito $false
    Assert-Igual 'segunda vez: todo al dia' (Get-Acciones $r.cambios 'al-dia') 'civil3d,fea,revit-cdcrd,tekla'
    Assert-Igual 'segunda vez: el archivo no cambia' ([Convert]::ToBase64String([System.IO.File]::ReadAllBytes($cfg))) ([Convert]::ToBase64String($antes))
    Assert-Igual 'segunda vez: sin respaldo nuevo' (@(Get-ChildItem (Split-Path $cfg) -Filter '*.bak-cdcrd-*').Count) 1

    $sim = Join-Path $tmp 'sim\claude_desktop_config.json'
    Write-Utf8 $sim '{"mcpServers":{"fea":{"command":"py","args":["C:\\viejo\\CDCRD\\servidor-mcp\\src\\server.py"]}}}'
    $antes = [System.IO.File]::ReadAllText($sim)
    $r = Update-ConfigJson -Ruta $sim -Nuevas $nuevas -Simular
    Assert-Igual 'simulacion: informa lo que haria' (Get-Acciones $r.cambios 'actualizada') 'fea'
    Assert-Igual 'simulacion: no escribe' "$($r.escrito)|$([System.IO.File]::ReadAllText($sim) -eq $antes)" 'False|True'
    Assert-Igual 'simulacion: no deja respaldo' (@(Get-ChildItem (Split-Path $sim) -Filter '*.bak*').Count) 0

    # ---- 4. Claude Code: ~/.claude.json con datos ajenos ------------------------
    $cc = Join-Path $tmp 'home\.claude.json'
    Write-Utf8 $cc '{"numStartups":42,"firstStartTime":"2026-12-17T10:00:00.000Z","projects":{"C:/p":{"allowedTools":[],"history":[{"display":"hola"}]}},"mcpServers":{"csibridge":{"command":"python","args":["C:\\x\\otro\\mcp\\bridge\\src\\server.py"]}}}'
    $r = Update-ConfigJson -Ruta $cc -Nuevas $nuevas
    $leido = Read-JsonOrdenado $cc
    Assert-Igual 'Claude Code: fecha sin convertir' $leido['firstStartTime'] '2026-12-17T10:00:00.000Z'
    Assert-Igual 'Claude Code: numeros y proyectos intactos' "$($leido['numStartups'])|$($leido['projects']['C:/p']['history'][0]['display'])|$($leido['projects']['C:/p']['allowedTools'].Count)" '42|hola|0'
    Assert-Igual 'Claude Code: csibridge de otra carpeta no se toca si no se ofrece' $leido['mcpServers']['csibridge']['args'][0] 'C:\x\otro\mcp\bridge\src\server.py'
    Assert-Igual 'Claude Code: se agregan los nuevos' (Get-Acciones $r.cambios 'agregada') 'civil3d,fea,revit,tekla'

    # ---- 5. Codex: TOML con versiones viejas, extras y entradas ajenas -------------
    $toml = Join-Path $tmp 'home\.codex\config.toml'
    $textoToml = @"
model = "gpt-5"

[mcp_servers.node_repl]
command = 'C:\Program Files\Codex\node_repl.exe'
args = []

[mcp_servers.node_repl.env]
NODE = "1"

[mcp_servers.revit_tools]
enabled_tools = ["revit_estado", "revit_vigas"]
tool_timeout_sec = 600
command = '$py'
args = ['$vieja\revit-mcp-tools\src\server.py']

[mcp_servers.fea]
command = "C:\\Python\\python.exe"
args = [
  "$($vieja -replace '\\','\\')\\servidor-mcp\\src\\server.py",
]
startup_timeout_sec = 30

[otra_tabla]
clave = 1
"@
    $textoToml = ($textoToml -replace "\r?\n", "`r`n") + "`r`n" + "developer_instructions = '''`r`nuno`r`n`r`n`r`n    dos sangrado`r`n'''`r`n"
    Write-Utf8 $toml $textoToml
    $r = Update-ConfigToml -Ruta $toml -Nuevas $nuevas
    $bloques = Read-BloquesToml @([System.IO.File]::ReadAllText($toml) -split "\r?\n")
    $texto = [System.IO.File]::ReadAllText($toml)
    Assert-Igual 'Codex: entrada vieja con otro nombre reemplazada' (Get-Acciones $r.cambios 'reemplazada') 'revit_tools'
    Assert-Igual 'Codex: fea (args en varias lineas) se actualiza' (Get-Acciones $r.cambios 'actualizada') 'fea'
    Assert-Igual 'Codex: se agregan civil3d, revit y tekla' (Get-Acciones $r.cambios 'agregada') 'civil3d,revit,tekla'
    Assert-Igual 'Codex: fea apunta a la instalacion nueva' $bloques['fea'].entrada['args'][0] "$nueva\mcp\etabs\src\server.py"
    Assert-Igual 'Codex: fea conserva startup_timeout_sec' ($texto -match '(?m)^startup_timeout_sec = 30\r?$') $true
    Assert-Igual 'Codex: env escrito como subtabla' $bloques['tekla'].entrada['env']['PYTHONUTF8'] '1'
    Assert-Igual 'Codex: node_repl intacto' "$($bloques['node_repl'].entrada['command'])|$($bloques['node_repl'].entrada['env']['NODE'])" 'C:\Program Files\Codex\node_repl.exe|1'
    Assert-Igual 'Codex: revit_tools ya no esta' $bloques.Contains('revit_tools') $false
    $bloqueRevit = ($texto -split '\[mcp_servers\.revit\]')[1] -split '\r?\n\[' | Select-Object -First 1
    Assert-Igual 'Codex: revit hereda el tiempo de espera de revit_tools' ($bloqueRevit -match 'tool_timeout_sec = 600') $true
    Assert-Igual 'Codex: revit no hereda enabled_tools (ocultaria herramientas nuevas)' ($bloqueRevit -match 'enabled_tools') $false
    Assert-Igual 'Codex: lo que no es MCP se conserva' "$($texto -match '(?m)^model = "gpt-5"\r?$')|$($texto -match '(?m)^\[otra_tabla\]\s*\r?\nclave = 1')" 'True|True'
    Assert-Igual 'Codex: lineas en blanco y sangria del usuario intactas' ($texto.Contains("uno`r`n`r`n`r`n    dos sangrado")) $true
    Assert-Igual 'Codex: conserva los saltos CRLF' (([regex]::Matches($texto, "(?<!\r)\n")).Count) 0
    $antes = $texto
    $r = Update-ConfigToml -Ruta $toml -Nuevas $nuevas
    Assert-Igual 'Codex: segunda vez no escribe' "$($r.escrito)|$([System.IO.File]::ReadAllText($toml) -eq $antes)" 'False|True'
    Assert-Igual 'Codex: segunda vez todo al dia' (Get-Acciones $r.cambios 'al-dia') 'civil3d,fea,revit,tekla'
    Assert-Igual 'Codex: un respaldo' (@(Get-ChildItem (Split-Path $toml) -Filter '*.bak-cdcrd-*').Count) 1

    # ---- 6. Apps ausentes: se omiten con aviso y no se crea nada -------------------
    $vacio = Join-Path $tmp 'equipo-sin-ia'
    New-Item -ItemType Directory -Path "$vacio\home", "$vacio\Local", "$vacio\Roaming" -Force | Out-Null
    $rutas = Get-RutasClienteIA -Hogar "$vacio\home" -LocalAppData "$vacio\Local" -AppData "$vacio\Roaming"
    $res = Set-ClientesIA -D $null -Servidores $nuevas -Rutas $rutas
    Assert-Igual 'sin apps: se informan las tres principales como ausentes' (@($res | Where-Object { -not $_.presente } | ForEach-Object cliente) -join ',') 'claude-desktop,claude-code,codex'
    Assert-Igual 'sin apps: no se crea ningun archivo' (@(Get-ChildItem $vacio -Recurse -File).Count) 0

    # Solo Claude Desktop presente
    New-Item -ItemType Directory -Path "$vacio\Local\Claude-Data\claude_abc" -Force | Out-Null
    $rutas = Get-RutasClienteIA -Hogar "$vacio\home" -LocalAppData "$vacio\Local" -AppData "$vacio\Roaming"
    $res = Set-ClientesIA -D $null -Servidores $nuevas -Rutas $rutas
    Assert-Igual 'solo Claude Desktop: se configura' (@($res | Where-Object { $_.presente -and $_.escrito } | ForEach-Object cliente) -join ',') 'claude-desktop'
    Assert-Igual 'solo Claude Desktop: pide reiniciar solo Claude' (@(Get-PasosReinicio $res).Count) 1
    $res = Set-ClientesIA -D $null -Servidores $nuevas -Rutas $rutas
    Assert-Igual 'solo Claude Desktop, segunda vez: nada que reiniciar' (@(Get-PasosReinicio $res).Count) 0

    # ---- 7. Lista de servidores: catalogo, ruta de registro y programas -----------
    $repoFalso = Join-Path $tmp 'repo'
    foreach ($c in 'etabs', 'revit', 'revit-write', 'bridge') { Write-Utf8 "$repoFalso\mcp\$c\src\server.py" '' }
    $script:Raiz = $repoFalso
    $d = [pscustomobject]@{
        Locales = [pscustomobject]@{ Instalado = $false; Python = '' }
        Python = [pscustomobject]@{ Ruta = $py; Bits = 64 }
        Programas = [pscustomobject]@{ ETABS = 'x'; SAFE = 'x'; Revit = 'x'; Civil3D = $null; Tekla = $null; CSiBridge = 'x' }
    }
    $s = Get-ServidoresMcp $d -Base $nueva
    Assert-Igual 'se ofrecen los que tienen programa y archivo' (@($s.Keys) -join ',') 'fea,revit,revit-write,csibridge'
    Assert-Igual 'la ruta registrada es la de la instalacion fija' $s['revit-write'].args[0] "$nueva\mcp\revit-write\src\server.py"
    $script:Raiz = $repoReal

    # ---- 8. Reconocer servidores de CDCRD -------------------------------------
    Assert-Igual 'ruta vieja con nombre propio' (Get-IdServidorCdcrd -Entrada @{ command = 'py'; args = @('D:\x\servidor-mcp\src\server.py') } -Nombre 'fea') 'fea'
    Assert-Igual 'ruta vieja con otro nombre y sin marca CDCRD: ajena' (Get-IdServidorCdcrd -Entrada @{ command = 'py'; args = @('D:\x\servidor-mcp\src\server.py') } -Nombre 'otro') ''
    Assert-Igual 'cdcrd-local por modulo' (Get-IdServidorCdcrd -Entrada @{ command = 'py'; args = @('-m', 'cdcrd_local.server') }) 'cdcrd-local'
    Assert-Igual 'revit-write no se confunde con revit' (Get-IdServidorCdcrd -Entrada @{ command = 'py'; args = @('C:\CDCRD\mcp\revit-write\src\server.py') }) 'revit-write'

    # ---- 8b. Copias de desarrollo: no se reemplazan salvo que se pida ------------
    $dev = Join-Path $tmp 'CDCRD-dev'
    Write-Utf8 "$dev\mcp\safe\src\server.py" ''
    $ErrorActionPreference = 'Continue'
    & git init -q -b safe-pilotes $dev 2>$null | Out-Null
    $ErrorActionPreference = 'Stop'
    $cfgDev = Join-Path $tmp 'dev\claude_desktop_config.json'
    Write-Utf8 $cfgDev ('{"mcpServers":{"safe":{"command":"py","args":["' + ("$dev\mcp\safe\src\server.py" -replace '\\', '\\') + '"]}}}')
    $nuevaSafe = [ordered]@{ safe = [ordered]@{ command = $py; args = @("$nueva\mcp\safe\src\server.py"); env = [ordered]@{ PYTHONUTF8 = '1' } } }
    $r = Update-ConfigJson -Ruta $cfgDev -Nuevas $nuevaSafe
    Assert-Igual 'copia en rama de trabajo: se conserva y no se escribe' "$(Get-Acciones $r.cambios 'desarrollo')|$($r.escrito)" 'safe|False'
    $script:ReemplazarDesarrollo = $true
    $r = Update-ConfigJson -Ruta $cfgDev -Nuevas $nuevaSafe -Simular
    $script:ReemplazarDesarrollo = $false
    Assert-Igual 'con -ReemplazarDesarrollo se reemplaza' (Get-Acciones $r.cambios 'actualizada') 'safe'
    $ErrorActionPreference = 'Continue'
    & git -C $dev symbolic-ref HEAD refs/heads/master 2>$null | Out-Null
    $ErrorActionPreference = 'Stop'
    $r = Update-ConfigJson -Ruta $cfgDev -Nuevas $nuevaSafe -Simular
    Assert-Igual 'una copia en master si se reemplaza' (Get-Acciones $r.cambios 'actualizada') 'safe'

    # ---- 9. Copia estable: detecta la anterior y solo retira lo suyo --------------
    $origen = Join-Path $tmp 'zip\CDCRD-Digital-main'
    Write-Utf8 "$origen\instalar-cdcrd.ps1" '# v1'
    Write-Utf8 "$origen\CHANGELOG.md" "# Cambios`n`n## [0.2.0] - 2026-12-17`n"
    Write-Utf8 "$origen\mcp\etabs\src\server.py" 'print(1)'
    Write-Utf8 "$origen\mcp\etabs\src\viejo.py" 'x'
    Write-Utf8 "$origen\mcp\local\.venv\Scripts\python.exe" 'no se copia'
    Write-Utf8 "$origen\mcp\etabs\src\__pycache__\a.pyc" 'no se copia'
    Write-Utf8 "$origen\servidor-mcp\src\server.py" 'resto de la estructura vieja'
    $destino = Join-Path $tmp 'home2\.cdcrd-digital\app'
    $r = Install-CopiaEstable -Origen $origen -Destino $destino -CarpetasRaizExcluidas @('servidor-mcp') -Simular
    Assert-Igual 'copia simulada: no crea la carpeta' "$($r.copiado)|$(Test-Path $destino)" 'False|False'
    $r = Install-CopiaEstable -Origen $origen -Destino $destino -CarpetasRaizExcluidas @('servidor-mcp')
    Assert-Igual 'primera copia: sin version anterior' "$($r.copiado)|$($null -eq $r.previa)" 'True|True'
    Assert-Igual 'primera copia: version leida del CHANGELOG' $r.nueva.version '0.2.0'
    Assert-Igual 'no se copian entornos, cache ni carpetas viejas' "$(Test-Path "$destino\mcp\local\.venv")|$(Test-Path "$destino\mcp\etabs\src\__pycache__")|$(Test-Path "$destino\servidor-mcp")" 'False|False|False'
    Write-Utf8 "$destino\mcp\local\.venv\Scripts\python.exe" 'entorno de la instalacion'
    Write-Utf8 "$destino\mcp\tekla\puente\TeklaPuente.exe" 'compilado'
    Write-Utf8 "$destino\mcp\etabs\salidas\informe.txt" 'del usuario'
    Remove-Item "$origen\mcp\etabs\src\viejo.py"
    Write-Utf8 "$origen\mcp\etabs\src\server.py" 'print(2)'
    $huella1 = $r.nueva.huella
    $r = Install-CopiaEstable -Origen $origen -Destino $destino -CarpetasRaizExcluidas @('servidor-mcp')
    Assert-Igual 'actualizacion: detecta la version anterior' $r.previa.huella $huella1
    Assert-Igual 'actualizacion: la huella cambia con el codigo' ($r.nueva.huella -ne $huella1) $true
    Assert-Igual 'actualizacion: llega el archivo nuevo' ([System.IO.File]::ReadAllText("$destino\mcp\etabs\src\server.py")) 'print(2)'
    Assert-Igual 'actualizacion: se retira lo que la version ya no trae' "$($r.retirados)|$(Test-Path "$destino\mcp\etabs\src\viejo.py")" '1|False'
    Assert-Igual 'actualizacion: entorno, compilados y salidas intactos' "$(Test-Path "$destino\mcp\local\.venv\Scripts\python.exe")|$(Test-Path "$destino\mcp\tekla\puente\TeklaPuente.exe")|$(Test-Path "$destino\mcp\etabs\salidas\informe.txt")" 'True|True|True'
    Add-Content -LiteralPath (Join-Path $tmp 'home2\.cdcrd-digital\archivos.txt') -Value '..\..\fuera.txt'
    Write-Utf8 (Join-Path $tmp 'home2\fuera.txt') 'no tocar'
    Install-CopiaEstable -Origen $origen -Destino $destino -CarpetasRaizExcluidas @('servidor-mcp') | Out-Null
    Assert-Igual 'una linea alterada del manifiesto no borra fuera' (Test-Path (Join-Path $tmp 'home2\fuera.txt')) $true
    $incompleto = Join-Path $tmp 'incompleto'
    Write-Utf8 "$incompleto\README.md" 'x'
    $mensaje = ''
    try { Install-CopiaEstable -Origen $incompleto -Destino $destino | Out-Null } catch { $mensaje = $_.Exception.Message }
    Assert-Igual 'un origen sin instalador no se copia ni borra nada' "$($mensaje -like '*no parece una copia completa*')|$(Test-Path "$destino\mcp\etabs\src\server.py")" 'True|True'
    $r = Install-CopiaEstable -Origen $destino -Destino $destino
    Assert-Igual 'desde la propia carpeta instalada no copia' $r.copiado $false
    $mensaje = ''
    try { Install-CopiaEstable -Origen $origen -Destino "$origen\dentro" | Out-Null } catch { $mensaje = $_.Exception.Message }
    Assert-Igual 'no se instala dentro del propio repositorio' ($mensaje -like '*no puede estar dentro*') $true

    # ---- 10. Todo junto, en otro proceso y en modo silencioso ------------------
    # Equipo inventado: Claude Desktop con registros viejos, Codex sin nada, sin Claude Code.
    $eq = Join-Path $tmp 'equipo'
    $local = "$eq\Local"; $roaming = "$eq\Roaming"; $hogar = "$eq\home"
    $cfgEq = "$local\Claude-Data\claude_abc\claude_desktop_config.json"
    Write-Utf8 $cfgEq ('{"mcpServers":{"ajeno":{"command":"x.exe","args":[]},"fea":{"command":"py","args":["' + ($vieja -replace '\\', '\\') + '\\servidor-mcp\\src\\server.py"]}}}')
    Write-Utf8 "$hogar\.codex\config.toml" ''
    $instalada = "$hogar\.cdcrd-digital\app"
    $variables = @{ LOCALAPPDATA = $local; APPDATA = $roaming; USERPROFILE = $hogar; HOMEDRIVE = (Split-Path -Qualifier $hogar)
                    HOMEPATH = (Split-Path -NoQualifier $hogar); CDCRD_INSTALL_DIR = $instalada }
    $guardadas = @{}
    foreach ($k in $variables.Keys) { $guardadas[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $variables[$k]) }
    try {
        $ErrorActionPreference = 'Continue'   # stderr del proceso hijo no corta la prueba (PS 5.1)
        $instalador = Join-Path $repoReal 'instalar-cdcrd.ps1'
        $salida1 = & powershell -NoProfile -ExecutionPolicy Bypass -File $instalador -Accion clientes --silencioso 2>&1
        $codigo1 = $LASTEXITCODE
        $copia1 = (Get-Item $cfgEq).LastWriteTimeUtc
        $salida2 = & powershell -NoProfile -ExecutionPolicy Bypass -File $instalador -Accion clientes -Silencioso 2>&1
        $codigo2 = $LASTEXITCODE
        $simulada = & powershell -NoProfile -ExecutionPolicy Bypass -File $instalador -Accion clientes --dry-run -Json 2>&1
        $malo = & powershell -NoProfile -ExecutionPolicy Bypass -File $instalador --opcion-inventada 2>&1
        $codigoMalo = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = 'Stop'
        foreach ($k in $guardadas.Keys) { [Environment]::SetEnvironmentVariable($k, $guardadas[$k]) }
    }
    Assert-Igual 'silencioso: termina bien' "$codigo1|$codigo2" '0|0'
    Assert-Igual 'silencioso: no escribe en pantalla' (@($salida1 + $salida2 | Where-Object { "$_".Trim() }).Count) 0
    Assert-Igual 'la version queda en la carpeta fija' (Test-Path "$instalada\mcp\etabs\src\server.py") $true
    Assert-Igual 'queda la version registrada' (Test-Path "$hogar\.cdcrd-digital\version.json") $true
    Assert-Igual 'queda el informe en texto' (Test-Path "$hogar\.cdcrd-digital\ultima-instalacion.txt") $true
    $leido = Read-JsonOrdenado $cfgEq
    $propias = @($leido['mcpServers'].Keys | Where-Object { Get-IdServidorCdcrd -Entrada $leido['mcpServers'][$_] -Nombre $_ })
    $fuera = @($propias | Where-Object { (Get-RutaServidor $leido['mcpServers'][$_]) -notlike "$instalada*" })
    Assert-Igual 'Claude Desktop: todas las de CDCRD apuntan a la carpeta fija' ($fuera -join ',') ''
    Assert-Igual 'Claude Desktop: la ajena sigue' $leido['mcpServers'].Contains('ajeno') $true
    if ((Get-PythonReal) -and (Find-Programa '*Computers and Structures\ETABS*')) {
        Assert-Igual 'con ETABS en el equipo, fea viejo pasa a la carpeta fija' $leido['mcpServers']['fea']['args'][0] "$instalada\mcp\etabs\src\server.py"
    } else {
        Write-Host '[ -- ] sin ETABS o sin Python en este equipo: no se comprueba el reemplazo de fea' -ForegroundColor DarkYellow
    }
    Assert-Igual 'Claude Code ausente: no se crea ~/.claude.json' (Test-Path "$hogar\.claude.json") $false
    Assert-Igual 'segunda corrida: Claude Desktop no se reescribe' ((Get-Item $cfgEq).LastWriteTimeUtc) $copia1
    $sim = ($simulada | Out-String) | ConvertFrom-Json
    Assert-Igual 'simulacion por --dry-run: marcada y sin errores' "$($sim.ok)|$(@($sim.clientes | Where-Object { $_.escrito }).Count)" 'True|0'
    Assert-Igual 'opcion desconocida: se rechaza' ($codigoMalo -ne 0 -and ($malo | Out-String) -match 'Opcion no reconocida') $true
}
finally {
    if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force }
}

if ($fallos) { Write-Host "`n$fallos comprobaciones fallaron." -ForegroundColor Red; exit 1 }
Write-Host "`nTodas las comprobaciones pasaron." -ForegroundColor Green
