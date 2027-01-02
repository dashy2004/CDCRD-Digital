# Herramientas de CYPE (Python)

Funciones puras, de archivos a resultado, sobre el modelo neutro de `modelo-neutro/`. No abren
ventanas: lo que maneja CYPE por clics (`cype_gui.py`, `server.py`) va aparte y no entra en la app.
CYPE 2027 no tiene API ni modo por lotes; se le entregan archivos que sus programas saben importar.

| Archivo | Qué hace | Entrada → salida |
|---|---|---|
| `modelo_neutro.py` | Lector de ETABS (texto), validador, equilibrio de nudos | `.e2k` + tabla de esfuerzos → modelo neutro |
| `e2k.py` | Lee el archivo de texto de ETABS | `.e2k` → estructura interna |
| `json_cype_connect.py` | Escritor de CYPE Connect y StruBIM Steel | modelo neutro → `.mgun`, `.mar3du`, copia `.json`, resumen, identificadores |
| `cype_connect_lector.py` | Lector de CYPE Connect (ida y vuelta) | `.mgun` → modelo neutro |
| `esfuerzos_por_caso.py` | Combina esfuerzos por caso con factores; espectrales con ± | tablas por caso → `.mar3du` |
| `para_memoria.py` | Carpeta `cype-uniones` para la memoria (capítulos propios) | modelo + esfuerzos → `capitulo.json`, `datos/`, `origen.json` |
| `ifc_analitico.py` | IFC 2x3 de análisis para CYPE 3D (aún lee ETABS directo) | `.e2k` → `.ifc` |
| `ifc_para_cypecad.py` | Filtra un IFC físico para CYPECAD | `.ifc` → `.ifc` |
| `sismo_cdcrd.py` | Espectro para cargar en CYPE; el cálculo oficial es el de `cdcrd` | Ss, S1, Fa, Fv → tabla |
| `etabs_vivo.py` | Compara ejes locales con ETABS abierto por su OAPI | modelo neutro → informe |

Pruebas: `python -m pytest -q pruebas` (todo con estructuras inventadas). Ejemplo con entrada y
salida esperada: `ejemplos/portico/`.

## Estado de lo comprobado en CYPE

- CYPE Connect 2027.b importa el JSON por StruBIM Uploader (solo deja elegir `*.json`) a través de
  un proyecto de BIMserver.center. Barras, perfiles, material y combinaciones entran.
- Signos: N, Vz y My comprobados en el programa. Vy, Mx y Mz, sin comprobar en CYPE; Mz se fijó
  por equilibrio de momentos con ETABS 24.
- CYPE Connect no recibe apoyos, articulaciones ni cargas: la carpeta de memoria las lista por unión.
