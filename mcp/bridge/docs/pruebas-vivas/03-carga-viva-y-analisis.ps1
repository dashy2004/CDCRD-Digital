# Niveles (e) y (f): vehiculos de mcp/bridge/src/cargas.py, casos de carga movil, analisis y reacciones.
# Abre la copia que deja 02-modelo-y-vehiculos.ps1.
# SetVerticalLoads ignora sus factores de escala (ver 05-factor-de-eje): IM va multiplicado en las cargas de eje.
# Los perfiles se LEEN de cargas.py. Ancho de rueda y de carga de carril no estan alli: se usa eje puntual
# (tipo 1) y todo el ancho del carril (tipo 2). Vigencia y factor 1.6 de MOPC-U2: pendientes de la DGRS.
. "$PSScriptRoot\comun.ps1"
Iniciar '03-carga-viva-y-analisis'
$PTE = 'PUENTE-PRUEBA'; $L_TOTAL = 50.0; $GAMMA = 24.0
$src = (Resolve-Path "$PSScriptRoot\..\..\src").Path
$perf = & python -c "import sys,json; sys.path.insert(0, sys.argv[1]); from cargas import PERFILES; print(json.dumps(PERFILES))" $src | ConvertFrom-Json
Paso 'A0 abrir la copia 02' { AbrirCopia 'etapa2-02-modelo'; Split-Path $m.GetModelFilename($true) -Leaf }
if ($script:fallas) { Terminar; exit 1 }

Paso 'D8 cotas de la pila' {
    $c = 0.0; $h = 0.0; Rc ($bm.BridgeObject.BentAssign.GetBentLocation($PTE, 'LUZ-1', [ref]$c, [ref]$h)) 'GetBentLocation'; "z=$c desfase=$h"
}
function Vehiculo($nombre, $carril, $im, $tipo, $dmin, $dmax, $p) {
    $nm = $nombre; Rc ($bm.Vehicle.AddNew([ref]$nm)) "Vehicle.AddNew $nombre"
    $k = $tipo.Count; $t = [int[]]$tipo; $a = [double[]]$dmin; $b = [double[]]$dmax; $pe = [double[]]($p | ForEach-Object { [double]$_ * (1 + [double]$im) })
    $q = [double[]](@($carril) * $k); $tq = [int[]](@(2) * $k); $bq = [double[]](@(0) * $k); $tp = [int[]](@(1) * $k); $bp = [double[]](@(0) * $k)
    Rc ($bm.Vehicle.SetVerticalLoads($nm, 1.0, 1.0, $k, [ref]$t, [ref]$a, [ref]$b, [ref]$q, [ref]$tq, [ref]$bq, [ref]$pe, [ref]$tp, [ref]$bp)) "SetVerticalLoads $nombre"
    $su = 0.0; $sa = 0.0; $c = 0; $t2 = [int[]]@(); $mi = [double[]]@(); $ma = [double[]]@(); $q2 = [double[]]@(); $tq2 = [int[]]@(); $bq2 = [double[]]@(); $p2 = [double[]]@(); $tp2 = [int[]]@(); $bp2 = [double[]]@()
    Rc ($bm.Vehicle.GetVerticalLoads($nm, [ref]$su, [ref]$sa, [ref]$c, [ref]$t2, [ref]$mi, [ref]$ma, [ref]$q2, [ref]$tq2, [ref]$bq2, [ref]$p2, [ref]$tp2, [ref]$bp2)) "GetVerticalLoads $nombre"
    IgualLista $p2 $pe "ejes $nombre"; IgualLista $mi $dmin "separacion minima $nombre"; IgualLista $ma $dmax "separacion maxima $nombre"; IgualLista $q2 $q "carril $nombre"; Igual $sa 1.0 'factor de eje'
    $no = "Ejes ya multiplicados por 1+IM=$(1 + [double]$im)"; Rc ($bm.Vehicle.SetNotes($nm, [ref]$no)) 'SetNotes'
    "$nm SFe=$sa tipo=$($t2 -join ';') P=$($p2 -join ';') dmin=$($mi -join ';') dmax=$($ma -join ';') q=$($q2[0])"
}
foreach ($per in 'AASHTO', 'MOPC-U2') {
    $d = $perf.$per; $c = $d.camion_kN; $s = $d.camion_sep_m
    Paso "E4 $per camion" { Vehiculo "$per-CAMION" $d.carril_kN_m $d.IM @(1, 3, 4, 2) @(0, $s[0], $s[1][0], 0) @(0, 0, $s[1][1], 0) @($c[0], $c[1], $c[2], 0) }
    Paso "E5 $per tandem" { Vehiculo "$per-TANDEM" $d.carril_kN_m $d.IM @(1, 3, 2) @(0, $d.tandem_sep_m, 0) @(0, 0, 0) @($d.tandem_kN[0], $d.tandem_kN[1], 0) }
    Paso "E6 $per clase y caso movil" {
        $cl = "CLASE-$per"; $v = [string[]]("$per-CAMION", "$per-TANDEM"); $f = [double[]](1, 1)
        Rc ($bm.VehicleClass.AddNew([ref]$cl, [ref]$v, [ref]$f)) 'VehicleClass.AddNew'
        $mv = $m.LoadCases.Moving; $ca = "MOVIL-$per"; Rc ($mv.SetCase($ca)) 'Moving.SetCase'
        $k = [string[]]($cl); $sf = [double[]](1); $mi = [double[]](0); $ma = [double[]](0)
        Rc ($mv.SetLoads($ca, 1, [ref]$k, [ref]$sf, [ref]$mi, [ref]$ma)) 'Moving.SetLoads'
        $ll = [string[]]('CARRIL-1', 'CARRIL-2'); Rc ($mv.SetLanesLoaded($ca, 1, 2, [ref]$ll)) 'Moving.SetLanesLoaded'
        $pm = [double[]]($d.presencia_multiple.'1', $d.presencia_multiple.'2'); Rc ($mv.SetMultiLaneSF($ca, 2, [ref]$pm)) 'Moving.SetMultiLaneSF'
        $x = 0; $l2 = [string[]]@(); Rc ($mv.GetLanesLoaded($ca, 1, [ref]$x, [ref]$l2)) 'GetLanesLoaded'
        $y = 0; $p2 = [double[]]@(); Rc ($mv.GetMultiLaneSF($ca, [ref]$y, [ref]$p2)) 'GetMultiLaneSF'
        Igual ($l2 -join ',') 'CARRIL-1,CARRIL-2' 'carriles'; "$ca clase=$cl carriles=$($l2 -join ',') presencia=$($p2 -join ',')"
    }
}
Paso 'G3 guardar antes de analizar' { $f = GuardarNuevo 'etapa2-03-analisis'; "archivo=$(Split-Path $f -Leaf)" }
$casos = 'DEAD', 'MOVIL-AASHTO', 'MOVIL-MOPC-U2'
Paso 'F2 analisis' {
    ExigirCopia
    Rc ($m.Analyze.SetRunCaseFlag('', $false, $true)) 'SetRunCaseFlag todos'
    foreach ($c in $casos) { Rc ($m.Analyze.SetRunCaseFlag($c, $true, $false)) "SetRunCaseFlag $c" }
    $r = [Diagnostics.Stopwatch]::StartNew(); Rc ($m.Analyze.RunAnalysis()) 'RunAnalysis'
    $n = 0; $cn = [string[]]@(); $st = [int[]]@(); Rc ($m.Analyze.GetCaseStatus([ref]$n, [ref]$cn, [ref]$st)) 'GetCaseStatus'
    $e = for ($i = 0; $i -lt $n; $i++) { "$($cn[$i])=$($st[$i])" }
    foreach ($c in $casos) { Igual $st[[array]::IndexOf($cn, $c)] 4 "estado $c" }
    "$([math]::Round($r.Elapsed.TotalSeconds, 1)) s estados (4 = terminado): $($e -join ' ')"
}
function Base($caso) {
    Rc ($m.Results.Setup.DeselectAllCasesAndCombosForOutput()) 'Deselect'; Rc ($m.Results.Setup.SetCaseSelectedForOutput($caso, $true)) 'Select'
    $n = 0; $lc = [string[]]@(); $tp = [string[]]@(); $sn = [double[]]@(); $fx = [double[]]@(); $fy = [double[]]@(); $fz = [double[]]@(); $mx = [double[]]@(); $my = [double[]]@(); $mz = [double[]]@(); $gx = 0.0; $gy = 0.0; $gz = 0.0
    Rc ($m.Results.BaseReact([ref]$n, [ref]$lc, [ref]$tp, [ref]$sn, [ref]$fx, [ref]$fy, [ref]$fz, [ref]$mx, [ref]$my, [ref]$mz, [ref]$gx, [ref]$gy, [ref]$gz)) "BaseReact $caso"
    if ($n -eq 0) { throw "BaseReact $caso sin filas" }
    0..($n - 1) | ForEach-Object { [pscustomobject]@{ tipo = $tp[$_]; FX = $fx[$_]; FY = $fy[$_]; FZ = $fz[$_] } }
}
Paso 'F3 reaccion por peso propio contra calculo a mano' {
    $b = @(Base 'DEAD')[0]
    $tablero = (10 * 0.2 + 4 * 1.4 * 0.4) * $L_TOTAL * $GAMMA; $diaf = 2 * 0.3 * 1.4 * (3 * 2.1) * $GAMMA
    $cabezal = 1.0 * 1.2 * 10 * $GAMMA; $col = [math]::PI / 4 * 1.2 * 1.2 * 6 * $GAMMA; $mano = $tablero + $diaf + $cabezal + $col
    "FZ=$([math]::Round($b.FZ, 1)) kN; a mano=$([math]::Round($mano, 1)) (tablero $tablero, diafragmas $([math]::Round($diaf, 1)), cabezal $cabezal, columna $([math]::Round($col, 1))); diferencia=$([math]::Round(100 * ($b.FZ / $mano - 1), 2)) % FX=$([math]::Round($b.FX, 4)) FY=$([math]::Round($b.FY, 4))"
}
$env:PYTHONIOENCODING = 'utf-8'
$inf = & python "$PSScriptRoot\comprobacion_influencia.py" 10 25
foreach ($per in 'AASHTO', 'MOPC-U2') {
    Paso "F4 $per BaseReact no da reacciones en casos moviles (devuelve 0 sin error)" {
        $f = Base "MOVIL-$per"; $mx = ($f.FZ | Measure-Object -Maximum).Maximum; Igual $mx 0.0 'FZ max'; "filas=$(@($f).Count) FZ max=$mx"
    }
    Paso "F4b $per momentos contra lineas de influencia" {
        $o = foreach ($q in @(@(10, 7, 'Mmax'), @(25, 19, 'Mmin'))) {
            $n = 0; $lc = [string[]]@(); $tp = [string[]]@(); $sn = [double[]]@(); $a = [double[]]@(); $b = [double[]]@(); $c = [double[]]@(); $r = [double[]]@(); $s = [double[]]@(); $z = [double[]]@()
            $l = 0; $es = 0.0; $x = 0.0; $y = 0.0; $k = 0.0; $g = 0.0; $e = 0.0
            Rc ($m.BridgeAdvancedSuper.GetSuperCutLocation($PTE, $q[1], [ref]$l, [ref]$es, [ref]$x, [ref]$y, [ref]$k, [ref]$g, [ref]$e)) 'GetSuperCutLocation'; Igual $es ([double]$q[0]) 'estacion del corte'
            Rc ($m.Results.BridgeSuperCutForces($PTE, $q[1], $true, $true, $true, $true, $true, $true, 1, [ref]$n, [ref]$lc, [ref]$tp, [ref]$sn, [ref]$a, [ref]$b, [ref]$c, [ref]$r, [ref]$s, [ref]$z)) 'BridgeSuperCutForces'
            $w = $z | Measure-Object -Maximum -Minimum; $leido = if ($q[2] -eq 'Mmax') { $w.Maximum } else { $w.Minimum }
            $fila = $inf | Where-Object { $_ -match "^$per\s" -and $_ -match "x=\s*$($q[0])\.00" }; if ($fila -notmatch "$($q[2])=\s*(-?[\d.]+)") { throw "sin fila de influencia: $fila" }
            $mano = [double]$Matches[1]; $dif = 100 * ($leido / $mano - 1); if ([math]::Abs($dif) -gt 6) { throw "x=$($q[0]) $($q[2]) CSiBridge=$leido influencia=$mano dif=$dif %" }
            "x=$($q[0]) $($q[2])=$([math]::Round($leido, 1)) influencia=$mano dif=$([math]::Round($dif, 1)) %"
        }
        $o -join ' | '
    }
}
Paso 'F5 fuerzas en un corte del tablero (BridgeSuperCutForces)' {
    Rc ($m.Results.Setup.DeselectAllCasesAndCombosForOutput()) 'Deselect'; Rc ($m.Results.Setup.SetCaseSelectedForOutput('DEAD', $true)) 'Select'
    $o = foreach ($i in 0..39) {
        $n = 0; $lc = [string[]]@(); $tp = [string[]]@(); $sn = [double[]]@(); $a = [double[]]@(); $b = [double[]]@(); $c = [double[]]@(); $x = [double[]]@(); $y = [double[]]@(); $z = [double[]]@()
        $rc = $m.Results.BridgeSuperCutForces($PTE, $i, $true, $true, $true, $true, $true, $true, 1, [ref]$n, [ref]$lc, [ref]$tp, [ref]$sn, [ref]$a, [ref]$b, [ref]$c, [ref]$x, [ref]$y, [ref]$z)
        if ($rc -ne 0 -or $n -eq 0) { break }
        "${i}:V=$([math]::Round($b[0], 0)),M=$([math]::Round($z[0], 0))"
    }
    if (-not $o) { throw "sin cortes: rc=$rc n=$n" }; "cortes=$(@($o).Count) $($o -join ' ')"
}
Terminar
