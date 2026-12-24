# Spec: Umwandlung alter Skins (ACS2/ACS3/ACS4) in das ACS5-Modell

**Zweck:** Regeln, nach denen ein Skin älterer Generation in das aktuelle Objektmodell überführt
wird. Das gilt beim Laden in der Skin-Engine und beim Schreiben einer ACS5-Datei
(`skin-dump --write-acs5`). Container, Bilder und Skripte regeln `skin-container-*.md`,
`skin-image-formats.md` und `skin-script.md`. Diese Spec behandelt die **Inhalte**: Namen,
Dokumente, Eigenschaften und Kompatibilitätsstufe.

**Stand:** 2026-12-12 · Spec-Team · Version 0.5 (v0.5: §4.7 Listen-Elemente in Layout-Dokumenten; v0.2: Gegenprobe, §4.6 präzisiert, §4.7 `misc`, Rückfragen 22–27; v0.3: Schnellsuche §4.1, `clNone` §4.5, Bilder §5, Gegenprobe 2; v0.4: §4.1 Orientation-Vorgabe, §4.8 Offsets → Bild, Gegenprobe 3, Rückfragen 28/29)

## Quellen
- 23 alte Skins der Stichprobe (lokal, nicht eingecheckt; Erlaubnis wie in
  `skin-container-acs3-acs4.md`): 5 ACS2, 11 ACS3, 7 ACS4.
- Für jeden dieser Skins die ACS5-Datei, die AIMP 5.40 in der Referenzumgebung **selbst** erzeugt
  hat. AIMP legt sie beim ersten Anwenden eines alten Skins im Profilordner `Skins/` ab und
  benennt das Original in `*.bak` um. Laut öffentlichem Entwickler-Blog wandelt AIMP alte Skins
  beim Laden um. Ausgelöst wurde jeweils nur über die Oberfläche (Einstellungen → Skins →
  Anwenden). Ausgewertet wurden nur diese **Ausgabedateien als Daten**, wie die Ausgaben des
  Skin Editors (PROCESS.md: Ausgabedateien als Daten, Beobachtung der Oberfläche).
- Vergleich Original ↔ Umwandlung mit eigenen Skripten: Ressourcennamen, Typen, XML-Bäume,
  Bildchunks.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

**Wichtig, Urheberrecht:** AIMP fügt beim Umwandeln **eigene Inhalte** hinzu: Bilder, Layouts,
Sprachdateien, Vorgabewerte (§6). Diese Inhalte sind nicht Teil des alten Skins. JamPlayer darf
sie **nicht** übernehmen, auch nicht als Testdaten. JamPlayer liefert stattdessen eigene,
selbst erstellte Vorgaben (§6.3).

## 1. Kompatibilitätsstufe
AIMP vermerkt in der Wurzel des Schema-Dokuments (`<skin …>`) das Attribut `CompatibilityMode`.
Die Stufe hängt nur vom Ausgangsformat ab (alle 23 Proben eindeutig):

| Ausgangsformat | Kennzeichen | `CompatibilityMode` | Umfang der Umwandlung |
|---|---|---|---|
| ACS2 (`ACSP`) | — | 1 | Layout wird **neu erzeugt** (§7) |
| ACS3 Variante A | enthält `main.ini`, Bilder `MySknImg` | 1 | wie ACS2 (§7) |
| ACS3 Variante B | Bilder `ASEIMG32`, kein `main.ini` | 2 | Dokumente übernommen und angepasst (§3–§5) |
| ACS4 | — | 4 | Dokumente übernommen und angepasst (§3–§5) |
| ACS5 | — | Attribut fehlt | keine |

- Stufe 1 entspricht der AIMP2-Generation, Stufe 2 AIMP3, Stufe 4 AIMP4. Die Zuordnung zu
  Programmversionen ist [UNBESTÄTIGT], passt aber zu `target="350"` bzw. `target="450"` im Schema.
- Ein Leser soll die Stufe im Modell festhalten (`compatibility_mode: Option<u8>`). Fehlt das
  Attribut, gilt der Skin als nativ.
- Das Attribut bleibt in der ACS5-Datei stehen. Ob AIMP es beim Laden auswertet, ist
  [UNBESTÄTIGT]. JamPlayer schreibt es beim Umwandeln mit.

## 2. Ressourcen und Namen
- **Namen ohne Endung:** AIMP entfernt die Dateiendung: `.xml`, `.img`, `.myimg`, `.imgset`,
  `.script`, `.lng`, `.ttf`, `.bmp`. Beispiele: `AIMPMainForm.xml` → `AIMPMainForm`,
  `X.Skin.img` → `X.Skin`, `English.lng` → `English`. Die Schreibweise bleibt erhalten.
- Gleichnamige Ressourcen verschiedener Art (z. B. `AIMPMainForm.xml` und
  `AIMPMainForm.script`) stören sich nicht, weil der ACS5-Index nach `Typ_Name` schlüsselt
  (`skin-container-acs5.md`).
- **Typen:** wie in `skin-container-acs5.md`. Bilder → 1, Bildsätze → 2, XML-Dokumente → 3,
  Schriften → 4, BMP → 5, Sprachdateien → 6, Skripte → 7, `info.txt` (Stufe 1) → 8.
- **Reihenfolge:** In der AIMP-Ausgabe sind die Ressourcen nach Typ aufsteigend sortiert. Innerhalb
  eines Typs ist die Reihenfolge weder alphabetisch noch die des Originals [UNBESTÄTIGT]. Ein
  Leser darf sich auf keine Reihenfolge verlassen. Ein Schreiber sortiert nach Typ und behält
  innerhalb eines Typs die Reihenfolge der Quelle.
- **Verweise:** Werte wie `Skin="X.Skin"` oder `default="English.lng"` werden ebenfalls ohne
  Endung geschrieben. Beobachtet: `localizations default="English.lng"` → `"English"`. Allgemein
  gilt: Ein Verweis wird beim Auflösen zuerst exakt gesucht, dann ohne Endung, beides **ohne**
  Beachtung der Groß-/Kleinschreibung [UNBESTÄTIGT, Vorschlag].

## 3. Dokumente
- **Kodierung:** AIMP schreibt alle Dokumente (Typ 3) als **Text-XML**, UTF-8 mit Kopf
  `<?xml version="1.0" encoding="utf-8"?>`, Zeilenende CR LF, Einrückung mit Tabulatoren. Das
  gilt auch für ACS4-Dokumente, die im Original BXML waren. Bildsätze (Typ 2) bleiben BXML.
- JamPlayer darf ebenso SXML schreiben (`skin-binary-xml.md`). Für die Gegenprobe in AIMP ist
  Text-XML die sichere Wahl, weil sie genau der AIMP-Ausgabe entspricht.
- **Neue Dokumente:** Fehlende Standarddokumente ergänzt AIMP (§6). Beobachtet: `LyricsFrame`,
  `MusicLibraryFrame` (Stufe 2) und alle Formulare bei Stufe 1.
- Skripte (FSXMLBIN), Sprachdateien und BMP bleiben **bytegleich**. Bei ACS3 Variante B kommen
  Sprachdateien hinzu (§6).

## 4. Regeln für Layout-Dokumente (Stufe 2 und 4)
Die Regeln gelten für jedes `item`/`control` in jedem Layout-Dokument. Wo nichts anderes steht,
wurden sie bei Stufe 2 und Stufe 4 gleich beobachtet. Die Zahlen nennen die Vorkommen in den
Proben.

### 4.1 Klassen
| Alte Klasse | Neue Klasse | Zusätzliche Eigenschaft | Vorkommen |
|---|---|---|---|
| `SliderHorizontal` | `Slider`, oder `SeekBar` (siehe unten) | `Orientation = oHorizontal` | 183 |
| `SliderVertical` | `Slider`, oder `SeekBar` (siehe unten) | `Orientation = oVertical` | 230 |
| `ScrollBarHorizontal` | `ScrollBar` | `Orientation = oHorizontal` | 7 |
| `ScrollBarVertical` | `ScrollBar` | `Orientation = oVertical` | 21 |
| `PlaylistTabs` | `TabControl` | Binding, siehe unten | 5 |
| ohne Klasse, `link="PlaylistSearch"` | `SearchEdit` mit `name="QuickSearchEdit"` (v0.3) | Binding, siehe unten | 4 |

- **SeekBar:** Ein Schieberegler wird zu `SeekBar`, wenn eine seiner Binding-Verknüpfungen die
  Quelle `prvPlayerState` hat. In allen 34 Fällen so, kein Gegenbeispiel.
- **PlaylistTabs → TabControl:** In die Bindings wird
  `<link Source="prvPlaylistManager" SourcePin="Action" TargetPin="Action"/>` eingefügt.
- **Schnellsuche (v0.3, nur Stufe 2 beobachtet):** Ein `<control link="PlaylistSearch">` ohne
  `class` erhält `class="SearchEdit"` und `name="QuickSearchEdit"`. Vor die vorhandenen
  Bindings wird `<link Source="Playlist" SourcePin="QuickSearch" TargetPin="Action"/>`
  eingefügt; fehlt `Bindings`, wird es angelegt. Die Eigenschaft `Color` wird nach §4.5
  umgerechnet. Gegenprobe: Ohne diese Regel zeigt AIMP im Suchfeld keinen Platzhaltertext.
- Die neue Eigenschaft `Orientation` wird hinten an `properties` angehängt.
- **v0.4:** Hat ein Element schon die Klasse `ScrollBar`, aber keine `Orientation`, erhält es
  `Orientation = oVertical` (3 Fälle, alle senkrecht). Für `Slider` ist dieser Fall nicht
  beobachtet [UNBESTÄTIGT].

### 4.2 `ClipChildren`
Jedes Layout-Element erhält `ClipChildren = True`, wenn es die Eigenschaft noch nicht hat. Das
betrifft die Klassen `LayoutContainer`, `LayoutTexture`, `LayoutItem`, `LayoutTabbedGroup`,
`LayoutScrollView`, `LayoutSplitView` und `LayoutDockSite`; zusammen 1003 Fälle.
- Eine falsch geschriebene Eigenschaft `ClipChildrens` (1 Fall) wird zu `ClipChildren` mit ihrem
  Wert (`False`).
- **Bedeutung für die Engine:** Alte Skins setzen implizit voraus, dass Kinder an den Grenzen des
  Elternelements abgeschnitten werden. Die Engine muss ab Stufe 2 so zeichnen, auch ohne
  Umwandlung.

### 4.3 `FramesPerState` bei Button und Switch (nur Stufe 2)
ACS3-Skins haben die Eigenschaft nie. AIMP ergänzt sie aus dem Kopf des zugehörigen ASEIMG32-Bildes
(`skin-image-formats.md` §5): n = Anzahl Einzelbilder, Byte 22 und Byte 23.

```
m = (Byte22 == 1) ? Byte23 : n
FramesPerState = 3, wenn m > 3 und m mod 3 = 0 und m mod 4 ≠ 0
FramesPerState = 4 sonst
```
Diese Regel trifft auf alle 296 Fälle zu, z. B.:
- n = 4 → 4; n = 3 → 4; n = 6 → 3; n = 8 → 4
- Byte22 = 1 mit Byte23 = 4 (n = 5) → 4; Byte23 = 8 (n = 9) → 4; Byte23 = 6 (n = 7) → 3

Bei Byte22 = 1 hat das Bild also Byte23 Zustandsbilder und danach weitere Einzelbilder, vermutlich
für das Blinken (`Flashing`) [UNBESTÄTIGT]. Die Regel selbst ist abgeleitet, nicht dokumentiert
[UNBESTÄTIGT als allgemeine Regel]. Bei Stufe 4 übernimmt AIMP einen vorhandenen Wert unverändert
und ergänzt keinen.

### 4.4 Zusatzattribute an `Skin` (nur Stufe 2)
| Klasse | Bild | ergänzte Attribute an `<property name="Skin" …>` | Fälle |
|---|---|---|---|
| `CoverArtDisplay` | 3 Einzelbilder | `CoverFrame="2" MaskFrame="3" MaskMode="1"` | 11 |
| `RunningLine` | 2 Einzelbilder | `CoverFrame="1"` | 8 |
| `VisualDisplay` | 2 Einzelbilder | `CoverFrame="1"` | 6 |

Bedeutung [UNBESTÄTIGT]: Einzelbild 1 ist der Hintergrund. Das Einzelbild mit Nummer
`CoverFrame` (1-basiert) liegt über dem Inhalt, `MaskFrame` begrenzt das Cover als Maske. Bei
anderen Bildanzahlen ist nichts beobachtet; dann wird nichts ergänzt.

Zusätzlich ergänzt AIMP bei Stufe 2 an manchen Elementen ohne `Skin` eine Standardtextur
(`Rating` → `QFIRating`, `TextDisplay` → `QFIFileInfo`, `ScrollBar` → `PlaylistScroll`). Diese
Texturen stammen aus den hinzugefügten AIMP-Inhalten (§6) und werden **nicht** nachgebildet.

### 4.5 Farben
Alte Skins speichern Farben als Delphi-`TColor`: eine Dezimalzahl `0x00BBGGRR`. Neue Skins
speichern ARGB `0xAARRGGBB`.

```
r = c & 0xFF;  g = (c >> 8) & 0xFF;  b = (c >> 16) & 0xFF
neu = (A << 24) | (r << 16) | (g << 8) | b
```
- A = 255, außer bei `Shadow`: Dort ist A der Wert der alten Untereigenschaft `ColorAlpha`, die
  danach entfällt. Belegt mit 155 Fällen à 255 und einem mit 189.
- **Schreibweise:** Bei `Shadow/Color` vorzeichenlos (`4288256409`), bei
  `SpectrumDisplay.Color`/`PeakColor`, `EqualizerDisplay.ColorCurve`/`ColorPreamp` und
  `Resources/BackgroundColor` als vorzeichenbehaftete 32-Bit-Zahl (`-14606047`). Ein Leser muss
  beides annehmen: Wert modulo 2³².
- `Color` des Suchfelds (§4.1) wird ebenso umgerechnet (4 Fälle, v0.3).
- **Sonderwert `clNone`** (v0.3): 536870911 (0x1FFFFFFF) wird zu **0**, also ganz
  durchsichtig (1 Fall). Andere Delphi-Sonderwerte ≥ 0x1F000000 sind nicht beobachtet
  [UNBESTÄTIGT]. Vorschlag: unverändert lassen, mit Warnung.
- Beobachtet an den genannten Eigenschaften (Stufen 2 und 4). Ob weitere Farb-Eigenschaften
  betroffen sind, ist [UNBESTÄTIGT]. Regel für den Leser: Eine Farbe in einem Dokument mit Stufe
  2 oder 4 und ohne gesetztes Alpha-Byte, also Wert < 2²⁴ und nicht negativ, ist `TColor`. Ab
  2²⁴ oder bei negativem Wert gilt ARGB.

### 4.6 Umbenennungen
| Ort | alt | neu | Fälle |
|---|---|---|---|
| Binding-Quelle | `prvSleepTime` | `prvScheduler` (Pins unverändert: `Time`, `Flashing`) | 72 |
| jede Binding-Verknüpfung | `SourcePin="Scrolling"` | `SourcePin="Viewport"`, ohne Bedingung an Quelle oder Klasse (v0.2) | 28 |
| `SpectrumDisplay` | `PeakSegmentation` | `PeakColumnsSegmentation` (Wert gleich) | 22 |
| `SpectrumDisplay` | `PopupMenu` | entfällt, **nur Stufe 2**; bei Stufe 4 bleibt es (140 Fälle) (v0.2) | 22 |
| `LayoutDockSite` | `ControlName = X` | `AllowedForms`, genaue Form siehe unten (v0.2) | 4 |
| Font-`Shadow` | `ColorAlpha` | entfällt, geht in `Color` auf (§4.5) | 155 |

**`AllowedForms` (v0.2):** Aus `<property name="ControlName" value="X"/>` wird
```
<property name="AllowedForms" value="X" default="X">
	<form name="X"/>
</property>
```
Das Kindelement `form` ist nötig. Gegenprobe: Ohne das Kindelement wendet AIMP den Skin zwar an,
die Playlist wird aber nicht in das Hauptfenster eingedockt, sondern erscheint als eigenes
Fenster. `default` nennt vermutlich das Formular, das beim ersten Start angedockt wird
[UNBESTÄTIGT].

### 4.8 Offsets → Content Offsets des Bildes (v0.4, Stufe 2)
Manche alten Elemente geben Innenabstände am Element an. AIMP kopiert diese Werte in die Content
Offsets (`layt` B, `skin-image-formats.md` §4) des zugehörigen Bildes. Die Eigenschaft am
Element bleibt stehen.

| Eigenschaft am Element | Bild | Fälle |
|---|---|---|
| `SkinThumbOffsets` (`ScrollBar`, `ScrollBarVertical`) | das Bild in `SkinThumb` | 3 |
| `ContentOffsets` (`CoverArtDisplay`) | das Bild in `Skin` | 1 |

- Das Format ist `"l,t,r,b"` und entspricht B in derselben Reihenfolge.
- Eigenschaften ohne zugehöriges Bild bleiben unberührt, z. B. `TextOffsets` an `PlaylistTabs`.
- Ist das Bild schon mit B ≠ 0 eingetragen oder nutzen es mehrere Elemente mit
  unterschiedlichen Werten: Es gilt das erste Element in Dokumentreihenfolge, mit Warnung
  [Vorschlag, nicht beobachtet].
- Gegenprobe: Ohne diese Regel zeichnet AIMP den Schieber der Scrollleiste gestreift über die
  ganze Höhe.

### 4.7 Schema-Dokument
Beobachtet bei Stufe 2 und 4:
- Wurzel: `CompatibilityMode` (§1). Bei Stufe 2 außerdem `AllowColoration="1"` und eine leere
  `ID=""`.
- `localizations/@default` ohne Endung (§2).
- **Menü:** `TextureScrollBar` → `TextureListScrollBar`, `TextureScrollBarThumb` →
  `TextureListScrollBarThumb`. Neu hinzu kommen `CornerRadius`, `Borders`, `Glyphs =
  MenuImages`, `TextureScrollBarButtons` sowie bei Stufe 2 `TextureScrollBar` und
  `TextureScrollBarThumb`; ihre Werte sind AIMP-Vorgaben (§6).
- **Listen-Stile (`Style`):** alte Namen → neue Namen:
  - `ColorBorder` → `BorderColor`
  - `ColorContent` → `BackgroundColor`
  - `ColorContentDisabled` → `BackgroundColorDisabled`
  - `ColorText` → `RowColorText`

  Diese Zuordnung ist aus den Namen erschlossen [UNBESTÄTIGT]. Bei `ColorTextDisabled` →
  `RowColorDisabledText` ist sie wahrscheinlich, aber unsicher. Dazu kommen rund 20 neue
  Stil-Eigenschaften (`RowColor*`, `GroupHeader*`, `GridColor`, `SelectionRectColor` …) mit
  AIMP-Vorgaben.
- `StyleFilterBox/StyleButton`: `TextColor*` → `ColorText*` (`Hover`, `Pressed`, `Disabled`).
  `StyleTreeListBackground`, `StyleTreeListCheckBox` und `StyleTreeListContent` werden zu einem
  `StyleTreeList` zusammengefasst [UNBESTÄTIGT: Abbildung im Einzelnen].
- **Listen-Elemente in Layout-Dokumenten (v0.5, beobachtet 2026-12-24):** Dieselbe Umstellung macht
  AIMP auch an den Listen-Elementen der Formulare (beobachtet in `MusicLibraryFrame` von Deep Dark,
  ACS4 → ACS5 durch AIMP in `Profile/Skins/<Name>.acs5`; dort Tabelle und Gruppierungsbaum, je zweimal):
  1. Die alte Gruppe `Style` (mit `ColorBorder`, `ColorContent`, `ColorContentDisabled`, `ColorText`,
     `ColorTextDisabled`) wird in **`_`** umbenannt und bleibt unverändert stehen (ohne Wirkung).
  2. Die alte Gruppe **`StyleContent` wird zu `Style`**.
  3. Am Ende dieser neuen `Style`-Gruppe werden angefügt, mit den Werten aus der alten Gruppe (Wert
     oder `ID` unverändert übernommen): `BorderColor` ← `ColorBorder`, `BackgroundColor` ←
     `ColorContent`, `BackgroundColorDisabled` ← `ColorContentDisabled`, `RowColorText` ← `ColorText`,
     `RowColorDisabledText` ← `ColorTextDisabled` (damit auch die Zuordnung oben bestätigt).
  4. In `StyleFilterBox`: `StyleButton/TextColor*` → `ColorText*`; `StyleTreeListBackground` und
     `StyleTreeListCheckBox` werden zu `_`; **`StyleTreeListContent` wird zu `StyleTreeList`**, an
     dessen Ende kommen `BorderColor`, `BackgroundColor`, `BackgroundColorDisabled`, `RowColorText`,
     `RowColorDisabledText` (Werte aus `StyleTreeListBackground` bzw. dessen Farbgruppe) und
     `CheckMark` (Verweis auf die Textur aus `StyleTreeListCheckBox`).
  - Folge ohne diese Regel (JamPlayer 0.11-Stand, BUG-058): Spaltenköpfe der Bibliothek klein und
    schwarz, Gruppierungsliste mit hellem Balken; AIMP zeigt helle Köpfe in Schriftgröße 17 auf dunklem
    Grund.
  - Prüfung: `--write-acs5` von Deep Dark ergibt danach für `MusicLibraryFrame` dieselbe Struktur wie
    die Datei von AIMP (Vergleich als Text-XML, Einrückung ignoriert).
- **`misc` (v0.2):** Hat das Schema keinen Abschnitt `misc`, ergänzt AIMP am Ende von
  `properties` (bei allen 11 Proben der Stufen 2 und 4):
  ```
  <misc>
  	<property name="FloatArrow" value="FloatArrow"/>
  	<property name="FloatArrowVert" value="FloatArrowVert"/>
  	<property name="TrayIcons" value="TrayIcons"/>
  </misc>
  ```
  JamPlayer schreibt nur die Einträge, deren Ressource im Skin vorhanden ist (Vergleich ohne
  Endung und ohne Groß-/Kleinschreibung; `trayicons.bmp` zählt). AIMP schreibt alle drei, auch
  wenn ein Bild fehlt (Snow Pie ohne `FloatArrowVert`); dann greift ein AIMP-eigenes Bild (§6).
- Stufe 2: Formulare erhalten `RegisterInMenu = True`. `Placement` erhält
  `PreventExceedScreenEdges="1"`. Playlist-`Resources`: `Skin` → `Background`, `SkinMarks` →
  `ItemMarks`, `SkinSwitches` → `ItemSwitches`, dazu Farb- und Schriftlisten. Neu sind die
  Formulare `LyricsFrame` und `MusicLibraryFrame` (`master="AIMPMainForm"`) sowie Provider für die
  Medienbibliothek. Diese Teile gehören zu den Ergänzungen nach §6.

## 5. Bilder
- ASEIMG32 und MySknImg werden zu ACLIMG32 nach `skin-image-formats.md` §6 (v1.4, v0.3):
  - `draw` = (1, Byte 44)
  - `layt` C = 0
- **Beobachtung an der AIMP-Ausgabe** (alle Stufen): AIMP schreibt keinen `XDPI`-Chunk, packt die
  Pixel meist in `bitz` und ersetzt `fram` durch einen Chunk `ifam`:
  `u8 A, u32 n, dann n × (u32 X, u32 Y)`.
  - Pro Einzelbild steht ein Code für den Inhalt: 0 = ganz durchsichtig oder leer, 1 = teilweise
    durchsichtig, 2 = deckend. Ist das Einzelbild einfarbig, steht dort stattdessen die Farbe als
    ARGB.
  - Für 567 von 640 Einzelbildern stimmen X und Y mit diesem Code für das ganze Einzelbild
    überein. Den Rest erklärt das Modell nicht vollständig. Vermutlich gilt Y für den Bereich
    innerhalb der Ränder [UNBESTÄTIGT].
  - Laut Blog ersetzt AIMP einfarbige Texturen durch eine Farbe; `ifam` ist dafür wahrscheinlich
    ein vorberechneter Zwischenspeicher.
- **Für JamPlayer:** `ifam` lesen und beim Neuschreiben bytegleich erhalten. Beim Umwandeln
  weiterhin `fram`/`XDPI` schreiben: AIMP lädt ACS5-Dateien mit `fram` nachweislich (Gegenprobe
  mit Pandemic, Protokoll 2026-12-12). Die Engine berechnet Deckkraft und Einfarbigkeit bei Bedarf
  selbst. `ifam` dient nur als Hinweis und ist nie Voraussetzung.
- Bilder von AIMP-Ergänzungen (§6) gibt es in JamPlayer nicht.

## 6. Ergänzungen durch AIMP (nicht nachbilden)
### 6.1 Beobachtet
- **Stufe 2:** Etwa 100 Bilder kommen hinzu: `MLGroupingTree.*`, `MLTable.*`, `clf*` (Medienbibliothek),
  `MenuImages`. Dazu die Dokumente `LyricsFrame` und `MusicLibraryFrame` und die Sprachdateien
  `English`, `Italian`, `Polish` und `Russian`. Es sind bei allen vier Proben dieselben
  Ressourcen.
- **Stufe 4:** Stil-Vorgaben im Schema (§4.7). Dazu bei Skins ohne diese Bereiche `LyricsFrame`,
  `MusicLibraryFrame` usw. (3 bzw. 2 Fälle).
- **Stufe 1:** alle Formulare (§7).

### 6.2 Regel
Diese Inhalte sind AIMP-eigene Gestaltung. Sie dürfen weder in das Repo noch in eine von JamPlayer
geschriebene Datei gelangen (PROCESS.md, CLAUDE.md). Auch Namen und Werte der Vorgaben (z. B.
Farben, `GroupDetailsWidth = 132`) übernimmt JamPlayer nicht als Daten. Die Namen der Eigenschaften
sind Teil des Objektmodells und erlaubt.

### 6.3 Vorgabe für JamPlayer
- **Engine:** Fehlt einem Skin ein Bereich, also Formular, Stil oder Textur, verwendet die Engine
  eine **eigene Vorgabe-Gestaltung** von JamPlayer. Sie liegt als eigener Skin-Teil unter
  `assets/` (Phase 5) und wird zur Laufzeit ergänzt, nicht in die Datei geschrieben.
- **`--write-acs5`:** Schreibt nur Inhalte des Quell-Skins, umgewandelt nach §2–§5. Fehlende
  Bereiche bleiben weg. Ob AIMP eine solche Datei vollständig anwendet, ist [UNBESTÄTIGT]; die
  Gegenprobe steht aus (Testfall 5).

## 7. Stufe 1 (ACS2 und ACS3 Variante A)
- AIMP erzeugt für diese Skins **alle** Layout-Dokumente neu: `AIMPMainForm`, `PlaylistFrame`,
  `EqualizerFrame`, `QFI`, `DropWheel`, `TrayControl*`, `Schema`.
- Wurzel ist `<item class="Item">` statt `<layout>`. Grundlage sind offenbar die alten
  Beschreibungen in `main.ini`, `*.xml` (`MainLayout`, `MainFrame`, `EqFrame` …) und die Bilder.
- `MainLayout` und `PlaylistLayout` bleiben als Dokumente erhalten. `info.txt` wird zur Ressource
  Typ 8 `info`. `menu.bmp`, `trayicons.bmp` und `preview.bmp` bleiben BMP (Typ 5). `imglist.bmp`
  geht in `MenuImages` auf.
- **Offen:** Die Erzeugungsregeln für Stufe 1 sind ein eigenes, großes Thema. Folge-Spec:
  `skin-legacy-aimp2.md`, Quelle `main.ini` und die erzeugten Dokumente als Daten. Bis dahin
  gilt: Die Engine lädt Stufe-1-Skins nicht und meldet „Skin der AIMP2-Generation, noch nicht
  unterstützt“. `--write-acs5` lehnt sie mit derselben Meldung ab (Exit-Code 3).

## 7a. Antworten auf Rückfragen 22–27 (v0.2)
- **22:** siehe §4.6. Jede Verknüpfung mit `SourcePin="Scrolling"` wird umbenannt. In keiner
  AIMP-Ausgabe kommt `Scrolling` noch vor.
- **23:** siehe §4.6, `AllowedForms` mit `default` und Kindelement `form`.
- **24:** Die Übergangslösung gilt. Bildsätze bleiben unverändert.
- **25:** Die Übergangslösung gilt. `RegisterInMenu` und `PreventExceedScreenEdges` sind
  Vorgaben nach §6.2 und werden nicht ergänzt. `AllowColoration` und `ID=""` werden nur ergänzt,
  wenn sie fehlen.
- **26:** Die Übergangslösung gilt.
- **27:** `.ini` und `.txt` kommen in Stufe 2/4 nicht vor, in den Proben nur bei Stufe 1.
  Weglassen mit Warnung bleibt die Regel. BMP wird in allen Stufen Typ 5.

## 7d. Gegenprobe v0.3 und Rückfragen 28/29 (v0.4)
- **Obsidian AIO:** Die Pfeile der Tab-Liste und der Platzhalter der Schnellsuche stimmen jetzt
  mit der AIMP-Umwandlung überein. Es bleibt nur die gestreifte Scrollleiste, Ursache §4.8 und
  die fehlende `Orientation` (§4.1).
- **28:** Vorzeichenbehaftet ist richtig. AIMP schreibt die Farbe des Suchfelds so
  (`-14606047`).
- **29:** `Draw::for_new_image` bleibt für neu erzeugte Bilder (Skin-Editor, Phase 9). Bei
  Umwandlungen wird es nicht verwendet.

## 7c. Gegenprobe v0.2 (2026-12-12)
- **EuphoriaLux_NY (ACS4):** Das Fenster wird mit eingedockter Playlist dargestellt (380×406).
  Das Bildschirmfoto gleicht dem der AIMP-eigenen Umwandlung.
- **Obsidian AIO (ACS3 B):** Wird angewendet und vollständig dargestellt. Im Pixelvergleich mit
  der AIMP-eigenen Umwandlung weichen nur drei Stellen ab:
  1. Die Scrollleiste der Playlist ist gestreift (Kachelmodus, §5).
  2. Die Pfeile der Tab-Liste fehlen, vermutlich ebenfalls wegen §5 [UNBESTÄTIGT].
  3. Im Suchfeld fehlt der Platzhaltertext (§4.1).
  
  Alle drei sind in v0.3 geregelt.

## 7b. Gegenprobe v0.1 (2026-12-12)
- `--write-acs5` mit EuphoriaLux_NY (ACS4) und Umwandlung nach v0.1: AIMP wendet den Skin ohne
  Fehlermeldung an. Das Hauptfenster stimmt im Bildschirmfoto mit der AIMP-eigenen Umwandlung
  überein.
- Abweichung: Die Playlist erscheint als eigenes Fenster statt eingedockt. Ursache ist
  `AllowedForms` (§4.6).
- Vergleich der Dokumente mit der AIMP-Umwandlung: Es bleiben nur die Punkte, die v0.2 regelt,
  dazu die ausdrücklich nicht übernommenen Vorgaben (§6) und die [UNBESTÄTIGT]-Listen-Stile.

## 8. Offene Punkte
- §1 Wirkung von `CompatibilityMode` auf das Zeichnen, außer `ClipChildren` (§4.2).
- §4.3 Bedeutung von ASEIMG32 Byte 22/23 (Blinkbilder?) und Fälle mit m ∉ {3,4,5,6,8,9}.
- §4.4 Weitere Bildanzahlen bei `CoverArtDisplay`.
- §4.5 Vollständige Liste der Farb-Eigenschaften.
- §4.7 Vollständige Abbildung der Listen- und Filter-Stile.
- §5 Regel für `ifam` X ≠ Y.
- §7 Stufe 1 insgesamt.

## Testfälle
1. **Namen:** Ein synthetischer ACS4 mit `A.xml`, `A.script`, `B.Skin.img` und `English.lng` wird
   umgewandelt zu `3_A`, `7_A`, `1_B.Skin` und `6_English`, mit Typen nach Typ sortiert. Ein
   Verweis `Skin="B.Skin.img"` löst sich auf.
2. **Klassen und ClipChildren:** Synthetische Layouts mit jedem Fall aus §4.1/§4.2, darunter ein
   `SliderHorizontal` mit `prvPlayerState`-Link → `SeekBar` und ein vorhandenes
   `ClipChildren=False`, das erhalten bleibt.
3. **FramesPerState:** ASEIMG32-Köpfe mit (n, Byte22, Byte23) = (4,0,0)→4, (3,0,0)→4, (6,0,0)→3,
   (8,0,0)→4, (5,1,4)→4, (9,1,8)→4, (7,1,6)→3.
4. **Farben:** `TColor` 6202623 → `-23458`; 0 → `-16777216`; Shadow 16119285 mit `ColorAlpha=189`
   → `3187013109`; ein bereits ARGB-Wert bleibt unverändert.
5. **Gegenprobe (Spec-Team, Referenzumgebung):** `--write-acs5` aus je einem ACS3-B- und einem
   ACS4-Skin der Stichprobe erzeugen, in AIMP anwenden, Fehlermeldung bzw. Darstellung
   festhalten. Ergebnis ins Protokoll.
6. **Stufe 1:** ACS2- oder ACS3-A-Datei → Meldung aus §7, kein Absturz, Exit-Code 3.
7. **Bytegleichheit:** Skripte, Sprachdateien und BMP sind nach der Umwandlung unverändert.
