"""Limites de tension leidos de un archivo (ninguno va en el codigo) contra las tensiones del modelo.

El archivo trae por limite: id, punto, material, sentido, coeficiente, base, tope_MPa, combinacion y fuente.
Aqui solo esta que estado del modelo corresponde a cada id. Si falta un dato, el limite sale NO EVALUADO
y, cuando se puede, con la resistencia minima que haria falta.
"""
from __future__ import annotations

import math

import cables
from entradas import EntradaIncompleta
from nucleo import CUMPLE, NO_APLICA, NO_CUMPLE, NO_EVALUADO, num, valor, viga_interior

USO = {
    "T-C": "transferencia", "T-T1": "transferencia", "T-T2": "transferencia", "T-T3": "transferencia",
    "S-C1": "permanente", "S-C2": "servicio_I", "S-T1": "servicio_III", "S-T2": "servicio_III",
    "S-T3": "servicio_III", "F-C": "fatiga", "A-1": "gato", "A-2": "anclaje", "A-3": "secciones",
    "A-4": "cable_servicio",
}
PUNTOS = {"viga_inf": "Viga, fondo", "viga_sup": "Viga, arriba", "losa_sup": "Losa, arriba", "cable": "Cordón"}
HOLGURA_KPA = 1.0
SENTIDOS = ("traccion", "compresion")
REQUERIDAS = ("id", "nombre", "punto", "sentido", "coeficiente", "base")
CLAVES = set(REQUERIDAS) | {"material", "tope_MPa", "tope_AASHTO_MPa", "combinacion", "expresion", "fuente_U2", "datos",
                            "equivalente_AASHTO", "errata_probable", "estado", "excluye"}


def _es_numero(x) -> bool:
    return isinstance(x, (int, float)) and not isinstance(x, bool)


def validar_archivo(archivo: dict) -> None:
    """Un limite mal escrito no puede pasar por otro ni desaparecer: se rechaza el archivo entero."""
    limites = archivo.get("limites")
    if not isinstance(limites, list) or not limites:
        raise EntradaIncompleta("el archivo de límites no trae la lista «limites»")
    faltas, vistos = [], set()
    for n, lim in enumerate(limites, 1):
        ident = lim.get("id") or "número %d" % n
        faltas += ["%s: falta «%s»" % (ident, k) for k in REQUERIDAS if k not in lim]
        faltas += ["%s: clave desconocida «%s»" % (ident, k) for k in lim
                   if k not in CLAVES and not k.startswith(("_", "nota"))]
        if "sentido" in lim and lim["sentido"] not in SENTIDOS:
            faltas.append("%s: sentido «%s» (vale %s)" % (ident, lim["sentido"], " o ".join(SENTIDOS)))
        punto = lim.get("punto")
        if "punto" in lim and not (isinstance(punto, list) and punto and all(p in PUNTOS for p in punto)):
            faltas.append("%s: «punto» debe ser una lista de %s" % (ident, ", ".join(PUNTOS)))
        if lim.get("coeficiente") is not None and not _es_numero(lim["coeficiente"]):
            faltas.append("%s: «coeficiente» no es un número" % ident)
        tope = lim.get("tope_MPa")
        if tope is not None and not (_es_numero(tope) and tope > 0):
            faltas.append("%s: «tope_MPa» no es un número positivo" % ident)
        if ident in vistos:
            faltas.append("%s: id repetido" % ident)
        vistos.add(ident)
    if faltas:
        raise EntradaIncompleta("archivo de límites: " + "; ".join(faltas))


def fila(lim: dict, punto: str, veredicto: str, **extra) -> dict:
    base = dict(id=lim["id"], nombre=lim["nombre"], punto=punto, etapa="", viga=None, valor=None, limite=None,
                uso=None, veredicto=veredicto, motivo="", falla=[], criterio=lim.get("expresion", ""),
                fuente=lim.get("fuente_U2", ""), combinacion=lim.get("combinacion", ""))
    return {**base, **extra}


class Limites:
    def __init__(self, memoria, archivo: dict):
        self.mem, self.archivo = memoria, archivo
        self.dd = memoria.entradas
        self.res = memoria.d.get("resultados", {})
        self.etapas = memoria.caso_por_etapas()
        self.casos = memoria.casos()

    # ---- datos -----------------------------------------------------------
    def parametro(self, clave: str):
        dado = valor(self.dd, clave)
        return dado if dado is not None else (self.archivo.get("parametros") or {}).get(clave)

    def admisible(self, lim: dict, punto: str) -> tuple:
        """(limite en MPa o None, dato que falta)."""
        base, coef = lim.get("base"), lim.get("coeficiente")
        if base is None or coef is None:
            return None, ""
        fc = valor(self.dd, "fc_losa_MPa" if punto == "losa_sup" else "fc_viga_MPa")
        fci = valor(self.dd, "fci_MPa")
        datos = {
            "fci": (fci, "f'ci", lambda x: x), "sqrt_fci": (fci, "f'ci", math.sqrt),
            "fc": (fc, "f'c", lambda x: x), "sqrt_fc": (fc, "f'c", math.sqrt),
            "phiw_fc": (None if valor(self.dd, "phi_w") is None or fc is None else valor(self.dd, "phi_w") * fc,
                        "f'c y Φw", lambda x: x),
            "constante": (1.0, "", lambda x: x),
            "fpy": (self.parametro("fpy_MPa"), "fpy", lambda x: x),
            "fpu": (self.parametro("fpu_MPa"), "fpu", lambda x: x),
        }
        if base not in datos:
            return None, "una base «%s» que el generador no conoce" % base
        x, nombre, f = datos[base]
        if x is None:
            return None, nombre
        v = coef * f(x)
        return (min(v, lim["tope_MPa"]) if lim.get("tope_MPa") else v), ""

    def vigas(self) -> list:
        t = (self.res.get("tensiones") or {}).values()
        return sorted({int(v) for por_viga in t for v in por_viga})

    def completar(self, f: dict, presentes) -> dict:
        """Sin datos de alguna de las vigas que se leen no se puede decir CUMPLE."""
        n = self.mem.tablero.get("vigas")
        esperadas = set(self.vigas()) | set(range(1, viga_interior(n) + 1) if n else ())
        faltan = sorted(esperadas - set(presentes))
        if not faltan:
            return f
        aviso = "sin datos de las vigas " + ", ".join(str(v) for v in faltan)
        return {**f, "veredicto": NO_EVALUADO if f["veredicto"] == CUMPLE else f["veredicto"],
                "motivo": "; ".join(x for x in (f["motivo"], aviso) if x)}

    def nombre_etapa(self, i: int) -> str:
        for c in self.mem.d.get("casos", []):
            if c["nombre"] == self.etapas and c.get("etapas") and i < len(c["etapas"]):
                return c["etapas"][i]
        return "etapa %d" % (i + 1)

    # ---- hormigon --------------------------------------------------------
    def juzgar(self, lim: dict, punto: str, leidas: list, etapa: str = "") -> dict:
        """leidas: [(viga, tension kPa, etapa)]."""
        traccion = lim["sentido"] == "traccion"
        viga, s, etapa_peor = (max if traccion else min)(leidas, key=lambda x: x[1])
        etapa = etapa_peor or etapa
        mpa, falta = self.admisible(lim, punto)
        comun = dict(etapa=etapa, viga=viga, valor=s)
        if traccion and s <= HOLGURA_KPA:
            return fila(lim, punto, CUMPLE, motivo="no hay tracción", **comun)
        if mpa is None:
            motivo = "falta %s" % falta
            coef, tope = lim.get("coeficiente"), lim.get("tope_MPa")
            if lim.get("base") == "fci" and s < 0:
                motivo += "; haría falta f'ci ≥ %s MPa" % num(-s / 1000 / coef, 1)
            elif lim.get("base") == "sqrt_fci":
                if tope and s / 1000 > tope:
                    return fila(lim, punto, NO_CUMPLE, motivo="pasa del tope de %s MPa con cualquier f'ci" % num(tope, 2),
                                falla=sorted({v for v, x, _ in leidas if x / 1000 > tope}), **comun)
                motivo += "; haría falta f'ci ≥ %s MPa" % num((s / 1000 / coef) ** 2, 1)
            return fila(lim, punto, NO_EVALUADO, motivo=motivo, **comun)
        kpa = 1000 * mpa
        malas = sorted({v for v, x, _ in leidas if (x > kpa + HOLGURA_KPA if traccion else x < -kpa - HOLGURA_KPA)})
        limite = kpa if traccion else -kpa
        uso = None if not kpa else (s / kpa if traccion else -s / kpa)
        return fila(lim, punto, NO_CUMPLE if malas else CUMPLE, limite=limite, uso=uso, falla=malas, **comun)

    def leidas(self, caso: str, punto: str, sentido: str, indice_por_viga) -> list:
        salida = []
        for v in self.vigas():
            i = indice_por_viga(v)
            if i is False:
                continue
            s = self.mem.serie(caso, v, punto, sentido, i)
            if s is not None:
                salida.append((v, s, "" if i is None else self.nombre_etapa(i)))
        return salida

    def hormigon(self, lim: dict, uso: str) -> list:
        filas = []
        for punto in lim["punto"]:
            if uso == "transferencia":
                def paso(v):
                    i = self.mem.paso_transferencia(self.etapas, v)
                    return False if i is None else i
                leidas = self.leidas(self.etapas, punto, lim["sentido"], paso)
                caso = self.etapas
            elif uso == "permanente":
                leidas = self.leidas(self.etapas, punto, lim["sentido"], lambda v: None)
                caso = self.etapas
            else:
                caso = self.casos.get(uso)
                leidas = self.leidas(caso, punto, lim["sentido"], lambda v: None)
            if not leidas:
                filas.append(fila(lim, punto, NO_EVALUADO, motivo="el modelo leído no tiene esa tensión%s"
                                  % (" del caso %s" % caso if caso else "")))
                continue
            f = self.juzgar(lim, punto, leidas, "final" if uso == "permanente" else "")
            filas.append(self.completar(f, [v for v, _, _ in leidas]))
            if uso == "permanente" and punto != "losa_sup":
                filas.extend(self.intermedias(lim, punto))
        return filas

    def intermedias(self, lim: dict, punto: str) -> list:
        """Etapas entre la transferencia y la final: pretensado y permanentes a medio poner."""
        leidas, presentes, sin_tesado = [], [], []
        for v in self.vigas():
            t = self.mem.paso_transferencia(self.etapas, v)
            s = self.mem.tension(self.etapas, v, punto)
            if not s or not s.get("por_paso"):
                continue
            if t is None:
                sin_tesado.append(v)
                continue
            n = self.mem.etapas_esperadas()
            if len(s["por_paso"]) >= n:
                presentes.append(v)
            leidas += [(v, x, self.nombre_etapa(i)) for i, x in enumerate(s["por_paso"][:n - 1]) if i > t]
        if leidas:
            return [self.completar(self.juzgar(lim, punto, leidas), presentes)]
        if not sin_tesado:
            return []
        return [fila(lim, punto, NO_EVALUADO, etapa="intermedias", motivo="no se identificó la etapa de tesado en "
                     "las vigas " + ", ".join(str(v) for v in sin_tesado))]

    def fatiga(self, lim: dict) -> list:
        caso = self.casos.get("fatiga")
        if not caso:
            return [fila(lim, "viga_sup", NO_EVALUADO, motivo="el modelo no tiene caso de fatiga (%s)"
                         % lim.get("combinacion", ""))]
        filas = []
        nota = "el caso %s se toma ya multiplicado por 1.50 (Fatiga I): el generador no lo mayora" % caso
        for punto in lim["punto"]:
            leidas = []
            for v in self.vigas():
                viva = self.mem.serie(caso, v, punto, "compresion")
                perm = self.mem.serie(self.etapas, v, punto, "compresion")
                if viva is not None and perm is not None:
                    leidas.append((v, viva + 0.5 * perm, ""))
            if not leidas:
                filas.append(fila(lim, punto, NO_EVALUADO, motivo="el caso %s no tiene esa tensión" % caso))
                continue
            f = self.completar(self.juzgar(lim, punto, leidas), [v for v, _, _ in leidas])
            filas.append({**f, "motivo": "; ".join(x for x in (f["motivo"], nota) if x)})
        return filas

    # ---- acero -----------------------------------------------------------
    def relacion_modulos(self):
        mats, viga = self.mem.d.get("materiales", {}), self.mem.viga.get("material")
        ec, ep = (mats.get(viga) or {}).get("E"), valor(self.dd, "Ep_MPa")
        return None if not (ec and ep) else ep * 1000 / ec

    def tensiones_cordon(self, donde: str) -> tuple:
        """[(viga, kPa)] de cada tendon en el gato, el anclaje o las demas secciones; o (None, motivo)."""
        tendones = self.mem.d.get("tendones") or []
        if not tendones:
            return None, "el modelo no tiene tendones"
        if donde == "gato":
            return [(t["viga"], t["tension_gato"]) for t in tendones], ""
        n, luz = self.relacion_modulos(), self.mem.L
        if not (n and luz and self.mem.props):
            return None, "faltan Ep, el E del hormigón, la viga I o una luz única para el acortamiento"
        salida = []
        for viga in sorted({t["viga"] for t in tendones}):
            suyos = cables.utiles(tendones, viga)
            if not suyos:
                return None, "tendones sin trazado o tesados por los dos extremos"
            for i in (range(1) if donde == "anclaje" else range(1, 21)):
                for t in suyos:
                    s = i * luz / 20
                    x = s if t["tesado"] == "inicio" else luz - s
                    k = cables.acortamiento(suyos, x, luz, self.mem.props, n)
                    salida.append((viga, cables.friccion(t, x, luz) / t["area"] / (1 + k)))
        return salida, ""

    def acero(self, lim: dict, uso: str) -> list:
        if uso == "cable_servicio":
            dado = valor(self.dd, "sigma_cable_servicio_MPa")
            if dado is None:
                return [fila(lim, "cable", NO_EVALUADO, motivo="falta la tensión del cordón en servicio, que pide "
                             "pérdidas diferidas (sigma_cable_servicio_MPa)")]
            leidas, motivo, nota = [(None, 1000 * dado)], "", "valor declarado: %s" % \
                self.dd["sigma_cable_servicio_MPa"]["fuente"]
        else:
            leidas, motivo = self.tensiones_cordon(uso)
            nota = {"gato": "tensión de gato del modelo",
                    "anclaje": "gato menos acortamiento simultáneo, sin descontar cuña",
                    "secciones": "fricción y acortamiento simultáneo, sin descontar cuña"}[uso]
        if leidas is None:
            return [fila(lim, "cable", NO_EVALUADO, motivo=motivo)]
        mpa, falta = self.admisible(lim, "cable")
        viga, s = max(leidas, key=lambda x: x[1])
        if mpa is None:
            return [fila(lim, "cable", NO_EVALUADO, viga=viga, valor=s, motivo="falta %s" % falta)]
        malas = sorted({v for v, x in leidas if v is not None and x > 1000 * mpa + HOLGURA_KPA})
        f = fila(lim, "cable", NO_CUMPLE if s > 1000 * mpa + HOLGURA_KPA else CUMPLE, viga=viga, valor=s,
                 limite=1000 * mpa, uso=s / (1000 * mpa), falla=malas, motivo=nota)
        return [f if uso == "cable_servicio" else self.completar(f, [v for v, _ in leidas])]

    # ---- todos -----------------------------------------------------------
    def no_aplica(self, lim: dict) -> str:
        """Motivo por el que este limite no toca con los datos declarados; '' si toca."""
        iny, exp = valor(self.dd, "ductos_inyectados"), valor(self.dd, "exposicion")
        armada = valor(self.dd, "armadura_adherida_superior")
        if lim["id"] in ("T-T2", "T-T3") and (lim["id"] == "T-T3") != bool(armada):
            return "hay armadura adherida arriba" if armada else "no se declaró armadura adherida arriba"
        if lim["id"] in ("S-T1", "S-T2"):
            if iny is False:
                return "ductos sin inyectar"
            if exp is not None and exp != ("moderada" if lim["id"] == "S-T1" else "severa"):
                return "la exposición declarada es %s" % exp
        if lim["id"] == "S-T3" and iny is True:
            return "ductos inyectados"
        if lim.get("coeficiente") is None:
            return "la tabla no da valor"
        return ""

    def ausentes(self) -> list:
        """Los limites que el generador conoce y el archivo no trae: salen en la tabla, no desaparecen."""
        dados = {lim.get("id") for lim in self.archivo.get("limites") or []}
        filas = []
        for ident, uso in USO.items():
            if ident in dados:
                continue
            punto = "cable" if ident.startswith("A-") else "viga_inf"
            lim = {"id": ident, "nombre": "Límite ausente del archivo (%s)" % uso, "punto": [punto],
                   "coeficiente": 0}
            motivo = self.no_aplica(lim)
            filas.append(fila(lim, punto, NO_APLICA if motivo else NO_EVALUADO,
                              motivo=motivo or "el archivo de límites no trae este límite"))
        return filas

    def sin_peso(self, filas: list) -> list:
        """Con hormigon sin peso las tensiones leidas no valen para decir CUMPLE."""
        materiales = self.mem.materiales_sin_peso()
        if not materiales:
            return filas
        aviso = "material %s con peso cero o sin peso en el modelo" % ", ".join(materiales)
        return [f if f["punto"] == "cable" or f["veredicto"] == NO_APLICA else
                {**f, "veredicto": NO_EVALUADO if f["veredicto"] == CUMPLE else f["veredicto"],
                 "motivo": "; ".join(x for x in (f["motivo"], aviso) if x)} for f in filas]

    def evaluar(self) -> list:
        return self.sin_peso(self.evaluar_archivo()) + self.ausentes()

    def evaluar_archivo(self) -> list:
        filas = []
        for lim in self.archivo.get("limites") or []:
            uso = USO.get(lim.get("id"))
            punto = (lim.get("punto") or ["viga_inf"])[0]
            if uso is None:
                filas.append(fila(lim, punto, NO_EVALUADO, motivo="el generador no sabe qué estado le corresponde"))
                continue
            motivo = self.no_aplica(lim)
            if motivo:
                filas.append(fila(lim, punto, NO_APLICA, motivo=motivo))
                continue
            sin_elegir = [k for k in ("exposicion", "ductos_inyectados") if valor(self.dd, k) is None]
            if lim["id"].startswith("S-T") and sin_elegir:
                filas.append(fila(lim, punto, NO_EVALUADO, motivo="falta declarar %s" % " y ".join(sin_elegir)))
                continue
            if uso == "fatiga":
                filas.extend(self.fatiga(lim))
            elif uso in ("gato", "anclaje", "secciones", "cable_servicio"):
                filas.extend(self.acero(lim, uso))
            else:
                filas.extend(self.hormigon(lim, uso))
        return filas


def cambios(base: list, otra: list) -> list:
    """Filas cuyo veredicto cambia entre dos evaluaciones del mismo archivo: [(fila base, fila otra)]."""
    llave = lambda f: (f["id"], f["punto"], f["etapa"] == "final")                        # noqa: E731
    antes = {llave(f): f for f in base}
    despues = {llave(f): f for f in otra}
    vacia = {"veredicto": NO_APLICA, "limite": None, "falla": []}
    claves = list(antes) + [k for k in despues if k not in antes]
    return [(antes.get(k) or {**despues[k], **vacia}, despues.get(k) or {**antes[k], **vacia}) for k in claves
            if (antes.get(k) or vacia)["veredicto"] != (despues.get(k) or vacia)["veredicto"]
            or (antes.get(k) or vacia)["falla"] != (despues.get(k) or vacia)["falla"]]
