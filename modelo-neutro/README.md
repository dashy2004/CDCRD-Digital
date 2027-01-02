# Modelo neutro de estructura (`cdcrd-modelo-neutro`, versión 0)

Archivo intermedio entre programas de cálculo y de modelado. Cada programa tiene un **lector**
(programa → neutro) y un **escritor** (neutro → programa). Ningún escritor sabe de qué programa vino
el modelo. La versión 0 cubre solo el primer recorrido: barras de ETABS a CYPE Connect.

Estado: propuesta en revisión entre la desktop (Python) y la laptop (Rust). No está publicada.

## Reglas

- JSON en UTF-8. Unidades fijas y escritas en `unidades`: m, kN, kN·m, MPa, kN/m³, grados.
- Lo que un lector no leyó va en `null` y se dice en `avisos`. No se inventa ni se rellena con cero.
- Una clave desconocida es un error. Todas las claves de un elemento son obligatorias.
- Cada elemento lleva `id` (propio y estable) y `origen` `{programa, tipo, nombre, guid}`.
- `representacion`: `"analitica"` (barras entre nudos) o `"fisica"` (piezas). Pasar de una a otra es
  una herramienta aparte, no una lectura.
- Cada escritura devuelve un informe: `igual`, `equivalente` (con qué y por qué) y `sin_equivalente`.

## Campos

| Bloque | Campos |
|---|---|
| cabecera | `contrato`, `version`, `representacion`, `unidades`, `origen` `{programa, archivo}`, `avisos` |
| `materiales` | `id`, `origen`, `tipo` (acero, hormigon, otro), `E_MPa`, `poisson`, `alfa`, `peso_kN_m3`, `fy_MPa`, `fu_MPa` |
| `secciones` | `id`, `origen`, `material`, `forma` (I, tubo_circular, tubo_rectangular, otra), `catalogo`, `serie`, `medidas_m`, `propiedades` (área e inercias según el programa de origen) |
| `nudos` | `id`, `origen`, `x`, `y`, `z`, `apoyo` (`null` o `{impedidos: {ux…rz}, muelles}`) |
| `barras` | `id`, `origen`, `tipo` (columna, viga, diagonal), `nudo_i`, `nudo_j`, `seccion`, `eje_2`, `eje_2_origen` (calculado o leido), `giro_origen_grados`, `punto_insercion`, `desfases_m`, `articulaciones` (`{i, j}` con p, v2, v3, t, m2, m3; true = suelto) |
| `listas_autoseleccion` | nombres de las listas de perfiles; no son secciones, y una barra que apunte a una es una falta |
| `casos` | `id`, `origen`, `tipo` |
| `combinaciones` | `id`, `origen`, `tipo` (suma, envolvente, srss), `terminos` `[{caso, factor}]` |
| `resultados.esfuerzos_barras` | `convenio` y `filas` `[{barra, caso, paso, posicion_m, P, V2, V3, T, M2, M3}]` |
| `espectro` | sin definir todavía |

**Ejes locales.** Eje 1 del nudo i al j. Eje 2, el vector `eje_2` en ejes globales. Eje 3 = 1 × 2.
`giro_origen_grados` es solo el dato del programa de origen; quien escribe usa `eje_2`.

**Esfuerzos.** Internos, en los ejes locales 1-2-3, con el convenio de CSI: `P` positivo en tracción.
`posicion_m` se mide desde el nudo i.

## Lo que la versión 0 no tiene

Losas, muros, cargas, masas, espectro, resultados de sismo y piezas físicas. Entran cuando dos
programas los usen.

## Ejemplos (`ejemplos/`, todo inventado)

- `portico3d.e2k` y `portico3d_esfuerzos.csv`: entrada de ETABS.
- `portico3d.neutro.json`: el modelo neutro que debe salir.
- `portico3d.esperado.cype-connect.*.json` e `.informe.json`: lo que debe escribir el escritor.

## Código (Python, en `mcp/cype/` por ahora)

| Pieza | Función |
|---|---|
| Lector de ETABS (texto) | `modelo_neutro.desde_etabs`, `leer_esfuerzos_etabs` |
| Lector de CYPE Connect | `cype_connect_lector.desde_cype_connect` |
| Escritor de CYPE Connect | `json_cype_connect.geometria`, `esfuerzos` |
| Validador | `modelo_neutro.validar` |

## Comprobado contra ETABS 24.0.0 (pórtico y viga inventados)

- **Ejes:** `eje_2` calculado = columna 2 de `FrameObj.GetTransformationMatrix`, en 7 barras (dos giradas).
- **Orden de extremos:** ETABS guarda las diagonales con el nudo i abajo aunque se creen al revés.
  Un lector por OAPI debe leer los extremos con `FrameObj.GetPoints`, no suponerlos.
- **Momentos:** la acción de la barra sobre el nudo i es `T·e1 − M2·e2 + M3·e3`. El M2 de CSI va al
  revés que la componente del vector (dM2/dx = −V3). Con eso cierran fuerzas y momentos en los nudos.
- **«PINNED»:** M2 y M3 sueltos en los dos extremos; la torsión queda unida.
- **Peso propio y tramo rígido:** ETABS no pesa el tramo rígido. Una viga de 6 m da 43.80 kN de
  reacción sin desfases y 36.50 kN con 0.5 m por lado (5/6). La carga repartida aplicada sí cuenta
  en toda la longitud, y la parte que cae en el tramo rígido llega directa al nudo: no aparece en
  los esfuerzos de la primera estación. La herramienta la da aparte como «carga directa».
- **`RunAnalysis` devuelve 1** si algún caso no corre (por ejemplo, Modal sin masa, estado 2). Regla:
  resultados válidos solo si todos los casos pedidos están en estado 4 y el registro no trae errores.
