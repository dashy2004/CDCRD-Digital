# -*- coding: utf-8 -*-
"""Muro generico compartido por las pruebas de verificacion_muro_especial. No es de ningun proyecto."""
import sys
from copy import deepcopy
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import verificacion_muro_especial as vm

# Muro rectangular de 6.00 x 0.30 m y 30 m de altura (10 niveles de 3 m), f'c 28 y fy 420 MPa.
# Refuerzo distribuido: dos capas de barra de 12.7 mm (129 mm2) a 250 mm en cada direccion,
# rho = 2 x 129 / (300 x 250) = 0.00344.
BASE = {
    "id": "MURO GENERICO",
    "alcance": {"vaciado_en_sitio": True, "seccion_rectangular": True, "vigas_de_acople": False,
                "continuo_base_a_tope": True, "seccion_critica_unica": True},
    "muro": {"lw": 6.0, "bw": 0.30, "hw": 30.0, "hwcs": 30.0, "hn": 30.0, "hu": 2.7, "cota_arranque": -1.5},
    "materiales": {"fc": 28.0, "fy": 420.0, "fyt": 420.0},
    "refuerzo": {"rho_l": 0.00344, "rho_t": 0.00344, "s_l": 0.25, "s_t": 0.25, "capas": 2, "db": 0.0127,
                 "rho_extremo": 0.012},
    "cortante": {"analisis": "lineal", "VuEh": 1500.0, "Vu_no_sismico": 0.0,
                 "Vn_menor_que_cortante_de_Mn": False, "fuente_Mn": "diagrama de interaccion del ejemplo"},
    "seccion_critica": {"cota": -1.5, "Mu": 30000.0, "Vu": 1500.0, "Pu": 6000.0, "Pu_min": 2500.0},
    "borde": {"metodo": "desplazamiento", "delta_u": 0.30, "c": 1.20, "fuente_c": "dato del ejemplo",
              "elemento": {"l_be": 0.65, "b": 0.30, "bc1": 0.61, "bc2": 0.22, "s": 0.10, "hx": 0.20,
                           "db_long": 0.01905, "Ash1_mm2": 645.0, "Ash2_mm2": 258.0,
                           "extension_vertical": 6.0}},
    "flexocompresion": {"dc": 0.82, "fuente": "tabla de diseno de muros del programa de analisis"},
}


def con(base=BASE, **cambios):
    """Copia de `base` con `seccion__clave=valor`; con dos `__`, un nivel mas."""
    e = deepcopy(base)
    for ruta, valor in cambios.items():
        partes = ruta.split("__")
        destino = e
        for parte in partes[:-1]:
            destino = destino.setdefault(parte, {})
        destino[partes[-1]] = valor
    return e


def fila(resultado, nombre):
    """El chequeo cuyo nombre empieza por `nombre`."""
    return next(c for c in resultado["chequeos"] if c["chequeo"].startswith(nombre))


def filas(resultado, nombre):
    return [c for c in resultado["chequeos"] if c["chequeo"].startswith(nombre)]


def estado(entrada, nombre):
    return fila(vm.verificar(entrada), nombre)["estado"]


# Muro bajo y largo sin elemento especial de borde: 8.00 x 0.25 m y 6 m de altura.
BAJO = con(muro__lw=8.0, muro__bw=0.25, muro__hw=6.0, muro__hwcs=6.0, muro__hn=6.0,
           refuerzo__rho_l=0.0030, refuerzo__rho_t=0.0030, refuerzo__rho_extremo=None,
           cortante__VuEh=1200.0, seccion_critica__Mu=4000.0, seccion_critica__Vu=1200.0,
           seccion_critica__Pu=1500.0, seccion_critica__Pu_min=800.0,
           borde={"metodo": "esfuerzo", "c": 0.80, "fuente_c": "dato del ejemplo",
                  "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.004}})


def ejemplo(nombre):
    import json
    ruta = Path(__file__).resolve().parents[1] / "ejemplos" / nombre
    return json.loads(ruta.read_text(encoding="utf-8"))


# Muro en L: alma de 6.00 x 0.30 m con un ala de 2.50 m de vuelo en el extremo 1. Todo calculado:
# cuantias, flexocompresion en los dos sentidos, eje neutro de cada extremo y cortante asociado a Mn.
ELE = ejemplo("muro_especial_ala.json")

# El muro BASE revisado 12 m por encima del arranque (cota 10.5 m), ya fuera de la altura confinada:
# max(lw, Mu/(4 Vu)) = max(6, 30000/6000) = 6 m.
NIVEL = con(cortante__VuEh=1100.0,
            nivel={"cota": 10.5, "Mu": 15000.0, "Vu": 1100.0, "Pu": 4000.0, "Pu_min": 1800.0,
                   "elemento_especial_en_seccion_critica": True, "fuente": "revision de la seccion critica"},
            borde={"metodo": "desplazamiento", "delta_u": 0.30, "c": 1.20, "fuente_c": "dato del ejemplo",
                   "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.010, "s_borde": 0.15,
                                    "db_long": 0.01905, "hx": 0.30, "longitud_estribada": 0.65}})

def sin(base, *rutas):
    """Copia de `base` sin las claves dadas como `seccion__clave`."""
    e = deepcopy(base)
    for ruta in rutas:
        partes = ruta.split("__")
        destino = e
        for parte in partes[:-1]:
            destino = destino[parte]
        del destino[partes[-1]]
    return e


# Muro bajo en doble T por esfuerzo: el BAJO con un ala de 0.25 m y 1.00 m de vuelo a cada lado en los dos extremos.
# Sin cuantias declaradas, sin dato externo de flexocompresion y sin declarar nada del cortante de Mn.
_ALA = {"espesor": 0.25, "vuelo_a": 1.0, "vuelo_b": 1.0, "alma_vecina_a": 4.0, "sin_alma_vecina_b": True,
        "rho_l": 0.0030}
DOBLE_T = con(sin(BAJO, "refuerzo__rho_l", "refuerzo__rho_t", "refuerzo__rho_extremo", "flexocompresion",
                  "cortante__Vn_menor_que_cortante_de_Mn", "cortante__fuente_Mn"),
              alcance__seccion_rectangular=False,
              seccion={"ala_1": dict(_ALA), "ala_2": dict(_ALA), "concentrado": []},
              borde={"metodo": "esfuerzo", "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.0045}})

# Al doble T se le declaran las combinaciones con su parte sismica: todo el momento y el cortante son de sismo
# y el sismo no cambia el axial.
DOBLE_T = con(DOBLE_T, seccion_critica__combinaciones=[
    {"id": "Pu + E", "Pu": 1500.0, "Mu": 4000.0, "Mu_Eh": 4000.0, "Pu_Eh": 0.0, "Vu": 1200.0, "Vu_Eh": 1200.0},
    {"id": "Pu_min - E", "Pu": 800.0, "Mu": -4000.0, "Mu_Eh": -4000.0, "Pu_Eh": 0.0, "Vu": -1200.0, "Vu_Eh": -1200.0}])

def con_cortante(base, factor):
    """El mismo muro con todos sus cortantes multiplicados por `factor`."""
    e = con(base, cortante__VuEh=base["cortante"]["VuEh"] * factor,
            seccion_critica__Vu=base["seccion_critica"]["Vu"] * factor)
    for comb in e["seccion_critica"]["combinaciones"]:
        comb["Vu"], comb["Vu_Eh"] = comb["Vu"] * factor, comb["Vu_Eh"] * factor
    return e


# El muro en L con 1.15 veces mas cortante: Ve = 3145 kN cabe en 0.75 Vn = 3609 kN y no en 0.60 Vn = 2887 kN.
# Solo cumple si el cortante asociado a Mn se calcula y queda bajo Vn.
ELE_115 = con_cortante(ELE, 1.15)

XG_ELE = 5.5125 / 2.55           # centroide del muro en L, m desde el extremo 1


def en_otro_eje(base, x, xg=XG_ELE):
    """La misma entrada con los momentos dados en el eje x: Mu_ref = Mu - Pu e y Mu_Eh_ref = Mu_Eh - Pu_Eh e.

    seccion_critica.Mu pasa a ser el mayor |Mu| de las combinaciones en ese eje. Las fuerzas reales no cambian.
    """
    e, nuevo = xg - x, deepcopy(base)
    for comb in nuevo["seccion_critica"]["combinaciones"]:
        comb["Mu"] -= comb["Pu"] * e
        if "Mu_Eh" in comb:
            comb["Mu_Eh"] -= comb["Pu_Eh"] * e
    nuevo["seccion_critica"]["x_referencia_momentos"] = x
    nuevo["seccion_critica"]["Mu"] = max(abs(c["Mu"]) for c in nuevo["seccion_critica"]["combinaciones"])
    return nuevo


# El muro en L con los momentos dados en el centro de lw (x = 3.00 m), como los entrega un programa que
# no conoce el ancho efectivo: e = 2.161765 - 3.000 = -0.838235 m.
ELE_REF = en_otro_eje(ELE, 3.0)
