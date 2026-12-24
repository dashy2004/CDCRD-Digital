# Cotas de apoyo en estribos, Update del modelo enlazado, carriles, y codificacion de vehiculos de la
# biblioteca de CSI. Abre la copia que deja 01-tablero.ps1.
. "$PSScriptRoot\comun.ps1"
Iniciar '02-modelo-y-vehiculos'
$EJE = 'EJE-PRUEBA'; $PTE = 'PUENTE-PRUEBA'
Paso 'A0 abrir la copia 01' { AbrirCopia 'etapa2-01-tablero'; Split-Path $m.GetModelFilename($true) -Leaf }
if ($script:fallas) { Terminar; exit 1 }

Paso 'D7 cota de apoyo en estribos' {
    foreach ($q in @(@(1, 'APOYO-FIJO'), @(2, 'APOYO-MOVIL'))) {
        $ta = 0; $pr = ''; $re = ''; $el = 0.0; $ro = 0.0; $na = 0; $sp = 0.0; $of = 0.0
        $g = { Rc ($bm.BridgeObject.AbutmentAssign.GetBearingAssignment($PTE, $q[0], [ref]$ta, [ref]$pr, [ref]$re, [ref]$el, [ref]$ro, [ref]$na, [ref]$sp, [ref]$of)) 'GetBearingAssignment' }
        . $g; $antes = $el
        Rc ($bm.BridgeObject.AbutmentAssign.SetBearingAssignment($PTE, $q[0], 1, $q[1], 'None', -1.6, 0, 1, 0, 0)) 'SetBearingAssignment'
        . $g; Igual $el -1.6 'cota'; Igual $pr $q[1] 'apoyo'; "estribo $($q[0]): $pr z antes=$antes ahora=$el"
    }
}
Paso 'D8 subestructura de estribos' {
    foreach ($i in 1, 2) {
        $t = 0; $p = ''; $e = 0.0; $h = 0.0
        Rc ($bm.BridgeObject.AbutmentAssign.GetSubstructureAssignment($PTE, $i, [ref]$t, [ref]$p, [ref]$e, [ref]$h)) 'GetSubstructureAssignment'
        "estribo ${i}: tipo=$t prop=$p z=$e desfase=$h"
    }
    $c = 0.0; $h = 0.0
    Rc ($bm.BridgeObject.BentAssign.GetBentLocation($PTE, 'LUZ-1', [ref]$c, [ref]$h)) 'GetBentLocation'
    "pila: z=$c desfase=$h"
}
Paso 'F1 Update: modelo de areas' {
    $rc = $bm.BridgeObject.Update($PTE, 4, 2, 1.2, $true, 3.0, 1.5, 1.5, $false); Rc $rc 'BridgeObject.Update'
    $n = 0; $a = [string[]]@(); Rc ($bm.BridgeObject.GetBridgeObjectsWithPendingChanges([ref]$n, [ref]$a)) 'GetBridgeObjectsWithPendingChanges'
    Igual $n 0 'puentes con cambios pendientes'
    "areas=$($m.AreaObj.Count()) barras=$($m.FrameObj.Count('All')) enlaces=$($m.LinkObj.Count()) pendientes=$n"
}
Paso 'E1 carriles desde el eje' {
    foreach ($q in @(@('CARRIL-1', -1.8), @('CARRIL-2', 1.8))) {
        $nm = $q[0]; $l = $EJE; Rc ($bm.Lane.AddNewFromLayoutLine([ref]$nm, [ref]$l)) 'AddNewFromLayoutLine'
        $ll = [string[]]($EJE, $EJE); $es = [double[]](0, 50); $de = [double[]]($q[1], $q[1]); $an = [double[]](3.6, 3.6); $r = [double[]](0, 0)
        Rc ($bm.Lane.SetLaneFromLayoutLine($nm, 2, [ref]$ll, [ref]$es, [ref]$de, [ref]$an, [ref]$r, 0, 'Default', $false, $false, 3.0, 3.0, $true, $true, 4.0, 10.0, -1, '')) 'SetLaneFromLayoutLine'
        $n = 0; $l2 = [string[]]@(); $e2 = [double[]]@(); $d2 = [double[]]@(); $a2 = [double[]]@(); $r2 = [double[]]@(); $tp = 0; $gr = ''
        $i1 = $false; $i2 = $false; $x1 = 0.0; $x2 = 0.0; $u1 = $false; $u2 = $false; $f1 = 0.0; $f2 = 0.0; $co = 0; $no = ''
        Rc ($bm.Lane.GetLaneFromLayoutLine($nm, [ref]$n, [ref]$l2, [ref]$e2, [ref]$d2, [ref]$a2, [ref]$r2, [ref]$tp, [ref]$gr, [ref]$i1, [ref]$i2, [ref]$x1, [ref]$x2, [ref]$u1, [ref]$u2, [ref]$f1, [ref]$f2, $co, $no)) 'GetLaneFromLayoutLine'
        Igual $d2[0] $q[1] 'desfase'; Igual $a2[0] 3.6 'ancho'; "$nm estaciones=$($e2 -join '..') desfase=$($d2[0]) ancho=$($a2[0]) tipo=$tp"
    }
}
Paso 'E2 biblioteca AASHTO de CSI (solo lectura de nombres)' {
    $n = 0; $v = [string[]]@(); Rc ($bm.Vehicle.GetVehiclesAvailableForImport('United States', 'AASHTO', [ref]$n, [ref]$v)) 'GetVehiclesAvailableForImport'
    "total=${n}: $($v -join ', ')"
}
Paso 'E3 importar HL-93 y leer su codificacion' {
    $n = 0; $v = [string[]]@(); [void]$bm.Vehicle.GetVehiclesAvailableForImport('United States', 'AASHTO', [ref]$n, [ref]$v)
    foreach ($x in ($v | Where-Object { $_ -match 'HL-?93[KM]' })) { Rc ($bm.Vehicle.ImportVehicle('United States', 'AASHTO', $x)) "ImportVehicle $x" }
    $k = 0; $w = [string[]]@(); Rc ($bm.Vehicle.GetNameList([ref]$k, [ref]$w)) 'Vehicle.GetNameList'
    foreach ($x in $w) {
        $su = 0.0; $sa = 0.0; $c = 0; $t = [int[]]@(); $mi = [double[]]@(); $ma = [double[]]@(); $q = [double[]]@(); $tq = [int[]]@(); $bq = [double[]]@(); $p = [double[]]@(); $tp = [int[]]@(); $bp = [double[]]@()
        Rc ($bm.Vehicle.GetVerticalLoads($x, [ref]$su, [ref]$sa, [ref]$c, [ref]$t, [ref]$mi, [ref]$ma, [ref]$q, [ref]$tq, [ref]$bq, [ref]$p, [ref]$tp, [ref]$bp)) "GetVerticalLoads $x"
        $R = { param($z) ($z | ForEach-Object { [math]::Round($_, 3) }) -join ';' }
        "`n    $x SFu=$su SFe=$sa tipo=$($t -join ';') dmin=$(& $R $mi) dmax=$(& $R $ma) q=$(& $R $q) tq=$($tq -join ';') bq=$(& $R $bq) P=$(& $R $p) tp=$($tp -join ';') bp=$(& $R $bp)"
    }
}
Paso 'G2 guardar' { $f = GuardarNuevo 'etapa2-02-modelo'; "archivo=$(Split-Path $f -Leaf) bytes=$((Get-Item $f).Length)" }
Terminar
