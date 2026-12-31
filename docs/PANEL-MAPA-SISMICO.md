# Panel de mapa sísmico: diseño

Estado: diseñado y con los datos listos. **No está conectado a la ventana.** El núcleo ya
entrega todo lo que el panel dibuja y calcula; falta escribir el panel en `nativo/app`.

## Qué hace

El usuario marca un punto en el mapa del país, o escribe su latitud y longitud, elige la clase
de sitio y ve al instante Ss, S1, la zona, el campo cercano y el espectro. Sin internet: el
mapa se dibuja con los trazos de las figuras oficiales, que van dentro del programa.

## Disposición

```
┌───────────────────────────────────────────────┬──────────────────────────────┐
│  Capas: [x] Ss  [ ] S1  [x] Fallas  [x] Zonas │  Punto                        │
│ ┌───────────────────────────────────────────┐ │  Latitud  [ 18.4700 ]         │
│ │                                           │ │  Longitud [ -69.9000 ]        │
│ │        contorno, provincias, curvas,      │ │  Lugar    [ cabecera…    ▾ ]  │
│ │        fallas y áreas rayadas             │ │  Sitio    (A)(B)(C)(D)(E)     │
│ │                  ＋ punto                 │ │  Código   (CDCRD)(R-001)      │
│ │                                           │ │──────────────────────────────│
│ └───────────────────────────────────────────┘ │  Zona II · campo cercano: no  │
│  18.4700° N, 69.9000° O · Ss 0.63 g · S1 0.25 │  Ss 0.633 · S1 0.246          │
│                                               │  Fa 1.267 · Fv 1.908          │
│                                               │  SDS 0.535 · SD1 0.313        │
│                                               │  T0 0.117 s · Ts 0.585 s      │
│                                               │  ┌──────── T–Sa ───────────┐  │
│                                               │  │ curva del espectro      │  │
│                                               │  └─────────────────────────┘  │
│                                               │  Avisos (si los hay)          │
│                                               │  [Guardar .txt para ETABS]    │
│                                               │  [Llevar al proyecto]         │
└───────────────────────────────────────────────┴──────────────────────────────┘
```

## Comportamiento

- **Clic en el mapa** fija el punto y llena latitud y longitud. Escribir las coordenadas mueve
  el punto. Elegir una cabecera pone sus coordenadas y deja a la vista que son aproximadas.
- **Rueda y arrastre** acercan y mueven. El encuadre inicial es el del país.
- **Al pasar el cursor**, la línea de estado da coordenadas, Ss y S1 del lugar, sin fijarlo.
- **Punto fuera del país o en una isla**: el punto se dibuja en gris y el lado derecho muestra
  el error tal cual lo da el núcleo; no se calcula nada.
- **Avisos** en un recuadro propio, con el texto del núcleo: cerca del límite de zonas, cerca
  de los 5 km de una falla, tramo de rótulos que saltan, punto de costa.
- **Curvas**: maestras con trazo más grueso y su rótulo; finas sin rótulo. Solo una familia
  (Ss o S1) a la vez, para que se lea.
- **Fallas** en rojo; **áreas de campo cercano** con relleno translúcido; **límite de zonas**
  en trazo grueso con «Zona I» y «Zona II» a cada lado.
- **Comparar**: con R-001 marcado, la gráfica dibuja las dos curvas y la ficha pone los dos
  juegos de valores lado a lado.
- **Llevar al proyecto** guarda el punto, la clase de sitio y los parámetros en el proyecto,
  para que la memoria los cite con su fuente. Rd y el factor de uso o importancia se piden
  aparte: no salen del mapa.

## Lo que ya da el núcleo (`cdcrd_nucleo::sitio`)

| Necesidad del panel | Función |
|---|---|
| Capas para dibujar y encuadre | `capas_del_mapa()` → `CapasDelMapa` |
| Lectura al pasar el cursor | `ubicar(Punto)` → `Ubicacion` (Ss, S1, zona, falla, avisos) |
| Ficha y gráfica | `espectro(Consulta)` → `Espectro` (parámetros, curva, fuentes, avisos) |
| Lista de cabeceras | `cabecera(nombre)` |
| Archivo para ETABS | `texto_para_etabs(&Espectro)` |

Todo va en longitud y latitud. Proyección para dibujar: plana, con
x = (lon − lon₀)·cos(18.8°) e y = lat − lat₀; a la escala del país el error es menor que el
grosor de un trazo. `ubicar` tarda menos de un milisegundo: se puede llamar en cada movimiento
del cursor.

## Para conectarlo

1. Un panel nuevo en `nativo/app/src/interfaz/` que pinte con `egui::Painter` las polilíneas
   de `capas_del_mapa()` y traduzca el clic a `Punto`.
2. Un campo en el proyecto para el punto, la clase de sitio y el código elegido.
3. Un bloque de la memoria que cite Ss, S1 y sus fuentes desde ese campo.

Los pasos 2 y 3 tocan `proyecto` y `memoria`, que tienen otro dueño mientras se escribe esto.
