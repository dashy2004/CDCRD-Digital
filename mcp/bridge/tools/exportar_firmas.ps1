# Extrae por reflexion las firmas publicas de CSiAPIv1.dll (solo metadatos; no ejecuta nada de CSiBridge).
# Requiere PowerShell 7.  pwsh -File exportar_firmas.ps1 <CSiAPIv1.dll> <salida.json>
param([Parameter(Mandatory)][string]$Dll, [Parameter(Mandatory)][string]$Salida)
$ErrorActionPreference = 'Stop'
$asm = [Reflection.Assembly]::LoadFrom($Dll)
$flujo = [IO.File]::OpenRead($Dll)
$pe = [System.Reflection.PortableExecutable.PEReader]::new($flujo)
$md = [System.Reflection.Metadata.PEReaderExtensions]::GetMetadataReader($pe)
$sha = [Security.Cryptography.SHA256]::Create()
$base = @{ 'System.String' = 'string'; 'System.Int32' = 'i4'; 'System.Double' = 'r8'; 'System.Boolean' = 'bool'; 'System.Object' = 'object'; 'System.Byte' = 'u1'; 'System.Void' = 'void' }

function NombreTipo([Type]$t) {
    if ($t.IsByRef) { return (NombreTipo $t.GetElementType()) + '&' }
    if ($t.IsArray) { return (NombreTipo $t.GetElementType()) + '[]' }
    if ($base.ContainsKey($t.FullName)) { return $base[$t.FullName] }
    return $t.FullName
}
function HuellaFirma([int]$token) {
    $h = [System.Reflection.Metadata.Ecma335.MetadataTokens]::MethodDefinitionHandle($token -band 0xFFFFFF)
    $bytes = $md.GetBlobBytes($md.GetMethodDefinition($h).Signature)
    return [Convert]::ToHexString($sha.ComputeHash($bytes)).ToLower()
}
$interfaces = @($asm.GetTypes() | Where-Object { $_.IsInterface -and $_.IsPublic })
$metodos = foreach ($t in $interfaces) {
    foreach ($x in $t.GetMethods()) {
        $p = @($x.GetParameters())
        [ordered]@{
            interface = $t.FullName; name = $x.Name; token = '0x{0:x8}' -f $x.MetadataToken
            signature_sha256 = HuellaFirma $x.MetadataToken; return_type = NombreTipo $x.ReturnType
            parameter_types = @($p | ForEach-Object { NombreTipo $_.ParameterType })
            parameter_names = @($p | ForEach-Object Name)
        }
    }
}
$enums = foreach ($t in ($asm.GetTypes() | Where-Object { $_.IsEnum -and $_.IsPublic })) {
    $v = [ordered]@{}; foreach ($n in [Enum]::GetNames($t)) { $v[$n] = [int][Enum]::Parse($t, $n) }
    [ordered]@{ name = $t.FullName; values = $v }
}
$r = [ordered]@{
    artifact = [ordered]@{ name = Split-Path $Dll -Leaf; sha256 = (Get-FileHash $Dll).Hash.ToLower(); assembly_version = "$($asm.GetName().Version)"; mvid = "$($asm.ManifestModule.ModuleVersionId)" }
    producto = (Get-Item (Join-Path (Split-Path $Dll) 'CSiBridge.exe')).VersionInfo.ProductVersion
    interface_count = $interfaces.Count; methods = @($metodos); enums = @($enums)
}
$pe.Dispose()
[IO.File]::WriteAllText($Salida, ($r | ConvertTo-Json -Depth 8 -Compress))
"interfaces=$($interfaces.Count) metodos=$(@($metodos).Count) enums=$(@($enums).Count)"
