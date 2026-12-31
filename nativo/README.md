# CDCRD nativo

Aplicación de escritorio en Rust para Windows: lee los listados de losas, corre las
verificaciones contra el CDCRD y escribe la memoria de cálculo en Word. Trabaja en el
equipo: no usa internet, ni Python, ni un asistente de IA, y no necesita Word para generar
el documento.

## Qué hace hoy

| Parte | Entrada | Salida |
|---|---|---|
| Losas | Listados `.TXT` de Losas.exe o LosasPlus y su `.DL` | Tabla de resultados y puntos que no cuadran |
| Verificaciones | Formularios, tablas pegadas de Excel o JSON | Chequeos con su cláusula y veredicto |
| Memoria | Lo anterior y los textos del documento | Word con portada, hoja de control, índice, capítulos y anexo |
| Proyecto | Todo lo anterior | Un solo archivo `.cdcrd` |

Verificaciones: derivas de piso, participación modal, escalado del cortante dinámico, zapata
aislada, irregularidad torsional e irregularidades verticales. Los límites normativos se
incrustan al compilar desde `datos/machine/`, que sigue siendo la única fuente.

## Qué falta

- Cargas desde Excel y resultados de ETABS y de SAFE. Si los datos los traen, la aplicación
  se detiene y lo dice; para esas memorias use `calculo/memoria-diseno`. El núcleo ya sabe leer
  los libros `.xlsx`, `.xlsm` y `.xls` (`nucleo/src/hojas`), pero falta llevarlos a la memoria.
- El motor de elementos finitos de EstructurasRD.

## Límites conocidos de la zapata

Lo que el modelo no alcanza queda INCOMPLETO, no CUMPLE:

- El punzonamiento con columna de borde o de esquina, por el momento transferido.
- Cortante, punzonamiento y flexión cuando hay momentos últimos: `Pu` se reparte uniforme.

**Revise a mano estos tres puntos: la verificación puede dar CUMPLE sin mirarlos.**

- Excentricidad en los dos sentidos a la vez: cada uno se revisa por separado.
- Excentricidad con sismo: no se revisa, aunque la resultante caiga fuera de la zapata.
- Acero mínimo junto a la columna con cortante alto (Volumen I, T5 5.8.15.2).

## Diferencias con el motor en Python

- Avisa si el `.DL` y el listado traen valores distintos, si faltan o se repiten bordes y si una
  losa tiene armadura pero no momentos.
- Transcribe los tres decimales del listado; el Python redondea a dos.

## Uso

Para instalarla, vea [instalador/README.md](instalador/README.md).

`cdcrd-ventana.exe` abre la interfaz. En «Losas y memoria» suelte los `.TXT` y complete los
datos del documento; en «Verificaciones» agregue las que necesite. «Guardar» reúne todo en un
`.cdcrd`, y «Generar memoria en Word» escribe el documento. El proyecto guarda la última
lectura de cada listado: abre aunque los `.TXT` no viajen con él, y lo avisa.

Un número con coma («1,8») no se acepta: el campo queda en rojo y la verificación no se calcula
hasta corregirlo. Si un dato tiene valor por omisión, el campo y la memoria dicen cuál se usa.

`cdcrd.exe` hace lo mismo desde la consola:

```powershell
cdcrd datos fuentes.json data.json
cdcrd memoria fuentes.json memoria.docx --memoria memoria.json
cdcrd memoria edificio.cdcrd memoria.docx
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
python pruebas/paridad_hojas.py
```

Los tres guiones comparan esta aplicación con los motores en Python; el primero y el último
necesitan las dependencias de `calculo/memoria-diseno`. Los resultados son de apoyo: los revisa y firma el
ingeniero responsable.
