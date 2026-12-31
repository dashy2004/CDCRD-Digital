#Requires -Version 5.1
<#
.SYNOPSIS
  Compila la aplicación nativa en release y arma CDCRD-Instalador.exe.
.PARAMETER SinCompilar
  Empaqueta los ejecutables que ya estén en target\release. Solo comprueba que cdcrd.exe
  tenga la versión actual; no sabe si cdcrd-ventana.exe está al día.
.PARAMETER Version
  Sustituye la versión de nativo\Cargo.toml. Solo lo usa la prueba de actualización.
.PARAMETER Salida
  Carpeta del instalador. Por defecto, nativo\instalador\salida.
#>
param(
    [switch]$SinCompilar,
    [string]$Version,
    [string]$Salida
)
$ErrorActionPreference = 'Stop'

# cargo escribe su avance en stderr; con 'Stop', PowerShell 5.1 aborta si se redirige la salida.
function Invoke-Nativo([scriptblock]$Orden, [string]$SiFalla) {
    $ErrorActionPreference = 'Continue'
    & $Orden
    if ($LASTEXITCODE -ne 0) { throw $SiFalla }
}

function Find-Iscc {
    $candidatos = @(
        $env:ISCC
        (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
        "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
        "$env:ProgramFiles\Inno Setup 6\ISCC.exe"
    )
    foreach ($ruta in $candidatos) {
        if ($ruta -and (Test-Path -LiteralPath $ruta)) { return $ruta }
    }
    throw 'No se encontró Inno Setup 6. Instálelo con: winget install JRSoftware.InnoSetup --scope user'
}

function Get-Paquete([string]$Manifiesto) {
    $anterior = [Console]::OutputEncoding
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    try {
        $json = cargo metadata --manifest-path $Manifiesto --format-version 1 --no-deps
        if ($LASTEXITCODE -ne 0) { throw 'cargo metadata falló.' }
    }
    finally { [Console]::OutputEncoding = $anterior }
    $meta = $json | ConvertFrom-Json
    [pscustomobject]@{
        Version = ($meta.packages | Where-Object name -EQ 'cdcrd').version
        DirBin  = Join-Path $meta.target_directory 'release'
    }
}

$nativo = Split-Path $PSScriptRoot
$manifiesto = Join-Path $nativo 'Cargo.toml'
if (-not $Salida) { $Salida = Join-Path $PSScriptRoot 'salida' }
$iscc = Find-Iscc

# Rutas habituales de rustup y WinLibs, por si la consola no las tiene.
foreach ($dir in "$env:USERPROFILE\winlibs\mingw64\bin", "$env:USERPROFILE\.cargo\bin") {
    if ((Test-Path -LiteralPath $dir) -and ($env:Path -split ';') -notcontains $dir) {
        $env:Path = "$dir;$env:Path"
    }
}
if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '2' }

$paquete = Get-Paquete $manifiesto
if (-not $SinCompilar) {
    Invoke-Nativo { cargo build --release --locked -p cdcrd --manifest-path $manifiesto } 'La compilación falló.'
}
foreach ($nombre in 'cdcrd.exe', 'cdcrd-ventana.exe') {
    if (-not (Test-Path -LiteralPath (Join-Path $paquete.DirBin $nombre))) {
        throw "Falta $nombre en $($paquete.DirBin). Ejecute sin -SinCompilar."
    }
}

$versionFinal = $Version
if (-not $versionFinal) {
    $versionFinal = $paquete.Version
    # Evita publicar un instalador con ejecutables viejos.
    $dice = & (Join-Path $paquete.DirBin 'cdcrd.exe') --version
    if ($dice -ne "cdcrd $versionFinal") {
        throw "El ejecutable dice '$dice' y Cargo.toml dice $versionFinal. Ejecute sin -SinCompilar."
    }
}
$numerica = ($versionFinal -split '[-+]')[0]

Invoke-Nativo {
    & $iscc /Qp "/DVersionApp=$versionFinal" "/DVersionNumerica=$numerica" "/DDirBin=$($paquete.DirBin)" "/O$Salida" (Join-Path $PSScriptRoot 'cdcrd.iss')
} 'Inno Setup no pudo armar el instalador.'

$instalador = Get-Item -LiteralPath (Join-Path $Salida 'CDCRD-Instalador.exe')
'{0}  (versión {1}, {2:N1} MB)' -f $instalador.FullName, $versionFinal, ($instalador.Length / 1MB)
'SHA256  {0}' -f (Get-FileHash -LiteralPath $instalador.FullName -Algorithm SHA256).Hash
