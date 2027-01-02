# AutoRebar MCP - herramientas. Cada metodo publico es una herramienta MCP.
#
# Unidades: milimetros en el dibujo y en los diametros (es el ajuste por defecto
# de AutoRebar: "Model units represent: Millimeters"). Pesos en kg.
#
# Lo que se LEE del dibujo son datos extendidos (XData) que AutoRebar escribe en
# entidades normales de AutoCAD. Su orden no esta documentado por el autor: se
# dedujo comparando con los formularios (ver docs/COMANDOS.md) y aqui solo se lee,
# nunca se escribe. Las cantidades y pesos oficiales salen del CSV de BarList.

import functools
import os
import shutil
import tempfile
import time

import calculo
from acad import AutoCad, ErrorAutoCad, por_handle, punto, _reintentar
from comthread import com_call

APP_BARRA, APP_MARCA, APP_PUNTO = "AReb.RebarX", "AReb.MarkX", "AReb.Crosshair"
BLOQUE_BBS = "AutoRebar_BBS_Global"
CAPA_CONCRETO = "CDCRD-Concreto"


def herramienta(fn):
    """Hilo COM unico + errores como datos (no como excepcion del protocolo)."""
    @functools.wraps(fn)
    def envoltura(self, *a, **k):
        try:
            return com_call(fn)(self, *a, **k)
        except (ErrorAutoCad, ValueError) as e:
            return {"error": str(e)}
        except Exception as e:                                    # noqa: BLE001
            return {"error": "%s: %s" % (type(e).__name__, e)}
    return envoltura


class AutoRebar:
    def __init__(self, prog_id="AutoCAD.Application", espera_comando=25.0):
        self.cad = AutoCad(prog_id, espera_comando)

    # ------------------------------------------------------------ internos
    def _handles(self, app):
        return {e.Handle for e in self.cad.seleccionar_por_xdata(app)}

    def _nuevo(self, app, antes):
        nuevos = [e for e in self.cad.seleccionar_por_xdata(app) if e.Handle not in antes]
        return nuevos

    @staticmethod
    def _vertices(ent):
        c = list(ent.Coordinates)
        return [[round(c[i], 3), round(c[i + 1], 3)] for i in range(0, len(c), 2)]

    def _barra(self, ent):
        xd = self.cad.xdata(ent, APP_BARRA)
        d = float(xd[2])
        info = {"handle": ent.Handle, "acero": xd[1], "diametro_mm": d, "capa": ent.Layer,
                "escala": xd[5] if len(xd) > 5 else None,
                "marcas": [x for x in xd[17:] if isinstance(x, str)]}
        if ent.ObjectName == "AcDbPolyline":
            v = self._vertices(ent)
            curvo = any(abs(ent.GetBulge(i)) > 1e-9 for i in range(len(v)))
            info["vertices"] = v
            info["longitud_eje_mm"] = round(ent.Length, 1)
            info["longitud_corte_a_mano_mm"] = None if curvo else round(calculo.longitud_corte(v, d), 1)
            if curvo:
                info["aviso"] = "barra con arcos: la longitud de corte a mano no se calcula"
        else:
            info["tipo_entidad"] = ent.ObjectName
        return info

    def _marca(self, ent):
        xd = self.cad.xdata(ent, APP_MARCA)          # xd[0] es el nombre de la aplicacion
        n, a, b = int(xd[3]), int(xd[4]), int(xd[5])
        sep, rango = float(xd[9]), float(xd[11])
        por_rango = int(rango / sep + 1e-9) if sep > 0 and rango > 0 else 0
        return {"handle": ent.Handle, "etiqueta": xd[1], "numero": int(xd[2]), "marca": "%s%d" % (xd[1], xd[2]),
                "n": n, "a": a, "b": b, "separacion_mm": sep, "rango_mm": rango,
                "cantidad_estimada": n * (a + b + por_rango),
                "barra": xd[6], "nota": xd[16] if len(xd) > 16 else "",
                "inicio": [round(v, 2) for v in ent.StartPoint[:2]]}

    def _comando(self, respuestas, **k):
        r = self.cad.comando(respuestas, **k)
        if r["estado"] == "dialogo_inesperado":
            d = r["dialogo"]
            r["error"] = ("AutoRebar abrio la ventana '%s' y no se toco. Si es 'Login' o 'license monitor', el "
                          "comando necesita licencia de pago (o se alcanzo el limite de la version gratuita). "
                          "Cierrela a mano o con ar_cerrar_dialogos." % d["titulo"])
        elif r["estado"] == "colgado":
            r["error"] = "El comando siguio pidiendo datos y se cancelo con ESC. Mire la transcripcion."
        elif r["estado"] == "secuencia_incorrecta":
            r["error"] = r.get("aviso")
        return r

    def _editar(self, handle, titulo, poner, boton_ok):
        r = self._comando(["_Edit", por_handle(handle)], dialogo_esperado=titulo, espera=12)
        if r["estado"] != "dialogo":
            r.setdefault("error", "No se abrio el formulario '%s' para el objeto %s." % (titulo, handle))
            return r
        f = self.cad.formulario(titulo, poner=poner, volcar=True)
        if not f["ok"]:
            self.cad.formulario(titulo, pulsar="ButtonCancel")
            return {"error": "No se pudo rellenar '%s'; se cancelo sin cambios." % titulo, "detalle": f["salida"]}
        vista = [x.split("\t")[3] for x in f["salida"] if "\tLabelPreview\t" in x]
        self.cad.formulario(titulo, pulsar=boton_ok)
        fin = time.time() + 8
        while time.time() < fin and not self.cad.inactivo():
            time.sleep(0.2)
        return {"estado": "ok" if self.cad.inactivo() else "colgado",
                "puesto": [x.split("\t")[1:3] for x in f["salida"] if x.startswith("PUESTO")],
                "vista_previa": vista[0] if vista else None}

    # ------------------------------------------------------------ estado
    @herramienta
    def ar_estado(self, leer_licencia: bool = False) -> dict:
        """Dice si hay AutoCAD abierto, si AutoRebar esta cargado y en que dibujo se trabaja.

        Primera llamada de toda sesion. Con leer_licencia=True abre el monitor de
        licencia de AutoRebar (arLicense), lee el estado y lo cierra con la X, sin
        pulsar 'Manage'. Activar, comprar o iniciar sesion lo hace la persona.
        """
        a = self.cad.app()
        if _reintentar(lambda: a.Documents.Count) == 0:
            return {"autocad": a.Caption, "version": a.Version, "dibujo": None,
                    "aviso": "AutoCAD no tiene dibujos abiertos: use ar_nuevo_dibujo."}
        d = self.cad.doc()
        apps = [d.RegisteredApplications.Item(i).Name for i in range(d.RegisteredApplications.Count)]
        res = {"autocad": a.Caption, "version": a.Version, "dibujo": d.Name, "ruta": d.FullName,
               "guardado": bool(d.Saved), "libre": self.cad.inactivo(),
               "dialogos_abiertos": [x["titulo"] for x in self.cad.dialogos()],
               "autorebar_en_este_dibujo": APP_BARRA in apps,
               "unidades_insercion": d.GetVariable("INSUNITS"),
               "barras": len(self.cad.seleccionar_por_xdata(APP_BARRA)),
               "marcas": len(self.cad.seleccionar_por_xdata(APP_MARCA))}
        if not res["autorebar_en_este_dibujo"]:
            r = self._comando(["_AutoRebar"], espera=15)
            res["inicio_autorebar"] = r["transcripcion"][-3:]
            res["autorebar_en_este_dibujo"] = any("AutoRebar" in x for x in r["transcripcion"])
        if leer_licencia:
            self._comando(["_arLicense"], dialogo_esperado="license", espera=10)
            f = self.cad.formulario("license monitor", volcar=True)
            res["licencia"] = [x.split("\t", 3)[-1] for x in f["salida"] if x.startswith("CONTROL")]
            for dlg in self.cad.dialogos():
                if "license" in dlg["titulo"].lower():
                    self.cad.cerrar_dialogo(dlg["hwnd"])
        return res

    @herramienta
    def ar_cerrar_dialogos(self, titulo_contiene: str = "") -> dict:
        """Cierra con la X (WM_CLOSE) las ventanas modales de AutoCAD/AutoRebar que estorban.

        No pulsa botones: no acepta, no activa licencias ni inicia sesion. Util cuando
        un comando de pago abre 'AutoCAD Message', 'Login' o el monitor de licencia.
        """
        cerrados = []
        for _ in range(4):
            ds = [x for x in self.cad.dialogos() if titulo_contiene.lower() in x["titulo"].lower()]
            if not ds:
                break
            for x in ds:
                self.cad.cerrar_dialogo(x["hwnd"])
                cerrados.append(x["titulo"])
            time.sleep(1.0)
        return {"cerrados": cerrados, "libre": self.cad.inactivo()}

    @herramienta
    def ar_nuevo_dibujo(self, plantilla: str = "acadiso.dwt") -> dict:
        """Abre un dibujo nuevo (por defecto la plantilla metrica acadiso.dwt) y carga AutoRebar en el."""
        a = self.cad.app()
        d = _reintentar(lambda: a.Documents.Add(plantilla))
        time.sleep(1.0)
        r = self._comando(["_AutoRebar"], espera=20)
        return {"dibujo": d.Name, "autorebar": r["transcripcion"][-3:], "estado": r["estado"]}

    @herramienta
    def ar_guardar(self, ruta: str = "") -> dict:
        """Guarda el dibujo activo. Con ruta (.dwg absoluta) hace Guardar como; sin ruta, guarda en su sitio."""
        d = self.cad.doc()
        if ruta:
            ruta = os.path.abspath(ruta)
            os.makedirs(os.path.dirname(ruta), exist_ok=True)
            _reintentar(lambda: d.SaveAs(ruta))
        else:
            if not d.FullName:
                raise ValueError("El dibujo no tiene ruta todavia: pase 'ruta'.")
            _reintentar(lambda: d.Save())
        return {"guardado": d.FullName}

    # ------------------------------------------------------------ crear
    @herramienta
    def ar_crear_barra(self, diametro: float | str, puntos: list, recubrimiento: float = 0.0) -> dict:
        """Dibuja una barra de AutoRebar por los puntos dados (comando Rebar).

        diametro: mm (16) o pulgadas ('3/4"'). puntos: [[x,y], ...] en mm, esquinas
        vivas del eje; AutoRebar redondea los dobleces. Con recubrimiento > 0 usa
        offRebar: los puntos son entonces la cara del concreto y la barra queda
        desplazada hacia adentro. Devuelve el handle y la longitud de corte.
        """
        d = calculo.diametro_mm(diametro)
        if len(puntos) < 2:
            raise ValueError("una barra necesita al menos 2 puntos")
        antes = self._handles(APP_BARRA)
        if recubrimiento > 0:
            resp = ["_offRebar", repr(d), repr(float(recubrimiento))]
        else:
            resp = ["_Rebar", repr(d)]
        resp += [punto(p) for p in puntos] + [""]
        r = self._comando(resp)
        nuevos = self._nuevo(APP_BARRA, antes)
        if not nuevos:
            r.setdefault("error", "AutoRebar no creo la barra.")
            return r
        return {"estado": r["estado"], **self._barra(nuevos[-1])}

    @herramienta
    def ar_barra_desde_polilinea(self, handle: str, diametro: float | str) -> dict:
        """Convierte una polilinea 2D existente en barra de AutoRebar (comando polRebar)."""
        d = calculo.diametro_mm(diametro)
        antes = self._handles(APP_BARRA)
        r = self._comando(["_polRebar", repr(d), por_handle(handle)])
        nuevos = self._nuevo(APP_BARRA, antes)
        if not nuevos:
            r.setdefault("error", "AutoRebar no convirtio la polilinea.")
            return r
        return {"estado": r["estado"], **self._barra(nuevos[-1])}

    @herramienta
    def ar_crear_estribo(self, diametro: float | str, recubrimiento: float, esquina_gancho: list, esquina_opuesta: list) -> dict:
        """Dibuja un estribo rectangular cerrado con ganchos a 135 grados (comando Stirrup).

        Las dos esquinas son las del CONCRETO (seccion b x h); el gancho queda en la
        primera. AutoRebar descuenta el recubrimiento y calcula los ganchos con su
        criterio (arSettings > Stirrups).
        """
        d = calculo.diametro_mm(diametro)
        antes = self._handles(APP_BARRA)
        r = self._comando(["_Stirrup", repr(d), repr(float(recubrimiento)),
                           punto(esquina_gancho), punto(esquina_opuesta)])
        nuevos = self._nuevo(APP_BARRA, antes)
        if not nuevos:
            r.setdefault("error", "AutoRebar no creo el estribo.")
            return r
        return {"estado": r["estado"], **self._barra(nuevos[-1])}

    @herramienta
    def ar_crear_barra_en_seccion(self, diametro: float | str, punto_centro: list) -> dict:
        """Dibuja una barra vista en seccion (circulo con cruz; comando Crosshair) centrada en el punto."""
        d = calculo.diametro_mm(diametro)
        antes = self._handles(APP_PUNTO)
        r = self._comando(["_Crosshair", repr(d), punto(punto_centro), ""])
        nuevos = self._nuevo(APP_PUNTO, antes)
        if not nuevos:
            r.setdefault("error", "AutoRebar no creo la barra en seccion.")
            return r
        return {"estado": r["estado"], "handle": nuevos[-1].Handle, "diametro_mm": d}

    @herramienta
    def ar_crear_marca(self, handle_barra: str, punto_insercion: list, punto_final: list = None,
                       etiqueta: str = "", cantidad: int = 1, separacion: float = 0.0,
                       rango_m: float = 0.0, nota: str = "") -> dict:
        """Pone la marca (rotulo) de una barra; la planilla cuenta lo que dicen las marcas.

        cantidad: numero de barras iguales. Si da rango_m y separacion (mm), AutoRebar
        calcula la cantidad como cantidad x (1 + rango/separacion) y rotula ∅/sep.
        etiqueta: letras que van delante del numero de marca (p. ej. 'V1S').
        Una barra sin marca NO entra en la planilla.
        """
        antes = self._handles(APP_MARCA)
        resp = ["_Mark", por_handle(handle_barra), punto(punto_insercion),
                punto(punto_final) if punto_final else ""]
        r = self._comando(resp)
        nuevos = self._nuevo(APP_MARCA, antes)
        if not nuevos:
            r.setdefault("error", "AutoRebar no creo la marca.")
            return r
        h = nuevos[-1].Handle
        e = self._editar(h, "Edit Mark", self._campos_marca(etiqueta, cantidad, separacion, rango_m, nota, None),
                         "buttonOk")
        if e.get("error"):
            return {"handle": h, **e}
        m = self._marca(self.cad.doc().HandleToObject(h))
        return {"estado": e["estado"], "vista_previa": e["vista_previa"], **m}

    @staticmethod
    def _campos_marca(etiqueta, cantidad, separacion, rango_m, nota, numero):
        poner = {}
        if etiqueta is not None:
            poner["TextBoxMarkTag"] = etiqueta
        if numero is not None:
            poner["TextBoxMarkNum"] = int(numero)
        if cantidad is not None:
            poner.update({"textBox_n": int(cantidad), "textBox_a": 1, "textBox_b": 0})
        if separacion is not None:
            poner["textBoxSpacing_cu"] = ("%g" % separacion)
        if rango_m is not None:
            poner["textBoxRange_cu"] = ("%g" % rango_m)
        if nota is not None:
            poner["TextBoxNote"] = nota
        return poner

    # ------------------------------------------------------------ editar
    @herramienta
    def ar_editar_marca(self, handle: str, etiqueta: str = None, numero: int = None, cantidad: int = None,
                        separacion: float = None, rango_m: float = None, nota: str = None) -> dict:
        """Cambia datos de una marca por su formulario 'Edit Mark'. Solo se tocan los campos que se pasen."""
        poner = self._campos_marca(etiqueta, cantidad, separacion, rango_m, nota, numero)
        if not poner:
            raise ValueError("no hay nada que cambiar")
        e = self._editar(handle, "Edit Mark", poner, "buttonOk")
        if e.get("error"):
            return e
        return {**e, **self._marca(self.cad.doc().HandleToObject(handle))}

    @herramienta
    def ar_editar_barra(self, handle: str, diametro: float | str = None, acero: str = None) -> dict:
        """Cambia el diametro o el tipo de acero de una barra por su formulario 'Edit Rebar'."""
        poner = {}
        if diametro is not None:
            poner["TextBoxDiameter"] = "%g" % calculo.diametro_mm(diametro)
        if acero is not None:
            poner["TextBoxTypeOfSteel"] = acero
        if not poner:
            raise ValueError("no hay nada que cambiar")
        e = self._editar(handle, "Edit Rebar", poner, "ButtonOk")
        if e.get("error"):
            return e
        return {**e, **self._barra(self.cad.doc().HandleToObject(handle))}

    @herramienta
    def ar_borrar(self, handles: list) -> dict:
        """Borra del dibujo los objetos con esos handles (barras o marcas). Se deshace con U en AutoCAD."""
        d = self.cad.doc()
        hechos = []
        for h in handles:
            d.HandleToObject(str(h)).Delete()
            hechos.append(h)
        return {"borrados": hechos}

    @herramienta
    def ar_ajustes(self, acero: str = None, mandril_n1: float = None, mandril_n2: float = None,
                   mandril_limite_mm: float = None, escala_planilla: int = None, leer: bool = False) -> dict:
        """Lee o cambia ajustes de AutoRebar del dibujo activo por el formulario arSettings.

        acero: tipo de acero de las barras NUEVAS (por defecto 'B450C'; en RD p. ej. 'G60').
        mandril: D = n1*d si d <= limite, si no n2*d (por defecto 4, 7 y 16 mm, Eurocodigo 2).
        Cambia la longitud de corte de todo el dibujo. Con leer=True devuelve los valores.
        """
        r = self._comando(["_arSettings"], dialogo_esperado="AutoRebar Settings", espera=12)
        if r["estado"] != "dialogo":
            r.setdefault("error", "No se abrio el formulario de ajustes.")
            return r
        t = "AutoRebar Settings"
        res = {}
        poner = {}
        if acero is not None:
            poner["TextBoxTypeOfSteel"] = acero
        if mandril_n1 is not None:
            poner["TextBoxDiameterMultiplier1"] = "%g" % mandril_n1
        if mandril_n2 is not None:
            poner["TextBoxDiameterMultiplier2"] = "%g" % mandril_n2
        if mandril_limite_mm is not None:
            poner["TextBoxDiameterLimit_mm"] = "%g" % mandril_limite_mm
        if poner or leer:
            f = self.cad.formulario(t, poner={"TabPageRebars": 1, **poner}, volcar=leer)
            if not f["ok"]:
                self.cad.formulario(t, pulsar="ButtonCancel")
                return {"error": "No se pudo rellenar la pestana Rebars; se cancelo.", "detalle": f["salida"]}
            res["rebars"] = [x.split("\t")[2:] for x in f["salida"] if x.startswith(("PUESTO", "CONTROL\tEdit"))]
        if escala_planilla is not None:
            f = self.cad.formulario(t, poner={"TabPageBBS": 1, "TextBoxBbsScale": int(escala_planilla)})
            if not f["ok"]:
                self.cad.formulario(t, pulsar="ButtonCancel")
                return {"error": "No se pudo rellenar la pestana BBS; se cancelo.", "detalle": f["salida"]}
        cambia = bool(poner) or escala_planilla is not None
        self.cad.formulario(t, pulsar="ButtonOk" if cambia else "ButtonCancel")
        fin = time.time() + 8
        while time.time() < fin and not self.cad.inactivo():
            time.sleep(0.2)
        res["estado"] = "ok" if self.cad.inactivo() else "colgado"
        res["guardado"] = cambia
        return res

    # ------------------------------------------------------------ leer
    @herramienta
    def ar_listar(self) -> dict:
        """Lista las barras y marcas de AutoRebar del dibujo, con la longitud de corte calculada a mano.

        'cantidad_estimada' de cada marca es n x (a + b + rango/separacion), deducida
        del formulario; la cantidad oficial es la del CSV (ar_exportar_csv).
        """
        barras = [self._barra(e) for e in self.cad.seleccionar_por_xdata(APP_BARRA)]
        marcas = [self._marca(e) for e in self.cad.seleccionar_por_xdata(APP_MARCA)]
        con_marca = {m["barra"] for m in marcas}
        return {"barras": barras, "marcas": marcas,
                "barras_sin_marca": [b["handle"] for b in barras if b["handle"] not in con_marca]}

    @herramienta
    def ar_planilla(self, punto_insercion: list = None) -> dict:
        """Crea o actualiza la planilla de despiece global (comando BBS) y devuelve sus textos.

        La primera vez necesita punto_insercion [x, y]. La planilla es un bloque
        'AutoRebar_BBS_Global' hecho de textos y polilineas normales.
        """
        d = self.cad.doc()
        existe = any(e.ObjectName == "AcDbBlockReference" and e.Name == BLOQUE_BBS
                     for e in self._refs_bbs(d))
        if not existe and not punto_insercion:
            raise ValueError("todavia no hay planilla: pase punto_insercion [x, y]")
        resp = ["_BBS"] + ([punto(punto_insercion)] if punto_insercion else [])
        r = self._comando(resp, espera=40)
        if r.get("error"):
            if r["estado"] == "colgado" and not punto_insercion:
                r["error"] = "BBS pidio punto de insercion: pase punto_insercion [x, y]."
            return r
        return {"estado": r["estado"], **self._leer_planilla(d)}

    def _refs_bbs(self, d):
        nombre = "CDCRD_AREB_BBS"
        try:
            d.SelectionSets.Item(nombre).Delete()
        except Exception:
            pass
        import pythoncom
        from win32com.client import VARIANT
        ss = d.SelectionSets.Add(nombre)
        try:
            ss.Select(5, None, None, VARIANT(pythoncom.VT_ARRAY | pythoncom.VT_I2, [0, 2]),
                      VARIANT(pythoncom.VT_ARRAY | pythoncom.VT_VARIANT, ["INSERT", BLOQUE_BBS]))
            return [ss.Item(i) for i in range(ss.Count)]
        finally:
            ss.Delete()

    def _leer_planilla(self, d):
        try:
            blk = d.Blocks.Item(BLOQUE_BBS)
        except Exception:
            return {"planilla": None, "aviso": "no hay planilla en el dibujo"}
        textos = []
        for i in range(blk.Count):
            e = blk.Item(i)
            if e.ObjectName in ("AcDbText", "AcDbMText"):
                p = e.InsertionPoint
                textos.append((round(-p[1], 1), round(p[0], 1), e.TextString))
        filas, y_fila = [], None
        for y, x, s in sorted(textos):
            if y_fila is None or abs(y - y_fila) > 1.0:
                filas.append([])
                y_fila = y
            filas[-1].append(s)
        total = None
        for f in filas:
            for s in f:
                if "=" in s and "kg" in s.lower():
                    try:
                        total = float(s.split("=")[1].lower().replace("kg", "").strip())
                    except ValueError:
                        pass
        return {"planilla": filas, "total_kg_rotulado": total}

    @herramienta
    def ar_leer_planilla(self) -> dict:
        """Devuelve los textos de la planilla de despiece ya insertada, fila por fila, y su total en kg."""
        return self._leer_planilla(self.cad.doc())

    @herramienta
    def ar_exportar_csv(self, ruta: str) -> dict:
        """Exporta la lista de barras de todas las marcas a CSV (comando BarList) y la devuelve leida.

        Es la fuente oficial de cantidades, longitudes de corte y pesos. AutoRebar abre
        el CSV en Excel al terminar: la herramienta cierra ese libro (y solo ese). Necesita
        FILEDIA=0 para que AutoCAD pida la ruta por la linea de comandos; se pone y
        se restaura.
        """
        ruta = os.path.abspath(ruta)
        if not ruta.lower().endswith(".csv"):
            ruta += ".csv"
        os.makedirs(os.path.dirname(ruta), exist_ok=True)
        # AutoRebar abre el CSV con el programa por defecto (Excel) al terminar, y Excel lo
        # bloquea. Se exporta a un temporal de nombre unico, se copia al destino y se cierra
        # solo ese libro.
        tmp = os.path.join(tempfile.gettempdir(), "cdcrd_barlist_%d_%d.csv" % (os.getpid(), int(time.time())))
        excel_antes = self._excel_abierto()
        d = self.cad.doc()
        filedia = d.GetVariable("FILEDIA")
        d.SetVariable("FILEDIA", 0)
        try:
            r = self._comando(["_BarList", tmp.replace("\\", "/")], espera=30)
        finally:
            try:
                _reintentar(lambda: d.SetVariable("FILEDIA", filedia), intentos=12)
            except Exception:
                pass
        if r.get("error"):
            return r
        if not os.path.exists(tmp):
            return {"error": "AutoRebar no escribio el CSV.", "transcripcion": r["transcripcion"]}
        shutil.copyfile(tmp, ruta)
        res = {"csv": ruta, **calculo.leer_csv_barlist(ruta)}
        res["excel"] = self._cerrar_libro(tmp, excel_antes)
        try:
            os.remove(tmp)
        except OSError:
            pass
        return res

    @staticmethod
    def _excel_abierto():
        import win32gui
        hay = []
        win32gui.EnumWindows(lambda h, _: hay.append(h) if win32gui.GetClassName(h) == "XLMAIN" else True, None)
        return bool(hay)

    @staticmethod
    def _cerrar_libro(ruta, excel_antes, espera=8.0):
        """Cierra la ventana de Excel del libro 'ruta' (el que AutoRebar acaba de abrir).

        Se busca por titulo (cada libro tiene su ventana XLMAIN) y se cierra con WM_CLOSE;
        el libro no tiene cambios, asi que Excel no pregunta. No toca otros libros.
        """
        import win32con
        import win32gui
        base = os.path.splitext(os.path.basename(ruta))[0].lower()
        fin = time.time() + espera
        while time.time() < fin:
            hallados = []

            def cb(h, _):
                if win32gui.GetClassName(h) == "XLMAIN" and win32gui.GetWindowText(h).lower().startswith(base):
                    hallados.append(h)
                return True
            win32gui.EnumWindows(cb, None)
            if hallados:
                for h in hallados:
                    win32gui.PostMessage(h, win32con.WM_CLOSE, 0, 0)
                time.sleep(1.0)
                return "AutoRebar abrio el CSV en Excel; se cerro esa ventana."
            time.sleep(0.5)
        return "no se vio que el CSV se abriera en Excel"

    @herramienta
    def ar_verificar_pesos(self, ruta_csv: str, tolerancia_pct: float = 0.5) -> dict:
        """Compara el peso de AutoRebar (CSV de BarList) con un calculo a mano independiente.

        A mano: longitud de corte desde los vertices de cada barra (tramos menos la
        correccion de cada doblez) x cantidad de la marca x pi*d^2/4 x 7850 kg/m3.
        """
        ex = calculo.leer_csv_barlist(os.path.abspath(ruta_csv))
        d = self.cad.doc()
        por_marca = {}
        for e in self.cad.seleccionar_por_xdata(APP_MARCA):
            m = self._marca(e)
            por_marca.setdefault(m["marca"], []).append(m)
        filas, tot_mano, tot_ar = [], 0.0, 0.0
        for f in ex["filas"]:
            ms = por_marca.get(f["marca"], [])
            if not ms:
                filas.append({"marca": f["marca"], "aviso": "marca del CSV no encontrada en el dibujo"})
                continue
            b = self._barra(d.HandleToObject(ms[0]["barra"]))
            cant = sum(m["cantidad_estimada"] for m in ms)
            lon = b.get("longitud_corte_a_mano_mm")
            if lon is None:
                filas.append({"marca": f["marca"], "aviso": "barra con arcos: sin calculo a mano"})
                continue
            kg = calculo.masa_lineal(b["diametro_mm"]) * lon / 1000.0 * cant
            tot_mano += kg
            tot_ar += f["kg_total"] or 0.0
            dif = (f["kg_total"] - kg) / kg * 100.0 if kg else 0.0
            filas.append({"marca": f["marca"], "diametro_mm": b["diametro_mm"],
                          "longitud_mano_mm": lon, "longitud_autorebar_mm": f["longitud_corte"],
                          "cantidad_mano": cant, "cantidad_autorebar": f["cantidad"],
                          "kg_mano": round(kg, 2), "kg_autorebar": f["kg_total"], "dif_pct": round(dif, 2),
                          "cuadra": abs(dif) <= tolerancia_pct})
        dif = (tot_ar - tot_mano) / tot_mano * 100.0 if tot_mano else 0.0
        return {"filas": filas, "total_mano_kg": round(tot_mano, 2), "total_autorebar_kg": round(tot_ar, 2),
                "dif_pct": round(dif, 3), "cuadra": bool(filas) and all(x.get("cuadra") for x in filas)}

    # ------------------------------------------------------------ enlace con el armado de ETABS
    @herramienta
    def ar_dibujar_armado(self, elementos: list, solo_plan: bool = False) -> dict:
        """Dibuja con AutoRebar el armado de vigas y columnas ya decidido (p. ej. por la skill
        armado-porticos-desde-etabs a partir de ETABS): barras, estribos y marcas con cantidades.

        elementos: lista de {"tipo": "viga"|"columna", ...} en mm (ver README, 'Formato de armado').
        Con solo_plan=True devuelve las operaciones sin tocar AutoCAD, para revisarlas antes.
        No decide acero: solo dibuja lo que se le da.
        """
        ops = []
        for el in elementos:
            if el.get("tipo") == "viga":
                ops += calculo.despiece_viga(el)
            elif el.get("tipo") == "columna":
                ops += calculo.despiece_columna(el)
            else:
                raise ValueError("tipo de elemento desconocido: %r" % (el.get("tipo"),))
        if solo_plan:
            return {"operaciones": ops}
        d = self.cad.doc()
        hechos, errores = [], []
        self._capa(d, CAPA_CONCRETO)
        for op in ops:
            if op["tipo"] == "concreto":
                self._polilinea(d, op["puntos"], CAPA_CONCRETO, cerrada=True)
                continue
            antes_b, antes_m = self._handles(APP_BARRA), self._handles(APP_MARCA)
            if op["tipo"] == "barra":
                r = self._comando(["_Rebar", repr(op["diametro_mm"])] + [punto(p) for p in op["puntos"]] + [""])
            else:
                r = self._comando(["_Stirrup", repr(op["diametro_mm"]), repr(op["recubrimiento"]),
                                   punto(op["esquina_gancho"]), punto(op["esquina_opuesta"])])
            nb = self._nuevo(APP_BARRA, antes_b)
            if not nb:
                errores.append({"op": op.get("nota"), "detalle": r})
                if r["estado"] == "dialogo_inesperado":
                    break
                continue
            barra = self._barra(nb[-1])
            ini = op["marca_en"] or barra["vertices"][len(barra["vertices"]) // 2]
            r = self._comando(["_Mark", por_handle(barra["handle"]), punto(ini), punto(op["marca_hasta"])])
            nm = self._nuevo(APP_MARCA, antes_m)
            if not nm:
                errores.append({"op": op.get("nota"), "detalle": r, "barra": barra["handle"]})
                if r["estado"] == "dialogo_inesperado":
                    break
                continue
            e = self._editar(nm[-1].Handle, "Edit Mark",
                             self._campos_marca(op["etiqueta"], op["cantidad"], op.get("separacion", 0.0),
                                                0.0, op.get("nota", ""), op.get("numero")), "buttonOk")
            if e.get("error"):
                errores.append({"op": op.get("nota"), "detalle": e})
                continue
            hechos.append({"nota": op.get("nota"), "barra": barra["handle"], "marca": nm[-1].Handle,
                           "diametro_mm": barra["diametro_mm"], "cantidad": op["cantidad"],
                           "longitud_corte_a_mano_mm": barra["longitud_corte_a_mano_mm"],
                           "rotulo": e.get("vista_previa")})
        try:
            self.cad.app().ZoomExtents()
        except Exception:
            pass
        mano = calculo.peso_a_mano([{"diametro_mm": h["diametro_mm"], "longitud_mm": h["longitud_corte_a_mano_mm"],
                                     "cantidad": h["cantidad"]} for h in hechos
                                    if h["longitud_corte_a_mano_mm"]])
        return {"dibujados": hechos, "errores": errores, "peso_a_mano_kg": mano["total_kg"]}

    @staticmethod
    def _capa(d, nombre):
        try:
            d.Layers.Item(nombre)
        except Exception:
            d.Layers.Add(nombre).color = 8

    @staticmethod
    def _polilinea(d, puntos, capa, cerrada=False):
        import pythoncom
        from win32com.client import VARIANT
        plano = [float(v) for p in puntos for v in p[:2]]
        pl = d.ModelSpace.AddLightWeightPolyline(VARIANT(pythoncom.VT_ARRAY | pythoncom.VT_R8, plano))
        pl.Closed = cerrada
        pl.Layer = capa
        return pl

    # ------------------------------------------------------------ escape
    @herramienta
    def ar_comando(self, respuestas: list, confirmar: bool = False, espera: float = 25.0) -> dict:
        """Lanza cualquier comando de AutoRebar o AutoCAD con sus respuestas, para lo que no tiene herramienta.

        respuestas: textos en orden, el primero es el comando ('_linCrosshairs'); cada
        uno se termina con Enter; '' es Enter solo. Puntos como 'x,y'; un objeto por
        handle como '(handent "2F4")'. Requiere confirmar=True. Devuelve la
        transcripcion de la linea de comandos. Si el comando abre un formulario se
        devuelve estado 'dialogo_inesperado' y la ventana queda abierta.
        """
        if not confirmar:
            return {"error": "ar_comando escribe en el dibujo: repita con confirmar=True.",
                    "se_enviaria": respuestas}
        return self._comando([str(x) for x in respuestas], espera=espera)
