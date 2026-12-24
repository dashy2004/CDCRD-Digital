# Abre MemoriaPlus usando el Python y el motor que vienen en este paquete.
$ErrorActionPreference = 'Stop'
try {
    $motor = Join-Path $PSScriptRoot 'memoria-diseno'
    $python = Join-Path $PSScriptRoot 'python\python.exe'
    if (-not (Test-Path -LiteralPath $python)) {
        throw 'Falta python\python.exe. Extraiga todo el zip antes de abrir la aplicacion.'
    }
    & $python -s -c 'import docx, matplotlib, pymupdf, PIL, xlrd, openpyxl, comtypes, win32gui'
    if ($LASTEXITCODE -ne 0) { throw 'El Python del paquete no carga sus librerias. Extraiga de nuevo el zip.' }

    # La aplicacion llama a "python": se le pone primero el del paquete.
    $env:PATH = (Split-Path $python) + ';' + $env:PATH
    $env:MEMORIA_DISENO_DIR = $motor
    $env:PYTHONNOUSERSITE = '1'
    $env:PYTHONDONTWRITEBYTECODE = '1'
    Start-Process -FilePath (Join-Path $PSScriptRoot 'app\MemoriaPlus.exe') -WorkingDirectory $PSScriptRoot `
        -ArgumentList '--diseno', '--modo=calculos', '--tab=Generar'
}
catch {
    Write-Host $_.Exception.Message
    exit 1
}
