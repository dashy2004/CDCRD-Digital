# -*- coding: utf-8 -*-
"""verificacion_muro_especial: segmento vertical de muro estructural especial vaciado en sitio.

CDCRD T5 5.15.7.1 (p. 479, Tomo 1) remite entero a ACI 318-25 18.10. Las paginas de
ACI son las impresas de la edicion SI; las del Codigo, las del PDF del Tomo 1, como en
el resto del repositorio (la impresa es 6 menos). Existe porque el programa de analisis
entrega fuerzas y acero, pero no cierra la amplificacion del cortante, los topes,
la necesidad de elemento de borde ni su detallado.

Alcance: muro rectangular o con alas (L, T, C, I en la direccion del alma), con o sin
elementos de borde. Revisa
  1. cota de la seccion critica: las fuerzas se toman donde arranca el muro;
  2. cuantias minimas, separaciones y capas (18.10.2), con la cuantia calculada de las barras;
  3. cortante de diseno: solo se amplifica la parte sismica VuEh (18.10.3);
  4. resistencia al cortante y sus topes, con alfa_sh si hay ala en los dos extremos (18.10.4);
  5. flexocompresion por franjas en los dos sentidos del momento (18.10.5, 22.2 y 22.4);
  6. necesidad de elemento de borde en cada extremo (18.10.6.2, 18.10.6.3);
  7. geometria y refuerzo transversal del elemento (18.10.6.4), o 18.10.6.5 si no hace falta.
Vigas de acople, machones y prefabricados quedan fuera: INCOMPLETO con el motivo.

Unidades: kN, kN m, m, MPa y mm2; cuantias como razon (0.0025), no en porcentaje.

Uso:
    python verificacion_muro_especial.py entrada.json [-o salida.json]
    python verificacion_muro_especial.py --test

Entrada (JSON); ejemplos en ejemplos/muro_especial.json y ejemplos/muro_especial_ala.json:
  alcance          vaciado_en_sitio, seccion_rectangular, vigas_de_acople,
                   continuo_base_a_tope, seccion_critica_unica: true, false o null.
                   Con seccion_rectangular = false se declara seccion.ala_1 o ala_2.
  muro             lw (de cara a cara, con las alas dentro), bw, hw del segmento (su altura
                   libre; en un muro sin aberturas, la total). hw_muro y lw_muro, del muro
                   entero si el segmento esta entre aberturas. hwcs: altura sobre la seccion
                   critica. hn: altura de la estructura, en METROS. hu: altura sin apoyo
                   lateral. cota_arranque: cota donde arranca el muro (cara de la cimentacion).
  materiales       fc, fy, fyt; lambda (1.0 si falta).
  refuerzo         s_l, s_t, capas y db (o db_l vertical y db_t horizontal): con el espesor dan
                   la cuantia. rho_l y rho_t son opcionales y se contrastan con la calculada.
                   rho_extremo (cuantia en 0.15 lw desde cada extremo).
  seccion          ala_1 y ala_2 (extremo 1 en x = 0, extremo 2 en x = lw): espesor, vuelo_a y
                   vuelo_b desde cada cara del alma, alma_vecina_a/b (distancia libre al alma del
                   muro vecino) o sin_alma_vecina_a/b = true, y rho_l o db_l, s_l, capas.
                   concentrado: [{x, As_mm2}], acero concentrado a x del extremo 1, ademas del
                   repartido; lista vacia si no lo hay.
  cortante         analisis "lineal" o "no_lineal". Lineal: VuEh (parte sismica
                   horizontal) y Vu_no_sismico (el resto de la combinacion). Opcionales:
                   omega_v (Mpr/Mu) con fuente_omega_v, u omega_0 (2.5 o mas: tabla de
                   sistemas de CDCRD T2). No lineal: Ve_no_lineal con fuente_Ve.
                   Vn_menor_que_cortante_de_Mn: true, false (con fuente_Mn) o null; si las
                   combinaciones traen su parte sismica se calcula y el dato solo se contrasta.
                   conjunto: {Ve_total, otros: [{id, lw, bw, hw, rho_t, Pu_min}]}, los demas
                   segmentos que comparten la fuerza; Ve_total ya amplificado.
  seccion_critica  cota donde se tomaron las fuerzas; Mu, Vu, Pu de la combinacion con sismo
                   que gobierna (compresion +); Vu va sin amplificar. Pu: el axial mayor;
                   Pu_min: el menor (negativo en traccion). Mu se aplica en los dos sentidos.
                   combinaciones: [{id, Pu, Mu}] con signo: Mu positivo comprime el extremo 1.
                   Si se declaran, la flexocompresion sale solo de ellas: traen los dos signos
                   y envuelven Mu, Pu y Pu_min. x_referencia_momentos: eje (m desde el extremo
                   1) en que vienen dados los momentos; se trasladan al centroide con cada Pu.
                   En cada combinacion, juntos o ninguno: Mu_Eh y Pu_Eh (parte sismica horizontal
                   del momento y del axial, con su signo en esa combinacion), Vu (cortante total)
                   y Vu_Eh (su parte sismica); Vu positivo acompana a Mu positivo. Con ellos se
                   calcula el cortante asociado a Mn; sin ellos, no.
  nivel            solo para revisar una seccion por encima de la critica: cota, Mu, Vu, Pu,
                   Pu_min del nivel, elemento_especial_en_seccion_critica y fuente. Entonces
                   muro, refuerzo y cortante son los del nivel.
  borde            metodo "desplazamiento" o "esfuerzo"; delta_u; c con fuente_c (se contrasta
                   con el calculado), o armado_para_c {As_extremo_mm2, d_extremo}.
                   elemento {l_be, b, bc1, bc2, s, hx, db_long, Ash1_mm2, Ash2_mm2,
                   extension_vertical, ancho_en_ala}: bc1 es el nucleo a lo largo del muro y
                   bc2 en el espesor; Ash1 son las ramas que cruzan bc1 y Ash2 las que cruzan bc2.
                   sin_elemento {ganchos_o_estribos_U, rho_borde, s_borde, db_long, hx,
                   zona_critica, longitud_estribada}. Si los extremos difieren:
                   extremo_1 {elemento, sin_elemento} y extremo_2 {...}.
  flexocompresion  dc (demanda/capacidad) y fuente: dato externo. Con el acero declarado
                   solo se contrasta; sin el, es lo unico que hay.

null o ausente significa desconocido: el chequeo queda INCOMPLETO, nunca CUMPLE. Una
clave mal escrita, un numero en texto o fuera de rango deja toda la salida INCOMPLETO.
Tambien un dato que se contradice con los demas (muro_especial_coherencia.py).

Donde dos lecturas no coinciden no se elige: si el resultado depende de ellas queda
INCOMPLETO y la fila trae `lectura_favorable`. Ocurre con phi de cortante (ACI 318-25
21.2.4.1 frente a CDCRD T5 5.5.5.1), con phi de flexocompresion (ACI 318-25 Tabla 21.2.2
y 21.2.2.3 frente a CDCRD T5 Tabla 21) y con el umbral de cortante bajo (ACI 318-25
11.6.1: 0.5; CDCRD T5 5.11.13.1: 0.042).
"""

import json
import sys

import muro_especial_calculo as calculo
import muro_especial_cortante_mn as cortante_mn
import muro_especial_demandas as demandas
import muro_especial_flexion as flexion
import muro_especial_seccion as seccion
from muro_especial_chequeos import (ACI, REMISION, cortante_critico, cortante_diseno, fila, geometria, incompleto,
                                    refuerzo, resistencia)
from muro_especial_coherencia import bordes, cuantias_holgadas
from muro_especial_entrada import EntradaInvalida, leer
from muro_especial_entrada_seccion import TOLERANCIA_COTA
from muro_especial_extremos import borde

NO_COMPRUEBA = [
    "Desarrollo, empalmes y corte de barras (18.10.2.3) y extension del refuerzo de los extremos (18.10.2.4(b) y (c)).",
    "Estribos traslapados y largo de sus ramas (18.10.6.4(f)), concreto del entrepiso (h), grapas del alma (i), "
    "anclaje en el apoyo (j) y anclaje del refuerzo horizontal (k).",
    "Confinamiento (18.10.6.4(g)) de un elemento de borde que abarca ala y alma.",
    "Altura hasta la que sigue el elemento de borde por esfuerzo: hasta que la compresion baje de 0.15 f'c (18.10.6.3).",
    "El ala como muro en su propia direccion: su cortante, su refuerzo y sus bordes se revisan aparte.",
    "Flexion biaxial y sismo en direcciones ortogonales combinadas (R18.10.6.4): el momento actua en el plano del alma.",
    "omega_v = Mpr/Mu (18.10.3.3.3): se acepta declarado con su fuente o se usa la tabla; no se calcula Mpr.",
    "Vigas de acople (18.10.7), machones (18.10.8), muros acoplados ductiles (18.10.9), juntas de construccion "
    "(18.10.10), muros discontinuos (18.10.11) y prefabricados (18.11).",
    "Limite de altura del sistema estructural (CDCRD T2, tabla de sistemas), esbeltez y cortante fuera del plano.",
]


def _alcance(v, k):
    """Motivos por los que el muro cae fuera de lo que este guion revisa (Tabla R18.10.1, p. 346)."""
    motivos = []
    con_ala = any(a is not None for a in v["alas"].values())
    for clave, fuera, texto in (
            ("vaciado_en_sitio", False, "muro prefabricado: rige ademas 18.11"),
            ("vigas_de_acople", True, "muro con vigas de acople: faltan 18.10.7 y 18.10.9")):
        if v[clave] is None:
            motivos.append("declare alcance." + clave)
        elif v[clave] is fuera:
            motivos.append(texto)
    if v["seccion_rectangular"] is None:
        motivos.append("declare alcance.seccion_rectangular")
    elif v["seccion_rectangular"] is False and not con_ala:
        motivos.append("muro con alas o de seccion no rectangular: declare seccion.ala_1 o seccion.ala_2 para el "
                       "ancho efectivo (18.10.5.2)")
    for numero, elemento, _ in bordes(v):
        ala = None if numero is None else v["alas"][numero]
        if elemento is not None and elemento["b"] is not None and ala is None and \
                not calculo.no_mayor(elemento["b"], v["bw"]):
            motivos.append("borde.elemento.b es mayor que bw: es un muro con bulbos; declarelo como ala")
    if k["razon_segmento"] >= 2.0 and calculo.no_mayor(v["lw"] / v["bw"], 6.0):
        motivos.append("hw/lw = %.3g >= 2 y lw/bw = %.3g <= 6: es un machon de muro y rige 18.10.8"
                       % (k["razon_segmento"], v["lw"] / v["bw"]))
    return motivos


def _cota(v):
    """Las fuerzas de la seccion critica se toman donde arranca el muro, no en la planta de encima."""
    nombre = "Cota de la seccion critica"
    clausula = REMISION + ACI + "capitulo 2 (hwcs), p. 21; 18.10.6.2 y R18.10.6.2, p. 356; Fig. R18.10.3.3, p. 352"
    arranque, cota = v["cota_arranque"], v["cota_critica"]
    if arranque is None or cota is None:
        return incompleto(nombre, cota, arranque, "m", clausula, "Declare muro.cota_arranque (donde arranca el muro: "
                          "la cara de la cimentacion) y seccion_critica.cota (donde se tomaron Mu, Vu y Pu).")
    if not calculo.no_mayor(abs(cota - arranque), TOLERANCIA_COTA):
        return incompleto(nombre, cota, arranque, "m", clausula, "Mu, Vu y Pu se tomaron en la cota %g m y el muro "
                          "arranca en %g m: no es la seccion critica. Tome las fuerzas en el arranque; para revisar "
                          "ademas una seccion mas alta, declare `nivel`." % (cota, arranque))
    return {"chequeo": nombre, "demanda": cota, "capacidad": arranque, "unidad": "m", "ratio": None,
            "estado": "CUMPLE", "clausula": clausula}


def _alfa_sh(k, m):
    """18.10.4.4, p. 354: con ala en los dos extremos, la de menor bcf tcf; con una sola o sin ala, 1.0."""
    if m["alas"][1] is None or m["alas"][2] is None:
        return 1.0
    ala = min(m["alas"].values(), key=lambda a: a["vuelo"] * a["tf"])
    return seccion.alfa_sh(k["bw"], ala["vuelo"], ala["tf"], k["acv"])


def _materiales(v):
    """CDCRD T5 5.3.6, Tabla 1, p. 312: 21 MPa, y 35 MPa en muros especiales con acero grado 690."""
    minimo = 35.0 if max(v["fy"], v["fyt"]) > 550.0 else 21.0
    return fila("Resistencia minima del concreto", minimo, v["fc"], "MPa", "CDCRD T5 5.3.6, Tabla 1, p. 312")


def _avisos(v, k, d):
    avisos = []
    if v["fc"] > calculo.FC_MAX_CORTANTE:
        avisos.append("f'c supera 85 MPa: en cortante se usa raiz(85) (ACI 318-25 18.10.4.1, p. 354).")
    if v["Pu_min"] is not None and v["Pu_min"] < 0:
        avisos.append("Traccion axial neta: alfa_c se reduce con 0.17 (1 + Nu/(3.5 Ag)). La edicion SI de ACI "
                      "318-25 imprime 2 en vez de 0.17 en la Ec. 11.5.4.4 (p. 184); CDCRD T5 5.11.12.6.4 (p. 421) "
                      "da 0.17.")
    if d["hn_pies"] is not None and d["omega_dinamico"] > 1.0:
        avisos.append("La amplificacion dinamica usa hn en pies (%.2f), como pide ACI 318-25 tambien en la "
                      "edicion SI (Tabla 18.10.3.3.3, p. 352; capitulo 2, p. 21)." % d["hn_pies"])
    if v["conjunto"] is None:
        avisos.append("Sin cortante.conjunto, el tope de Vn es 0.66 raiz(f'c) Acv, el de un muro que resiste "
                      "solo (ACI 318-25 18.10.4.4, p. 354; CDCRD T5 5.11.12.6.2, p. 421).")
    if v["metodo"] == "desplazamiento" and v["nivel"] is None:
        avisos.append("La Ec. 18.10.6.2b sale impresa con un signo menos de mas; se usa "
                      "(1/100)(4 - (1/50)(lw/b)(c/b) - Ve/(0.66 raiz(f'c) Acv)), como en ACI 318-19 y en R18.10.6.2.")
    if v["nivel"] is not None:
        avisos.append("Se revisa la seccion de la cota %g m, %g m sobre el arranque: muro, refuerzo, cortante y "
                      "fuerzas son los de ese nivel. La seccion critica se revisa aparte, sin `nivel`."
                      % (v["nivel"]["cota"], v["nivel"]["altura"]))
    for clave in ("aviso_mn", "aviso_contraste"):
        if d.get(clave):
            avisos.append(d[clave])
    return avisos + cuantias_holgadas(v)


def _cerrar(r):
    estados = [c["estado"] for c in r["chequeos"]]
    ratios = [c["ratio"] for c in r["chequeos"] if c["ratio"] is not None]
    estado = "NO CUMPLE" if "NO CUMPLE" in estados else "INCOMPLETO" if "INCOMPLETO" in estados else "CUMPLE"
    r["veredicto"] = estado
    r["resumen"] = {"estado": estado, "cumple_todo": estado == "CUMPLE", "ratio_maximo": max(ratios) if ratios else None}
    return r


def _solo(e, nombre, motivo):
    ident = e.get("id", "muro") if isinstance(e, dict) else "muro"
    return _cerrar({"id": ident, "avisos": [], "no_comprueba": NO_COMPRUEBA, "chequeos": [
        incompleto(nombre, None, None, "", "CDCRD T5 5.15.7.1, p. 479; ACI 318-25 (SI) 18.10.1 y Tabla R18.10.1, "
                   "p. 346-347", motivo)]})


def _redondeo(valor, cifras=6):
    return None if valor is None else round(valor, cifras)


def verificar(e):
    try:
        v = leer(e)
    except EntradaInvalida as exc:
        return _solo(e, "Entrada", "Entrada malformada: " + str(exc))
    k = geometria(v)
    fuera = _alcance(v, k)
    if fuera:
        return _solo(e, "Alcance", "Fuera del alcance de este guion: " + "; ".join(fuera) + ".")

    m = flexion.modelo(v, k)
    flex = flexion.resolver(v, k, m)
    k["alfa_sh"] = _alfa_sh(k, m)
    d, sin_cortante = cortante_diseno(v, k)
    de_mn = flexion.cortante_de_mn(v, k, m, flex)
    d.update(v_de_mn=de_mn["v"], v_de_mn_contraste=de_mn["v_contraste"], motivo_mn=de_mn["motivo"],
             contraste_fallido=de_mn["contraste_fallido"], no_concluyente=de_mn["no_concluyente"])
    chequeos = [_materiales(v), _cota(v)] + refuerzo(v, k, d["ve"])
    for pendiente in (sin_cortante, cortante_critico(v, d["ve"])):
        if pendiente:
            chequeos.append(pendiente)
    chequeos += resistencia(v, k, d)
    avisos = demandas.avisos(v, m) + cortante_mn.avisos_de_lambda(de_mn, d.get("vn"))
    datos_borde, filas_borde = borde(v, k, d["ve"], m, flex, avisos)
    chequeos += filas_borde + flexion.filas(v, m, flex, avisos)
    phis = d.get("phis", (None, None))
    r = {"id": e.get("id", "muro"),
         "geometria": {"lw": v["lw"], "bw": v["bw"], "Acv_m2": round(k["acv"] / 1e6, 6),
                       "hw_lw_segmento": round(k["razon_segmento"], 6), "hw_lw_muro": round(k["razon_muro"], 6),
                       "hwcs_lw": _redondeo(k["hwcs_lw"])},
         "cortante": {"omega_v": _redondeo(d["omega_v"]), "omega_dinamico": _redondeo(d["omega_dinamico"]),
                      "hn_pies": _redondeo(d["hn_pies"]), "factor": _redondeo(d["factor"]),
                      "origen_factor": d["origen_factor"],
                      "Ve_kN": None if d["ve"] is None else round(d["ve"] / 1000.0, 6),
                      "alfa_c": _redondeo(d.get("alfa_c")),
                      "Vn_kN": None if d.get("vn") is None else round(d["vn"] / 1000.0, 6),
                      "phi_exigente": phis[0], "phi_favorable": phis[1], "alfa_sh": round(k["alfa_sh"], 6),
                      **cortante_mn.salida(de_mn)},
         "refuerzo": {"rho_l": _redondeo(v["rho_l"]), "rho_t": _redondeo(v["rho_t"]),
                      "rho_l_calculada": _redondeo(v["rho_l_calc"]), "rho_t_calculada": _redondeo(v["rho_t_calc"])},
         "seccion": flexion.datos(v, k, m, flex),
         "borde": datos_borde, "chequeos": chequeos, "avisos": _avisos(v, k, d) + avisos, "no_comprueba": NO_COMPRUEBA}
    return _cerrar(r)


def _test():
    from pathlib import Path
    ejemplo = Path(__file__).resolve().parent / "ejemplos" / "muro_especial.json"
    with open(ejemplo, encoding="utf-8") as fh:
        e = json.load(fh)
    r = verificar(e)
    # hn = 30 m = 98.425 pies: 0.8 + 0.09 x 98.425^(1/3) = 1.215539; Ve = 1.5 x 1.215539 x 1500 = 2734.96 kN.
    assert abs(r["cortante"]["omega_dinamico"] - 1.215539) < 1e-6, r["cortante"]
    assert abs(r["cortante"]["Ve_kN"] - 2734.96) < 0.01, r["cortante"]
    # Vn = (0.17 x raiz(28) + 0.00344 x 420) x 1.8e6 N = 4219.84 kN.
    assert abs(r["cortante"]["Vn_kN"] - 4219.84) < 0.01, r["cortante"]
    assert r["borde"]["requiere_elemento_especial"] is True and r["veredicto"] == "CUMPLE", r["veredicto"]
    # Sin la relacion demanda/capacidad de flexocompresion no hay CUMPLE.
    sin_flexion = {clave: valor for clave, valor in e.items() if clave != "flexocompresion"}
    assert verificar(sin_flexion)["veredicto"] == "INCOMPLETO"
    # Un machon (hw/lw >= 2 y lw/bw <= 6) queda fuera.
    machon = dict(e, muro=dict(e["muro"], lw=1.5))
    assert verificar(machon)["veredicto"] == "INCOMPLETO"
    # Datos que se contradicen no aprueban: hn menor que hwcs bajaria la amplificacion dinamica.
    assert verificar(dict(e, muro=dict(e["muro"], hn=3.0)))["veredicto"] == "INCOMPLETO"
    # Mas cortante sismico: la resistencia no alcanza.
    fuerte = dict(e, cortante=dict(e["cortante"], VuEh=2000.0))
    assert verificar(fuerte)["veredicto"] == "NO CUMPLE"
    # Fuerzas tomadas en la planta baja y no en el arranque del muro: no es la seccion critica.
    arriba = dict(e, seccion_critica=dict(e["seccion_critica"], cota=0.0))
    assert verificar(arriba)["veredicto"] == "INCOMPLETO"
    # Muro en L: el eje neutro depende del extremo que se comprime. Con Pu = 7000 kN, 0.241 m con el ala
    # comprimida y 1.504 m con el ala traccionada; solo ese extremo pide elemento especial.
    with open(ejemplo.with_name("muro_especial_ala.json"), encoding="utf-8") as fh:
        ele = verificar(json.load(fh))
    extremos = ele["borde"]["extremos"]
    assert abs(extremos[0]["c_m"] - 0.24146) < 1e-5 and abs(extremos[1]["c_m"] - 1.504294) < 1e-5, extremos
    assert [x["requiere_elemento_especial"] for x in extremos] == [False, True] and ele["veredicto"] == "CUMPLE"
    print("autotest OK: hn en pies, Ve, Vn, elemento de borde, flexocompresion ausente, machon, hn incoherente, "
          "cortante excedido, cota de la seccion critica y muro en L")
    return 0


def main(argv):
    if "--test" in argv:
        return _test()
    if not argv:
        print(__doc__)
        return 2
    try:
        with open(argv[0], encoding="utf-8-sig") as fh:
            entrada = json.load(fh)
    except (OSError, ValueError) as exc:
        print("No se pudo leer la entrada: " + str(exc))
        return 2
    casos = entrada if isinstance(entrada, list) else [entrada]
    resultados = [verificar(caso) for caso in casos]
    txt = json.dumps(resultados[0] if len(resultados) == 1 else resultados, ensure_ascii=False, indent=2)
    if "-o" in argv:
        ruta = argv[argv.index("-o") + 1]
        with open(ruta, "w", encoding="utf-8") as fh:
            fh.write(txt + "\n")
        print("escrito: " + ruta)
    else:
        print(txt)
    return 0 if all(r["veredicto"] == "CUMPLE" for r in resultados) else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
