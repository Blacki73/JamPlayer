# Spec: Textausgabe (Schriften, Beschriftungen, Textanzeigen)

**Zweck:** Wie die Skin-Engine Text zeichnet: woher der Text kommt, welche Schrift in welcher
Größe gilt, wo der Text im Element liegt, wie er gerastert wird und wie er im Bildvergleich
geprüft wird.

**Stand:** 2026-12-17 · Spec-Team · Version 0.21 (v0.21: §5 Ein-Zeichen-Beschriftungen nie kürzen (Abweichung von Wine); v0.20: §3 MS Sans Serif → Liberation Sans, beobachtet; Entwurf; v0.19: §6 Schriften ohne Instruktionen am Raster; v0.18: §3 fehlendes Zeichen, §5 Kürzung von Button-Beschriftungen mit Schatten; v0.17: §6 Hinting-Ziel je Element; v0.16: §2/§2.2 Vorgabeschrift Liberation Sans nach `gasp`; v0.15: §2.2 fette Vorgabeschrift; v0.14: §4 Zeilenmaße bei ppem; v0.2: §7 Toleranzen je Kante; v0.3: §7 Hintergrund aus `--no-text`; v0.4: §2.1 Kurzform, §2.2; v0.5: §6 eingebettete Bitmaps, §7 `bitmap`; v0.6: §6 Ausrichtung mit Schatten; v0.7: §1.2 Ruhewerte gebundener Textanzeigen; v0.8: §5.1 Textmaß und Beschnitt, §1.2 Ergänzungen; v0.9: §4 ppem bei positiver Höhe, §5.1 Schatten; v0.10: §1.2 prvScheduler; v0.11: §1.2 MLTable; v0.12: §1.2 MLTable.ContentInfo; v0.13: §6 Konturen mit ppem)

## Quellen
- Hilfe des AIMP Skin Editors 5.40 (öffentliche Dokumentation, PROCESS.md Regel 4), sinngemäß:
  `controls_text` (TextDisplay), `controls_button` (Caption, Alignment), `font` (eingebettete
  Schriften), `ResourceRepository` (Schrift-Verweise), `custom_localizations`, `prvLocalization`.
- Skin-Dateien als Daten (Katalog-Skins, lokal).
- Beobachtung in AIMP 5.40 unter Wine (Referenzumgebung, 96 DPI), mit eigenen Testskins
  `JAMTEST-Text1` (12 Textzeilen in bekannten Schriften und Höhen) und `JAMTEST-Text2`
  (Kurzform der Schriftangabe) mit Referenzfotos.
- Schriftdateien der Referenzumgebung (Tabellen `head`, `OS/2`, `hhea`): Metriken sind Daten.
- Kein Programmcode von AIMP, keine Binäranalyse.

## 1. Texte im Ruhezustand
- **`Button.Caption`:** wörtlicher Text oder Makro `@Lng:N;` (§1.1). Leer → kein Text.
- **`TextDisplay.Template`** (und `TextDisplayEx`): Vorlage nach `skin-templates.md`. Werte der
  Provider im Ruhezustand nach `skin-data-providers.md` §10.
  - Ruhewerte der Vorlagen-Makros: §1.2 (v0.7). Ab v0.7 werden `TextDisplay` und
    `TextDisplayEx` im Bildvergleich nicht mehr als Klasse maskiert; ihr Text wird nach §7
    geprüft.
  - Wörtliche Vorlagen ohne Makro (z. B. `Kbps`) werden schon gezeichnet. Beobachtet: Eine
    Vorlage `HHxgp|ÄW` erscheint in AIMP genau so.
- Weitere Texte (Platzhalter von Suchfeldern, Playlist-Inhalt, Registerkarten) folgen später.
  Bis dahin sind sie maskiert.

### 1.2 Ruhewerte gebundener Textanzeigen (v0.7)
Beobachtet mit dem Testskin `JAMTEST-TD` (22 Textanzeigen, Tahoma −11 weiß) in AIMP 5.40, Sprache
`english`, leere Playlist, nichts geladen. Der Text ergibt sich aus Bindung (`DisplayValue`) und
`Template`:

| Bindung (Quelle.Pin) | Vorlage | angezeigter Text |
|---|---|---|
| `prvPlayingFileInfo.FileInfo`, `prvQFI.FileInfo` | jede, auch mit wörtlichem Text (`T=[%T] …`, `v=[%v]`) oder ohne | leer |
| `prvQFI.FileName` | ohne | leer |
| `prvPlayerState.TrackPosition`, `.TrackDuration`, `.TrackPositionRemaining` | ohne | `00:00:00` |
| `prvPlayerState.TrackPosition` | `%time(HMS;:;Z)` | `0:00` (mit wörtlichem Text davor und danach: dieser bleibt) |
| `prvPlayerState.TrackPosition` | `pv=[%v]` | `pv=[00:00:00]` |
| `prvEqualizer.Preset` | ohne | `User defined preset` |
| `prvPlaylistManager.ActivePlaylistName` | ohne | `Default` |
| `prvSleepTime.Time`, `prvMusicLibraryManager.BackgroundTask`, `prvScheduler.DisplayValue` | ohne | leer |
| keine Bindung | Vorlage mit Makros (`X=[%T] [%v]`) | leer |
| keine Bindung | Vorlage ohne Makro (`Kbps`) | die Vorlage (§1) |
| `Playlist.Count` | ohne | `0` (Katalog-Fotos: Obsidian, EuphoriaLux, GPM) |
| `Playlist.Duration` | ohne | `00:00:00:00` (Katalog-Fotos) |
| `Playlist.Size` | ohne | `0 B` (Katalog-Fotos) |
| `MLTable.Count`, `.Duration`, `.Size` (v0.11) | ohne | `0`, `00:00:00:00`, `0 B` wie `Playlist.…`; beobachtet über `StringOperatorConcatenator` `%TextValue1 / %TextValue2 / %TextValue3` → `0 / 00:00:00:00 / 0 B` (Bliss 4K, M5) |

Ergänzungen (v0.8, aus Katalogfotos):
- Gebundene Anzeige, deren Vorlage **kein Makro** enthält (nach Ersetzen von `@Lng:N;`): die
  Vorlage wird angezeigt, auch wenn die Quelle keinen Wert liefert. Beobachtet: WMP11 und
  WMP11Beta, `TextLabel3` an `prvPlayingFileInfo.FileInfo` mit `@Lng:17;` → „AIMP PLAYER“.
- `Playlist.ContentInfo` ohne Vorlage → `0 / 00:00:00:00 / 0 B` (Pandemic, Fantasy, Bliss 4K).
- (v0.12) `MLTable.ContentInfo` ohne Vorlage → ebenso `0 / 00:00:00:00 / 0 B` (Bliss 4K, `mltTableInfo`).
- `prvScheduler.Time` → `00:00:00`, auch in ACS5 (`JAMTEST-TS`, v0.10). `prvSleepTime.Time`
  bleibt in ACS5 leer. Gilly (ACS3) zeigt `00:00:00`, weil die Umwandlung `prvSleepTime` in
  `prvScheduler` umbenennt (`skin-migration.md` §4.6). Eine Sonderregel je Format ist damit
  nicht nötig.

Regeln daraus:
- Liefert die Quelle **keinen Wert** (Dateiinfo ohne Datei, Einschlafzeit aus), ist die Anzeige
  leer, wenn die Vorlage ein Makro enthält; der wörtliche Text drumherum entfällt dann ebenfalls.
- Zeitwerte liefern 0. Ohne Vorlage und für `%v` lautet die Form `HH:MM:SS`; `%time` nach
  `skin-templates.md` §4 (`HMS` mit `Z` → `0:00`).
- Ohne Vorlage wird `%v` angezeigt.
- Andere Quellen ohne Eintrag hier: leer [UNBESTÄTIGT].
- `TimeDisplay` zeichnet Ziffern aus Bildern; ohne `Skin` erscheint nichts. Seine Regeln stehen
  in `skin-displays.md` (ebenso `DigitsDisplay` und `RunningLine`).

### 1.1 Lokalisierte Texte `@Lng:N;`
- Laut Hilfe (`custom_localizations`, sinngemäß): N ist die Zeilennummer in der
  Sprachtabelle des Skins. Die Tabelle wird nach der Sprache des Players gewählt; ihr Name
  entspricht dem Dateinamen der Sprachdatei des Players ohne Endung, Groß- und Kleinschreibung
  egal.
- Fehlt diese Sprache im Skin, gilt `localizations/@default` aus dem Schema.
- **Daten:** Die Tabellen sind Ressourcen vom Typ 6 (`skin-container-acs5.md`): UTF-16LE mit
  BOM, INI-artig, Abschnitt `[SkinCustoms]`, Zeilen `N=Text`.
  - Beispiel: `1=MENU`, `2=Music Library`.
  - Die Liste der Sprachen steht im Schema unter `<localizations default="English">` mit
    `<item>Name</item>`.
- JamPlayer: Spracheinstellung des Players, Vorgabe `english`. Die Referenzumgebung nutzt
  `LangFile=english.lng`. Ein Skin mit Tabelle `English` liefert für `@Lng:1;` also `MENU`
  (beobachtet).
- Unbekanntes N oder fehlende Tabelle: Das Makro wird durch leeren Text ersetzt [UNBESTÄTIGT].
- Text außerhalb des Makros bleibt stehen, mehrere Makros in einem Feld sind erlaubt
  [UNBESTÄTIGT].

## 2. Schriftangabe am Element
- `TextDisplay`: Eigenschaft `Font`. `Button`: Eigenschaft `Fonts` mit den Zuständen
  `Normal`, `Hot`, `Pressed`, `Disabled`. Jeder Zustand ist eine Schriftangabe.
- Auflösung (Verweis `ID`, Überschreiben von Unterwerten): `skin-resources.md` §5.
- Im Ruhezustand gilt `Normal`, bei einem nicht verfügbaren Element `Disabled`. Fehlt der
  Zustand, gilt `Normal` [UNBESTÄTIGT].
- Fehlt nach der Auflösung der Name: `Liberation Sans` (§2.2, v0.16). Fehlt die Höhe: −11.

### 2.1 Kurzform `Font="Name,Farbe,Höhe,Stil"` (v0.4)
- Vorkommen: ältere Skins (ACS3/ACS4) und daraus umgewandelte, z. B. `Tahoma,5855577,13,2`.
  Die Kurzform steht als Wert der Eigenschaft `Font` (bzw. eines `Fonts`-Zustands) statt
  Unterwerten. Sie ersetzt Übergangslösung 60(i).
- Vier durch Komma getrennte Felder, beobachtet mit `JAMTEST-Text2` (12 Zeilen):

| Feld | Bedeutung | Beobachtung |
|---|---|---|
| Name | Familienname, Suche nach §3 | – |
| Farbe | Ganzzahl im Windows-Format 0x00BBGGRR, deckend | 255 → Rot, 65280 → Grün, 16711680 → Blau |
| Höhe | wie `Height` (§4) | 20 und −20 ergeben dieselbe Tinte wie in der Langform |
| Stil | Bitmenge: 1 = kursiv, 2 = fett, 4 = unterstrichen, 8 = durchgestrichen | 2 → Tinte 111 breit wie `fsBold`, 1 → schräg |

- **Systemfarben:** Werte mit gesetztem höchstem Byte 0xFF (negativ, z. B. −16777208 =
  0xFF000008) sind Windows-Systemfarben; das unterste Byte ist der Index.
  - Index 8 (Fenstertext) ergibt Schwarz (beobachtet: 1,1,1 auf Grau).
  - Andere Indizes: Schwarz [UNBESTÄTIGT].
- **Attribut `ShadowColor`** am selben Element (Farbe im selben Format): Schatten mit
  Size 1 nach rechts unten, Blur 0.
  - Beobachtet (Tahoma −20, Weiß, Schatten Rot): Der Schatten liegt um (+1, +1) versetzt
    unter dem Text.
  - Der Text selbst liegt dabei 1 Pixel höher als ohne Schatten (Tinte y 7…28 statt 8…29),
    waagerecht unverändert. Erklärung: Ausrichtung des Blocks aus Text und Schatten (§6, v0.6).
  - Fehlt `ShadowColor`, gibt es keinen Schatten. `ShadowColor="0"` ist ein schwarzer Schatten.
- Weitere Felder nach dem vierten werden ignoriert [UNBESTÄTIGT]. Weniger als vier Felder:
  fehlende gelten als fehlend nach §2.

### 2.2 Schriftangabe ohne Name oder Höhe (v0.4, v0.16 neu gefasst)
- **Regel (v0.16):** Fehlt nach der Auflösung der Name, gilt **Liberation Sans** im verlangten
  Stil (fett → `Liberation Sans Bold`, kursiv → `Italic`, beides → `Bold Italic`). Fehlt die
  Höhe, gilt −11 (ppem 11). Gezeichnet wird die Kontur bei ppem nach §4/§6; die Glättung folgt
  der `gasp`-Tabelle der Schrift wie bei jeder Kontur (§6). Eine erzwungene Glättung gibt es
  nicht.
  - Ersetzt „Tahoma −11“ (v0.4) und die Sonderregel „fett ohne Name, immer geglättet“ (v0.15).
    Liberation Sans ppem 11 einfarbig hat zufällig dieselbe Tinte wie Tahoma −11 aus den
    Bitmaps (51×12 für `HHxgp|ÄW`); die Pixel unterscheiden sich (§6, 101 bzw. 183 Pixel).
  - `gasp` in `fonts-liberation`: Regular und Italic ppem ≤ 8 Graustufen, 9…17 einfarbig, ab 18
    geglättet. Bold ppem ≤ 8 Graustufen, 9…10 einfarbig, ab 11 geglättet. Daher erscheint fett
    ohne Name bei ppem 11 geglättet.
- **Beobachtet** (`JAMTEST-FC5`, nur `Height`, weißer Grund, `HHxgp|ÄW`, Tintenbreite;
  in Klammern: ppem nach §4 und Summe der einfarbig gehinteten Vorschübe von Liberation Sans):

| Height | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 18 | 20 | 24 | −9 | −11 | −12 | −14 | −16 | −20 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Tinte | 39 | 46 | 49 | 51 | 56 | 56 | 63 | 64 | 75 | 88 | 103 | 46 | 51 | 56 | 64 | 75 | 96 |
| ppem | 8 | 9 | 10 | 11 | 12 | 12 | 13 | 14 | 16 | 18 | 21 | 9 | 11 | 12 | 14 | 16 | 20 |
| Vorschübe | 39 | 47 | 50 | 52 | 58 | 58 | 64 | 65 | 76 | 89 | 104 | 47 | 52 | 58 | 65 | 76 | 97 |

  - Graustufen bei Height 9 (ppem 8) und ab Height 20 (ppem 18), sonst einfarbig: wie `gasp`.
  - Explizit `Tahoma` Height 20 ergibt dagegen 78 (Bitmap-Strike 16).
- Weitere Belege: `Style` = `fsBold` ohne Name, Tinte 58 (Vorschübe 57); WMP8 `AIMP Player`
  fett ohne Name, Tinte 63 (Vorschübe 62). Tahoma fett ergäbe 60 bzw. 70.
- Farbe fehlt: Schwarz (beobachtet `JAMTEST-FC3` auf weißem Grund).

## 3. Schriftsuche
Reihenfolge, Familienname ohne Groß- und Kleinschreibung:
1. **Im Skin eingebettete Schriften:** Ressourcen vom Typ 4, TrueType oder OpenType. Der
   Familienname kommt aus der `name`-Tabelle der Schrift (ID 16, sonst ID 1), nicht aus dem
   Ressourcennamen.
   - Laut Hilfe (`font`) sollen eingebettete Schriften den Stil auch dort erhalten, wo die
     Schrift nicht installiert ist.
2. **Installierte Schriften** des Systems (unter Linux über fontconfig).
3. **Ersatz:** feste Tabelle, dann eine Rückfallschrift.

| Familie im Skin | Ersatz | Beleg |
|---|---|---|
| `Tahoma` | Tahoma aus `fonts-wine` (LGPL) | Referenzumgebung |
| alle übrigen, z. B. `Segoe UI`, `Arial`, `Calibri`, `Verdana`, `MS Sans Serif`, `Microsoft Sans Serif` | `Liberation Sans` | beobachtet (v0.20, Testskin `JAMTEST-FS`): `Segoe UI`, `Arial`, `Calibri`, `Verdana` bei −11 pixelgleich mit `Liberation Sans`; `MS Sans Serif` und `Microsoft Sans Serif` bei −13 pixelgleich mit `Calibri` −13, also **nicht** die Wine-Schrift `ms_sans_serif.ttf` (v0.19 und früher: falsch) |

- Die Ersatztabelle bildet nach, was AIMP in der Referenzumgebung zeichnet. Die
  Referenzumgebung enthält genau `fonts-dejavu-core`, `fonts-liberation` und `fonts-wine`.
  Die Wine-Schriften liegen zusätzlich im Fonts-Ordner des Präfixes, sonst ersetzt Wine
  `Tahoma` durch `Liberation Sans` (beobachtet).
- JamPlayer-Pakete bringen dieselben Schriften mit: .deb über Abhängigkeiten, AppImage
  gebündelt.
- **Fett:** Gibt es einen fetten Schnitt der Familie (z. B. `tahomabd.ttf`), wird er benutzt,
  sonst künstlich verbreitert [UNBESTÄTIGT]. Kursiv sinngemäß.
- **Fehlendes Zeichen (v0.18, beobachtet; ersetzt „nichts zeichnen“):** Fehlt der gewählten
  Schrift ein Zeichen, wird ihre Ersatzglyphe (Glyphe 0, `.notdef`) gezeichnet, meist ein
  Kästchen. Für **Symbolschriften** gibt es **keinen** Rückgriff auf andere Schriften.
- **Ersatzschrift (v0.24, Antwort 537):** Bei Textschriften (nicht Symbolschriften) werden
  Zeichenfolgen ohne Glyphe in der gewählten Schrift **je Zeichen** in einer Systemschrift
  gesetzt, die sie hat (bevorzugt DejaVu Sans, Liberation Sans, Noto Sans, Noto Sans Symbols);
  Größe und Grundlinie wie die gewählte Schrift, der übrige Text bleibt in der gewählten Schrift.
  Hat keine Schrift das Zeichen, `.notdef` der gewählten Schrift. Symbolschrift = Schrift mit
  Symbol-Zeichensatz oder ohne Glyphen für `A`–`Z` [UNBESTÄTIGT als Kriterium; entspricht der
  Windows-Schriftverknüpfung, die Symbolschriften ausnimmt].
  - Beobachtet mit `JAMTEST-SF` (Kopie von M5 mit eigenem Hauptfenster): Textanzeige mit
    `Segoe Fluent Icons` und Text `A…B` zeigt für `A` und `B` Kästchen. Mit `Segoe UI` zeigt
    sie für Zeichen des privaten Bereichs Kästchen.
  - Das Textmaß (§5.1) nutzt dann den Vorschub der Ersatzglyphe.

## 4. Größe
Die Bedeutung von `Height` entspricht der Höhenangabe einer Windows-Schrift (beobachtet,
Tabelle unten):
- `Height` < 0: Die **Geviertgröße** (em) ist |Height| Pixel.
- `Height` > 0: Die **Zellenhöhe** ist Height Pixel. Daraus folgt
  em = Height · unitsPerEm / (usWinAscent + usWinDescent), mit Werten aus `head` und `OS/2`.
- `Height` = 0: Vorgabe wie §2 [UNBESTÄTIGT].
- **Ganzzahlige Pixelgröße ppem (v0.9):** bei `Height` < 0 ist ppem = |Height|. Bei `Height` > 0
  ist ppem die **größte** ganze Zahl p mit round(p · (usWinAscent + usWinDescent) / unitsPerEm)
  ≤ Height. ppem gilt für die Wahl des Bitmap-Strikes (§6) und für das Textmaß (§5.1).
  - Beobachtet (`JAMTEST-TP`, Tahoma und Tahoma Bold, Height 9 bis 24, jeweils pixelgleich mit
    dem Strike): Height 10→8, 11→9, 12→10, 13→11, 14→12, 15→12, 16→13, 17→14 (kein Strike,
    ungeglättete Kontur), 18→15, 19→16, 20→16; Height 9→7 (kein Strike). Ab Height 21 erscheint
    geglättete Kontur.
  - Weder Abrunden noch Runden von em erklärt alle Werte (em 9,94 → 10, aber em 16,57 → 16).
- **Abmessungen der Zeile (v0.14, ersetzt em durch ppem):** Skalierung s = ppem / unitsPerEm,
  Aufstieg a = round(usWinAscent · s), Abstieg d = round(usWinDescent · s), Zeilenhöhe
  h = a + d. Das gilt überall, wo h gebraucht wird: senkrechte Ausrichtung (§5), Zeilenhöhe von
  Listen, Indexzellen, Spaltenköpfe (`skin-list-controls.md`).
  - Beobachtet: M5, `Segoe UI` Height 13 aus der im Skin eingebetteten Schrift `segoeui`
    (unitsPerEm 2048, usWinAscent 2210, usWinDescent 514; ppem 10, em 9,77). Listenzeilen sind
    32 bzw. 34 hoch bei Abständen 9+9 bzw. 10+10, also h = 14 = 11 + 3. Mit em wäre
    h = 11 + 2 = 13.
  - Für Tahoma ändert sich gegenüber em nur bei einzelnen Größen etwas. Die Zeile „Height 20“
    der Tabelle unten (Tinte bis y 28, nach em erwartet bis 30) passt zu ppem 16: h = 16 + 3.
  - Bei Liberation Sans weichen ppem und em für Height 8, 13, 18, 24, 29 voneinander ab.
- Bei DPI ≠ 96 wird mit DPI/96 skaliert [UNBESTÄTIGT].

**Beobachtet** (Tahoma aus `fonts-wine`: unitsPerEm 2048, usWinAscent 2049, usWinDescent 423;
Text `HHxgp|ÄW` in einem 40 Pixel hohen Feld, senkrecht mittig):

| Height | em | Hüllrechteck der Tinte (y, Höhe) | erwartet nach §4/§5 |
|---|---|---|---|
| −20 | 20 | 10, 22 | Grundlinie 28, Unterlänge bis 32 |
| 20 | 16,6 | 11, 18 | Grundlinie 26,6, Unterlänge bis 30 |
| 15 | 12,4 | 14, 13 | – |
| −11 | 11 | 14, 12 | – |

## 5. Lage im Element
- **Textrechteck:** das Elementrechteck abzüglich der „Content Offsets“ der Skin-Textur. Das
  sind die Ränder B in `layt` (`skin-image-formats.md` §4.2) des gezeichneten Einzelbilds.
  - Ohne Textur ist es das Elementrechteck.
  - Laut Hilfe (`controls_button`, sinngemäß): Die Lage der Beschriftung wird aus den Content
    Offsets der Textur berechnet.
- **Zeile:** Text wird einzeilig gesetzt. Die Zeilenbox ist h hoch, die Grundlinie liegt a
  unter ihrer Oberkante.
- **Waagerecht** (`Alignment`: `taLeftJustify`, `taCenter`, `taRightJustify`): ausgerichtet wird
  nach dem **Textmaß** M (§5.1), nicht nach der gezeichneten Breite.
  - links: Stift bei x = 0 des Textrechtecks; rechts: x = B − M; Mitte: x = floor((B − M) / 2)
    (B = Breite des Textrechtecks; beobachtet v0.8).

### 5.1 Textmaß und Beschnitt (v0.8)
Beobachtet mit den Testskins `JAMTEST-TA`, `-TK`, `-TL` (Tahoma und Tahoma Bold, ppem 8 bis 16,
Texte von 1 bis 16 Zeichen, rechtsbündig und mittig, 51 Zeilen):
- **M = Σ gehintete Vorschübe + Zuschlag k.**
  - Gehinteter Vorschub: der Vorschub der **Outline**-Glyphe nach Ausführung der
    TrueType-Hinting-Programme bei der ppem-Größe (§4), auf ganze Pixel. Er gilt auch dann, wenn
    die Glyphe aus einem eingebetteten Bitmap gezeichnet wird (§6), dessen Vorschub abweichen
    kann. Beispiel Tahoma ppem 12: „i“ gehintet 3, Bitmap 2; „W“ gehintet 11, Bitmap 12.
    Referenz zum Nachrechnen: FreeType 2.12, Standard-Interpreter, `FT_LOAD_NO_BITMAP`.
  - k hängt weder vom Text noch von seiner Länge ab, nur von Größe und Stärke:
    normal k = floor((ppem − 1) / 3), fett k = floor((ppem + 1) / 3).
    Gemessen: normal ppem 8→2, 9→2, 10→3, 11→3, 12→3, 13→4, 15→4, 16→5; fett 9→3, 10→3,
    11→4, 12→4, 13→4, 15→5, 16→5. Die Formel ist aus diesen Werten abgeleitet [UNBESTÄTIGT
    für andere Schriften und für ppem > 16].
- **Beschnitt:** Gezeichnet wird nur innerhalb der Spalten [Stift, Stift + M) und innerhalb des
  Textrechtecks. Ist die gezeichnete Breite größer als M, fehlen rechts Pixel. Beispiel: Tahoma
  Bold, Höhe 12 (ppem 10), „00:00:00“ linksbündig: Bitmap-Breite 48, M = 42 + 3 = 45; das letzte
  „0“ ist nach 45 Spalten abgeschnitten (sichtbar in den Katalogfotos von Snow Pie und Gilly).
- Ist M größer als die gezeichnete Breite, bleibt rechts entsprechend Platz.
- **Mit Schatten (v0.9):** Ausgerichtet und beschnitten wird der Block aus Text und Schatten mit
  der Breite M + Schattenversatz (bei `ShadowColor` 1). Beobachtet: Gilly, Tahoma Bold Höhe 12
  (ppem 10, M = 45) mit `ShadowColor`, mittig in 62 bzw. 56 px: Stift bei 8 bzw. 5, sichtbar sind
  46 Spalten.
- Es ist zu erwarten, dass dieses Verhalten an die Textmessung der Referenzumgebung (Wine)
  gebunden ist [UNBESTÄTIGT unter Windows]; maßgeblich für JamPlayer ist das beobachtete
  Verhalten.
- **Senkrecht** (`AlignmentVertical`: `taAlignTop`, `taVerticalCenter`, `taAlignBottom`):
  Gemeint ist die Zeilenbox. Bei Mitte gilt Oberkante = (Höhe − h) / 2, abgerundet
  [UNBESTÄTIGT].
- **Vorgaben ohne Angabe** (beobachtet):
  - `TextDisplay`: links, senkrecht mittig. Beispiel Tahoma −20 in 400×40: Tinte ab x = 1,
    y = 10.
  - `Button`: waagerecht und senkrecht mittig. Beispiel Knopf 78×26, Content Offsets links 25:
    `MENU` steht mittig in den restlichen 53×26.
- Mit `taCenter` (beobachtet): Tahoma −20 in 920 Breite, Tinte 95 breit bei x = 410, Mitte 457,5.
- **Überlauf (`TextDisplay`):** Text, der nicht passt, wird am Textrechteck abgeschnitten
  [UNBESTÄTIGT; ob AIMP „…“ anhängt, ist offen].
- **Überlauf bei `Button` (v0.18, beobachtet):** Die Beschriftung wird wie der Reitertext
  gekürzt (`skin-list-controls.md` §1.5): Ist der Platzbedarf P(Text) größer als die Breite B
  des Textrechtecks, wird das längste Präfix p mit P(p + E) ≤ B gezeichnet, gefolgt von E;
  gibt es keins, nur E.
  - **Platzbedarf** P = M (§5.1) + Schattenzuschlag Z. Mit `Shadow` (Richtung `mzClient`):
    Z = 2 · Size, bei Blur > 0 zusätzlich 2 · (Size + ⌈Blur / 8⌉); Size fehlt → 1. Ohne
    `Shadow`: Z = 0. Andere Richtungen [UNBESTÄTIGT, vorerst Z wie `mzClient`].
  - Beobachtet (`JAMTEST-SF5` bis `-SF9`, Knopf aus M5 ohne Content Offsets, Höhe 26, Breite in
    Schritten von 1–2 px), kleinste Breite ohne Kürzung:

| Schrift, Text | Shadow | Breite | Z |
|---|---|---|---|
| Tahoma −11, `Podcasts` (M = 49) | ohne | 49 | 0 |
| Tahoma −11, `Podcasts` | Blur 8 | 55 | 6 |
| Segoe Fluent Icons 16, U+F8AC | ohne | 24 | 0 |
| ebenso | Blur 0 (Size 1, 2, 3) | 26, 28, 30 | 2, 4, 6 |
| ebenso | Blur 1, 2, 4, 8 | 30 | 6 |
| ebenso | Blur 16, 32 | 32, 36 | 8, 12 |
| ebenso | Blur 4 bzw. 8 mit Size 2 | 34 | 10 |
| ebenso | Blur 8 mit Size 3 | 38 | 14 |
| ebenso | Blur 2 mit Size 3 | > 36 | (14) |

  - Für Segoe Fluent Icons 16 (ppem 16, Vorschub 16) ergibt sich M = 24, also ein Zuschlag k = 8
    statt 5 nach der Tahoma-Formel in §5.1 [UNBESTÄTIGT: k für andere Schriften]. JamPlayer
    rechnet k nach §5.1, bis eine allgemeine Regel bekannt ist. Für M5 ändert das nichts: Die
    Transportknöpfe sind 26 breit, P = 21 + 6 = 27 bzw. 24 + 6 = 30 ist in beiden Fällen zu
    groß.
  - **Auslassungszeichen E:** ein einzelnes Zeichen „…“ (U+2026) [UNBESTÄTIGT; belegt durch
    genau ein Kästchen in Symbolschriften ohne dieses Zeichen; drei Punkte ergäben drei
    Kästchen]. Fehlt es in der Schrift, wird nach §3 die Ersatzglyphe gezeichnet.
  - **Folge für M5:** Die Transport- und weitere Symbolknöpfe erscheinen in AIMP als ein
    einzelnes Kästchen (Ersatzglyphe von `Segoe Fluent Icons` für „…“), weil Symbol und Schatten
    (Blur 8) nicht in 26 px passen. Ursache sind weder Skripte noch die Schriftkette
    (Gegenproben `JAMTEST-M5NS` ohne Skripte, `JAMTEST-FC8`).
  - **Abweichung von der Referenzumgebung (v0.21, Entscheidung Spec-Team 2026-12-24, BUG-056):**
    Die Kürzung zu „…“ entsteht in der Referenzumgebung (Wine) durch das dort große Textmaß von
    Symbolschriften (M = 24 bei Vorschub 16). Unter Windows sind die Symbolknöpfe von M5 vermutlich
    lesbar (sonst wäre der Skin kaum bedienbar; der Projektinhaber meldet Probleme mit M5 unter Linux)
    [UNBESTÄTIGT: Textmaß unter Windows nicht gemessen]; das
    Kästchen ist also ein Merkmal der Referenzumgebung, kein gewolltes Aussehen. Regel für JamPlayer:
    **Eine Beschriftung aus genau einem Zeichen** (nach Entfernen von Leerraum; typisch ein Symbol im
    privaten Bereich U+E000–U+F8FF) wird **nie gekürzt**, sondern mittig gezeichnet und am Rand
    beschnitten; der Schatten wird dabei mitgezeichnet, soweit er hineinpasst. Für Beschriftungen mit
    mehreren Zeichen gilt die Kürzung wie oben. Tests, die das Kästchen von M5 nachbilden, sind
    entsprechend anzupassen.
- `AutoSize` (`csWidth`, `csHeight`): Laut Hilfe passt sich das Element an den Text an. Die
  Umsetzung folgt mit `skin-layout.md` (offen).

## 6. Zeichnen
- **Farbe:** `Color` der aufgelösten Schrift (ARGB). Der Alphawert wirkt als Deckkraft
  [UNBESTÄTIGT].
- **Kantenglättung:** Graustufen, mit Abdeckung als Alpha. Beobachtet:
  - Ohne `Quality` und mit `fqAntialiased` ist das Ergebnis pixelgleich.
  - Weiß auf Schwarz ergibt 16 Graustufen, Vollton 254.
- **Eingebettete Bitmaps (v0.5, vor allen anderen Regeln):** Hat die Schriftdatei die Tabellen
  `EBLC`/`EBDT` mit einem Strike der Bittiefe 1 und ppemY = ppem (§4, v0.9), werden die Zeichen aus diesem Strike gezeichnet:
  - Jedes gesetzte Bit ist ein voll deckendes Pixel in der Textfarbe, keine Glättung.
  - Lage je Zeichen aus den Glyphmetriken des Strikes (bearingX, bearingY), Vorschub aus dem
    Strike (`advance`), nicht aus `hmtx`. Keine Unterschneidung.
  - Fehlt ein Zeichen im Strike, wird der ganze Text ohne Bitmaps gezeichnet [UNBESTÄTIGT].
  - **Beobachtet, pixelgleich** (`HHxgp|ÄW`, Tahoma aus `fonts-wine`, die Strikes für ppem 8
    bis 16 ohne 14 hat): Tahoma −11, Tahoma −11 fett (`tahomabd.ttf`), Tahoma 15 (em 12,43 →
    Strike 12), Tahoma 20 (em 16,57 → Strike 16). Jeweils 0 abweichende Tintenpixel bei
    Versatz 0, Grundlinie nach §5.
  - Die frühere Folgerung „abgerundet“ (v0.5) ist durch die ppem-Regel in §4 (v0.9) ersetzt.
  - Ausnahme: Eine Schriftangabe **ohne Name** (§2.2) erscheint in AIMP nicht aus den Bitmaps
    (101 bzw. 183 abweichende Pixel), obwohl das Hüllrechteck gleich ist. Sie wird ohne
    Bitmaps gezeichnet [UNBESTÄTIGT: welche Schrift AIMP hier nutzt].
  - Das ersetzt die frühere Deutung „ungeglättet wegen `gasp`“ für Tahoma bis 16 Pixel.
- **Konturen (v0.13):** Ohne eingebettete Bitmaps wird die Kontur mit der Pixelgröße
  **ppem** (§4) gezeichnet, nicht mit dem ungerundeten em. Jedes Zeichen rückt um seinen
  **gehinteten** Vorschub vor (wie im Textmaß §5.1, ohne k).
  - Beobachtet: WMP8, `Segoe UI` 13 (→ Liberation Sans, ppem 12, em 11,64), Hinweistext
    `Quick search`. AIMP: Tinte 71 breit; Summe der gehinteten Vorschübe bei ppem 12 = 71. Mit
    em 11,64 und ungehinteten Vorschüben wären es 66–67 (so zeichnete JamPlayer bis v0.12).
  - Die senkrechten Maße folgen seit v0.14 ebenfalls ppem (§4).
- **Schriften ohne Hinting-Instruktionen (v0.19, beobachtet):** Hat eine Schrift weder `fpgm`
  noch `prep` noch Glyphen-Instruktionen (z. B. die in M5 eingebettete `FluentSystemIcons-Regular`,
  ohne `gasp`), richtet AIMP die Kontur trotzdem **senkrecht am Pixelraster** aus, wie ein
  Autohinter (FreeType „light“: nur senkrecht) [UNBESTÄTIGT: Verfahren]. Geglättet wird weiter.
  - Beobachtet: M5, Knopf `Button7` (U+F560, Height 19, `fqAntialiased`), drei waagerechte
    Striche. Dunkelster Wert je Zeile (Hintergrund ≈ 243, Strichfarbe 51): AIMP Zeile 474 = 51,
    478 = 51, 482 = 176, 483 = 83 – die beiden oberen Striche liegen genau auf einer Zeile.
    JamPlayer bis v0.18: 473 = 197, 474 = 111, 478 = 148, 479 = 160, 483 = 100, 484 = 209
    (jeder Strich über zwei Zeilen verteilt).
  - Tahoma aus `fonts-wine` hat ebenfalls keine Instruktionen und wird seit v0.13 so behandelt;
    die Regel gilt für alle Schriften ohne Instruktionen.
- **Hinting-Ziel je Element (v0.17, beobachtet):** Die gehinteten Vorschübe hängen vom
  Element ab, nicht von der Schrift:
  - `TextDisplay` (und `TextDisplayEx` [UNBESTÄTIGT]): Vorschübe wie bei einfarbigem Hinting
    (FreeType-Ziel „mono“), wenn die Kontur nach `gasp` einfarbig gezeichnet wird; sonst wie
    bei glattem Hinting. Beobachtet: Tabelle §2.2 und `JAMTEST-FC7`. Ohne Name, `Liberation
    Sans`, `Arial`, `Segoe UI`, `Verdana` ergeben bei Height 12, 13 und −14 pixelgleich dieselbe
    Tinte (51, 56, 64). Glattes Hinting ergäbe bei Height 12 Vorschübe 54 statt 52.
  - Alle übrigen Elemente (`SearchEdit`, Reiter von `TabControl`, Listen, Beschriftungen von
    `Button` [UNBESTÄTIGT]): Vorschübe wie bei glattem Hinting, auch wenn die Kontur
    einfarbig gezeichnet wird. Beobachtet: WMP8 `Quick search` (Segoe UI 13 → ppem 12,
    Tinte 71 = glatte Summe 71, einfarbig 72); GPM Suchfeld `Quick se…` (Verdana 12 → ppem 11,
    Tinte von `Quick` 28 = glatte Summe 29 − 1, einfarbig 27).
  - Die Rasterung selbst (einfarbig oder geglättet) folgt in beiden Fällen `gasp`.
  - Erklärung offen; vermutlich zeichnen die Elemente über verschiedene Wege [UNBESTÄTIGT].
- **Kleine Größen ohne Bitmaps:** Die Glättung folgt der `gasp`-Tabelle der Schrift.
  - Beobachtet: Liberation Sans mit Zellenhöhe 13 erscheint ohne Glättung (einfarbig).
  - Tahoma mit em 20 erscheint geglättet.
- Ob Hinting wie unter Windows/Wine nachgebildet wird, ist eine Entscheidung der Umsetzung.
  Pixelgleichheit wird nicht verlangt (§7).
- **Fett** (`fsBold`): fetter Schnitt. Beobachtet: Tahoma −20 fett, Tinte 111 statt 95 breit.
  Kursiv, Unterstrichen und Durchgestrichen sinngemäß [UNBESTÄTIGT].
- **Schatten** (`Shadow`, nur `TASEFont`): `Color`, `Size`, `Blur`, `Direction`.
  - Der Schatten wird unter den Text gezeichnet.
  - `Direction` = `mzClient`: Der Schatten wird ringsum um `Size` Pixel verbreitert.
    Beobachtet bei Size 1, Blur 0: Tinte ringsum +1.
  - Andere Richtungen (`mzBottom`, …) verschieben ihn um `Size` Pixel in diese Richtung.
    Beobachtet bei `mzBottom`, Size 3, Blur 0: Tinte unten +3.
  - **Ausrichtung mit Schatten (v0.6):** Ausgerichtet wird der Block aus Zeilenbox und
    Schatten. Er ist um den Schattenversatz in dessen Richtung größer (`mzClient`: ringsum um
    `Size`). Senkrecht mittig gilt: Oberkante des Blocks = abgerundet((Höhe des Textrechtecks −
    Blockhöhe) / 2). Mit gerundetem Auf- und Abstieg (Antwort 62 c):
    - Tahoma −20 (Zeile 24) in 40 Pixeln ohne Schatten: Oberkante 8, Grundlinie 28.
    - Mit `mzBottom` Size 3: Block 27, Oberkante 6, Grundlinie 26. Beobachtet: Oberkante des
      `H` 12 statt 14.
    - Mit `mzClient` Size 1: Block 26, ringsum gleich; Text unverändert (beobachtet).
    - Kurzform-Schatten (+1, +1) in 36 Pixeln: Block 25, Oberkante 5 statt 6 (beobachtet, §2.1).
    - Waagerecht sinngemäß [UNBESTÄTIGT; bei linksbündigem Text ohne Wirkung].
  - Ohne `Size` gilt 1 [UNBESTÄTIGT].
  - `Blur` ist ein Weichzeichner mit Radius Blur Pixel [UNBESTÄTIGT, Form offen].
- **Textur mit 2 Einzelbildern** (TextDisplay, laut Hilfe): Bild 1 ist der Hintergrund, Bild 2
  eine Abdeckung über dem Text („Glas“).

## 7. Bildvergleich für Text
Pixelgleicher Text ist nicht erreichbar, weil Hinting und Rasterung von Windows-GDI/Wine
abweichen (siehe `docs/PLAN.md` §1). Text wird deshalb getrennt geprüft:
1. `skin-render --dump-rects` gibt für jeden gezeichneten Text eine Zeile aus:
   `text „<Text>“ (x,y,b,h)` mit dem Hüllrechteck der Tinte (Pixel mit Deckung > 0), eingerückt
   unter dem Element.
   - **(v0.5)** Wurde der Text ganz aus eingebetteten Bitmaps gezeichnet (§6), endet die Zeile
     mit ` bitmap`. Solche Texte werden im Hauptvergleich **nicht** maskiert, sondern
     pixelgenau mit verglichen, weil AIMP sie gleich rastert.
2. Im Hauptvergleich werden diese Rechtecke, um 2 Pixel vergrößert, maskiert.
3. Getrennter Textvergleich je Rechteck:
   - Im Referenzbild wird das Hüllrechteck der Pixel bestimmt, die sich vom Hintergrund
     unterscheiden (Schwelle 6 %). Gesucht wird im Rechteck, um 4 Pixel vergrößert.
   - **Hintergrund (v0.3):** das Bild von `skin-render --no-text`. Das ist dasselbe Formular,
     nur ohne Text und ohne Textschatten, alles andere gleich.
     - Begründung: Auf Texturen hält eine Schätzung aus dem Rand des Rechtecks Texturpixel für
       Tinte. In mehreren Katalog-Skins wurde das Hüllrechteck dadurch genau um die 4 Pixel
       Suchrand zu groß.
     - In unserem Bild ist die Tinte ebenso: Pixel, die sich vom Bild ohne Text unterscheiden.
   - Bestanden (v0.2), wenn:
     - die linke und die rechte Kante auf ±max(2 Pixel, 5 % der Breite) stimmen,
     - die obere und die untere Kante auf ±2 Pixel stimmen,
     - die Textfarbe auf ±6 % je Kanal stimmt.
   - Textfarbe ist die häufigste Farbe unter den Tintenpixeln, deren Abstand zum Hintergrund
     (Summe über die Kanäle) mindestens 80 % des größten Abstands erreicht. So wird ein Schatten
     nicht für die Schrift gehalten.
   - Begründung: Mit Hinting rundet Wine Akzente und Vorschübe anders. Beobachtet: Die Punkte
     von `Ä` liegen 2 Pixel tiefer, die Mitte zentrierten Texts liegt 3 Pixel daneben, die
     Unterkante stimmt.

## 8. Testfälle (synthetisch)
Schriftdateien kommen aus den Systempaketen (`fonts-dejavu-core`, `fonts-liberation`,
`fonts-wine`, siehe `Containerfile`). Fehlt eine, wird der Test mit Hinweis übersprungen.
1. Höhe: Tahoma −20 → em 20; Tahoma 20 → em 16,57 (±0,01); Zeilenhöhe bei −20 = 24,14.
2. Lage: TextDisplay 400×40 ohne Ausrichtung, Text `H` in Tahoma −20. Erwartet: Grundlinie
   y = 28 (±1), Tinte beginnt bei x ≤ 2.
3. Button 78×26 mit Textur, Content Offsets (25,0,0,0), Beschriftung `MENU`: Tinte waagerecht
   mittig in x 25…78 (±1).
4. `@Lng:2;` mit Tabelle `English` (`1=MENU`, `2=Music Library`) und Sprache `english`:
   Text `Music Library`. Mit Sprache `russian` ohne eigene Tabelle und Vorgabe `English`:
   ebenfalls `Music Library`.
5. Schriftsuche: `Segoe UI` ohne eingebettete Schrift → Liberation Sans; eingebettete Schrift
   mit Familie `Foo` und Angabe `foo` → die eingebettete.
6. Schatten `mzBottom`, Size 3, Blur 0, Rot: Unter dem weißen Text liegen rote Pixel bis 3
   Pixel unterhalb der Tinte.
7. `--dump-rects` enthält für Testfall 2 eine Zeile `text „H“ (…)`.
8. `--no-text`: Testfall 2 ohne Text ergibt ein einfarbiges Feld; ein Button mit Textur zeigt nur die Textur.
9. Kurzform `Tahoma,255,-20,0` auf Schwarz: roter Text, dieselbe Tinte wie Testfall 2.
10. Kurzform mit Stil 1, 2, 4 und 8: kursiv, fett, unterstrichen, durchgestrichen.
11. Kurzform `Tahoma,16777215,-20,0` mit `ShadowColor="255"` in einem 400×36-Feld: weiße Tinte
    y 7…28, rote Schattenpixel bis 1 Pixel rechts und unter der weißen Tinte.
12. Kurzform mit Farbe −16777208 auf Grau: schwarzer Text.
13. (v0.5) Eingebettete Bitmaps: synthetische TrueType-Schrift mit Strike ppem 11 (1 Bit) für
    `H` (Bitmuster bekannt, advance 8) und Kontur für alle Größen. Höhe −11 → Pixel genau das
    Bitmuster ohne Graustufen, zweites `H` um 8 versetzt; `--dump-rects` mit ` bitmap`.
    Höhe −12 → Kontur, geglättet nach `gasp`. Positive Höhe → Strike nach der ppem-Regel in §4
    (v0.9; z. B. Tahoma Höhe 20 → 16, Höhe 12 → 10).
14. (v0.5) Dieselbe Schrift ohne Name im Element (§2.2) → keine Bitmaps.
15. (v0.6) TextDisplay 400×40, Tahoma −20, Text `H`, Schatten `mzBottom` Size 3 Blur 0: Grundlinie 26
    (ohne Schatten 28). Mit `mzClient` Size 1: Grundlinie 28. Mit `mzTop` Size 3: Block 27, Text
    3 Pixel unter der Blockoberkante, Grundlinie 29 [UNBESTÄTIGT, aus der Regel abgeleitet].
16. (v0.7) TextDisplay mit Binding `prvPlayingFileInfo.FileInfo` und Vorlage `T=[%T]` → kein Text
    (keine `text`-Zeile in `--dump-rects`). Mit `prvPlayerState.TrackPosition` ohne Vorlage →
    `00:00:00`; mit `%time(HMS;:;Z)` → `0:00`; mit `pv=[%v]` → `pv=[00:00:00]`. Mit
    `prvEqualizer.Preset` → `User defined preset`. Ohne Bindung mit `X=[%T]` → kein Text.
17. (v0.8) Tahoma ppem 12 normal, rechtsbündig in 200 px, Text „iiiiiiii“: M = 8·3 + 3 = 27,
    Stift bei x = 173, Bitmap-Glyphen mit Vorschub 2. Fett ppem 10, Höhe 12, „00:00:00“
    linksbündig: sichtbar nur die Spalten 0…44. Mittig in 120: Stift = floor((120 − M)/2).
18. (v0.8) TextDisplay an `prvPlayingFileInfo.FileInfo` mit Vorlage `Kein Titel` → „Kein Titel“;
    mit `T=[%T]` → kein Text. `Playlist.ContentInfo` → `0 / 00:00:00:00 / 0 B`.
19. (v0.15) TextDisplay mit `Font` nur `Style` = `fsBold`, Text `AIMP Player`: gezeichnet mit
    Liberation Sans Bold ppem 11, Summe der Vorschübe 62. Mit `Name` Tahoma: Tahoma fett.
20. (v0.16) TextDisplay mit `Font` nur `Height` 12, Text `HHxgp|ÄW`: Liberation Sans ppem 11,
    einfarbig (gasp), Vorschübe 52. Nur `Height` 20: ppem 18, geglättet, Vorschübe 89. Nur
    `Color`: Liberation Sans ppem 11 einfarbig. Fett ohne Höhe: Liberation Sans Bold ppem 11,
    geglättet (gasp), ohne besonderes Merkmal im Stil.
21. (v0.18) Button 26×26 ohne Content Offsets, Beschriftung U+F8AC in einer Schrift, die das
    Zeichen hat, aber nicht „…“: mit Shadow Blur 8 (Size fehlt) → nur die Ersatzglyphe. Ohne
    Shadow und Breite 30 → das Zeichen. Tahoma −11 `Podcasts` (M 49) in 48 → `Podca…`, in 49 →
    vollständig; mit Shadow Blur 8 in 54 gekürzt, in 55 vollständig.
22. (v0.18) TextDisplay mit Symbolschrift und Text `A` (Zeichen fehlt) → Ersatzglyphe der
    Symbolschrift, kein Rückgriff.

## Offene Punkte
1. Ruhewerte weiterer Quellen und `TimeDisplay` (§1.2).
2. Fehlende Zeichen und Symbolschriften (§3).
3. Überlauf: abschneiden oder „…“ (§5).
4. Schatten: Wirkung von `Blur`, Vorgabe von `Size` (§6).
5. Content Offsets bei `TextDisplay` (laut Hilfe nur für `Button` genannt).
6. DPI-Skalierung (§4).

## Nachtrag v0.25 (2026-12-31): Symbolzeichen und Deckkraft
- Zeichen aus dem privaten Unicode-Bereich (U+E000–U+F8FF, U+F0000–U+10FFFF) erhalten **keine**
  Ersatzschrift (§3 v0.24): Fehlt die Schrift des Elements (z. B. `Segoe Fluent Icons`,
  `FluentSystemIcons-Filled`), wird das Zeichen nicht gezeichnet. Beobachtet: Die Referenz zeigt
  in M5 „Skin Settings“ an diesen Stellen nichts; JamPlayer zeichnete große schwarze Symbole aus
  einer Ersatzschrift über die Beschriftungen.
- `BlendingModeOpacity` (0–255, Vorgabe 255) an Elementen (TextDisplay, Panel, Button …):
  **v0.28 (2026-12-31) – v0.27 zurückgenommen:** Die Deckkraft gilt **immer** (Wert/255), auch ohne
  `BlendingMode`; mit `BlendingMode` ≠ `bmNormal` zusätzlich die Mischart [UNBESTÄTIGT, vorerst
  normale Mischung]. Neue Belege aus den M5-Daten: Die Schieber mit Deckkraft 10 bzw. 0 liegen
  in den **Wellenform-Seiten** als halbdurchsichtige bzw. unsichtbare Bedienfläche über einer
  `mwSeekBarWaveform…` (ohne Deckkraft); die sichtbare Leiste im Modus „Slider“ ist `SeekBar3`
  (ohne Deckkraft, Seite `sliderseek` von `LayoutTabbedGroup7`). Die Symbole in „Skin Settings“
  kommen aus einer **im Skin eingebetteten** Symbolschrift und sind mit Deckkraft 10 nur ein
  Hauch – in der Referenz praktisch unsichtbar. Die fehlende Fortschrittsleiste (BUG-123) hat eine
  andere Ursache (Seitenwahl/Sichtbarkeit, siehe BUGS.md BUG-123 Nachtrag).

## Nachtrag v0.26 (2026-12-31): Ersatz für Segoe UI = Selawik (Entscheidung Projektinhaber/Spec-Team)
- Für die Familien `Segoe UI`, `Segoe UI Light`, `Segoe UI Semilight`, `Segoe UI Semibold`,
  `Segoe UI Bold` (und `Segoe UI` mit Stil fett) gilt als Ersatz **Selawik** (Microsoft, SIL OFL
  1.1, als metrisch passender Ersatz für Segoe UI gebaut). Gewichte: Light → `selawkl`,
  Semilight → `selawksl`, Regular → `selawk`, Semibold → `selawksb`, Bold/`fsBold` → `selawkb`.
  Dateien liegen in `assets/fonts/selawik/` (mit `OFL.txt`); .deb und AppImage bringen sie mit
  (Lizenztext mitliefern, Hinweis in den Drittanbieter-Angaben).
- Reihenfolge unverändert: im Skin eingebettete Schrift (z. B. M5 `segoeui`) → installierte
  Schrift → Ersatztabelle. Ist echtes Segoe UI installiert, wird es verwendet.
- **Abweichung von der Referenzumgebung (bewusst):** Dort wird Segoe UI durch Liberation Sans
  ersetzt (Tabelle oben); Liberation Sans läuft breiter, Beschriftungen werden abgeschnitten
  (M5 „Skin Settings“: „KIN SETTINGS“, „Playback butto…“). Pixelvergleiche mit der Referenz für
  Segoe-Skins gelten daher nicht mehr pixelgleich; Tests mit Testskins, die Segoe UI nutzen, auf
  Selawik umstellen. Übrige Familien (`Arial`, `Calibri`, `Verdana` …) bleiben bei Liberation Sans.
- Selawik deckt nur Latein ab; fehlende Zeichen über die Ersatzschrift je Zeichen (§3 v0.24).

