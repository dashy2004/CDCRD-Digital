#Requires -Version 5.1
<#
.SYNOPSIS
  Instala en silencio en una carpeta temporal, comprueba, actualiza, desinstala y
  comprueba que no quede nada. Termina con 0 si todo pasa.
.DESCRIPTION
  Escribe en el registro y en el menú Inicio del usuario actual, así que no se ejecuta
  si CDCRD-Digital ya está instalado. Necesita haber corrido construir.ps1.
#>
$ErrorActionPreference = 'Stop'

$idDesinstalacion = '{1B73E14C-577D-4429-9356-40FFCB7147D5}_is1'
$claveDesinstalacion = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$idDesinstalacion"
$claveExtension = 'HKCU:\Software\Classes\.cdcrd'
$claveTipo = 'HKCU:\Software\Classes\CDCRD.Proyecto'
$accesoMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'CDCRD-Digital.lnk'
$accesoEscritorio = Join-Path ([Environment]::GetFolderPath('Desktop')) 'CDCRD-Digital.lnk'
$instalador = Join-Path $PSScriptRoot 'salida\CDCRD-Instalador.exe'

$fallas = New-Object System.Collections.Generic.List[string]
function Test-Que([string]$Que, [bool]$Cumple) {
    if ($Cumple) { Write-Host "  ok     $Que" }
    else {
        Write-Host "  FALLA  $Que"
        $fallas.Add($Que)
    }
}

function Invoke-Silencioso([string]$Programa, [string[]]$Extra) {
    $argumentos = @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $Extra
    $p = Start-Process -FilePath $Programa -ArgumentList $argumentos -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "$Programa terminó con $($p.ExitCode)." }
}

function Get-Acceso([string]$Ruta) {
    (New-Object -ComObject WScript.Shell).CreateShortcut($Ruta).TargetPath
}

function Get-Orden {
    # Lo que Windows ejecutará al abrir un .cdcrd, no solo lo que quedó escrito.
    if (-not ('Cdcrd.Asociacion' -as [type])) {
        Add-Type -Namespace Cdcrd -Name Asociacion -MemberDefinition @'
[DllImport("shlwapi.dll", CharSet = CharSet.Unicode)]
public static extern uint AssocQueryString(uint flags, uint str, string assoc, string extra,
    System.Text.StringBuilder salida, ref uint largo);
'@
    }
    $texto = New-Object System.Text.StringBuilder 2048
    [uint32]$largo = 2048
    $hr = [Cdcrd.Asociacion]::AssocQueryString(0, 1, '.cdcrd', 'open', $texto, [ref]$largo)
    if ($hr -ne 0) { return '' }
    $texto.ToString()
}

function Get-VersionDe([string]$Exe) {
    (& $Exe --version) -replace '^cdcrd ', ''
}

function Test-Instalacion([string]$Destino, [string]$Version, [string]$Que) {
    $ventana = Join-Path $Destino 'cdcrd-ventana.exe'
    foreach ($nombre in 'cdcrd-ventana.exe', 'cdcrd.exe', 'LICENCIA.txt', 'AVISO.txt', 'unins000.exe') {
        Test-Que "$Que`: está $nombre" (Test-Path -LiteralPath (Join-Path $Destino $nombre))
    }
    $entrada = Get-ItemProperty -LiteralPath $claveDesinstalacion -ErrorAction SilentlyContinue
    Test-Que "$Que`: figura en Aplicaciones instaladas como CDCRD-Digital" ($entrada.DisplayName -eq 'CDCRD-Digital')
    Test-Que "$Que`: versión registrada $Version" ($entrada.DisplayVersion -eq $Version)
    Test-Que "$Que`: tiene orden de desinstalación" ([bool]$entrada.UninstallString)
    Test-Que "$Que`: acceso en el menú Inicio" ((Test-Path -LiteralPath $accesoMenu) -and (Get-Acceso $accesoMenu) -eq $ventana)
    $tipo = (Get-ItemProperty -LiteralPath $claveExtension -ErrorAction SilentlyContinue).'(default)'
    Test-Que "$Que`: .cdcrd apunta a CDCRD.Proyecto" ($tipo -eq 'CDCRD.Proyecto')
    Test-Que "$Que`: Windows abre .cdcrd con la ventana y le pasa la ruta" ((Get-Orden) -eq "`"$ventana`" `"%1`"")
}

if (-not (Test-Path -LiteralPath $instalador)) {
    Write-Host "Falta $instalador. Ejecute primero construir.ps1."
    exit 2
}
$previos = @($claveDesinstalacion, $claveExtension, $claveTipo, $accesoMenu, $accesoEscritorio) |
    Where-Object { Test-Path -LiteralPath $_ }
if ($previos) {
    Write-Host "Ya hay algo de CDCRD-Digital en esta cuenta; la prueba lo borraría. No se ejecuta:"
    $previos | ForEach-Object { Write-Host "  $_" }
    exit 2
}

$raiz = Join-Path ([IO.Path]::GetTempPath()) "cdcrd-prueba-$([guid]::NewGuid().ToString('N'))"
$destino = Join-Path $raiz 'programa con espacios'
$documentos = Join-Path $raiz 'documentos'
$anterior = Join-Path $raiz 'anterior'
New-Item -ItemType Directory -Path $documentos, $anterior | Out-Null

$completa = $false
try {
    Write-Host 'Armando un instalador de una versión anterior (0.0.1)...'
    & (Join-Path $PSScriptRoot 'construir.ps1') -SinCompilar -Version '0.0.1' -Salida $anterior | Out-Null

    Write-Host 'Instalación nueva, en silencio y sin icono de escritorio'
    Invoke-Silencioso (Join-Path $anterior 'CDCRD-Instalador.exe') @("/DIR=`"$destino`"", "/LOG=`"$raiz\instalar.log`"")
    Test-Instalacion $destino '0.0.1' 'nueva'
    Test-Que 'nueva: sin icono de escritorio si no se pide' (-not (Test-Path -LiteralPath $accesoEscritorio))
    $dice = & (Join-Path $destino 'cdcrd.exe') --version
    Test-Que "nueva: cdcrd --version responde ($dice)" ($LASTEXITCODE -eq 0 -and $dice -match '^cdcrd \d+\.\d+\.\d+')
    $version = Get-VersionDe (Join-Path $destino 'cdcrd.exe')

    Set-Content -LiteralPath (Join-Path $documentos 'obra.cdcrd') -Value 'proyecto del usuario'
    Set-Content -LiteralPath (Join-Path $documentos 'memoria.docx') -Value 'documento del usuario'
    Set-Content -LiteralPath (Join-Path $destino 'dentro.cdcrd') -Value 'proyecto guardado junto al programa'

    # Se estropean los ejecutables instalados: la actualización tiene que reponerlos.
    $huellas = @{}
    foreach ($nombre in 'cdcrd-ventana.exe', 'cdcrd.exe') {
        $exe = Join-Path $destino $nombre
        $huellas[$nombre] = (Get-FileHash -LiteralPath $exe).Hash
        Set-Content -LiteralPath $exe -Value 'ejecutable viejo'
    }

    Write-Host "Actualización encima, a la versión $version, con icono de escritorio"
    Invoke-Silencioso $instalador @('/TASKS="escritorio"', "/LOG=`"$raiz\actualizar.log`"")
    Test-Instalacion $destino $version 'actualizada'
    foreach ($nombre in $huellas.Keys) {
        $hay = (Get-FileHash -LiteralPath (Join-Path $destino $nombre)).Hash
        Test-Que "actualizada: repone $nombre" ($hay -eq $huellas[$nombre])
    }
    Test-Que 'actualizada: icono de escritorio al pedirlo' ((Test-Path -LiteralPath $accesoEscritorio) -and
        (Get-Acceso $accesoEscritorio) -eq (Join-Path $destino 'cdcrd-ventana.exe'))
    $entradas = @(Get-ChildItem 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall' |
        Where-Object { $_.GetValue('DisplayName') -eq 'CDCRD-Digital' })
    Test-Que 'actualizada: una sola entrada en Aplicaciones instaladas' ($entradas.Count -eq 1)

    Write-Host 'Desinstalación con el programa en uso'
    # Bloquear la escritura imita a la ventana abierta sin abrirla en pantalla.
    $enUso = [IO.File]::Open((Join-Path $destino 'cdcrd-ventana.exe'), 'Open', 'Read', 'Read')
    try {
        $p = Start-Process -FilePath (Join-Path $destino 'unins000.exe') -Wait -PassThru -ArgumentList @(
            '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
        Test-Que 'en uso: el desinstalador se detiene y avisa' ($p.ExitCode -ne 0)
        Test-Instalacion $destino $version 'en uso'
    }
    finally { $enUso.Close() }

    Write-Host 'Desinstalación en silencio'
    Invoke-Silencioso (Join-Path $destino 'unins000.exe') @("/LOG=`"$raiz\desinstalar.log`"")
    # El desinstalador termina de borrarse desde una copia temporal.
    for ($i = 0; $i -lt 60 -and (Test-Path -LiteralPath (Join-Path $destino 'unins000.exe')); $i++) {
        Start-Sleep -Milliseconds 500
    }
    foreach ($ruta in $claveDesinstalacion, $claveExtension, $claveTipo, $accesoMenu, $accesoEscritorio) {
        Test-Que "desinstalada: no queda $ruta" (-not (Test-Path -LiteralPath $ruta))
    }
    $quedan = @(Get-ChildItem -LiteralPath $destino -Force -Recurse | ForEach-Object Name)
    Test-Que "desinstalada: en la carpeta del programa solo queda lo del usuario ($($quedan -join ', '))" (
        $quedan.Count -eq 1 -and $quedan[0] -eq 'dentro.cdcrd')
    foreach ($nombre in 'obra.cdcrd', 'memoria.docx') {
        Test-Que "desinstalada: se conserva $nombre" (Test-Path -LiteralPath (Join-Path $documentos $nombre))
    }
    $completa = $true
}
finally {
    $entrada = Get-ItemProperty -LiteralPath $claveDesinstalacion -ErrorAction SilentlyContinue
    if ($entrada -and $entrada.InstallLocation -like "$raiz*") {
        Write-Host 'Quitando lo que dejó la prueba...'
        Invoke-Silencioso ($entrada.UninstallString.Trim('"')) @()
    }
    if ($completa -and $fallas.Count -eq 0) {
        Remove-Item -LiteralPath $raiz -Recurse -Force -ErrorAction SilentlyContinue
    }
    elseif (-not $completa) { Write-Host "La prueba se interrumpió. Registros en $raiz" }
}

if ($fallas.Count -gt 0) {
    Write-Host "PRUEBA FALLIDA: $($fallas.Count). Registros en $raiz"
    exit 1
}
Write-Host 'PRUEBA APROBADA'
exit 0
