# SetVerticalLoads guarda AxleLoadSF y UniformLoadSF? Se prueba con literales y en un vehiculo nuevo,
# en uno importado y tras fijar otras propiedades. Tambien se prueba la via de las tablas.
. "$PSScriptRoot\comun.ps1"
Iniciar '05-factor-de-eje'
Paso 'A0 abrir la copia 02' { AbrirCopia 'etapa2-02-modelo'; $f = GuardarNuevo 'etapa2-05-factor'; Split-Path $f -Leaf }
if ($script:fallas) { Terminar; exit 1 }
function Factores($x) {
    $su = 0.0; $sa = 0.0; $c = 0; $t = [int[]]@(); $mi = [double[]]@(); $ma = [double[]]@(); $q = [double[]]@(); $tq = [int[]]@(); $bq = [double[]]@(); $p = [double[]]@(); $tp = [int[]]@(); $bp = [double[]]@()
    Rc ($bm.Vehicle.GetVerticalLoads($x, [ref]$su, [ref]$sa, [ref]$c, [ref]$t, [ref]$mi, [ref]$ma, [ref]$q, [ref]$tq, [ref]$bq, [ref]$p, [ref]$tp, [ref]$bp)) "GetVerticalLoads $x"
    return @($su, $sa, $p)
}
function Fijar($x, $su, $sa) {
    $t = [int[]](1, 3, 2); $a = [double[]](0, 1.2, 0); $b = [double[]](0, 1.2, 0); $q = [double[]](5, 5, 5); $tq = [int[]](2, 2, 2); $bq = [double[]](0, 0, 0); $p = [double[]](100, 100, 0); $tp = [int[]](1, 1, 1); $bp = [double[]](0, 0, 0)
    Rc ($bm.Vehicle.SetVerticalLoads($x, $su, $sa, 3, [ref]$t, [ref]$a, [ref]$b, [ref]$q, [ref]$tq, [ref]$bq, [ref]$p, [ref]$tp, [ref]$bp)) "SetVerticalLoads $x"
}
Paso 'H1 vehiculo nuevo, 1.10 y 1.33' { $x = 'PRUEBA-SF'; Rc ($bm.Vehicle.AddNew([ref]$x)) 'AddNew'; Fijar $x 1.10 1.33; $r = Factores $x; $script:h1 = $r; "escrito 1.10/1.33 leido $($r[0])/$($r[1]) P=$($r[2] -join ';')" }
Paso 'H2 segunda escritura, 1.10 y 2.00' { Fijar 'PRUEBA-SF' 1.10 2.0; $r = Factores 'PRUEBA-SF'; "escrito 1.10/2.00 leido $($r[0])/$($r[1])" }
Paso 'H3 vehiculo importado, 1.10 y 2.00' { $r0 = Factores 'HL-93M'; Fijar 'HL-93M' 1.10 2.0; $r = Factores 'HL-93M'; "antes $($r0[0])/$($r0[1]) escrito 1.10/2.00 leido $($r[0])/$($r[1]) P=$($r[2] -join ';')" }
Paso 'H4 copia de importado' { $y = 'COPIA-HL93K'; Rc ($bm.Vehicle.AddCopy([ref]$y, 'HL-93K')) 'AddCopy'; $r = Factores $y; "leido $($r[0])/$($r[1])" }
Paso 'H5 vehiculos que son de archivo' {
    $o = foreach ($x in 'PRUEBA-SF', 'HL-93M', 'HL-93K', 'COPIA-HL93K') { $f = $false; $a = ''; Rc ($bm.Vehicle.GetSource($x, [ref]$f, [ref]$a)) 'GetSource'; "${x}:$f" }; $o -join ' '
}
Paso 'H6 tablas de vehiculos' {
    $n = 0; $k = [string[]]@(); $nm = [string[]]@(); $it = [int[]]@(); Rc ($m.DatabaseTables.GetAllTables([ref]$n, [ref]$k, [ref]$nm, [ref]$it, [ref]([bool[]]@()))) 'GetAllTables'
    ($k | Where-Object { $_ -match 'Vehicle' }) -join ' | '
}
Paso 'H7 campos y datos de la tabla de cabecera' {
    $o = foreach ($tb in 'Vehicles 2 - General Vehicles 1 - General', 'Vehicles 3 - General Vehicles 2 - Loads') {
        $c = [string[]]@(); $v = 0; $fi = [string[]]@(); $n = 0; $d = [string[]]@()
        $rc = $m.DatabaseTables.GetTableForDisplayArray($tb, [ref]$c, 'All', [ref]$v, [ref]$fi, [ref]$n, [ref]$d)
        "`n    $tb rc=$rc filas=$n campos=$($fi -join ',')"; if ($n) { $w = $fi.Count; for ($i = 0; $i -lt $n; $i++) { "`n      $($d[($i*$w)..($i*$w+$w-1)] -join ',')" } }
    }
    $o -join ''
}
Terminar
