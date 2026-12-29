# Herramientas de trabajo

Guiones sueltos, solo con la biblioteca estándar de Python. Las pruebas están
en `tools/tests` y corren en el CI:

```powershell
python -m unittest discover -s tools/tests -v
```

| Guion | Para qué |
|---|---|
| `verify_normative.py` | Integridad del corpus normativo ([detalle](../docs/PROTECCION-NORMATIVA.md)) |
| `sonda_puente.py` | Por qué no contesta el puente de API de un programa |
| `barrido_rectificaciones.py` | Dónde sigue vivo un dato que ya se sabe falso |

## Sonda de puentes

Cuando un puente de API no contesta, la llamada expira y nada más. Las
causas piden cosas opuestas, y distinguirlas a mano cuesta minutos cada vez:

| Estado | Qué pasa | Qué hacer |
|---|---|---|
| `sin_proceso` | El programa no está abierto | Abrirlo con su documento |
| `proceso_distinto` | No es el PID o la versión esperados | No escribir; comprobar cuál es |
| `sin_documento` | Abierto en la pantalla de inicio | Abrir un documento. Esperar no sirve |
| `documento_abierto` | Hay documento; el puente no se sondeó | Añadir `--puente` si hace falta |
| `puente_no_escucha` | Hay documento, puerto cerrado | Esperar (`--esperar`); si no, falta el complemento |
| `puente_sin_respuesta` | Puerto abierto, ruta ligera muda | El servidor del puente está colgado |
| `puente_vivo` | La ruta ligera contesta | Añadir `--api` para probar la cola |
| `cola_bloqueada` | Contesta, pero la API expira | No reintentar. Recargar o reiniciar lo decide el responsable |
| `sano` | Puente y cola responden | Trabajar |

```powershell
python tools/sonda_puente.py revit --version-esperada 2027
python tools/sonda_puente.py revit --pid-esperado 1234 --puente --api
python tools/sonda_puente.py revit --puente --esperar 180
python tools/sonda_puente.py --proceso MiPrograma --patron-documento "(?P<doc>.+)"
```

Sale con 0 si el estado es sano, 1 si no y 2 si la orden está mal escrita.

**Por defecto no toca el programa.** Solo lee la tabla de procesos del
sistema: título de la ventana, ejecutable y hora de arranque. `--puente` y
`--api` sí hablan con el servidor del puente, siempre en `127.0.0.1`: sin
proxy del entorno y sin seguir redirecciones. Si su
equipo reparte el programa por turnos, esas dos opciones se usan con el
turno tomado. `--api` añade una llamada a la cola del programa: una vez,
nunca en bucle.

`--esperar` reintenta solo mientras el estado sea `puente_no_escucha`, que es
el único que se arregla esperando. Con cualquier otro devuelve en el acto.

Perfiles incluidos y lo que está comprobado de cada uno:

- `revit`: puente de pyRevit en el puerto 48884. Comprobado en Revit 2027 el
  título con documento (`… - [Proyecto - Vista]`). El título de la pantalla
  de inicio no se ha comprobado: se da por sin documento todo título que no
  tenga esa forma.
- `tekla`: solo proceso y documento, porque su puente no es HTTP.
  Comprobado en Tekla Structures 2026 que sin modelo cargado la ventana
  principal no tiene título. El formato del título con modelo no se ha
  comprobado.

Para otro programa, `--proceso` con `--patron-documento`, `--puerto`,
`--ruta-ligera` y `--ruta-api`. Solo Windows: la lista de procesos usa
PowerShell.

## Barrido de rectificaciones

Corregir un dato escribiendo la versión buena en otro sitio no lo corrige:
lo duplica. La frase falsa sigue en su párrafo, y quien lea solo ese párrafo
la toma por cierta. Después de rectificar se busca el dato en todos los
archivos y se comprueba que cada aparición lleva su marca al lado.

```powershell
python tools/barrido_rectificaciones.py notas/ --numero 4.50 --contexto "rampa|ancho"
python tools/barrido_rectificaciones.py notas/ registro.md --frase "manda el taller"
```

Parte cada archivo en lo que alguien lee suelto —párrafo, renglón de lista,
fila de tabla, cita— y clasifica cada aparición:

| Estado | Significa |
|---|---|
| `VIVA` | Sin marca. Hay que mirarla: o se marca, o sigue siendo cierta |
| `MARCADA` | La unidad siguiente, en la misma sección, es una cita con marca |
| `EN_CORRECCION` | El dato está tachado, o está en una cita con marca, o cuelga de un encabezado de corrección |

Cada aparición que no sale viva dice por qué. Sale con 1 si queda alguna viva
o si algún archivo no se pudo leer, y con 2 si no había nada que barrer. No
edita nada.

- `--numero 4.50` encuentra 4.5, 4,50 y 4.500; no 14.50, 4.505 ni un 4 suelto.
- `--frase` y `--regex` no distinguen mayúsculas ni acentos.
- `--contexto` exige otra palabra en la misma unidad, para no listar todo
  lo que mide lo mismo.
- `--marca` añade marcas propias, válidas en citas y encabezados.

Ante la duda, viva. Las palabras de un párrafo corriente nunca lo dan por
corregido: «el perfil está mal» o «hay tres falsos techos» hablan de otra
cosa. Las marcas valen en una cita (`>`), que es donde se escriben a
propósito, y en un encabezado solo si lo abren o siguen a un separador
(«Lunes — RECTIFICO: …») y no anuncian un pendiente («por corregir»). Un
encabezado cubre dos niveles, no más.

Lee UTF-8 y UTF-16; un archivo en otra codificación se lee como cp1252 con
aviso, y uno ilegible se cuenta en `SIN_LEER`.

Límites: no entiende el texto. Una aparición viva puede ser otra cosa con el
mismo número, o el relato de un error que cita la frase. Y la regla del
encabezado es la más débil: «Corrección de los ejes» corrige un modelo, no
una nota, así que esas conviene repasarlas. Es una lista de sitios que
mirar, no un veredicto.
