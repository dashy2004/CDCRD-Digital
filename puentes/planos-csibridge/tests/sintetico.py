"""Puente inventado, en el mismo formato que entrega lectura.leer_modelo. No es ningun proyecto."""
from __future__ import annotations

import copy

LUZ, SEP, VOL, LOSA, CANTO = 20.0, 2.0, 1.0, 0.20, 1.00
VIGAS = 4
PASO = 2.0                                  # entre puntos del cable
ANCHO = 2 * VOL + SEP * (VIGAS - 1)
ALA, ALMA = 0.60, 0.20                      # T simple: ala de 0.15 arriba
E_LOSA, E_VIGA = 2.0e7, 3.0e7
FONDO = -(LOSA + CANTO)


def _poligono(n, puntos, material, ref=False):
    filas = [{"SectionName": "BRD1", "Polygon": str(n), "Point": str(i), "X": str(x), "Y": str(y), "Opening": None,
              "Material": None, "RefPtX": None, "RefPtY": None} for i, (x, y) in enumerate(puntos, 1)]
    filas[0].update(Opening="No", Material=material)
    if ref:
        filas[0].update(RefPtX=str(ANCHO / 2), RefPtY=str(LOSA + CANTO))
    return filas


def _t(x):
    a, w = ALA / 2, ALMA / 2
    # el primer vertice se repite, como hace CSiBridge
    return [(x + a, CANTO), (x + a, CANTO), (x + a, CANTO - 0.15), (x + w, CANTO - 0.15), (x + w, 0), (x - w, 0),
            (x - w, CANTO - 0.15), (x - a, CANTO - 0.15), (x - a, CANTO)]


def _z(x, ini, cen):
    return round(FONDO + cen + (ini - cen) * ((x - LUZ / 2) / (LUZ / 2)) ** 2, 6)


def _inercias():
    """(area, inercia, centro de gravedad) de la viga y del tablero homogeneizado, por rectangulos."""
    def junta(partes):
        a = sum(n * b * h for n, b, h, _ in partes)
        cg = sum(n * b * h * z for n, b, h, z in partes) / a
        return a, sum(n * (b * h ** 3 / 12 + b * h * (z - cg) ** 2) for n, b, h, z in partes), cg
    ala, alma = (ALA, 0.15, CANTO - 0.075), (ALMA, CANTO - 0.15, (CANTO - 0.15) / 2)
    n = E_VIGA / E_LOSA
    return junta([(1, *ala), (1, *alma)]), junta([(1, ANCHO, LOSA, CANTO + LOSA / 2)] + [(n * VIGAS, *ala), (n * VIGAS, *alma)])


def datos(rumbo=(1.0, 0.0), origen=(0.0, 0.0), cota=0.0) -> dict:
    cx, cy = rumbo
    glob = lambda x, y: (origen[0] + x * cx - y * cy, origen[1] + x * cy + y * cx)
    ejes = [ANCHO / 2 - VOL - i * SEP for i in range(VIGAS)]
    cables = [("A", 0.30, 0.10), ("B", 0.70, 0.20)]
    nudos, barras, enlaces = {}, [], []

    def nudo(x, y, z):
        gx, gy = glob(x, y)
        nudos[str(len(nudos) + 1)] = (gx, gy, z + cota)
        return str(len(nudos))
    for y in (ANCHO / 2, -ANCHO / 2):
        nudo(0, y, -LOSA / 2)
    pre, vert, seg = [], [], []
    for i, y in enumerate(ejes, 1):
        barras.append((nudo(0, y, -LOSA), nudo(LUZ, y, -LOSA)))
        for x in (0, LUZ):
            arriba, abajo, tierra = nudo(x, y, FONDO), nudo(x, y, FONDO - 0.1), nudo(x, y, FONDO - 0.1)
            enlaces += [(arriba, abajo), (abajo, tierra)]
        for c, ini, cen in cables:
            nombre = f"{c}{i}"
            nudo(0, y, FONDO + ini)
            pre.append({"Tendon": nombre, "TendonObj": nombre, "RefLine": f"Girder {i}", "TendonArea": "0.001",
                        "LoadType": "Stress", "Stress": "1300000", "Curvature": "0.2", "Wobble": "0.003"})
            vert += [{"Tendon": nombre, "SegType": tipo, "TendonDist": str(d), "VertOff": str(v - CANTO), "Slope": pend}
                     for tipo, d, v, pend in (
                         ("Start of Tendon", 0, ini, None), ("Parabola End Point and Final Slope", LUZ / 2, cen, "0"),
                         ("Parabola End Point and Initial Slope", LUZ, ini, "0"), ("Linear to End of Tendon", LUZ, ini, None))]
            for k in range(11):
                gx, gy = glob(k * PASO, y)
                seg.append({"Tendon": nombre, "XGlobal": str(gx), "YGlobal": str(gy), "ZGlobal": str(_z(k * PASO, ini, cen) + cota)})
    (a_v, i_v, cg_v), (a_t, i_t, _) = _inercias()
    fin = glob(LUZ, 0)
    peso = 24.0
    ap = lambda lado, nombre, prop: {"Location": lado, "SupportName": nombre, "BearingDir": "Default", "BearProp": prop,
                                     "BearAngle": "0", "BearElev": str(FONDO + cota), "SubElev": str(FONDO - 0.1 + cota)}
    libre = lambda n, u3: {"Bearing": n, "U1Type": "Fixed", "U2Type": "Fixed", "U3Type": u3}
    poligonos = _poligono(1, [(0, CANTO + LOSA), (ANCHO, CANTO + LOSA), (ANCHO, CANTO), (0, CANTO)], "H-LOSA", ref=True)
    for i, y in enumerate(ejes, 2):
        poligonos += _poligono(i, _t(ANCHO / 2 - y), "H-VIGA")
    t = {
        "Bridge Layout Line 2 - Horizontal Layout Data": [
            {"SegType": "Initial Station and Bearing", "Station": "100", "GlobalX": str(origen[0]), "GlobalY": str(origen[1])},
            {"SegType": "Straight at Previous Bearing to End", "Station": str(100 + LUZ), "GlobalX": str(fin[0]), "GlobalY": str(fin[1])}],
        "Bridge Layout Line 3 - Vertical Layout Data": [{"Grade": "0", "GlobalZ": str(cota)}, {"Grade": "0", "GlobalZ": str(cota)}],
        "Bridge Object Definitions 01 - General": [{"BridgeObj": "EJEMPLO", "NumSpans": "1", "NumBents": "0", "NumHinges": "0"}],
        "Bridge Object Definitions 02 - Reference Line": [{"Station": "100", "Length": "0"}, {"Station": str(100 + LUZ), "Length": str(LUZ)}],
        "Bridge Object Definitions 03 - Spans 1 - General": [{"Variation": "No"}],
        "Bridge Object Definitions 06 - Abutments": [ap("Start", "E1", "FIJO"), ap("End", "E2", "MOVIL")],
        "Bridge Object Definitions 09 - Super Elevation 1 - General": [{"IsConstant": "Yes", "SuperElev": "0"}],
        "Bridge Object Definitions 11 - Prestress 1 - General": pre,
        "Bridge Object Definitions 12 - Prestress 2 - Vertical Layout": vert,
        "Bridge Section Cuts 01 - General": [{"Section": "BRD1"}],
        "Bridge Bearing Definitions": [libre("FIJO", "Fixed"), libre("MOVIL", "Free")],
        "Frame Section Properties 01 - General": [
            {"SectionName": "BRD1", "Material": "H-LOSA", "Area": str(a_t), "I33": str(i_t)},
            {"SectionName": "T-100", "Material": "H-VIGA", "Area": str(a_v), "I33": str(i_v), "S33Bot": str(i_v / cg_v), "S33Top": str(i_v / (CANTO - cg_v)),
             "TotalWt": str(a_v * LUZ * VIGAS * peso)}],
        "Frame Section Properties 06 - Polygon Data": poligonos,
        "Frame Section Properties 08 - PCC I Girder": [
            {"SectionName": "T-100", "B1": str(ALA), "B2": str(ALMA), "D1": str(CANTO), "D2": "0.15", "T1": str(ALMA), "T2": str(ALMA)}],
        "Bridge Section Definitions 09 - PCC I Girders 1 - General": [
            {"Section": "TAB", "Material": "H-LOSA", "NumIntGird": str(VIGAS - 2), "TotalWidth": str(ANCHO), "TopSlabThk": str(LOSA)}],
        "Area Section Properties": [{"Section": "A", "Material": "H-LOSA", "TotalWt": str(ANCHO * LOSA * LUZ * peso)}],
        "Frame Section Assignments": [{"Frame": str(i), "AnalSect": "T-100"} for i, _ in enumerate(barras, 1)],
        "Connectivity - Frame": [{"Frame": str(i), "JointI": a, "JointJ": b} for i, (a, b) in enumerate(barras, 1)],
        "Connectivity - Link": [{"JointI": a, "JointJ": b} for a, b in enlaces],
        "Joint Coordinates": [{"Joint": k, "GlobalX": str(x), "GlobalY": str(y), "GlobalZ": str(z)} for k, (x, y, z) in nudos.items()],
        "Material Properties 02 - Basic Mechanical Properties": [
            {"Material": "H-LOSA", "E1": str(E_LOSA), "UnitWeight": str(peso)}, {"Material": "H-VIGA", "E1": str(E_VIGA), "UnitWeight": str(peso)}],
        "Material Properties 03b - Concrete Data": [{"Material": "H-LOSA", "Fc": "28000"}, {"Material": "H-VIGA", "Fc": "35000"}],
        "Material Properties 03f - Tendon Data": [{"Material": "TORON", "Fu": "1860000"}],
        "Tendon Layout Data 02 - Segments": seg,
    }
    return {"programa": "CSiBridge simulado", "unidades": "kN, m, C", "tablas": copy.deepcopy(t)}
