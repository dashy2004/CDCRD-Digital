# Diagnostico: un caso movil por vehiculo, para ver cual entra en la envolvente. Testigos: HL-93K y HL-93M
# Corrido contra la PRIMERA version de 03, que confiaba en AxleLoadSF (copia etapa2-03-analisis-2).
# de la biblioteca de CSI (importados en 02). Se compara con comprobacion_influencia.py.
. "$PSScriptRoot\comun.ps1"
Iniciar '04-camion-aislado'
$PTE = 'PUENTE-PRUEBA'
Paso 'A0 abrir la copia 03' { AbrirCopia 'etapa2-03-analisis-2'; Rc ($m.SetModelIsLocked($false)) 'SetModelIsLocked'; $f = GuardarNuevo 'etapa2-04-aislado'; Split-Path $f -Leaf }
if ($script:fallas) { Terminar; exit 1 }
function Leer($x) {
    $su = 0.0; $sa = 0.0; $c = 0; $t = [int[]]@(); $mi = [double[]]@(); $ma = [double[]]@(); $q = [double[]]@(); $tq = [int[]]@(); $bq = [double[]]@(); $p = [double[]]@(); $tp = [int[]]@(); $bp = [double[]]@()
    Rc ($bm.Vehicle.GetVerticalLoads($x, [ref]$su, [ref]$sa, [ref]$c, [ref]$t, [ref]$mi, [ref]$ma, [ref]$q, [ref]$tq, [ref]$bq, [ref]$p, [ref]$tp, [ref]$bp)) "GetVerticalLoads $x"
    $a = $false; $b = $false; $d = $false; Rc ($bm.Vehicle.GetUsage($x, [ref]$a, [ref]$b, [ref]$d)) 'GetUsage'
    $s1 = $false; $s2 = 0.0; $s3 = $false; Rc ($bm.Vehicle.GetLocationInLane($x, [ref]$s1, [ref]$s2, [ref]$s3)) 'GetLocationInLane'
    $e1 = 0.0; $e2 = 0.0; Rc ($bm.Vehicle.GetMinimumDistanceAllowedFromAxleLoad($x, [ref]$e1, [ref]$e2)) 'GetMinimumDistance'
    "SFu=$su SFe=$sa tipo=$($t -join ';') dmin=$($mi -join ';') dmax=$($ma -join ';') q=$($q -join ';') P=$($p -join ';') uso=$a,$b,$d enCarril=$s3 bordes=$([math]::Round($e1,3)),$([math]::Round($e2,3))"
}
$veh = 'AASHTO-CAMION', 'AASHTO-TANDEM', 'MOPC-U2-CAMION', 'MOPC-U2-TANDEM', 'HL-93K', 'HL-93M'
foreach ($v in $veh) { Paso "V $v leido" { Leer $v } }
foreach ($v in $veh) {
    Paso "C $v caso propio" {
        $cl = "SOLO-$v"; $vl = [string[]]($v); $f = [double[]](1); Rc ($bm.VehicleClass.AddNew([ref]$cl, [ref]$vl, [ref]$f)) 'VehicleClass.AddNew'
        $mv = $m.LoadCases.Moving; $k = [string[]]($cl); $s = [double[]](1); $a = [double[]](0); $b = [double[]](0); $ll = [string[]]('CARRIL-1', 'CARRIL-2'); $pm = [double[]](1.2, 1.0)
        Rc ($mv.SetCase($cl)) 'SetCase'; Rc ($mv.SetLoads($cl, 1, [ref]$k, [ref]$s, [ref]$a, [ref]$b)) 'SetLoads'
        Rc ($mv.SetLanesLoaded($cl, 1, 2, [ref]$ll)) 'SetLanesLoaded'; Rc ($mv.SetMultiLaneSF($cl, 2, [ref]$pm)) 'SetMultiLaneSF'; $cl
    }
}
Paso 'F2 analisis' {
    ExigirCopia; Rc ($m.Analyze.SetRunCaseFlag('', $false, $true)) 'SetRunCaseFlag'
    foreach ($v in $veh) { Rc ($m.Analyze.SetRunCaseFlag("SOLO-$v", $true, $false)) "SetRunCaseFlag $v" }
    Rc ($m.Analyze.RunAnalysis()) 'RunAnalysis'; "bloqueado=$($m.GetModelIsLocked())"
}
Paso 'F6 ubicacion de los cortes' {
    $n = 0; Rc ($m.BridgeAdvancedSuper.CountSuperCut($PTE, [ref]$n)) 'CountSuperCut'
    $script:est = foreach ($i in 0..($n - 1)) { $l = 0; $s = 0.0; $x = 0.0; $y = 0.0; $k = 0.0; $g = 0.0; $e = 0.0; Rc ($m.BridgeAdvancedSuper.GetSuperCutLocation($PTE, $i, [ref]$l, [ref]$s, [ref]$x, [ref]$y, [ref]$k, [ref]$g, [ref]$e)) 'GetSuperCutLocation'; $s }
    "total=$n estaciones=$($script:est -join ' ')"
}
foreach ($v in @($veh)) {
    Paso "F7 $v momentos en x=10 y en la pila" {
        Rc ($m.Results.Setup.DeselectAllCasesAndCombosForOutput()) 'Deselect'; Rc ($m.Results.Setup.SetCaseSelectedForOutput("SOLO-$v", $true)) 'Select'
        $o = foreach ($x in 10, 25) {
            $i = [array]::IndexOf([double[]]$script:est, [double]$x)
            $n = 0; $lc = [string[]]@(); $tp = [string[]]@(); $sn = [double[]]@(); $a = [double[]]@(); $b = [double[]]@(); $c = [double[]]@(); $r = [double[]]@(); $s = [double[]]@(); $z = [double[]]@()
            Rc ($m.Results.BridgeSuperCutForces($PTE, $i, $true, $true, $true, $true, $true, $true, 1, [ref]$n, [ref]$lc, [ref]$tp, [ref]$sn, [ref]$a, [ref]$b, [ref]$c, [ref]$r, [ref]$s, [ref]$z)) 'BridgeSuperCutForces'
            $q = $z | Measure-Object -Maximum -Minimum; "x=$x Mmax=$([math]::Round($q.Maximum,1)) Mmin=$([math]::Round($q.Minimum,1))"
        }
        $o -join ' | '
    }
}
Terminar
