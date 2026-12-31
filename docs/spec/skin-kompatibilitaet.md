# Spec: Kompatibilität mit ACS3-, ACS4- und ACS5-Skins (Prüfrunde 1)

**Zweck:** Befunde aus dem Vergleich JamPlayer ↔ Referenz mit den Standard-Skins der Skin-Editoren
V3, V4 und V5 sowie Regeln, damit Eigenheiten der Formate sich nicht vermischen.

**Stand:** 2026-12-31 · Spec-Team · Version 0.8 (v0.8: §6 Startvergleich Testbestand; v0.7: K12 Equalizer-Fenster ACS3; v0.6: §4 Aufrufe an nil, M5-Layoutschalter; v0.5: §3 Layout-Umschaltung per Skript; v0.4: K9–K11; v0.3: Anhang A; v0.2: K2 Ursache, K7, K8)

## Quellen
- Standard-Skins der Editoren V3 (`NewSkin`, `NewSkinAllInOne`, ACS3), V4 (`BlissLite`,
  `Bliss4k`, ACS4) und V5 (`Bliss4k`, `Charm`, ACS5); ausschließlich als Daten und in der
  Referenzumgebung betrachtet (nur Spec-Team; keine Datei ins Projekt).
- Referenzfotos `spec-ref/shots/compat/r-*.png`, JamPlayer `j-*.png`, Gegenüberstellung `cmp-*.png`.

## 1. Formatgrenzen (Anweisung Projektinhaber: „nicht vermischen“)
- Die Referenz wandelt ACS3/ACS4 beim Anwenden in ACS5 um (im Skin-Ordner liegen danach
  `<Name>.acs5` und `<Name>.acs3.bak` bzw. `.acs4.bak`, beobachtet). JamPlayer bildet das mit
  `skin-migration.md` im Speicher nach; danach gilt **ein** Objektmodell.
- Daraus folgt:
  1. **Formatabhängige Regeln nur an einer Stelle:** Unterschiede zwischen ACS3 (Dialekte A/B),
     ACS4 und ACS5 werden ausschließlich beim Lesen/Umwandeln behandelt (Container, Dialekt,
     Vorgabewerte, umbenannte Eigenschaften, `skin-migration.md`). Engine und Player fragen das
     Format danach nicht mehr ab. Wo heute doch nach Format verzweigt wird, ist das zu begründen
     (Kommentar mit Spec-Verweis) oder in die Umwandlung zu verlegen.
  2. **Vorgabewerte je Format:** Fehlende Eigenschaften erhalten die Vorgabe des Formats, aus dem
     der Skin stammt, *vor* der Umwandlung (z. B. `skin-editor-properties.md` gilt für V5;
     abweichende V3/V4-Vorgaben in `skin-migration.md`). Eine V5-Vorgabe darf einen alten Skin nicht
     verändern, wenn die Umwandlung einen anderen Wert setzt.
  3. **Keine Funktion nur „weil ein anderes Format sie hat“:** ACS5-Neuheiten (Skripte mit
     `ScriptableOperatorCounter`, `variables`, eigene Formulare usw.) entstehen bei alten Skins nur,
     wenn die Umwandlung sie erzeugt.
  4. **Tests:** je Format mindestens ein Muster-Skin, der dieselbe Struktur in ACS3, ACS4 und
     ACS5 abbildet und gleiche Darstellung ergibt, wo die Referenz gleich zeigt.

## 2. Befunde
| Nr. | Skin (Format) | Befund | Status |
|---|---|---|---|
| K1 | NewSkin, NewSkinAllInOne (ACS3) | Darstellung weitgehend gleich. | ok |
| K2 | BlissLite (ACS4), Bliss4k (ACS4/ACS5), Bliss 4K (Benutzer) | Hauptfenster startet kompakt (450×207 bzw. 450×205) **ohne** die eingebettete Playlist/Bibliothek; Referenz: BlissLite 450×607 mit Playlist im Dock-Bereich (`LayoutDockSite` `liPlaylistPane`, `ControlName` `PlaylistFrame`, `SizeMinimal` 320,400, laClient, `ContentExtends` 6,6,6,6, unter `mfCaptionArea` 0,195) und Bibliothek als eigenes Fenster 592×412; Bliss4k 920×640 mit Bibliothek und Playlist nebeneinander. Schon in 0.14.2 so (kein Rückschritt). Widerspricht `skin-layout.md` §7 („Bliss 4K zeigt beim ersten Anwenden …“). | BUG-125 |
| K3 | Charm (ACS5) | Navigationsknöpfe des Hauptfensters liegen oberhalb des Fensters (abgeschnitten); Referenz: mittig in der Kopfzone (`mwControls` 0,117 mit `mwTrackInfo`/`mwNavigation` 310/`mwControlPanel`, `AlignmentLevel` 0–3; Ersatz `mwCompactNavigationHost` über die Kette `mwNavigation.Visibility` → NOT; `mwControlPanel` ↔ `mwControlPanelCompact.Visibility`). Vermutlich Selbstausblenden bei Platzmangel und die Pins `Visibility` von Layout-Elementen als Quelle. | BUG-126 |
| K4 | Charm | `TextDisplayEx` mit `Template` `@Lng:27;` = „… revert to the [url=]old skin[/url].“, `Layout` MultiLine, `AutoSize` csHeight, `Alignment` taRightJustify, `FontColorForHyperlinks` (`Skin.Common.Color.HyperlinkText`), `HitTestByText` True, `OnHyperlinkClick` = Handler `ThemeBackToOldSkinHelper` (`ApplySkin('Bliss 4K')`). JamPlayer zeigt den Rohtext einzeilig abgeschnitten; Referenz: zweizeilig rechtsbündig, „old skin“ in Linkfarbe unterstrichen. BB-Codes kommen auch klein geschrieben und ohne `#` vor (`[color=FFFFFF]`), `[url=]` mit leerer Adresse ruft `OnHyperlinkClick` statt eine Adresse zu öffnen. Ergänzt `skin-templates.md` §5. | BUG-127 |
| K5 | Charm | Skriptfehler „Zugriff auf nil (Set)“: `FindObject('Theme:ContextMenu').Set('CornerRadius.Value', 0)` und `.Set('Borders.All', 1)`. `Theme:<Gruppe>` bezeichnet eine Eigenschaftsgruppe des Schemas (`ContextMenu` = Abschnitt `menu`), Pfade mit Punkt setzen Untereigenschaften (`Borders.All` = alle vier Ränder) [UNBESTÄTIGT, aus dem Skript abgeleitet]. | BUG-128 |
| K6 | Charm | „Skin Settings“ beim Start offen, 584×448 mittig mit schwarzem Rahmen: wie Referenz. | ok |
| K2b | Messa (ACS4) frisch | Referenz ohne gespeicherten Zustand: 562×247 kompakt. Messa hat `InitialVisible` = False an `PlaylistFrame`/`MusicLibraryFrame`; BlissLite nicht. → Startsichtbarkeit nach `InitialVisible`, nicht nach Format (Antwort 560). | BUG-125 |
| K7 | Charm | Skriptfehler „Zugriff auf nil“ bei `FindObject('mlTreeToolbar')`, `('pwToolbar')` usw.: Objekte aus **anderen** Formularen (`MusicLibraryWindow`, `PlaylistWindow`). Ein Skript eines Schema-Providers findet mit `FindObject` Elemente aller Formulare des Skins [Vorschlag: erst das eigene Formular, dann die übrigen]. | BUG-129 |
| K8 | Charm | Untere Leiste rechts: weiße Rechtecke/Streifen statt Symbolen (Referenz: „−“, „···“, Raster, Pfeile, Lupe, Menü). | BUG-130 |

## Anhang A: Charm-Hauptfenster, Kopfbereich (Daten zu Rückfrage 564)
```
== Eltern von mwCaption (von der Wurzel)
item LayoutContainer mwShadow [SizeMinimal=72,72; Alignment=laClient]
  item LayoutTexture mwFrame [SizeMinimal=0,0; Alignment=laClient; AlignmentMargins=7,7,7,7]
    item LayoutTexture mwContent [SizeMinimal=16,16; Alignment=laClient; AlignmentMargins=1,1,1,1]
== mwCaption mit Inhalt
item LayoutContainer mwCaption [Visibility<-ThemeSettingLayout.Position Value <> 1]
  item LayoutContainer mwControls [SizeMinimal=0,117]
    item LayoutContainer mwTrackInfo [SizeMinimal=200,0; Alignment=laClient]
      control Panel mwiTrackAlbumArtFrame [Visibility<-prvPlayingFileInfo.CoverArt  NOT Value; PlaceInfo anchors=1,1,0,0 margins=8,32,0,-28 Size=80,80]
      control CoverArtDisplay mwiTrackAlbumArt [PlaceInfo anchors=1,1,0,0 margins=8,32,346,11 Size=80,80]
      control TextDisplayEx mwiTrackTitle [PlaceInfo anchors=1,1,1,0 margins=96,32,0,67 Size=199,20]
      control TextDisplay mwtTrackArtist [Visibility<-prvPlayerState.State; PlaceInfo anchors=1,1,1,0 margins=96,53,0,27 Size=114,18]
      control TextDisplay mwtTrackAlbum [Visibility<-prvPlayerState.State; PlaceInfo anchors=1,1,1,0 margins=96,72,0,46 Size=114,18]
      control TextDisplay mwtTrackQuality [Visibility<-prvPlayerState.State; PlaceInfo anchors=1,1,1,0 margins=96,91,0,8 Size=199,18]
    item LayoutContainer mwNavigation [SizeMaximal=310,0; SizeMinimal=310,0; Alignment=laClient; AlignmentLevel=1; AutoHide=True; AutoHideParentSizeThreshold=720]
      control Button mwbPrevTrack [PlaceInfo anchors=1,0,0,0 margins=15,0,276,20 Size=24,24]
      control Button mwbStop [PlaceInfo anchors=1,0,0,0 margins=76,0,212,20 Size=24,24]
      control Button mwbPlay [PlaceInfo anchors=0,0,0,0 margins=135,0,135,20 Size=40,40]
      control Button mwbPause [PlaceInfo anchors=0,0,1,0 margins=210,0,76,20 Size=24,24]
      control Button mwbNextTrack [PlaceInfo anchors=0,0,1,0 margins=271,0,15,20 Size=24,24]
      control Switch mwbShuffle [PlaceInfo anchors=0,0,1,1 margins=212,86,78,7 Size=20,20]
      control Switch mwbRepeatTrack [PlaceInfo anchors=1,0,0,1 margins=78,86,212,7 Size=20,20]
      control Button mwbRepeatTrackPart [PlaceInfo anchors=0,0,0,1 margins=143,89,143,10 Size=24,14]
    item LayoutContainer mwControlPanel [Visibility<-mwControlPanelCompact.Visibility  not Value; SizeMinimal=200,0; Alignment=laClient; AlignmentLevel=2]
      control Slider mwsVolume [PlaceInfo anchors=0,1,1,0 margins=148,42,48,64 Size=100,11]
      control Button mwbMute [PlaceInfo anchors=0,1,1,0 margins=69,38,158,59 Size=20,20]
      control Button mwbScheduler [PlaceInfo anchors=0,1,1,0 margins=264,66,12,31 Size=20,20]
      control TextDisplay mwbSchedulerTimer [Visibility<-prvScheduler.State; PlaceInfo anchors=1,1,1,0 margins=16,66,50,31 Size=167,20; Alignment=taRightJustify]
      control TextDisplay mwbRadioCapTimer [Visibility<-acPlayerRadioCapture.State; PlaceInfo anchors=1,1,1,0 margins=16,90,50,7 Size=230,20; Alignment=taRightJustify]
      control Button mwbRadioCap [PlaceInfo anchors=0,1,1,0 margins=264,91,12,5 Size=20,20]
      control Button mwbEqualizer [PlaceInfo anchors=0,1,1,0 margins=116,38,12,32 Size=20,20]
    item LayoutContainer mwControlPanelCompact [Visibility<-mwCompactNavigationHost.Visibility; SizeMinimal=32,0; Alignment=laClient; AlignmentLevel=3]
      control Slider mwsVolume1 [PlaceInfo anchors=0,1,1,0 margins=184,42,6,9 Size=10,64]
      control Button mwbScheduler1 [PlaceInfo anchors=0,1,1,0 margins=15,66,23,31 Size=20,20]
      control Button mwbRadioCap1 [PlaceInfo anchors=0,1,1,0 margins=160,91,24,6 Size=20,20]
      control Button mwbEqualizer1 [PlaceInfo anchors=0,1,1,0 margins=168,38,24,59 Size=20,20]
    control Button mwbMenu [PlaceInfo anchors=1,1,0,0 margins=8,8,1129,85 Size=52,16]
    control Button mwbMenuSys [Visibility<-AIMPMainForm.Maximize; PlaceInfo anchors=1,1,0,0 margins=0,0,1000,113 Size=4,24]
    control Switch mwbTheme [PlaceInfo anchors=1,1,0,0 margins=74,9,1098,128 Size=16,16]
    control Button mwbMinimize [PlaceInfo anchors=0,1,1,0 margins=1056,0,88,127 Size=44,30]
    control Button mwbMaximize [PlaceInfo anchors=0,1,1,0 margins=1116,0,44,127 Size=44,30]
    control Button mwbClose [PlaceInfo anchors=0,1,1,0 margins=1148,0,0,123 Size=44,30]
  item LayoutContainer mwCompactNavigationHost [Visibility<-mwNavigation.Visibility  NOT Value; SizeMinimal=400,48; AlignmentLevel=1]
    item LayoutItem mwCompactNavigationFiller1 [Alignment=laClient]
    item LayoutContainer mwCompactNavigation [SizeMaximal=310,0; SizeMinimal=310,0; Alignment=laClient; AlignmentLevel=1; AutoHideParentSizeThreshold=800]
      control Button mwbPrevTrack2 [PlaceInfo anchors=1,0,0,0 margins=42,47,276,47 Size=24,24]
      control Button mwbStop2 [PlaceInfo anchors=1,0,0,0 margins=88,8,198,8 Size=24,24]
      control Button mwbPlay2 [PlaceInfo anchors=0,0,0,0 margins=135,0,135,0 Size=40,40]
      control Button mwbPause2 [PlaceInfo anchors=0,0,1,0 margins=198,8,88,8 Size=24,24]
      control Button mwbNextTrack2 [PlaceInfo anchors=0,0,1,0 margins=266,47,42,47 Size=24,24]
      control Switch mwbShuffle2 [PlaceInfo anchors=0,0,1,0 margins=290,0,0,0 Size=20,20]
      control Switch mwbRepeatTrack2 [PlaceInfo anchors=1,0,0,0 margins=0,0,325,0 Size=20,20]
    item LayoutItem mwCompactNavigationFiller2 [Alignment=laClient; AlignmentLevel=2]
  item LayoutContainer mwSeekBar [SizeMinimal=0,35; AlignmentLevel=2; AlignmentMargins=8,0,8,0]
    control Gauge mwSeekBarBufferingProgress [Visibility<-prvPlayerState.TrackBuffering Value < 100; PlaceInfo anchors=1,0,1,0 margins=0,0,0,0 Size=886,1]
    control SeekBar mwSeekBarSlider [Visibility<-SeekBarSliderDisplayHelper.Result; PlaceInfo anchors=1,1,1,0 margins=0,8,0,7 Size=885,19]
    control SeekBar mwSeekBarWaveform [Visibility<-SeekBarWaveformDisplayHelper.Result; PlaceInfo anchors=1,1,1,1 margins=0,0,0,0 Size=886,35]
    control WaveformDisplay mwSeekBarWaveformDisplay [Visibility<-WaveformVisualizationDisplayHelper.Result; PlaceInfo anchors=1,1,1,1 margins=0,0,0,0 Size=802,35]
  item LayoutContainer mwSeekBarLabels [SizeMinimal=0,15; AlignmentLevel=3; AlignmentMargins=8,0,8,0]
    control TextDisplay mwPlaybackPosition [PlaceInfo anchors=1,1,0,0 margins=2,-4,835,7 Size=50,12]
    control TextDisplay mwPlaybackDuration [PlaceInfo anchors=0,1,1,0 margins=835,-4,2,7 Size=50,12; Alignment=taRightJustify]
  item LayoutTexture mwSeparator [AutoSize=False; SizeMinimal=0,1; AlignmentLevel=4]
== Formular {'BorderWidth': '3', 'CaptionAreaHeight': '30', 'MagnetRectOffsets': '7,7,7,7', 'SizingHitTestAreaWidth': '6', 'InitialSize': '920,640', 'OnLoaded': 'AIMPMainForm'}
```
- Referenz: Fenster 920×640; die Knöpfe `mwbPrevTrack`…`mwbNextTrack` (24×24, Play 40×40) liegen etwa 40 px unter der Oberkante des Inhalts, mittig in `mwNavigation`. JamPlayer: dieselben Knöpfe oberhalb der Fensterkante (abgeschnitten).
- Ankerrechnung (§3 skin-layout.md, „0,0 = symmetrisch“): `mwbPrevTrack` anchors `1,0,0,0`, margins o=0,u=20, H=24 → y = (Höhe(mwNavigation) − 44)/2; bei Höhe 117 (aus `mwControls` SizeMinimal 0,117) y ≈ 36. Ein negativer Wert entsteht nur, wenn `mwNavigation` bei uns niedriger als 44 ist.
- **Vermutung:** `SizeMaximal` = `310,0` – die **0 bedeutet „keine Grenze“** in dieser Richtung, nicht Höhe 0 [UNBESTÄTIGT, aus den Daten abgeleitet: sonst wäre `mwNavigation` nie sichtbar]. Gleiches für `SizeMinimal` 310,0 (0 = keine Untergrenze).

## Nachtrag v0.4 (Referenz Charm beim Abspielen, `spec-ref/shots/compat/r-charm-play.png`)
| Nr. | Befund | Status |
|---|---|---|
| K9 | Titel/Interpret/Album fehlen in JamPlayer; Referenz zeigt drei Zeilen über der Technikzeile (`mwiTrackTitle` über `Notificator1` mit `TextFormat="%UserTemplate1"`, `mwtTrackArtist` `%UserTemplate2`, `mwtTrackAlbum` `%UserTemplate3`). Vorgaben in skin-templates.md (Nachtrag). | BUG-132 |
| K10 | Fortschrittsleiste: Referenz zeigt beim Abspielen die Wellenform-Leiste (graue Fläche 35 hoch, orange Fortschritt, `mwSeekBarWaveform`, `WaveformEnabled` = 1); JamPlayer zeigt eine dünne Linie. | BUG-133 |
| K11 | Skriptfehler bleiben bei `FindObject('mlTreeToolbar'/'pwToolbar'/'pwbSeparator')` (Zeilen 32–36): Ziele sind **Layout-Elemente** (`LayoutContainer`) bzw. Steuerelemente anderer Formulare; `Set('Color.ID', …)`. | BUG-129 (Rest) |

## 3. Layout-Umschaltung per Skript (Charm, M5; Referenz beobachtet 2026-12-31)
Charm und M5 bieten in „Skin Settings“ die Layouts Standard (0), Modern (1), Classic (2). Ablauf in
den Skin-Daten (Charm, Skriptquelle aus dem Editor-Export; M5 gleichartig):
1. Knöpfe der Layout-Wahl haben einen `Tag` (0/1/2) und als Handler `ThemeClickHandler`:
   `ALayout := Sender.Get('Tag')`; ist es ≠ `FindObject('ThemeSettingLayout').Get('Position')`, dann
   `Set('Position', ALayout)`, und wenn `FindObject('AIMPMainForm').Get('WindowState') = 'wsNormal'`:
   `Set('Height', 1)`, `Set('Width', 1)`.
2. `ThemeSettingLayout` ist ein `ScriptableOperatorCounter` (Module 3) mit Skript
   `procedure Execute(var ALayout: Integer)`; es läuft, wenn sich `Position` ändert (und beim Laden mit
   dem gespeicherten Wert [UNBESTÄTIGT]) und ruft:
   - `FindObject('<DockBereich>').Set('Restriction', 'NoUndocking' | 'None')` (Modern: kein Abdocken).
   - `FindObject('MusicLibraryWindow')` bzw. `('PlaylistWindow')` (M5: `ml`, `playlistframe`) liefert das
     **Formular** als Objekt; daran `Set('RegisterInMenu', Bool)`, `Set('Visible', True)` und die
     Methoden **`Dock`** / **`Undock`** (Classic: Bibliothek abgedockt, Playlist angedockt; Standard
     und Modern: beide angedockt).
   - `FindObject('mlTabsArea').Set('Color.ID', ID)` (Leer-ID = keine Farbe).
3. Die Sichtbarkeit der Layout-Teile hängt an `ThemeSettingLayout.Position` (z. B. Charm `mwCaption`
   `Value <> 1`, `mwModernNavPane`/`mwModernBottomBar` `Value = 1`).
4. **`Width`/`Height` = 1** am Hauptformular heißt: auf die Mindestgröße des neuen Layouts
   verkleinern (die Anordnung lässt nicht kleiner zu) [aus dem Ergebnis abgeleitet].
- **Beobachtet (Referenz, Charm, Fenster vorher 920×640):** Modern → Hauptfenster **1018×626**
  (linke Leiste mit großem Cover, Bibliothek und Playlist angedockt, orange untere Leiste mit
  Transport/Lautstärke); Classic → Hauptfenster **416×506** (Kopf, Transport, Playlist angedockt),
  Bibliothek als eigenes Fenster **496×542** (`r-charm-modern.png`, `r-charm-classic.png`).
- JamPlayer: In M5 ändert die Layout-Wahl bisher nur den Radioknopf (BUG-137).

## 4. Nachträge (2026-12-31, nach N19)
- **Charm Layout-Wahl:** mit echtem Charm im Player = Referenz (Modern 1018×626; Classic 416×506 und
  Bibliothek als eigenes Fenster 496×542 mit Inhalt).
- **M5 Layout-Wahl wirkt nicht:** Die Layout-Schalter in M5 `opt` sind **`Switch`**-Elemente
  (`chModernLayout`, `chClassicLayout`, `chStandardLayout`) mit `Tag` 1/2/0 und
  **`OnClick` = `ThemeClickHandler`**; Bindungen nur `Accessibility`/`State` an
  `ThemeSettingLayout.Position`. Ein Klick muss den `OnClick`-Handler auch bei `Switch` auslösen
  (`Sender` = der Schalter, `Get('Tag')`). Die Beschriftungen daneben (`modern1`, `classic`,
  `standard`) sind `Button` ohne Handler.
- **Aufrufe an `nil` (Vorschlag, ersetzt skin-script-runtime.md §… „Laufzeitfehler“ für diesen Fall):**
  Mehrere mitgelieferte Skins rufen `FindObject('<Name>').Set(…)` für Elemente, die es im Skin nicht
  gibt (Charm `pwbSeparator`; M5 `coverart`, `coverart2`, `ContainerS1/2`, `pwTabsArea1`), ohne dass
  die Referenz eine Fehlermeldung zeigt. Regel [UNBESTÄTIGT]: `Set`/`Execute` an `nil` tun nichts,
  `Get` an `nil` liefert `nil`/0; das Skript läuft weiter. Meldung nur mit `JAMPLAYER_DEBUG=1`.

## 5. Nachtrag K12 (ACS3, Editor-V3-Standardskin `NewSkin`, Referenz `r-NewSkin_acs3.png`)
- `EqualizerFrame` (master `AIMPMainForm`, **kein `InitialVisible`**, `<property name="Placement"
  margins="14,11,14,0" value="2"/>`) ist in der Referenz **beim ersten Start sichtbar**: 282×144,
  rechts neben dem Hauptfenster (353×475), Oberkante etwa 10–11 px unter der des Hauptfensters,
  waagerecht direkt anschließend (Schatten überlappen). Gemessen (frisch): x(EQ) = x(Haupt) + Breite(Haupt) − `margins` rechts (353 − 14 = 339), y(EQ) = y(Haupt) + `margins` oben (11). JamPlayer öffnet es nicht.
- Regel [UNBESTÄTIGT, aus einem Bild]: `Placement` legt die Startlage eines Nebenfensters relativ
  zum Master fest; `value` 2 = rechts daneben, oben bündig plus `margins` oben (11); `margins`
  links/rechts (14) = Schattenbreite, um die die Fenster überlappen. `value` 1 (`TrayControlFlow`,
  margins 0,1,0,1): [unbekannt]. Gilt nur ohne gespeicherte Lage.
- Startsichtbarkeit wie bei allen Formularen über `InitialVisible` (fehlt = sichtbar, Antwort 560).

## 6. Startvergleich des Testbestands (2026-12-31, frisches Profil, Referenz vs. JamPlayer)
Je Skin: sichtbare Fenster mit Größe nach dem ersten Start (Referenz ohne gespeicherten Zustand,
JamPlayer mit leerem Profil).
```
Bliss 4K.acs5 | REF: AIMP=920x640;  | JAM: JAM|Player – Bliss 4K=920x640; 
Pandemic.acs5 | REF: AIMP=369x640; EqualizerFrame=311x171; Music Library=640x476;  | JAM: JAM|Player – Pandemic=369x640; Equalizer=311x171; Musikbibliothek=640x476; 
Bif.acs2 | REF: AIMP=170x347; EqualizerFrame=256x143;  | JAM: 
Binary v1.5.acs2 | REF: AIMP=289x529; EqualizerFrame=233x211;  | JAM: 
Black Reflection Style v1.04.acs2 | REF: AIMP=291x258; EqualizerFrame=254x128;  | JAM: 
Breeze v1.2.1.acs2 | REF: AIMP=383x248; EqualizerFrame=254x123;  | JAM: 
Color Dragon Mini v1.8.acs2 | REF: AIMP=289x227; EqualizerFrame=289x129;  | JAM: 
WMP11Beta.acs4 | REF: AIMP=704x481;  | JAM: JAM|Player – WMP 11 Beta=704x481; 
WMP8.acs4 | REF: AIMP=753x486;  | JAM: JAM|Player – WMP 8=753x486; 
WMP9.acs4 | REF: AIMP=701x475;  | JAM: JAM|Player – WMP 9=701x475; 
WMP11.acs4 | REF: AIMP=686x505;  | JAM: JAM|Player – WMP 11=686x505; 
WMP12BetaX.acs4 | REF: AIMP=665x517;  | JAM: JAM|Player – WMP 12 Beta X=665x517; 
M5.acs5 | REF: AIMP=752x511; Skin Settings=314x526;  | JAM: JAM|Player – M5=750x511; Skin Settings=314x526; 
K-2.acs5 | REF: AIMP=1195x1355;  | JAM: JAM|Player – K-2=1195x1355; LidOpen=1x1; 
Windows 8 Media Player AIO v1.0.acs3 | REF: AIMP=865x500;  | JAM: 
Saturn AIO v1.0.acs3 | REF: AIMP=704x434;  | JAM: JAM|Player – Saturn AIO v1.0=704x434; Equalizer=1x1; 
Amazonite v0.9.5.acs3 | REF: AIMP=820x430; EqualizerFrame=716x138;  | JAM: JAM|Player – Amazonite v0.9.5=820x66; Equalizer=716x138; 
Amazonite (run string) v0.9.5.acs3 | REF: AIMP=820x430; EqualizerFrame=796x54;  | JAM: JAM|Player – Amazonite (run string) v0.9.5=820x66; Equalizer=796x54; 
A-Graph v1.0.acs3 | REF: AIMP=460x589; EqualizerFrame=322x229;  | JAM: JAM|Player – A-Graph v1.0=460x229; Equalizer=322x229; 
Gravity - New Year AIO.acs3 | REF: AIMP=752x446;  | JAM: JAM|Player – Gravity - New Year AIO=1x1; Equalizer=1x1; 
Fantasy.acs5 | REF: AIMP=491x418;  | JAM: JAM|Player – Fantasy=491x418; 
Obsidian AIO.acs3 | REF: AIMP=964x593;  | JAM: JAM|Player – Obsidian AIO=964x593; 
Google Play Music V.acs3 | REF: AIMP=296x497; EqualizerFrame=314x214;  | JAM: JAM|Player – Google Play Music V=296x497; Equalizer=314x214; 
Snow Pie.acs3 | REF: AIMP=318x500;  | JAM: JAM|Player – Snow Pie=318x500; 
Gilly.acs3 | REF: AIMP=461x503; VIS=218x197;  | JAM: JAM|Player – Gilly=461x503; VIS=218x197; 
Siveria.acs3 | REF: AIMP=366x348; EqualizerFrame=318x176;  | JAM: JAM|Player – Siveria=366x191; Equalizer=318x176; 
EuphoriaLux_NY.acs4 | REF: AIMP=380x406; Equalizer=304x174;  | JAM: JAM|Player – Euphoria Lux New Year 2.3=380x406; Equalizer=304x174; 
EuphoriaLux_Shine_NY.acs4 | REF: AIMP=380x406; Equalizer=304x174;  | JAM: JAM|Player – Euphoria Lux Shine New Year 2.3=380x406; Equalizer=304x174; 
Deep_Dark.acs4 | REF: AIMP=712x202;  | JAM: JAM|Player – Deep Dark=712x202; 
M5.acs5 | REF: AIMP=752x511; Skin Settings=314x526;  | JAM: JAM|Player – M5=750x511; Skin Settings=314x526; 
Messa.acs4 | REF: AIMP=562x247;  | JAM: JAM|Player – Messa=562x247; 
DONE
```
**Gleich:** Bliss 4K, Pandemic (inkl. Equalizer und Bibliothek), WMP 8/9/11/11 Beta/12 Beta X,
Fantasy, Obsidian AIO, Google Play Music V (inkl. Equalizer), Snow Pie, Gilly (inkl. `VIS`),
EuphoriaLux (beide, inkl. Equalizer), Deep Dark, Messa. M5: 750 statt 752 breit (2 px).

**Abweichungen:**
| Nr. | Skin | Befund | Status |
|---|---|---|---|
| K13 | alle `.acs2` (Bif, Binary, Black Reflection, Breeze, Color Dragon Mini) | JamPlayer öffnet **kein Fenster**; Referenz: Hauptfenster + `EqualizerFrame` offen (Antwort 581: Equalizer bei AIMP2-Skins beim ersten Start sichtbar). | BUG-147 |
| K14 | Siveria, A-Graph, Amazonite (beide) – ACS3 | Hauptfenster zu niedrig (z. B. Siveria 366×191 statt 366×348): unsere Umwandlung legt `PlaylistFrameSite` an, **ohne** dass die Playlist eingebettet wird (Mindestgröße 0); AIMPs eigene Umwandlung derselben Skins (`Profile/Skins/<Name>.acs5`) ergibt mit unserer Engine genau die Referenzgröße (Dock-Bereich ohne Namen, Playlist eingebettet). Fehler in unserer Umwandlung. | BUG-148 |
| K15 | Gravity - New Year AIO (ACS3) | Hauptfenster und Equalizer 1×1. | BUG-149 |
| K16 | Windows 8 Media Player AIO (ACS3) | JamPlayer öffnet kein Fenster. | BUG-149 |
| K17 | K-2 (ACS5), Saturn AIO (ACS3) | zusätzliches 1×1-Fenster (`LidOpen` bzw. `Equalizer`), Referenz ohne. | BUG-150 |
| K18 | M5 | 750 statt 752 Pixel breit. | offen (klein) |
