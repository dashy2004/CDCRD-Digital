# CSiBridge MCP (etapa 1, v0.1.0)

Servidor MCP para CSiBridge 27 (OAPI por COM). Misma estructura que `mcp/safe`.

- Conexión: `CSiBridge1.Helper.GetObject("CSI.CSiBridge.API.SapObject")` a la instancia ya abierta [H, buzón 1753]. No cierra CSiBridge.
- Herramientas: estado, unidades, guardar copia / abrir (solo en `C:\Documentos\AIQ-CSiBridge\`, sin sobrescribir), puntos, frames, tablas, perfiles de carga viva.
- Carga viva (`src/cargas.py`): perfiles declarados `MOPC-U2` y `AASHTO`; el nombre es obligatorio y cada resultado dice cuál usó.
- Pruebas: `python -m pytest mcp/bridge/tests` (COM simulado; no equivalen a verificación viva).
- [P] Firmas de `SapModel.*` sin comprobar en CSiBridge 27 hasta la etapa de pruebas vivas.
- Pendiente: BridgeObj (eje, tablero, carriles), aplicación de cargas, análisis y resultados.
