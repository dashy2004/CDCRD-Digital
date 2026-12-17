# API del Bridge Modeler de CSiBridge 27: lo comprobado

Comprobado el 2026-12-17 con CSiBridge 27.1.0 por COM, desde fuera del programa, sobre copias. Las firmas salen de
`CSiAPIv1.dll` por reflexión ([`oapi-catalog.json`](oapi-catalog.json)); los resúmenes son propios, no copian el manual de CSI.

Estado de cada método:

- **[H]** probado en vivo y leído de vuelta. Ver [`pruebas-vivas/BITACORA.md`](pruebas-vivas/BITACORA.md).
- **[T]** solo existe en la biblioteca de tipos y en el manual. **No comprobado.**
- **[X]** probado y no hace lo que dice.

`ref` marca un argumento de entrada y salida. Casi todos los métodos devuelven un entero: 0 es éxito, aunque un 0 no
garantiza que el dato se haya guardado (ver Trampas).

## Por dónde se entra

La puerta es `SapModel.BridgeModeler_1` (`cBridgeModeler_1`), con una colección por tipo de objeto: `LayoutLine`,
`DeckSection`, `Bearing`, `Abutment`, `Bent`, `Diaphragm`, `Lane`, `Vehicle`, `VehicleClass`, `BridgeObject` y otras.

- `SapModel.BridgeObj` es la interfaz antigua. Solo conserva cuatro funciones documentadas, sobre la actualización del modelo enlazado.
- [T] `NewBridgeModel(StartStation, InitialBearing, Grade, Skew, Radius, Superelevation, ref SpanLength, SectionType)` arranca un modelo nuevo. El manual no la da por válida para
  modelos existentes, así que aquí el puente se arma pieza a pieza.

Orden que funcionó: eje → tablero → apoyos, estribo, pila, diafragma → objeto de puente → luces → tablero por luz →
cotas y apoyos → diafragmas intermedios → `Update` → carriles → vehículos → clase → caso → guardar copia → analizar.

## Eje (layout line)

| Estado | Firma |
|---|---|
| [H] | `AddNew(ref Name)` |
| [H] | `SetGeneralData(Name, CoordinateSystem, StartX, StartY, StartZ)` |
| [H] | `SetHorizontalLayoutData(Name, NumberSegments, ref SegmentType, ref Station, ref Radius, ref Bearing)` |
| [H] | `SetVerticalLayoutData(Name, NumberSegments, ref SegmentType, ref Station, ref Grade, CoordinateSystem, ref Z)` |
| [H] | `GetGeneralData(Name, ref CoordinateSystem, ref StartX, ref StartY, ref StartZ, ref StartGlobalX, ref StartGlobalY, ref StartGlobalZ, ref InitialStation, ref InitialBearing, ref InitialGrade, ref EndStation)` |

Probado solo en recto y horizontal, con rumbo `N900000E` (hacia +X). Curvas, rasantes y peralte: [T].

## Tablero (deck section)

| Estado | Firma |
|---|---|
| [H] | `AddNew(ref Name, BridgeSectionType)` (7 = vigas T) |
| [H] | `SetGeneralData(Name, SlabMaterial, GirderMaterial, NumberInteriorGirders, TotalWidth, TotalDepth, KeepGirdersVertical)` |
| [H] | `SetSlabThicknessData(Name, SlabThickness)` |
| [H] | `SetExteriorGirderData(Name, DepthAboveFlare, FlareDepth, ThicknessAboveFlare, ThicknessBelowFlare)` |
| [H] | `SetInteriorGirderData(Name, DepthAboveFlare, FlareDepth, ThicknessAboveFlare, ThicknessBelowFlare)` |
| [H] | `SetLeftOverhangDimensions(Name, OverhangLength, OuterThickness)` |
| [H] | `CheckParametricDeckSection(Name, ref ErrorMessage)` |

El número de vigas que pide `SetGeneralData` es el de **interiores**. `CheckParametricDeckSection` devuelve el motivo cuando la
sección no cierra: conviene llamarla siempre. Las demás familias (cajón, losa, preesforzado, acero) tienen interfaz propia: [T].

## Apoyos, estribos, pilas y diafragmas

| Estado | Firma |
|---|---|
| [H] | `SetBearingUser(Name, ref ReleaseType, ref Stiffness)` |
| [H] | `SetAbutment(Name, SuperConnection, DistanceFromBridgeEnd, FoundationProperty, SubstructureType, BeamProperty, BeamLength)` |
| [H] | `SetGeneralData(Name, CapBeamSection, CapBeamLength, SupportType, NumberColumns, Foundation, BentType)` |
| [H] | `SetColumnData(Name, ref Section, ref Distance, ref Height, ref Angle, ref Foundation)` |
| [H] | `SetSuperConnectionSingleLine(Name, SuperConnection)` |
| [H] | `SetSolid(Name, Thickness, Depth, UseGirderDepthInstead, Material, UseSlabMaterialInstead)` |
| [T] | `cBMFoundationSpring`, `cBMRestrainer`, `cBMSoilProfile` |

- Grados del apoyo, en orden: U1 (vertical), U2, U3, R1, R2, R3. Códigos: 1 libre, 2 fijo, 3 resorte (el 3, no probado).
- La altura de columna se mide desde la cara **superior** del cabezal. La barra de la columna nace en el eje del cabezal.

## Objeto de puente y luces

| Estado | Firma |
|---|---|
| [H] | `AddNewGeneral(ref Name, LayoutLine, DeckSection, StartAbutment, StartBearing, EndAbutment, EndBearing)` |
| [H] | `SetSpanLayoutByLength(Name, ref StartStation, ref SpanName, ref SpanLength)` |
| [H] | `GetSpanLayout(Name, ref StartStation, ref SpanName, ref EndStation, ref SpanLength)` |
| [H] | `SetDeckSectionAssigns(Name, ref SpanName, ref DeckSection)` |
| [H] | `SetSubstructureAssignment(Name, AbutmentLocation, SubstructureType, AbutmentOrBentProperty, Elevation, HorizontalOffset)` |
| [H] | `SetBearingAssignment(Name, AbutmentLocation, BearingAssignmentType, BearingProperty, RestrainerProperty, ElevationAtLayoutLine, RotationAngle, NumberOfBearings, UniformSpacing, BearingOffset)` |
| [H] | `SetBentAssignment(Name, SpanNameBeforeBent, BentProperty, BentDirection)` |
| [H] | `SetBentLocation(Name, SpanNameBeforeBent, ref Elevation, ref HorizontalOffset)` |
| [H] | `SetBearingAssignment(Name, SpanNameBeforeBent, BearingLocation, BearingAssignmentType, BearingProperty, RestrainerProperty, ElevationAtLayoutLine, RotationAngle, NumberOfBearings, UniformSpacing, BearingOffset)` |
| [H] | `AddNew(Name, SpanName, DiaphragmDistance, DiaphragmProperty, Location, GirderNumber, Bearing, ReferenceLine, ref ErrorMessage)` |
| [H] | `Update(Name, Action, ModelType, SubmeshSize, ApplyAreaPropModifier, MaxDeckSegmentLength, MaxCapSegmentLength, MaxColumnSegmentLength, MeshSlabAtCriticalSteelIGirderLocations)` |
| [H] | `GetBridgeObjectsWithPendingChanges(ref NumberNames, ref Name)` |
| [T] | `cBMHingeAssign`, `cBMSpliceAssign`, `cBMVariationAssign`, `cBMSuperelevationAssign`, `cBMLoadAssign*` |

`Update` se probó con acción 4 (borrar y crear) y modelo 2 (áreas). Modelos de barras y sólidos: [T].

## Carriles y vehículos

| Estado | Firma |
|---|---|
| [H] | `AddNewFromLayoutLine(ref Name, ref LayoutLineName)` |
| [H] | `SetLaneFromLayoutLine(Name, NumberLaneStations, ref LayoutLine, ref Station, ref Offset, ref Width, ref Radius, LaneType, LoadGroup, LeftEdgeIsExterior, RightEdgeIsExterior, MaxDiscAlongLane, MaxDiscAcrossLane, UseDiscFactorSpan, UseDiscFactorLane, DiscFactorSpan, DiscFactorLane, Color, Notes)` |
| [X] | `SetVerticalLoads(Name, UniformLoadSF, AxleLoadSF, NumberLoadDataSets, ref LoadLengthType, ref MinimumDistance, ref MaximumDistance, ref UniformLoad, ref UniformWidthType, ref UniformWidth, ref AxleLoad, ref AxleWidthType, ref AxleWidth)` |
| [H] | `GetVerticalLoads(Name, ref UniformLoadSF, ref AxleLoadSF, ref NumberLoadDataSets, ref LoadLengthType, ref MinimumDistance, ref MaximumDistance, ref UniformLoad, ref UniformWidthType, ref UniformWidth, ref AxleLoad, ref AxleWidthType, ref AxleWidth)` |
| [H] | `SetNotes(Name, ref Notes)` |
| [H] | `AddNew(ref Name, ref VehicleList, ref ScaleFactor)` |
| [H] | `SetLoads(Name, NumberLoads, ref VehClass, ref SF, ref Min, ref Max)` |
| [X] | `GetLoads(Name, ref NumberLoads, ref VehClass, ref SF, ref Min, ref Max)` |
| [H] | `SetLanesLoaded(Name, LoadNumber, NumberItems, ref MyName)` |
| [H] | `SetMultiLaneSF(Name, NumberItems, ref SF)` |

`SetVerticalLoads` guarda bien ejes, separaciones y carga de carril, pero **ignora los dos factores de escala**. Tramos de
carga: 1 delantero, 2 trasero, 3 de longitud fija, 4 de longitud variable. El HL-93K de la biblioteca de CSI se codifica 1, 3, 4, 2.

Las herramientas usan los perfiles de `src/cargas.py`. **Pendiente:** la vigencia del Reglamento de Puentes del MOPC (Unidad II,
Art. 68) y su factor cercano a 1.6 sobre AASHTO están sin confirmar con la DGRS. Toda respuesta con `MOPC-U2` lo dice.

## Tendones

Todo [T]. La secuencia que sugieren las firmas, sin ensayar:

- `AddNew(Name, ref ProgramDefinedNewTendonName)`
- `SetTendonParameters(Name, TendonName, JackFrom, MaterialName, TendonArea, MaxDiscretizationLength)`
- `SetVerticalLayout(Name, TendonName, NumberPoints, ref SegmentType, ref SegmentLengthType, ref TendonDistance, ref VerticalOffset, ref Slope)`
- `SetTendonLossParameters(Name, TendonName, CurvatureCoefficient, WobbleCoefficient, AnchorageSetSlip, ElasticShorteningStress, CreepStress, ShrinkageStress, SteelRelaxationStress)`
- `SetTendonLoad(Name, TendonName, ref TendonLoadPattern, ref LoadType, ref LoadValue)`

## Análisis y resultados

| Estado | Firma |
|---|---|
| [H] | `SetRunCaseFlag(Name, Run, All)` |
| [H] | `RunAnalysis()` (guarda el modelo en disco) |
| [H] | `GetCaseStatus(ref NumberItems, ref CaseName, ref Status)` (4 = terminado) |
| [H] | `BaseReact(ref NumberResults, ref LoadCase, ref StepType, ref StepNum, ref FX, ref FY, ref FZ, ref MX, ref ParamMy, ref MZ, ref GX, ref GY, ref GZ)` en casos estáticos |
| [X] | `BaseReact` en casos móviles: filas con FZ=0 |
| [H] | `CountSuperCut(Name, ref Count)` |
| [H] | `GetSuperCutLocation(Name, CutIndex, ref Location, ref Station, ref XRefPt, ref YRefPt, ref Skew, ref Grade, ref SuperElev)` |
| [H] | `BridgeSuperCutForces(Name, CutIndex, ResultF1, ResultF2, ResultF3, ResultM1, ResultM2, ResultM3, ResponseType, ref NumberResults, ref LoadCase, ref StepType, ref StepNum, ref F1, ref F2, ref F3, ref M1, ref M2, ref M3)` |
| [T] | `BridgeSuperCutLongitStress`, diseño y evaluación de carga (`cBridgeDesign`, `cBridgeDesignRequest`), etapas constructivas |

Los cortes se numeran desde 0, con uno a cada lado de cada sección. `ResponseType=1` no está documentado; con él, los
momentos coinciden con la estática.

## Trampas

1. **Factores del vehículo.** `SetVerticalLoads` devuelve 0 y deja los factores en 1. Quien confíe en el 0 pierde la
   amplificación dinámica (ejes un 25 % por debajo). Se multiplican los ejes antes y se lee de vuelta.
2. **Cotas por defecto.** Apoyos a −1.8288 m (6 pies) y cabezales a −2.4384 m (8 pies), sin relación con el canto del tablero.
   `crear_puente` obliga a dar las dos.
3. **Reacciones de carga móvil.** `BaseReact` da 0 sin error. La herramienta lo rechaza.
4. **`Moving.GetLoads`** devuelve 1 y la clase vacía, incluso en casos que analizan bien. Se lee la tabla
   `Case - Moving Load 1 - Lane Assignments`.
5. **Vehículos importados.** `SetVerticalLoads` devuelve 1 sobre ellos. `AddCopy` de un HL-93K conserva sus factores 1/1.33.
6. **Listas vacías.** Algunas lecturas devuelven contador 0 y `(None,)`: manda el contador.
7. **Longitud fija.** En el tramo 3 la separación máxima se ignora y se lee 0.
8. **Firmas engañosas.** `GetLaneFromLayoutLine` exige `Color` y `Notes` como entrada. `SetNotes` pide la nota por referencia.
9. **PowerShell 5.1.** Hay que pasar todos los opcionales, los enumerados con `[Enum]::ToObject` y los arreglos con `[ref]`.

## ¿Hace falta un plugin nativo?

**No por ahora.** Todo lo probado funcionó desde fuera.

- Un plugin recibe el mismo `SapModel`: no da acceso a más funciones.
- Registrarlo exige permisos de administrador, y sus acciones no se pueden deshacer.
- Aportaría un botón y ventanas dentro del programa. También podría ser más rápido, pero **no se midió**.

Tendría sentido si se quiere una herramienta para usar a mano dentro de CSiBridge, sin asistente.

## Referencias consultadas

- `austinulfers/csibridge-mcp`: servidor MCP genérico para CSiBridge. Licencia FSL-1.1-MIT; solo se leyó, no se copió código.
- `fbrandao2k/SAP2000-CsiBridge--APIs` y `jantozor/CSiAPIExamples`: ejemplos de la API general, sin Bridge Modeler.
- Manuales instalados con CSiBridge 27 (API general y API del modelador).
