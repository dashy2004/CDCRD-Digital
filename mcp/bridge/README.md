# CSiBridge MCP (etapa 2, v0.2.0)

Servidor MCP para CSiBridge 27 por COM. Se conecta al CSiBridge que ya esté abierto: no arranca otro ni lo cierra.

## Registrar

Desde la raíz del repositorio, en PowerShell, una sola vez:

```powershell
claude mcp add --scope user csibridge '--' python (Resolve-Path mcp\bridge\src\server.py).Path
```

Las comillas de `'--'` hacen falta: sin ellas PowerShell puede tragarse el separador. Dependencias en `requirements.txt`.

## Qué hace

| Grupo | Herramientas |
|---|---|
| Modelo | `get_model_info`, `get_units`, `set_units`, `guardar_copia`, `abrir_modelo`, `desbloquear_modelo`, `desconectar` |
| Lectura | `get_points`, `get_frames`, `list_tables`, `get_table_data`, `listar_puente`, `perfil_carga` |
| Definiciones | `crear_eje`, `crear_tablero_vigas_t`, `crear_apoyo`, `crear_estribo`, `crear_pila`, `crear_diafragma` |
| Puente | `crear_puente`, `agregar_diafragma`, `actualizar_puente` |
| Carga viva | `crear_carril`, `crear_vehiculo`, `crear_caso_movil` |
| Resultados | `analizar`, `leer_reaccion_base`, `leer_fuerzas_tablero` |

Orden habitual: definiciones → `crear_puente` → `agregar_diafragma` → `actualizar_puente` → carriles, vehículos y caso →
`analizar` → resultados. Materiales y secciones de barra deben existir ya en el modelo.

## Reglas

- Solo escribe si el modelo abierto está en `C:\Documentos\AIQ-CSiBridge\`, sin bloquear y en kN, m.
- Nunca sobrescribe un archivo ni una definición. `analizar` pide siempre una ruta nueva.
- `abrir_modelo` cambia el modelo que está en pantalla y pierde lo no guardado. Si ese modelo no es de la carpeta segura, se niega
  salvo con `reemplazar=True`.
- `desbloquear_modelo` borra los resultados del archivo abierto.
- Toda escritura comprueba el código de retorno y casi todas leen el dato de vuelta.
- Si algo falla a mitad de una creación, el error dice qué quedó a medias. No hay herramienta de borrado: reabra la copia sin guardar.
- El perfil de carga viva es obligatorio. `MOPC-U2` está **pendiente de confirmar con la DGRS** (vigencia y factor 1.6).
- Los anchos de rueda (1.8 m) y de carga de carril (3.0 m) salen del perfil, salvo que se den otros.
- `crear_caso_movil` **no** arma el 90 % de dos camiones más el 90 % del carril (Unidad II, Art. 69). El momento negativo sobre
  pilas y la reacción de pilas interiores pueden quedar cortos; la respuesta lo avisa.

## Pruebas

```powershell
python -m pytest mcp/bridge/tests
```

Usan COM simulado y no equivalen a una verificación viva. El recorrido vivo es opcional y cambia el modelo abierto durante
medio minuto (lo reabre al terminar):

```powershell
python -m pytest mcp/bridge/tests_vivos -m vivo -s
```

## Documentos

- [`docs/OAPI-BRIDGE-real.md`](docs/OAPI-BRIDGE-real.md): la API por áreas, qué funciona y qué no.
- [`docs/pruebas-vivas/BITACORA.md`](docs/pruebas-vivas/BITACORA.md): resultados PASA, FALLA y NO PROBADO.
- [`docs/BACKLOG-HERRAMIENTAS.md`](docs/BACKLOG-HERRAMIENTAS.md): lo que falta, por prioridad.
- `docs/oapi-catalog.json`: 4832 firmas de la API instalada.

Regenerar el catálogo (PowerShell 7):

```powershell
pwsh mcp\bridge\tools\exportar_firmas.ps1 -Dll "C:\Program Files\Computers and Structures\CSiBridge 27\CSiAPIv1.dll" -Salida firmas.json
```

```powershell
python mcp\bridge\tools\build_bridge_catalog.py firmas.json mcp\bridge\src\server.py mcp\bridge\docs\oapi-catalog.json
```
