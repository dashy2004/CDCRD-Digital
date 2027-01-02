# Enlace con las skills de armado desde ETABS

Las skills `porticos-autocad-desde-etabs` (geometría, corridos y adicionales genéricos) y
`armado-porticos-desde-etabs` (acero definitivo y rótulos) deciden el armado a partir de la tabla
de diseño de ETABS. `ar_dibujar_armado` recibe esa decisión y la dibuja con AutoRebar, que además
la cuenta y la pesa. El reparto es:

| Paso | Quién |
|---|---|
| Leer As por estación en ETABS (`fea`) | skill de armado |
| Elegir diámetro y cantidad de corridos, adicionales y estribos | skill de armado (criterios del vault) |
| Dibujar barras, estribos y marcas; planilla y pesos | `autorebar` |
| Comprobar As colocada ≥ As requerida | skill de armado |
| Comprobar peso de la planilla | `ar_verificar_pesos` |

## De la salida de la skill al formato de `ar_dibujar_armado`

Por cada tramo de viga (de cara de columna a cara de columna):

| Dato de la skill | Campo |
|---|---|
| Sección asignada en ETABS: `t2`, `t3` | `b`, `h` (mm) |
| Luz libre del tramo en el DWG | `largo` (mm) |
| Corrido superior / inferior: `n` y diámetro | `superior` / `inferior`: `cantidad`, `diametro` |
| Adicional en un apoyo: `n`, diámetro, cara y desde-hasta | un elemento de `adicionales` |
| Estribos: diámetro y separación | `estribo`: `diametro`, `separacion` |

Los diámetros se pasan tal como los escribe la skill (`'3/4"'`, `'1"'`, `'1/2"'`).

## Texto para añadir a la skill `armado-porticos-desde-etabs`

> **Despiece con AutoRebar (opcional).** Con el armado del eje ya verificado, arme la lista de
> elementos en el formato de `mcp/autorebar/README.md` (un elemento por tramo de viga y uno por
> columna tipo), pásela a `ar_dibujar_armado` con `solo_plan=True`, revise las operaciones y
> repítala sin `solo_plan` en un **dibujo aparte** (`ar_nuevo_dibujo`). Luego `ar_planilla`,
> `ar_exportar_csv` y `ar_verificar_pesos`. No lo dibuje sobre el DWG de pórticos: ese está en
> metros y AutoRebar trabaja en milímetros.

## Lo que falta para que el enlace sea automático

1. **Unidades.** Los DWG de pórticos están en metros (rótulos de 0.15 de alto); AutoRebar viene en
   milímetros. `arSettings > Units > Model units represent` admite otras unidades, pero no se
   probó. Hasta entonces el despiece va en un dibujo aparte.
2. **Formato del plan.** La skill escribe `plan_<eje>.json` con sus propios campos; ese archivo vive
   en el vault de la laptop y desde esta máquina no se pudo leer. Falta un conversor
   `plan_<eje>.json` → elementos, de unas pocas líneas cuando se tenga un plan de ejemplo.
3. **Mandril.** AutoRebar descuenta los dobleces con el criterio del Eurocódigo 2; para despiece
   según ACI 318 hay que fijarlo con `ar_ajustes` (ver `docs/COMANDOS.md`).
4. **Estribos por zonas.** La skill deja los estribos como pendiente; aquí se admite una sola
   separación por elemento. Para zonas confinada y central, pase `cantidad` ya sumada.
