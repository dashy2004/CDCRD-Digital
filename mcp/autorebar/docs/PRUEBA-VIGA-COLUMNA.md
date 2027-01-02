# Prueba: una viga y una columna inventadas

1-ene-2027, AutoCAD 2027 (R26.0) + AutoRebar 2027 v3.5 sin activar. Se reproduce con
`python mcp/autorebar/pruebas/prueba_viga_columna.py`, que deja el DWG en `ejemplos/`
(no se sube: un DWG guarda el usuario de Windows que lo grabó).

Datos: [ejemplos/armado_viga_columna.json](../ejemplos/armado_viga_columna.json).
Lo que exportó AutoRebar: [ejemplos/viga_columna_barlist.csv](../ejemplos/viga_columna_barlist.csv).

![Viga V1, columna C1 y planilla de despiece dibujadas por AutoRebar](images/prueba-viga-columna.png)

- **V1**: 300 × 500 mm, 6.00 m, recubrimiento 40. Superior 3 ∅3/4" e inferior 2 ∅3/4" con gancho de
  12∅; dos adicionales superiores de 2 ∅3/4" de 1.96 m; estribos ∅3/8" a 150.
- **C1**: 400 × 400 mm, 3.00 m. 8 ∅3/4" con 0.90 m de empalme; estribos ∅3/8" a 100.
- Acero `G60`, mandril por defecto de AutoRebar (4∅ hasta 16 mm, 7∅ por encima).

## Cálculo a mano

Masa por metro = π·∅²/4 × 7850 kg/m³: ∅3/4" (19.05 mm) = 2.2374 kg/m; ∅3/8" (9.525 mm) = 0.5594 kg/m.

Descuento por doblez = `2·r·tan(θ/2) − r·θ`, con `r = D/2 + ∅/2`:

- ∅3/4": D = 7∅ → r = 76.2 mm → a 90°: 2(76.2) − 76.2·π/2 = **32.7 mm**.
- ∅3/8": D = 4∅ → r = 23.81 mm → a 90°: **10.2 mm**; a 135°: 2(23.81)·tan 67.5° − 23.81·2.356 = **58.9 mm**.

| Marca | Desarrollo | Longitud (mm) | Cantidad | kg a mano | kg AutoRebar |
|---|---|---:|---:|---:|---:|
| V1S1 | 228.6 + 5920 + 228.6 − 2(32.7) | 6311.8 | 3 | 42.37 | 42.37 |
| V1I1 | igual | 6311.8 | 2 | 28.24 | 28.24 |
| V1A1 | recta, 2000 − 40 | 1960.0 | 2 | 8.77 | 8.77 |
| V1A2 | recta, 5960 − 4000 | 1960.0 | 2 | 8.77 | 8.77 |
| V1E1 | eje 1576.6 − 3(10.2) − 2(58.9) | 1428.2 | 5900/150 + 1 = 40 | 31.95 | 31.96 |
| C1L1 | 3000 + 900 | 3900.0 | 8 | 69.81 | 69.81 |
| C1E1 | eje 1576.6 − 3(10.2) − 2(58.9) | 1428.2 | 2900/100 + 1 = 30 | 23.97 | 23.97 |
| **Total** | | | | **213.88** | **213.89** |

Diferencia: 0.01 kg (0.004 %), por el redondeo de AutoRebar al milímetro. La planilla del dibujo
rotula `Total mass = 214 kg`.

El eje del estribo (1576.6 mm con esquinas vivas) se tomó de la polilínea que dibuja AutoRebar,
porque el largo del gancho es una decisión de detallado de la extensión (ajustes de `Stirrups`),
no un cálculo. Los dos estribos miden lo mismo por casualidad: 300×500 y 400×400 tienen el mismo perímetro.

## Lo que muestra la prueba

1. Se dibujaron 7 barras y 7 marcas sin tocar el ratón, con AutoCAD minimizado.
2. La planilla (`BBS`) y el CSV (`BarList`) salen con las cantidades que se pidieron.
3. El peso de AutoRebar coincide con el cálculo a mano, marca por marca.
4. AutoRebar rotula el diámetro redondeado (`∅19`, `∅10`) pero pesa con el diámetro real (19.05 y 9.525 mm).
   El redondeo se cambia en `arSettings > Digits`, o se activa "Use imperial bar sizes" en `Units`; no se probó.

## Herramientas sueltas

`python mcp/autorebar/pruebas/prueba_herramientas.py` recorre las 20 herramientas en un dibujo
temporal: una barra en L de ∅16 con tramos 3000 y 400 da 3382.8 mm (AutoRebar: 3383); un estribo
∅10 en 300×500 con recubrimiento 40 da 1425.7 mm (AutoRebar: 1426); una marca con rango 5 m a cada
200 mm da 26 barras; `ExplodeAll` devuelve `dialogo_inesperado` y `ar_cerrar_dialogos` deja AutoCAD libre.
