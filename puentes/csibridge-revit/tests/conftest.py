"""Las pruebas usan el paquete planos_csibridge de ESTE repositorio (puentes/planos-csibridge/src), no una copia
instalada: sus ejemplos se buscan junto al paquete, y una copia instalada en site-packages no los trae."""
import os
import sys

PLANOS = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "planos-csibridge", "src"))
if os.path.isdir(PLANOS) and PLANOS not in sys.path:
    sys.path.insert(0, PLANOS)
