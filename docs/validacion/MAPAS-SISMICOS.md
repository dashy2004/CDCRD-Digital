# Mapas sísmicos: cómo se digitalizaron y cuánto se equivocan

Respalda los datos de `datos/machine/mapas_sismicos/` y la orden `cdcrd espectro`.
Fecha: 2026-12-31. Guiones: `pipeline/mapas_sismicos/`.

## De dónde salen los trazos

Las Figuras 3, 4, 5 y 6 del CDCRD (Tomo I, pp. 45-48 del PDF) vienen como imagen. Son los
Mapas 1, 6, 7 y 11 del R-001, y en el PDF del R-001 esos mapas están dibujados con vectores.
Se leyeron los vectores, sin calcar píxeles, y después se comprobó contra las imágenes del
CDCRD que son el mismo dibujo.

| Dato | Origen (R-001, PDF) | Figura del CDCRD | Archivo |
|---|---|---|---|
| Curvas de Ss | Mapa 6, p. 51 | Figura 4, p. 46 | `ss.json` |
| Curvas de S1 | Mapa 7, p. 52 | Figura 5, p. 47 | `s1.json` |
| Fallas y área de campo cercano | Mapa 11, p. 56 | Figura 6, p. 48 | `campo_cercano.json` |
| Límite de zonas, contorno y provincias | Mapa 1, p. 11 | Figura 3, p. 45 | `zonas.json` |

PDF del R-001: sha256 `79a4e85c4e9783a15ba2301c2f9ec9fbf3aba1c19e129df1ebaead97c5983535`.
El guion se niega a correr con otro archivo.

## Georreferencia

Sistema: longitud y latitud en grados decimales, tal como las rotula el marco de cada mapa.
Los mapas no declaran datum; a esta escala la diferencia entre datums no se nota.
Puntos de control: las marcas de grado del marco (cada medio grado en los mapas 1, 6 y 7; cada
grado en el 11). Ajuste lineal por eje. Los puntos de control y su residuo van dentro de cada
archivo, en `georreferencia`.

| Mapa | Marcas | Error rms | Error máximo |
|---|---|---|---|
| 6 (Ss) | 16 + 8 | 0.20 km | 0.52 km |
| 7 (S1) | 16 + 8 | 0.22 km | 0.57 km |
| 11 (fallas) | 9 + 5 | 0.07 km | 0.14 km |
| 1 (zonas) | 8 + 5 | 0.07 km | 0.14 km |

## Cotejo contra las figuras del CDCRD

Cada vértice digitalizado se proyectó sobre la imagen de la figura y se midió su distancia a
la tinta más cercana. Las superposiciones están en `docs/assets/mapas-sismicos/` y se miraron.

| Figura | Qué | Mediana | p95 | Máximo | 1 píxel |
|---|---|---|---|---|---|
| 3 | límite de zonas (39 vértices) | 0.00 km | 0.00 km | 0.00 km | 0.31 km |
| 3 | contorno del país (1363) | 0.00 km | 0.31 km | 0.67 km | 0.31 km |
| 4 | curvas de Ss (2764) | 0.00 km | 0.00 km | 0.48 km | 0.48 km |
| 5 | curvas de S1 (1468) | 0.00 km | 0.48 km | 0.97 km | 0.48 km |
| 6 | fallas, zona del país (380) | 0.00 km | 0.68 km | 4.3 km | 0.48 km |

Conclusión: las figuras del CDCRD son los mapas del R-001, al píxel. En la Figura 6 quedan
cinco vértices a más de 2 km de tinta roja (cerca de 19.16° N, 70.1° a 70.3° O, y de 19.24° N,
71.67° O). **No resuelto:** pueden ser tramos tapados por otra tinta o trazos del R-001 que la
figura no muestra. Como se cuentan como falla, el efecto es del lado seguro.

## Nivel de cada curva

Solo algunas curvas llevan rótulo. Para las demás:

1. Los vértices de las curvas caen sobre una malla de 100 × 47 nodos (el 87 % sobre sus
   líneas). Dentro de una celda la curva es recta, así que la separación de dos curvas sobre
   un mismo lado de celda guarda la proporción de sus niveles. Con eso se ordenaron todas las
   curvas en «puestos» de paso uniforme (`curvas.rangos`).
2. Cada puesto rotulado toma el valor de su rótulo. En S1 todos los rótulos repetidos caen en
   el mismo puesto (0.30 tres veces, 0.50 tres, 0.60 dos, 0.76 dos, 0.36 dos).
3. Un puesto sin rótulo toma la interpolación lineal entre los puestos rotulados vecinos.

**Hallazgo.** Los rótulos no avanzan al ritmo de los puestos. Curvas igual de espaciadas dentro
de una misma celda llevan rótulos que saltan:

| Mapa | Curvas maestras consecutivas | Curvas finas en medio | Paso que resulta |
|---|---|---|---|
| Ss | 0.60 → 0.70 | 4 | 0.02 g |
| Ss | 0.70 → 0.90 | 4 | 0.04 g |
| Ss | 0.90 → 1.00 → 1.10 | 4 y 4 | 0.02 g |
| Ss | 1.10 → 1.30 | 4 | 0.04 g |
| Ss | 1.30 → 1.40 | 4 | 0.02 g |
| Ss | 1.40 → 1.50 | 6 | 0.014 g |
| S1 | 0.30 → 0.50 | 4 (rotuladas 0.34, 0.36, 0.42 y 0.46) | 0.02 a 0.06 g |
| S1 | 0.50 → 0.60 → 0.70 | 4 y 4 | 0.02 g |
| S1 | 0.70 → 0.76 | 3 | 0.015 g |

Con una malla interpolada linealmente, curvas equidistantes en una celda deberían tener niveles
equidistantes. O la lista de niveles del mapa no es la que se usó para trazar, o los rótulos se
pusieron después con otro criterio. Desde el PDF no se puede saber. **Se siguen los rótulos**,
que es lo que el código publica y lo que lee cualquiera en la figura. La otra lectura (paso
uniforme de 0.02 g anclado en 0.90, 1.00 y 1.10) daría, por ejemplo, Ss ≈ 0.74 g en vez de
0.63 g en Santo Domingo. La orden avisa cuando el punto cae en un tramo de 0.04 g o
en el de 0.30 a 0.50 g de S1; entre 1.10 y 1.15 g de Ss no avisa, porque las dos curvas llevan
rótulo.

Otros tres rótulos de curvas finas fijan su puesto: 0.62, 0.80 y 1.15 en Ss. El de 0.62 está
en la tercera curva fina por debajo de la maestra de 0.70; contando de 0.02 en 0.02 desde 0.70
esa curva sería la de 0.64. Alrededor de Santo Domingo, por eso, seguir el rótulo da unos
0.02 g menos que contar curvas: el margen de lectura de Ss ahí es de 0.62 a 0.65 g.

## Superficie e interpolación

Con las curvas y sus niveles se ajustó una malla de 0.02° (unos 2.1 km), de 72.10° a 68.20° O
y de 17.40° a 20.00° N: 196 × 131 nodos. La superficie es armónica entre curvas (mínimos
cuadrados con cada cruce de curva como condición), se resuelve solo en tierra para que el mar
no una lo que la tierra separa, y se evalúa con interpolación bilineal. Entre dos curvas el
valor queda entre sus niveles; más allá de la última curva se mantiene el nivel de esa curva.

| Mapa | Residuo en los vértices de las curvas | rms | p95 | Máximo |
|---|---|---|---|---|
| Ss | 2032 vértices en tierra | 0.002 g | 0.004 g | 0.018 g |
| S1 | 1101 vértices en tierra | 0.002 g | 0.002 g | 0.028 g |

## Lectura independiente en 18 puntos

Un segundo lector, que no vio la digitalización, leyó a ojo las cuatro figuras del CDCRD en 18
lugares repartidos por el país: recortes ampliados, curva rotulada más cercana a cada lado y
conteo de curvas. Tabla completa: [mapas-sismicos-lectura.csv](mapas-sismicos-lectura.csv).

| Magnitud | Diferencia media | rms | Máxima | Dentro de la incertidumbre del lector |
|---|---|---|---|---|
| Ss | +0.001 g | 0.004 g | 0.011 g (San Juan de la Maguana) | 18 de 18 |
| S1 | −0.001 g | 0.005 g | 0.014 g (San Pedro de Macorís) | 18 de 18 |
| Distancia a falla | +0.4 km | 1.0 km | 3.7 km (a 58 km de la falla) | — |
| Área rayada, sí o no | — | — | — | 18 de 18 |
| Zona | — | — | — | 18 de 18 |

El lector llegó por su cuenta al mismo hallazgo de los rótulos y aplicó el mismo criterio.

Esta lectura corrigió dos errores de la primera versión:

- Las distancias a falla salían menores que las del lector en seis puntos. Causa: el PDF del
  R-001 dibuja en rojo también los bordes de las áreas rayadas, a 5 km de cada traza, y se
  estaban contando como fallas. Ahora se descartan.
- S1 en Santo Domingo salía 0.27 g frente a 0.24 g. Causa: la superficie se resolvía también
  sobre el mar y los valores de fuera entraban por la costa. Ahora se resuelve solo en tierra.

## Zona contra el Art. 10 del R-001

Las 32 cabeceras de provincia y cinco localidades que la Tabla 2 nombra aparte (Constanza,
Sabana de la Mar, Sabana Grande de Boyá, Río Limpio y Boca de Cumayasa) caen en la zona que les
da la tabla: 37 de 37. Es una prueba del núcleo. Las coordenadas son aproximadas (unos 2 km) y
no salen de un registro oficial; Bonao y Boca de Cumayasa quedan a 3.7 km del límite,
así que esos dos aciertos dependen de la coordenada usada.

El límite dibujado coincide con la curva maestra de 1.00 g del mapa de Ss, a 0.1-0.4 km, y no
con la de 0.95 g, que pasa unos 5 km al sur. Entre ambas, la figura dice Zona II y el umbral
del texto dice Zona I. La orden da la zona de la figura, calcula también la del umbral y avisa
si no coinciden.

## Qué queda sin comprobar

- La edición de julio de 2026 del Tomo I: se cotejó con la de junio de 2026.
- El texto de salida en ETABS: el formato sigue lo que pide «From File», pero no se importó.
- El nombre de la falla más cercana: los datos traen las trazas sin nombre.
- Las islas adyacentes y un punto a más de 2 km fuera del contorno dan error: las curvas no
  las cubren.
- Las coordenadas de las cabeceras: sirven para comparar ciudades, no para un proyecto.
