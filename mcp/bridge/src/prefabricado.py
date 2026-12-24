"""Viga I prefabricada y su tablero (Bridge Modeler, tipo 11). kN, m.

Probado en vivo el 2026-12-17 con una viga de 1.80 m y 10 vigas a 1.40 m: area e inercia iguales al calculo a
mano y peso propio del puente igual al de la suma de vigas y losa.
"""
from __future__ import annotations

from comun import ErrorApi, herramienta, igual, llamar, nombre_valido, ok, positivo

VIGA_I_PREFABRICADA = 11
TOLERANCIA_AREA = 1e-4
TODAS = 0                       # filtro de PropFrame.GetNameList: todas las secciones


def propiedades_viga_i(canto: float, ala: float, t_ala: float, cartela: float, alma: float, bulbo: float,
                       t_bulbo: float, cartela_inf: float) -> dict:
    """Area, centro de gravedad desde el fondo e inercia propia, por partes. Calculo independiente de CSiBridge.
    Las cartelas son triangulos que van del borde del ala (o del bulbo) a la cara del alma."""
    v_sup, v_inf = (ala - alma) / 2, (bulbo - alma) / 2
    h_alma = canto - t_ala - t_bulbo
    partes = [                                           # (area, y del centro, inercia propia)
        (ala * t_ala, canto - t_ala / 2, ala * t_ala**3 / 12),
        (v_sup * cartela, canto - t_ala - cartela / 3, 2 * v_sup * cartela**3 / 36),
        (alma * h_alma, t_bulbo + h_alma / 2, alma * h_alma**3 / 12),
        (v_inf * cartela_inf, t_bulbo + cartela_inf / 3, 2 * v_inf * cartela_inf**3 / 36),
        (bulbo * t_bulbo, t_bulbo / 2, bulbo * t_bulbo**3 / 12),
    ]
    area = sum(a for a, _, _ in partes)
    yb = sum(a * y for a, y, _ in partes) / area
    return {"area": area, "yb": yb, "inercia": sum(i + a * (y - yb)**2 for a, y, i in partes)}


class Prefabricado:
    """Mixin de Bridge: usa _editable(), _bm(), _alta(), _nombres() y self.altas."""

    @herramienta
    def crear_seccion_viga_i(self, nombre: str, material: str, canto: float, ancho_ala: float, espesor_ala: float,
                             cartela_superior: float, alma: float, ancho_bulbo: float, espesor_bulbo: float,
                             cartela_inferior: float) -> dict:
        """Seccion de viga I prefabricada: ala superior, alma de espesor constante y bulbo inferior (m).
        cartela_superior y cartela_inferior son las ALTURAS de los triangulos que unen el ala y el bulbo con el
        alma; cada uno ocupa en horizontal todo el vuelo. Devuelve area, inercia y centro de gravedad leidos."""
        d = {k: positivo(k, v) for k, v in (
            ("canto", canto), ("ancho_ala", ancho_ala), ("espesor_ala", espesor_ala), ("alma", alma),
            ("ancho_bulbo", ancho_bulbo), ("espesor_bulbo", espesor_bulbo))}
        cs, ci = (positivo(k, v) for k, v in (("cartela_superior", cartela_superior),
                                              ("cartela_inferior", cartela_inferior)))
        if d["alma"] >= min(d["ancho_ala"], d["ancho_bulbo"]):
            raise ValueError("alma debe ser menor que ancho_ala y que ancho_bulbo")
        if d["espesor_ala"] + cs + ci + d["espesor_bulbo"] >= d["canto"]:
            raise ValueError("ala, cartelas y bulbo no caben en el canto")
        material, nombre = nombre_valido("material", material), nombre_valido("seccion", nombre)
        m = self._editable()
        pf = m.PropFrame
        if material not in self._nombres(m.PropMaterial):
            raise ValueError("no existe el material '%s'" % material)
        if nombre in self._nombres(pf, TODAS):
            raise ErrorApi("la seccion '%s' ya existe; use otro nombre" % nombre)
        esperado = propiedades_viga_i(d["canto"], d["ancho_ala"], d["espesor_ala"], cs, d["alma"], d["ancho_bulbo"],
                                      d["espesor_bulbo"], ci)
        # Codificacion comprobada: B3 = vuelo del ala, D4 = altura de la cartela superior, D5 = la inferior.
        b = [d["ancho_ala"], d["ancho_bulbo"], (d["ancho_ala"] - d["alma"]) / 2, 0.0]
        dd = [d["canto"], d["espesor_ala"], 0.0, cs, ci, d["espesor_bulbo"], 0.0]
        llamar("SetPrecastI_1", pf.SetPrecastI_1, nombre, material, b, dd, [d["alma"]] * 2, 0.0, -1, "", "")
        self.altas = (*self.altas, "seccion '%s'" % nombre)
        g = llamar("GetPrecastI_1", pf.GetPrecastI_1, nombre)
        igual("material", g[1], material)
        igual("anchos", g[2], b)
        igual("alturas", g[3], dd)
        p = llamar("GetSectProps", pf.GetSectProps, nombre)
        if abs(p[0] / esperado["area"] - 1) > TOLERANCIA_AREA or abs(p[5] / esperado["inercia"] - 1) > TOLERANCIA_AREA:
            raise ErrorApi("CSiBridge da A=%.5f e I=%.6f; por partes salen %.5f y %.6f"
                           % (p[0], p[5], esperado["area"], esperado["inercia"]))
        return ok(seccion=nombre, material=material, area_m2=p[0], inercia_m4=p[5], yb_m=esperado["yb"],
                  modulo_inferior_m3=p[5] / esperado["yb"], modulo_superior_m3=p[5] / (d["canto"] - esperado["yb"]))

    @herramienta
    def crear_tablero_vigas_i(self, nombre: str, material_losa: str, seccion_viga: str, vigas: int,
                              separacion: float, voladizo: float, espesor_losa: float) -> dict:
        """Tablero de vigas I prefabricadas iguales, a separacion constante, con losa de espesor constante y sin
        cartela entre viga y losa (m). voladizo: del EJE de la viga exterior al borde de la losa."""
        sep, vol, losa = (positivo(k, v) for k, v in (("separacion", separacion), ("voladizo", voladizo),
                                                      ("espesor_losa", espesor_losa)))
        if not isinstance(vigas, int) or isinstance(vigas, bool) or vigas < 2:
            raise ValueError("vigas debe ser un entero de 2 o mas")
        material_losa = nombre_valido("material_losa", material_losa)
        m, ds = self._editable(), self._bm().DeckSection
        if seccion_viga not in self._nombres(m.PropFrame, TODAS):
            raise ValueError("no existe la seccion de viga '%s'" % seccion_viga)
        if material_losa not in self._nombres(m.PropMaterial):
            raise ValueError("no existe el material '%s'" % material_losa)
        ala = llamar("GetPrecastI_1", m.PropFrame.GetPrecastI_1, seccion_viga)[2][0]
        if vol < ala / 2 or sep < ala:
            raise ValueError("con un ala de %g m hacen falta voladizo >= %g y separacion >= %g" % (ala, ala / 2, ala))
        ancho = (vigas - 1) * sep + 2 * vol
        nombre = self._alta("tablero", ds, nombre, VIGA_I_PREFABRICADA)
        t = ds.PrecastConcreteIGirder
        borde = (vol, ala / 2, losa)                    # L3 no puede ser menor que medio ala: lo exige CSiBridge
        llamar("SetGeneralData", t.SetGeneralData, nombre, material_losa, vigas - 2, ancho, 1)
        llamar("SetSlabThicknessData", t.SetSlabThicknessData, nombre, losa, True, [0.0] * vigas)
        llamar("SetGirderSectionProperties", t.SetGirderSectionProperties, nombre, True, [seccion_viga] * vigas)
        llamar("SetFilletHorizontalDimensions", t.SetFilletHorizontalDimensions, nombre, 0.0, 0.0)
        llamar("SetLeftOverhangDimensions", t.SetLeftOverhangDimensions, nombre, *borde)
        llamar("SetRightOverhangDimensions", t.SetRightOverhangDimensions, nombre, *borde)
        llamar("SetGirderSpacingData", t.SetGirderSpacingData, nombre, True, [sep] * (vigas - 1))
        aviso, ret = ds.CheckParametricDeckSection(nombre)
        if ret != 0:
            raise ErrorApi("tablero '%s' invalido segun CSiBridge: %s" % (nombre, " ".join(str(aviso).split())))
        igual("tablero", llamar("GetGeneralData", t.GetGeneralData, nombre)[:3], [material_losa, vigas - 2, ancho])
        igual("losa", llamar("GetSlabThicknessData", t.GetSlabThicknessData, nombre)[0], losa)
        igual("vigas", llamar("GetGirderSectionProperties", t.GetGirderSectionProperties, nombre)[1],
              [seccion_viga] * vigas)
        igual("separacion", llamar("GetGirderSpacingData", t.GetGirderSpacingData, nombre)[1], [sep] * (vigas - 1))
        igual("voladizo izquierdo", llamar("GetLeftOverhangDimensions", t.GetLeftOverhangDimensions, nombre), borde)
        igual("voladizo derecho", llamar("GetRightOverhangDimensions", t.GetRightOverhangDimensions, nombre), borde)
        return ok(tablero=nombre, vigas=vigas, separacion=sep, ancho=ancho, espesor_losa=losa, seccion_viga=seccion_viga,
                  area_losa_m2=ancho * losa, aviso_de_csibridge=" ".join(str(aviso or "").split()))
