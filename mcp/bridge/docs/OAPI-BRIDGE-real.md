# API del Bridge Modeler de CSiBridge 27: lo comprobado

Comprobado el 2026-12-17 con CSiBridge 27.1.0 por COM, desde fuera del programa, sobre copias, en dos tandas (etapas 2 y 3). Las firmas salen de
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

[H] Regla del 90 % de dos camiones: tramos 1, 3, 3, 4, 3, 3, 2, con una separación variable de 15 m como mínimo y sin máximo
(0), ejes y carril ya multiplicados por 0.9, y
`SetUsage(Name, LaneNegativeMomentsAtSupports, InteriorVerticalSupportForces, AllOtherResponses)` con verdadero, verdadero
y falso. Es la codificación del HL-93S de la biblioteca de CSI. Con ella, el momento sobre la pila sube al valor de la regla
y el del vano no cambia. [H] `SetInitialCase(Name, InitialCase)` da al caso móvil la rigidez del final de un caso por etapas.

Las herramientas usan los perfiles de `src/cargas.py`. **Pendiente:** la vigencia del Reglamento de Puentes del MOPC (Unidad II,
Art. 68) y su factor cercano a 1.6 sobre AASHTO están sin confirmar con la DGRS. Toda respuesta con `MOPC-U2` lo dice.

## Viga I prefabricada y su tablero

| Estado | Firma |
|---|---|
| [H] | `SetPrecastI_1(Name, MatProp, ref B, ref D, ref T, ref C, Color, Notes, GUID)` |
| [H] | `GetSectProps(Name, ref Area, ref As2, ref As3, ref Torsion, ref I22, ref I33, ref S22, ref S33, ref Z22, ref Z33, ref R22, ref R33)` |
| [H] | `AddNew(ref Name, BridgeSectionType)` con tipo 11 |
| [H] | `SetGeneralData(Name, SlabMaterial, NumberInteriorGirders, TotalWidth, GirderLongitudinalLayout)` |
| [H] | `SetGirderSectionProperties(Name, ConstantGirderSection, ref GirderSection)` |
| [H] | `SetGirderSpacingData(Name, ConstantSpacing, ref Spacing)` |
| [H] | `SetLeftOverhangDimensions(Name, OverhangLength, DistanceToFillet, OuterThickness)` |

Codificación comprobada de `SetPrecastI_1` para una viga con una sola cartela arriba y otra abajo:
`B = [ala, bulbo, vuelo del ala, 0]`, `D = [canto, ala, 0, cartela superior, cartela inferior, bulbo, 0]`, `T = [alma, alma]`.
Con otro reparto, CSiBridge acepta los datos y da un área distinta. La herramienta compara área e inercia con un cálculo por partes.

En el voladizo, `DistanceToFillet` no puede ser menor que medio ala de la viga. Si lo es, `CheckParametricDeckSection`
lo dice, pero `Update` devuelve 0 y no genera nada.

## Tendones de postensado

| Estado | Firma |
|---|---|
| [X] | `AddNew(Name, ref ProgramDefinedNewTendonName)`: crea el tendón, pero devuelve el nombre que se le pasó, no el real |
| [H] | `Count(Name, ref NumberTendons, ref TendonName)` |
| [H] | `ChangeName(Name, TendonName, NewTendonName)` |
| [H] | `SetGeneralParameters(Name, TendonName, ReferenceLine, ModelingOption)` con opción 2 (elementos) |
| [X] | `SetGeneralParameters` con opción 1 (cargas): devolvió 1 en 40 de 50 tendones |
| [H] | `SetTendonParameters(Name, TendonName, JackFrom, MaterialName, TendonArea, MaxDiscretizationLength)` |
| [H] | `QuickStartVerticalLayout(Name, TendonName, ShapeOption, SpanDefinitionOption)` con forma 6 |
| [X] | `SetVerticalLayout(Name, TendonName, NumberPoints, ref SegmentType, ref SegmentLengthType, ref TendonDistance, ref VerticalOffset, ref Slope)`: no cambia el número de puntos |
| [H] | `GetTabulatedTendonProfile(Name, TendonName, ref NumberPoints, ref GlobalX, ref GlobalY, ref GlobalZ, ref TendonDistance)` |
| [H] | `SetTendonLossParameters(Name, TendonName, CurvatureCoefficient, WobbleCoefficient, AnchorageSetSlip, ElasticShorteningStress, CreepStress, ShrinkageStress, SteelRelaxationStress)` |
| [H] | `SetTendonLoad(Name, TendonName, ref TendonLoadPattern, ref LoadType, ref LoadValue)` |
| [H] | `CopyToAllGirders(Name, TendonNameToCopy, DeleteCopiedTendon, ref ProgramDefinedNewTendonName)` |
| [H] | `Add(Name, MyType, SelfWTMultiplier, AddAnalysisCase)` con tipo 34 (pretensado) |
| [H] | Hundimiento de cuña y pérdidas declaradas (acortamiento, fluencia, retracción, relajación) en `SetTendonLossParameters` |
| [T] | Trazado horizontal, tendones rectos o con quiebros, tesado desde el final o desde los dos extremos |

- Un tendón nuevo trae μ = 0.15, K = 0.0002 por pie, 6.35 mm de hundimiento de cuña, pérdidas diferidas no nulas, 1 pulg² de
  área y 0.75 fpu. Hay que escribirlo todo.
- La cota vertical se mide desde un plano que no está documentado (en la prueba, el plano medio de la losa). La herramienta lo
  mide: da forma, lee el perfil y calcula la diferencia.
- Parábola simétrica: forma 6 de `QuickStartVerticalLayout` y después las cotas con los tipos 1, 5, 4, 2.
- Fricción comprobada: la fuerza a lo largo del cable sigue T₀·e^−(K·x + μ·α), con error máximo de 0.17 %.
- Modelado como elemento, el cable pierde fuerza cuando el hormigón se acorta: del 4 al 10 % en el centro en las pruebas.
- La cuña sigue la fórmula de fricción reflejada (longitud afectada = la que da el deslizamiento). Las pérdidas declaradas se
  restan uniformes a lo largo del cable, también la de acortamiento: con el cable como elemento, declararla la cuenta dos veces.

## Etapas constructivas

| Estado | Firma |
|---|---|
| [H] | `AddNewMixed(Name, GroupName, NumberRanges, ref StartSpan, ref StartDistance, ref EndSpan, ref EndDistance, TopSlab, Girders, BottomSlab, Diaphragms, Hinges, AbutmentBearings, BentColumns, BentCapBeams, BentBearings, Tendons, FoundationFootingAndPileCap, FoundationPiles, ClosurePour, ClosurePourGuide)` |
| [H] | `AddNewTopSlab(Name, GroupName, NumberRanges, ref Position, ref StartSpan, ref StartDistance, ref EndSpan, ref EndDistance)` |
| [H] | `GetAssignments(Name, ref NumberItems, ref ObjectType, ref ObjectName)` (1 punto, 2 barra, 4 tendón, 5 área, 7 enlace) |
| [H] | `SetLoadDistributed(Name, LoadPat, MyType, Dir, Dist1, Dist2, Val1, Val2, CSys, RelDist, Replace, ItemType)` |
| [H] | `SetCase(Name)` |
| [H] | `SetStageDefinitions_2(Name, NumberStages, ref Duration, ref Output, ref OutputName, ref Comment)` |
| [H] | `SetStageData_2(Name, Stage, NumberOperations, ref Operation, ref ObjectType, ref ObjectName, ref Age, ref MyType, ref MyName, ref SF)` (1 agregar, 3 cargar lo nuevo, 4 cargar) |
| [H] | `SetResultsSaved(Name, StagedSaveOption, StagedMinSteps, StagedMinStepsTD)` con 1 (al final de cada etapa) |
| [H] | `SetOptionNLStatic(Value)` con 2 (paso a paso) |
| [T] | `cBMLoadAssignSlabWetConcrete`, efectos diferidos (fluencia y retracción), quitar estructura, cambiar secciones |

- `GetAssignsMixed` devuelve los componentes del grupo tal como se pidieron.
- Los grupos generados se llaman `<puente>grupo`. Con el nombre corto, `SetStageData_2` devuelve 1.
- Sin `SetResultsSaved`, el caso solo guarda el estado final.
- `LoadCases.GetTypeOAPI_1` devuelve tipo 2 y subtipo 2 para un caso por etapas, no el 16 de la enumeración.
- La opción de salida por pasos (`SetOptionNLStatic`) es de la sesión de CSiBridge: al reiniciar vuelve a «envolvente».
- En una operación de agregar, `GetStageData_2` devuelve factor 0 aunque se escriba 1: el factor solo cuenta al cargar.
- La losa fresca se pone como carga lineal en las barras de viga. Es del modelo enlazado: `Update` la borra.
- Comprobado: activada la losa después de cargarla, su tensión es cero y la viga conserva la de la sección simple.

## Cargas permanentes sobre el tablero

| Estado | Firma |
|---|---|
| [H] | `AddNew(ref Name)` en `LoadDistribution.Area` y en `LoadDistribution.Line` |
| [H] | `SetLoadDistribution(Name, LoadType, CoordSystem, Direction, LeftEdgeValue, RightEdgeValue, LeftReferenceLocation, LeftLoadDistance, RightReferenceLocation, RightLoadDistance)` (superficie) |
| [H] | `SetLoadDistribution(Name, LoadType, CoordSystem, Direction, LoadValue, ReferenceLocation, LoadDistance)` (línea) |
| [H] | `AddNew(Name, LoadPat, LoadDistribution, StartStation, EndStation, LeftEdgeVariation, RightEdgeVariation)` en `BridgeObject.LoadAssignArea` |
| [H] | `AddNew(Name, LoadPat, LoadDistribution, StartStation, EndStation, TransverseVariation)` en `BridgeObject.LoadAssignLine` |
| [T] | Cargas puntuales, de temperatura y de viento del objeto de puente; variaciones a lo largo |

Probado con fuerza (1), sistema `GLOBAL`, dirección de gravedad (10) y referencias al borde izquierdo (1) y derecho (2). Al
leer, el sistema vuelve escrito `Global` hasta que se fija. La carga llega al modelo al hacer `Update`; no aparece en las
tablas de cargas de áreas, barras ni nudos, pero la reacción del caso es exactamente la carga puesta. En un caso por etapas
se aplica cargando el grupo de la losa.

## Fuerzas y tensiones por viga

| Estado | Firma |
|---|---|
| [H] | `BridgeSuperCutForcesGirder(Name, CutIndex, GirderIndex, ResultF1, ResultF2, ResultF3, ResultM1, ResultM2, ResultM3, ResponseType, ref NumberResults, ref LoadCase, ref StepType, ref StepNum, ref F1, ref F2, ref F3, ref M1, ref M2, ref M3)` |
| [H] | `BridgeSuperCutForcesGirder(Name, CutIndex, GirderIndex, ResultF1, ResultF2, ResultF3, ResultM1, ResultM2, ResultM3, ResponseType, ref NumberResults, ref LoadCase, ref StepType, ref StepNum, ref F1, ref F2, ref F3, ref m1, ref M2, ref M3)` |
| [H] | `BridgeSuperCutLongitStressGirder(Name, CutIndex, GirderIndex, GirderPart, StressAveraging, PointIndex, ref NumberResults, ref LoadCase, ref StepType, ref StepNum, ref Stress)` con `StressAveraging = 1` |
| [X] | La misma con `StressAveraging = 0`: tensión multiplicada por el número de vigas |
| [H] | `GetSuperCutStressPointGirder_1(Name, CutIndex, GirderIndex, GirderPart, PointIndex, ref X, ref Y, ref MatProp, ref Location, ref Note)` (parte 1 viga, parte 2 losa) |
| [X] | `GetSuperCutStressPoint(Name, CutIndex, PointIndex, ref X, ref Y, ref MatProp, ref Note)`: devolvió 1 en el tablero de vigas T |
| [T] | Tensiones principales, armadura y datos de tendón por corte |

Estas funciones no están en el manual de CSI. Lo comprobado:

- Se llega por `SapModel.Results.BASConcTBeamResult` y `BASPrecastCompResult`; la geometría, por `SapModel.BridgeAdvancedSuper`.
- Cada «viga» incluye su franja de losa. En un caso estático la suma de las vigas da el total del tablero, exacto.
- Las fuerzas son las del hormigón. Con tendones como elementos, el axil del corte es la fuerza de los cables con signo contrario.
- El momento por viga se refiere al centro de gravedad de la sección compuesta.
- En carga móvil cada viga tiene su envolvente; la suma no da el total.

## Combinaciones

| Estado | Firma |
|---|---|
| [H] | `RespCombo.Add(Name, ComboType)` con 0 (suma lineal), también con el modelo bloqueado |
| [H] | `RespCombo.SetCaseList(Name, ref CNameType, CName, SF)` con 0 (caso) |
| [H] | `RespCombo.GetCaseList(Name, ref NumberItems, ref CNameType, ref CName, ref SF)` |
| [H] | `Results.Setup.SetComboSelectedForOutput(Name, Selected)` |
| [H] | `Results.Setup.SetOptionMultiValuedCombo(Value)` con 2 (valores múltiples) |
| [T] | Envolventes, SRSS y combinaciones de combinaciones |

Una combinación de un caso por etapas y un caso móvil, leída con `SetOptionNLStatic(2)` y `SetOptionMultiValuedCombo(2)`, da
dos valores por etapa. El último par es la suma del estado final y la carga viva, y coincide con la suma a mano.

## Análisis y resultados

| Estado | Firma |
|---|---|
| [H] | `SetRunCaseFlag(Name, Run, All)` |
| [H] | `RunAnalysis()` (guarda el modelo en disco) |
| [H] | `GetCaseStatus(ref NumberItems, ref CaseName, ref Status)` (4 = terminado) |
| [H] | `BaseReact(ref NumberResults, ref LoadCase, ref StepType, ref StepNum, ref FX, ref FY, ref FZ, ref MX, ref ParamMy, ref MZ, ref GX, ref GY, ref GZ)` en casos estáticos |
| [X] | `BaseReact` en casos móviles: filas con FZ=0 |
| [H] | `JointReact(Name, ItemTypeElm, ...)` con el grupo `ALL` (ItemTypeElm = 2): reacciones de todos los nudos, también en carga móvil |
| [H] | `PointObj.GetLocalAxes(Name, ref a, ref b, ref c, ref Advanced)`: los nudos del Bridge Modeler tienen ejes girados |
| [H] | `CountSuperCut(Name, ref Count)` |
| [H] | `GetSuperCutLocation(Name, CutIndex, ref Location, ref Station, ref XRefPt, ref YRefPt, ref Skew, ref Grade, ref SuperElev)` |
| [H] | `BridgeSuperCutForces(Name, CutIndex, ResultF1, ResultF2, ResultF3, ResultM1, ResultM2, ResultM3, ResponseType, ref NumberResults, ref LoadCase, ref StepType, ref StepNum, ref F1, ref F2, ref F3, ref M1, ref M2, ref M3)` |
| [T] | Diseño y evaluación de carga (`cBridgeDesign`, `cBridgeDesignRequest`) |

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
8. **Nombre del tendón.** `AddNew` devuelve el nombre que se le pasó; el real se obtiene con `Count`.
9. **Trazado del tendón.** `SetVerticalLayout` recorta los datos a los puntos que ya existen y devuelve 0: un tendón nuevo
   queda casi recto. Antes hay que llamar a `QuickStartVerticalLayout`, y después comparar el perfil con la curva pedida.
10. **Copia de tendones.** `CopyToAllGirders` copia a las demás vigas. Si se le pide borrar el original, esa viga queda sin cable.
11. **Grupos de etapa.** El grupo de objetos lleva el nombre del puente delante: `<puente>grupo`.
12. **Tensión por viga.** Con `StressAveraging = 0` sale multiplicada por el número de vigas.
13. **Reacciones en ejes locales.** `JointReact` da las fuerzas en los ejes locales del nudo. En los nudos de apoyo que genera
    el Bridge Modeler la vertical es F1, no F3: leída como F3, la reacción de peso propio de una pila sale 0.
14. **Salida por pasos.** Tras reiniciar CSiBridge, un caso por etapas se lee como envolvente (máximo y mínimo) y no por etapa.
    Hay que fijar la opción en cada lectura y comprobarla.
15. **Instancia compartida.** Si otra sesión llama al mismo CSiBridge durante un `File.Save`, este puede devolver 1 aunque guarde.
16. **Fuerza del tendón.** Con el cable como elemento, la fuerza real es menor que la del gato menos la fricción.
17. **Firmas engañosas.** `GetLaneFromLayoutLine` exige `Color` y `Notes` como entrada. `SetNotes` pide la nota por referencia.
18. **Combinación con etapas.** Leída como envolvente (opción por defecto), mezcla todas las etapas con la carga viva: en la
    prueba dio 19 654 kPa de tracción en el fondo, que es la viga sola más la carga viva. Hay que leerla por pasos y quedarse
    con el último. Además, las etiquetas «Max Step» y «Min Step» vienen cruzadas con los valores.
19. **PowerShell 5.1.** Hay que pasar todos los opcionales, los enumerados con `[Enum]::ToObject` y los arreglos con `[ref]`.

## ¿Hace falta un plugin nativo?

**No por ahora.** Todo lo probado funcionó desde fuera.

- Un plugin recibe el mismo `SapModel`: no da acceso a más funciones.
- La etapa 3 lo confirma: sección I, tendones, etapas y tensiones por viga salieron desde fuera.
- Registrarlo exige permisos de administrador, y sus acciones no se pueden deshacer.
- Aportaría un botón y ventanas dentro del programa. También podría ser más rápido, pero **no se midió**.

Tendría sentido si se quiere una herramienta para usar a mano dentro de CSiBridge, sin asistente.

## Referencias consultadas

- `austinulfers/csibridge-mcp`: servidor MCP genérico para CSiBridge. Licencia FSL-1.1-MIT; solo se leyó, no se copió código.
- `fbrandao2k/SAP2000-CsiBridge--APIs` y `jantozor/CSiAPIExamples`: ejemplos de la API general, sin Bridge Modeler.
- Manuales instalados con CSiBridge 27 (API general y API del modelador).
