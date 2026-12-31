# Mapas sísmicos: del PDF del R-001 a `datos/machine/mapas_sismicos/`

Lee los trazos vectoriales de los Mapas 1, 6, 7 y 11 del R-001 y escribe las curvas de Ss y S1
con su nivel, la malla para interpolar, las fallas, las áreas de campo cercano, el límite de
zonas y el contorno del país. No descarga nada: el PDF lo pone quien corre el guion.

```
python generar.py <r-001-reglamento-sismico.pdf> [--tomo <Tomo I del CDCRD.pdf>] [--figuras <carpeta>]
```

Necesita PyMuPDF, NumPy, SciPy, Shapely y OpenCV. Con `--tomo` mide además cuánto se separa lo
digitalizado de las Figuras 3 a 6 del CDCRD y, con `--figuras`, guarda las superposiciones.

| Archivo | Qué hace |
|---|---|
| `trazos.py` | Lee los trazos del PDF y los pasa a grados con las marcas del marco |
| `curvas.py` | Arma las curvas, las ordena por la malla de origen y ajusta la superficie |
| `niveles.py` | Asigna el nivel de cada curva a partir de los rótulos |
| `fallas.py` | Fallas, áreas de campo cercano, límite de zonas y contorno |
| `cotejo.py` | Compara con las figuras del CDCRD, que vienen como imagen |
| `generar.py` | Corre todo y escribe los datos |

Método, errores medidos y lo que falta por comprobar: `docs/validacion/MAPAS-SISMICOS.md`.

`cabeceras.json` y `r001_espectro.json` no salen de este guion: se escribieron a mano, con su
fuente dentro.
