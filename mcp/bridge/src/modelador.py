"""Bridge Modeler (SapModel.BridgeModeler_1): eje, tablero, subestructura y objeto de puente.

Solo expone lo que paso en la prueba viva del 2026-12-17 (docs/pruebas-vivas). Unidades: kN, m.
Cada escritura se lee de vuelta. Nada se guarda en disco aqui: use guardar_copia o analizar.
"""
from __future__ import annotations

from comun import ErrorApi, finito, herramienta, igual, llamar, nombre_valido, ok, positivo

TEE_BEAM, DIAFRAGMA_MACIZO = 7, 1
LIBERACION = {"libre": 1, "fijo": 2}
GRADOS = ("U1", "U2", "U3", "R1", "R2", "R3")
ESTRIBO_INICIAL, ESTRIBO_FINAL = 1, 2
MODELO_DE_AREAS, BORRAR_Y_CREAR = 2, 4
SEGMENTO_CABEZAL, SEGMENTO_COLUMNA = 1.5, 1.5        # m, discretizacion de la pila usada en la prueba viva


class Modelador:
    """Mixin de Bridge: necesita _editable() (modelo abierto, en carpeta segura, kN-m y sin bloquear)."""

    def _bm(self):
        return self._editable().BridgeModeler_1

    @staticmethod
    def _nombres(coleccion, *args) -> list:
        n, nombres = llamar("GetNameList", coleccion.GetNameList, *args)[:2]
        return list(nombres or ())[:n]

    @staticmethod
    def _pendientes(objeto_puente) -> list:
        """Puentes sin actualizar. Sin pendientes la API devuelve 0 y (None,): manda el contador."""
        n, nombres = llamar("GetBridgeObjectsWithPendingChanges",
                            objeto_puente.GetBridgeObjectsWithPendingChanges)[:2]
        return [str(p) for p in (nombres or ())][:n]

    def _alta(self, que: str, coleccion, nombre: str, *args) -> str:
        """AddNew sin pisar definiciones existentes."""
        nombre = nombre_valido(que, nombre)
        if nombre in self._nombres(coleccion):
            raise ErrorApi("%s '%s' ya existe; use otro nombre" % (que, nombre))
        self._crear(que, nombre, coleccion.AddNew, nombre, *args)
        return nombre

    def _crear(self, que: str, nombre: str, metodo, *args) -> None:
        """Da de alta y lo anota en self.altas para que un fallo posterior diga que quedo a medias."""
        creado = llamar("alta de " + que, metodo, *args)[0]
        self.altas = (*self.altas, "%s '%s'" % (que, creado))
        igual("nombre de " + que, creado, nombre)

    @herramienta
    def listar_puente(self) -> dict:
        """Nombres definidos en el Bridge Modeler: ejes, tableros, apoyos, estribos, pilas, puentes, carriles."""
        bm = self._modelo().BridgeModeler_1
        return ok(**{k: self._nombres(c) for k, c in (
            ("ejes", bm.LayoutLine), ("tableros", bm.DeckSection), ("apoyos", bm.Bearing),
            ("estribos", bm.Abutment), ("pilas", bm.Bent), ("diafragmas", bm.Diaphragm),
            ("puentes", bm.BridgeObject), ("carriles", bm.Lane), ("vehiculos", bm.Vehicle))})

    @herramienta
    def crear_eje(self, nombre: str, longitud: float, x: float = 0.0, y: float = 0.0, z: float = 0.0) -> dict:
        """Eje recto y horizontal hacia el este (+X), estaciones de 0 a longitud (m)."""
        longitud = positivo("longitud", longitud)
        inicio = [finito(k, v) for k, v in (("x", x), ("y", y), ("z", z))]
        ll = self._bm().LayoutLine
        nombre = self._alta("eje", ll, nombre)
        llamar("SetGeneralData", ll.SetGeneralData, nombre, "Global", *inicio)
        tipos, est = [1, 2], [0.0, longitud]
        llamar("SetHorizontalLayoutData", ll.SetHorizontalLayoutData, nombre, 2, tipos, est,
               [0.0, 0.0], ["N900000E", "N900000E"])
        llamar("SetVerticalLayoutData", ll.SetVerticalLayoutData, nombre, 2, tipos, est,
               [0.0, 0.0], "Global", [inicio[2], inicio[2]])
        g = llamar("GetGeneralData", ll.GetGeneralData, nombre)
        igual("origen del eje", g[1:4], inicio)
        igual("estacion final", g[10], longitud)
        return ok(eje=nombre, estacion_inicial=g[7], estacion_final=g[10], rumbo=g[8], origen=inicio)

    @herramienta
    def crear_tablero_vigas_t(self, nombre: str, material: str, ancho: float, altura: float,
                              espesor_losa: float, espesor_alma: float, vigas: int, voladizo: float) -> dict:
        """Tablero de vigas T de hormigon, almas rectas e iguales, sin acartelamientos (m).
        voladizo: del borde de la losa a la CARA exterior de la viga exterior. vigas: total, minimo 3."""
        d = {k: positivo(k, v) for k, v in (("ancho", ancho), ("altura", altura), ("espesor_losa", espesor_losa),
                                            ("espesor_alma", espesor_alma), ("voladizo", voladizo))}
        if not isinstance(vigas, int) or vigas < 3:
            raise ValueError("vigas debe ser un entero de 3 o mas (2 exteriores y al menos 1 interior)")
        if d["espesor_losa"] >= d["altura"]:
            raise ValueError("espesor_losa debe ser menor que altura")
        if 2 * d["voladizo"] + vigas * d["espesor_alma"] >= d["ancho"]:
            raise ValueError("no cabe: dos voladizos y %d almas ocupan todo el ancho" % vigas)
        material = nombre_valido("material", material)
        ds = self._bm().DeckSection
        nombre = self._alta("tablero", ds, nombre, TEE_BEAM)
        t = ds.ConcreteTeeBeam
        alma = ((d["altura"] - d["espesor_losa"]) / 2, 0.0, d["espesor_alma"], d["espesor_alma"])
        borde = (d["voladizo"], d["espesor_losa"])
        llamar("SetGeneralData", t.SetGeneralData, nombre, material, material, vigas - 2, d["ancho"], d["altura"], True)
        llamar("SetSlabThicknessData", t.SetSlabThicknessData, nombre, d["espesor_losa"])
        llamar("SetFilletHorizontalDimensions", t.SetFilletHorizontalDimensions, nombre, 0.0, 0.0, 0.0, 0.0)
        llamar("SetFilletVerticalDimensions", t.SetFilletVerticalDimensions, nombre, 0.0, 0.0, 0.0, 0.0)
        llamar("SetExteriorGirderData", t.SetExteriorGirderData, nombre, *alma)
        llamar("SetInteriorGirderData", t.SetInteriorGirderData, nombre, *alma)
        llamar("SetLeftOverhangDimensions", t.SetLeftOverhangDimensions, nombre, *borde)
        llamar("SetRightOverhangDimensions", t.SetRightOverhangDimensions, nombre, *borde)
        aviso, ret = ds.CheckParametricDeckSection(nombre)
        if ret != 0:
            raise ErrorApi("tablero '%s' invalido segun CSiBridge: %s" % (nombre, aviso))
        g = llamar("GetGeneralData", t.GetGeneralData, nombre)
        igual("tablero", g[2:5], [vigas - 2, d["ancho"], d["altura"]])
        igual("espesor_losa", llamar("GetSlabThicknessData", t.GetSlabThicknessData, nombre)[0], d["espesor_losa"])
        for que, leer, esperado in (("viga exterior", t.GetExteriorGirderData, alma),
                                    ("viga interior", t.GetInteriorGirderData, alma),
                                    ("voladizo izquierdo", t.GetLeftOverhangDimensions, borde),
                                    ("voladizo derecho", t.GetRightOverhangDimensions, borde)):
            igual(que, llamar("lectura de " + que, leer, nombre), esperado)
        area = d["ancho"] * d["espesor_losa"] + vigas * d["espesor_alma"] * (d["altura"] - d["espesor_losa"])
        return ok(tablero=nombre, material=g[0], vigas=g[2] + 2, ancho=g[3], altura=g[4], area_m2=round(area, 6))

    @herramienta
    def crear_apoyo(self, nombre: str, grados: list[str]) -> dict:
        """Apoyo con 6 grados 'fijo' o 'libre' en el orden U1 U2 U3 R1 R2 R3 (U1 vertical, U2 transversal,
        U3 longitudinal)."""
        if len(grados) != 6 or any(g not in LIBERACION for g in grados):
            raise ValueError("grados debe traer 6 valores 'fijo' o 'libre' en el orden " + " ".join(GRADOS))
        codigos = [LIBERACION[g] for g in grados]
        br = self._bm().Bearing
        nombre = self._alta("apoyo", br, nombre)
        llamar("SetBearingUser", br.SetBearingUser, nombre, codigos, [0.0] * 6)
        igual("grados", llamar("GetBearingUser", br.GetBearingUser, nombre)[0], codigos)
        return ok(apoyo=nombre, grados=dict(zip(GRADOS, grados)))

    @herramienta
    def crear_estribo(self, nombre: str) -> dict:
        """Estribo con cimentacion empotrada; el tablero se conecta al fondo de las vigas."""
        ab = self._bm().Abutment
        nombre = self._alta("estribo", ab, nombre)
        llamar("SetAbutment", ab.SetAbutment, nombre, 1, 0.0, "Fixed", 1, "", 0.0)
        g = llamar("GetAbutment", ab.GetAbutment, nombre)
        igual("cimentacion", g[2], "Fixed")
        return ok(estribo=nombre, cimentacion=g[2])

    @herramienta
    def crear_pila(self, nombre: str, seccion_cabezal: str, longitud_cabezal: float, seccion_columna: str,
                   altura: float, distancias: list[float]) -> dict:
        """Pila de una linea de apoyo, columnas empotradas en la base. distancias: de cada columna al extremo
        izquierdo del cabezal (m). altura: de la cara SUPERIOR del cabezal a la base (incluye el cabezal)."""
        largo, altura = positivo("longitud_cabezal", longitud_cabezal), positivo("altura", altura)
        dist = [finito("distancia", d) for d in distancias]
        if not dist or any(not 0 <= d <= largo for d in dist):
            raise ValueError("distancias: al menos una columna y todas entre 0 y longitud_cabezal")
        cabezal = nombre_valido("seccion_cabezal", seccion_cabezal)
        columna = nombre_valido("seccion_columna", seccion_columna)
        n = len(dist)
        bt = self._bm().Bent
        nombre = self._alta("pila", bt, nombre)
        llamar("SetGeneralData", bt.SetGeneralData, nombre, cabezal, largo, 1, n, "Fixed", 0)
        llamar("SetColumnData", bt.SetColumnData, nombre, [columna] * n, dist, [altura] * n, [0.0] * n, ["Fixed"] * n)
        llamar("SetSuperConnectionSingleLine", bt.SetSuperConnectionSingleLine, nombre, 1)
        g, c = llamar("GetGeneralData", bt.GetGeneralData, nombre), llamar("GetColumnData", bt.GetColumnData, nombre)
        igual("cabezal", g[:2], [cabezal, largo])
        igual("columnas", g[3], n)
        igual("secciones de columna", c[0], [columna] * n)
        igual("distancias", c[1], dist)
        igual("alturas", c[2], [altura] * n)
        return ok(pila=nombre, cabezal=g[0], longitud_cabezal=g[1], columnas=n, seccion=c[0][0], alturas=list(c[2]))

    @herramienta
    def crear_diafragma(self, nombre: str, espesor: float) -> dict:
        """Diafragma macizo de toda la altura de la viga y con el material de la losa."""
        espesor = positivo("espesor", espesor)
        di = self._bm().Diaphragm
        nombre = self._alta("diafragma", di, nombre, DIAFRAGMA_MACIZO)
        llamar("SetSolid", di.SetSolid, nombre, espesor, 1.0, True, "", True)
        igual("espesor", llamar("GetSolid", di.GetSolid, nombre)[0], espesor)
        return ok(diafragma=nombre, espesor=espesor)

    @herramienta
    def crear_puente(self, nombre: str, eje: str, tablero: str, luces: list[float], estribo: str,
                     apoyo_inicial: str, apoyo_final: str, cota_apoyos: float, cota_cabezales: float,
                     pilas: list[str] | None = None, apoyo_pilas: str = "") -> dict:
        """Objeto de puente: luces (m) desde la estacion 0, una pila por apoyo intermedio.
        cota_apoyos: Z global del apoyo (normalmente el fondo de viga). cota_cabezales: Z de la cara superior de
        cabezales y estribos. Las dos son obligatorias: si no se fijan, CSiBridge usa -6 y -8 pies sin avisar."""
        luces = [positivo("luz", v) for v in luces]
        z, zc = finito("cota_apoyos", cota_apoyos), finito("cota_cabezales", cota_cabezales)
        pilas = list(pilas or [])
        if not luces or len(pilas) != len(luces) - 1:
            raise ValueError("hacen falta al menos una luz y exactamente una pila por apoyo intermedio")
        if pilas:
            apoyo_pilas = nombre_valido("apoyo_pilas", apoyo_pilas)
        if zc > z:
            raise ValueError("cota_cabezales no puede quedar por encima de cota_apoyos")
        bm = self._bm()
        self._exigir_definidos(bm, eje=eje, tablero=tablero, estribo=estribo, pilas=pilas,
                               apoyos=[apoyo_inicial, apoyo_final] + ([apoyo_pilas] if pilas else []))
        fin = llamar("GetGeneralData", bm.LayoutLine.GetGeneralData, eje)[10]
        if sum(luces) > fin + 1e-6:
            raise ValueError("las luces suman %s m y el eje termina en %s m" % (sum(luces), fin))
        bo = bm.BridgeObject
        nombre = nombre_valido("puente", nombre)
        if nombre in self._nombres(bo):
            raise ErrorApi("el puente '%s' ya existe; use otro nombre" % nombre)
        self._crear("puente", nombre, bo.AddNewGeneral, nombre, eje, tablero, estribo, apoyo_inicial, estribo, apoyo_final)
        nl = ["LUZ-%d" % (i + 1) for i in range(len(luces))]
        llamar("SetSpanLayoutByLength", bo.SetSpanLayoutByLength, nombre, 0.0, nl, luces)
        llamar("SetDeckSectionAssigns", bo.SetDeckSectionAssigns, nombre, nl, [tablero] * len(nl))
        for lado, apoyo in ((ESTRIBO_INICIAL, apoyo_inicial), (ESTRIBO_FINAL, apoyo_final)):
            self._asentar_estribo(bo.AbutmentAssign, nombre, lado, estribo, apoyo, z, zc)
        for luz, pila in zip(nl, pilas):
            self._asentar_pila(bo.BentAssign, nombre, luz, pila, apoyo_pilas, z, zc)
        g = llamar("GetSpanLayout", bo.GetSpanLayout, nombre)
        igual("nombres de luz", g[1], nl)
        igual("luces", g[3], luces)
        igual("tablero por luz", llamar("GetDeckSectionAssigns", bo.GetDeckSectionAssigns, nombre)[1], [tablero] * len(nl))
        return ok(puente=nombre, luces=dict(zip(nl, g[3])), pilas=pilas, cota_apoyos=z, cota_cabezales=zc,
                  siguiente="actualizar_puente para generar el modelo enlazado")

    def _exigir_definidos(self, bm, eje: str, tablero: str, estribo: str, pilas: list, apoyos: list) -> None:
        for que, coleccion, pedidos in (("eje", bm.LayoutLine, [eje]), ("tablero", bm.DeckSection, [tablero]),
                                        ("estribo", bm.Abutment, [estribo]), ("pila", bm.Bent, pilas),
                                        ("apoyo", bm.Bearing, apoyos)):
            faltan = sorted(set(pedidos) - set(self._nombres(coleccion)))
            if faltan:
                raise ValueError("%s sin definir: %s" % (que, ", ".join(map(str, faltan))))

    @staticmethod
    def _asentar_estribo(aa, puente: str, lado: int, estribo: str, apoyo: str, z: float, zc: float) -> None:
        llamar("SetSubstructureAssignment", aa.SetSubstructureAssignment, puente, lado, 1, estribo, zc, 0.0)
        igual("cota del estribo", llamar("GetSubstructureAssignment", aa.GetSubstructureAssignment, puente, lado)[2], zc)
        llamar("SetBearingAssignment", aa.SetBearingAssignment, puente, lado, 1, apoyo, "None", z, 0.0, 1, 0.0, 0.0)
        g = llamar("GetBearingAssignment", aa.GetBearingAssignment, puente, lado)
        igual("apoyo de estribo", g[1], apoyo)
        igual("cota de apoyo en estribo", g[3], z)

    @staticmethod
    def _asentar_pila(ba, puente: str, luz: str, pila: str, apoyo: str, z: float, zc: float) -> None:
        llamar("SetBentAssignment", ba.SetBentAssignment, puente, luz, pila, "Default")
        igual("pila", llamar("GetBentAssignment", ba.GetBentAssignment, puente, luz)[0], pila)
        llamar("SetBentLocation", ba.SetBentLocation, puente, luz, zc, 0.0)
        igual("cota del cabezal", llamar("GetBentLocation", ba.GetBentLocation, puente, luz)[0], zc)
        llamar("SetBearingAssignment", ba.SetBearingAssignment, puente, luz, 1, 1, apoyo, "None", z, 0.0, 1, 0.0, 0.0)
        g = llamar("GetBearingAssignment", ba.GetBearingAssignment, puente, luz, 1)
        igual("apoyo de pila", g[1], apoyo)
        igual("cota de apoyo en pila", g[3], z)

    @herramienta
    def agregar_diafragma(self, puente: str, luz: str, distancia: float, diafragma: str) -> dict:
        """Diafragma intermedio en toda la seccion, a una distancia (m) del inicio de la luz."""
        distancia = positivo("distancia", distancia)
        bo = self._bm().BridgeObject
        da, g = bo.DiaphragmAssign, llamar("GetSpanLayout", bo.GetSpanLayout, puente)
        largo = dict(zip(g[1], g[3])).get(luz)
        if largo is None or distancia >= largo:
            raise ValueError("luz debe ser una de %s y distancia menor que su largo" % ", ".join(g[1]))
        antes = llamar("Count", da.Count, puente)[0]
        aviso, ret = da.AddNew(puente, luz, distancia, diafragma, 0, 0, "Default", 0, "")
        if ret != 0:
            raise ErrorApi("DiaphragmAssign.AddNew devolvio %s: %s" % (ret, aviso or "sin detalle"))
        n, en, a = llamar("Count", da.Count, puente)
        if n != antes + 1 or (luz, round(distancia, 6)) not in [(s, round(d, 6)) for s, d in zip(en or (), a or ())]:
            raise ErrorApi("el diafragma no aparece al leer el puente de vuelta")
        return ok(puente=puente, total=n, diafragmas=[{"luz": s, "distancia": d} for s, d in zip(en, a)])

    @herramienta
    def actualizar_puente(self, puente: str, malla: float = 1.2, segmento_tablero: float = 3.0) -> dict:
        """Genera de nuevo el modelo enlazado como areas. BORRA el anterior de ese puente, con cualquier edicion
        manual. malla: tamano maximo de elemento (m). segmento_tablero: separacion maxima de secciones a lo
        largo (m)."""
        malla, seg = positivo("malla", malla), positivo("segmento_tablero", segmento_tablero)
        m = self._editable()
        bo = m.BridgeModeler_1.BridgeObject
        if puente not in self._nombres(bo):
            raise ValueError("no existe el puente '%s'" % puente)
        llamar("BridgeObject.Update", bo.Update, puente, BORRAR_Y_CREAR, MODELO_DE_AREAS, malla, True, seg,
               SEGMENTO_CABEZAL, SEGMENTO_COLUMNA, False)
        if puente in self._pendientes(bo):
            raise ErrorApi("CSiBridge sigue marcando cambios pendientes en '%s'" % puente)
        areas = m.AreaObj.Count()
        if not areas:
            raise ErrorApi("Update devolvio 0 pero el modelo no tiene areas")
        return ok(puente=puente, modelo="areas", areas=areas, barras=m.FrameObj.Count("All"),
                  enlaces=m.LinkObj.Count())
