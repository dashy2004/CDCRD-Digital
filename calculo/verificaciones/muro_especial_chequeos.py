# -*- coding: utf-8 -*-
"""Filas de chequeo de refuerzo distribuido y cortante del muro especial (ACI 318-25 SI 18.10.2 a 18.10.4).

Aqui estan los textos y los estados; los numeros salen de muro_especial_calculo.
`v` es la entrada leida (kN, m, MPa) y `k` la geometria derivada en N y mm.
"""

import muro_especial_calculo as mc

ACI = "ACI 318-25 (SI) "
REMISION = "CDCRD T5 5.15.7.1, p. 479 -> "
MOTIVO_PHI = ("Con phi = 0.75 cumple y con phi = 0.60 no. ACI 318-25 21.2.4.1 (p. 435) excluye del 0.60 a "
              "los muros con omega_v >= 1.5 o con omega_0; CDCRD T5 5.5.5.1 (p. 345) no trae esa salvedad. "
              "Declare con su fuente que Vn no es menor que el cortante asociado a Mn, o resuelva la "
              "contradiccion con la autoridad.")
MOTIVO_PHI_SIN_DATO = ("Con phi = 0.75 cumple y con phi = 0.60 no: declare cortante.Vn_menor_que_cortante_de_Mn "
                       "(ACI 318-25 21.2.4.1, p. 435; CDCRD T5 5.5.5.1, p. 345).")
MOTIVO_UMBRAL = ("El resultado depende del umbral de cortante bajo: 0.5 phi alfa_c lambda raiz(f'c) Acv en "
                 "ACI 318-25 11.6.1 (p. 184) y 0.042 phi alfa_c lambda raiz(f'c) Acv en CDCRD T5 5.11.13.1 "
                 "(p. 422), o falta el cortante de diseno.")
MOTIVO_SIN_BARRA = ("Falta refuerzo.db (o db_l y db_t): sin el diametro no se puede contrastar la cuantia con la "
                    "separacion y las capas.")
MOTIVO_MN = ("El cortante asociado a Mn calculado y cortante.Vn_menor_que_cortante_de_Mn no concuerdan: se usa la "
             "lectura exigente. ")
MOTIVO_TRACCION = "Falta seccion_critica.Pu_min: con traccion axial neta alfa_c baja (ACI 318-25 11.5.4.4, p. 184)."


def incompleto(nombre, demanda, capacidad, unidad, clausula, motivo):
    return {"chequeo": nombre, "demanda": demanda, "capacidad": capacidad, "unidad": unidad,
            "ratio": None, "estado": "INCOMPLETO", "clausula": clausula, "motivo": motivo}


def fila(nombre, demanda, capacidad, unidad, clausula, **extra):
    """Cumple si demanda <= capacidad. El estado sale de los valores sin redondear."""
    cumple = mc.no_mayor(demanda, capacidad)
    ch = {"chequeo": nombre, "demanda": round(demanda, 6), "capacidad": round(capacidad, 6), "unidad": unidad,
          "ratio": round(demanda / capacidad, 6) if capacidad > 0 else None,
          "estado": "CUMPLE" if cumple else "NO CUMPLE", "clausula": clausula}
    ch.update(extra)
    return ch


def declarado(nombre, valor, clausula, motivo_falta, motivo_no):
    """Fila de un requisito que se declara con true, false o null."""
    if valor is None:
        return incompleto(nombre, None, None, "", clausula, motivo_falta)
    ch = {"chequeo": nombre, "demanda": None, "capacidad": None, "unidad": "", "ratio": None,
          "estado": "CUMPLE" if valor else "NO CUMPLE", "clausula": clausula}
    if not valor:
        ch["motivo"] = motivo_no
    return ch


def dos_lecturas(exigente, favorable, motivo):
    """Si las dos lecturas no dan el mismo estado no se elige: INCOMPLETO con el motivo."""
    if exigente["estado"] == favorable["estado"]:
        return exigente
    return {**exigente, "estado": "INCOMPLETO", "motivo": motivo,
            "lectura_favorable": {c: favorable[c] for c in ("demanda", "capacidad", "ratio", "estado")}}


def sin_conformidad(ch, motivo):
    """Un CUMPLE obtenido sin un dato que podria empeorarlo pasa a INCOMPLETO."""
    return {**ch, "estado": "INCOMPLETO", "motivo": motivo} if motivo and ch["estado"] == "CUMPLE" else ch


def faltan(v, nombre, unidad, clausula, *claves):
    """Fila INCOMPLETO si falta alguno de los datos; None si estan todos."""
    ausentes = [c for c in claves if v.get(c) is None]
    if not ausentes:
        return None
    return incompleto(nombre, None, None, unidad, clausula, "Falta " + ", ".join(ausentes) + ".")


def geometria(v):
    """Magnitudes derivadas en N y mm que comparten los chequeos."""
    lw, bw = v["lw"] * 1000.0, v["bw"] * 1000.0
    razon_segmento = v["hw"] / v["lw"]
    razon_muro = razon_segmento if v["hw_muro"] is None else v["hw_muro"] / v["lw_muro"]
    return {"lw": lw, "bw": bw, "acv": lw * bw, "razon_segmento": razon_segmento, "razon_muro": razon_muro,
            "razon_vn": max(razon_segmento, razon_muro),          # 18.10.4.2, p. 354
            "alfa_sh": 1.0,                                       # 18.10.4.4, p. 354: se permite 1.0
            "hwcs_lw": None if v["hwcs"] is None else v["hwcs"] / v["lw"]}


# --- 18.10.3: cortante de diseno ---------------------------------------------------

def cortante_diseno(v, k):
    """(datos, fila INCOMPLETO o None). Ve en N dentro de datos["ve"]."""
    nombre, clausula = "Cortante de diseno", REMISION + ACI + "18.10.3.3, p. 351-353"
    datos = {"ve": None, "omega_v": None, "omega_dinamico": None, "hn_pies": None, "factor": None,
             "origen_factor": None, "usa_omega_0": False}
    falta = faltan(v, nombre, "kN", clausula, "analisis")
    if falta:
        return datos, falta
    if v["analisis"] == "no_lineal":
        falta = faltan(v, nombre, "kN", clausula, "Ve_no_lineal", "fuente_Ve")
        if falta:
            return datos, falta
        datos.update(ve=v["Ve_no_lineal"] * 1000.0, origen_factor="Apendice A: sin amplificar (18.10.3.3.1, p. 352)")
        return datos, None
    falta = faltan(v, nombre, "kN", clausula, "VuEh", "Vu_no_sismico", "hwcs")
    if falta:
        return datos, falta
    if v["omega_0"] is not None:
        datos.update(factor=v["omega_0"], usa_omega_0=True, origen_factor="omega_0 (18.10.3.3.4, p. 353)")
    else:
        if v["omega_v_dato"] is not None and v["fuente_omega_v"] is None:
            return datos, incompleto(nombre, None, None, "kN", clausula, "cortante.omega_v (Mpr/Mu) se acepta "
                                     "como dato con cortante.fuente_omega_v (18.10.3.3.3, p. 352).")
        if k["hwcs_lw"] >= 2.0 and v["hn"] is None:
            return datos, incompleto(nombre, None, None, "kN", clausula, "Falta hn: con hwcs/lw >= 2 la "
                                     "amplificacion dinamica depende de la altura (Tabla 18.10.3.3.3, p. 352).")
        omega = mc.omega_v(k["hwcs_lw"]) if v["omega_v_dato"] is None else v["omega_v_dato"]
        dinamico = mc.omega_dinamico(k["hwcs_lw"], v["hn"] or 0.0)
        datos.update(omega_v=omega, omega_dinamico=dinamico, factor=omega * dinamico,
                     hn_pies=None if v["hn"] is None else mc.hn_en_pies(v["hn"]),
                     origen_factor="Tabla 18.10.3.3.3, p. 352" if v["omega_v_dato"] is None
                     else "omega_v = Mpr/Mu declarado: " + v["fuente_omega_v"])
    datos["ve"] = mc.cortante_diseno(v["Vu_no_sismico"] * 1000.0, v["VuEh"] * 1000.0, datos["factor"])
    return datos, None


def cortante_critico(v, ve):
    """Fila INCOMPLETO si el Vu de la seccion critica no concuerda con el cortante de diseno; si no, None.

    Es el contraste de VuEh (o de Ve_no_lineal): el Vu de la combinacion, sin amplificar, no puede
    pasar del cortante amplificado del mismo muro.
    """
    nombre, clausula = "Cortante de la seccion critica", REMISION + ACI + "18.10.3.3, p. 351-353"
    if ve is None:
        return None
    if v["Vu"] is None:
        return incompleto(nombre, None, round(ve / 1000.0, 6), "kN", clausula, "Falta seccion_critica.Vu, el "
                          "cortante de la combinacion sin amplificar: con el se contrasta el cortante de diseno.")
    if mc.no_mayor(v["Vu"] * 1000.0, ve):
        return None
    if v["nivel"] is not None:
        return incompleto(nombre, v["Vu"], round(ve / 1000.0, 6), "kN", clausula, "nivel.Vu no concuerda con el "
                          "cortante de diseno del nivel: es mayor que el ya amplificado.")
    return incompleto(nombre, v["Vu"], round(ve / 1000.0, 6), "kN", clausula, "seccion_critica.Vu no concuerda "
                      "con el cortante de diseno: es mayor que el ya amplificado. Este guion revisa el muro con el "
                      "cortante de su seccion critica; para revisar una seccion mas alta, declare `nivel`.")


# --- 18.10.4: resistencia ------------------------------------------------------------

def _alfa(v, k, razon):
    """alfa_c de 18.10.4.1, reducido con traccion axial neta."""
    alfa = mc.alfa_c(razon)
    if v["Pu_min"] is not None and v["Pu_min"] < 0:
        alfa = min(alfa, mc.alfa_c_traccion(v["Pu_min"] * 1000.0, k["acv"]))
    return alfa


def _fila_phi(nombre, ve, vn, phis, clausula, vn_menor, **extra):
    filas = [fila(nombre, ve / 1000.0, phi * vn / 1000.0, "kN", clausula, phi=phi, **extra) for phi in phis]
    return dos_lecturas(filas[0], filas[1], MOTIVO_PHI_SIN_DATO if vn_menor is None else MOTIVO_PHI)


def resistencia(v, k, d):
    """Filas de resistencia al cortante del segmento y del conjunto. Completa `d` con Vn y phi."""
    nombre = "Resistencia al cortante del segmento"
    clausula = (REMISION + ACI + "18.10.4.1, 18.10.4.2 y 18.10.4.4, p. 354; phi 21.2.4.1, p. 435 / "
                "CDCRD T5 5.5.5.1, p. 345")
    if d["ve"] is None:
        return [incompleto(nombre, None, None, "kN", clausula, "Sin cortante de diseno no hay demanda.")]
    falta = faltan(v, nombre, "kN", clausula, "rho_t")
    if falta:
        return [falta]
    v_de_mn = d.get("v_de_mn")
    if v_de_mn is None and v["vn_menor"] is False and v["fuente_Mn"] is None:
        return [incompleto(nombre, None, None, "kN", clausula, "Vn_menor_que_cortante_de_Mn = false se acepta "
                           "con cortante.fuente_Mn: de donde sale el cortante asociado a Mn.")]
    alfa = _alfa(v, k, k["razon_vn"])
    ecuacion = mc.resistencia_nominal(alfa, v["lambda"], v["fc"], v["rho_t"], v["fyt"], k["acv"])
    # Un muro solo es su propio conjunto: 0.66. Con otros segmentos, el suyo admite 0.83.
    tope = mc.tope_resistencia(0.66 if v["conjunto"] is None else 0.83, v["fc"], k["acv"], k["alfa_sh"])
    vn = min(ecuacion, tope)
    vn_menor = _vn_menor(v, d, vn, v_de_mn)
    phis = mc.phis_cortante(d["omega_v"], d["usa_omega_0"], vn_menor)
    d.update(alfa_c=alfa, vn=vn, vn_ecuacion=ecuacion, vn_tope=tope, phis=phis, vn_menor=vn_menor)
    detalle = {"alfa_c": round(alfa, 6), "Vn_ecuacion_kN": round(ecuacion / 1000.0, 3),
               "Vn_tope_kN": round(tope / 1000.0, 3), "hw_lw_usado": round(k["razon_vn"], 6)}
    if k["alfa_sh"] != 1.0:
        detalle["alfa_sh"] = round(k["alfa_sh"], 6)
    if v_de_mn is not None:
        detalle["cortante_de_Mn_kN"] = round(v_de_mn / 1000.0, 3)
    propia = _fila_phi(nombre, d["ve"], vn, phis, clausula, vn_menor, detalle=detalle)
    filas = [sin_conformidad(propia, MOTIVO_TRACCION if v["Pu_min"] is None else
                             MOTIVO_SIN_BARRA if v["db"] is None else None)]
    if v["conjunto"] is not None:
        filas.append(_conjunto(v, k, d, phis))
    if d.get("motivo_mn"):
        # La separacion de gravedad y sismo se declaro y no sirve: con ella no se aprueba.
        motivo = "No se establece el cortante asociado a Mn (21.2.4.1, p. 435): " + d["motivo_mn"] + "."
        filas = [f if f["estado"] == "NO CUMPLE" else {**f, "estado": "INCOMPLETO", "motivo": motivo} for f in filas]
    return filas


def _vn_menor(v, d, vn, v_de_mn):
    """Si Vn es menor que el cortante asociado a Mn (21.2.4.1, p. 435): calculado si se puede; si no, el declarado.

    Si se calcula y ademas se declara, y no concuerdan, vale la lectura exigente y se deja dicho en d["aviso_mn"].
    """
    if d.get("no_concluyente"):
        # Datos correctos con los que algun caso no se puede calcular: no se aprueba con 0.75.
        d["aviso_contraste"] = ("El cortante asociado a Mn (21.2.4.1, p. 435) no se puede establecer %s: se toma "
                                "phi = 0.60." % d["no_concluyente"])
        return True
    if v_de_mn is None:
        return v["vn_menor"]
    calculado = not mc.no_mayor(v_de_mn, vn)
    # Contraste con el axial creciendo con el sismo (no es de norma): solo puede endurecer.
    if d.get("contraste_fallido"):
        d["aviso_contraste"] = ("El contraste del cortante asociado a Mn con el axial creciendo con el sismo no "
                                "encuentra cruce con la curva nominal: no se aprueba con phi = 0.75; se toma 0.60.")
        calculado = True
    elif d.get("v_de_mn_contraste") is not None and (not mc.no_mayor(d["v_de_mn_contraste"], vn)) != calculado:
        d["aviso_contraste"] = ("El cortante asociado a Mn con el axial de la combinacion fijo (21.2.4.1), %.1f kN, "
                                "y el contraste con el axial creciendo con el sismo, %.1f kN, caen a lados distintos "
                                "de Vn = %.1f kN: se toma phi = 0.60."
                                % (v_de_mn / 1000.0, d["v_de_mn_contraste"] / 1000.0, vn / 1000.0))
        calculado = True
    if v["vn_menor"] is None or v["vn_menor"] == calculado:
        return calculado
    d["aviso_mn"] = MOTIVO_MN + ("Calculado: Vn = %.1f kN %s el cortante asociado a Mn, %.1f kN."
                                 % (vn / 1000.0, "es menor que" if calculado else "no es menor que", v_de_mn / 1000.0))
    return True


def _conjunto(v, k, d, phis):
    """18.10.4.4, p. 354: la suma no pasa de 0.66 raiz(f'c) por el area de todos los segmentos."""
    nombre = "Resistencia al cortante del conjunto"
    clausula = REMISION + ACI + "18.10.4.4, p. 354; phi 21.2.4.1, p. 435 / CDCRD T5 5.5.5.1, p. 345"
    ve_total = v["conjunto"]["Ve_total"] * 1000.0
    if not mc.no_mayor(d["ve"], ve_total):
        return incompleto(nombre, None, None, "kN", clausula, "conjunto.Ve_total es menor que el cortante "
                          "de diseno de este segmento: debe ser el del conjunto, ya amplificado.")
    suma, area, sin_axial = d["vn"], k["acv"], False
    tope = mc.tope_resistencia(0.66, v["fc"], k["acv"], k["alfa_sh"])         # alfa_sh = 1.0 en los demas
    for otro in v["conjunto"]["otros"]:
        acw = otro["lw"] * otro["bw"] * 1e6
        alfa = mc.alfa_c(max(otro["hw"] / otro["lw"], k["razon_muro"]))
        if otro["Pu_min"] is None:
            sin_axial = True
        elif otro["Pu_min"] < 0:
            alfa = min(alfa, mc.alfa_c_traccion(otro["Pu_min"] * 1000.0, acw))
        suma += min(mc.resistencia_nominal(alfa, v["lambda"], v["fc"], otro["rho_t"], v["fyt"], acw),
                    mc.tope_resistencia(0.83, v["fc"], acw))
        area += acw
        tope += mc.tope_resistencia(0.66, v["fc"], acw)
    vn = min(suma, tope)
    ch = _fila_phi(nombre, ve_total, vn, phis, clausula, d["vn_menor"],
                   detalle={"suma_Vn_kN": round(suma / 1000.0, 3), "area_total_m2": round(area / 1e6, 6)})
    return sin_conformidad(ch, "Falta Pu_min en algun segmento de conjunto.otros: con traccion axial neta su "
                           "alfa_c baja (ACI 318-25 11.5.4.4, p. 184)." if sin_axial else None)


# --- 18.10.2: refuerzo distribuido -------------------------------------------------

def _alfas(v, k):
    """alfa_c para los umbrales: (exigente, favorable). Sin Pu_min, la exigente supone que no aporta."""
    alfa = _alfa(v, k, k["razon_vn"])
    return (0.0 if v["Pu_min"] is None else alfa), alfa


def _umbrales(v, k):
    """Cortante bajo el cual no se exige refuerzo por resistencia: (lectura exigente, favorable), en N."""
    exigente, favorable = _alfas(v, k)
    return (mc.esfuerzo_cortante(0.042 * 0.60 * exigente, v["lambda"], v["fc"], k["acv"]),
            mc.esfuerzo_cortante(0.5 * 0.75 * favorable, v["lambda"], v["fc"], k["acv"]))


def _cuantias(v, k, ve):
    filas = []
    clausula = REMISION + ACI + "18.10.2.1, p. 347"
    nombre = "Cuantia longitudinal distribuida"
    sin_barra = MOTIVO_SIN_BARRA if v["db"] is None else None
    filas.append(faltan(v, nombre, "", clausula, "rho_l") or
                 sin_conformidad(fila(nombre, 0.0025, v["rho_l"], "", clausula, **_origen(v, "l")), sin_barra))
    if k["razon_segmento"] <= 2.0 or k["razon_muro"] <= 2.0:
        nombre, cl = "Cuantia longitudinal no menor que la transversal", REMISION + ACI + "18.10.4.3, p. 354"
        filas.append(faltan(v, nombre, "", cl, "rho_l", "rho_t") or fila(nombre, v["rho_t"], v["rho_l"], "", cl))
    nombre = "Cuantia transversal distribuida"
    clausula += "; Tabla 11.6.1, p. 185; CDCRD T5 5.11.13.1, p. 422"
    falta = faltan(v, nombre, "", clausula, "rho_t")
    if falta:
        return filas + [falta]
    (alfa_exigente, alfa), db = _alfas(v, k), v["db"]
    # Sin cortante de diseno o sin diametro, la lectura exigente no admite la reduccion.
    exigente = 0.0025 if ve is None or db is None else mc.rho_t_minima(
        ve, v["lambda"], v["fc"], k["acv"], alfa_exigente, 0.60, 0.042, db * 1000.0, v["fy"])
    favorable = mc.rho_t_minima(0.0 if ve is None else ve, v["lambda"], v["fc"], k["acv"], alfa, 0.75, 0.5,
                                0.0 if db is None else db * 1000.0, v["fy"])
    filas.append(sin_conformidad(dos_lecturas(fila(nombre, exigente, v["rho_t"], "", clausula, **_origen(v, "t")),
                                              fila(nombre, favorable, v["rho_t"], "", clausula), MOTIVO_UMBRAL),
                                 sin_barra))
    return filas


def _origen(v, sentido):
    """De donde sale la cuantia de la fila: calculada con barra, separacion, capas y espesor, o declarada."""
    calculada = v["rho_%s_calc" % sentido]
    if calculada is None:
        return {}
    if v["rho_%s_dato" % sentido] is None:
        return {"origen": "calculada con la barra, la separacion, las capas y el espesor"}
    return {"origen": "declarada", "calculada": round(calculada, 6)}


def _separaciones(v, k, ve):
    """450 mm (18.10.2.1) y 3 bw; lw/3 y lw/5 si el cortante exige refuerzo (11.7.2.1 y 11.7.3.1, p. 185-186)."""
    filas = []
    exigente, favorable = _umbrales(v, k)
    base = min(0.45, 3.0 * v["bw"])
    for clave, nombre, fraccion, cod in (("s_l", "Separacion del refuerzo longitudinal", 3.0, "5.11.14.2.1"),
                                         ("s_t", "Separacion del refuerzo transversal", 5.0, "5.11.14.3.1")):
        clausula = (REMISION + ACI + "18.10.2.1, p. 347; 11.7.2.1 y 11.7.3.1, p. 185-186; CDCRD T5 "
                    + cod + ", p. 423")
        falta = faltan(v, nombre, "m", clausula, clave)
        if falta:
            filas.append(falta)
            continue
        corto = min(base, v["lw"] / fraccion)
        # Sin cortante de diseno, la lectura exigente supone que el refuerzo si se exige.
        estricto = corto if ve is None or ve > exigente else base
        amplio = corto if ve is not None and ve > favorable else base
        filas.append(dos_lecturas(fila(nombre, v[clave], estricto, "m", clausula),
                                  fila(nombre, v[clave], amplio, "m", clausula), MOTIVO_UMBRAL))
    return filas


def _capas(v, k, ve):
    nombre = "Capas de refuerzo"
    clausula = (REMISION + ACI + "18.10.2.2, p. 347; 11.7.2.3, p. 185; CDCRD T5 5.11.14.2.3, p. 423")
    falta = faltan(v, nombre, "capas", clausula, "capas")
    if falta:
        return falta
    fijo = not mc.no_mayor(k["bw"], 250.0) or k["razon_muro"] >= 2.0
    por_cortante = ve is not None and not mc.no_mayor(ve, mc.esfuerzo_cortante(0.17, v["lambda"], v["fc"], k["acv"]))
    exigente = 2 if fijo or por_cortante or ve is None else 1
    favorable = 2 if fijo or por_cortante else 1
    return dos_lecturas(fila(nombre, exigente, v["capas"], "capas", clausula),
                        fila(nombre, favorable, v["capas"], "capas", clausula),
                        "Sin cortante de diseno no se sabe si Vu supera 0.17 lambda raiz(f'c) Acv.")


def _extremos(v, k):
    """18.10.2.4(a), p. 350: muros con hw/lw >= 2, continuos y con una sola seccion critica."""
    if k["razon_vn"] < 2.0 or v["continuo_base_a_tope"] is False or v["seccion_critica_unica"] is False:
        return None
    nombre, clausula = "Refuerzo longitudinal en los extremos", REMISION + ACI + "18.10.2.4(a), p. 350"
    return faltan(v, nombre, "", clausula, "rho_extremo") or fila(
        nombre, mc.rho_extremo_minima(v["fc"], v["fy"]), v["rho_extremo"], "", clausula)


def refuerzo(v, k, ve):
    """Filas de 18.10.2: cuantias, separaciones, capas y refuerzo en los extremos."""
    filas = _cuantias(v, k, ve) + _separaciones(v, k, ve) + [_capas(v, k, ve), _extremos(v, k)]
    return [f for f in filas if f is not None]
