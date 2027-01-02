"""Pruebas sin CYPE: lector de ETABS, IFC de analisis y espectro. Edificio inventado."""
import math
import sys
from pathlib import Path

AQUI = Path(__file__).parent
sys.path.insert(0, str(AQUI.parent))

import ifcopenshell  # noqa: E402

import e2k  # noqa: E402
import ifc_analitico  # noqa: E402
import sismo_cdcrd as sismo  # noqa: E402

E2K = str(AQUI / "edificio_inventado.e2k")


def test_niveles_y_barras_del_edificio_inventado():
    m = e2k.leer(E2K)
    assert m.pisos == {"Base": 0.0, "P1": 3500.0, "P2": 6500.0}
    bs = {b.nombre + "@" + b.piso: b for b in m.barras()}
    assert len(bs) == 17
    c = bs["C1@P2"]                      # la columna baja un piso desde el nivel donde se asigna
    assert (c.xyz_i[2], c.xyz_j[2]) == (3500.0, 6500.0)
    d = bs["D1@P2"]                      # el punto 5 queda 1.5 m por debajo del nivel
    assert d.xyz_j == (3000.0, 0.0, 5000.0)


def test_ifc_de_analisis_tiene_nudos_barras_apoyos_y_perfiles(tmp_path):
    salida = tmp_path / "inventado.ifc"
    r = ifc_analitico.convertir(E2K, str(salida), {"COLUMN", "BEAM", "BRACE"}, None, None)
    assert r["barras"] == 17 and r["omitidas"] == {}
    f = ifcopenshell.open(str(salida))
    assert f.schema == "IFC2X3"
    assert len(f.by_type("IfcStructuralAnalysisModel")) == 1
    assert len(f.by_type("IfcStructuralCurveMember")) == 17
    assert len(f.by_type("IfcStructuralPointConnection")) == 13       # 4 x 3 niveles + el punto 5
    assert len(f.by_type("IfcBoundaryNodeCondition")) == 4
    assert len(f.by_type("IfcRelConnectsStructuralMember")) == 34
    empotrado = [c for c in f.by_type("IfcBoundaryNodeCondition") if c.RotationalStiffnessX == -1.0]
    assert len(empotrado) == 2
    rect = {p.ProfileName: (p.XDim, p.YDim) for p in f.by_type("IfcRectangleProfileDef")}
    assert rect["V 30x50"] == (0.3, 0.5)
    largo = lambda e: math.dist(e.EdgeStart.VertexGeometry.Coordinates, e.EdgeEnd.VertexGeometry.Coordinates)  # noqa: E731
    assert sorted({round(largo(e), 3) for e in f.by_type("IfcEdge")})[:2] == [3.0, 3.354]


def test_solo_acero_deja_fuera_el_hormigon(tmp_path):
    r = ifc_analitico.convertir(E2K, str(tmp_path / "a.ifc"), {"COLUMN", "BEAM", "BRACE"}, None, "acero")
    assert r["barras"] == 1 and r["omitidas"] == {"otro material": 16}


def test_espectro_de_tres_ramas_y_comparacion_con_la_funcion_del_archivo():
    p = sismo.parametros(ss=0.5, s1=0.25, fa=1.5, fv=1.5)          # SDS 0.5, SD1 0.25, Ts 0.5, T0 0.1
    assert math.isclose(p["SDS"], 0.5) and math.isclose(p["Ts"], 0.5) and math.isclose(p["T0"], 0.1)
    assert math.isclose(sismo.sa(0.0, p), 0.2)
    assert math.isclose(sismo.sa(0.3, p), 0.5)
    assert math.isclose(sismo.sa(2.0, p), 0.125)
    c = sismo.comparar_con_etabs(E2K, "ESPECTRO", p)
    assert c["coincide"] and c["puntos"] == 5
    assert sismo.comparar_con_etabs(E2K, "NO-ESTA", p) == {"funcion": "NO-ESTA", "encontrada": False}


def test_campo_cercano_no_reduce_y_no_tiene_rampa():
    p = sismo.parametros(ss=0.5, s1=0.25, fa=1.5, fv=1.5, campo_cercano=True)
    assert math.isclose(p["SDS"], 0.75) and math.isclose(sismo.sa(0.0, p), 0.75)


def test_interpolacion_de_factores_de_sitio_se_queda_en_los_extremos():
    assert sismo.interpola(0.64, [0.5, 0.6, 0.7], [1.3, 1.3, 1.2]) == 1.3 - 0.1 * 0.4
    assert sismo.interpola(0.1, [0.5, 0.6], [1.3, 1.2]) == 1.3
    assert sismo.interpola(9.0, [0.5, 0.6], [1.3, 1.2]) == 1.2
