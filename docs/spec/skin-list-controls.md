# Spec: Registerkarten, Suchfelder und Listen (TabControl, SearchEdit, verknüpfte Listen)

**Zweck:** Wie die Skin-Engine die Elemente `TabControl` (Registerkarten der Playlists und der
Musikbibliothek) und `SearchEdit` (Schnellsuche) im **Ruhezustand** zeichnet. Ruhezustand wie in
`skin-data-providers.md` §8: keine Datei, eine leere Playlist „Default“, leere Bibliothek, keine
Eingabe. Die Listen-Elemente (`Playlist`, `MLTable`, `MLGroupingTree`) folgen in einer späteren
Version (§3, offen).

**Stand:** 2026-12-25 · Spec-Team · Version 0.16 (Nachtrag 2026-12-25: §3.1 Zeile unter der Maus nach Antwort 545, eingetragen vom Implementierungs-Team; v0.16: §3.8 Schnellsuche; v0.15: §3.7 Bedienung der Playlist; Entwurf; v0.14: §3.6 Playlist mit Einträgen (Entwurf, ergänzt: rechter Rand, Einrückung, aktueller Titel, ContentInfo); v0.13: §1.4 senkrechte Kartenbreite bei AutoSize; v0.12: §3.3 Zellenschrift bestimmt die Zellengröße nicht, v0.11 zurückgenommen; v0.11: (zurückgenommen); v0.10: §2.2 Auslassungszeichen „…“, §2.4 Schrift des SearchEdit ohne eingebettete Schriften; v0.9: §3.2 Höhe der waagerechten Bildlaufleiste; v0.8: §2.2 Kürzung mit „...“, M5-Belege; v0.7: §3.3 Lage der Indexzelle, Indexhöhe; v0.6: §3.1 Format RowContentOffsets, §3.3 Index ohne Texturen; v0.5: §3.5 Playlist-Hintergrund; v0.2: §2.1 `Color` unter der Textur; v0.3: §2.3 Pins, §3 MLTable und MLGroupingTree; v0.4: §1.5 Beschnitt)

## Quellen
- Hilfe des AIMP Skin Editors 5.40 (öffentliche Dokumentation, PROCESS.md Regel 4), sinngemäß:
  `controls_tabcontrol` (TabControl, alle `TabsOptions`), `controls_search` (SearchEdit).
- Beobachtung in der Referenzumgebung (AIMP 5.40 unter Wine, PROCESS.md Regel 4), 2026-12-17:
  - Eigene Test-Skins `JAMTEST-TC`, `JAMTEST-TC2`, `JAMTEST-TC3`. Gebaut aus einem
    mitgelieferten Skin mit ersetztem Hauptformular und **eigenen Texturen**. Jede Texturfarbe
    kodiert Spalte, Zeile und Einzelbild, sodass jedes gezeichnete Pixel seiner Quelle
    zugeordnet werden kann.
  - Referenzfotos der Katalog-Skins Pandemic, Bliss 4K, EuphoriaLux NY, WMP8, Google Play
    Music V und M5 (Ausschnitte Registerkarten und Schnellsuche).
- Die Skin-Dateien wurden nur als Daten gelesen (Eigenschaften der Elemente, Texturgrößen).

Keine Quelle beruht auf Analyse von AIMP-Programmdateien.

## 1. TabControl

### 1.1 Datenquelle im Ruhezustand
Die Registerkarten kommen aus dem Binding auf den Pin `Action` des Elements:

| Quelle (Binding → `Action`) | Registerkarten im Ruhezustand | aktiv |
|---|---|---|
| `prvPlaylistManager.Action` | `Default` | 1. |
| `prvMusicLibraryManager.DataSources` | `Local files`, `Bookmarks`, `My Clouds`, `Podcasts` | 1. |
| andere oder keine | keine Registerkarten; nur der Hintergrund | – |

- Beobachtet in Bliss 4K, Pandemic, WMP8, GPM, EuphoriaLux NY sowie in `JAMTEST-TC*`.
- Die Namen gelten für die Sprache `english`.
- Keine Registerkarte ist „spielend“, und keine ist hervorgehoben (Maus).

### 1.2 Hintergrund
`Skin` des Elements wird als Einzelbild 0 über das ganze Elementrechteck gezeichnet, nach den
üblichen Regeln (Ränder A, Streckmodus; `skin-layout.md`). Beobachtet: 20×10 gestreckt auf 400×30.

### 1.3 Registertextur und Einzelbild
`TabsOptions.Skin` hat laut Hilfe 2, 4, 6 oder 8 Einzelbilder:

| Index | Zustand |
|---|---|
| 0 | inaktiv |
| 1 | aktiv |
| 2 | inaktiv, hervorgehoben |
| 3 | aktiv, hervorgehoben |
| 4 | inaktiv, spielend |
| 5 | aktiv, spielend |
| 6 | inaktiv, spielend, hervorgehoben |
| 7 | aktiv, spielend, hervorgehoben |

- Im Ruhezustand werden nur 0 und 1 gebraucht (beobachtet).
- Fehlt ein Einzelbild, gilt Einzelbild 0 [UNBESTÄTIGT].
- Jede Registerkarte zeichnet ihr Einzelbild in ihr Rechteck (§1.4), wie jede andere Textur:
  - mit Rändern A (9-Slice, beobachtet: A = 5,3,5,3 auf 68×30);
  - mit dem Streckmodus (beobachtet: Stretch 30×12 → 100×12 und 30×12 → 68×30).
- `TabsOptions.SkinFillMode` (`pfmOverlay` Vorgabe, `pfmReplace`): Im Ruhezustand ohne
  sichtbaren Unterschied [UNBESTÄTIGT].

### 1.4 Anordnung
Begriffe:
- **Fläche** = Elementrechteck abzüglich `TabsOffset` (links, oben, rechts, unten; Vorgabe 0).
- **fw × fh** = Größe eines Einzelbilds von `TabsOptions.Skin`.
- **M(t)** = Textmaß nach `skin-text.md` §5.1 mit der Schrift des Zustands (§1.5).
- **L, R** = linker und rechter Textabstand des Zustands (§1.5).

**Waagerecht** (`VerticalLayout` = False, Vorgabe). Die Karten liegen nebeneinander ab der linken
oberen Ecke der Fläche.
- Breite der Karte i:
  - `TabsOptions.FillTheWidth` = True: Breite der Fläche / Anzahl. Beobachtet: 400 / 4 = 100.
    Ein Rest geht an die letzten Karten [UNBESTÄTIGT].
  - sonst mit `TabsOptions.AutoSize` = True: max(fw, M(Text) + L + R). Bei
    `AutoSizeMaxWidth` > 0 höchstens diese Breite.
    - Beobachtet mit fw = 30, L = R = 6: 68, 71, 67, 61 (M = 56, 59, 55, 49).
    - Beobachtet mit Vorgabe-Abständen: Breite = M.
    - Beobachtet mit fw = 80: alle 80.
    - Beobachtet mit `AutoSizeMaxWidth` 50: alle 50.
  - sonst: fw.
- Höhe: bei `AutoSize` = True die Höhe der Fläche, das Einzelbild wird gestreckt (beobachtet
  12 → 30), sonst fh. Auch bei `FillTheWidth` gilt fh (beobachtet).
- x der nächsten Karte = x + Breite + `TabsOptions.IndentBetweenTabs` (Vorgabe 0, darf negativ
  sein). Beobachtet: 4 → Lücken von 4 Pixeln; −10 → Überlappung um 10.
- Sichtbarkeit: Eine Karte, deren rechter Rand über die Fläche hinausragt, wird **nicht**
  gezeichnet.
  - Mit `TabsOptions.ShowPartiallyVisibleTabs` = True wird sie gezeichnet und am Rand der
    Fläche abgeschnitten. Folgende Karten, die ganz außerhalb liegen, entfallen.
  - Beobachtet: 4 Karten zu 80 in 200 Breite: 2 Karten bzw. 2 und ein Rest von 40.
- `TabsOptions.AutoAlignTabs`: Im Ruhezustand ohne sichtbare Wirkung (beobachtet bei 4 × 80 in
  200) [UNBESTÄTIGT: genaue Regel].

**Senkrecht** (`VerticalLayout` = True). Die Karten liegen untereinander ab der linken oberen Ecke
der Fläche.
- Breite: bei `AutoSize` **max(Breite der Fläche, fw)** (v0.13; beobachtet: 400), sonst fw.
  Gezeichnet wird die Karte auf die Fläche beschnitten; Lage und Kürzung des Textes (§1.5) richten
  sich nach der vollen Kartenbreite.
  - Beleg (v0.13): Fantasy `PlaylistTabs` (Element 121 breit, fw 120, `TextOffsets` 5,0,5,1,
    „Default“ Tahoma fett 12, M = 39) und Testskins `JAMTEST-FT1`–`FT5` (gleicher Skin, geänderte
    Werte). Tintenbeginn des Textes in AIMP:

    | `TabsOffset` | `TextOffsets` | Fläche | Karte | Text |
    |---|---|---|---|---|
    | 0,0,6,0 (Original) | 5,0,5,1 | 26…140 | 26…140 sichtbar | 66 |
    | 0,0,0,0 | 5,0,5,1 | 26…146 | 26…146 | 67 |
    | 0,0,20,0 | 5,0,5,1 | 26…126 | 26…126 sichtbar | 66 |
    | 10,0,0,0 | 5,0,5,1 | 36…146 | 36…146 | 76 |
    | 0,0,6,0 | 0,0,0,1 | 26…140 | 26…140 sichtbar | 66 |
    | 0,0,6,0 | 5,0,25,1 | 26…140 | 26…140 sichtbar | 56 |

    Alle Werte folgen aus Kartenbreite max(Fläche, 120), Stift floor((B − M)/2) im Textrechteck.
    JamPlayer bis v0.12 nahm die Flächenbreite (Original: 64, `TabsOffset` rechts 20: 57).
  Beobachtet: fw = 80 in einem 50 breiten Element wird am Elementrand abgeschnitten. Der Text
  wird nach der Kartenbreite 80 gesetzt, nicht gekürzt.
- Höhe: fh, auch bei `AutoSize` (beobachtet).
- y der nächsten Karte = y + fh + `IndentBetweenTabs` [UNBESTÄTIGT für Indent ≠ 0].
- Sichtbarkeit sinngemäß nach dem unteren Rand der Fläche. Beobachtet:
  - fh = 24 in 30 Höhe: 1 Karte;
  - fh = 24 in 60 Höhe: 2 Karten.

**Überdeckung.** Die aktive Karte wird zuletzt gezeichnet (liegt oben). Die übrigen folgen
`TabsOptions.ZOrderSorting`:
- `tctzFromLeftAndRightToMain` (Vorgabe): Karten näher an der aktiven liegen über ferneren.
  Beobachtet: aktive Karte 0, Karte 1 über Karte 2 über Karte 3.
- `tctzFromLeftToRight`: rechts liegt oben (laut Hilfe).
- `tctzFromRightToLeft`: links liegt oben (laut Hilfe).

Alles wird auf das Elementrechteck beschnitten.

### 1.5 Beschriftung
- **Schrift:**
  - inaktive Karte: `TabsOptions.Font`;
  - aktive Karte: `TabsOptions.FontActive`; fehlt sie, gilt `Font` [UNBESTÄTIGT].
  - Die übrigen Schriften (`FontHot`, `FontPlaying…`) werden im Ruhezustand nicht gebraucht.
- **Textrechteck** = Kartenrechteck abzüglich der Abstände (links, oben, rechts, unten):
  - inaktiv: `TabsOptions.TextOffsets`, Vorgabe **(0, 0, 0, 0)**;
  - aktiv: `TabsOptions.TextOffsetsActive`, Vorgabe **(0, 1, 0, 0)**.
  - Beide Vorgaben sind aus drei Höhen (12, 30, 31) beobachtet. Die Werte für links und rechts
    folgen aus „AutoSize-Breite = M“.
- **Waagerecht:** `TabsOptions.TextAlignment` mit Vorgabe `taCenter`; `taLeftJustify`,
  `taRightJustify`. Ausrichtung nach dem Textmaß M wie `skin-text.md` §5.1.
  - Beobachtet (Tahoma −11, mittig in 80 bzw. 68 Breite): Stift bei floor((B − M) / 2), z. B.
    `Bookmarks` (M 59) bei 10, `Podcasts` (M 49) bei 15.
  - Beobachtet mit `taLeftJustify` und Abständen 7,4: Stift bei 7.
- **Senkrecht:** immer mittig wie `skin-text.md` §5 (Oberkante der Zeilenbox =
  floor((Höhe − h) / 2)). Beispiele bei Tahoma −11 (h = 13), Grundlinie relativ zur Karte:
  - Höhe 12: inaktiv 10, aktiv 11;
  - Höhe 30: 19;
  - Höhe 12 mit Abstand oben 4: 12;
  - Höhe 31: aktiv und inaktiv 20.
- **Kürzung:** Ist M(Text) größer als die Breite des Textrechtecks B, wird das längste Präfix p
  gewählt, für das M(p + "...") ≤ B gilt, und p + "..." gezeichnet. Gibt es keins, wird "..."
  gezeichnet (beobachtet).
  - Beobachtet bei Tahoma −11 für `Local files`, `Bookmarks`, `My Clouds`, `Podcasts`:
    - B = 18: `L...`, `...`, `...`, `P...`;
    - B = 28: `Lo...`, `Bo...`, `My...`, `Po...`;
    - B = 38: `Loca...`, `Book...`, `My C...`, `Podc...`.
  - Ob ein Leerzeichen am Ende von p entfernt wird, ist offen [UNBESTÄTIGT].
- Gezeichnet wird nach `skin-text.md` §6 (eingebettete Bitmaps, Schatten der Schrift).
- **Beschnitt (v0.4):** Der Text wird auf das **Kartenrechteck** (und das Element) beschnitten,
  nicht auf das Textrechteck. Das Textrechteck bestimmt nur Lage und Kürzung.
  - Beobachtet: Bliss 4K, Karte 35 hoch mit TextOffsets 16,16,16,16 (Textrechteck 3 hoch).
    AIMP zeigt den Text ganz (Tinte 10 Zeilen hoch), senkrecht um das Textrechteck mittig.

## 2. SearchEdit

### 2.1 Ruhezustand
Das Feld ist leer. Gezeichnet wird:
1. Hintergrund (v0.2, ersetzt „Skin, sonst Color“):
   - zuerst die Fläche in `Color` über das Elementrechteck, falls deren Alphawert > 0 ist;
   - dann `Skin` (Einzelbild 0) darüber.
   - Beobachtet bei Bliss 4K: Einzelbild 0 von `Skin.TextureEx.EditBox` ist ganz
     durchsichtig. Das dunkle Feld kommt aus `Color` (`Skin.Color.EditBox.Background`).
   - Pandemic (`Color` leer), WMP8 und EuphoriaLux (`Color` 0): nur die Textur.
2. **Hinweistext** `Quick search` (Sprache `english`), beobachtet in allen 6 geprüften Skins.
   Das gilt auch, wenn das Element über `Accessibility` gesperrt ist (Pandemic:
   `Playlist.Count` → `Accessibility`, Ruhewert 0).

### 2.2 Hinweistext
- **Schrift:** `Font` des Elements, mit folgender Farbe:
  - `HintTextColor`, wenn sein Alphawert > 0 ist;
  - sonst (fehlt oder Alpha 0) die Schriftfarbe.
  - Beobachtet: Pandemic, EuphoriaLux (HintTextColor 0) → Schriftfarbe; WMP8 (leer) →
    Schriftfarbe; M5 `0xA77B7B7B`.
- **Deckkraft:** Der Alphawert der Farbe wirkt als Deckkraft. Beobachtet bei M5: 0xA7 = 167 auf
  Hintergrund (238, 237, 235) ergibt (163, 163, 162); gerechnet 0,655 · 123 + 0,345 · 238 = 162,7.
- **Textrechteck:** Elementrechteck abzüglich der Content Offsets (Ränder B) des Einzelbilds 0 der
  Textur, wie `skin-text.md` §5.
- **Waagerecht:** `TextAlign` mit Vorgabe `taLeftJustify`; Ausrichtung nach M wie
  `skin-text.md` §5.1.
  - Beobachtet: Pandemic, Tahoma 13 fett in 110, links: Stift 0, Tinte des `Q` ab 0.
  - Beobachtet: EuphoriaLux, Tahoma 12, `taCenter` in 120: M = 62, Stift 29, Tinte ab 29.
- **Senkrecht:** mittig wie `skin-text.md` §5. Beobachtet: Pandemic, Höhe 14, h = 13: Grundlinie 11.
- **Überlauf (v0.8, ersetzt „ohne ‚...‘“):** Der Hinweistext wird wie der Reitertext (§1.5)
  gekürzt: das längste p mit M(p + E) ≤ B, B = Breite des Textrechtecks. Danach wird er auf
  das Textrechteck beschnitten.
  - **E = „…“ (U+2026, v0.10)**, ein Zeichen wie bei `Button` (`skin-text.md` §5). Beobachtet:
    M5, Liberation Sans ppem 14 (§2.4): die drei Punkte stehen im Abstand 5 wie in der Glyphe
    „…“ (Vorschub 14), nicht im Abstand 4 wie drei „.“.
  - **Schrift (v0.10):** siehe §2.4.
  - Beobachtet: M5, 83 breit: `Quick sea…` (Tinte von `Quick sea` 61 breit, Liberation Sans
    ppem 14, ersetzt die frühere Deutung „Segoe UI ppem 16“). 152 breit: `Quick search`
    vollständig (Tinte 81). 45 breit: `Qui…` (P(`Qui…`) = 22 + 14 + 4 = 40 ≤ B,
    P(`Quic…`) = 47 > 45).
  - Beobachtet: GPM, 47 breit, ohne Textur, `taCenter`: `Quick se...`, die Punkte am rechten
    Rand abgeschnitten (sichtbar `Quick se.`). Nach der Regel wäre `Quick s...` zu erwarten
    (M(`Quick se...`) ≈ 49–52 > 47). Messgröße offen [UNBESTÄTIGT]; Abweichung einer Stufe
    zulässig.

### 2.4 Schrift des SearchEdit (v0.10, beobachtet; v0.12: Erweiterung auf die Indexzelle zurückgenommen)
- Die Schriftsuche nach `skin-text.md` §3 läuft für das `SearchEdit` **ohne** Schritt 1: Im Skin
  eingebettete Schriften werden nicht gefunden. `Segoe UI` wird daher auch in M5 (wo `segoeui`
  eingebettet ist) zu `Liberation Sans` (Ersatztabelle).
- Beobachtet: M5, alle drei Suchfelder mit `Font` → `Skin.Fonts.Normaln`, `Name` `Segoe UI`,
  `Height` 16. AIMP zeichnet ungeglättet (gasp von Liberation Sans bei ppem 14), Tinte 13
  Zeilen hoch, Breiten wie oben. Mit der eingebetteten Segoe UI wäre ppem 12 und geglättet
  (gasp der Datei) zu erwarten; so zeichnete JamPlayer bis v0.9.
- Erklärung vermutlich: Das Eingabefeld zeichnet über die Systemschriften, eingebettete
  Schriften sind nur der Skin-Textausgabe bekannt [UNBESTÄTIGT]. Ob weitere Elemente so
  zeichnen, ist offen; Listen, Reiter, Knöpfe und Textanzeigen in M5 nutzen nachweislich die
  eingebettete Schrift.
- Hinting-Ziel wie `skin-text.md` §6 für „übrige Elemente“ (glatt).

### 2.3 Pins des SearchEdit im Ruhezustand (v0.3)
Quelle ist der Name des SearchEdit-Elements (Binding `Source="<Name>"`).

| Pin | Ruhewert | Beleg |
|---|---|---|
| `Text` | leer; als Zahl 0 (→ `Visibility` unsichtbar) | M5 |
| `Focused` | 0 | M5 |
| `Cancel` | Aktion **nicht verfügbar**; als Zahl 0 | M5 |

- Ein Button mit `<SearchEdit>.Cancel` → `Action` zeigt im Ruhezustand sein Einzelbild für
  „nicht verfügbar“, wie bei einer nicht verfügbaren Aktion (`skin-data-providers.md` §10). Das
  ist eine Ausnahme von der Zeile „SourcePin nicht `Action` → verfügbar“.
  - Beobachtet: M5 `mlbTableSearchCancel` zeigt die Lupe grau.
- Mit Text wird `Cancel` verfügbar [UNBESTÄTIGT, nicht Ruhezustand].

## 3. Listen-Elemente (v0.3)
Steuerelemente mit `link="…"` statt `class` sind fest eingebaute Listen der Anwendung. Die
Skin legt nur Lage und Aussehen fest.

| `link` | Inhalt | Ruhezustand |
|---|---|---|
| `Playlist` | Einträge der aktiven Playlist | leer: Hintergrund nach §3.5 (v0.5; die frühere Angabe „nichts“ war falsch, die Fläche war im Vergleich maskiert) |
| `MLTable` | Tabelle der Musikbibliothek | Kopfzeile, leere Zeilen, waagerechte Bildlaufleiste (§3.2) |
| `MLGroupingTree` | Gruppierungsbaum der Bibliothek | Alphabet-Index mit Zelle `*`, leere Zeilen (§3.3) |
| `DropWheel_*` | Auswahlrad beim Ziehen | im Ruhezustand nicht sichtbar [UNBESTÄTIGT] |

Quellen dieses Abschnitts:
- eigene Test-Skins `JAMTEST-ML` bis `JAMTEST-ML6`: Bibliotheksframe mit `MLTable` und
  `MLGroupingTree`, reine Farben und kodierte Texturen, eingedockt in ein eigenes Hauptformular;
- Referenzfotos von Bliss 4K und M5;
- Vorgabe-Einstellungen der Referenzumgebung (`Profile/AIMP.ini`, als Daten gelesen).

### 3.1 Gemeinsamer Aufbau von MLTable und MLGroupingTree
Eigenschaften unter `Style` (Farben als ARGB, Alpha als Deckkraft):

- **Rahmen** (`Borders`):
  - Fehlt die Eigenschaft: 1 Pixel Rahmen ringsum in `Style.BorderColor`, darin 1 Pixel
    `Style.BackgroundColor`. Beobachtet: Element 300×200 → Inhalt (2, 2, 296, 196).
  - `Borders` = "" (Katalog): kein Rahmen, kein Innenabstand.
  - Andere Werte [UNBESTÄTIGT, im Katalog nicht vorhanden].
- **Hintergrund:** `Style.BackgroundColor` über den Inhalt.
  - Mit `ParentBackground` = True nicht gezeichnet [UNBESTÄTIGT; alle Katalog-Skins setzen
    True].
- **Zeilen:** Sie füllen den ganzen Zeilenbereich, auch ohne Einträge. Eine angeschnittene
  letzte Zeile wird beschnitten.
  - Zeilenhöhe = h(`Font`) + `Style.RowContentOffsets` oben + unten. Beobachtet: Tahoma −11,
    Abstände 2/2 → 17.
  - **Format von `RowContentOffsets` (v0.6):** In allen Katalog-Skins (36 Fundstellen) als
    Unterelemente `Left`, `Top`, `Right`, `Bottom` mit `value`, teils zusätzlich `All`:
    `<property name="RowContentOffsets"><property name="Top" value="2"/>…</property>`.
    - Fehlende Seiten gelten als 0; `All` gilt für Seiten ohne eigenen Eintrag [UNBESTÄTIGT];
      in den Proben steht `All` immer auf 0 neben eigenen Einträgen.
    - Eine Wertliste `value="l,o,r,u"` ist zusätzlich erlaubt [UNBESTÄTIGT, nicht beobachtet].
    - Beobachtet (`JAMTEST-ML`, Unterelemente 3,2,3,2, Tahoma −11): Zeile 17 hoch
      (h 13 + 2 + 2), Gitterlinie danach.
  - Farbe: Zeile 0, 2, 4, … `Style.RowColor1`; Zeile 1, 3, … `Style.RowColor2`. Mit Alpha 0
    scheint der Hintergrund durch (beobachtet).
  - **Zeile unter der Maus** (Antwort 545, Skin-Daten M5 `ml`, Messa `MusicLibraryFrame`):
    - `RowColorHovered` ist der Hintergrund der Zeile unter der Maus. Er wird nach Zeilen- bzw.
      Wechselfarbe und vor Auswahl und Fokus über die Zeile gezeichnet, nur wenn sein Alpha > 0
      ist.
    - `RowColorHoveredText` ist die Textfarbe unter der Maus, ebenfalls nur bei Alpha > 0;
      sonst gilt die normale Zeilentextfarbe (`RowColorText`, ohne sie die Farbe der `Font`).
    - M5 und Messa verweisen bei beiden auf `Skin.Color.None` (`TACLResourceColor`, `Value` 0):
      dort gibt es keine Hervorhebung beim Überfahren.
    - Gilt für `MLTable` und `MLGroupingTree` (beim Baum auch aus `StyleTreeList`).
- **Gitterlinien** (`GridLines`), Farbe `Style.GridColor`, je 1 Pixel:
  - Fehlt die Eigenschaft: waagerecht und senkrecht.
  - `tlglVertical`: nur senkrecht.
  - "": keine.
  - Andere Werte [UNBESTÄTIGT].
  - Waagerecht: nach jeder Zeile eine Linie; der Zeilenabstand ist dann Zeilenhöhe + 1.
    Beobachtet: Zeilen bei y = 25, 43, 61, … (Höhe 17), Linien bei 42, 60, …
  - Senkrecht (nur Tabelle): auf dem letzten Pixel jeder Spalte (x = Spaltenrand rechts − 1),
    über den ganzen Zeilenbereich.

### 3.2 MLTable
**Spalten (Vorgabe der Anwendung).** Die Tabelle zeigt die Spalten der Vorgabe-Ansicht, in
dieser Reihenfolge und Breite:

| # | Spaltenkopf | Breite | Filterknopf |
|---|---|---|---|
| 1 | `#` | 100 | ja |
| 2 | `File Name` | 100 | nein |
| 3 | `Title` | 100 | ja |
| 4 | `Album` | 100 | ja |
| 5 | `Artist` | 100 | ja |
| 6 | `Genre` | 100 | ja |
| 7 | `Year` | 100 | ja |
| 8 | `Labels` | 100 | ja |
| 9 | `Duration` | 100 | nein |
| 10 | `Rating` | 100 | ja |
| 11 | `User Rating` | 66 | ja |
| 12 | `Last playback` | 100 | ja |

Summe 1166.
- Beobachtet in `JAMTEST-ML`, `-ML2` und `-ML3`, auch über ein links hinausragendes Element.
- Die Vorgabe-Einstellung `TableView.Default` nennt für alle Spalten 100. Die Breite 66 von
  `User Rating` ist beobachtet [UNBESTÄTIGT: Herkunft, vermutlich fest oder aus `Style.Marks`].
- Die Spalten beginnen am linken Rand des Inhalts (bei Bildlaufposition 0).

**Kopfzeile:**
- Höhe = h(`Style.ColumnHeaderFont`) + Content Offsets (Ränder B) oben + unten des
  Einzelbilds 0 von `Style.ColumnHeader`. Beobachtet: 13 (B = 0) und 20 (B oben 3, unten 4).
- Jede Spalte zeichnet Einzelbild 0 von `Style.ColumnHeader` über ihr Rechteck (Spalte ×
  Kopfhöhe), gestreckt nach den üblichen Regeln.
- Rechts der letzten Spalte wird die Textur über den Rest der Breite gezeichnet (beobachtet).
- **Text:** `Style.ColumnHeaderFont`.
  - Stift bei Spalte links + B links, senkrecht mittig im Kopf abzüglich B oben/unten.
  - Beobachtet: B = 0 → Tinte von `#`, `File Name` ab dem Spaltenrand; B links 5 → ab +5.
  - Zu lange Texte werden mit `...` gekürzt wie §1.5. Beobachtet: `User Ra...` in 66 Breite
    mit Filterknopf 10. Die genaue Breite des Textbereichs liegt zwischen 52 und 55
    [UNBESTÄTIGT: vermutlich Spaltenbreite − B links − B rechts − Knopfbreite − 2].
- **Filterknopf:** Einzelbild 0 von `Style.ColumnHeaderFilterButton` in Originalgröße.
  - Rechtsbündig an Spalte rechts − B rechts.
  - Senkrecht mittig im Kopf (beobachtet: Kopf 13, Knopf 10 → +1).
  - Nur bei Spalten mit „ja“ in der Tabelle.
- Sortierpfeile erscheinen im Ruhezustand nicht.

**Zeilenbereich:** vom unteren Rand der Kopfzeile bis zum oberen Rand der Bildlaufleiste. Zeilen
und Gitter nach §3.1.

**Waagerechte Bildlaufleiste** (`StyleScrollBox`). Sie wird gezeichnet, wenn die Summe der
Spaltenbreiten größer als die Inhaltsbreite ist. Im Ruhezustand ist das immer so, wenn der
Inhalt schmaler als 1166 ist.
- Höhe (v0.9) = größte Einzelbildhöhe von `TextureButtonsHorz`, `TextureBackgroundHorz` und
  `TextureThumbHorz`; am unteren Rand des Inhalts, volle Inhaltsbreite.
  - Beobachtet mit gleich hohen Texturen (10) und in M5: `TextureButtonsHorz` ist dort ein Bild
    ohne Pixel (0×0); Spur 14×10, Schieber 19×40 mit 4 Einzelbildern (je 10 hoch, deckend nur
    die Zeilen 4–5). AIMP zeichnet die Leiste 10 hoch am unteren Rand der Tabelle; sichtbar ist
    der Schieber als 2 px hohe Linie in Zeile 4–5 der Leiste. Ob das Maximum oder ein
    Rückgriff bei leerer Knopftextur gilt, ist offen [UNBESTÄTIGT].
  - Leere Knopftextur: die Knöpfe sind 0 breit, die Spur nimmt die ganze Breite ein.
- Links Knopf „links“ (Einzelbild 0), rechts Knopf „rechts“ (Einzelbild 4), jeweils in
  Einzelbildbreite.
- Dazwischen die Spur mit `TextureBackgroundHorz` (Einzelbild 0, gestreckt).
- Schieber `TextureThumbHorz` (Einzelbild 0, gestreckt) am linken Ende der Spur.
  - Länge = Spurlänge · Inhaltsbreite / 1166, abgerundet.
  - Beobachtet: Spur 276, Inhalt 296 → 70.
- Eine senkrechte Bildlaufleiste gibt es im Ruhezustand nicht (keine Einträge).

### 3.3 MLGroupingTree
- Rahmen, Hintergrund, Zeilen und waagerechte Gitterlinien wie §3.1. Keine Spalten, kein Kopf,
  keine Bildlaufleiste.
- **Alphabet-Index** oben im Inhalt, volle Breite. Er enthält im Ruhezustand eine einzige
  Zelle `*` (ausgewählt). Die Zeilen beginnen direkt unter dem Index.
  - **Mit Texturen** (`Style.AlphabeticIndex`, `Style.AlphabeticIndexCell`):
    - Index = Einzelbild 0 von `AlphabeticIndex`, gestreckt über (Inhaltsbreite ×
      Indexhöhe).
    - Zelle = Einzelbild 2 von `AlphabeticIndexCell` (ausgewählt), gestreckt.
    - **Lage der Zelle (v0.7):** linke obere Ecke des Inhalts plus Innenabstände B links/oben
      der Index-Textur `AlphabeticIndex`. Der Abstand `AlphabeticIndexIndentBetweenCells`
      verschiebt die Zelle **nicht**.
      - Beobachtet: `JAMTEST-ML4` (Index-B 0, Abstand 5): Zelle bei (Inhalt + 0, Inhalt + 0),
        darunter 10 Zeilen Index.
      - Beobachtet: M5 (Index-B 2,2,2,10, Abstand 5): Zelle bei (+2, +2).
    - Text `*` mit `AlphabeticIndexCellFontSelected`, mittig in der Zelle.
    - Größen, beobachtet an zwei Fällen und als Regel [UNBESTÄTIGT]:
      - Zellenhöhe = h(`AlphabeticIndexCellFont`) + 2 + B oben + B unten der Zellentextur;
      - Zellenbreite = 2 · Zellenhöhe + `AlphabeticIndexIndentBetweenCells`;
      - Indexhöhe = B oben + Zellenhöhe + 2 · `AlphabeticIndexIndentBetweenCells` + B unten,
        mit B der Index-Textur (v0.7; mit B 0 wie bisher). Beobachtet M5: 2 + 18 + 10 + 10 = 40.
        Die Trennlinie in M5 ist Teil der Index-Textur (unterer Rand A 8).
    - Fälle:
      - Tahoma −11 (h 13), B 0, Abstand 5 → Zelle 35×15, Index 25;
      - Tahoma −11, B 4,2,4,2, Abstand 0 → Zelle 38×19, Index 19;
      - M5: Zelle 41×18 (Breite passt: 2 · 18 + 5), Zellentextur B oben/unten 2/2. Die Höhe 18
        bedeutet h = 12; ungeklärt [UNBESTÄTIGT]. Nicht die Ursache: Skripte (die Abweichung
        bleibt ohne Skripte, `JAMTEST-M5NS`) und die Zellenschrift (siehe unten, v0.12).
      - **Zellenschrift bestimmt die Größe nicht (v0.12, beobachtet):** In `JAMTEST-ML4a` bis
        `-ML4f` (Zellenschriften per Verweis auf `TACLResourceFont` Tahoma 16, auf `TASEFont`
        Tahoma 20, leer, jeweils für `AlphabeticIndexCellFont` bzw. `…Selected`) ist die Zelle
        immer 35×15 wie mit Tahoma −11. Die Regel „Zellenhöhe = h(`AlphabeticIndexCellFont`)
        + 2 + B“ gilt damit nur zufällig, weil in `JAMTEST-ML4` alle Schriften Tahoma −11 sind.
        Welche Größe stattdessen gilt, ist offen; JamPlayer behält die bisherige Regel, bis sie
        geklärt ist. Die Zellenschrift wirkt nur auf das Zeichnen des `*` (Farbe, Schrift).
  - **Ohne Texturen** (beobachtet, Tahoma −11):
    - Index 27 hoch, über die ganze Breite gleich. Grauwerte je Zeile (v0.6, ersetzt den
      „Verlauf von 246 nach 188“ aus v0.3, der so nicht beobachtet ist):

      | Zeile | 0 | 1–9 | 10 | 11–22 | 23 | 24 | 25–26 |
      |---|---|---|---|---|---|---|---|
      | Grau | 255 | 246 | 243 | 240 | 232 | 188 | 255 |

    - Zelle 39×19 bei (+2, +2) mit 1 Pixel schwarzem Rand, Fläche (255, 178, 47), `*` dunkel.
    - Regel für andere Größen [UNBESTÄTIGT].

### 3.4 Pins im Ruhezustand

| Pin | Ruhewert | Beleg |
|---|---|---|
| `MLTable.Count`, `.Duration`, `.Size`, `.ContentInfo` | siehe `skin-text.md` §1.2 | Bliss 4K, M5 |
| `MLTable.GroupMode` | 0 (Tabelle ohne Gruppen) | Vorgabe-Einstellung `TableViewMode=0` [UNBESTÄTIGT: Abbildung der Werte 0/1/2] |
| `MLTable.QuickSearch`, `Playlist.QuickSearch` (als Aktion) | verfügbar | Ziel der Schnellsuche |

### 3.5 Playlist im Ruhezustand (v0.5)
Die leere Playlist zeichnet nur ihren Hintergrund, in dieser Reihenfolge über die ganze Fläche des
Elements:
1. `Resources` → `BackgroundColor` als Fläche, mit Alpha gemischt. Ohne Eintrag oder bei
   Alpha 0 nichts.
2. `Resources` → `Background` (Textur): **Einzelbild 0**, mit Rändern A und Streckmodus wie jede
   Textur (`skin-layout.md` §4.2). Ein leeres Bild (0×0) zeichnet nichts.

Was nicht gezeichnet wird:
- Keine Einträge, kein Fokusrahmen und kein Text, auch kein Hinweis auf eine leere Playlist.
- Die Eigenschaft `Skin` der Playlist (in allen Proben ein leeres Bild): zeichnen wie die übrigen
  Steuerelemente, vor Schritt 1 [UNBESTÄTIGT, nicht beobachtbar].
- `ParentBackground` ändert an der Reihenfolge nichts; der Hintergrund des Elternobjekts liegt
  ohnehin darunter (`skin-layout.md` §4.1).

Ältere Skins nennen die Textur anders: In Obsidian AIO heißt die Ressource
`Playlist.Resources.Skin`, verwiesen wird sie über die Eigenschaft `Background`. Maßgeblich ist
der Eigenschaftsname `Background`, nicht der Ressourcenname.

Beobachtet: Simulation nach dieser Regel gegen die AIMP-Referenz, Fläche des Elements, Schwelle 6.

| Skin | Bild, Einzelbilder, Ränder A | BackgroundColor | abweichend |
|---|---|---|---|
| Pandemic | 327×366, 2 untereinander, 0,115,12,45 | FF222222 | 0 |
| WMP11Beta | 38×39, 1, 2,2,2,2 | FFFFFFFF | 0 |
| WMP9 | 570×310, 2, keine (gestreckt auf 298×320) | FFFFFFFF | 0 |
| WMP11 | 570×310, 2, keine (gestreckt auf 368×327) | FF202121 | 0,5 % (Kanten der Streckung) |
| Obsidian AIO | 484×636, 2, 30,30,30,30 | FF000000 | 0 |
| EuphoriaLux | leer | FF1F1F1F | 0 |

Einzelbild 1 (z. B. Pandemic: nur ein halbdurchsichtiger Rand) ist vermutlich der Fokuszustand
[UNBESTÄTIGT].

### 3.6 Playlist mit Einträgen (v0.14, Entwurf; Grundlage für Testversion T4)
Beobachtet an den Referenzzuständen „gestoppt mit geladener Playlist“ (`PL-…`) und „pausiert“
(`PS-…`) von Pandemic, Fantasy, WMP8 und Bliss 4K mit den fünf eigenen Testdateien
(`skin-data-providers.md` §11). Einstellungen des frischen Profils (`[Playlist.Manager]`):
`FormatMainLine=%IF(%Artist,%Artist - %Title,%Title)`,
`FormatSecondLine=%FileFormat :: %SampleRate, %BitRate, %FileSize`, `GroupFormatLine=%FileDir`.
Diese drei Vorlagen gelten in JamPlayer als Vorgabe.

**Aufbau (von oben):** Je Gruppe ein Gruppenkopf, darunter die Einträge der Gruppe. Gruppiert wird
nach `GroupFormatLine`; alle Testdateien liegen in einem Ordner → eine Gruppe.

**Gruppenkopf** (Schrift `HeaderFonts.Normal`, Farbe der Schrift):
- Höhe = max(h(Kopfschrift), Höhe Einzelbild `HeaderSwitches`) + 13 [UNBESTÄTIGT als Regel].
  Beobachtet: Pandemic (Tahoma 12 fett, Schalter 12) 25; WMP8 (MS Sans Serif 13, Schalter 13) 26;
  Fantasy (Tahoma 13 fett) 26.
- Links: Auf-/Zuklapp-Knopf `HeaderExpandButtons`, falls `HeaderExpandButtonPosition` nicht
  `ebpRight` ist (Vorgabe links), Einzelbild 1 = aufgeklappt, bei x = 6. Dann der Schalter
  `HeaderSwitches` Einzelbild 1 (eingeschaltet) bei x = 6 bzw. 6 + Knopfbreite.
  Beobachtet: WMP8 Knopf (10×9) bei (6, 9), Schalter (13×13) bei (16, 7); Pandemic Schalter
  (16×12) bei (6, 7), Knopf rechts (15×12) bei (306, 7) = Breite − 6 − 15.
- Text: Gruppenname = **letzter Bestandteil** des Ordners aus `%FileDir` (`audio`)
  [UNBESTÄTIGT: Regel]; rechts `Anzahl / Gesamtdauer` (`5 / 8:38`), Dauer wie `%Duration`.
- Senkrecht: Schalter und Knopf bei y = 7 in Pandemic (Höhe 25) und WMP8 (26) [UNBESTÄTIGT als
  Regel]; Text mittig.
- Linie unter dem Kopf: Pandemic (keine `HeaderBackground`-Textur, Bild 0×0) zeichnet eine
  1 px hohe Linie in der Kopfschriftfarbe bei y = Höhe − 2, x 4 … Breite − 5. WMP8 und Bliss
  zeigen ebenfalls eine Linie, Fantasy nicht [UNBESTÄTIGT: Bedingung].

**Eintrag** (zweizeilig; Zeile 1 `ItemLine1Fonts`, Zeile 2 `ItemLine2Fonts`):
- Höhe = max(h1, Höhe `ItemSwitches`) + max(h2, Höhe Einzelbild `ItemMarks`) + 5.
  Beobachtet: Pandemic 13 + max(11, 14) + 5 = 32; Fantasy 13 + max(12, 9) + 5 = 30;
  WMP8 13 + max(11, 12) + 5 = 30 (Zeilenabstand der Schalter).
- Oberer Innenabstand 3: Zeile 1 beginnt bei Eintrag + 3, Zeile 2 bei Eintrag + 3 + max(h1, Schalter).
  Schalter `ItemSwitches` Einzelbild 1 in Zeile 1 senkrecht mittig (abgerundet), waagerecht an
  derselben x wie der Kopfschalter. Beobachtet: Pandemic Eintrag 25 → Schalter y 28; WMP8 26 → 29.
- Zeile 2 beginnt an derselben x wie Zeile 1.
- **Rechter Inhaltsrand** R = Breite − 6 − (Breite von `HeaderExpandButtons`, wenn
  `HeaderExpandButtonPosition = ebpRight`, sonst 0). Die Spalte rechts bleibt also auch in den
  Einträgen für den Kopfknopf frei.
  Beobachtet: Pandemic (Knopf rechts, 15 breit) R = 327 − 6 − 15 = 306; Fantasy (Knopf links)
  R = 300 − 6 = 294.
- Rechts: fünf Bewertungsbilder `ItemMarks` (Einzelbild 0 = keine Bewertung) in Zeile 2
  nebeneinander, letztes endet bei R (Pandemic 13 breit: 241…305; Fantasy 9 breit: 249…293),
  senkrecht mittig in Zeile 2. Die Dauer (`%Duration`, Schrift Zeile 1) steht rechtsbündig in
  Zeile 1 und endet 6 px vor R (letztes Pixel Pandemic 299, Fantasy 287) [UNBESTÄTIGT: genauer
  Abstand bei anderer Schrift].
- **Einrückung links:** Schalter `ItemSwitches` an derselben x wie der Kopfschalter, also 6 bzw.
  6 + Knopfbreite bei Knopf links (Fantasy: Knopf 8 breit, Schalter 14…21). Die Nummer `N.`
  beginnt 3 px nach dem Schalter (Ursprung 24 in beiden Skins), der Text 16–17 px danach
  (Pandemic 40, Fantasy 41) [UNBESTÄTIGT: Breite der Nummernspalte = breiteste Nummer + Abstand].
- Text, der nicht passt, wird mit `…` gekürzt (Bliss: `15.98 …`).
- Zustände: Farben aus `ItemBackgroundColors` und Schriften aus `ItemLine1Fonts`/`ItemLine2Fonts`
  je Zustand (`Normal`, `Normal2` für jede zweite Zeile [UNBESTÄTIGT], `Selected…`,
  `Playing…`, `Dead…`). Die Zeilenfläche reicht von x 4 bis Breite − 5 (Pandemic).
  - Nach dem Laden ist Eintrag 1 der **aktuelle Titel** (auch gestoppt), ausgewählt und
    fokussiert: Zustand `PlayingSelectedFocused`, Fokusrahmen gepunktet in `FocusRectColor` um die
    Zeilenfläche. Beobachtet Pandemic gestoppt: Fläche (90, 90, 90) = `PlayingSelectedFocused`
    FF5A5A5A, Rahmen (165, 165, 165) = `FocusRectColor` FFA5A5A5.
  - Nicht ausgewählte Einträge: `Normal` bzw. `Normal2` (Pandemic beide 0 = nichts gezeichnet).
  - Ausnahme WMP8 (reproduzierbar): Eintrag 1 nach dem Laden nur `Playing` (0BBFF4), nicht
    ausgewählt, kein Fokusrahmen [UNBESTÄTIGT: Ursache].
- Kopfangabe rechts (Antwort 137): endet bei Knopf-x − 4 mit Knopf rechts, sonst bei Breite − 14
  (letztes Pixel) [UNBESTÄTIGT]. Aufklappknopf links: mittig in einer Spalte der Breite 10 ab x 6
  [UNBESTÄTIGT] (Fantasy Knopf 8 → x 7, Schalter 15; WMP8 Knopf 10 → x 6, Schalter 16).
- Lagen gemessen (Antwort 132): Nummer rechtsbündig in ihrer Spalte, Spalte endet 5 px vor dem
  Text; Text der Zeilen senkrecht mittig in der Zeilenhöhe; Dauer endet (letztes Pixel) bei R − 7.
- Die Infozeile unter der Liste (`5 / 00:00:08:38 / 87.14 MB`) ist ein eigenes `TextDisplay`
  am Pin `Playlist.ContentInfo` (Pandemic `LengthLabel`): Anzahl / Gesamtdauer `dd:hh:mm:ss` /
  Gesamtgröße (MB mit zwei Nachkommastellen; leer `0 / 00:00:00:00 / 0 B`). Gleiches Format wie
  `MLTable.ContentInfo` (§3.4).

Bildvergleich für T4: Referenzen `PL-` und `PS-` der vier Skins; Ziel zunächst Struktur und
Lage, die offenen Punkte werden danach am Vergleich geklärt.

### 3.7 Bedienung der Playlist (v0.15, beobachtet; Grundlage für Testversion 0.3 Schritt U2)
Beobachtet 2026-12-21 an Pandemic (Playlist 327×352, Gruppenkopf 25, Eintrag 32) mit den fünf
eigenen Testdateien bzw. 15 Einträgen (jede Datei dreimal), Klicks und Tasten per `xdotool`
(`U2A`, `U2B`, `U2C`, nur lokal). Pandemic hat für `…Inactive` dieselben Farben wie für
`…Focused`; der Unterschied ist dort nicht sichtbar.

**Zeilen:** Gruppenköpfe und Einträge sind Zeilen der Liste; beide können Fokus und Auswahl tragen.

**Farben der Zustände (Pandemic gemessen):**

| Zustand | Fläche | Quelle |
|---|---|---|
| nicht ausgewählt | nichts (Hintergrund) | `ItemBackgroundColors.Normal`/`Normal2` = 0 |
| laufender Titel, nicht ausgewählt | (55, 55, 55) | `Playing` |
| ausgewählt | (75, 75, 75) | `Selected` / `SelectedFocused` |
| laufender Titel, ausgewählt | (90, 90, 90) | `PlayingSelected…` |
| Gruppenkopf ausgewählt | (75, 75, 75) | `HeaderBackgroundColors.Selected…` |
| fokussiert, nicht ausgewählt | nur Fokusrahmen | `FocusRectColor` |

- Der Fokusrahmen (gepunktet) liegt auf genau einer Zeile oder fehlt (nach Klick ins Leere).
- Fläche eines ausgewählten Gruppenkopfs: ab x 4, y 4 bis über der Linie unter dem Kopf
  (Pandemic y 4…21) [UNBESTÄTIGT als Regel].

**Maus:**

| Vorgang | Auswahl danach | Fokus |
|---|---|---|
| Klick auf Eintrag | nur dieser | dieser (Anker) |
| Umschalt+Klick | Bereich Anker … Eintrag | Eintrag |
| Strg+Klick | Eintrag umgeschaltet, Rest bleibt | Eintrag |
| Klick auf Gruppenkopf (nicht auf den Knopf) | Kopf und alle Einträge der Gruppe | Kopf |
| Klick auf den Auf-/Zuklapp-Knopf | – | – ; Gruppe klappt zu (nur der Kopf, Knopf Einzelbild 0) bzw. wieder auf |
| Klick unterhalb der letzten Zeile | keine | kein Rahmen |
| Doppelklick auf Eintrag | nur dieser | dieser; **spielt ihn ab** |
| Rechtsklick auf Eintrag | nur dieser | dieser; öffnet das Kontextmenü (Inhalt: `ui-menus.md`, U3) |
| Ziehen eines Eintrags auf einen anderen | der verschobene | der verschobene |

- Ziehen: Eintrag 1 auf die untere Hälfte von Eintrag 4 gezogen → steht danach an Stelle 4
  (die Einträge 2–4 rücken auf). Regel für obere/untere Hälfte und Mehrfachauswahl
  [UNBESTÄTIGT].

**Tasten** (Fenster hat den Fokus):

| Taste | Wirkung |
|---|---|
| ↑ / ↓ | Fokus eine Zeile weiter, Auswahl = nur diese Zeile |
| Umschalt+↑/↓ | Auswahl vom Anker bis zur neuen Fokuszeile |
| Pos1 | Fokus auf die erste Zeile (den Gruppenkopf) → Kopf und Gruppe ausgewählt |
| Ende | Fokus und Auswahl auf den letzten Eintrag |
| Bild ↓ | Fokus und Auswahl auf den letzten ganz sichtbaren Eintrag, ohne Bildlauf (beim 2. Druck Bildlauf um eine Seite [UNBESTÄTIGT]) |
| Eingabe | spielt den fokussierten Eintrag; auf einem Gruppenkopf den ersten Eintrag der Gruppe; danach nur dieser ausgewählt |
| Entf | entfernt die ausgewählten Einträge; Fokus und Auswahl auf den Eintrag, der nun an der Stelle des ersten entfernten steht; Kopf zeigt neue Anzahl/Dauer (`3 / 4:27`) |
| Strg+A | alles ausgewählt (auch die Köpfe), Fokus bleibt |

**Bildlauf:**
- Mausrad: **eine Zeile je Raste** (Kopf oder Eintrag), die oberste sichtbare Zeile beginnt
  bündig. Beobachtet: 1 Raste → Versatz 25 (Kopf), 3 Rasten → 89 = 25 + 2·32.
- Höchster Versatz = Gesamthöhe − Höhe der Liste (15 Einträge: 25 + 15·32 − 352 = 153)
  [UNBESTÄTIGT, nicht bis zum Ende beobachtet].
- Fokus per Taste außerhalb des sichtbaren Bereichs: Bildlauf, bis die Zeile ganz sichtbar ist
  [UNBESTÄTIGT].
- Die Bildlaufleiste des Skins (`ScrollBar` an `Playlist`) zeigt Lage und Anteil; Ziehen und
  Klick in die Leiste: [UNBESTÄTIGT, nach `Slider`-Regeln vorschlagen].

**Offen:** Fokusverlust (Farben `…Inactive` an einem Skin mit anderen Werten), Schnellsuche,
Registerkarten (Wechsel, Schließen), Ziehen von Dateien aus dem Dateimanager an eine Stelle.

### 3.8 Schnellsuche der Playlist (v0.16, beobachtet; Grundlage für Testversion 0.4 Schritt V4)
Beobachtet an Pandemic (`SearchEdit` „Quick search“ in der Fußleiste der Playlist, §2), fünf
eigene Testdateien (`V4B`, nur lokal):
- Klick in das Feld setzt den Eingabefokus; getippter Text erscheint in der Schrift des Felds,
  der Platzhalter verschwindet.
- **Filtern während der Eingabe:** Die Playlist zeigt nur Einträge, deren Text die Eingabe als
  Teilzeichenkette enthält, **ohne Groß-/Kleinschreibung** und über alle angezeigten Felder
  (Beleg „Riv“: „Quiet River“ und „Night Drive“). Nummern bleiben die ursprünglichen (2., 3.).
- Die Gruppenkopfzeile behält Anzahl und Gesamtdauer der ganzen Gruppe (5 / 8:38).
- Der erste Treffer wird ausgewählt und erhält den Fokus.
- **Escape** leert das Feld und zeigt wieder alle Einträge; Auswahl und Fokus bleiben auf dem
  zuletzt gewählten Treffer.
- Eingabe ↵ im Feld: [UNBESTÄTIGT, Vorschlag: spielt den ausgewählten Treffer].
- Welche Felder durchsucht werden (Dateiname, Album …): [UNBESTÄTIGT, Vorschlag: Titel,
  Interpret, Album, Dateiname].

### 3.9 Nicht verfügbare Einträge (v0.17, beobachtet; Rückfrage 242)

Beobachtet mit Pandemic, eine Playlist aus 5 eigenen WAVs und einem Pfad auf eine fehlende Datei
(`spec-ref/shots/ref/miss/main.png`):

- Der Eintrag bleibt an seiner Stelle, mit laufender Nummer (`6.`), in seiner Ordnergruppe.
- **Zeile 1:** Dateiname ohne Endung (`fehlt`), ohne Interpret-Teil; **keine Dauer** rechts.
- **Zeile 2:** der feste Text `< not found >` (JamPlayer: Sprachtext „< nicht gefunden >“).
- **Beide Zeilen in einer gedämpften Farbe:** gemessen RGB 117,117,117 auf Hintergrund 38,38,38
  (normale Zeile 1: 203, Zeile 2: 144). Das Skin-Schema hat `FontDisabled` mit Farbe #808080;
  Vorschlag: diese Farbe für beide Zeilen; die Abweichung 117↔128 liegt im Kantenglätten-Spielraum
  der kleinen Schrift [UNBESTÄTIGT, ob AIMP `FontDisabled` nimmt]. Fehlt `FontDisabled`, Zeile-2-Farbe
  mit halber Deckkraft auf den Hintergrund.
- Die Bewertungssterne werden wie bei anderen Einträgen gezeigt.
- In der Gruppenzeile zählt der Eintrag mit (`1`), trägt aber keine Dauer bei (Kopf `own … 1`).
- In der Playlist-Datei (`playlist-aimppl.md` §3) stehen bei ihm Felder 12–17 auf `0`.

### 3.10 Bibliothek mit Inhalt (v0.18, beobachtet; Grundlage für X6)

Beobachtet mit Pandemic: Bibliothek mit dem überwachten Ordner `Z:/ref/own/audio` (5 eigene WAVs,
Tags wie in `playlist-aimppl.md` Beispiel), Gruppierung „No grouping“, Fenster 640×476
(`spec-ref/shots/ref/mlc/ml-content.png`; JamPlayer-Vergleich `jam-ml.png`, `cmp.png`).

1. **Zeilenhöhe** in `MLTable` und `MLGroupingTree`: **21 px** (Auswahlband „(show all)“ y 115–135;
   Texte der Tabellenzeilen im Abstand 21). `Style.Font` hat Höhe 13 (Tahoma). Regel (Vorschlag):
   Zeilenhöhe = Zeilenhöhe der Stilschrift (Tahoma 13 → 16 px) + 5 [UNBESTÄTIGT; mit einem zweiten
   Skin prüfen]. Text senkrecht mittig. JamPlayer zeichnet derzeit 13 px – zu eng.
2. **Linke Liste bei „No grouping“:** nicht leer, sondern
   - Eintrag `(show all)` (JamPlayer: „(alle anzeigen)“), anfangs gewählt (Auswahlband);
   - darunter je **überwachtem Ordner** ein Eintrag mit dem Ordnerpfad (Schrägstriche `/`);
     Auswahl filtert die Tabelle auf diesen Ordner.
3. **Buchstabenindex** über der linken Liste: Zelle `*` (gewählt) plus je **Anfangsbuchstabe** der
   Einträge der linken Liste eine Zelle (hier `Z`); Klick filtert die linke Liste.
4. **Tabelle, Vorgabesortierung:** nach Dateipfad (bzw. Titelnummer – bei diesen Daten gleich):
   `01 … 05`. JamPlayer sortiert derzeit nach Interpret/Album – abweichend.
5. Spalte `#` zeigt die Titelnummer (Tag), nicht die laufende Nummer [UNBESTÄTIGT, gleich bei diesen Daten].
6. Zähler oben rechts `5 / 00:00:08:38 / 87.14 MB` – stimmt mit JamPlayer überein.
7. Registerkarte „My Clouds“ fehlt in JamPlayer – bewusst (keine Cloud-Dienste).

## 4. Bildvergleich
- `TabControl` und `SearchEdit` werden im Hauptvergleich nicht mehr maskiert.
- Ihr Text wird wie anderer Text nach `skin-text.md` §7 geprüft (Hüllrechteck je Text in
  `--dump-rects`).

## 5. Testfälle (synthetisch, selbst gebaut)
1. TabControl 400×30, Registertextur 2 Einzelbilder 80×12, Binding `prvPlaylistManager.Action`:
   - eine Karte (0, 0, 80, 12) mit Einzelbild 1;
   - Text `Default` mit FontActive, Grundlinie 11 bei Tahoma −11.
2. Wie 1 mit `TabsOffset` 5,3,7,2: Karte bei (5, 3).
3. `prvMusicLibraryManager.DataSources`, Textur 30×12, `AutoSize`, Abstände 6,0,6,0:
   - Karten bei x = 0, 68, 139, 206; Breiten 68, 71, 67, 61; Höhe 30;
   - Einzelbild 1, 0, 0, 0.
4. Wie 3 mit `AutoSizeMaxWidth` 50: vier Karten zu 50 mit `Loca...`, `Book...`, `My C...`,
   `Podc...`.
5. Wie 3 ohne `AutoSize`: vier Karten zu 30×12 mit `L...`, `...`, `...`, `P...`.
6. `FillTheWidth` in 400: vier Karten zu 100×12.
7. Textur 80×24, Element 200 breit: 2 Karten. Mit `ShowPartiallyVisibleTabs`: zusätzlich
   (160, 0, 40, 24).
8. `IndentBetweenTabs` −10, Textur 80: Karten bei 0, 70, 140, 210. Sichtbar:
   - Karte 0 ganz;
   - Karte 1 ab x = 80;
   - Karte 2 ab x = 150;
   - Karte 3 ab x = 220.
9. `VerticalLayout`, `AutoSize`, Textur 30×12, Element 400×70: vier Karten 400×12 bei
   y = 0, 12, 24, 36.
10. Vorgabe-Abstände, `AutoSize`, Höhe 31: Grundlinie 20 bei aktiver und inaktiver Karte.
11. SearchEdit 110×14 ohne Textur, Tahoma 13 fett, Farbe 0xFF999999, HintTextColor 0:
    - `Quick search` in Grau 153;
    - Stift bei 0, Grundlinie 11.
12. SearchEdit mit HintTextColor 0xA77B7B7B auf Hintergrund (238, 237, 235): Tinte (163, 163, 162)
    ±1.
13. SearchEdit `taCenter`, Tahoma 12, 120 breit: Stift bei 29.

14. SearchEdit-Pins: Button mit `S.Cancel` → `Action` und Textur mit Einzelbild für „nicht
    verfügbar“ zeigt dieses Einzelbild; `S.Focused` → `Visibility` mit `NOT Value` → sichtbar.
15. MLTable 300×200 ohne `Borders`, Tahoma −11, RowContentOffsets 3,2,3,2, Kopftextur ohne B,
    Knopftexturen 10×10:
    - Rahmen bei x = 0 und 299, Hintergrund-Pixel bei 1;
    - Kopf y = 2…14;
    - Spalten bei x = 2, 102, 202; Filterknöpfe bei x = 92 und 292, nicht bei 192;
    - Zeilen ab y = 15, 17 hoch, Linien bei y = 32, 50, …; senkrechte Linien bei x = 101, 201;
    - Bildlaufleiste y = 188…197: Knopf 2…11, Schieber 12…81, Spur bis 287, Knopf 288…297.
16. Wie 15 mit `Borders` = "", `GridLines` = `tlglVertical` und Kopftextur mit B 5,3,6,4:
    - Kopf 20 hoch;
    - Text ab x + 5;
    - Filterknopf endet 6 vor dem Spaltenrand;
    - Zeilen ohne Lücke.
17. MLGroupingTree 160×200 mit Index-Texturen (Tahoma −11, Abstand 5): Index 25 hoch, Zelle
    35×15 (Einzelbild 2), erste Zeile darunter.
18. Playlist 100×80, `BackgroundColor` FF102030, `Background` 20×20 mit 2 Einzelbildern
    untereinander, Ränder A 4,4,4,4, Einzelbild 0 Rand rot und Mitte durchsichtig:
    - Rand 4 Pixel rot;
    - Mitte x 4..95, y 4..75 in (16, 32, 48);
    - Einzelbild 1 nirgends sichtbar.
19. Playlist ohne `Resources`: nichts gezeichnet, darunter der Hintergrund des Elternobjekts.
20. Wie 15, `RowContentOffsets` als Unterelemente `Left` 3, `Top` 2, `Right` 3, `Bottom` 2:
    Zeilenhöhe 17. Mit nur `Top` 2: Zeilenhöhe 15.
21. MLGroupingTree ohne Index-Texturen, Tahoma −11: Index 27 hoch, Grauwerte je Zeile nach der
    Tabelle in §3.3.
22. Wie 17 (Abstand 5) mit Index-Textur B 2,2,2,10: Zelle bei (Inhalt + 2, Inhalt + 2),
    35×15; Index 2 + 15 + 10 + 10 = 37 hoch; erste Zeile darunter.
23. Wie 17, Index-Textur B 0: Zelle bei (Inhalt + 0, Inhalt + 0); Index 25.
24. SearchEdit 60 breit ohne Textur, Tahoma −11, Hinweistext `Quick search`, links: angezeigt
    wird das längste p mit M(p + "...") ≤ 60, gefolgt von `...`.

25. Playlist mit Kopf 25 und 5 Einträgen zu 32 (§3.7): Klick auf Eintrag 3 → Auswahl {3}, Fokus 3;
    Umschalt+Klick 5 → {3,4,5}; Strg+Klick 4 → {3,5}, Fokus 4; ↑ → {3}; Umschalt+↓ → {3,4};
    Entf → 3 Einträge, Fokus und Auswahl auf dem neuen Eintrag 3; Kopf zeigt Anzahl 3.
26. Klick auf den Gruppenkopf → Kopf und alle Einträge ausgewählt, Fokus Kopf; Pos1 ebenso;
    Klick unter die letzte Zeile → keine Auswahl, kein Fokusrahmen; Strg+A → alles.
27. 15 Einträge: 1 Raste → Versatz 25, 3 Rasten → 89; Bild ↓ bei Versatz 89 → Fokus auf
    Eintrag 13 (letzter ganz sichtbarer), Versatz unverändert.
28. Ziehen von Eintrag 1 auf die untere Hälfte von Eintrag 4 → neue Reihenfolge 2, 3, 4, 1, 5.

## Offene Punkte
- `AutoAlignTabs`, `SkinFillMode`, Hervorhebung und „spielend“ (nicht Ruhezustand).
- Listen-Elemente: Vorschaubilder; Playlist-Bedienung siehe §3.7 (Fokusverlust, Schnellsuche,
  Registerkarten offen).
