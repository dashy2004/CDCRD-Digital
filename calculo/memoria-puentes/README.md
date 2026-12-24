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

Datos de diseño con su fuente, datos del modelo, capturas, cálculo a mano contrastado con el modelo,
resultados, límites de tensión (cumple / no cumple / no evaluado), carga viva por viga, flexión y cortante
últimos, pérdidas diferidas, armadura mínima, flecha de sobrecarga, fatiga y la lista de lo no comprobado. Lo que no se puede leer o calcular se declara; no se supone.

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

Se crea en la carpeta de salida la primera vez, con los datos obligatorios en blanco: hay que completarlos.

### Datos de diseño (`datos_diseno`)

Cada uno es `{"valor": ..., "fuente": "de dónde sale"}`. Sin fuente, o sin un obligatorio, no se genera nada.
`"valor": null` significa «sin decidir»: lo que depende de él sale **NO EVALUADO**.

| Obligatorios | |
|---|---|
| `fc_viga_MPa`, `fc_losa_MPa` | f'c de diseño (puede no ser el del modelo; la memoria avisa) |
| `fci_MPa` | f'ci al tensar; sin él se informa el mínimo que haría falta |
| `exposicion` | `moderada` o `severa` |
| `reparto_viva` | `formula` (fórmulas de reparto) o `modelo` (análisis del modelo, para la flexión) |

Opcionales: `ductos_inyectados`, `phi_w`, `Ep_MPa`, `fpu_MPa`, `fpy_MPa`, `armadura_adherida_superior`,
`sigma_cable_servicio_MPa`. Lo que no se declare y haga falta queda sin evaluar.

### Límites (`limites_archivo`)

Ningún límite va en el código. El archivo JSON trae `limites` (con `id`, `punto`, `sentido`, `coeficiente`,
`base` = `fci`, `sqrt_fci`, `fc`, `phiw_fc`, `sqrt_fc`, `fpy`, `fpu` o `constante`, `tope_MPa`,
`combinacion`, `expresion`, `fuente_U2`), `parametros` (`fpu_MPa`, `fpy_MPa`) y `minimo_fc.valor_MPa`.
Un límite que el generador conoce y el archivo no trae, o la falta de `minimo_fc`, salen **NO EVALUADO**.
El generador solo sabe qué estado del modelo corresponde a cada `id` (`limites.py`, `USO`); ejemplo en
`ejemplo\limites_demo.json`. Ruta absoluta o relativa a la carpeta de `memoria.json`. Una clave desconocida, un
`sentido` o `punto` mal escrito o un `id` repetido rechazan el archivo entero. Si falta la tensión de alguna de
las vigas que se leen, o su serie de etapas viene incompleta, el límite no sale CUMPLE. Con un material de peso
cero ninguna tensión del hormigón sale CUMPLE.

### Resistencia (`resistencia`)

`de_m` (eje de la viga exterior a la cara del bordillo), `cargas_DC` y `cargas_DW` (nombres de las cargas
del modelo, además del peso de viga y losa), `fy_estribos_MPa`, `ducto_mm`, `fuente` y, opcional, `k_fps`.
Las dos listas de cargas son obligatorias (`[]` si no hay) y las cargas del
modelo que no estén en ninguna se avisan. Sin estos datos el capítulo dice qué falta. `de_m` fuera de
−0.30 a 1.70 m marca las fórmulas como fuera de rango; `ducto_mm` debe ser mayor que cero y menor que el alma.

### Pérdidas, flecha y fatiga (`diferidas`, `flecha`, `fatiga`)

Cada dato es `{"valor": ..., "fuente": ...}`; sin él, o con `null`, su capítulo sale sin calcular y lo nombra.

| Bloque | Datos |
|---|---|
| `diferidas` | `humedad_pct`, `t_tesado_dias`, `t_losa_dias`, `t_final_dias`, `k_e` (E = k·√f'c) y `fci_sobre_fc` (solo si `fci_MPa` está sin decidir) |
| `flecha` | `carriles` cargados, `presencia_multiple`, `divisor` (límite luz/divisor) |
| `fatiga` | `camiones` (lista de `{"nombre", "ejes_kN", "separaciones_m", "fuente"}`), `impacto_pct`, `umbral_acero_MPa`, `coef_fisura` |

La armadura mínima no pide datos nuevos. Con un camión de fatiga sin decidir se pueden declarar varios.

### Lo demás

| Clave | Para qué |
|---|---|
| `titulo`, `subtitulo`, `elaboro`, `reviso`, `estado`, `marca`, `aviso` | portada |
| `puente` | cuál, si el modelo tiene varios |
| `alternativas` | `[{"nombre": ..., "datos_diseno": {...}}]`: qué cambia en límites, mínimo de f'c, flexión y servicio |
| `vehiculos_fuente` | de dónde salen los factores que ya llevan los ejes de los vehículos del modelo |
| `casos` | nombres de `servicio_I`, `servicio_III`, `fatiga` y `viva` en el modelo; con varios casos móviles, sin `viva` no hay reparto del modelo |
| `patrones_en_etapas` | `{"valor": [...], "fuente": ...}` si el `datos.json` es anterior a que se leyera |
| `combinaciones` | `{"NOMBRE": [["caso", factor]]}`; se crean solo en la copia propia |
| `casos_resultados` | casos o combinaciones a reportar; vacío = por etapas, móviles y combinaciones |
| `paso_transferencia` | etapa del tesado si la detección automática no sirve |
| `tolerancia_pct`, `tolerancia_tension_pct` | márgenes del contraste |
| `no_comprobado_extra` | líneas propias del proyecto para el último capítulo |
| `capturas` | `false` para no tomarlas |

## Alcance

Un puente de una luz con vigas I prefabricadas. Con otra geometría se leen los datos, pero las fórmulas de
luz simple no se aplican y queda dicho en el último capítulo. El caso de fatiga del modelo, si se indica, debe
traer solo la carga de fatiga **ya multiplicada por 1.50**; el generador le suma la mitad de las permanentes. El
capítulo de fatiga, en cambio, parte de los camiones declarados y aplica él el 1.50.

Pérdidas, armadura mínima, flecha y fatiga son del centro de la luz. No calcula: ductos sin inyectar en flexión y
cortante, cortante horizontal, torsión, anclajes, flechas permanentes, cuña ni tesado por orden. El reparto de
cortante sale siempre de las fórmulas.

## Pruebas

```powershell
python -m pytest calculo\memoria-puentes\tests -q
```

`ejemplo\` tiene datos inventados para probar sin CSiBridge.
