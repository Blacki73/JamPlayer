# Spec: Registerkarten, Suchfelder und Listen (TabControl, SearchEdit, verknüpfte Listen)

**Zweck:** Wie die Skin-Engine die Elemente `TabControl` (Registerkarten der Playlists und der
Musikbibliothek) und `SearchEdit` (Schnellsuche) im **Ruhezustand** zeichnet. Ruhezustand wie in
`skin-data-providers.md` §8: keine Datei, eine leere Playlist „Default“, leere Bibliothek, keine
Eingabe. Die Listen-Elemente (`Playlist`, `MLTable`, `MLGroupingTree`) folgen in einer späteren
Version (§3, offen).

**Stand:** 2026-12-17 · Spec-Team · Version 0.2 (Entwurf; v0.2: §2.1 `Color` unter der Textur)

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
- Breite: bei `AutoSize` die Breite der Fläche (beobachtet: 400), sonst fw.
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
- **Überlauf:** wird am Textrechteck abgeschnitten, ohne „...“. Beobachtet: GPM, 47 breit:
  `Quick se` und ein Rest.

## 3. Listen-Elemente (offen)
`Playlist`, `MLTable`, `MLGroupingTree` (Steuerelemente mit `link="…"`) und `DropWheel_*` sind
noch nicht beschrieben. Bis dahin werden sie im Bildvergleich maskiert.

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

## Offene Punkte
- `AutoAlignTabs`, `SkinFillMode`, Hervorhebung und „spielend“ (nicht Ruhezustand).
- Listen-Elemente (§3).
