"""06: fuerzas y tensiones por viga (BASConcTBeam). Solo lee, sobre una copia YA analizada.

    python 06-por-viga.py C:\\Documentos\\AIQ-CSiBridge\\copias\\<copia analizada>.bdb PUENTE-PRUEBA

Abrir la copia reemplaza el modelo que este en pantalla. Si ese modelo no esta en la carpeta segura, el guion se
niega, salvo con --reemplazar (solo con el si de quien lo tiene abierto; lo no guardado se pierde).
Comprueba: (1) la suma de las vigas da el total del tablero en cada corte; (2) sigma = N/A + M*y/I con las
propiedades de la seccion contra la tension que da CSiBridge. Deja 06-por-viga.log.
"""
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI.parents[1] / "src"))
from Bridge import Bridge, _en_carpeta  # noqa: E402
from comthread import run_in_com  # noqa: E402
from comun import llamar  # noqa: E402

SEIS = (True,) * 6
TOTAL = 1
lineas: list[str] = []


def anota(texto: str) -> None:
    print(texto)
    lineas.append(texto)


def paso(nombre: str, fn) -> object:
    try:
        r = fn()
        anota("%s PASA  %s" % (nombre, r))
        return r
    except Exception as e:
        anota("%s FALLA %s: %s" % (nombre, type(e).__name__, str(e)[:300]))
        return None


def explorar(b: Bridge, puente: str, caso: str) -> None:
    m = b._seleccionar(caso)
    sup = m.BridgeAdvancedSuper
    viga_t, res = sup.BASConcTBeam, m.Results
    n = llamar("CountSuperCut", sup.CountSuperCut, puente)[0]
    nv = paso("V1 numero de vigas", lambda: int(llamar("valores", viga_t.GetSuperCutSectionValues, puente, 0, 1)[0]))
    por_viga = res.BASConcTBeamResult
    for corte in (0, n // 4, n // 2):
        est = llamar("lugar", sup.GetSuperCutLocation, puente, corte)[1]
        total = llamar("total", res.BridgeSuperCutForces, puente, corte, *SEIS, TOTAL)
        anota("-- corte %d estacion %.3f total F1=%.2f V2=%.2f M3=%.2f" % (corte, est, total[4][0], total[5][0], total[9][0]))

        def suma(corte=corte, total=total):
            filas = [llamar("viga", por_viga.BridgeSuperCutForcesGirder, puente, corte, g, *SEIS, TOTAL) for g in range(nv)]
            m3 = [f[9][0] for f in filas]
            n1 = [f[4][0] for f in filas]
            return "N=%s M3=%s suma M3=%.2f total=%.2f" % ([round(v, 1) for v in n1], [round(v, 1) for v in m3],
                                                           sum(m3), total[9][0])
        paso("V2 fuerzas por viga", suma)

        def seccion(corte=corte):
            p = llamar("props", sup.GetSuperCutSectionPropertiesQuick, puente, corte)
            return "ycg=%.4f A=%.4f I33=%.5f" % (p[2], p[6], p[10])
        paso("V3 propiedades del tablero", seccion)

        def tensiones(corte=corte):
            k = llamar("puntos", sup.CountSuperCutStressPoint, puente, corte)[0]
            salida = []
            for i in range(k):
                x, y, _mat, nota = llamar("punto", sup.GetSuperCutStressPoint, puente, corte, i)
                s = llamar("tension", res.BridgeSuperCutLongitStress, puente, corte, i)
                salida.append("(%.2f, %.2f) %s %.0f" % (x, y, nota, s[4][0]))
            return salida
        paso("V4 tension por punto, todo el tablero", tensiones)

        def por_fibra(corte=corte):
            salida = []
            for g in range(nv):
                k = llamar("puntos viga", viga_t.CountSuperCutStressPointGirder, puente, corte, g)[0]
                for i in range(k):
                    q = llamar("punto viga", viga_t.GetSuperCutStressPointGirder, puente, corte, g, i)
                    s = [llamar("tension viga", por_viga.BridgeSuperCutLongitStressGirder, puente, corte, g, a, i)[4][0]
                         for a in (0, 1)]
                    salida.append("v%d (%.2f, %.2f) %s: %.0f / %.0f" % (g, q[0], q[1], q[4], *s))
            return salida
        paso("V5 tension por viga y punto", por_fibra)


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    b = Bridge()
    previo = b.get_model_info().get("archivo") or ""
    if not _en_carpeta(previo or "x") and "--reemplazar" not in sys.argv:
        print("El modelo abierto no esta en la carpeta segura; no se toca: " + previo)
        return 2
    r = b.abrir_modelo(args[0], reemplazar=True)
    if not r["ok"]:
        print(r["error"])
        return 1
    b.set_units("kN, m, C")
    anota("== 06 por viga sobre %s" % Path(args[0]).name)
    for caso in ("DEAD", "MOVIL-AASHTO"):
        anota("== caso " + caso)
        run_in_com(explorar, b, args[1], caso)
    (AQUI / "06-por-viga.log").write_text("\n".join(lineas) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
