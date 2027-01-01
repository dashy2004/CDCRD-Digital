# -*- coding: utf-8 -*-
"""Cortante asociado al desarrollo de Mn del muro especial (ACI 318-25 SI 21.2.4.1, p. 435; CDCRD T5 5.5.5.1).

Cada combinacion con sismo que trae separadas su parte sismica (Mu_Eh, Pu_Eh, Vu_Eh) y su cortante total
(Vu) da un caso. Gravedad y sismo se llevan al centroide cada uno con su axial:

    M_g = (Mu - Mu_Eh) + (Pu - Pu_Eh) e        M_E = Mu_Eh + Pu_Eh e        e = x_centroide - x_referencia
    V_g = Vu - Vu_Eh                           V_E = Vu_Eh

Metodo de la norma: Mn con el axial total de la combinacion, fijo; lambda = (+-Mn - M_g)/M_E con el Mn del
sentido de M_E. Gobierna el mayor V. Contraste nuestro, no de norma: el axial tambien crece con lambda.
En los dos, V = |V_g| + lambda |V_E|: el cortante de gravedad se suma siempre, vaya o no contra el del sismo.
Es una decision nuestra, del lado seguro: un Vu mal declarado no puede bajar el resultado. Convenio: Mu positivo comprime el extremo 1, compresion positiva y Vu positivo es
el cortante que acompana a un Mu positivo; las partes sismicas llevan el signo que tienen en la combinacion.
Sin la separacion no se calcula nada: no hay Mn Vu/Mu. Unidades de la entrada: kN, kN m y m.
"""

import muro_especial_seccion as ms
from muro_especial_demandas import CONCORDANCIA

SISMO_CASI_NULO = 0.01               # M_E menor que esta fraccion de Mn: lambda no dice nada
SISMO_MAXIMO = 10.0                  # cordura: |M_E| de un caso no pasa de tantas veces el mayor |M| de todos
LAMBDA_ALTA = 3.0                    # criterio nuestro, no de norma: por encima se avisa; nada mas cambia
SEPARACION = ("Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh")
METODO = ("Axial de la combinacion fijo (ACI 318-25 21.2.4.1, p. 435; CDCRD T5 5.5.5.1, p. 344-345). El "
          "contraste, con el axial creciendo con el sismo, no es de norma. En los dos, V = |V_g| + lambda |V_E|: "
          "el cortante de gravedad se suma siempre, por decision nuestra y del lado seguro.")


def _vacio(motivo=None):
    return {"v": None, "v_contraste": None, "motivo": motivo, "no_concluyente": None, "contraste_fallido": None,
            "casos": []}


def _global(v, combinaciones, lista, e):
    """Contraste de la separacion con los demas datos, todos independientes del eje."""
    mayor = max(abs(d["Mu_centroide"]) for d in lista)
    for comb, demanda in zip(combinaciones, lista):
        m_e = comb["Mu_Eh"] + comb["Pu_Eh"] * e
        if abs(m_e) > SISMO_MAXIMO * mayor:
            return ("en %s el momento sismico en el centroide (%.1f kN m) pasa de %g veces el mayor momento de las "
                    "combinaciones (%.1f kN m): revise las unidades" % (demanda["origen"], m_e, SISMO_MAXIMO, mayor))
    # El sismo se invierte: el cortante sismico del muro esta entero en alguna combinacion de cada sentido
    # del momento sismico que tenga casos.
    por_sentido = {s: [abs(c["Vu_Eh"]) for c in combinaciones
                       if ((c["Mu_Eh"] + c["Pu_Eh"] * e) >= 0.0) == (s == 1)] for s in (1, 2)}
    totales = [abs(c["Vu"]) for c in combinaciones]
    contrastes = [("cortante.VuEh", "Vu_Eh con su signo", v["VuEh"], max(lista)) for lista in por_sentido.values() if lista]
    contrastes.append(("seccion_critica.Vu", "Vu", v["Vu"], max(totales)))
    for nombre, clave, dato, mayor in contrastes:
        if dato is not None and abs(mayor - dato) > CONCORDANCIA * max(mayor, dato):
            return "el mayor |%s| de las combinaciones (%g kN) no concuerda con %s (%g kN)" % (clave, mayor, nombre, dato)
    axiales = [c["Pu"] for c in combinaciones]
    rango = max(axiales) - min(axiales)
    for c in combinaciones:
        if abs(c["Pu_Eh"]) > rango * (1.0 + CONCORDANCIA):
            return ("Pu_Eh = %g kN pasa de la diferencia entre el mayor y el menor Pu de las combinaciones (%g kN): "
                    "con el sismo en los dos sentidos no puede" % (c["Pu_Eh"], rango))
    return None


def _caso(comb, demanda, e):
    """Partes de gravedad y de sismo en el centroide, o el motivo por el que el caso se contradice."""
    m_total = demanda["Mu_centroide"]
    m_e = comb["Mu_Eh"] + comb["Pu_Eh"] * e
    origen = demanda["origen"]
    if comb["Vu_Eh"] * m_e < 0.0:
        return None, "en %s Vu_Eh no lleva el signo de su momento sismico (positivo con Mu positivo)" % origen
    return {"origen": origen, "sentido": 1 if m_e >= 0.0 else 2, "Pu": comb["Pu"], "P_E": comb["Pu_Eh"],
            "M_g": m_total - m_e, "M_E": m_e, "V_g": comb["Vu"] - comb["Vu_Eh"], "V_E": comb["Vu_Eh"],
            "Mn": None, "lambda": None, "V": None, "lambda_contraste": None, "V_contraste": None,
            "gobierna": False}, None


def _resolver(caso, v, k, flex, vista):
    """Completa el caso con Mn, las dos lambda y los dos cortantes. Devuelve el motivo si con datos correctos
    no se puede calcular con sentido (no es un error de la entrada), o None."""
    signo = 1.0 if caso["sentido"] == 1 else -1.0
    nominal = flex["puntos"][caso["sentido"]][caso["Pu"] * 1000.0]["nominal"]
    if nominal is None:
        return "el axial no cabe en la curva nominal"
    m_g, m_e = signo * caso["M_g"] * 1e6, abs(caso["M_E"]) * 1e6
    caso["Mn"] = nominal["Mn"] / 1e6
    if m_e <= SISMO_CASI_NULO * abs(nominal["Mn"]):
        return "el momento sismico en el centroide (%.1f kN m) es casi nulo frente a Mn" % caso["M_E"]
    if nominal["Mn"] <= 0.0:
        return "Mn no es positivo en el sentido del sismo (%.1f kN m)" % caso["Mn"]
    caso["lambda"] = ms.lambda_axial_fijo(nominal["Mn"], m_g, m_e)
    if caso["lambda"] < 1.0:
        return "la combinacion ya supera Mn (lambda = %.3f < 1)" % caso["lambda"]
    caso["V"] = abs(caso["V_g"]) + caso["lambda"] * abs(caso["V_E"])
    if caso["P_E"] == 0.0:
        caso["lambda_contraste"] = caso["lambda"]
    else:
        piezas, barras, dt = vista(caso["sentido"])
        caso["lambda_contraste"] = ms.lambda_axial_creciente(
            piezas, barras, v["fc"], v["fy"], k["lw"], dt, nominal["c"], (caso["Pu"] - caso["P_E"]) * 1000.0,
            caso["P_E"] * 1000.0, m_g, m_e)
    if caso["lambda_contraste"] is not None:
        caso["V_contraste"] = abs(caso["V_g"]) + caso["lambda_contraste"] * abs(caso["V_E"])
    return None


def calcular(v, k, m, flex, vista):
    """Cortante asociado a Mn. `vista(sentido)` da (piezas, barras, dt) del sentido.

    Devuelve v y v_contraste (N, o None), motivo (la separacion se contradice: no se aprueba con ella),
    no_concluyente (datos correctos con los que algun caso no se puede calcular: phi = 0.60),
    contraste_fallido y los casos con sus dos valores.
    """
    combinaciones = v["combinaciones"]
    if flex is None or v["nivel"] is not None or combinaciones is None:
        return _vacio()
    con = [c for c in combinaciones if c["Vu_Eh"] is not None]
    if not con:
        return _vacio()
    if len(con) < len(combinaciones):
        return _vacio("unas combinaciones traen Mu_Eh, Pu_Eh, Vu y Vu_Eh y otras no: van en todas o en ninguna")
    partes = [_caso(comb, demanda, m["excentricidad"]) for comb, demanda in zip(combinaciones, m["demandas"])]
    motivo = _global(v, combinaciones, m["demandas"], m["excentricidad"]) or next((t for _, t in partes if t), None)
    if motivo:
        return _vacio(motivo)
    r = _vacio()
    r["casos"] = [caso for caso, _ in partes]
    pendientes = []
    for caso in r["casos"]:
        motivo = _resolver(caso, v, k, flex, vista)
        if motivo is None and caso["V_E"] == 0.0:
            return _vacio("en %s Vu_Eh es cero y su momento sismico no (%.1f kN m en el centroide)"
                          % (caso["origen"], caso["M_E"]))
        if motivo:
            caso["motivo"] = motivo
            pendientes.append("en %s, %s" % (caso["origen"], motivo))
    if pendientes:
        r["no_concluyente"] = "; ".join(pendientes)
    resueltos = [c for c in r["casos"] if c["V"] is not None]
    if resueltos:
        r["v"] = max(c["V"] for c in resueltos) * 1000.0
        r["contraste_fallido"] = any(c["V_contraste"] is None for c in resueltos)
        if not r["contraste_fallido"]:
            r["v_contraste"] = max(c["V_contraste"] for c in resueltos) * 1000.0
        for caso in resueltos:
            caso["gobierna"] = caso["V"] * 1000.0 == r["v"]
    return r


def _aviso(casos, clave_lambda, clave_v, encabezado):
    """Texto del aviso si el caso de mayor cortante de `clave_v` tiene lambda mayor que LAMBDA_ALTA; si no, None."""
    resueltos = [c for c in casos if c[clave_v] is not None]
    if not resueltos:
        return None
    mayor = max(resueltos, key=lambda c: c[clave_v])
    if mayor[clave_lambda] <= LAMBDA_ALTA:
        return None
    bajos = [c for c in resueltos if c[clave_lambda] <= LAMBDA_ALTA]
    if bajos:
        otro = max(bajos, key=lambda c: c[clave_v])
        resto = "Entre los casos con lambda <= %g el mayor es %.1f kN (%s)." % (LAMBDA_ALTA, otro[clave_v], otro["origen"])
    else:
        resto = "No hay ningun caso con lambda <= %g." % LAMBDA_ALTA
    return ("%s lo gobierna %s con lambda = %.2f, mayor que %g (criterio nuestro, no de norma), y V = %.1f kN. Su "
            "momento sismico en el plano del muro es pequeno (%.1f kN m en el centroide) y hay que multiplicarlo "
            "mucho para llegar a Mn: el valor es conservador y se mantiene. %s"
            % (encabezado, mayor["origen"], mayor[clave_lambda], LAMBDA_ALTA, mayor[clave_v], abs(mayor["M_E"]), resto))


def avisos_de_lambda(r, vn):
    """Aviso informativo, uno como mucho: no cambia V, phi, filas ni veredicto.

    Avisa del metodo de la norma si su caso que gobierna pasa de LAMBDA_ALTA. Si no, avisa del contraste
    cuando es el que decide phi (los dos cortantes caen a lados distintos de Vn, en N) y el suyo pasa.
    """
    texto = _aviso(r["casos"], "lambda", "V", "El cortante asociado a Mn")
    if texto is None and None not in (vn, r["v"], r["v_contraste"]) and (r["v_contraste"] > vn) != (r["v"] > vn):
        texto = _aviso(r["casos"], "lambda_contraste", "V_contraste", "El cortante asociado a Mn del contraste con el "
                       "axial creciente, que es el que decide phi,")
    return [] if texto is None else [texto]


def salida(r):
    """Claves del bloque `cortante` de la salida."""
    casos = [{clave: (round(valor, 6) if isinstance(valor, float) else valor) for clave, valor in (
        ("origen", c["origen"]), ("sentido", c["sentido"]), ("Pu_kN", c["Pu"]), ("Pu_Eh_kN", c["P_E"]),
        ("Mn_kNm", None if c["Mn"] is None else round(c["Mn"], 3)), ("M_g_centroide_kNm", round(c["M_g"], 3)),
        ("M_E_centroide_kNm", round(c["M_E"], 3)), ("V_g_kN", c["V_g"]), ("V_E_kN", c["V_E"]),
        ("lambda", c["lambda"]), ("V_kN", None if c["V"] is None else round(c["V"], 3)),
        ("lambda_contraste", c["lambda_contraste"]),
        ("V_contraste_kN", None if c["V_contraste"] is None else round(c["V_contraste"], 3)),
        ("gobierna", c["gobierna"]), ("motivo", c.get("motivo")))} for c in r["casos"]]
    return {"cortante_de_Mn_kN": None if r["v"] is None else round(r["v"] / 1000.0, 3),
            "cortante_de_Mn_contraste_kN": None if r["v_contraste"] is None else round(r["v_contraste"] / 1000.0, 3),
            "cortante_de_Mn_metodo": METODO if r["casos"] else None, "cortante_de_Mn_casos": casos}
