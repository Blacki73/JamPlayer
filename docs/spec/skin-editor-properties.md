# Spec: Eigenschaften der Skin-Elemente im Original-Editor (v0.1, E0 erster Durchgang)

Stand: 2026-12-22. Quelle: **Beobachtung** des Original-Skin-Editors (5.40.1435) in der Referenzumgebung:
neues Projekt (Vorlage „NewSkin“), im Formular `AIMPMainForm` einen `LayoutContainer` angelegt und jede
Elementklasse der Werkzeugleiste einmal eingefügt; der Objektinspektor („All“) wurde abgelesen
(Bildschirmfoto + Texterkennung, Bilder in `spec-ref/shots/ref/se/cls2/`). Keine Programmanalyse.

**Grenzen dieses Durchgangs** (E0 wird fortgesetzt):
- Werte sind die **Vorgaben eines frisch eingefügten Elements** in diesem Projekt; Bildwerte (`Skin`, `Texture`)
  können aus der Projektvorlage stammen [UNBESTÄTIGT, ob klassenweit].
- Aufklappbare Eigenschaften (`>` in der Tabelle: Schriften, `PlaceInfo`, `Skin` …) sind noch nicht aufgeklappt.
- Wertebereiche (Grenzwerte, erlaubte Enum-Werte) sind noch nicht erhoben.
- Texterkennung: Namen geprüft gegen die Bilder nur stichprobenhaft; Zweifel → Bild ansehen.

Spalte „Unter“: ✓ = aufklappbar (Untereigenschaften). „(TASE…)“ = zusammengesetzter Typ.

## `TASELayoutContainer`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Alignment` | `laTop` |  |
| `AlignmentLevel` | `0` |  |
| `AlignmentMargins` | `(0,0,0,0)` | ✓ |
| `AllowResizeByHeight` | `True` |  |
| `AllowResizeByWidth` | `True` |  |
| `AutoHide` | `False` |  |
| `AutoHideParentSizeThreshold` | `0` |  |
| `AutoSize` | `True` |  |
| `Bindings` | `(TASEBindings)` |  |
| `ClipChildren` | `False` |  |
| `Color` | `None` | ✓ |
| `DisplayName` | (leer) |  |
| `InitialVisible` | `True` |  |
| `KeepAspectRatioOnResize` | `False` |  |
| `LayoutDirection` | `IdDefautt` |  |
| `Name` | `LayoutContainer1` |  |
| `PopupMenu` | (leer) |  |
| `SizeMaximal` | `(0,0)` | ✓ |
| `SizeMinimal` | `(0,0)` | ✓ |
| `Tag` | `0` |  |
| `Texture` | `No Image` | ✓ |
| `ZOrder` | `if` [OCR?] |  |

Ereignisse: `OnResize`

## `TASEButton`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Alignment` | `taCenter` |  |
| `AlignmentVertical` | `taVerticalCenter` |  |
| `AllowFading` | `True` |  |
| `AutoSize` | `it]` [OCR?] | ✓ |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Caption` | (leer) |  |
| `ClickOnDragOver` | `False` |  |
| `Fonts` | `(TASEButtonFonts)` | ✓ |
| `FramesPerState` | `4` |  |
| `Hint` | (leer) |  |
| `HitTestByText` | `False` |  |
| `Name` | `Button` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `20x21` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `0` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEPanel`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `FFFSF5F5` | ✓ |
| `Hint` | (leer) |  |
| `HitTestByChildren` | `False` |  |
| `Name` | `Panel` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `if` [OCR?] |  |

Ereignisse: `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESwitch`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AllowFading` | `True` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `FramesPerState` | `4` |  |
| `Hint` | (leer) |  |
| `Name` | `Switch` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `13x13` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `2` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASETextDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Alignment` | `taLeftJustify` |  |
| `AlignmentVertical` | `taVerticalCenter` |  |
| `AutoSize` | `ft]` [OCR?] | ✓ |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `None` | ✓ |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Font` | `Sans, Spt` [OCR?] | ✓ |
| `Hint` | (leer) |  |
| `HitTestByText` | `False` |  |
| `Name` | `TextDisplay` |  |
| `PlaceInfo` | `(TASEConrtrolPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Tag` | `0` |  |
| `Template` | (leer) |  |
| `ZOrder` | `3` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASETextDisplayEx`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Alignment` | `taLeftJustify` |  |
| `Alignment` | `ertical taAlignTop` [OCR?] |  |
| `AutoSize` | `ft]` [OCR?] | ✓ |
| `AutoUrlDetect` | `False` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `None` | ✓ |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Font` | `Sans, Spt` [OCR?] | ✓ |
| `FontColorForHyperlinks` | `Default` | ✓ |
| `Hint` | (leer) |  |
| `HitTestByText` | `False` |  |
| `Layout` | `SingleLine` |  |
| `Name` | `TextDisplayEx` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Tag` | `0` |  |
| `Template` | (leer) |  |
| `ZOrder` | `4` |  |

Ereignisse: `OnClick`, `OnHyperlinkClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEAnimator`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AnimationInterval` | `100` |  |
| `AnimationReversed` | `False` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Name` | `Animator` |  |
| `PlaceInfo` | `(TASEControlPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `16x16` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `5` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEBlurredGlass`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `BlurLevel` | `20` |  |
| `Color` | `None` | ✓ |
| `Hint` | (leer) |  |
| `Name` | `BlurredGlass` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `6` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEStateDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Name` | `StateDisplay` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `38x37` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `7` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASECoverArtDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Animation` | `cdaNone` |  |
| `AnimationOptionsPaperSlide` | `(TASEPaperSlideAnimati...` [OCR?] | ✓ |
| `AnimationTime` | `1000` |  |
| `AnimationTransitionMode` | `ateLinear` |  |
| `AutoAdjustContentBounds` | `False` |  |
| `Bindings` | `(CoverAnDisplay Displa...` [OCR?] |  |
| `BlendingMode` | `brmNormeal` |  |
| `BlendingModeOpacity` | `255` |  |
| `BlurLevel` | `0` |  |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Name` | `CoverAnDisplay` |  |
| `PlaceInfo` | `(TASEConrtrolPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `8` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEDigitsDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Digits` | `3` |  |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `IndentBetweenDigits` | `0` |  |
| `Name` | `DigitsDisplay` |  |
| `PlaceInfo` | `(TASEControlPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `9x14` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `9` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEEqualizerDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(EqualizerDisplay Action ...` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `ColorCurve` | `@ FFDos023` [OCR?] | ✓ |
| `ColorCurveArea2` | `Default` | ✓ |
| `ColorCurveArea2` | `Default` | ✓ |
| `ColorPreamp` | `l@ FF763600` [OCR?] | ✓ |
| `Hint` | (leer) |  |
| `Name` | `EqualizerDisplay` |  |
| `PlaceInfo` | `(TASEControlPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `153x22` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `10` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASERating`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(Rating Display Value <-> pri` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Hint` | (leer) |  |
| `IndentBetweenFrames` | `0` |  |
| `Name` | `Rating` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `l2xlz` [OCR?] | ✓ |
| `SkinLayout` | `States` |  |
| `Tag` | `0` |  |
| `ZOrder` | `11` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASETimeDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Digits` | `6` |  |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `IndentBetweenDigits` | `0` |  |
| `Name` | `TimeDisplay` |  |
| `PlaceInfo` | `(TASEControlPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `9x14` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `R` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESpectrogramDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(SpectrogramDisplay Di...` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `ColorBackground` | `I FFoooooo` [OCR?] | ✓ |
| `ColorContent` | `FFFFFFFF` | ✓ |
| `ContentOffsets` | `(0,0,0,0)` | ✓ |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Name` | `SpectrogramDisplay` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Source` | `ssCommon` |  |
| `Tag` | `0` |  |
| `ZOrder` | `13` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESpectrumDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(SpectrumDisplay Displa. ..` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `FFFFFFFF` | ✓ |
| `ColumnsCount` | `20` |  |
| `ColumnsIndent` | `1` |  |
| `DisablePeaks` | `False` |  |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Name` | `SpectrumDisplay` |  |
| `PeakColor` | `_ FFFFFFOO` [OCR?] | ✓ |
| `PeakColumns` | `No Image` | ✓ |
| `PeakColumnsSegmentation` | `1` |  |
| `PeakLimits` | `No Image` | ✓ |
| `PeakLimitsSegmentat...` [abgeschnitten] | `1` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Source` | `ssCommon` |  |
| `Tag` | `0` |  |
| `ZOrder` | `14` |  |

Ereignisse: `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEVisualDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(VisualDisplay Display Va...` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Hint` | (leer) |  |
| `Name` | `VisualDisplay` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | `pmDisplay` |  |
| `Skin` | `164x75` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `15` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEWaveformDisplay`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(WaveformDisplay Displ...` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `ColorBackground` | `I FFoooooo` [OCR?] | ✓ |
| `ColorContent` | `FFFFFFFF` | ✓ |
| `ContentOffsets` | `(0,0,0,0)` | ✓ |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Name` | `WavetormDisplay` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `Source` | `ssCommon` |  |
| `Tag` | `0` |  |
| `ZOrder` | `16` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEGauge`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `None` | ✓ |
| `ColorProgress` | `None` | ✓ |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Kind` | `gkHorizontal` |  |
| `Name` | `Gauge` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `ReactionSpeedLevel...` [abgeschnitten] | `100` |  |
| `ReactionSpeedLevelUp` | `100` |  |
| `Skin` | `120x110` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `7` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESeekBar`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AllowFading` | `True` |  |
| `Bindings` | `(SeekBar Waveform <-> prv` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `I FFooooo0` [OCR?] | ✓ |
| `ColorProgress` | `@ FrFsososo` [OCR?] | ✓ |
| `ColorSelection` | `\— 78FFFFOO` [OCR?] | ✓ |
| `ColorSelectionProgress` | `J FF999464` [OCR?] | ✓ |
| `Hint` | (leer) |  |
| `Name` | `SeekBar` |  |
| `Orientation` | `oHorizontal` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | `pmJump` |  |
| `ProgressFillingMode` | `pfmOverlay` |  |
| `Segmentation` | `0` |  |
| `Skin` | `No Image` | ✓ |
| `SkinSelection` | `No Image` | ✓ |
| `SkinThumb` | `No Image` | ✓ |
| `SkinThumbCenterOff...` [abgeschnitten] | `0` |  |
| `Tag` | `0` |  |
| `TextLabels` | `(TASESliderTextLabels)` | ✓ |
| `Waveform` | `(TASESliderWaveform)` | ✓ |
| `ZOrder` | `18` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEScrollBar`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AllowFading` | `True` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Hint` | (leer) |  |
| `Name` | `ScrollBar` |  |
| `Orientation` | `oHorizontal` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `11x9` | ✓ |
| `SkinButtonDown` | `13x93` | ✓ |
| `SkinButtonUp` | `12x9` | ✓ |
| `SkinThumb` | `9x9` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `19` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEScrollBar`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AllowFading` | `True` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Hint` | (leer) |  |
| `Name` | `ScroliBar1` |  |
| `Orientation` | `oVertical` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `9x11` | ✓ |
| `SkinButtonDown` | `9x13` | ✓ |
| `SkinButtonUp` | `9x12` | ✓ |
| `SkinThumb` | `9x9` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `20` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESlider`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AllowFading` | `True` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `None` | ✓ |
| `ColorProgress` | `None` | ✓ |
| `Hint` | (leer) |  |
| `Name` | `Slider` |  |
| `Orientation` | `oHorizontal` |  |
| `PlaceInfo` | `(TASEControlPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `ProgressFillingMode` | `pfmOverlay` |  |
| `Segmentation` | `0` |  |
| `Skin` | `39x6` | ✓ |
| `SkinThumb` | `No Image` | ✓ |
| `SkinThumbCenterOff...` [abgeschnitten] | `0` |  |
| `Tag` | `0` |  |
| `ZOrder` | `21` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESlider`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AllowFading` | `True` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `None` | ✓ |
| `ColorProgress` | `None` | ✓ |
| `Hint` | (leer) |  |
| `Name` | `Slider1` |  |
| `Orientation` | `oVertical` |  |
| `PlaceInfo` | `(TASEControlPlacelnfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `ProgressFillingMode` | `pfmOverlay` |  |
| `Segmentation` | `0` |  |
| `Skin` | `6x39` | ✓ |
| `SkinThumb` | `No Image` | ✓ |
| `SkinThumbCenterOff...` [abgeschnitten] | `0` |  |
| `Tag` | `0` |  |
| `ZOrder` | `22` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESliderMasked`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `FlipHorizontally` | `False` |  |
| `Flip` | `False` |  |
| `Hint` | (leer) |  |
| `Name` | `SliderMasked` |  |
| `PlaceInfo` | `(TASEConrtrolPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `24x24` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `23` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASEPageSelector`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(PageSelector Action <->...` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Hint` | (leer) |  |
| `Name` | `PageSelector` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `13x9` | ✓ |
| `Tag` | `0` |  |
| `ZOrder` | `24` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASETabControl`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `AllowFading` | `True` |  |
| `Bindings` | `(TASEBindings)` |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `DragDropIndicator` | `I Froooooo` [OCR?] | ✓ |
| `DragDropIndicatorBorder` | `[J FFooo000` [OCR?] | ✓ |
| `DragDropIndicatorind...` [abgeschnitten] | `0` |  |
| `Hint` | (leer) |  |
| `Name` | `TabControl` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `Skin` | `No Image` | ✓ |
| `TabsOffset` | `(0,0,0,0)` | ✓ |
| `TabsOptions` | `(TASETabControlOptions)` | ✓ |
| `Tag` | `0` |  |
| `VerticalLayout` | `False` |  |
| `ZOrder` | `25` |  |

Ereignisse: `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

## `TASESearchEdit`

| Eigenschaft | Vorgabe | Unter |
|---|---|---|
| `Bindings` | `(SearchEdit. Action <-> Pl...` [OCR?] |  |
| `BlendingMode` | `bmNormal` |  |
| `BlendingModeOpacity` | `255` |  |
| `Color` | `None` | ✓ |
| `Font` | `Sans, Spt` [OCR?] | ✓ |
| `Hint` | (leer) |  |
| `HintTextColor` | `Default` | ✓ |
| `Name` | `SearchEdit` |  |
| `PlaceInfo` | `(TASEControlPlaceInfo)` | ✓ |
| `PopupMenu` | (leer) |  |
| `SelectionColor` | `O) FF3096FA` [OCR?] | ✓ |
| `SelectionTextColor` | `FFFFFFFF` | ✓ |
| `Skin` | `No Image` | ✓ |
| `Tag` | `0` |  |
| `TextAlign` | `taLeftJustify` |  |
| `ZOrder` | `26` |  |

Ereignisse: `OnClick`, `OnMouseDown`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseMove`, `OnMouseUp`, `OnResize`

