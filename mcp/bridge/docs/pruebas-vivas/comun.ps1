# Funciones comunes de las pruebas vivas del Bridge Modeler (CSiBridge 27, Windows PowerShell 5.1).
# Se conecta a la instancia YA abierta; nunca arranca ni cierra CSiBridge.
# Uso desde cada guion:  . "$PSScriptRoot\comun.ps1"; Iniciar '01-tablero'
$ErrorActionPreference = 'Stop'
$script:Programa = 'C:\Program Files\Computers and Structures\CSiBridge 27'
$script:Copias = 'C:\Documentos\AIQ-CSiBridge\copias'
$script:Original = 'puente-control-1217-2.bdb'
$script:fallas = 0

function L([string]$t) { Add-Content $script:log $t -Encoding UTF8; Write-Output $t }

function Iniciar([string]$nombre) {
    $script:log = Join-Path $PSScriptRoot "$nombre.log"
    Set-Content $script:log "== $nombre  $(Get-Date -Format s)" -Encoding UTF8
    $ids = @((Get-Process CSiBridge -ErrorAction SilentlyContinue).Id)
    if ($ids.Count -ne 1) { throw "Se esperaba UNA instancia abierta de CSiBridge; hay $($ids.Count)" }
    [void][Reflection.Assembly]::LoadFrom("$script:Programa\CSiBridge1.dll")
    $script:obj = (New-Object CSiBridge1.Helper).GetObject('CSI.CSiBridge.API.SapObject')
    $global:m = $script:obj.SapModel
    $global:bm = $global:m.BridgeModeler_1
}

# Cada paso imprime PASA con el valor leido de vuelta, o FALLA con el error exacto.
# Nombres con prefijo: PowerShell hereda el alcance y un parametro $n taparia el $n del guion.
function Paso([string]$_pasoNombre, [scriptblock]$_pasoBloque) {
    try { $_pasoValor = & $_pasoBloque; L "$_pasoNombre PASA  $_pasoValor" }
    catch { $script:fallas++; L "$_pasoNombre FALLA $($_.Exception.Message)" }
}

# Toda llamada a la API debe devolver 0.
function Rc($codigo, [string]$llamada) { if ($codigo -ne 0) { throw "$llamada devolvio $codigo" } }

function Igual($leido, $esperado, [string]$que, [double]$tol = 1e-6) {
    if ($esperado -is [double] -or $esperado -is [int]) { $ok = [math]::Abs($leido - $esperado) -le $tol }
    else { $ok = "$leido" -eq "$esperado" }
    if (-not $ok) { throw "$que leido=$leido esperado=$esperado" }
}

# Las pruebas solo escriben si el modelo abierto es una copia de la carpeta de copias.
function ExigirCopia {
    $f = $global:m.GetModelFilename($true)
    if (-not $f.StartsWith($script:Copias + '\', 'OrdinalIgnoreCase')) { throw "El modelo abierto no es una copia: $f" }
}

# Guarda con nombre nuevo; nunca sobrescribe.
function GuardarNuevo([string]$base) {
    New-Item -ItemType Directory -Force $script:Copias | Out-Null
    $f = Join-Path $script:Copias "$base.bdb"; $i = 1
    while (Test-Path $f) { $i++; $f = Join-Path $script:Copias "$base-$i.bdb" }
    Rc ($global:m.File.Save($f)) 'File.Save'
    if (-not (Test-Path $f)) { throw "No existe tras guardar: $f" }
    return $f
}

# Abre una copia existente de la carpeta de copias.
function AbrirCopia([string]$base) {
    ExigirCopia
    $f = Join-Path $script:Copias "$base.bdb"
    if (-not (Test-Path $f)) { throw "No existe la copia $f" }
    Rc ($global:m.File.OpenFile($f)) 'File.OpenFile'
    Igual $global:m.GetModelFilename($true) $f 'modelo abierto'
    Rc ($global:m.SetPresentUnits(6)) 'SetPresentUnits'
}

function IgualLista($leido, $esperado, [string]$que) {
    if (@($leido).Count -ne @($esperado).Count) { throw "$que leido=$($leido -join ';') esperado=$($esperado -join ';')" }
    for ($i = 0; $i -lt @($leido).Count; $i++) { Igual ([double]$leido[$i]) ([double]$esperado[$i]) "$que[$i]" }
}

function Terminar { L "== FIN fallas=$script:fallas" }
