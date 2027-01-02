# Espectro de diseño: qué cambió del R-001 al CDCRD

Compara el Reglamento R-001 (2011) con el Título 2 del Tomo I del CDCRD (2026) en lo que
define el espectro elástico de diseño. Las páginas son las del PDF de cada documento.

- R-001: `r-001-reglamento-sismico.pdf`, 65 páginas, sha256 `79a4e85c…3535` (el que registra
  `corpus-reglamentos/sources.json`).
- CDCRD: Tomo I, Volumen I. Se leyó la edición de junio de 2026 (sha256 `ef4e0489…203c`) y se
  comprobó que la de enero de 2026 trae las mismas figuras. La edición de julio de 2026 que
  citan los datos de `datos/` no estaba en el equipo: **no comprobado contra ella**.

## Resumen

Las fórmulas del espectro no cambian. Cambia **de dónde salen Ss y S1**: el R-001 da un valor
fijo por zona (Tabla 1) y el CDCRD manda leerlos del mapa en el punto del proyecto. Los mapas
son los mismos del R-001. Fuera de la franja norte, leer el mapa da bastante menos que la tabla.

| Punto (sitio clase D) | R-001, Tabla 1 | CDCRD, mapa | SDS R-001 | SDS CDCRD |
|---|---|---|---|---|
| Santo Domingo (18.47, −69.90) | Ss 0.95 · S1 0.55 | Ss 0.63 · S1 0.25 | 0.760 g | 0.535 g |
| Santiago (19.45, −70.69) | Ss 1.55 · S1 0.75 | Ss 1.43 · S1 0.73 | 1.240 g | 1.144 g |

Los valores de mapa salen de `cdcrd espectro`; su precisión está en
[validacion/MAPAS-SISMICOS.md](validacion/MAPAS-SISMICOS.md).

## Tema por tema

| Tema | R-001 (2011) | CDCRD, Tomo I (2026) | Qué cambió |
|---|---|---|---|
| Zonas | Art. 8 y Mapa 1 (pp. 10-11): Zona I si Ss > 0.95 g, Zona II si no; retorno de 2,475 años. Art. 10, Tabla 2 (pp. 11-14): lista por provincia y localidad | 2.9.4.1 y Figura 3 (p. 45): mismo criterio y mismo mapa | Desaparece la lista por localidad. La Figura 3 es el Mapa 1 (coinciden al píxel) |
| Ss y S1 | Art. 9, Tabla 1 (p. 11): Zona I 1.55 g y 0.75 g; Zona II 0.95 g y 0.55 g. El Art. 34 (p. 24) admite «Tabla 1 ó Mapa No. 6» y «Mapa No. 7»; Art. 11 (p. 14) | 2.9.4.2 (pp. 45-46): «deberán tomarse de los mapas» de las Figuras 4 y 5 (pp. 46-47) | **Ya no hay valor por zona: manda el mapa.** Las Figuras 4 y 5 son los Mapas 6 y 7 |
| Clases de sitio | Art. 12, Tabla 3 (pp. 14-15): A a F por Vs, N y Su en kg/cm² | 2.9.1, Tabla 6 (pp. 40-41): A a F por Vs, N y Su en kN/m² | Mismos límites (Vs 1500, 760, 360 y 180 m/s; N 50 y 15); Su pasa a kN/m² (98 y 49). Tabla 6 tomada de `datos/machine/sitio_clasificacion.json`, sin cotejo propio |
| Fa | Art. 21, Tabla 4 (p. 17): columnas de Ss 0.30 a ≥ 0.90 | 2.9.2, Tabla 7 (p. 44): columnas de 0.50 a ≥ 0.90 | Se quitan las columnas 0.30 y 0.40. Un valor cambia: clase D con Ss = 0.50 pasa de 1.4 a 1.30 |
| Fv | Art. 21, Tabla 5 (p. 17) | 2.9.2, Tabla 8 (p. 44) | Idénticas |
| Factores por zona | Tabla 6 (p. 17): Fa y Fv para los valores de la Tabla 1 | No existe | Era la última columna de las Tablas 4 y 5 |
| Sitio E y F | Nota b de las Tablas 4 y 5: F pide análisis dinámico del suelo | 2.9.3 y 2.9.3.1 (pp. 44-45): F pide evaluación específica; excepciones para clase E | Las excepciones de la clase E son nuevas |
| SDS y SD1 | Art. 34 (p. 24): SDS = 2/3·Fa·Ss, SD1 = 2/3·Fv·S1 | 2.9.4.4, ecuaciones 7 y 8 (pp. 46-47), con SMS = Fa·Ss y SM1 = Fv·S1 | Igual; el CDCRD nombra SMS y SM1 |
| Forma | Art. 34 y Gráfica 1 (pp. 23-24): 0.4·SDS en T = 0, meseta SDS entre T0 y Ts, SD1/T después. T0 = 0.2·SD1/SDS, Ts = 5·T0 | 2.9.4.5.1, ecuaciones 11 y 12, Figura 7 (pp. 48-50). Ts = SD1/SDS | Igual. Ninguno define tramo de período largo |
| Campo cercano | Art. 6, definición 1 (p. 6): a 5 km o menos a ambos lados de la falla, Mapa 11 (p. 56). Párrafo del Art. 34 (p. 24): Sa = Fa·Ss si T ≤ Ts y Fv·S1/T después | 2.9.4.3 y Figura 6 (pp. 46 y 48). 2.9.4.4.1, ecuaciones 9 y 10 (p. 47): SDS = SMS, SD1 = SM1. 2.9.4.5.2 y Figura 8 (pp. 49-50) | Mismo mapa y mismo resultado: sin los dos tercios y con la meseta desde T = 0 |
| Uso e importancia | Art. 22 (p. 18): Grupos I a V. Art. 36, Tabla 7 (p. 25): U = 1.50, 1.40, 1.20, 1.00 y 0.90 | Tabla 2: categorías de riesgo I a IV. Tabla 3 (pp. 30-32): Ie = 1.00, 1.00, 1.25 y 1.50 | Cinco grupos pasan a cuatro categorías y la numeración se invierte: el Grupo I era el esencial; la categoría IV lo es ahora |
| Categoría de diseño sísmico | No existe. Las alturas límite van por zona (Tabla 8, pp. 25-26) | 2.9.5, Tablas 9 y 10 (pp. 49-51): A a D por SDS y SD1; E o F si S1 ≥ 0.75 g | Nueva |

Lo que queda fuera de esta comparación: cortante basal, factores de reducción y derivas.
El R-001 da Cb = U·Sa/Rd ≥ 0.03 (Art. 35, p. 24); lo equivalente del CDCRD no se revisó aquí.

## Lo que hay que saber antes de usar el mapa

1. **Los rótulos de las curvas no avanzan parejo.** En Ss saltan de 0.70 a 0.90 y de 1.10 a
   1.30 con cuatro curvas finas en medio, igual que en los tramos de 0.10; en S1, de 0.30 a
   0.50. La herramienta sigue los rótulos y avisa cuando el punto cae en uno de esos tramos,
   salvo entre 1.10 y 1.15 g de Ss, donde las dos curvas están rotuladas.
2. **El límite de zonas dibujado va por la curva de 1.00 g**, no por la de 0.95 g que fija el
   texto. Entre las dos curvas la Figura 3 dice Zona II y el umbral dice Zona I.
3. **El campo cercano tiene dos lecturas.** El texto habla de 5 km desde las fallas de la
   Figura 6; la figura solo raya algunas. La herramienta toma campo cercano si se cumple
   cualquiera de las dos y lo dice.

Los tres puntos están medidos en [validacion/MAPAS-SISMICOS.md](validacion/MAPAS-SISMICOS.md).
Son decisiones de quien firma el cálculo: conviene confirmarlas con el MIVHED.
