# Instalador de CDCRD nativo

`CDCRD-Instalador.exe` instala la aplicación solo para el usuario actual, sin pedir
administrador.

## Construir

Hace falta Rust (con [WinLibs](https://winlibs.com) en la variante GNU) e Inno Setup 6:

```powershell
winget install JRSoftware.InnoSetup --scope user
```

Desde la raíz del repositorio:

```powershell
powershell -ExecutionPolicy Bypass -File nativo\instalador\construir.ps1
```

Compila en release, toma la versión de `nativo/Cargo.toml` y deja el instalador en
`nativo\instalador\salida\`. Ese `.exe` no se sube al repositorio. Con `-SinCompilar`
empaqueta lo ya compilado, sin comprobar que la ventana esté al día.

## Instalar

Doble clic en `CDCRD-Instalador.exe`. Deja:

- `cdcrd-ventana.exe`, `cdcrd.exe`, `LICENCIA.txt` y `AVISO.txt` en
  `%LOCALAPPDATA%\Programs\CDCRD-Digital`;
- un acceso en el menú Inicio y, si se marca, otro en el escritorio;
- los archivos `.cdcrd` asociados a la ventana, solo para este usuario;
- la entrada en «Aplicaciones instaladas», con su versión.

Para actualizar, ejecute el instalador nuevo encima. La consola no queda en el `PATH`; se
llama con su ruta:

```powershell
& "$env:LOCALAPPDATA\Programs\CDCRD-Digital\cdcrd.exe" --version
```

Instalación sin preguntas (añada `/TASKS="escritorio"` para el icono):

```powershell
nativo\instalador\salida\CDCRD-Instalador.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
```

## Desinstalar

Desde «Configuración → Aplicaciones → Aplicaciones instaladas → CDCRD-Digital». Quita el
programa, los accesos y la asociación. Si la aplicación está abierta, pide cerrarla. No borra proyectos ni documentos, aunque estén
guardados en la carpeta del programa (en ese caso la carpeta se conserva).

## Aviso de Windows

El instalador **no está firmado**. Al abrir uno descargado de internet, SmartScreen muestra
«Windows protegió su PC», con editor desconocido. Se continúa con «Más información» →
«Ejecutar de todas formas». Hágalo solo si el archivo viene de una fuente de confianza;
puede compararlo con el SHA256 que imprime `construir.ps1`:

```powershell
Get-FileHash .\CDCRD-Instalador.exe -Algorithm SHA256
```

En equipos con Smart App Control activado, Windows lo bloquea sin opción de continuar.

## Probar

Después de construir:

```powershell
powershell -ExecutionPolicy Bypass -File nativo\instalador\probar.ps1
```

Instala en silencio en una carpeta temporal, comprueba archivos, accesos y registro, corre
`cdcrd --version`, actualiza encima de una versión 0.0.1, comprueba que no se desinstale
con el programa en uso, desinstala y comprueba que no quede nada. Usa el registro y el menú Inicio reales, así que no se ejecuta si
CDCRD-Digital ya está instalado.
