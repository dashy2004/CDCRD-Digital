"""Exportar IFC y DXF por el menu de CSiBridge, bajo el turno. La API no exporta ninguno de los dos.

Los clics los hace exportar_menu.py (ventana.py). Aqui esta lo que los hace seguros entre sesiones: antes del
primer clic se exige el turno, que la instancia y el modelo sean los del turno, que el modelo sea una copia de la
carpeta segura y que la salida sea una ruta nueva dentro de ella; al terminar se comprueba que el archivo del modelo
no cambio. Controlan la pantalla: usarlas pide el permiso de la persona.
"""
from __future__ import annotations

import hashlib
import os

import exportar_menu
from comun import ErrorApi, herramienta, ok

VISTAS = ("", "3d", "xy", "xz", "yz")


def _huella(ruta: str) -> str:
    h = hashlib.sha256()
    with open(ruta, "rb") as f:
        for trozo in iter(lambda: f.read(1 << 20), b""):
            h.update(trozo)
    return h.hexdigest()


class ExportarPorMenu:
    """Mixin de Bridge: usa _modelo(), _en_carpeta_segura(), _ruta_nueva() y self._pid."""

    def _por_menu(self, ruta: str, extension: str, exportar) -> dict:
        ruta = self._ruta_nueva(ruta, extension)
        m = self._en_carpeta_segura()           # turno, instancia y modelo del turno; y el modelo, una copia
        modelo = m.GetModelFilename(True)
        if not os.path.isfile(modelo):
            raise ErrorApi("el modelo abierto no esta guardado en disco: %s" % modelo)
        antes = _huella(modelo)
        r = exportar(modelo, ruta, self._pid)   # desde aqui hay clics; si falla, cancela lo abierto y lo dice
        if _huella(modelo) != antes:
            raise ErrorApi("se exporto %s, pero el archivo del modelo CAMBIO durante la exportacion: revise %s"
                           % (ruta, modelo))
        self._modelo()                          # sigue siendo la misma instancia y el mismo modelo
        return ok(**r, modelo=modelo, modelo_intacto=True)

    @herramienta
    def exportar_ifc(self, ruta: str, analitico: bool = False) -> dict:
        """Exporta el modelo abierto a un IFC 4 por el menu File > Export de CSiBridge (la API no lo hace).
        CONTROLA LA PANTALLA: envia clics a la ventana de CSiBridge y contesta sus dialogos; pida permiso a la
        persona antes de usarla. ruta: archivo NUEVO .ifc dentro de la carpeta segura. analitico: modelo de
        analisis en vez del arquitectonico. Exige el turno y un modelo que sea copia de la carpeta segura. Espera
        a que nadie este usando el teclado. No guarda ni cambia el modelo y lo comprueba por su huella. Ante un
        aviso inesperado cancela, lo anota en 'dialogos' y se detiene. Devuelve que elementos trae el IFC."""
        return self._por_menu(ruta, ".ifc", lambda modelo, salida, pid: exportar_menu.exportar_ifc(
            modelo, salida, bool(analitico), pid=pid))

    @herramienta
    def exportar_dxf(self, ruta: str, vista: str = "") -> dict:
        """Exporta el modelo abierto a un DXF por el menu File > Export de CSiBridge (la API no lo hace).
        CONTROLA LA PANTALLA: envia clics a la ventana de CSiBridge y contesta sus dialogos; pida permiso a la
        persona antes de usarla. ruta: archivo NUEVO .dxf dentro de la carpeta segura. vista: '' deja la activa;
        'xy', 'xz' o 'yz' la fijan antes y al final vuelve a 3D. Contesta «No» a tomar capas de otro DXF y acepta
        las capas propuestas. El DXF es geometria de analisis (los cables salen rectos): no sirve como plano.
        Exige el turno y un modelo que sea copia de la carpeta segura. No guarda ni cambia el modelo."""
        if vista not in VISTAS:
            raise ValueError("vista debe ser una de: %s" % ", ".join(repr(v) for v in VISTAS))
        return self._por_menu(ruta, ".dxf", lambda modelo, salida, pid: exportar_menu.exportar_dxf(
            modelo, salida, vista or None, pid=pid))
