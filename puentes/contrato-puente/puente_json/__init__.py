"""Contrato puente.json 1.0: validador, huella del modelo y computos. Sin dependencias."""
from .comparar import comparar
from .computos import a_csv, computar
from .esquema import RUTA_ESQUEMA, cargar_esquema, comprobar
from .validar import Resultado, area_viga_i, cargar, foto_al_dia, huella_de, longitud_perfil, validar

VERSION = "1.0"

__all__ = ["VERSION", "RUTA_ESQUEMA", "Resultado", "a_csv", "area_viga_i", "cargar", "cargar_esquema", "comparar", "comprobar",
           "computar", "foto_al_dia", "huella_de", "longitud_perfil", "validar"]
