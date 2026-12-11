# Anhang zu skin-object-model.md: Katalog (automatisch erzeugt)

**Stand:** 2026-12-11 · Spec-Team · erzeugt aus 197 Layout-/Schema-Dokumenten von 21 Katalog-Skins (Quellen und Erklärung: `skin-object-model.md`). Zahlen = Vorkommen in der Stichprobe. Wertarten sind aus den Werten abgeleitet: `int`, `float` (auch Paare wie `210,220`, Trenner Komma [UNBESTÄTIGT]), `bool` (`True`/`False`), `listeN` (N Ganzzahlen, kommagetrennt), `enum` (Bezeichner mit Kleinbuchstaben-Präfix), `farbe?` (Ganzzahl ≥ 2^24, vermutlich ARGB), `ressource` (Name einer Skin-Ressource), `text`, `leer`. `@x` = zusätzliches Attribut am `property`-Element, `<link>` = enthält Bindings, `<property>` = zusammengesetzt (Unter-Eigenschaften mit Punkt-Namen).

## A. Elementklassen und Eigenschaften

### `Button` (2641×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `PlaceInfo` | 2641 |  | @anchors 2641, @margins 2641, @Size 2641 |  |
| `Skin` | 2641 | ressource 2118 | @AllowColoration 366, @link 523, @MaskFrame 5, @HitTestMask 14, @HitTestMode 14 |  |
| `Fonts` | 2422 |  | <property> 2422 |  |
| `Fonts.Normal` | 2422 |  | <property> 2129 |  |
| `Fonts.Hot` | 2422 |  | <property> 2129 |  |
| `Fonts.Pressed` | 2422 |  | <property> 2129 |  |
| `Fonts.Disabled` | 2422 |  | <property> 2123 |  |
| `Bindings` | 2420 |  | <link> 5380 |  |
| `Fonts.Normal.ID` | 1705 | text 1612, ressource 93 |  |  |
| `Fonts.Hot.ID` | 1704 | text 1609, ressource 95 |  |  |
| `Fonts.Pressed.ID` | 1704 | text 1613, ressource 91 |  |  |
| `Fonts.Disabled.ID` | 1623 | text 1534, ressource 89 |  |  |
| `Fonts.Pressed.Name` | 1484 | text 1484 |  |  |
| `Fonts.Hot.Name` | 1482 | text 1482 |  |  |
| `Fonts.Hot.Height` | 1475 | int 1475 |  |  |
| `Fonts.Pressed.Height` | 1474 | int 1474 |  |  |
| `Fonts.Disabled.Name` | 1471 | text 1471 |  |  |
| `Fonts.Normal.Name` | 1468 | text 1468 |  |  |
| `Fonts.Disabled.Height` | 1464 | int 1464 |  |  |
| `Fonts.Normal.Height` | 1457 | int 1457 |  |  |
| `Fonts.Disabled.Quality` | 1361 | enum 1361 |  | `fqDefault`, `fqAntialiased` |
| `Fonts.Hot.Quality` | 1357 | enum 1357 |  | `fqDefault`, `fqAntialiased` |
| `Fonts.Pressed.Quality` | 1357 | enum 1357 |  | `fqDefault`, `fqAntialiased` |
| `Fonts.Disabled.Color` | 1318 | farbe? 441, int 877 |  |  |
| `Fonts.Pressed.Color` | 1310 | farbe? 433, int 877 |  |  |
| `Fonts.Normal.Color` | 1310 | farbe? 433, int 877 |  |  |
| `Fonts.Hot.Color` | 1296 | farbe? 419, int 877 |  |  |
| `Fonts.Normal.Quality` | 1295 | enum 1295 |  | `fqDefault`, `fqAntialiased` |
| `Fonts.Disabled.Style` | 1286 | leer 1264, enum 22 |  | `fsBold` |
| `Fonts.Pressed.Style` | 1270 | leer 1245, enum 25 |  | `fsBold`, `fsUnderline` |
| `Fonts.Hot.Style` | 1261 | leer 1237, enum 24 |  | `fsBold` |
| `Fonts.Normal.Style` | 1259 | enum 24, leer 1235 |  | `fsBold` |
| `PopupMenu` | 493 | enum 486, text 7 |  | `pmQuickOptions`, `pmMainMenu`, `pmSorting`, `pmMLGroupingPresets`, `pmUtilities`, `pmPlaylistList` |
| `FramesPerState` | 298 | int 298 |  |  |
| `Caption` | 245 | text 245 |  |  |
| `Hint` | 212 | text 212 |  |  |
| `Fonts.Pressed.ColorID` | 130 | text 130 |  |  |
| `HitTestByText` | 127 | bool 127 |  |  |
| `Fonts.Hot.ColorID` | 70 | text 70 |  |  |
| `Fonts.Normal.Shadow` | 61 |  | <property> 61 |  |
| `Fonts.Normal.Shadow.Color` | 61 | farbe? 60, int 1 |  |  |
| `Fonts.Normal.Shadow.Direction` | 61 | enum 61 |  | `mzClient`, `mzTop` |
| `Fonts.Hot.Shadow` | 61 |  | <property> 61 |  |
| `Fonts.Hot.Shadow.Blur` | 61 | int 61 |  |  |
| `Fonts.Hot.Shadow.Direction` | 61 | enum 61 |  | `mzClient` |
| `Fonts.Pressed.Shadow` | 61 |  | <property> 61 |  |
| `Fonts.Pressed.Shadow.Blur` | 61 | int 61 |  |  |
| `Fonts.Pressed.Shadow.Direction` | 61 | enum 61 |  | `mzClient` |
| `Fonts.Normal.Shadow.Blur` | 60 | int 60 |  |  |
| `Fonts.Hot.Shadow.Color` | 60 | farbe? 60 |  |  |
| `Fonts.Pressed.Shadow.Color` | 60 | farbe? 60 |  |  |
| `Alignment` | 58 | enum 58 |  | `taLeftJustify`, `taRightJustify` |
| `Fonts.Disabled.Shadow` | 57 |  | <property> 57 |  |
| `Fonts.Disabled.Shadow.Color` | 57 | farbe? 57 |  |  |
| `Fonts.Disabled.Shadow.Direction` | 57 | enum 57 |  | `mzClient` |
| `Fonts.Disabled.Shadow.Blur` | 56 | int 56 |  |  |
| `Fonts.Normal.ColorID` | 44 | text 44 |  |  |
| `Fonts.Disabled.ColorID` | 41 | text 41 |  |  |
| `AllowFading` | 37 | bool 37 |  |  |
| `Fonts.Hot.AllowColoration` | 21 | bool 21 |  |  |
| `Fonts.Pressed.AllowColoration` | 11 | bool 11 |  |  |
| `ClickOnDragOver` | 3 | bool 3 |  |  |
| `BlendingModeOpacity` | 3 | int 3 |  |  |
| `OnClick` | 2 | text 2 |  |  |
| `Fonts.Normal.Shadow.ColorAlpha` | 1 | int 1 |  |  |

### `TextDisplay` (1030×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Font` | 1030 | text 186 | @ShadowColor 68, <property> 843 |  |
| `PlaceInfo` | 1030 |  | @anchors 1030, @margins 1030, @Size 1030 |  |
| `Skin` | 1030 | ressource 980 | @AllowColoration 174, @HitTestMask 10, @HitTestMode 10, @CoverFrame 7, @link 50 |  |
| `Color` | 844 |  | <property> 695 |  |
| `Bindings` | 795 |  | <link> 1031 |  |
| `Template` | 729 | text 717, int 11, float 1 |  |  |
| `Color.Value` | 676 | farbe? 6, int 670 |  |  |
| `Font.Height` | 653 | int 653 |  |  |
| `Font.ID` | 604 | text 360, ressource 244 |  |  |
| `Font.Name` | 545 | text 545 |  |  |
| `Font.Color` | 536 | farbe? 536 |  |  |
| `Font.Quality` | 459 | enum 459 |  | `fqDefault`, `fqClearTypeNatural`, `fqClearType` |
| `Font.Style` | 457 | leer 256, enum 201 |  | `fsBold` |
| `Alignment` | 391 | enum 391 |  | `taCenter`, `taRightJustify` |
| `Font.Shadow` | 140 |  | <property> 140 |  |
| `Font.Shadow.Color` | 140 | farbe? 7, int 133 |  |  |
| `Font.Shadow.ColorAlpha` | 133 | int 133 |  |  |
| `Hint` | 103 | text 103 |  |  |
| `HitTestByText` | 48 | bool 48 |  |  |
| `Font.Shadow.Direction` | 45 | enum 45 |  | `mzTop`, `mzClient`, `mzBottom` |
| `BlendingModeOpacity` | 30 | int 30 |  |  |
| `AutoSize` | 29 | enum 27, text 2 |  | `csWidth`, `csWidth,csHeight` |
| `AlignmentVertical` | 23 | enum 23 |  | `taAlignTop`, `taAlignBottom` |
| `Color.ID` | 19 | text 19 |  |  |
| `PopupMenu` | 15 | enum 14, text 1 |  | `pmEQPresets`, `pmEqualizer` |
| `Font.ColorID` | 9 | text 9 |  |  |
| `Font.Shadow.Blur` | 5 | int 5 |  |  |
| `Font.Shadow.Size` | 2 | int 2 |  |  |
| `OnClick` | 1 | text 1 |  |  |

### `LayoutContainer` (1015×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Texture` | 1015 | ressource 964 | @link 51, @AllowColoration 258, @ColorMode 3, @ColorID 3, @CoverFrame 3, @HitTestMask 6, @HitTestMode 6 |  |
| `Color` | 860 |  | <property> 613 |  |
| `Alignment` | 674 | enum 674 |  | `laClient`, `laBottom`, `laLeft`, `laRight` |
| `Color.Value` | 582 | int 564, farbe? 18 |  |  |
| `SizeMinimal` | 542 | float 542 |  |  |
| `Bindings` | 326 |  | <link> 326 |  |
| `AlignmentLevel` | 318 | int 318 |  |  |
| `AllowResizeByHeight` | 121 | bool 121 |  |  |
| `AllowResizeByWidth` | 116 | bool 116 |  |  |
| `AlignmentMargins` | 112 | liste4 112 |  |  |
| `ClipChildren` | 82 | bool 82 |  |  |
| `Color.ID` | 29 | text 29 |  |  |
| `SizeMaximal` | 15 | float 15 |  |  |
| `AutoSize` | 9 | bool 9 |  |  |
| `AutoHide` | 9 | bool 9 |  |  |
| `AutoHideParentSizeThreshold` | 7 | int 7 |  |  |
| `DisplayName` | 4 | text 4 |  |  |
| `Color.AllowColoration` | 2 | bool 2 |  |  |
| `Tag` | 2 | int 2 |  |  |
| `PopupMenu` | 2 | enum 2 |  | `pmMainMenu`, `pmDisplay` |
| `LayoutDirection` | 2 | enum 2 |  | `ldHorizontal` |
| `ClipChildrens` | 1 | bool 1 |  |  |
| `KeepAspectRatioOnResize` | 1 | bool 1 |  |  |
| `InitialVisible` | 1 | bool 1 |  |  |

### `Animator` (822×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Skin` | 822 | ressource 717 | @link 105, @AllowColoration 19, @HitTestMask 6, @HitTestMode 6 |  |
| `PlaceInfo` | 822 |  | @anchors 822, @margins 822, @Size 822 |  |
| `AnimationInterval` | 474 | int 474 |  |  |
| `Bindings` | 303 |  | <link> 337 |  |
| `PopupMenu` | 248 | enum 246, text 2 |  | `pmDisplay` |
| `BlendingModeOpacity` | 19 | int 19 |  |  |
| `AnimationReversed` | 2 | bool 2 |  |  |
| `FlipHorizontally` | 1 | bool 1 |  |  |

### `Panel` (418×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Skin` | 418 | ressource 360 | @AllowColoration 346, @MaskFrame 13, @MaskMode 13, @link 58, @ColorMode 33, @ColorID 33, @HitTestMask 28, @HitTestMode 28 |  |
| `PlaceInfo` | 418 |  | @anchors 418, @margins 418, @Size 418 |  |
| `Color` | 418 |  | <property> 110 |  |
| `Bindings` | 251 |  | <link> 260 |  |
| `Color.ID` | 77 | text 71, ressource 6 |  |  |
| `BlendingModeOpacity` | 39 | int 39 |  |  |
| `Color.Value` | 27 | farbe? 8, int 19 |  |  |
| `BlendingMode` | 16 | enum 16 |  | `bmGrayscale`, `bmAddition` |
| `Color.Opacity` | 9 | int 9 |  |  |
| `Color.AllowColoration` | 6 | bool 6 |  |  |
| `PopupMenu` | 2 | text 1, enum 1 |  | `pmMLTableViews` |

### `SpectrumDisplay` (243×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 243 |  | <link> 572 |  |
| `PeakColor` | 243 | int 22 | <property> 221 |  |
| `PeakColumns` | 243 | text 162 | @AllowColoration 6, @link 81 |  |
| `PeakLimits` | 243 | text 168 | @AllowColoration 6, @link 75 |  |
| `PlaceInfo` | 243 |  | @anchors 243, @margins 243, @Size 243 |  |
| `Skin` | 243 | ressource 155 | @AllowColoration 6, @link 88 |  |
| `Source` | 243 | enum 243 |  | `ssCommon`, `ssLeft`, `ssRight` |
| `Color` | 241 | int 20 | <property> 219 |  |
| `ColumnsCount` | 208 | int 208 |  |  |
| `PopupMenu` | 162 | enum 162 |  | `pmDisplay` |
| `PeakColor.Value` | 121 | farbe? 121 |  |  |
| `Color.Value` | 118 | farbe? 117, int 1 |  |  |
| `FlipVertically` | 103 | bool 103 |  |  |
| `Color.ID` | 101 | text 101 |  |  |
| `PeakColor.ID` | 100 | text 100 |  |  |
| `DisablePeaks` | 48 | bool 48 |  |  |
| `ColumnsIndent` | 43 | int 43 |  |  |
| `PeakSegmentation` | 22 | int 22 |  |  |
| `Color.Opacity` | 1 | int 1 |  |  |
| `PeakColumnsSegmentation` | 1 | int 1 |  |  |

### `SliderVertical` (230×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 230 |  | <link> 232 |  |
| `PlaceInfo` | 230 |  | @anchors 230, @margins 230, @Size 230 |  |
| `Skin` | 230 | ressource 194 | @link 36 |  |
| `SkinThumb` | 230 | ressource 194 | @link 36 |  |
| `Color` | 133 |  | <property> 133 |  |
| `Color.Value` | 133 | int 133 |  |  |
| `ColorProgress` | 133 |  | <property> 133 |  |
| `ColorProgress.Value` | 133 | int 133 |  |  |
| `TextLabels` | 133 |  | <property> 133 |  |
| `TextLabels.Font` | 133 |  | <property> 91 |  |
| `TextLabels.FontProgress` | 133 |  | <property> 91 |  |
| `TextLabels.OverlayColor` | 133 |  | <property> 133 |  |
| `TextLabels.OverlayColor.Value` | 133 | int 133 |  |  |
| `Waveform` | 133 |  | <property> 133 |  |
| `Waveform.Color` | 133 |  | <property> 133 |  |
| `Waveform.Color.Value` | 133 | farbe? 133 |  |  |
| `Waveform.ColorProgress` | 133 |  | <property> 133 |  |
| `Waveform.ColorProgress.Value` | 133 | farbe? 133 |  |  |
| `TextLabels.Font.Color` | 91 | int 53, farbe? 38 |  |  |
| `TextLabels.Font.Height` | 91 | int 91 |  |  |
| `TextLabels.Font.Name` | 91 | text 91 |  |  |
| `TextLabels.Font.Quality` | 91 | enum 91 |  | `fqDefault` |
| `TextLabels.Font.Style` | 91 | leer 91 |  |  |
| `TextLabels.FontProgress.Color` | 91 | int 53, farbe? 38 |  |  |
| `TextLabels.FontProgress.Height` | 91 | int 91 |  |  |
| `TextLabels.FontProgress.Name` | 91 | text 91 |  |  |
| `TextLabels.FontProgress.Quality` | 91 | enum 91 |  | `fqDefault` |
| `TextLabels.FontProgress.Style` | 91 | leer 91 |  |  |
| `TextLabels.Font.ID` | 38 | text 38 |  |  |
| `TextLabels.FontProgress.ID` | 38 | text 38 |  |  |
| `ProgressFillingMode` | 19 | enum 19 |  | `pfmReplace` |
| `Segmentation` | 2 | int 2 |  |  |

### `Switch` (187×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 187 |  | <link> 471 |  |
| `PlaceInfo` | 187 |  | @anchors 187, @margins 187, @Size 187 |  |
| `Skin` | 187 | ressource 172 | @link 15, @AllowColoration 3 |  |
| `FramesPerState` | 104 | int 104 |  |  |
| `OnClick` | 3 | text 3 |  |  |
| `Tag` | 2 | int 2 |  |  |
| `AllowFading` | 1 | bool 1 |  |  |

### `SliderHorizontal` (183×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 183 |  | <link> 234 |  |
| `PlaceInfo` | 183 |  | @anchors 183, @margins 183, @Size 183 |  |
| `Skin` | 183 | ressource 146 | @link 37 |  |
| `SkinThumb` | 183 | ressource 147 | @link 36 |  |
| `Color` | 156 |  | <property> 156 |  |
| `Color.Value` | 156 | int 156 |  |  |
| `ColorProgress` | 156 |  | <property> 156 |  |
| `ColorProgress.Value` | 156 | int 156 |  |  |
| `TextLabels` | 156 |  | <property> 156 |  |
| `TextLabels.Font` | 156 |  | <property> 107 |  |
| `TextLabels.FontProgress` | 156 |  | <property> 107 |  |
| `TextLabels.OverlayColor` | 156 |  | <property> 156 |  |
| `TextLabels.OverlayColor.Value` | 156 | int 156 |  |  |
| `Waveform` | 156 |  | <property> 156 |  |
| `Waveform.Color` | 156 |  | <property> 156 |  |
| `Waveform.ColorProgress` | 156 |  | <property> 156 |  |
| `Waveform.Color.Value` | 130 | farbe? 130 |  |  |
| `Waveform.ColorProgress.Value` | 130 | farbe? 130 |  |  |
| `TextLabels.Font.Color` | 81 | int 53, farbe? 28 |  |  |
| `TextLabels.Font.Height` | 81 | int 81 |  |  |
| `TextLabels.Font.Name` | 81 | text 81 |  |  |
| `TextLabels.Font.Quality` | 81 | enum 81 |  | `fqDefault` |
| `TextLabels.Font.Style` | 81 | leer 81 |  |  |
| `TextLabels.FontProgress.Color` | 81 | int 53, farbe? 28 |  |  |
| `TextLabels.FontProgress.Height` | 81 | int 81 |  |  |
| `TextLabels.FontProgress.Name` | 81 | text 81 |  |  |
| `TextLabels.FontProgress.Quality` | 81 | enum 81 |  | `fqDefault` |
| `TextLabels.FontProgress.Style` | 81 | leer 81 |  |  |
| `TextLabels.Font.ID` | 70 | ressource 8, text 62 |  |  |
| `TextLabels.FontProgress.ID` | 70 | ressource 8, text 62 |  |  |
| `PopupMenu` | 57 | enum 57 |  | `pmJump` |
| `ProgressFillingMode` | 28 | enum 28 |  | `pfmReplace` |
| `Waveform.Color.ID` | 26 | text 26 |  |  |
| `Waveform.ColorProgress.ID` | 26 | text 26 |  |  |
| `TextLabels.Offsets` | 8 | liste4 8 |  |  |
| `Waveform.Offsets` | 8 | liste4 8 |  |  |
| `TextLabels.Template1` | 2 | text 2 |  |  |
| `TextLabels.Template2` | 2 | text 2 |  |  |

### `Gauge` (162×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 162 |  | <link> 178 |  |
| `Skin` | 162 | ressource 138 | @AllowColoration 32, @link 24 |  |
| `PlaceInfo` | 162 |  | @anchors 162, @margins 162, @Size 162 |  |
| `Color` | 162 |  | <property> 146 |  |
| `ColorProgress` | 162 |  | <property> 146 |  |
| `Color.Value` | 146 | farbe? 16, int 130 |  |  |
| `ColorProgress.Value` | 146 | farbe? 16, int 130 |  |  |
| `Kind` | 136 | enum 136 |  | `gkSequence`, `gkHorizontalI` |
| `PopupMenu` | 122 | enum 122 |  | `pmDisplay` |
| `ReactionSpeedLevelDown` | 69 | int 63, float 6 |  |  |
| `ReactionSpeedLevelUp` | 65 | int 65 |  |  |
| `BlendingModeOpacity` | 16 | int 16 |  |  |
| `FlipHorizontally` | 2 | bool 2 |  |  |
| `FlipVertically` | 1 | bool 1 |  |  |

### `LayoutTexture` (154×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Texture` | 154 | ressource 140 | @AllowColoration 25, @link 14 |  |
| `Alignment` | 130 | enum 130 |  | `laClient`, `laLeft`, `laRight`, `laBottom` |
| `Color` | 128 |  | <property> 105 |  |
| `Color.Value` | 105 | int 103, farbe? 2 |  |  |
| `SizeMinimal` | 39 | float 39 |  |  |
| `Bindings` | 37 |  | <link> 37 |  |
| `AlignmentMargins` | 23 | liste4 23 |  |  |
| `AlignmentLevel` | 19 | int 19 |  |  |
| `AllowResizeByWidth` | 3 | bool 3 |  |  |
| `AllowResizeByHeight` | 1 | bool 1 |  |  |
| `AutoSize` | 1 | bool 1 |  |  |
| `SizeMaximal` | 1 | float 1 |  |  |

### `DigitsDisplay` (137×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `PlaceInfo` | 137 |  | @anchors 137, @margins 137, @Size 137 |  |
| `Skin` | 137 | ressource 111 | @link 26, @AllowColoration 36, @HitTestMask 14, @HitTestMode 14 |  |
| `Bindings` | 119 |  | <link> 161 |  |
| `Digits` | 85 | int 85 |  |  |
| `BlendingMode` | 3 | enum 3 |  | `bmAddition`, `bmOverlay`, `bmMultiply` |
| `BlendingModeOpacity` | 2 | int 2 |  |  |
| `IndentBetweenDigits` | 2 | int 2 |  |  |
| `FlipHorizontally` | 1 | bool 1 |  |  |

### `TimeDisplay` (107×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 107 |  | <link> 187 |  |
| `PlaceInfo` | 107 |  | @anchors 107, @margins 107, @Size 107 |  |
| `Skin` | 107 | ressource 99 | @link 8, @AllowColoration 5 |  |
| `Digits` | 107 | int 107 |  |  |
| `IndentBetweenDigits` | 6 | int 6 |  |  |

### `LayoutItem` (106×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Alignment` | 99 | enum 99 |  | `laClient`, `laBottom`, `laRight`, `laLeft` |
| `SizeMinimal` | 23 | float 23 |  |  |
| `AlignmentMargins` | 8 | liste4 8 |  |  |
| `AutoSize` | 7 | bool 7 |  |  |
| `AllowResizeByHeight` | 7 | bool 7 |  |  |
| `AllowResizeByWidth` | 6 | bool 6 |  |  |
| `AlignmentLevel` | 2 | int 2 |  |  |
| `SizeMaximal` | 1 | float 1 |  |  |

### `LayoutTabbedGroup` (105×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Alignment` | 59 | enum 59 |  | `laClient`, `laLeft`, `laBottom` |
| `AlignmentLevel` | 26 | int 26 |  |  |
| `Animation` | 24 | enum 24 |  | `tgaPaperSlide`, `tgaFade`, `tgaSlideHorizontal`, `tgaSlideVertical`, `tgaSlideLeftToRight` |
| `AnimationTime` | 23 | int 23 |  |  |
| `SizeMinimal` | 22 | float 22 |  |  |
| `AlignmentMargins` | 18 | liste4 18 |  |  |
| `AnimationOptionsPaperSlide` | 12 |  | <property> 12 |  |
| `AnimationOptionsPaperSlide.Direction` | 12 | enum 12 |  | `samTopToBottom`, `samBottomToTop` |
| `AnimationOptionsPaperSlide.BackgroundOffsetInPercents` | 8 | int 8 |  |  |
| `AnimationOptionsPaperSlide.BackgroundOpacity` | 8 | int 8 |  |  |
| `AnimationTransitionMode` | 7 | enum 7 |  | `ateTanh`, `ateLinear` |
| `AnimationOptionsPaperSlide.ForegroundOpacity` | 6 | int 6 |  |  |
| `AllowResizeByWidth` | 4 | bool 4 |  |  |
| `AllowResizeByHeight` | 3 | bool 3 |  |  |
| `LayoutDirection` | 2 | enum 2 |  | `ldVertical`, `ldHorizontal` |
| `AutoHide` | 1 | bool 1 |  |  |
| `AutoHideParentSizeThreshold` | 1 | int 1 |  |  |

### `Slider` (96×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 96 |  | <link> 120 |  |
| `Skin` | 96 | ressource 39 | @link 57, @AllowColoration 60, @ColorMode 1, @ColorID 1, @HitTestMask 1, @HitTestMode 1 |  |
| `PlaceInfo` | 96 |  | @anchors 96, @margins 96, @Size 96 |  |
| `Color` | 96 |  |  |  |
| `ColorProgress` | 96 |  |  |  |
| `SkinThumb` | 96 | ressource 33 | @link 63, @AllowColoration 64 |  |
| `Orientation` | 72 | text 72 |  |  |
| `ProgressFillingMode` | 23 | enum 23 |  | `pfmReplace` |
| `AllowFading` | 6 | bool 6 |  |  |
| `PopupMenu` | 5 | enum 5 |  | `pmJump` |

### `ScriptableOperatorCounter` (80×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Module` | 80 | int 79, farbe? 1 |  |  |
| `Script` | 64 | text 62 | @Compiled 62 |  |
| `Bindings` | 20 |  | <link> 20 |  |
| `PositionDefault` | 13 | int 13 |  |  |

### `CoverArtDisplay` (69×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 69 |  | <link> 100 |  |
| `PlaceInfo` | 69 |  | @anchors 69, @margins 69, @Size 69 |  |
| `Skin` | 69 | ressource 50 | @link 19, @MaskFrame 39, @MaskMode 39, @AllowColoration 22, @HitTestMask 5, @HitTestMode 5, @CoverFrame 18 |  |
| `Animation` | 21 | enum 21 |  | `cdaFade` |
| `BlendingModeOpacity` | 17 | int 17 |  |  |
| `AnimationTime` | 10 | int 10 |  |  |
| `AnimationTransitionMode` | 8 | enum 8 |  | `ateTanh` |
| `BlurLevel` | 6 | int 6 |  |  |
| `BorderColor` | 4 | int 4 |  |  |
| `AnimationOptionsPaperSlide` | 2 |  | <property> 2 |  |
| `AnimationOptionsPaperSlide.Direction` | 2 | enum 2 |  | `samBottomToTop`, `samRightToLeft` |
| `AnimationOptionsPaperSlide.BackgroundOpacity` | 2 | int 2 |  |  |
| `AnimationOptionsPaperSlide.ForegroundOpacity` | 2 | int 2 |  |  |
| `PopupMenu` | 2 | enum 2 |  | `pmMainMenu`, `pmDisplay` |
| `AutoAdjustContentBounds` | 2 | bool 2 |  |  |
| `AnimationOptionsPaperSlide.BackgroundOffsetInPercents` | 1 | int 1 |  |  |
| `ContentOffsets` | 1 | liste4 1 |  |  |

### `SliderMasked` (58×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 58 |  | <link> 111 |  |
| `PlaceInfo` | 58 |  | @anchors 58, @margins 58, @Size 58 |  |
| `Skin` | 58 | ressource 23 | @link 35, @AllowColoration 4, @HitTestMask 8, @HitTestMode 8 |  |
| `Hint` | 3 | text 3 |  |  |
| `FlipHorizontally` | 1 | bool 1 |  |  |

### `LogicalOperatorCommutator` (51×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Expression` | 51 | text 51 |  |  |
| `Bindings` | 50 |  | <link> 154 |  |

### `LogicalOperatorCounter` (50×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Module` | 50 | int 50 |  |  |
| `Bindings` | 7 |  | <link> 7 |  |
| `PositionDefault` | 6 | int 6 |  |  |

### `RunningLine` (49×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Font` | 49 | text 9 | @ShadowColor 4, <property> 40 |  |
| `PlaceInfo` | 49 |  | @anchors 49, @margins 49, @Size 49 |  |
| `Skin` | 49 | ressource 47 | @CoverFrame 34, @link 2, @AllowColoration 4, @MaskFrame 1, @MaskMode 1, @HitTestMask 1, @HitTestMode 1 |  |
| `Font.Color` | 36 | farbe? 36 |  |  |
| `Font.Height` | 33 | int 33 |  |  |
| `Font.Name` | 33 | text 33 |  |  |
| `Font.Quality` | 32 | enum 32 |  | `fqDefault` |
| `Font.Style` | 32 | leer 16, enum 16 |  | `fsBold` |
| `Bindings` | 20 |  | <link> 24 |  |
| `Font.ID` | 14 | text 8, ressource 6 |  |  |
| `Font.Shadow` | 9 |  | <property> 9 |  |
| `Font.Shadow.Color` | 9 | int 9 |  |  |
| `Font.Shadow.ColorAlpha` | 9 | int 9 |  |  |
| `Font.Shadow.Direction` | 1 | enum 1 |  | `mzTop` |

### `SeekBar` (45×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 45 |  | <link> 142 |  |
| `Skin` | 45 | ressource 42 | @AllowColoration 44, @link 3 |  |
| `PlaceInfo` | 45 |  | @anchors 45, @margins 45, @Size 45 |  |
| `Color` | 45 |  |  |  |
| `ColorProgress` | 45 |  |  |  |
| `SkinThumb` | 45 | ressource 44 | @AllowColoration 44, @link 1 |  |
| `ColorSelection` | 45 |  |  |  |
| `ColorSelectionProgress` | 45 |  |  |  |
| `SkinSelection` | 45 | text 44 | @AllowColoration 44, @link 1 |  |
| `TextLabels` | 45 |  | <property> 45 |  |
| `TextLabels.Font` | 45 |  | <property> 45 |  |
| `TextLabels.FontProgress` | 45 |  | <property> 38 |  |
| `TextLabels.OverlayColor` | 45 |  | <property> 3 |  |
| `Waveform` | 45 |  | <property> 45 |  |
| `Waveform.Color` | 45 |  | <property> 37 |  |
| `Waveform.ColorProgress` | 45 |  | <property> 30 |  |
| `Waveform.ColorSelection` | 45 |  | <property> 36 |  |
| `Waveform.ColorSelectionProgress` | 45 |  | <property> 36 |  |
| `PopupMenu` | 44 | enum 44 |  | `pmJump` |
| `TextLabels.Offsets` | 40 | liste4 40 |  |  |
| `TextLabels.Font.Height` | 38 | int 38 |  |  |
| `TextLabels.FontProgress.Height` | 38 | int 38 |  |  |
| `Waveform.ColorProgress.Value` | 30 | int 16, farbe? 14 |  |  |
| `TextLabels.Font.Color` | 29 | farbe? 28, int 1 |  |  |
| `Waveform.Offsets` | 29 | liste4 29 |  |  |
| `Waveform.Color.Value` | 25 | int 16, farbe? 9 |  |  |
| `Waveform.ColorSelection.Value` | 22 | int 16, farbe? 6 |  |  |
| `Waveform.ColorSelectionProgress.ID` | 20 | text 20 |  |  |
| `Waveform.ColorSelectionProgress.Value` | 16 | int 16 |  |  |
| `Waveform.ColorSelection.ID` | 14 | text 14 |  |  |
| `BlendingModeOpacity` | 13 | int 13 |  |  |
| `Waveform.Color.ID` | 12 | text 12 |  |  |
| `TextLabels.Font.Name` | 6 | text 6 |  |  |
| `TextLabels.Font.Quality` | 6 | enum 6 |  | `fqDefault` |
| `TextLabels.Font.Style` | 6 | leer 6 |  |  |
| `TextLabels.FontProgress.Color` | 6 | farbe? 5, int 1 |  |  |
| `TextLabels.FontProgress.Name` | 6 | text 6 |  |  |
| `TextLabels.FontProgress.Quality` | 6 | enum 6 |  | `fqDefault` |
| `TextLabels.FontProgress.Style` | 6 | leer 6 |  |  |
| `TextLabels.Template1` | 4 | text 4 |  |  |
| `TextLabels.Template2` | 4 | text 4 |  |  |
| `TextLabels.OverlayColor.Value` | 3 | farbe? 3 |  |  |
| `Segmentation` | 3 | int 3 |  |  |

### `TextDisplayEx` (44×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 44 |  | <link> 76 |  |
| `Font` | 44 |  | <property> 44 |  |
| `Skin` | 44 | ressource 44 | @AllowColoration 35, @HitTestMask 2, @HitTestMode 2 |  |
| `PlaceInfo` | 44 |  | @anchors 44, @margins 44, @Size 44 |  |
| `Color` | 44 |  | <property> 9 |  |
| `FontColorForHyperlinks` | 44 |  | <property> 31 |  |
| `Font.ID` | 40 | text 36, ressource 4 |  |  |
| `HitTestByText` | 33 | bool 33 |  |  |
| `Template` | 33 | text 16, menge 17 |  |  |
| `Font.Height` | 30 | int 30 |  |  |
| `Font.Name` | 26 | text 26 |  |  |
| `Layout` | 23 | text 23 |  |  |
| `AutoSize` | 22 | enum 12, text 10 |  | `csHeight`, `csWidth,csHeight` |
| `AlignmentVertical` | 21 | enum 21 |  | `taVerticalCenter` |
| `FontColorForHyperlinks.ID` | 21 | text 21 |  |  |
| `PopupMenu` | 16 | text 16 |  |  |
| `Font.ColorID` | 13 | text 13 |  |  |
| `Font.Shadow` | 13 |  | <property> 13 |  |
| `Font.Shadow.Blur` | 13 | int 13 |  |  |
| `Font.Shadow.Color` | 13 | farbe? 13 |  |  |
| `Font.Shadow.Direction` | 13 | enum 13 |  | `mzClient` |
| `Font.Style` | 11 | enum 6, leer 5 |  | `fsBold` |
| `BlendingModeOpacity` | 10 | int 10 |  |  |
| `FontColorForHyperlinks.Value` | 10 | int 8, farbe? 2 |  |  |
| `Color.Value` | 9 | int 9 |  |  |
| `Font.Quality` | 7 | enum 7 |  | `fqDefault` |
| `Alignment` | 6 | enum 6 |  | `taCenter` |
| `Font.Color` | 5 | farbe? 5 |  |  |

### `Rating` (37×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `PlaceInfo` | 37 |  | @anchors 37, @margins 37, @Size 37 |  |
| `Skin` | 37 | ressource 29 | @link 8, @AllowColoration 2 |  |
| `Bindings` | 36 |  | <link> 67 |  |

### `SearchEdit` (33×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 33 |  | <link> 45 |  |
| `Font` | 33 |  | <property> 33 |  |
| `Skin` | 33 | ressource 28 | @AllowColoration 9, @link 5 |  |
| `PlaceInfo` | 33 |  | @anchors 33, @margins 33, @Size 33 |  |
| `Color` | 33 |  | <property> 26 |  |
| `HintTextColor` | 33 |  | <property> 30 |  |
| `SelectionColor` | 33 |  | <property> 33 |  |
| `SelectionTextColor` | 33 |  | <property> 28 |  |
| `Font.Height` | 27 | int 27 |  |  |
| `Color.Value` | 26 | int 13, farbe? 13 |  |  |
| `Font.Color` | 25 | farbe? 25 |  |  |
| `Font.Name` | 23 | text 23 |  |  |
| `HintTextColor.Value` | 23 | farbe? 14, int 9 |  |  |
| `SelectionColor.Value` | 23 | farbe? 22, int 1 |  |  |
| `SelectionTextColor.Value` | 20 | farbe? 20 |  |  |
| `Font.Quality` | 19 | enum 19 |  | `fqDefault` |
| `Font.Style` | 19 | leer 19 |  |  |
| `Font.ID` | 13 | text 9, ressource 4 |  |  |
| `SelectionColor.ID` | 10 | text 10 |  |  |
| `SelectionTextColor.ID` | 8 | text 8 |  |  |
| `PopupMenu` | 7 | enum 7 |  | `pmManagePlaylist` |
| `HintTextColor.ID` | 7 | text 7 |  |  |
| `TextAlign` | 6 | enum 6 |  | `taCenter` |
| `BlendingModeOpacity` | 2 | int 2 |  |  |
| `Font.Shadow` | 1 |  | <property> 1 |  |
| `Font.Shadow.Color` | 1 | int 1 |  |  |
| `Font.Shadow.ColorAlpha` | 1 | int 1 |  |  |
| `Font.Shadow.Direction` | 1 | enum 1 |  | `mzTop` |

### `StringOperatorConcatenator` (26×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 26 |  | <link> 65 |  |
| `Expression` | 26 | text 26 |  |  |

### `VisualDisplay` (25×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 25 |  | <link> 29 |  |
| `PlaceInfo` | 25 |  | @anchors 25, @margins 25, @Size 25 |  |
| `PopupMenu` | 25 | enum 25 |  | `pmDisplay` |
| `Skin` | 25 | ressource 21 | @link 4, @AllowColoration 3, @MaskFrame 2, @MaskMode 2, @ColorMode 1, @ColorID 1, @CoverFrame 7, @HitTestMask 1, @HitTestMode 1 |  |

### `TabControl` (25×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 25 |  | <link> 31 |  |
| `Skin` | 25 | ressource 23 | @link 2, @AllowColoration 5 |  |
| `PlaceInfo` | 25 |  | @anchors 25, @margins 25, @Size 25 |  |
| `DragDropIndicator` | 25 |  | <property> 24 |  |
| `DragDropIndicatorBorder` | 25 |  | <property> 24 |  |
| `TabsOptions` | 25 |  | <property> 25 |  |
| `TabsOptions.Font` | 25 |  | <property> 25 |  |
| `TabsOptions.FontHot` | 25 |  | <property> 23 |  |
| `TabsOptions.FontActive` | 25 |  | <property> 25 |  |
| `TabsOptions.FontActiveHot` | 25 |  | <property> 23 |  |
| `TabsOptions.FontPlaying` | 25 |  | <property> 25 |  |
| `TabsOptions.FontPlayingActive` | 25 |  | <property> 25 |  |
| `TabsOptions.FontPlayingActiveHot` | 25 |  | <property> 23 |  |
| `TabsOptions.FontPlayingHot` | 25 |  | <property> 23 |  |
| `TabsOptions.Skin` | 25 | ressource 21 | @link 4, @AllowColoration 5 |  |
| `TabsOptions.TextOffsets` | 25 | liste4 25 |  |  |
| `TabsOptions.TextOffsetsActive` | 25 | liste4 25 |  |  |
| `TabsOptions.Font.Height` | 23 | int 23 |  |  |
| `TabsOptions.Font.Name` | 23 | text 23 |  |  |
| `TabsOptions.FontActive.Height` | 23 | int 23 |  |  |
| `TabsOptions.FontActive.Name` | 23 | text 23 |  |  |
| `TabsOptions.FontActive.Style` | 23 | leer 6, enum 17 |  | `fsBold`, `fsUnderline` |
| `TabsOptions.FontPlaying.Height` | 23 | int 23 |  |  |
| `TabsOptions.FontPlaying.Name` | 23 | text 23 |  |  |
| `TabsOptions.FontPlayingActive.Height` | 23 | int 23 |  |  |
| `TabsOptions.FontPlayingActive.Name` | 23 | text 23 |  |  |
| `TabsOptions.FontPlayingActive.Style` | 23 | leer 6, text 4, enum 13 |  | `fsBold`, `fsBold,fsUnderline`, `fsUnderline` |
| `DragDropIndicatorBorder.Value` | 22 | int 3, farbe? 19 |  |  |
| `TabsOptions.Font.Style` | 22 | leer 14, enum 8 |  | `fsBold` |
| `TabsOptions.FontPlaying.Style` | 22 | leer 6, enum 16 |  | `fsBold`, `fsUnderline` |
| `TabsOptions.FontPlaying.Quality` | 21 | enum 21 |  | `fqDefault` |
| `TabsOptions.FontPlayingActive.Quality` | 21 | enum 21 |  | `fqDefault` |
| `TabsOptions.FontHot.Height` | 20 | int 20 |  |  |
| `TabsOptions.FontHot.Name` | 20 | text 20 |  |  |
| `TabsOptions.FontHot.Style` | 20 | leer 13, enum 7 |  | `fsBold` |
| `TabsOptions.FontActiveHot.Height` | 20 | int 20 |  |  |
| `TabsOptions.FontActiveHot.Name` | 20 | text 20 |  |  |
| `TabsOptions.FontActiveHot.Quality` | 20 | enum 20 |  | `fqDefault` |
| `TabsOptions.FontActiveHot.Style` | 20 | leer 8, enum 12 |  | `fsBold` |
| `TabsOptions.FontPlayingActiveHot.Height` | 20 | int 20 |  |  |
| `TabsOptions.FontPlayingActiveHot.Name` | 20 | text 20 |  |  |
| `TabsOptions.FontPlayingActiveHot.Style` | 20 | leer 9, text 4, enum 7 |  | `fsBold`, `fsBold,fsUnderline` |
| `TabsOptions.FontPlayingHot.Height` | 20 | int 20 |  |  |
| `TabsOptions.FontPlayingHot.Name` | 20 | text 20 |  |  |
| `TabsOptions.FontPlayingHot.Style` | 20 | leer 9, enum 11 |  | `fsBold`, `fsUnderline` |
| `TabsOptions.Font.Color` | 20 | farbe? 20 |  |  |
| `TabsOptions.Font.Quality` | 20 | enum 20 |  | `fqDefault` |
| `TabsOptions.FontActive.Color` | 20 | farbe? 20 |  |  |
| `TabsOptions.FontActive.Quality` | 20 | enum 20 |  | `fqDefault` |
| `TabsOptions.FontPlaying.Color` | 20 | farbe? 20 |  |  |
| `TabsOptions.FontPlayingActive.Color` | 20 | farbe? 20 |  |  |
| `DragDropIndicator.Value` | 19 | farbe? 19 |  |  |
| `TabsOptions.FontHot.Quality` | 18 | enum 18 |  | `fqDefault` |
| `TabsOptions.FontPlayingActiveHot.Quality` | 18 | enum 18 |  | `fqDefault` |
| `TabsOptions.FontPlayingHot.Quality` | 18 | enum 18 |  | `fqDefault` |
| `TabsOptions.FontHot.Color` | 18 | farbe? 12, int 6 |  |  |
| `TabsOptions.FontActiveHot.Color` | 18 | farbe? 12, int 6 |  |  |
| `TabsOptions.FontPlayingActiveHot.Color` | 18 | farbe? 12, int 6 |  |  |
| `TabsOptions.FontPlayingHot.Color` | 18 | farbe? 12, int 6 |  |  |
| `PopupMenu` | 15 | enum 15 |  | `pmPlaylistTabs` |
| `TabsOptions.Font.ID` | 14 | text 3, ressource 11 |  |  |
| `TabsOptions.FontActive.ID` | 14 | text 9, ressource 5 |  |  |
| `TabsOffset` | 13 | liste4 13 |  |  |
| `TabsOptions.FontPlaying.ID` | 13 | text 13 |  |  |
| `TabsOptions.FontPlayingActive.ID` | 13 | text 13 |  |  |
| `TabsOptions.FontPlayingActiveHot.ID` | 13 | text 13 |  |  |
| `TabsOptions.FontPlayingHot.ID` | 13 | text 13 |  |  |
| `TabsOptions.AutoSize` | 13 | bool 13 |  |  |
| `TabsOptions.AutoSizeMaxWidth` | 12 | int 12 |  |  |
| `TabsOptions.FontHot.ID` | 11 | text 11 |  |  |
| `TabsOptions.FontActiveHot.ID` | 11 | text 11 |  |  |
| `DragDropIndicator.ID` | 5 | text 5 |  |  |
| `VerticalLayout` | 5 | bool 5 |  |  |
| `TabsOptions.FontHot.ColorID` | 3 | text 3 |  |  |
| `TabsOptions.FontActiveHot.ColorID` | 3 | text 3 |  |  |
| `TabsOptions.FontPlaying.ColorID` | 3 | text 3 |  |  |
| `TabsOptions.FontPlayingActive.ColorID` | 3 | text 3 |  |  |
| `TabsOptions.FontPlayingActiveHot.ColorID` | 3 | text 3 |  |  |
| `TabsOptions.FontPlayingHot.ColorID` | 3 | text 3 |  |  |
| `TabsOptions.IndentBetweenTabs` | 3 | int 3 |  |  |
| `TabsOptions.TextAlignment` | 3 | enum 3 |  | `taLeftJustify` |
| `TabsOptions.ShowPartiallyVisibleTabs` | 2 | bool 2 |  |  |
| `TabsOptions.ZOrderSorting` | 2 | enum 2 |  | `tctzFromRightToLeft` |
| `DragDropIndicatorBorder.ID` | 2 | text 2 |  |  |

### `LogicalOperatorTimer` (24×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 23 |  | <link> 42 |  |
| `Interval` | 14 | int 14 |  |  |

### `LayoutScrollView` (22×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Alignment` | 22 | enum 22 |  | `laClient`, `laLeft` |
| `Color` | 22 |  | <property> 12 |  |
| `Texture` | 22 | ressource 22 | @AllowColoration 11 |  |
| `Color.Value` | 12 | int 11, farbe? 1 |  |  |
| `AlignmentMargins` | 9 | liste4 9 |  |  |
| `DisplayName` | 5 | text 5 |  |  |
| `Bindings` | 5 |  | <link> 5 |  |
| `PopupMenu` | 4 | text 4 |  |  |
| `AlignmentLevel` | 3 | int 3 |  |  |
| `SizeMinimal` | 2 | float 2 |  |  |
| `KeepAspectRatioOnResize` | 1 | bool 1 |  |  |

### `LogicalOperatorDelayer` (21×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 21 |  | <link> 21 |  |
| `Interval` | 12 | int 12 |  |  |

### `ScrollBarVertical` (21×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 21 |  | <link> 26 |  |
| `PlaceInfo` | 21 |  | @anchors 21, @margins 21, @Size 21 |  |
| `Skin` | 21 | ressource 18 | @link 3 |  |
| `SkinButtonDown` | 21 | text 17 | @link 4 |  |
| `SkinButtonUp` | 21 | text 17 | @link 4 |  |
| `SkinThumb` | 21 | ressource 17 | @link 4 |  |
| `SkinThumbOffsets` | 2 | liste4 2 |  |  |

### `EqualizerDisplay` (20×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 20 |  | <link> 25 |  |
| `Skin` | 20 | ressource 20 | @AllowColoration 3, @HitTestMask 1, @HitTestMode 1 |  |
| `PlaceInfo` | 20 |  | @anchors 20, @margins 20, @Size 20 |  |
| `ColorCurve` | 20 | int 2 | <property> 18 |  |
| `ColorPreamp` | 20 | int 2 | <property> 18 |  |
| `ColorCurveArea1` | 18 |  | <property> 6 |  |
| `ColorCurveArea2` | 18 |  | <property> 11 |  |
| `ColorPreamp.Value` | 17 | int 4, farbe? 13 |  |  |
| `ColorCurve.Value` | 16 | farbe? 12, int 4 |  |  |
| `ColorCurveArea2.Value` | 11 | int 5, farbe? 6 |  |  |
| `ColorCurveArea1.Value` | 6 | int 6 |  |  |
| `ColorCurve.ID` | 2 | text 2 |  |  |
| `BlendingModeOpacity` | 1 | int 1 |  |  |
| `ColorCurve.Opacity` | 1 | int 1 |  |  |
| `ColorPreamp.Opacity` | 1 | int 1 |  |  |
| `ColorPreamp.ID` | 1 | text 1 |  |  |
| `ColorPreamp.AllowColoration` | 1 | bool 1 |  |  |

### `ScrollBar` (19×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 19 |  | <link> 27 |  |
| `PlaceInfo` | 19 |  | @anchors 19, @margins 19, @Size 19 |  |
| `Skin` | 19 | ressource 8 | @link 11, @AllowColoration 11, @ColorMode 3, @ColorID 3 |  |
| `SkinButtonDown` | 19 | text 19 | @AllowColoration 16 |  |
| `SkinButtonUp` | 19 | text 19 | @AllowColoration 16 |  |
| `SkinThumb` | 19 | ressource 8 | @link 11, @AllowColoration 11 |  |
| `Orientation` | 16 | text 16 |  |  |
| `SkinThumbOffsets` | 1 | liste4 1 |  |  |

### `WaveformDisplay` (18×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 18 |  | <link> 50 |  |
| `Skin` | 18 | ressource 18 | @AllowColoration 18, @CoverFrame 2 |  |
| `PlaceInfo` | 18 |  | @anchors 18, @margins 18, @Size 18 |  |
| `ColorBackground` | 18 |  | <property> 18 |  |
| `ColorBackground.Value` | 18 | int 18 |  |  |
| `ColorContent` | 18 |  | <property> 11 |  |
| `PopupMenu` | 16 | enum 16 |  | `pmJump` |
| `ColorContent.Value` | 11 | farbe? 11 |  |  |
| `Source` | 2 | enum 2 |  | `ssLeft`, `ssRight` |

### `LayoutSplitView` (15×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Alignment` | 15 | enum 15 |  | `laClient`, `laBottom` |
| `Color` | 15 |  | <property> 7 |  |
| `Texture` | 15 | ressource 15 | @AllowColoration 8 |  |
| `TextureSplitter` | 15 | text 12 | @link 3, @AllowColoration 5 |  |
| `AlignmentMargins` | 7 | liste4 7 |  |  |
| `Color.Value` | 7 | int 7 |  |  |
| `ClipChildren` | 3 | bool 3 |  |  |
| `SizeMinimal` | 2 | float 2 |  |  |
| `AlignmentLevel` | 1 | int 1 |  |  |
| `Bindings` | 1 |  | <link> 1 |  |

### `ScriptableEventHandler` (12×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Script` | 12 | text 12 | @Compiled 12 |  |
| `Bindings` | 1 |  | <link> 1 |  |

### `ScrollBarHorizontal` (7×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 7 |  | <link> 7 |  |
| `PlaceInfo` | 7 |  | @anchors 7, @margins 7, @Size 7 |  |
| `Skin` | 7 | ressource 7 |  |  |
| `SkinButtonDown` | 7 | text 7 |  |  |
| `SkinButtonUp` | 7 | text 7 |  |  |
| `SkinThumb` | 7 | ressource 7 |  |  |

### `LayoutDockSite` (6×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Alignment` | 6 | enum 6 |  | `laClient` |
| `SizeMinimal` | 6 | float 6 |  |  |
| `ControlName` | 4 | text 4 |  |  |
| `ContentExtends` | 2 | liste4 2 |  |  |
| `AllowedForms` | 2 |  | @default 2 |  |
| `AlignmentLevel` | 1 | int 1 |  |  |

### `PlaylistTabs` (5×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `DragDropIndicator` | 5 | int 5 |  |  |
| `DragDropIndicatorBorder` | 5 | int 5 |  |  |
| `PlaceInfo` | 5 |  | @anchors 5, @margins 5, @Size 5 |  |
| `PopupMenu` | 5 | enum 5 |  | `pmPlaylistTabs` |
| `Skin` | 5 | ressource 5 |  |  |
| `TabsOptions` | 5 |  | <property> 5 |  |
| `TabsOptions.Font` | 5 | text 5 | @ShadowColor 1 |  |
| `TabsOptions.FontActive` | 5 | text 5 | @ShadowColor 1 |  |
| `TabsOptions.FontPlaying` | 5 | text 5 | @ShadowColor 1 |  |
| `TabsOptions.FontPlayingActive` | 5 | text 5 | @ShadowColor 1 |  |
| `TabsOptions.IndentBetweenTabs` | 5 | int 5 |  |  |
| `TabsOptions.Skin` | 5 | ressource 5 |  |  |
| `TabsOptions.TextAlignment` | 5 | enum 5 |  | `taCenter`, `taLeftJustify` |
| `TabsOptions.TextOffsets` | 5 | liste4 5 |  |  |
| `TabsOptions.TextOffsetsActive` | 5 | liste4 5 |  |  |
| `TabsOptions.ZOrderSorting` | 5 | enum 5 |  | `tctzFromLeftAndRightToMain` |
| `TabsOffset` | 2 | liste4 2 |  |  |
| `VerticalLayout` | 2 | bool 2 |  |  |

### `SpectrogramDisplay` (5×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 5 |  | <link> 5 |  |
| `Skin` | 5 | ressource 5 | @AllowColoration 5, @CoverFrame 5 |  |
| `PlaceInfo` | 5 |  | @anchors 5, @margins 5, @Size 5 |  |
| `ColorBackground` | 5 |  | <property> 5 |  |
| `ColorBackground.Value` | 5 | int 5 |  |  |
| `ColorContent` | 5 |  | <property> 2 |  |
| `Source` | 5 | enum 5 |  | `ssLeft`, `ssRight` |
| `ColorContent.Value` | 2 | farbe? 2 |  |  |

### `StringOperatorConcatenatorNotificator` (4×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 4 |  | <link> 5 |  |
| `Expression` | 4 | text 4 |  |  |

### `PageSelector` (2×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 2 |  | <link> 2 |  |
| `Skin` | 2 | ressource 2 | @AllowColoration 2 |  |
| `PlaceInfo` | 2 |  | @anchors 2, @margins 2, @Size 2 |  |

### `StateDisplay` (1×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 1 |  | <link> 1 |  |
| `Skin` | 1 | ressource 1 | @AllowColoration 1, @HitTestMask 1, @HitTestMode 1 |  |
| `PlaceInfo` | 1 |  | @anchors 1, @margins 1, @Size 1 |  |

### `ScriptableVisualizationHandler` (1×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `Bindings` | 1 |  | <link> 1 |  |
| `Script` | 1 | text 1 | @Compiled 1 |  |

### `<form>` (0×)

| Eigenschaft | Anzahl | Wertarten | Zusatz | Aufzählungswerte |
|---|---|---|---|---|
| `SizingHitTestAreaWidth` | 131 | int 131 |  |  |
| `MagnetRectOffsets` | 79 | liste4 79 |  |  |
| `RegisterInMenu` | 66 | bool 66 |  |  |
| `DisplayName` | 65 | text 65 |  |  |
| `InitialVisible` | 51 | bool 51 |  |  |
| `CaptionAreaHeight` | 42 | int 42 |  |  |
| `Placement` | 16 | int 16 | @margins 16, @PreventExceedScreenEdges 12 |  |
| `OnLoaded` | 10 | text 10 | @Compiled 10 |  |
| `Scaled` | 6 | bool 6 |  |  |
| `Bindings` | 5 |  | <link> 5 |  |
| `BorderWidth` | 1 | int 1 |  |  |
| `SizingHitTestAreaTakeMagnetOffsetsIntoAccount` | 1 | bool 1 |  |  |

## B. Eingebaute Binding-Quellen (Provider `prv…`, Aktionen `ac…`, sonstige) und ihre Pins

Quellen, die weder ein Objekt noch ein Skin-eigener Provider des jeweiligen Skins sind. Semantik: → `skin-data-providers.md` [UNBESTÄTIGT].

| Quelle | Skins | Pins (Anzahl) |
|---|---|---|
| `prvVisual` | 12 | `DisplayValue` 296, `ContextMenu` 251, `LevelL` 98, `LevelR` 56 |
| `prvPlayingFileInfo` | 14 | `FileInfo` 318, `CoverArt` 116, `BitRate` 34, `SampleRate` 34, `Waveform` 30, `LiveLyrics` 22, `Mark` 20, `MarkAvailable` 12, `WaveformEnabled` 4, `Source` 3 |
| `prvPlayerState` | 14 | `State` 130, `Action` 127, `TrackPosition` 89, `TrackSelection` 39, `TrackDuration` 31, `TrackPositionRemaining` 31, `TrackBuffering` 16, `Progress` 6 |
| `acPlayerStop` | 14 | `Flashing` 142, `Action` 140, `State` 131 |
| `prvEqualizer` | 13 | `Curve` 20, `Band8` 18, `Preset` 18, `Band1` 17, `Band2` 17, `Band3` 17, `Band4` 17, `Band5` 17, `Band6` 17, `Band7` 17, `Band9` 17, `Band10` 17, `Band11` 17, `Band12` 17, `Band13` 17, `Band14` 17, `Band15` 17, `Band16` 17, `Band17` 17, `Band18` 17, `Preamp` 16, `Band0` 6, `Band19` 6 |
| `acPlayerPrevTrack` | 14 | `Action` 149, `State` 130 |
| `acPlayerNextTrack` | 14 | `Action` 148, `State` 130 |
| `acPlayerVolumeMute` | 14 | `Action` 130, `State` 121 |
| `acPlayerRepeat` | 14 | `State` 125, `Action` 124 |
| `acPlayerShuffle` | 14 | `State` 124, `Action` 123 |
| `prvQFI` | 13 | `FileInfo` 115, `ActionClose` 18, `Mark` 17, `FileName` 17, `MarkAvailable` 15, `CoverArt` 14, `ActionEditInfo` 13, `ActionCopyInfo` 13, `ActionCopyFile` 13, `Duration` 1 |
| `acMainExit` | 14 | `Action` 66, `State` 58 |
| `acPlayerRadioCapture` | 12 | `Action` 69, `Flashing` 25, `State` 25, `RecordingFileName` 3, `RecordingDuration` 1, `RecordingFileSize` 1 |
| `acOptions` | 12 | `Action` 64, `State` 60 |
| `acPlayerPlayPause` | 11 | `State` 66, `Action` 57 |
| `prvVolume` | 14 | `Action` 111, `Progress` 2 |
| `prvMusicLibraryManager` | 10 | `GroupingPresets` 35, `DataSources` 25, `BackgroundTaskCount` 21, `BackgroundTaskCancelAction` 20, `BackgroundTask` 10 |
| `Playlist` | 14 | `Count` 27, `Size` 17, `Duration` 17, `Scrolling` 13, `QuickSearch` 13, `Viewport` 4, `ContentInfo` 1 |
| `MLTable` | 10 | `GroupMode` 49, `QuickSearch` 11, `Size` 10, `Duration` 10, `Count` 10 |
| `acMainStayOnTop` | 11 | `Action` 36, `State` 36 |
| `prvSleepTime` | 9 | `Time` 52, `Flashing` 20 |
| `acOptionShutdown` | 11 | `State` 36, `Action` 28 |
| `acPlayableFileShowQTE` | 8 | `Action` 39, `State` 9 |
| `acPlayerRepeatPartAB` | 3 | `Action` 33, `State` 13 |
| `acVisualPrev` | 8 | `Action` 23, `State` 21 |
| `acVisualNext` | 8 | `Action` 23, `State` 21 |
| `acEqualizerSwitch` | 13 | `State` 21, `Action` 17 |
| `acPlayerStopAtEnd` | 1 | `Action` 38 |
| `acPlayerSeekBackward` | 9 | `Action` 29, `State` 8 |
| `acPlayerSeekForward` | 9 | `Action` 29, `State` 8 |
| `acPlaylistFocusedItemShowQTE` | 4 | `Action` 19, `State` 17 |
| `acMainOpenFiles` | 9 | `Action` 19, `State` 16 |
| `acSearchAdvanced` | 12 | `Action` 17, `State` 15 |
| `acUtilsTagEditor` | 5 | `Action` 17, `State` 15 |
| `acPlayerPlay` | 6 | `Action` 20, `State` 8 |
| `acPlayerPause` | 5 | `Action` 19, `State` 8 |
| `acPlayableFileCopyFileToClipboard` | 7 | `Action` 14, `State` 12 |
| `prvBookmarks` | 14 | `ContextMenu` 25 |
| `acSearchQuick` | 11 | `Action` 12, `State` 12 |
| `acMainDSPManager` | 9 | `Action` 13, `State` 11 |
| `prvPlaylistManager` | 10 | `Action` 15, `ActivePlaylistName` 8 |
| `acPlaylistNext` | 8 | `Action` 11, `State` 11 |
| `DSPPluginInfo` | 10 | `Info` 12, `Action` 9 |
| `acHelp` | 5 | `Action` 10, `State` 10 |
| `acPlaylistPrev` | 8 | `Action` 9, `State` 9 |
| `acMLAddFiles` | 10 | `Action` 18 |
| `prvSystemTime` | 3 | `Time` 12, `Flashing` 3 |
| `acPlayerPauseOnNextTrack` | 1 | `Flashing` 10, `Action` 5 |
| `acPlaylistManager` | 6 | `Action` 9, `State` 6 |
| `prvScheduler` | 1 | `State` 7, `DisplayValue` 6, `Flashing` 1 |
| `prvSpeed` | 10 | `Action` 10, `Progress` 4 |
| `prvBalance` | 10 | `Action` 11, `Progress` 1 |
| `prvEcho` | 9 | `Action` 11 |
| `acPlayableFileCopyInfoToClipboard` | 3 | `Action` 6, `State` 4 |
| `prvReverb` | 9 | `Action` 9 |
| `prvFlanger` | 9 | `Action` 9 |
| `prvTempo` | 9 | `Action` 9 |
| `prvPitch` | 9 | `Action` 9 |
| `MLGroupingTree` | 9 | `QuickSearch` 9 |
| `acOptionSkins` | 3 | `State` 5, `Action` 4 |
| `acVisualFullScreen` | 4 | `Action` 4, `State` 4 |
| `acPlayableFileShowFileInfoAtCursor` | 1 | `Action` 8 |
| `acUtilsAudioConverter` | 2 | `Action` 4, `State` 4 |
| `acMainAddURL` | 2 | `Action` 4, `State` 4 |
| `prvEnhancer` | 7 | `Action` 7 |
| `prvChorus` | 6 | `Action` 6 |
| `prvTrueBass` | 6 | `Action` 6 |
| `prvScrobbler` | 1 | `TrackWiki` 4, `TrackWikiTags` 1 |
| `acMainMinimize` | 2 | `Action` 3, `State` 2 |
| `acPlaylistDeleteAll` | 1 | `Action` 2, `State` 2 |
| `acPlaylistFindNewFiles` | 1 | `Action` 2, `State` 2 |
| `acPlaylistNew` | 2 | `Action` 2, `State` 1 |
| `acPlaylistShowPlayable` | 2 | `Action` 3 |
| `acPlaylistOpenFolderWithSelectedFile` | 2 | `Action` 3 |
| `acMainDSPManagerEQ` | 2 | `Action` 2, `State` 1 |
| `acPlaylistClose` | 1 | `Action` 1, `State` 1 |
| `acPlayableFileFolder` | 1 | `Action` 2 |
| `acMainDSPManagerCrossMixing` | 1 | `Action` 1, `State` 1 |
| `acMainOpenPlaylist` | 1 | `Action` 1 |
| `acMainAddFolder` | 1 | `Action` 1 |
| `acSendToTagEditor` | 1 | `Action` 1 |
| `acPlayerJumpToTime` | 1 | `Action` 1 |
