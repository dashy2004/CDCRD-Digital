# Memoria de diseño de puentes desde CSiBridge

Lee el modelo por la API, toma capturas de la ventana de CSiBridge y arma la memoria en Word y PDF.
Es determinista y al ejecutarse no usa internet ni asistentes de IA.

```powershell
pip install -r calculo\memoria-diseno\requirements.txt pywinauto pywin32

# Sobre una COPIA, con CSiBridge abierto y sin modelo (admite una sola instancia; no se arranca otra):
python calculo\memoria-puentes\memoria_puente.py --modelo <modelo.bdb> --salida <carpeta>

# Sobre el modelo ya abierto (solo lectura; debe estar en kN, m, C):
python calculo\memoria-puentes\memoria_puente.py --salida <carpeta>

# Regenerar el documento sin CSiBridge, tras editar memoria.json:
python calculo\memoria-puentes\memoria_puente.py --datos <carpeta>\datos.json --salida <carpeta>
```

La carpeta de salida va **fuera del repositorio**: `datos.json`, capturas y memoria son del proyecto.

## Qué produce

Datos de entrada, capturas, cálculo a mano con sustitución contrastado con el modelo, resultados, cumple /
no cumple y la lista de lo no comprobado. Lo que no se puede leer o calcular se declara; no se supone.

El PDF necesita Microsoft Word (`word_pdf.ps1` de `memoria-diseno`). El DOCX no.

## Capturas

Vista 3D, alzado, extremo (sección), deformada en alzado y diagramas M3 y V2. La API no exporta imágenes: se
fija la vista con clics enviados a la ventana (sin mover el ratón) y se captura con `PrintWindow`
(`mcp/bridge/src/ventana.py`). Calibrado para CSiBridge v27.1, escala de Windows 100 % (96 ppp) y pestaña Home;
la ventana puede no estar maximizada (probado a 1300×850, mínimo 900 de ancho) y si está minimizada se
restaura. Con otra escala o una ventana más estrecha se detiene, y la memoria lo anota como no capturado.
No se captura el diálogo de sección.

## Exportar IFC y DXF

La API tampoco los exporta; `mcp/bridge/src/exportar_menu.py` usa el menú File > Export:

```powershell
python mcp\bridge\src\exportar_menu.py ifc --salida <carpeta>\puente.ifc [--analitico]
python mcp\bridge\src\exportar_menu.py dxf --salida <carpeta>\puente.dxf [--vista 3d|xy|xz|yz]
```

Actúa sobre el modelo abierto (usar una copia), no sobrescribe y comprueba el archivo con `ifcopenshell` o
`ezdxf`. Una vista 2D exporta **solo lo que cae en el plano activo**, no una proyección: para el puente
completo use `--vista 3d`. El DXF refleja lo que está en pantalla (con vista extruida lleva además las polilíneas de las vigas). Los diálogos toman el teclado: espera a que la PC lleve 5 s sin uso.

Con `--modelo`, el original debe estar fuera de `<salida>\trabajo` y la instancia queda vacía al terminar.

## memoria.json

Se crea en la carpeta de salida la primera vez.

| Clave | Para qué |
|---|---|
| `titulo`, `subtitulo`, `elaboro`, `reviso`, `estado`, `marca`, `aviso` | portada |
| `puente` | cuál, si el modelo tiene varios |
| `limites` | criterios de cumple / no cumple: `estado` (`transferencia` o `servicio`), `punto` (`viga_inf`, `viga_sup`, `losa_sup`), `material` (`@viga`, `@losa` o nombre), `sentido`, `factor_fc` o `limite_kPa`, y `fuente`. Sin `fuente` no se evalúa. |
| `combinaciones` | `{"NOMBRE": [["caso", factor]]}`; se crean solo en la copia propia |
| `casos_resultados` | casos o combinaciones a reportar; vacío = por etapas, móviles y combinaciones |
| `paso_transferencia` | etapa del tesado si la detección automática no sirve |
| `tolerancia_pct`, `tolerancia_tension_pct` | márgenes del contraste |
| `capturas` | `false` para no tomarlas |

No hay límites normativos por defecto: los pone el ingeniero y dice de dónde salen.

## Alcance

Un puente de una luz con vigas I prefabricadas. Con otra geometría se leen los datos, pero las fórmulas de
luz simple no se aplican y queda dicho en el último capítulo.

## Pruebas

```powershell
python -m pytest calculo\memoria-puentes\tests -q
```

`ejemplo\` tiene datos inventados para probar sin CSiBridge.
