# Contrato `puente.json` 1.0

Una **foto** de un modelo de puente para trabajar sin el programa de análisis abierto. La escribe la herramienta
`exportar_puente_json` del servidor de CSiBridge ([`mcp/bridge`](../../mcp/bridge/README.md)); la leen los planos, Revit,
la memoria y los cómputos. CSiBridge admite una sola instancia y un solo modelo: con la foto, solo quien la toma necesita
el turno, un minuto.

- Esquema: [`puente.schema.json`](puente.schema.json) (JSON Schema 2020-12).
- Ejemplo inventado: [`ejemplos/puente-sintetico-viga-i.json`](ejemplos/puente-sintetico-viga-i.json).
- Paquete `puente_json`: validador, huella, cómputos y comparador. Python 3.10 o posterior, sin dependencias.

## Reglas

- Unidades fijas: kN, m, grados, kPa, kN/m³. Coordenadas globales del modelo, Z hacia arriba.
- Las estaciones se miden sobre el eje. Izquierda y derecha, mirando hacia estaciones crecientes: la **viga 1 es la de la
  izquierda** (con el eje hacia +X, la de +Y).
- En el Bridge Modeler la rasante del eje es la **cara superior de la losa**. Fondo de viga = rasante − `canto_total`.
- Un dato que no se pudo leer va en `null` y se explica en `no_leido` (campo y motivo). **Nunca se inventa.**
- `origen.huella` es el sha256, el tamaño y la fecha del archivo del modelo. Si el archivo cambia, la foto está vieja.
- `extra` queda fuera del contrato. El extractor pone ahí `diagnostico` y, si se piden, `tablas_csibridge` (tablas crudas
  leídas en el mismo turno, para contrastar lo interpretado contra el dato de origen).
- Los campos `*_csibridge` son códigos tal como los da el programa, sin interpretar.

## Bloques

| Bloque | Qué trae |
|---|---|
| `origen` | Programa (`CSiBridge`, `Civil 3D` o `sintetico`), versión, nivel de licencia, archivo, huella, fecha, objeto de puente, si estaba analizado |
| `proyecto` | Opcional; lo pone una persona (nombre, norma, perfil de carga viva). Nada de esto sale del modelo |
| `eje` | Inicio, rumbo y acimut, tramos de planta y de rasante, peraltes, y el documento `eje-puente 1.0` si vino de Civil 3D |
| `luces` | Estaciones, longitud y tablero de cada luz |
| `materiales` | E, ν, α, peso específico, f'c, fy, fu |
| `secciones.vigas` | Viga I: medidas y propiedades (área, inercias, módulos) |
| `secciones.tableros` | Ancho, losa, cartela, n.º de vigas, separaciones, voladizos, canto total, contornos en polígonos |
| `secciones.marcos` | Secciones de cabezales y columnas |
| `apoyos`, `estribos`, `pilas`, `diafragmas` | Grados de libertad, cotas, desfase, dirección, columnas |
| `tendones` | Viga, área, tesado, perfil tabulado (x, y, z, estación), definición del trazado, cargas y pérdidas |
| `patrones`, `cargas`, `carga_viva` | Patrones, cargas del objeto de puente, carriles y vehículos con sus tramos |
| `casos`, `combinaciones` | Tipo, si está analizado, etapas con sus operaciones, términos y factores |
| `resultados` | Reacciones de base, cortes, fuerzas del tablero por corte, fuerzas y tensiones por viga en el centro de luz |
| `terreno` | Opcional: perfil del terreno por el eje, cortes por la línea de cada apoyo y por el centro de cada vano, y sección de la vía |
| `no_leido` | Lo que el extractor no pudo leer o no sabe interpretar |

Fuera del modelo y, por tanto, fuera de la foto: medidas de aparatos de apoyo, cuerpo y zapata de estribos, barandas y
extremos físicos de viga. Quien los necesite los añade como complemento propio.

## Un puente que viene de Civil 3D

Con `origen.programa = "Civil 3D"` la foto describe un puente cuyo eje y terreno salen del dibujo y que todavía no pasó
por el programa de análisis. No lleva huella. `eje.planta` y `eje.rasante` van en `null` (son tramos con códigos de
CSiBridge) y la geometría completa va en `eje.eje_puente`, el documento `eje-puente 1.0`, con sus espirales, rasante y
peraltes. Ese documento se valida con su propio esquema; aquí se comprueba que es de ese formato, que empieza donde el
eje de la foto y que sus apoyos caen en los extremos de las luces. Lo que solo da el análisis va en `null` y en `no_leido`.

`terreno` es opcional: `perfil_eje` (quiebres por el eje, recto entre ellos), `cortes` (por una recta que cruza el eje,
con su giro respecto a la normal; `u` en metros desde el eje, positivo a la derecha) y `via` (puntos del corredor).

## Uso

Desde esta carpeta:

```powershell
python -m puente_json validar ejemplos\puente-sintetico-viga-i.json
```

```powershell
python -m puente_json computos ejemplos\puente-sintetico-viga-i.json
```

| Orden | Qué hace | Código de salida |
|---|---|---|
| `validar foto.json` | Forma y coherencia: referencias, sumas, estaciones | 1 si no es válida |
| `computos foto.json [salida.csv]` | Hormigón de vigas y losa, y acero de tendones, cada partida con su cuenta | — |
| `comparar antes.json despues.json` | Qué cambió entre dos fotos de un puente | 1 si hay diferencias |
| `al-dia foto.json [modelo.bdb]` | Si el modelo sigue siendo el de la foto | 1 si cambió |
| `huella modelo.bdb` | sha256, tamaño y fecha | — |

Desde código:

```python
import puente_json
puente = puente_json.cargar("foto.json")
r = puente_json.validar(puente)        # r.valido, r.errores, r.avisos
computo = puente_json.computar(puente)  # partidas, por_material, resumen, no_computado
```

## Qué comprueba el validador

Forma contra el esquema y, además: luces consecutivas y dentro del eje; tableros y secciones que existen; separaciones y
voladizos que suman el ancho; estribos en los extremos; una pila por apoyo intermedio; cotas de cabezal por debajo del
apoyo; diafragmas dentro de su luz; perfil de cada tendón creciente y de la longitud declarada; patrones, casos y
combinaciones que existen; resultados solo de casos analizados y cortes coherentes; terreno con estaciones crecientes y
cortes dentro del eje. El área por partes de la viga se
contrasta con la del programa y, si difiere más del 0.5 %, avisa.

El validador entiende solo las palabras clave que usa el esquema. Una nueva en el esquema hace fallar la carga: no se
ignora en silencio. Las pruebas lo contrastan con `jsonschema`.

## Cómputos: qué son y qué no

Volumen de hormigón de vigas y losa por luz, longitud y volumen de acero de cada tendón, y totales por material con peso
y masa. Cada partida escribe su cuenta para repetirla a mano. No estima: diafragmas, subestructura y lo que no tenga
medidas en la foto salen en `no_computado` con su motivo. No son un presupuesto.

## Pruebas

```powershell
python -m pytest puentes/contrato-puente/tests
```

## Límites conocidos

- Hecho y probado para tableros de vigas I prefabricadas de sección constante. Vigas T: sin separaciones (la API no las da).
- Peralte distinto de cero, ejes curvos y pilas: se leen con formas no comprobadas en vivo y quedan en `no_leido` o marcadas.
- Una sola familia de resultados: los del tablero por corte y por viga. No hay esfuerzos de subestructura.
