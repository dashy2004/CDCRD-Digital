"""Laminas de un puente de varios vanos sobre su eje."""
from __future__ import annotations

import math

from . import vistas_eje as ve
from .lienzo import cifra, estacion, nuevo_documento
from .obra import Obra
from .papel import ABAJO, AIRE, ARRIBA, CAJETIN, DER, IZQ, Papel, cajetin, completar, escalas
from .vistas import Vista

ESCALAS = (50, 75, 100, 125, 150, 200, 250, 300, 400, 500, 750, 1000)
ESCALAS_SECCION = (25, 50, 75, 100, 125, 150, 200)
UTIL = DER - IZQ - 10                       # mm de ancho para vistas
PISO = ABAJO + CAJETIN
ALTO_UTIL = ARRIBA - 6 - PISO - 2           # mm de alto para vistas con su titulo
SEPARA = 12.0                               # mm entre secciones


def _radio(k: float) -> str:
    return f"{1 / abs(k):.2f}" if abs(k) > 1e-9 else "INFINITO"


def _elementos(o: Obra) -> list[tuple]:
    a, b = o.soportes[0].estacion, o.soportes[-1].estacion
    filas = [("ELEMENTO", "ESTACIÓN INICIAL", "LONGITUD (m)", "RADIO (m)", "GIRO")]
    for t in o.eje.tramos:
        if t.s1 > a + 1e-6 and t.s0 < b - 1e-6:
            radio = {"tangente": "-", "arco": _radio(t.k0)}.get(t.tipo, f"{_radio(t.k0)} A {_radio(t.k1)}")
            filas.append((t.tipo.upper(), estacion(t.s0), f"{t.s1 - t.s0:.2f}", radio,
                          "-" if t.tipo == "tangente" else "DERECHA" if t.k0 + t.k1 > 0 else "IZQUIERDA"))
    return filas


def _replanteo(o: Obra) -> list[tuple]:
    filas = [("APOYO", "ESTACIÓN", "ESTE (m)", "NORTE (m)", "RASANTE (m)", "ACIMUT DEL EJE", "ESVIAJE", "ACIMUT DE LA LÍNEA")]
    for s in o.soportes:
        (este, norte), a = o.eje.punto(s.estacion), o.eje.acimut(s.estacion)
        filas.append((s.nombre, estacion(s.estacion), f"{este:.3f}", f"{norte:.3f}", f"{o.eje.cota(s.estacion):.3f}",
                      ve.acimut(a), ve.grados(s.giro), ve.acimut(a + s.giro + math.pi / 2)))
    return filas


def _generales(o: Obra) -> list[tuple]:
    t = o.tablero
    seps = sorted(b - a for a, b in zip(t.ejes, t.ejes[1:]))
    seps = seps[:1] if seps[-1] - seps[0] < 0.0005 else [seps[0], seps[-1]]
    clase = "T hormigonadas en sitio" if t.tipo == "vigas-t" else "I prefabricadas"
    filas = [("CONCEPTO", "VALOR"), ("Vanos", " + ".join(cifra(v) for v in o.luces) + " m"),
             ("Largo sobre el eje, entre estribos", f"{cifra(sum(o.luces))} m"), ("Ancho del tablero", f"{cifra(t.ancho)} m"),
             ("Ancho de calzada", f"{cifra(o.calzada)} m"),
             ("Vigas", f"{t.n} {clase}"), ("Separación entre ejes de viga", " a ".join(f"{s:.3f}" for s in seps) + " m"),
             ("Canto total en el eje de la viga", f"{cifra(t.canto)} m"), ("Espesor de la losa", f"{cifra(t.losa)} m")]
    return filas + ([("Cartela sobre la viga, en su eje", f"{cifra(t.cartela)} m")] if t.contorno else [])


def _fondos(o: Obra) -> list[tuple]:
    """Cota del fondo de cada viga y alto que queda hasta el asiento."""
    filas = [("APOYO", "ASIENTO", *(f"V-{i}" for i in range(1, o.tablero.n + 1)))]
    for s in o.soportes:
        cotas = [o.fondo(o.eje.cruce(s.estacion, s.giro, d)[0], d) for d in o.tablero.ejes]
        filas += [(s.nombre, f"{s.arriba:.3f}", *(f"{z:.3f}" for z in cotas)),
                  ("  ALTO LIBRE", "-", *(f"{z - s.arriba:.3f}" for z in cotas))]
    return filas


def _largos(o: Obra) -> list[tuple]:
    """Largo en planta de cada viga: el del eje, corregido por el giro del acimut."""
    filas = [("VANO", *(f"V-{i}" for i in range(1, o.tablero.n + 1)))]
    for k, (a, b) in enumerate(zip(o.soportes, o.soportes[1:]), 1):
        largos = []
        for d in o.tablero.ejes:
            sa, sb = (o.eje.cruce(s.estacion, s.giro, d)[0] for s in (a, b))
            largos.append(f"{sb - sa - d * (o.eje.acimut(sb) - o.eje.acimut(sa)):.3f}")
        filas.append((str(k), *largos))
    return filas


def _subestructura(o: Obra) -> list[tuple]:
    filas = [("APOYO", "TIPO", "LARGO (m)", "ANCHO (m)", "ALTO (m)", "COLUMNAS", "CORRIDO A LA DERECHA (m)")]
    for s in o.soportes:
        filas.append((s.nombre, s.tipo.upper(), cifra(s.largo), cifra(s.ancho), cifra(s.arriba - s.abajo), str(len(s.columnas) or "-"),
                      cifra(s.centro)))
    return filas


def _lamina_cuadros(doc, o: Obra, campos: dict, numero: str) -> None:
    h, x, vigas = Papel(doc, numero), IZQ + 5, (min(22.0, 180 / o.tablero.n),) * o.tablero.n
    y = h.tabla("REPLANTEO DE LAS LÍNEAS DE APOYO SOBRE EL EJE", x, ARRIBA - 8, (24, 28, 34, 36, 30, 36, 32, 44), _replanteo(o), "replanteo")
    y = h.tabla("ELEMENTOS DEL EJE EN EL PUENTE", x, y - 6, (32, 38, 32, 50, 32), _elementos(o), "elementos")
    y = h.tabla("PILAS Y ESTRIBOS", x, y - 6, (24, 26, 26, 26, 26, 26, 52), _subestructura(o), "subestructura")
    h.tabla("DATOS GENERALES", x, y - 6, (80, 80), _generales(o), "general")
    x = IZQ + 300
    y = h.tabla("COTA DEL FONDO DE VIGA EN CADA APOYO (m)", x, ARRIBA - 8, (30, 24, *vigas), _fondos(o), "fondos")
    h.tabla("LARGO EN PLANTA DE CADA VIGA, ENTRE LÍNEAS DE APOYO (m)", x, y - 6, (30, *vigas), _largos(o), "largos")
    h.notas(IZQ + 560, ARRIBA - 8, [
        "Coordenadas, cotas y niveles en metros, en el sistema del archivo del eje.",
        "La rasante es la cara superior de la losa en el eje. El tablero va centrado en el eje.",
        "Las luces se miden sobre el eje. Las vigas son paralelas al eje y van a plomo.",
        "El esviaje es el giro de la línea de apoyo respecto a la normal al eje,\npositivo en sentido horario visto desde arriba.",
        "El acimut de la línea de apoyo se mide hacia el lado derecho del avance.",
        "El peralte se mide hacia afuera desde el eje, positivo si sube.",
        "Elevación desarrollada: la distancia horizontal es la estación sobre el eje.\nSe ven el borde derecho de la losa y la última viga; la línea de eje es la rasante.",
        "Las secciones se miran hacia el avance. En los apoyos, el corte sigue la línea\nde apoyo: con esviaje, sus anchos son mayores que los normales al eje y su\npendiente no es el peralte, que está en la elevación.",
        "Alto libre: del asiento al fondo de la viga, para el aparato de apoyo y su\npedestal, que se dibujan sin detalle.",
        "En la pila, el alto del cuadro es el del cabezal.",
        "No se dibujan juntas, diafragmas, barandas, aceras, capa de rodadura, zapatas,\naletas, espaldones, cables ni armadura."])
    cajetin(h, campos, "REPLANTEO Y CUADROS", "SIN ESCALA", numero)


def _centrada(v: Vista) -> float:
    return IZQ + 5 + (UTIL - v.papel[0]) / 2


def _laminas_generales(doc, o: Obra, campos: dict, ox: float) -> int:
    """Planta y elevacion, en una lamina si caben a la misma escala y si no en dos. Devuelve cuantas."""
    libre = ALTO_UTIL - 10

    def medidas(n: int):
        prueba = nuevo_documento()
        return ve.planta(prueba, o, n).papel, ve.elevacion(prueba, o, 0.0, n).papel
    n = escalas(ESCALAS, lambda n: all(ancho <= UTIL and alto <= libre for ancho, alto in medidas(n)))
    vistas = [(ve.planta(doc, o, n), "PLANTA"), (ve.elevacion(doc, o, ox, n), "ELEVACIÓN DESARROLLADA")]
    if sum(v.papel[1] + 14 for v, _ in vistas) + AIRE <= libre:
        h, y = Papel(doc, "P-01"), ARRIBA - 6
        for v, _ in vistas:
            y = h.ventana(v, _centrada(v), y)
        cajetin(h, campos, "PLANTA Y ELEVACIÓN", f"1:{n}", "P-01")
        return 1
    for i, (v, contenido) in enumerate(vistas, 1):
        h = Papel(doc, f"P-{i:02d}")
        h.ventana(v, _centrada(v), ARRIBA - 6)
        cajetin(h, campos, contenido, f"1:{n}", f"P-{i:02d}")
    return 2


def _filas(vistas: list[Vista]) -> list[list[list[Vista]]]:
    """Reparte las vistas en laminas, y en cada lamina en filas."""
    hojas, alto_libre = [], 0.0
    for v in vistas:
        ancho, total = v.papel[0], v.papel[1] + 12
        if hojas and sum(q.papel[0] + SEPARA for q in hojas[-1][-1]) + ancho <= UTIL and total <= alto_libre:
            hojas[-1][-1].append(v)
            continue
        usado = sum(max(q.papel[1] for q in fila) + 12 + SEPARA for fila in hojas[-1]) if hojas else math.inf
        if usado + total > ALTO_UTIL:
            hojas.append([])
            usado = 0.0
        hojas[-1].append([v])
        alto_libre = ALTO_UTIL - usado
    return hojas


def _colocar(doc, vistas: list[Vista], contenido: str, campos: dict, primera: int) -> int:
    """Pone las secciones en las laminas que hagan falta. Devuelve el numero de la siguiente."""
    for filas in _filas(vistas):
        numero = f"P-{primera:02d}"
        h, y = Papel(doc, numero), ARRIBA - 6
        for fila in filas:
            sobra = (UTIL - sum(v.papel[0] for v in fila)) / (len(fila) + 1)
            x = IZQ + 5 + sobra
            for v in fila:
                h.ventana(v, x, y)
                x += v.papel[0] + sobra
            y -= max(v.papel[1] for v in fila) + 12 + SEPARA
        cajetin(h, campos, contenido, vistas[0].escala, numero)
        primera += 1
    return primera


def _secciones(o: Obra) -> tuple[list[tuple], list[tuple]]:
    """(centros de vano, apoyos): corte, titulo, clave y apoyo de cada seccion."""
    vanos = []
    for i, (a, b) in enumerate(zip(o.soportes, o.soportes[1:]), 1):
        s = (a.estacion + b.estacion) / 2
        vanos.append((ve.Corte(o, s), f"CENTRO DEL VANO {i}, EST. {estacion(s)}", f"vano:{i}", None))
    apoyos = [(ve.Corte(o, s.estacion, s.giro), f"{'PILA' if s.tipo == 'pila' else 'ESTRIBO'} {s.nombre}, POR LA LÍNEA DE APOYO", f"soporte:{i}", s)
              for i, s in enumerate(o.soportes, 1)]
    return vanos, apoyos


def _dibujar_secciones(doc, o: Obra, grupo: list[tuple], ox: float) -> tuple[list[Vista], float]:
    """Las secciones de un grupo a la misma escala: la mas grande con la que caben todas en una lamina.

    Si son demasiadas para una lamina, la mas grande con la que caben cuatro en cada una.
    """
    def hacer(destino, n: int):
        vistas, x = [], ox
        for corte, titulo, pre, soporte in grupo:
            largo = max(o.tablero.ancho * 2, soporte.largo + 2 * abs(soporte.centro) if soporte else 0.0) / math.cos(corte.giro) + 100 * n / 1000
            vistas.append(ve.seccion(destino, o, x + largo / 2, n, corte, titulo, pre, soporte))
            x += largo + 10
        return vistas, x

    def cabe(n: int, medio=(UTIL - SEPARA) / 2, mitad=(ALTO_UTIL - SEPARA) / 2) -> bool:
        vistas = hacer(nuevo_documento(), n)[0]
        juntas = all(v.papel[0] <= UTIL and v.papel[1] + 12 <= ALTO_UTIL for v in vistas) and len(_filas(vistas)) == 1
        return juntas or all(v.papel[0] <= medio and v.papel[1] + 12 <= mitad for v in vistas)
    return hacer(doc, escalas(ESCALAS_SECCION, cabe))


def dibujar(o: Obra, campos: dict | None = None):
    """Documento DXF completo del puente."""
    todos = completar({"proyecto": f"PUENTE DE {len(o.luces)} VANOS" if len(o.luces) > 1 else "PUENTE DE UN VANO", **(campos or {})})
    doc = nuevo_documento()
    a, largo = o.soportes[0].estacion, sum(o.luces)
    ox = max(o.eje.punto(s.estacion)[0] for s in o.soportes) + 2 * o.tablero.ancho + 100 - a      # a la derecha de la planta
    hechas = _laminas_generales(doc, o, todos, ox)
    _lamina_cuadros(doc, o, todos, f"P-{hechas + 1:02d}")
    vanos, apoyos = _secciones(o)
    vistas, x = _dibujar_secciones(doc, o, vanos, ox + a + largo + 150)
    siguiente = _colocar(doc, vistas, "SECCIONES EN EL CENTRO DE LOS VANOS", todos, hechas + 2)
    vistas, _ = _dibujar_secciones(doc, o, apoyos, x + 50)
    _colocar(doc, vistas, "SECCIONES EN LOS APOYOS", todos, siguiente)
    doc.layouts.delete("Layout1")
    (x0, y0), (x1, y1) = o.eje.punto(a), o.eje.punto(a + largo)
    doc.set_modelspace_vport(height=max(80, largo), center=((x0 + x1) / 2, (y0 + y1) / 2))
    return doc
