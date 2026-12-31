# CDCRD nativo

Aplicación de escritorio en Rust para Windows: lee los listados de losas, corre las
verificaciones contra el CDCRD y escribe la memoria de cálculo en Word. Trabaja en el
equipo: no usa internet, ni Python, ni un asistente de IA, y no necesita Word para generar
el documento.

## Qué hace hoy

| Parte | Entrada | Salida |
|---|---|---|
| Losas | Listados `.TXT` de Losas.exe o LosasPlus y su `.DL` | Tabla de resultados y puntos que no cuadran |
| Verificaciones | JSON, con un ejemplo de cada una en `ejemplos/` | Chequeos con su cláusula y veredicto |
| Memoria | Lo anterior y `memoria.json` | Word con portada, hoja de control, índice, capítulos y anexo |

Verificaciones: derivas de piso, participación modal, escalado del cortante dinámico, zapata
aislada, irregularidad torsional e irregularidades verticales. Los límites normativos se
incrustan al compilar desde `datos/machine/`, que sigue siendo la única fuente.

## Qué falta

- Cargas desde Excel y resultados de ETABS y de SAFE. Si los datos los traen, la aplicación
  se detiene y lo dice; para esas memorias use `calculo/memoria-diseno`.
- El motor de elementos finitos de EstructurasRD.
- Paquete de instalación.

## Límites conocidos de la zapata

**No use todavía el cortante en una dirección de esta verificación.** Aplica la resistencia de
los miembros con estribos, que con poco acero da cerca del doble de la que corresponde, y solo
revisa el sentido de B. Además:

- Calcula el punzonamiento con los cuatro lados aunque la columna sea de borde o de esquina.
- Reparte la carga última de manera uniforme: no usa `Mux` ni `Muy`.

## Diferencias con el motor en Python

- Avisa si el `.DL` y el listado traen valores distintos, si faltan o se repiten bordes y si una
  losa tiene armadura pero no momentos.
- Transcribe los tres decimales del listado; el Python redondea a dos.

## Uso

`cdcrd-ventana.exe` abre la interfaz. Suelte en ella los `.TXT`, complete los datos del
documento y pulse «Generar memoria en Word». Junto al Word quedan `.data.json` y
`.memoria.json`; al soltar este último vuelven los datos del documento.

`cdcrd.exe` hace lo mismo desde la consola:

```powershell
cdcrd datos fuentes.json data.json
cdcrd memoria fuentes.json memoria.docx --memoria memoria.json
cdcrd verificar zapata ejemplos/zapata.json
cdcrd verificaciones
```

`verificar` termina con 0 si cumple o no aplica, con 1 en los demás casos y con 2 si hubo un error.

## Compilar

Con Rust 1.95 o posterior. En Windows, sin Visual Studio, sirve la variante GNU con
[WinLibs](https://winlibs.com) en la ruta; la biblioteca de la ventana necesita su `dlltool` y su `as`.

```powershell
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:USERPROFILE\winlibs\mingw64\bin;$env:Path"
cargo build --release
```

La consola sola no necesita WinLibs: `cargo build --release -p cdcrd --no-default-features`.

## Comprobar

```powershell
cargo test
python pruebas/paridad_memoria.py target/release/cdcrd.exe
python pruebas/paridad_verificaciones.py
```

Los dos guiones comparan esta aplicación con los motores en Python; el primero necesita las
dependencias de `calculo/memoria-diseno`. Los resultados son de apoyo: los revisa y firma el
ingeniero responsable.
