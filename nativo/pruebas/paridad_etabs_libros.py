# -*- coding: utf-8 -*-
"""Tablas de ETABS inventadas para `paridad_etabs.py`, y su libro de Excel.

Las tablas se generan como las da la API: textos, en tonf y metros, con la clave de cada
campo. El libro las lleva como las exporta ETABS: nombre visible, fila de unidades y números
en las unidades que toquen. Los nombres visibles y los factores están escritos aquí otra vez
a propósito, sin mirar los de Rust: así un error en unos no se tapa con el mismo en los otros.
"""

import math
from fractions import Fraction as Fr

from paridad_hojas_libros import Error

TON = Fr("9806.65")
LB = Fr("4.4482216152605")
FUERZA = {"tonf": TON, "kgf": Fr("9.80665"), "kN": Fr(1000), "N": Fr(1), "kip": LB * 1000, "lb": LB}
LARGO = {"m": Fr(1), "cm": Fr(1, 100), "mm": Fr(1, 1000), "in": Fr("0.0254"), "ft": Fr("0.3048")}
PRESION = {"MPa": Fr(10**6), "kPa": Fr(1000), "psi": LB / LARGO["in"] ** 2, "ksi": LB * 1000 / LARGO["in"] ** 2}

# Tipo de dato de cada columna: t texto, x se rellena siempre y no se usa; el resto, magnitudes.
PISOS = "Story Definitions"
COLUMNAS, VIGAS, NUDOS = ("Concrete %s Design Summary" % e for e in ("Column", "Beam", "Joint"))
MUROS, MUROS_PREF = "Shear Wall Pier Design Summary", "Shear Wall Design Preferences"
MODAL = "Modal Participating Mass Ratios"
SISMO = "Load Pattern Definitions - Auto Seismic - User Coefficient"
PORTICO, AREA = ("%s Section Property Definitions - Summary" % e for e in ("Frame", "Area"))
ASIG_PORTICO, ASIG_AREA = ("%s Assignments - Section Properties" % e for e in ("Frame", "Area"))
ASIG_PILAS, PILAS = "Area Assignments - Pier Labels", "Pier Label Definitions"
MUROS_COMBOS = "Shear Wall Design Load Combination Data"
OBLIGATORIAS = (PISOS, "Base Reactions", "Story Drifts", "Story Forces", MODAL)
CAMPOS = {
    "Project Information": "ModelName:t:Model_Name",
    "Program Control": "ProgramName:t Version:t ConcFrmCode:t",
    PISOS: "Story:t:Name Height:L",
    "Material Properties - General": "Material:t Type:t",
    "Material Properties - Concrete Data": "Material:t Fc:P",
    PORTICO: "Name:t Material:t Shape:t Area:A I33:I I22:I JMod:1:J_Modifier I3Mod:1:I33_Modifier I2Mod:1:I22_Modifier",
    AREA: "Name:t Type:t AnalType:t:Element_Type Material:t TotalThick:L:Total_Thickness",
    "Load Pattern Definitions": "Name:t IsAuto:t:Is_Auto_Load Type:t SelfWtMult:t:Self_Weight_Multiplier AutoLoad:t:Auto_Load",
    "Shell Uniform Load Sets": "Name:t LoadPattern:t:Load_Pattern LoadValue:P:Load_Value",
    "Mass Source Definition": "LoadPattern:t:Load_Pattern Multiplier:1",
    "Load Case Definitions - Summary": "Name:t Type:t",
    "Load Combination Definitions": "Name:t Type:t LoadName:t:Load_Name SF:1 Notes:t",
    ASIG_PORTICO: "Story:t Label:t UniqueName:t SectProp:t:Section_Property",
    ASIG_AREA: "Story:t Label:t UniqueName:t SectProp:t:Section_Property PropType:t:Property_Type",
    PILAS: "Name:t",
    ASIG_PILAS: "UniqueName:t PierName:t:Pier_Name",
    "Mass Summary by Story": "Story:t UX:M UY:M",
    SISMO: "Name:t C:1 WeightUsed:F:Weight_Used BaseShear:F:Base_Shear",
    "Base Reactions": "OutputCase:t:Output_Case StepType:t:Step_Type FX:F FY:F FZ:F",
    "Story Drifts": "Story:t OutputCase:t:Output_Case Direction:t Drift:1",
    "Story Forces": "Story:t OutputCase:t:Output_Case Location:t VX:F VY:F",
    MODAL: "Case:t Mode:1 Period:T UX:1 UY:1 UZ:1 SumUX:1 SumUY:1 SumUZ:1 RX:1 RY:1 RZ:1",
    COLUMNAS: "Story:t UniqueName:t DesignSect:t PMMRatio:1 PMMCombo:t As:A AsMin:A WarnMsg:t ErrMsg:t",
    VIGAS: "Story:t UniqueName:t DesignSect:t AsTop:A AsBot:A VRebar:R WarnMsg:t ErrMsg:t",
    NUDOS: "Story:t UniqueName:t DesignSect:t BCMajRatio:1 BCMinRatio:1 JSMajRatio:1 JSMinRatio:1 WarnMsg:t ErrMsg:t",
    MUROS: ("Story:t Pier:t:Pier_Label PierSec:t:Pier_Section DesignType:t:Design_Type PierLeg:t:Pier_Leg Length:L "
            "Thickness:L ShearAv:R:Shear_Rebar DCRatio:1:D/C_Ratio ReinfPcent:%:Required_Reinf._Percentage "
            "CurrPcent:%:Current_Reinf._Percentage BZoneL:z:Boundary_Zone_Left BZoneR:z:Boundary_Zone_Right "
            "WarnMsg:t:Warnings ErrMsg:t:Errors"),
    MUROS_PREF: ("Ductility:t:Ductility_Type SDC:t:Seismic_Design_Category R:t:Design_System_R "
                 "Omega0:t:Design_System_Omega0 Cd:t:System_Cd Rho:t:Design_System_Rho PhiShrSeis:t:Phi_(Shear_Seismic) "
                 "PhiShrTor:t:Phi_(Shear_and_Torsion) DCLimit:t:Utlization_Factor_Limit RebarMat:t:Rebar_Material"),
    MUROS_COMBOS: "ComboType:t:Combo_Type ComboName:t:Combo_Name",
}


def _campos(linea):
    out = {}
    for c in linea.split():
        clave, tipo, *visible = c.split(":")
        out[clave] = (tipo, visible[0].replace("_", " ") if visible else clave)
    return out


CAMPOS = {t: _campos(c) for t, c in CAMPOS.items()}
CON_CODIGO = (COLUMNAS, VIGAS, NUDOS, MUROS, MUROS_PREF)
# ETABS no deja vacíos estos números; si faltan al final de la fila, la fila está cortada.
COMPLETAS = OBLIGATORIAS + ("Mass Summary by Story",)


# ------------------------------------------------------------------ unidades
def unidad_de(tipo, rng):
    """(texto de la unidad, por cuánto se multiplica para tenerla en tonf, m y s)."""
    f, l, l2 = rng.choice(list(FUERZA)), rng.choice(list(LARGO)), rng.choice(list(LARGO))
    if tipo == "1":
        return rng.choice(("", "", "mm/mm")), Fr(1)
    if tipo == "%":
        return rng.choice(("%", "")), Fr(1)
    if tipo == "T":
        return rng.choice(("s", "sec")), Fr(1)
    if tipo == "L":
        return l, LARGO[l]
    if tipo == "A":
        return l + rng.choice("²2"), LARGO[l] ** 2
    if tipo == "I":
        return l + "⁴", LARGO[l] ** 4
    if tipo == "R":
        return "%s²/%s" % (l, l2), LARGO[l] ** 2 / LARGO[l2]
    if tipo == "F":
        return f, FUERZA[f] / TON
    if tipo == "M":
        if rng.random() < 0.3:
            return "kg", 1 / TON
        return "%s-s²/%s" % (f, l), FUERZA[f] / TON / LARGO[l]
    if tipo == "P":
        if rng.random() < 0.4:
            p = rng.choice(list(PRESION))
            return p, PRESION[p] / TON
        return "%s/%s²" % (f, l), FUERZA[f] / TON / LARGO[l] ** 2
    raise ValueError(tipo)


# ------------------------------------------------------------------ tablas al azar
def _num(rng, a, b, negativo=0.0):
    x = rng.choice((rng.uniform(a, b), round(rng.uniform(a, b), 3), 0.0 if rng.random() < 0.3 else b))
    return repr(-x if rng.random() < negativo else x)


def _quizas(rng, p, v):
    """Un valor o el vacío, que la API da como None o como texto vacío."""
    return v if rng.random() < p else rng.choice((None, ""))


MENSAJES = ("Beam/Column capacity ratio exceeds limit", "O/S #35 Capacity ratio exceeds limit", "No Message",
            "Shear stress due to shear force and torsion exceeds the maximum allowed; señal nº 2",
            "Reinforcing required exceeds maximum allowed (sección) " * 3, "aa", "éé", "Shear force exceeds maximum allowed",
            "Shear force exceeds maximum allowed; Thickness < 0.1 Lw ;; ", " Rho < min ")


def _mensaje(rng):
    if rng.random() < 0.6:
        return rng.choice((None, "", "No Message"))
    m = rng.choice(MENSAJES)
    return m * 2 if rng.random() < 0.3 else m


def _continuar(filas, campo, rng, p=0.3):
    """Vacía el nombre donde la fila repite el de la anterior, y a veces en la primera."""
    for previa, fila in zip([None] + filas, filas):
        if (previa is None and len(filas) > 2 and filas[-1]["_n"] != fila["_n"] and rng.random() < 0.05) or (previa and previa["_n"] == fila["_n"] and rng.random() < p):
            fila[campo] = rng.choice((None, ""))
    for f in filas:
        del f["_n"]
    return filas


def _definicion(rng, pisos, marcos, areas):
    materiales = ["C%d" % n for n in rng.sample((210, 240, 280, 350), rng.randint(1, 3))] + ["A615", " H 28 "]
    patrones = ["Dead", "Live", "SCP", "Qx", "Qy", "Viento X"][:rng.randint(3, 6)]
    combos = [{"_n": n, "Name": n, "Type": rng.choice(("Linear Add", "Envelope")), "SF": _num(rng, 0, 2, 0.3),
               "LoadName": _quizas(rng, 0.9, rng.choice(patrones)), "Notes": _quizas(rng, 0.3, "nota «%s»" % n)}
              for n in ("U1", "U2", "ENV", "12")[:rng.randint(1, 4)] for _ in range(rng.randint(1, 4))]
    for f in combos:                             # sin caso no hay factor que exigir
        f["SF"] = f["SF"] if f["LoadName"] else _quizas(rng, 0.5, f["SF"])
    cargas = [{"_n": n, "Name": n, "LoadPattern": rng.choice(patrones), "LoadValue": _num(rng, 0, 0.5, 0.1)}
              for n in ("Azotea", "Entrepiso", " Baño ") for _ in range(rng.randint(1, 3))]
    return {
        PISOS: [{"Story": p, "Height": _num(rng, 2.4, 5)} for p in pisos],
        "Material Properties - General": [{"Material": m, "Type": rng.choice(("Concrete", "Concrete", "Rebar"))}
                                          for m in materiales],
        "Material Properties - Concrete Data": [{"Material": rng.choice(materiales), "Fc": _num(rng, 1800, 5000)}
                                                for _ in materiales],
        PORTICO: [{"Name": n, "Material": rng.choice(materiales), "Shape": "Concrete Rectangular",
                   "Area": _num(rng, 0.05, 1), "I33": _num(rng, 1e-4, 0.1), "I22": _num(rng, 1e-4, 0.1),
                   "JMod": _quizas(rng, 0.9, _num(rng, 0, 1)), "I3Mod": _quizas(rng, 0.9, "0.35"),
                   "I2Mod": _quizas(rng, 0.9, "0.7")} for n in marcos],
        AREA: [{"Name": n, "Type": "Wall" if n.startswith("M") else rng.choice(("Slab", "Deck")),
                "AnalType": _quizas(rng, 0.9, "Shell-Thin"), "Material": rng.choice(materiales),
                "TotalThick": _quizas(rng, 0.95, _num(rng, 0.1, 0.4))} for n in areas],
        "Load Pattern Definitions": [{"Name": p, "IsAuto": rng.choice(("No", "Yes")),
                                      "Type": rng.choice(("Dead", "Live", "Seismic", "Wind", "WIND")[:rng.choice((3, 5))]),
                                      "SelfWtMult": rng.choice(("0", "1", "1.05")), "AutoLoad": _quizas(rng, 0.3, "User Coefficient")}
                                     for p in patrones],
        "Shell Uniform Load Sets": _continuar(cargas, "Name", rng),
        "Mass Source Definition": [{"LoadPattern": p, "Multiplier": _num(rng, 0, 1) if p else _quizas(rng, 0.5, "1")}
                                   for p in (_quizas(rng, 0.8, rng.choice(patrones)) for _ in range(rng.randint(1, 4)))],
        "Load Case Definitions - Summary": [{"Name": p, "Type": "Linear Static"} for p in patrones],
        "Load Combination Definitions": _continuar(combos, "Name", rng),
    }


def _resultados(rng, pisos):
    casos = ["Dead", "Sismo X", "Sismo Y", "Modal"][:rng.randint(1, 4)]
    return {
        "Mass Summary by Story": [{"Story": p, "UX": _num(rng, 0, 90), "UY": _num(rng, 0, 90)} for p in pisos + ["Base"]],
        SISMO: [{"Name": n, "C": _quizas(rng, 0.8, _num(rng, 0, 0.3)), "WeightUsed": _quizas(rng, 0.6, _num(rng, 1, 9e3)),
                 "BaseShear": _quizas(rng, 0.6, _num(rng, 1, 900))}
                for n in ("Qx", "Qx(1/2)", "Qx(2/2)", "Qy(1/2)", "Qy")[:rng.randint(1, 5)]],
        "Base Reactions": [{"OutputCase": c, "StepType": _quizas(rng, 0.5, rng.choice(("Max", "Min"))),
                            **{k: _num(rng, 0, 9e3, 0.4) for k in ("FX", "FY", "FZ")}} for c in casos * rng.randint(1, 2)],
        "Story Drifts": [{"Story": p, "OutputCase": c, "Direction": rng.choice("XY"), "Drift": _num(rng, 0, 0.02, 0.3)}
                         for p in pisos for c in casos for _ in range(2)],
        "Story Forces": [{"Story": p, "OutputCase": c, "Location": rng.choice(("Top", "Bottom")),
                          "VX": _num(rng, 0, 500, 0.5), "VY": _num(rng, 0, 500, 0.5)}
                         for p in pisos for c in casos for _ in range(2)],
        MODAL: [{"Case": _quizas(rng, 0.98, "Modal"), "Mode": rng.choice(("%d", "%d.0")) % (i + 1),
                 **{k: _num(rng, 0, 1) for k in list(CAMPOS[MODAL])[2:]}}
                for i in range(rng.randint(1, 12))],
    }


def _elementos(rng, pisos, marcos, fila):
    filas = []
    for i in range(rng.randint(1, 8)):
        nombre, piso, seccion = str(100 + i // rng.choice((1, 1, 2))), rng.choice(pisos), rng.choice(marcos)
        for _ in range(rng.randint(1, 3)):
            filas.append({"_n": nombre, "Story": piso, "UniqueName": nombre, "DesignSect": seccion, **fila(),
                          "WarnMsg": _mensaje(rng), "ErrMsg": _mensaje(rng)})
    return _continuar(filas, "UniqueName", rng)


def _diseno(rng, pisos, marcos):
    acero = lambda a, b: _quizas(rng, 0.9, _num(rng, a, b))  # noqa: E731
    return {
        COLUMNAS: _elementos(rng, pisos, marcos, lambda: {
            "PMMRatio": acero(0, 1.4), "PMMCombo": rng.choice(("U1", "U2", "ENV")), "As": acero(0, 0.02), "AsMin": acero(0, 0.01)}),
        VIGAS: _elementos(rng, pisos, marcos, lambda: {
            "AsTop": acero(0, 0.005), "AsBot": acero(0, 0.005), "VRebar": acero(0, 0.003)}),
        NUDOS: _elementos(rng, pisos, marcos, lambda: {
            k: _quizas(rng, 0.6, _num(rng, 0, 1.5)) for k in ("BCMajRatio", "BCMinRatio", "JSMajRatio", "JSMinRatio")}),
    }


def _muros(rng, pisos, areas):
    """Pilas definidas, asignadas y diseñadas que no siempre coinciden."""
    pilas = rng.sample(["P1", "P2", "P10", "Ñ1", "7", " P3 "], rng.randint(1, 5))
    seccion = rng.random() < 0.5
    filas = [{"Story": rng.choice(pisos), "Pier": p, "PierSec": _quizas(rng, 0.8, rng.choice(("SD1", "SD2"))),
              "DesignType": "Section Designer" if seccion else "Uniform",
              "PierLeg": _quizas(rng, 0.8, rng.choice(("Top Leg 1", "Bottom Leg 1", "Top Leg 2"))),
              "Length": _num(rng, 1, 9), "Thickness": _num(rng, 0.15, 0.4), "ShearAv": _quizas(rng, 0.9, _num(rng, 0, 0.004)),
              "DCRatio": _quizas(rng, 0.9, _num(rng, 0, 1.4)) if seccion else None,
              "ReinfPcent": None if seccion else _quizas(rng, 0.9, _num(rng, 0.2, 3)),
              "CurrPcent": None if seccion else _quizas(rng, 0.9, _num(rng, 0.2, 3)),
              "BZoneL": _quizas(rng, 0.2, _num(rng, 0.1, 1)), "BZoneR": _quizas(rng, 0.2, "Not Needed"),
              "WarnMsg": _mensaje(rng), "ErrMsg": _mensaje(rng)}
             for p in rng.sample(pilas, rng.randint(1, len(pilas))) + ["P99"][:rng.randint(0, 1)]
             for _ in range(rng.randint(1, 5))]
    preferencias = {"Ductility": "Special Structural Wall", "SDC": "D", "R": "5", "Omega0": "2.5", "Cd": "5.5", "Rho": "1",
                    "PhiShrSeis": "0.6", "PhiShrTor": "0.75", "DCLimit": "0.95", "RebarMat": "A615"}
    return {
        PILAS: [{"Name": p} for p in pilas],
        ASIG_PILAS: [{"UniqueName": str(500 + i), "PierName": rng.choice(pilas + ["None", None])}
                     for i in range(rng.randint(1, 8))],
        MUROS: filas,
        MUROS_PREF: [{k: _quizas(rng, 0.8, v) for k, v in preferencias.items()}],
        MUROS_COMBOS: [{"ComboType": rng.choice(("Strength", "Service")), "ComboName": "DWal%d" % i} for i in range(4)],
    }


def tablas_al_azar(rng):
    pisos = ["N%d" % i for i in range(rng.randint(1, 5), 0, -1)] + ["Sótano 1"][:rng.randint(0, 1)]
    marcos = rng.sample(["C40x40", "V25x50", " V30x60 ", "Col ñ", "2540"], rng.randint(1, 5))
    areas = rng.sample(["L15", "M20", "M25", "Losa 12"], rng.randint(1, 4))
    t = {"Project Information": [{"ModelName": _quizas(rng, 0.7, "Torre inventada")}],
         "Program Control": [{"ProgramName": "ETABS", "Version": _quizas(rng, 0.8, "23.3.0"),
                              "ConcFrmCode": _quizas(rng, 0.9, "ACI 318-19")}],
         **_definicion(rng, pisos, marcos, areas), **_resultados(rng, pisos), **_diseno(rng, pisos, marcos),
         ASIG_PORTICO: [{"Story": rng.choice(pisos), "Label": rng.choice(("B1", "C3", marcos[0])), "UniqueName": str(i),
                         "SectProp": rng.choice(marcos + ["None"])} for i in range(rng.randint(1, 9))],
         ASIG_AREA: [{"Story": rng.choice(pisos), "Label": "W%d" % i, "UniqueName": str(500 + i),
                      "SectProp": rng.choice(areas + ["Opening"]), "PropType": _quizas(rng, 0.8, "Wall")}
                     for i in range(rng.randint(1, 9))]}
    if rng.random() < 0.7:
        t.update(_muros(rng, pisos, areas))
        for k in rng.sample((MUROS, MUROS_PREF, MUROS_COMBOS, ASIG_PILAS, PILAS), rng.choice((0, 0, 1, 2))):
            del t[k]
        if MUROS not in t:                       # sin diseño no hay preferencias que emparejar
            t.pop(MUROS_PREF, None)
    prescindibles = [k for k in t if k not in OBLIGATORIAS + (MUROS, MUROS_PREF)]
    for k in rng.sample(prescindibles, rng.choice((0, 0, 0, 1, 3, 8))):
        t[k] = []
    return t


# ------------------------------------------------------------------ libro
def _celda(clave, tipo, valor, factor, rng):
    if valor in (None, ""):
        return None
    if tipo in "tz":                             # Excel guarda como número un nombre que lo parece
        try:
            x = float(valor)
        except ValueError:
            return valor
        return int(x) if x == int(x) else x
    x = float(valor)
    y = x if factor == 1 else float(Fr(x) / factor)
    if clave == "Mode" or (y == int(y) and abs(y) < 1e15 and rng.random() < 0.5):
        return int(y)
    return repr(y) if rng.random() < 0.03 else y  # número guardado como texto


def hoja_de(tabla, filas, codigo, rng):
    """Las filas de la hoja y, por columna, la clave del campo."""
    campos = CAMPOS[tabla]
    # ETABS omite las columnas vacías de arriba abajo.
    vacia = lambda k: all(f.get(k) in (None, "") for f in filas)  # noqa: E731
    claves = [k for k in campos if tabla in COMPLETAS or not vacia(k)] if filas else list(campos)
    if rng.random() < 0.5:
        rng.shuffle(claves)
    por_clave = rng.random() < 0.2               # cabecera con la clave de la API
    unidades = {k: ("", Fr(1)) if campos[k][0] in "tz" else unidad_de(campos[k][0], rng) for k in claves}
    if "BZoneL" in unidades:
        unidades["BZoneL"] = ("mm", Fr(1))
    titulo = "TABLE:  " + tabla + (" - " + codigo if tabla in CON_CODIGO else "")
    hoja = [[titulo], [k if por_clave else campos[k][1] for k in claves] + ["GUID"],
            [unidades[k][0] or None for k in claves]]
    for f in filas:
        hoja.append([_celda(k, campos[k][0], f.get(k), unidades[k][1], rng) for k in claves] + ["g-1"])
    return hoja, claves


def libro_de(tablas, rng):
    """{hoja: filas} y {tabla: (hoja, claves)}."""
    libro, sitios = {}, {}
    codigo = rng.choice(("ACI 318-19", "ACI 318-25"))
    orden = list(tablas)
    rng.shuffle(orden)
    for t in orden:
        if not tablas[t] and rng.random() < 0.7:
            continue
        nombre = "%s %d" % (t[:20].replace("/", "-"), len(libro))
        libro[nombre], claves = hoja_de(t, tablas[t], codigo, rng)
        sitios[t] = (nombre, claves)
    if MUROS in sitios and rng.random() < 0.3:   # ETABS exporta las preferencias de cada código
        libro["Pref otra"], _ = hoja_de(MUROS_PREF, [{"SDC": "A", "RebarMat": "otro"}], "ACI 318-14", rng)
    if rng.random() < 0.3:
        libro["Otra"] = [["TABLE:  Joint Reactions"], ["Joint", "FX"], [None, "kN"], [1, 2.5]]
    return libro, sitios, codigo


# ------------------------------------------------------------------ daños
# Números que ETABS nunca deja vacíos, y el campo sin el que sí pueden estarlo.
EXIGIDOS = [(t, k, None) for t in COMPLETAS for k, (tipo, _) in CAMPOS[t].items() if tipo not in "tz"] + [
    ("Material Properties - Concrete Data", "Fc", None), (PORTICO, "Area", None), (PORTICO, "I33", None),
    (PORTICO, "I22", None), (MUROS, "Length", None), (MUROS, "Thickness", None),
    ("Shell Uniform Load Sets", "LoadValue", "LoadPattern"), ("Mass Source Definition", "Multiplier", "LoadPattern"),
    ("Load Combination Definitions", "SF", "LoadName")]


def vaciar(libro, sitios, tablas, rng):
    """Deja en blanco un número exigido. El Python lo tomaría por cero."""
    candidatos = [(t, i, k) for t, k, rector in EXIGIDOS if t in sitios
                  for i, f in enumerate(tablas[t]) if rector is None or f[rector]]
    tabla, i, clave = rng.choice(candidatos)
    nombre, claves = sitios[tabla]
    hoja, c = libro[nombre], claves.index(clave)
    hoja[i + 3][c] = rng.choice((None, " "))
    return "exigida vacía", [tabla, "fila %d" % (i + 4), "«%s» está vacía" % CAMPOS[tabla][clave][1]]


def danar(libro, sitios, tablas, rng):
    """Estropea el libro; devuelve lo que debe decir el error."""
    if rng.random() < 0.25:
        return vaciar(libro, sitios, tablas, rng)
    con_datos = [t for t in sitios if tablas[t]]
    con_numeros = [t for t in con_datos if t in OBLIGATORIAS]
    tabla = rng.choice(con_numeros)
    nombre, claves = sitios[tabla]
    hoja = libro[nombre]
    campos = CAMPOS[tabla]
    c = rng.choice([i for i, k in enumerate(claves) if campos[k][0] not in "tz"])
    con_unidad = [i for i, k in enumerate(claves) if campos[k][0] in "LFTM"]
    fila = rng.randrange(3, len(hoja))
    visible = hoja[1][c]
    dano = rng.choice(("texto", "unidad", "sin unidad", "otra", "columna", "repetida", "corrida", "corta", "falta"))
    if dano in ("sin unidad", "otra") and not con_unidad:
        dano = "texto"
    if dano == "texto":
        hoja[fila][c] = rng.choice(("N/A", "1,5", "--", "nan", "inf", "12 kN", True, Error("#N/A"), Error("#DIV/0!")))
        return dano, [tabla, "fila %d" % (fila + 1), "no es un número"]
    if dano == "unidad":
        hoja[2][c] = rng.choice(("furlong", "kN/m²/", "KIP", "m⁹⁹"))
        return dano, [tabla, "«%s»" % visible, "unidad desconocida"]
    if dano in ("sin unidad", "otra"):
        c = con_unidad[0]
        hoja[2][c] = None if dano == "sin unidad" else "kN/m³"
        return dano, [tabla, "«%s»" % hoja[1][c], "no trae unidad" if dano == "sin unidad" else "no mide ese dato"]
    if dano == "columna":
        hoja[1][c] = "Otra cosa"
        return dano, [tabla, "no trae la columna"]
    if dano == "repetida":
        libro["Copia"] = [list(f) for f in hoja]
        return dano, [tabla, "dos veces"]
    if dano == "corrida":
        hoja[fila] = hoja[fila] + [7]
        return dano, [tabla, "columna sin encabezado"]
    if dano == "corta":
        hoja[fila] = hoja[fila][:c]
        if not any(v is not None for v in hoja[fila]):
            hoja[fila] = ["x"] if c else [None]
        return ("corta", [tabla, "termina antes"]) if c else ("vacía", None)
    del libro[nombre]
    return dano, ["faltan tablas o vinieron vacías: " + tabla, "Export to Excel"]


def finito(x):
    return isinstance(x, (int, float)) and math.isfinite(x)
