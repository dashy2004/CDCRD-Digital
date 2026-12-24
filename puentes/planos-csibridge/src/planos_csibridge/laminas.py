"""Laminas del puente de un vano: que vistas, tablas y notas lleva cada una."""
from __future__ import annotations

from . import vistas
from .lienzo import cifra, nuevo_documento
from .modelo import Puente
from .papel import ABAJO, AIRE, ARRIBA, CAJETIN, DER, IZQ, Papel, cajetin, completar, escalas
from .propiedades import seccion_poligono, volumenes


def _mpa(kpa: float) -> str:
    return f"{kpa / 1000:.1f} MPa ({kpa / 98.0665:.0f} kg/cm²)"


def _lamina_general(doc, p: Puente, campos: dict, sx: float) -> None:
    h = Papel(doc, "P-01")
    canto, x = p.z_rasante - p.z_fondo, 545
    m = escalas((25, 50, 75, 100), lambda m: p.ancho * 1000 / m <= 400)
    libre = ARRIBA - 14 - ABAJO - CAJETIN - 3 * (14 + AIRE) - canto * 1000 / m - 40
    n = escalas((50, 75, 100, 125, 150, 200, 250),
                 lambda n: p.luz * 1000 / n + 57 <= x - IZQ - 10 and (p.ancho + canto) * 1000 / n + 100 <= libre)
    y = h.ventana(vistas.elevacion(doc, p, (0, -sx), n), IZQ + 5, ARRIBA - 14)
    y = h.ventana(vistas.planta(doc, p, (0, 0), n), IZQ + 5, y)
    h.ventana(vistas.seccion(doc, p, (2 * sx, 0), m, detalle=False), IZQ + 75, y)
    vol_losa, vol_vigas = volumenes(p)
    y = h.tabla("DATOS GENERALES", x, ARRIBA - 8, (95, 85), [
        ("CONCEPTO", "VALOR"), ("Luz entre ejes de apoyo", f"{cifra(p.luz)} m"), ("Ancho del tablero", f"{cifra(p.ancho)} m"),
        ("Vigas", vistas.resumen_vigas(p)),
        ("Canto total", f"{cifra(canto)} m"),
        ("Cables de postensado", f"{len(p.cables_de(1))} por viga, {len(p.cables)} en total")], "general")
    y = h.tabla("MATERIALES", x, y, (95, 85), [
        ("ELEMENTO", "RESISTENCIA"), ("Hormigón de las vigas, f'c", _mpa(p.fc[p.vigas[0].material])),
        ("Hormigón de la losa, f'c", _mpa(p.fc[p.losa.material])),
        *([("Acero de postensado, fpu", _mpa(p.fpu))] if p.cables else [])], "materiales")
    y = h.tabla("VOLÚMENES TEÓRICOS DE HORMIGÓN", x, y, (95, 85), [
        ("ELEMENTO", "m³"), ("Losa", f"{vol_losa:.2f}"), (f"Vigas ({len(p.vigas)})", f"{vol_vigas:.2f}"),
        ("Total", f"{vol_losa + vol_vigas:.2f}")], "volumenes")
    h.notas(x, y, [
        "Cotas y niveles en metros. El nivel 0.00 es la cara superior\nde la losa en el eje de trazo"
        + (f" (cota {p.cota:.3f} del modelo)." if abs(p.cota) > 1e-4 else "."),
        "Geometría leída del modelo de análisis de CSiBridge.",
        "La viga se dibuja entre ejes de apoyo, sin su prolongación.",
        "Del estribo solo se muestra el nivel de asiento.",
        "No se dibujan barreras, capa de rodadura, diafragmas, juntas\nni armadura pasiva.",
        "Volúmenes sin huecos de vainas ni cabezales macizos."])
    cajetin(h, campos, "PLANTA, ELEVACIÓN Y SECCIÓN", f"1:{n}   1:{m}", "P-01")


def _lamina_seccion(doc, p: Puente, campos: dict, sx: float) -> None:
    h = Papel(doc, "P-02")
    n = escalas((10, 20, 25, 50), lambda n: p.ancho * 1000 / n + 38 <= DER - IZQ)
    v = vistas.seccion(doc, p, (2 * sx, -sx), n, detalle=True)
    y = h.ventana(v, (IZQ + DER - v.papel[0]) / 2, ARRIBA - 8)
    ala = max(p.vigas[0].ancho_en(z) for z in p.vigas[0].niveles)
    canto = p.vigas[0].niveles[-1] - p.vigas[0].niveles[0]
    m = escalas((5, 10, 20, 25), lambda m: ala * 1000 / m <= 260 and canto * 1000 / m + 50 <= y - ABAJO - CAJETIN)
    d = vistas.detalle_viga(doc, p, (2 * sx, -2 * sx), m)
    h.ventana(d, IZQ + 90, y)
    a, yb, inercia = seccion_poligono(p.vigas[0].puntos)
    zf = p.z_fondo
    x = 440
    y = h.tabla("PROPIEDADES DE LA VIGA (SECCIÓN SIMPLE)", x, y - 5, (110, 70), [
        ("PROPIEDAD", "VALOR"), ("Área", f"{a:.4f} m²"), ("Inercia respecto al eje horizontal", f"{inercia:.5f} m⁴"),
        ("Centro de gravedad sobre el fondo", f"{yb - zf:.4f} m"), ("Módulo inferior", f"{inercia / (yb - zf):.5f} m³"),
        ("Módulo superior", f"{inercia / (p.vigas[0].niveles[-1] - yb):.5f} m³")], "propiedades")
    h.notas(x, y, ["Cotas en metros.", "Sección vista hacia el avance del eje: V-1 queda a la izquierda.",
                   "Propiedades calculadas con el contorno dibujado, sin descontar vainas."])
    cajetin(h, campos, "SECCIÓN TRANSVERSAL Y VIGA", f"1:{n}   1:{m}", "P-02")


def _lamina_cables(doc, p: Puente, campos: dict, sx: float) -> None:
    h = Papel(doc, "P-03")
    cables = p.cables_de(1)
    x = 520
    n = escalas((50, 75, 100, 125, 150, 200, 250), lambda n: p.luz * 1000 / n + 68 <= x - IZQ - 10)
    y = h.ventana(vistas.perfil_cables(doc, p, (0, -2 * sx), n), IZQ + 5, ARRIBA - 14)
    ala = max(p.vigas[0].ancho_en(z) for z in p.vigas[0].niveles)
    canto = p.vigas[0].niveles[-1] - p.vigas[0].niveles[0]
    m = escalas((5, 10, 20, 25), lambda m: ala * 1000 / m + 44 <= 215 and canto * 1000 / m + 36 <= y - ABAJO - CAJETIN)
    centro = min((x for x, *_ in cables[0].puntos), key=lambda x: abs(x - p.luz / 2))
    v1 = vistas.corte_cables(doc, p, (3 * sx, 0), 0.0, "SECCIÓN EN EL ANCLAJE", m)
    v2 = vistas.corte_cables(doc, p, (3 * sx, -sx), centro, "SECCIÓN EN EL CENTRO DE LA LUZ", m)
    h.ventana(v1, IZQ + 20, y)
    h.ventana(v2, IZQ + 40 + v1.papel[0], y)
    y = h.tabla("CABLES DE CADA VIGA", x, ARRIBA - 8, (20, 40, 50, 50, 50, 50), [
        ("CABLE", "ÁREA (mm²)", "TENSIÓN (MPa)", "FUERZA (kN)", "FRICCIÓN μ", "DESVIACIÓN k (1/m)"),
        *((f"C{i}", f"{c.area * 1e6:.0f}", f"{c.tension / 1000:.1f}", f"{c.fuerza:.1f}", f"{c.friccion:g}", f"{c.desviacion:g}")
          for i, c in enumerate(cables, 1))], "cables")
    y = h.notas(x, y, [
        "Tensión y fuerza en el gato, antes de pérdidas.",
        "Alturas medidas del fondo de la viga al eje del cable.",
        "La vertical del trazado está ampliada 5 veces. Sus cotas dan el valor real.",
        "Las alturas de la tabla son las del modelo; entre ellas el cable es una parábola.",
        "El círculo de los cortes tiene el área del acero, no el diámetro de la vaina.",
        "El modelo pone todos los cables en el eje del alma. Las curvas en planta,\nlos anclajes y la vaina se definen en el detalle del sistema de postensado."])
    h.tabla("ALTURA DEL CABLE SOBRE EL FONDO DE LA VIGA (m)", x, y, (40, *(34 for _ in cables)), [
        ("DISTANCIA (m)", *(f"C{i}" for i in range(1, len(cables) + 1))),
        *((f"{x_:.2f}", *(f"{c.z_en(x_) - p.z_fondo:.3f}" for c in cables)) for x_, *_ in cables[0].puntos)], "alturas")
    cajetin(h, campos, "TRAZADO DE LOS CABLES", f"H 1:{n}  V 1:{n // 5}\n1:{m}", "P-03")


def dibujar(p: Puente, campos: dict | None = None):
    """Documento DXF completo del puente."""
    todos = completar(campos)
    doc = nuevo_documento()
    sx = p.luz + p.ancho + 40                           # separa las vistas en el espacio modelo
    _lamina_general(doc, p, todos, sx)
    _lamina_seccion(doc, p, todos, sx)
    if p.cables:
        _lamina_cables(doc, p, todos, sx)
    doc.layouts.delete("Layout1")
    doc.set_modelspace_vport(height=80, center=(p.luz / 2, 0))
    return doc
