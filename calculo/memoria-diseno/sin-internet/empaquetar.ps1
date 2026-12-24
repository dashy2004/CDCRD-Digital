<#
.SYNOPSIS
  Arma un zip para usar el motor con la pantalla de MemoriaPlus en un equipo sin internet.

.DESCRIPTION
  El zip lleva la aplicación MemoriaPlus ya publicada, este motor, un Python propio con sus
  dependencias y el ejemplo de 27 losas. Armarlo sí necesita internet (pip descarga las
  dependencias); usarlo, no. ETABS y SAFE no van dentro: se usan los instalados en el equipo.

.PARAMETER App
  Carpeta que contiene MemoriaPlus.exe, publicada como autocontenida para Windows x64
  (EstructurasRD, rama codex/memoriaplus-diseno).

.PARAMETER Salida
  Ruta del zip que se crea. Si ya existe, se reemplaza.

.PARAMETER Python
  Carpeta de un Python de 64 bits que se pueda copiar (la que contiene python.exe, no un
  entorno virtual). Por defecto, el Python 3.12 que administra uv.

.PARAMETER SinDependencias
  No instala las dependencias. Solo sirve para probar el armado.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$App,
    [Parameter(Mandatory)][string]$Salida,
    [string]$Python,
    [switch]$SinDependencias
)
$ErrorActionPreference = 'Stop'
$motor = Split-Path $PSScriptRoot -Parent

if (-not (Test-Path -LiteralPath (Join-Path $App 'MemoriaPlus.exe'))) {
    throw "No hay MemoriaPlus.exe en $App"
}
if (-not $Python) {
    $uv = Get-Command uv -ErrorAction SilentlyContinue
    if ($uv) { $encontrado = & $uv.Source python find --managed-python --no-project 3.12 2>$null }
    if (-not $encontrado) { throw 'Indique -Python, o instale uno con: uv python install 3.12' }
    $Python = Split-Path $encontrado
}
$interprete = Join-Path $Python 'python.exe'
if (-not (Test-Path -LiteralPath $interprete)) { throw "No hay python.exe en $Python" }
# En un entorno de Windows, pyvenv.cfg está un nivel arriba de Scripts\python.exe.
$completa = (Resolve-Path -LiteralPath $Python).ProviderPath
if ((Test-Path -LiteralPath (Join-Path $completa 'pyvenv.cfg')) -or
    (Test-Path -LiteralPath (Join-Path (Split-Path $completa) 'pyvenv.cfg'))) {
    throw "$Python es un entorno virtual y no se puede copiar a otro equipo."
}

$trabajo = Join-Path ([IO.Path]::GetTempPath()) ('memoria-paquete-' + [guid]::NewGuid().ToString('N'))
try {
    New-Item -ItemType Directory -Path $trabajo | Out-Null
    Copy-Item -LiteralPath $App -Destination (Join-Path $trabajo 'app') -Recurse
    # Lista fija: en ejemplo\ puede haber datos de un proyecto real que git no muestra.
    $destinoEjemplo = New-Item -ItemType Directory -Path (Join-Path $trabajo 'Ejemplo')
    foreach ($nombre in 'fuentes.json', 'fuentes.plantilla.json', 'memoria.plantilla.json',
        'sistema_demo_27_losas.DL', 'sistema_demo_27_losas.TXT') {
        Copy-Item -LiteralPath (Join-Path $motor "ejemplo\$nombre") -Destination $destinoEjemplo
    }
    foreach ($nombre in 'Iniciar.ps1', 'Abrir MemoriaPlus.cmd', 'LEEME.txt') {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $nombre) -Destination $trabajo
    }

    $destinoMotor = New-Item -ItemType Directory -Path (Join-Path $trabajo 'memoria-diseno')
    Get-ChildItem -LiteralPath $motor -File |
        Where-Object { $_.Extension -eq '.py' -or $_.Name -eq 'requirements.txt' } |
        Copy-Item -Destination $destinoMotor
    Copy-Item -LiteralPath (Join-Path $motor '..\..\LICENSE') -Destination (Join-Path $destinoMotor 'LICENSE.txt')

    # Del intérprete se deja fuera lo que haya instalado el usuario y lo que solo sirve para compilar.
    $destinoPython = New-Item -ItemType Directory -Path (Join-Path $trabajo 'python')
    Get-ChildItem -LiteralPath $Python |
        Where-Object { $_.Name -notin 'Lib', 'Scripts', 'include', 'libs', 'tcl' } |
        Copy-Item -Destination $destinoPython -Recurse
    $lib = Join-Path $Python 'Lib'
    if (Test-Path -LiteralPath $lib) {
        $destinoLib = New-Item -ItemType Directory -Path (Join-Path $destinoPython 'Lib')
        Get-ChildItem -LiteralPath $lib |
            Where-Object { $_.Name -notin 'site-packages', '__pycache__', 'EXTERNALLY-MANAGED' } |
            Copy-Item -Destination $destinoLib -Recurse
    }

    if (-not $SinDependencias) {
        $paquetes = Join-Path $destinoPython 'Lib\site-packages'
        & $interprete -m pip install --quiet --disable-pip-version-check --target $paquetes `
            -r (Join-Path $motor 'requirements.txt')
        if ($LASTEXITCODE -ne 0) { throw 'No se pudieron instalar las dependencias en el paquete.' }
    }
    Get-ChildItem -LiteralPath $trabajo -Recurse -Directory -Filter '__pycache__' |
        Remove-Item -Recurse -Force

    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Salida)
    New-Item -ItemType Directory -Force -Path (Split-Path $zip) | Out-Null
    if (Test-Path -LiteralPath $zip) { Remove-Item -LiteralPath $zip -Force }
    [IO.Compression.ZipFile]::CreateFromDirectory($trabajo, $zip)
    Write-Host "Paquete listo: $zip"
}
finally {
    if (Test-Path -LiteralPath $trabajo) { Remove-Item -LiteralPath $trabajo -Recurse -Force }
}
