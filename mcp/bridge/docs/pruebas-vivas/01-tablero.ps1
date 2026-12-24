# Niveles (a) a (d): eje, tablero, estribos, pila, diafragma y objeto de puente, sobre una COPIA.
# Puente inventado: 2 luces de 25 m, tablero de vigas T de 10 m. No es un diseno.
. "$PSScriptRoot\comun.ps1"
Iniciar '01-tablero'
$EJE = 'EJE-PRUEBA'; $TAB = 'TABLERO-T'; $PTE = 'PUENTE-PRUEBA'

Paso 'A0 copia' {
    $antes = $m.GetModelFilename($true)
    $h = (Get-FileHash "C:\Documentos\AIQ-CSiBridge\$script:Original").Hash
    $f = GuardarNuevo 'etapa2-00-base'; ExigirCopia
    Rc ($m.SetPresentUnits(6)) 'SetPresentUnits'
    Igual (Get-FileHash "C:\Documentos\AIQ-CSiBridge\$script:Original").Hash $h 'huella del original'
    "antes=$(Split-Path $antes -Leaf) ahora=$(Split-Path $f -Leaf) original intacto"
}
if ($script:fallas) { Terminar; exit 1 }

# La copia trae 21 barras del modelo de control; se quitan para que las reacciones sean solo del puente.
Paso 'A1 limpiar barras de control en la copia' {
    ExigirCopia
    $n = 0; $a = [string[]]@(); Rc ($m.FrameObj.GetNameList([ref]$n, [ref]$a)) 'FrameObj.GetNameList'
    foreach ($x in $a) { Rc ($m.FrameObj.Delete($x, 0)) "FrameObj.Delete $x" }
    $k = 0; $b = [string[]]@(); [void]$m.FrameObj.GetNameList([ref]$k, [ref]$b); Igual $k 0 'barras'
    "barras antes=$n ahora=$k"
}
Paso 'A2 eje: AddNew, SetGeneralData, horizontal, vertical' {
    $nm = $EJE; Rc ($bm.LayoutLine.AddNew([ref]$nm)) 'LayoutLine.AddNew'
    Rc ($bm.LayoutLine.SetGeneralData($nm, 'Global', 0, 0, 0)) 'SetGeneralData'
    $t = [int[]](1, 2); $e = [double[]](0, 50); $r = [double[]](0, 0); $b = [string[]]('N900000E', 'N900000E')
    Rc ($bm.LayoutLine.SetHorizontalLayoutData($nm, 2, [ref]$t, [ref]$e, [ref]$r, [ref]$b)) 'SetHorizontalLayoutData'
    $t = [int[]](1, 2); $g = [double[]](0, 0); $z = [double[]](0, 0)
    Rc ($bm.LayoutLine.SetVerticalLayoutData($nm, 2, [ref]$t, [ref]$e, [ref]$g, 'Global', [ref]$z)) 'SetVerticalLayoutData'
    $cs = ''; $x = 0.0; $y = 0.0; $zz = 0.0; $gx = 0.0; $gy = 0.0; $gz = 0.0; $e0 = 0.0; $br = ''; $pe = 0.0; $ef = 0.0
    Rc ($bm.LayoutLine.GetGeneralData($nm, [ref]$cs, [ref]$x, [ref]$y, [ref]$zz, [ref]$gx, [ref]$gy, [ref]$gz, [ref]$e0, [ref]$br, [ref]$pe, [ref]$ef)) 'GetGeneralData'
    Igual $ef 50.0 'estacion final'; Igual $e0 0.0 'estacion inicial'
    "nombre=$nm estaciones=$e0..$ef rumbo=$br pendiente=$pe"
}
Paso 'C1 tablero de vigas T: AddNew(7) y medidas' {
    $nm = $TAB; Rc ($bm.DeckSection.AddNew([ref]$nm, 7)) 'DeckSection.AddNew'
    $s = $bm.DeckSection.ConcreteTeeBeam
    Rc ($s.SetGeneralData($nm, 'C35', 'C35', 2, 10.0, 1.6, $true)) 'SetGeneralData'
    Rc ($s.SetSlabThicknessData($nm, 0.20)) 'SetSlabThicknessData'
    Rc ($s.SetFilletHorizontalDimensions($nm, 0, 0, 0, 0)) 'SetFilletHorizontalDimensions'
    Rc ($s.SetFilletVerticalDimensions($nm, 0, 0, 0, 0)) 'SetFilletVerticalDimensions'
    Rc ($s.SetExteriorGirderData($nm, 0.7, 0, 0.40, 0.40)) 'SetExteriorGirderData'
    Rc ($s.SetInteriorGirderData($nm, 0.7, 0, 0.40, 0.40)) 'SetInteriorGirderData'
    Rc ($s.SetLeftOverhangDimensions($nm, 1.25, 0.20)) 'SetLeftOverhangDimensions'
    Rc ($s.SetRightOverhangDimensions($nm, 1.25, 0.20)) 'SetRightOverhangDimensions'
    $e = ''; $rc = $bm.DeckSection.CheckParametricDeckSection($nm, [ref]$e); if ($rc -ne 0) { throw "Check devolvio ${rc}: $e" }
    $ml = ''; $mv = ''; $ni = 0; $an = 0.0; $al = 0.0; $kv = $false
    Rc ($s.GetGeneralData($nm, [ref]$ml, [ref]$mv, [ref]$ni, [ref]$an, [ref]$al, [ref]$kv)) 'GetGeneralData'
    $lo = 0.0; Rc ($s.GetSlabThicknessData($nm, [ref]$lo)) 'GetSlabThicknessData'
    Igual $an 10.0 'ancho'; Igual $al 1.6 'altura'; Igual $ni 2 'vigas interiores'; Igual $lo 0.2 'losa'
    "nombre=$nm material=$ml/$mv vigas=$($ni + 2) ancho=$an altura=$al losa=$lo revision='$e'"
}
Paso 'D1 apoyos fijo y movil' {
    foreach ($q in @(@('APOYO-FIJO', [int[]](2, 2, 2, 1, 1, 1)), @('APOYO-MOVIL', [int[]](2, 2, 1, 1, 1, 1)))) {
        $nm = $q[0]; $k = [double[]](0, 0, 0, 0, 0, 0); $t = $q[1]
        Rc ($bm.Bearing.AddNew([ref]$nm)) 'Bearing.AddNew'; Rc ($bm.Bearing.SetBearingUser($nm, [ref]$t, [ref]$k)) 'SetBearingUser'
        $t2 = [int[]]@(); $k2 = [double[]]@(); Rc ($bm.Bearing.GetBearingUser($nm, [ref]$t2, [ref]$k2)) 'GetBearingUser'
        Igual ($t2 -join ',') ($q[1] -join ',') "liberaciones $nm"; "$nm=$($t2 -join ',')"
    }
}
Paso 'D2 estribo' {
    $nm = 'ESTRIBO'; Rc ($bm.Abutment.AddNew([ref]$nm)) 'Abutment.AddNew'
    Rc ($bm.Abutment.SetAbutment($nm, 1, 0, 'Fixed', 1, '', 0)) 'SetAbutment'
    $c = 0; $d = 0.0; $f = ''; $t = 0; $v = ''; $l = 0.0
    Rc ($bm.Abutment.GetAbutment($nm, [ref]$c, [ref]$d, [ref]$f, [ref]$t, [ref]$v, [ref]$l)) 'GetAbutment'
    Igual $f 'Fixed' 'cimentacion'; Igual $t 1 'tipo'; "nombre=$nm conexion=$c distancia=$d cimentacion=$f tipo=$t"
}
Paso 'D3 pila de una columna' {
    $nm = 'PILA'; Rc ($bm.Bent.AddNew([ref]$nm)) 'Bent.AddNew'
    Rc ($bm.Bent.SetGeneralData($nm, 'CAB100x120', 10.0, 1, 1, 'Fixed', 0)) 'SetGeneralData'
    $s = [string[]]('PILA120'); $d = [double[]](5.0); $h = [double[]](6.0); $a = [double[]](0.0); $f = [string[]]('Fixed')
    Rc ($bm.Bent.SetColumnData($nm, [ref]$s, [ref]$d, [ref]$h, [ref]$a, [ref]$f)) 'SetColumnData'
    Rc ($bm.Bent.SetSuperConnectionSingleLine($nm, 1)) 'SetSuperConnectionSingleLine'
    $cs = ''; $lc = 0.0; $ts = 0; $nc = 0; $fu = ''; $tb = 0
    Rc ($bm.Bent.GetGeneralData($nm, [ref]$cs, [ref]$lc, [ref]$ts, [ref]$nc, [ref]$fu, [ref]$tb)) 'GetGeneralData'
    $s2 = [string[]]@(); $d2 = [double[]]@(); $h2 = [double[]]@(); $a2 = [double[]]@(); $f2 = [string[]]@()
    Rc ($bm.Bent.GetColumnData($nm, [ref]$s2, [ref]$d2, [ref]$h2, [ref]$a2, [ref]$f2)) 'GetColumnData'
    Igual $cs 'CAB100x120' 'cabezal'; Igual $h2[0] 6.0 'altura'; "nombre=$nm cabezal=$cs L=$lc columnas=$nc seccion=$($s2[0]) H=$($h2[0]) base=$($f2[0])"
}
Paso 'D4 diafragma macizo' {
    $nm = 'DIAFRAGMA'; Rc ($bm.Diaphragm.AddNew([ref]$nm, 1)) 'Diaphragm.AddNew'
    Rc ($bm.Diaphragm.SetSolid($nm, 0.30, 1.0, $true, 'C35', $true)) 'SetSolid'
    $e = 0.0; $p = 0.0; $u = $false; $mt = ''; $ul = $false
    Rc ($bm.Diaphragm.GetSolid($nm, [ref]$e, [ref]$p, [ref]$u, [ref]$mt, [ref]$ul)) 'GetSolid'
    Igual $e 0.3 'espesor'; "nombre=$nm espesor=$e altura de viga=$u"
}
Paso 'B1 objeto de puente: AddNewGeneral' {
    $nm = $PTE; Rc ($bm.BridgeObject.AddNewGeneral([ref]$nm, $EJE, $TAB, 'ESTRIBO', 'APOYO-FIJO', 'ESTRIBO', 'APOYO-MOVIL')) 'AddNewGeneral'
    $l = ''; Rc ($bm.BridgeObject.GetLayoutLine($nm, [ref]$l)) 'GetLayoutLine'; Igual $l $EJE 'eje'
    "nombre=$nm eje=$l total=$($bm.BridgeObject.Count())"
}
Paso 'B2 luces: SetSpanLayoutByLength' {
    $e0 = 0.0; $n = [string[]]('LUZ-1', 'LUZ-2'); $lg = [double[]](25, 25)
    Rc ($bm.BridgeObject.SetSpanLayoutByLength($PTE, [ref]$e0, [ref]$n, [ref]$lg)) 'SetSpanLayoutByLength'
    $i = 0.0; $n2 = [string[]]@(); $f = [double[]]@(); $l2 = [double[]]@()
    Rc ($bm.BridgeObject.GetSpanLayout($PTE, [ref]$i, [ref]$n2, [ref]$f, [ref]$l2)) 'GetSpanLayout'
    Igual ($n2 -join ',') 'LUZ-1,LUZ-2' 'nombres'; Igual ($f -join ',') '25,50' 'estaciones finales'
    "luces=$($n2 -join ',') longitudes=$($l2 -join ',') fin=$($f -join ',')"
}
Paso 'C2 tablero por luz: SetDeckSectionAssigns' {
    $n = [string[]]('LUZ-1', 'LUZ-2'); $t = [string[]]($TAB, $TAB)
    Rc ($bm.BridgeObject.SetDeckSectionAssigns($PTE, [ref]$n, [ref]$t)) 'SetDeckSectionAssigns'
    $n2 = [string[]]@(); $t2 = [string[]]@(); $v = [bool[]]@()
    Rc ($bm.BridgeObject.GetDeckSectionAssigns($PTE, [ref]$n2, [ref]$t2, [ref]$v)) 'GetDeckSectionAssigns'
    Igual ($t2 -join ',') "$TAB,$TAB" 'tableros'; "luces=$($n2 -join ',') tableros=$($t2 -join ',') varia=$($v -join ',')"
}
Paso 'D5 asignar pila y su apoyo' {
    Rc ($bm.BridgeObject.BentAssign.SetBentAssignment($PTE, 'LUZ-1', 'PILA', 'Default')) 'SetBentAssignment'
    $p = ''; $d = ''; Rc ($bm.BridgeObject.BentAssign.GetBentAssignment($PTE, 'LUZ-1', [ref]$p, [ref]$d)) 'GetBentAssignment'; Igual $p 'PILA' 'pila'
    $ta = 0; $pr = ''; $re = ''; $el = 0.0; $ro = 0.0; $na = 0; $sp = 0.0; $of = 0.0
    $g = { Rc ($bm.BridgeObject.BentAssign.GetBearingAssignment($PTE, 'LUZ-1', 1, [ref]$ta, [ref]$pr, [ref]$re, [ref]$el, [ref]$ro, [ref]$na, [ref]$sp, [ref]$of)) 'GetBearingAssignment' }
    . $g; $antes = "$pr z=$el tipo=$ta"
    Rc ($bm.BridgeObject.BentAssign.SetBearingAssignment($PTE, 'LUZ-1', 1, 1, 'APOYO-MOVIL', 'None', -1.6, 0, 1, 0, 0)) 'SetBearingAssignment'
    . $g; Igual $pr 'APOYO-MOVIL' 'apoyo'; Igual $el -1.6 'cota del apoyo'
    "pila=$p direccion=$d apoyo antes=[$antes] ahora=[$pr z=$el tipo=$ta]"
}
Paso 'D6 diafragma intermedio por luz' {
    foreach ($z in 'LUZ-1', 'LUZ-2') { $e = ''; $rc = $bm.BridgeObject.DiaphragmAssign.AddNew($PTE, $z, 12.5, 'DIAFRAGMA', 0, 0, 'Default', 0, [ref]$e); if ($rc) { throw "AddNew $z devolvio ${rc}: $e" } }
    $n = 0; $s = [string[]]@(); $d = [double[]]@(); Rc ($bm.BridgeObject.DiaphragmAssign.Count($PTE, [ref]$n, [ref]$s, [ref]$d)) 'Count'
    Igual $n 2 'diafragmas'; "total=$n en $($s -join ',') a $($d -join ',')"
}
Paso 'G1 guardar' { $f = GuardarNuevo 'etapa2-01-tablero'; "archivo=$(Split-Path $f -Leaf) bytes=$((Get-Item $f).Length)" }
Terminar
