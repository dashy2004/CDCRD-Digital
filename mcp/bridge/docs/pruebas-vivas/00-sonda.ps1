# Solo lectura: que modelo esta abierto y que responde el Bridge Modeler.
. "$PSScriptRoot\comun.ps1"
Iniciar '00-sonda'

Paso 'S1 modelo' {
    $v = ''; $n = 0.0; Rc ($m.GetVersion([ref]$v, [ref]$n)) 'GetVersion'
    "version $v archivo=$($m.GetModelFilename($false)) bloqueado=$($m.GetModelIsLocked()) unidades=$($m.GetPresentUnits())"
}
Paso 'S2 BridgeModeler_1' { if ($null -eq $bm) { throw 'BridgeModeler_1 es nulo' }; "tipo $($bm.GetType().FullName)" }
Paso 'S3 conteos' {
    "ejes=$($bm.LayoutLine.Count()) tableros=$($bm.DeckSection.Count()) estribos=$($bm.Abutment.Count()) " +
    "pilas=$($bm.Bent.Count()) apoyos=$($bm.Bearing.Count()) diafragmas=$($bm.Diaphragm.Count()) " +
    "puentes=$($bm.BridgeObject.Count()) carriles=$($bm.Lane.Count()) vehiculos=$($bm.Vehicle.Count())"
}
Paso 'S4 interfaz anterior BridgeObj' { "BridgeObj nulo=$($null -eq $m.BridgeObj) Count=$($m.BridgeObj.Count())" }
Paso 'S5 materiales y secciones' {
    $n = 0; $a = [string[]]@(); Rc ($m.PropMaterial.GetNameList([ref]$n, [ref]$a, [Enum]::ToObject([CSiBridge1.eMatType], 0))) 'PropMaterial.GetNameList'
    $k = 0; $b = [string[]]@(); Rc ($m.PropFrame.GetNameList([ref]$k, [ref]$b, [Enum]::ToObject([CSiBridge1.eFramePropType], 0))) 'PropFrame.GetNameList'
    "materiales=$($a -join ',') secciones=$($b -join ',')"
}
Paso 'S6 regiones y normas de vehiculos' {
    $n = 0; $a = [string[]]@(); Rc ($bm.Vehicle.GetRegionsAvailableForImport([ref]$n, [ref]$a)) 'GetRegionsAvailableForImport'
    $t = foreach ($r in $a) {
        $k = 0; $s = [string[]]@(); Rc ($bm.Vehicle.GetStandardsAvailableForImport($r, [ref]$k, [ref]$s)) "Standards $r"
        "$r[$($s -join '; ')]"
    }
    $t -join ' | '
}
Terminar
