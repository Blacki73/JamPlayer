# Spec: Skins der AIMP2-Generation (Kompatibilitätsstufe 1)

**Zweck:** Wie aus einem Skin der Stufe 1 (ACS2, ACS3 Variante A; `skin-migration.md` §1)
Layout-Dokumente im aktuellen Objektmodell entstehen. Solche Skins beschreiben ihre Oberfläche
nicht als Objektbaum. Stattdessen nennen sie bekannte Objekte mit festen Namen und legen deren
Lage in einer INI-Datei fest; die Funktion eines Objekts folgt allein aus seinem Namen.

**Stand:** 2026-12-18 · Spec-Team · Version 0.2 (Entwurf; v0.2: Umsetzung für **ACS3 Variante A**,
§§1–5, freigegeben; ACS2 und die offenen Punkte in §7 bleiben gesperrt; Abnahme siehe §8)

## Quellen
- 12 Skins der Stufe 1 aus der Stichprobe (lokal, nicht eingecheckt): 5 ACS2, 7 ACS3 Variante A.
- Für jeden die ACS5-Datei, die AIMP 5.40 beim Anwenden selbst erzeugt hat. Gewonnen und
  ausgewertet wie in `skin-migration.md` (Quellen), nur als Daten.
- Anhang `skin-legacy-aimp2-katalog.md` (automatisch erzeugt): 149 Objektnamen mit Klasse,
  Verknüpfungen und festen Eigenschaften.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Eingaben
| Ressource | Inhalt |
|---|---|
| `main.ini` | UTF-16 LE mit BOM; Abschnitte `[Name]`, Schlüssel `=` Wert. Namen von Abschnitten und Schlüsseln ohne Beachtung der Groß-/Kleinschreibung |
| `*.xml` (nur ACS3 A) | grobe Fensterstruktur: `MainFrame`, `PlaylistFrame`, `EqFrame`, `QFI`, `DropWheel`, `TrayControl`, `TrayControlFlow` |
| `MainLayout.xml`, `PlaylistLayout.xml` (ACS2, nicht immer) | Anordnung der Fenster; bleiben als Dokumente erhalten (`skin-migration.md` §7) |
| `links.system` (nur ACS2) | Folge von Paaren aus Dateinamen, je 32 Bytes, nullterminiert. Vermutlich „Bild A nutzt dasselbe wie Bild B“ [UNBESTÄTIGT] |
| `info.txt` | Text, wird Ressource Typ 8 `info` |
| Bilder | MySknImg (ACS3 A) bzw. BMP (ACS2); Name = Objektname, Zusatzbilder `<Name>_thumb`, `<Name>_sel` |

Wichtige INI-Abschnitte:
- `[FILE]`: `SkinName`, `Author`, `AllInOneMode`, `Blur`, `BlurMaskSensitivity`.
- `[Parents]`: `Objekt=Container`, also in welchem Container ein Objekt liegt.
- `[CustomObjects]`: `Name=Klassencode[;Parameter]` für frei benannte Objekte (§3.2).
- `[Clones]`: `Name=Vorbild`. Das Objekt ist eine Kopie eines bekannten Objekts mit eigener
  Lage (§3.3).
- Je ein Abschnitt pro Objekt mit Lage und Darstellung (§4).
- Fenster- und Listenabschnitte wie `[MainFrame]`, `[Playlist]` (Schriften, Farben) und
  `[TabCtrl]`. Ihre Abbildung ist in v0.1 noch offen (§7).

## 2. Erzeugte Dokumente
- Formulare: `AIMPMainForm`, `PlaylistFrame`, `EqualizerFrame`, `QFI`, `DropWheel`,
  `TrayControl`, `TrayControlFlow`, dazu das Schema mit `CompatibilityMode="1"`,
  `AllowColoration="1"` und `ID=""`.
- **Wurzel** jedes Formulars ist `<item class="Item">`, nicht `<layout>`.
- **Struktur (ACS3 A):** Das alte Layout-XML wird elementweise übertragen:

| alt (`Class`) | neu (`class`) | Eigenschaften |
|---|---|---|
| `TAIMPLayoutContainerItem` | `Container` | `Texture` = `name` = alter `Name`; `ClipChildrens` → `ClipChildren`; `AlignLevel` → `AlignmentLevel`; `AllowResizeByWidth`/`-Height` übernommen |
| `TAIMPLayoutTextureItem` | `Texture` | `Texture` = alter `Name` |
| `TAIMPLayoutDockSiteItem` | `DockSite` | `name` = alter `Name` + `Site`; `AllowedForms` wie in `skin-migration.md` §4.6; `Align="client"` → `Alignment = laclient`; `ClipChildren = True` |

- **Struktur (ACS2):** Es gibt kein Layout-XML. Container ergeben sich aus `[Parents]` und den
  Fensterabschnitten [UNBESTÄTIGT, offen §7].
- **Steuerelemente:** Jedes Objekt, das einen eigenen INI-Abschnitt mit Lage hat, wird ein
  `control` im Container, den `[Parents]` nennt (Vergleich ohne Groß-/Kleinschreibung).
  Reihenfolge innerhalb des Containers: aufsteigend nach `ZOrder` (ACS3 A).
  - Das Formular ergibt sich aus dem Container.
  - Objekte ohne Eintrag in `[Parents]` sind beobachtet; ihre Zuordnung ist [UNBESTÄTIGT].
- Jedes `control` hat die Eigenschaften `Name` und `Skin` (beide = Objektname), `PlaceInfo`
  (§4), `bindings` und die Zusatz-Eigenschaften aus dem Katalog.

## 3. Klasse und Verknüpfungen
### 3.1 Bekannte Namen
Der Objektname wird im Katalog gesucht, ohne Groß-/Kleinschreibung. Eine Ziffernfolge am Ende
gilt als `#`. Der Katalogeintrag liefert Klasse, Verknüpfungen und feste Eigenschaften.
- Beispiel: `PlayBtn` → `Button`, `<link Source="acPlayerPlay"/>`, `FramesPerState = 4`.
- Verknüpfungen ohne `SourcePin`/`TargetPin` (`<link Source="acPlayerPlay"/>`) sind die
  Kurzform für Aktionen. Sie bedeuten dasselbe wie `SourcePin="Action" TargetPin="Action"`
  [UNBESTÄTIGT, naheliegend].
- `AIMPSlider<N>` (N = 1…18): `Slider`, `<link Source="prvEqualizer" SourcePin="Band<N>"
  TargetPin="Action"/>`, `Orientation = oVertical`.
- Unbekannter Name: Das Objekt wird ohne Klasse übergangen, mit Warnung [Vorschlag].

### 3.2 `[CustomObjects]`
| Code | Klasse | Verknüpfung (→ `DisplayValue`, wo nicht anders angegeben) | Fälle |
|---|---|---|---|
| `ClassNumLabel;4` | `TimeDisplay` | `prvPlayerState`: `TrackPosition`; bei `Static=1` `TrackDuration`; bei `Reverse=1` `TrackPositionRemaining` | 14 |
| `ClassNumLabel;5` | `DigitsDisplay` | `prvPlayingFileInfo:BitRate` | 3 |
| `ClassNumLabel;6` | `DigitsDisplay` | `prvPlayingFileInfo:SampleRate` | 3 |
| `ClassStatusLabel;2` | `DigitsDisplay` | `prvPlayerState:State` | 105 |
| `ClassStatusLabel;3` | `DigitsDisplay` | `prvPlayingFileInfo:Source` | 2 |
| `ClassSeekBar` | `SeekBar` | `prvPlayerState:Action → Action` | 13 |
| `ClassSpectrum` | `SpectrumDisplay` | `prvVisual:DisplayValue` | 27 |
| `ClassLevelGauge` | `Gauge` | `prvVisual:LevelL`, bei `Source=1` `LevelR` | 66 |
| `ClassCoverArt` | `CoverArtDisplay` | `<Quelle>:CoverArt` | 8 |
| `ClassRating` | `Rating` | `<Quelle>:Mark` und `<Quelle>:MarkAvailable` | 4 |
| `ClassTextLabel` | `TextDisplay` | `<Quelle>:FileInfo` | 16 |
| `ClassAnimator` | `Animator` | keine | 10 |

- `<Quelle>` ist im Formular `QFI` `prvQFI`, sonst `prvPlayingFileInfo` (alle Fälle).
- Die Ziffer nach `;` wählt die Datenart. Weitere Werte sind nicht beobachtet.
- Die Schlüssel des Objektabschnitts gehen in Eigenschaften über: `Digits`,
  `IndentBetweenDigits`, `Template`, `Font`, `TextAlign`, `Border`, `Offsets`. Die genaue
  Abbildung ist [UNBESTÄTIGT, offen §7].

### 3.3 `[Clones]`
Ein Klon übernimmt Klasse, Verknüpfungen und feste Eigenschaften seines Vorbilds; seine Lage
kommt aus dem eigenen Abschnitt. Belegt: 67 von 71 Klonen haben dieselbe Klasse und dieselben
Verknüpfungen wie ihr Vorbild. Die 4 Abweichungen sind [UNBESTÄTIGT].

## 4. Lage (`PlaceInfo`)
**ACS3 A** (744/744 Fälle):
```
anchors = PlaceAnchors
margins = PlaceMargins
Size    = PlaceWidth "," PlaceHeight
```
**ACS2** (269/269 Fälle, Größe; Ränder siehe unten):
```
Bounds = L,T,R,B   (relativ zum Elternelement)
ParentBounds = PL,PT,PR,PB ;  W = PR − PL, H = PB − PT
margins = L, T, W − R, H − B
Size    = R − L, B − T
anchors nach Align: 0 → 1,1,0,0 · 1 → 0,1,1,0 · 2 → 1,1,1,0 · 3 → 0,1,0,0
```
Die Zuordnung von `Align` zu den Ankern beruht auf 142, 21, 3 und 2 Fällen. Andere Werte von
`Align` sind [UNBESTÄTIGT]. Der Ankerwert folgt der Reihenfolge links, oben, rechts, unten
(`skin-object-model.md`).

## 5. Bilder
MySknImg → ACLIMG32 nach `skin-image-formats.md` §6 (v1.4):
- Byte 44 = 0 oder 1 → `draw` (1, 0)
- Byte 44 = 2 → `draw` (1, 1)

`<Name>_thumb` wird zur Eigenschaft `SkinThumb`. `<Name>_sel` wird vermutlich zur Füllung
(`ProgressFillingMode = pfmOverlay`) [UNBESTÄTIGT]. BMP-Bilder in ACS2 werden nach
`skin-image-formats.md` §7 gelesen.

## 6. Was JamPlayer nicht nachbildet
Wie in `skin-migration.md` §6: Die Bereiche, die AIMP selbst ergänzt, ersetzt JamPlayer durch
eigene Vorgaben. Dazu gehören die Medienbibliothek mit den Steuerelementen `clf*`,
`LyricsFrame`, Stil-Vorgaben im Schema und Sprachdateien.

## 7. Offene Punkte (v0.1)
- Struktur bei ACS2: Container, Fenstergrößen, `MainLayout`/`PlaylistLayout`.
- Fensterabschnitte (`[MainFrame]` u. a. mit `MagnetRectOffsets`, `SizingHitTestAreaWidth`),
  `[Playlist]` (Schriften im Format `Name,Farbe,Größe,Stil`; Farben `BK`, `ABK` …), `[TabCtrl]`.
- Objektschlüssel → Eigenschaften (§3.2), `SkinFrames` (ACS2) → `FramesPerState`.
- Bedeutung von `links.system`.
- Die 4 abweichenden Klone und die Objekte ohne `[Parents]`-Eintrag.
- Gegenprobe: ein von JamPlayer erzeugter Stufe-1-Skin in AIMP.

## 8. Abnahme (v0.2)
- Das Spec-Team vergleicht die von JamPlayer erzeugten Dokumente mit den Dokumenten, die AIMP beim
  Anwenden derselben Skins erzeugt (nur als Daten, lokal), und das gerenderte Hauptformular mit
  Referenzbildern. Stichprobe v0.2: sechs Skins der Stufe 1 (ACS3 A) aus dem Katalog.
- Bis zur Klärung von §7 gelten für Fenster- und Listenabschnitte die Vorgaben von
  `skin-migration.md` §6 (JamPlayer-eigene Vorgaben).

## Testfälle
1. Synthetische `main.ini` mit `[Parents]`, drei bekannten Objekten (`PlayBtn`, `VolumeBar`,
   `AIMPSlider3`), einem Klon und einem `ClassNumLabel;4` mit `Reverse=1`. Erwartet werden
   Klassen, Verknüpfungen und Reihenfolge nach `ZOrder`.
2. Lage ACS3 A: `PlaceAnchors=1,1,0,0`, `PlaceMargins=26,132,296,16`, `PlaceWidth=44`,
   `PlaceHeight=43` → `anchors="1,1,0,0" margins="26,132,296,16" Size="44,43"`.
3. Lage ACS2: `Bounds=194,119,246,133`, `ParentBounds=167,43,423,186`, `Align=0` →
   `margins="194,119,10,10" Size="52,14"`, `anchors="1,1,0,0"`.
4. Unbekannter Objektname → Warnung, kein Absturz.
