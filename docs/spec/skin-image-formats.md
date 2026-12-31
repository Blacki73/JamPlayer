# Spec: Bildressourcen in Skins (ACLIMG32, ASEIMG32, MySknImg)

**Zweck:** Byte-Layout und – soweit belegbar – Bedeutung der Bildressourcen in den Skin-Containern
(siehe `skin-container-acs5.md`, `skin-container-acs3-acs4.md`). Ein Bild ist ein Pixelraster mit
optional mehreren Einzelbildern (Zustände/Animation), Rändern für skalierbares Zeichnen (9-Slice)
und Zeicheneinstellungen.

**Stand:** 2026-12-16 · Spec-Team · Version 1.12 (v1.12: §4.5 Farbfläche nur bei ifam X = Y; v1.11: §3 gleiche Zeilen nur mit Rändern A; v1.10: §4.1 überzählige Pixelbytes; v1.1: §5; v1.2: §4.7, §7; v1.3: §4.2/4.3/4.7 durch Beobachtung bestätigt; v1.4: §5 Byte 44, §6 `draw` aus AIMP-Umwandlung; v1.5: §4.5 einfarbige Einzelbilder; v1.6: §4.2 D ohne Bit 2; v1.7: §3 Center mit Rändern; v1.8: §3 zu breite Ränder; v1.9: §3 gleiche Zeilen/Spalten, ersetzt v1.7)

## Quellen
- Analyse der Bildressourcen aus 21 Katalog-Skins als Daten (Statistik über alle Felder,
  Plausibilitätsprüfungen, Umwandlung in PNG und Sichtprüfung). Stichprobe und Erlaubnis wie in
  `skin-container-acs3-acs4.md`: lokal, nicht eingecheckt, heruntergeladen am 2026-12-11.
  Umfang: 9704 `ACLIMG32` (ACS4/ACS5), 853 `ASEIMG32` (ACS3 Variante B), 1686 `MySknImg`
  (ACS3 Variante A).
- Öffentliches Entwickler-Blog von aimp.ru, gelesen am 2026-12-11:
  - <https://www.aimp.ru/blogs/?p=1025> („AIMP5: Skin Engine“, 16.02.2021): Füllmodus „tile“,
    einfarbige Texturen werden durch eine einfache Farbe ersetzt, Texturen für ungenutzte
    Skalierungen werden nicht entpackt.
  - <https://www.aimp.ru/blogs/?p=1054> („AIMP5: Skin Editor“, 26.03.2021): Texturen-Editor mit
    Umwandlung „PARGB to ARGB“ beim Import, Import/Export aller Auflösungen einer Textur.

- Hilfe des AIMP Skin Editors 5.40 (mitgelieferte HTML-Hilfe, gelesen am 2026-12-12 in der
  Referenzumgebung, öffentliche Dokumentation, PROCESS.md Regel 4), Seiten „Texture editor“
  (`editor_skinimage`, Beispiele) mit Bildschirmfoto der Texturdialoge. Nur sinngemäß verwendet.
- Selbst mit dem Skin Editor erzeugter Skin (`Build skin as…`, Standardprojekt, 2026-12-12) als
  Daten. Er dient als zusätzlicher Prüfling, nicht als Bildquelle.
- v1.3: Beobachtung im Skin Editor (Referenzumgebung, 2026-12-12). An der Textur
  `Skin.Item.RatingStars` (12×96, 8 Einzelbilder) wurde je eine Einstellung geändert, danach
  „Build skin as…“ ausgeführt und die erzeugte ACS5-Datei mit der vorherigen verglichen.
  Ausgewertet wurden nur Ausgabedateien.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## Konventionen
Little-Endian; `u8/u16/u32` vorzeichenlos, `i32` mit Vorzeichen.

## 1. Gemeinsames Pixelformat (alle drei Formate)

- 4 Bytes pro Pixel in der Reihenfolge **B, G, R, A**.
- **Vormultipliziertes Alpha** (PARGB): In keiner der rund 12 000 Proben ist ein Farbkanal größer
  als Alpha. Belegt auch durch das Blog („PARGB“). Ein Leser soll die Daten unverändert als
  vormultipliziert behandeln.
- Zeilen **von oben nach unten**, ohne Auffüllung am Zeilenende (Zeilenlänge = 4·Breite).
  Durch Sichtprüfung bestätigt.
- Breite oder Höhe 0 kommt vor (leeres Bild). Das ist kein Fehler.

## 2. Einzelbilder (gemeinsame Semantik)

Ein Bild enthält **n ≥ 1 Einzelbilder** gleicher Größe, die je nach Ausrichtung
**nebeneinander** (Einzelbildbreite = ⌊Breite/n⌋, volle Höhe) oder **untereinander**
(Einzelbildhöhe = ⌊Höhe/n⌋, volle Breite) liegen. Einzelbild k beginnt bei k·Einzelbildgröße.
Ist die Größe nicht durch n teilbar (≈ 1 % der Proben), bleiben die Restpixel am Ende ungenutzt
[UNBESTÄTIGT: Verhalten des Originals].

Welches Einzelbild welchen Zustand darstellt (normal/hover/gedrückt/deaktiviert …), bestimmt das
nutzende Element, nicht das Bild. Das gehört in `skin-object-model.md`.

## 3. Ränder (9-Slice)

„Ränder A“ = vier Werte **links, oben, rechts, unten** in Pixeln, bezogen auf ein Einzelbild. Sind
alle 0, wird das Einzelbild als Ganzes gezeichnet. Sonst wird es in 9 Felder geteilt: Ecken in
Originalgröße, Kanten nur in einer Richtung skaliert, Mitte in beiden. Die Reihenfolge der Werte
ist an Fenster-Texturen mit ungleichen Rändern durch Sichtprüfung bestätigt. Ob gestreckt oder
gekachelt wird, regelt der Streckmodus (§4.3, bestätigt v1.3). Ob er auch für Kanten und
Center gilt, ist [UNBESTÄTIGT].

**Ränder breiter als das Einzelbild (v1.8):** Ist L + R ≥ Breite des Einzelbilds (bzw.
O + U ≥ Höhe), werden die beiden Ränder dieser Richtung anteilig gekürzt:
L' = abgerundet(L · (Breite − 1) / (L + R)), R' = Breite − 1 − L'. Die übrige Mittelspalte
(bzw. -zeile) wird wie die Mitte gezeichnet.
- Beobachtet: WMP9, `Co11.Texture` (569×37, A = 292,22,300,8) in einem 600×40 großen Rechteck.
  AIMP zeichnet die Fläche ohne Lücke. Eine Umsetzung ohne Kürzung ließ bei x 275…300 eine
  schwarze Lücke.
- Welche Bildspalten AIMP genau nimmt, lässt sich nicht bestimmen, weil die Textur an dieser
  Stelle einfarbig ist [UNBESTÄTIGT: Formel].
- Im Katalog betrifft das nur zwei nicht leere Bilder: dieses und `clfButtonMenu.Skin` in
  WMP11Beta (18×16, L = 25, R = 1). Bei leeren Bildern (0×0) ist es ohne Wirkung.

**Einzelbilder mit lauter gleichen Zeilen oder Spalten (v1.9, ersetzt v1.7):** Sind alle Zeilen
eines Einzelbilds gleich, füllt es die ganze Höhe des Ziels; die Zeile wird wiederholt. Sind alle
Spalten gleich, füllt es entsprechend die ganze Breite. Das gilt unabhängig von Streckmodus und
Rändern A, wie §4.5 v1.5 für einfarbige Einzelbilder, nur in einer Richtung. In der anderen
Richtung gelten Streckmodus und Ränder wie sonst.
- Beobachtet: WMP11Beta, `PlaylistScrollBar.Skin` (16×12, alle Zeilen gleich, Streckmodus 2,
  A = 0,2,0,2) füllt in AIMP die ganze 16×300 große Leiste, jede Zeile gleich der Bildzeile.
- **Einschränkung v1.11 (2026-12-31, BUG-130):** Die Regel gilt nur, wenn Ränder A gesetzt sind
  (mindestens einer ≠ 0) oder der Streckmodus nicht Center ist. Bei Streckmodus 2 (Center) **ohne**
  Ränder wird das Einzelbild unverändert mittig gezeichnet, auch wenn alle Zeilen gleich sind.
  Beobachtet: Charm (ACS5, Editor-V5-Standardskin), `Skin.Button.Delete.AccentResource` 13×12,
  4 Einzelbilder untereinander (je 13×3, alle Zeilen gleich), Center, keine Ränder → in der
  Referenz ein kleines „−“ mittig im 34×34-Knopf; JamPlayer zeichnete einen 13×34-Balken
  („weiße Rechtecke“ in der unteren Leiste). Die Beobachtung aus WMP11Beta (A = 0,2,0,2) bleibt
  gültig.
- **v1.7 war falsch:** „Streckmodus 2 mit Rändern A wird gestreckt“ widerspricht Bliss 4K.
  Dort haben 73 Bilder Streckmodus 2 mit A = 1,1,1,1, etwa die Symbole der Knöpfe. AIMP zeichnet
  sie unverändert mittig, z. B. den Stern von `pwbBookmarks`. Mit v1.7 stieg die Abweichung von
  Bliss 4K von 0,52 % auf 0,61 %.
- Streckmodus 2 mit Rändern A bleibt also mittig, wie vor v1.7. Unter allen Bildern mit
  Streckmodus 2 im Katalog ist das WMP11Beta-Bild das einzige mit Rändern und gleichen Zeilen.

## 4. ACLIMG32 (ACS4, ACS5)

```
8 Bytes  "ACLIMG32"
u32      Version          (in allen Proben 1)
u32      C                Anzahl Chunks
C ×      { 4 Bytes Kennung; u32 Größe; Größe Bytes Daten }
```

Die Chunks füllen die Ressource genau aus (geprüft an allen 9704 Proben). Beobachtete Reihenfolgen:
`bits draw layt fram XDPI`, `bitz draw layt ifam XDPI`, `bits draw layt ifam XDPI`,
`draw layt ifam XDPI` (ohne Pixel). Ein Leser soll Chunks unabhängig von der Reihenfolge erkennen,
unbekannte Chunks überspringen und für das Neuschreiben aufbewahren.

### 4.1 Pixel: `bits` (unkomprimiert) oder `bitz` (komprimiert)
```
bits:  u32 Format; u32 Breite; u32 Höhe; Breite·Höhe·4 Bytes Pixel
bitz:  u32 Format; u32 Breite; u32 Höhe; u32 L; L Bytes zlib-Strom → Breite·Höhe·4 Bytes Pixel
```
- **(v1.10) Überzählige Pixelbytes:** Enthält `bits` mehr als Breite·Höhe·4 Bytes, nutzt AIMP
  die ersten Breite·Höhe·4 Bytes und ignoriert den Rest. Ein Leser soll das Bild deshalb nicht
  verwerfen. Beobachtet an einem eigenen Testbild (Kopf 80×24, Daten für 80×48): AIMP zeigt die
  oberen 24 Zeilen. Zu wenige Bytes: offen [UNBESTÄTIGT, Bild verwerfen].
- Format 2: alle Alphawerte 255 (deckendes Bild); Format 3: Bild mit Transparenz. Andere Werte
  kamen nicht vor. Format 2 darf deshalb ohne Alpha-Mischung gezeichnet werden.
- Fehlt der Pixelchunk, ist das Bild leer bzw. eine einfarbige Fläche (Blog: „einfarbige Texturen
  werden durch eine einfache Farbe ersetzt“). Siehe `ifam`.

### 4.2 `layt` (54 Bytes) – Anordnung
| Offset | Typ | Inhalt |
|---|---|---|
| 0 | u8 | Ausrichtung: 0 = nebeneinander, 1 = untereinander (bestätigt über Teilbarkeit bei ≈ 3000 Proben) |
| 1 | u32 | n = Anzahl Einzelbilder |
| 5 | 4 × u32 | Ränder A (§3) = Editor „Margins“, Reihenfolge **links, oben, rechts, unten** (bestätigt v1.3) |
| 21 | 4 × i32 | Ränder B = Editor „Content Offsets“ (Innenabstand für automatische Größe), Reihenfolge **links, oben, rechts, unten** (bestätigt v1.3) |
| 37 | u8 | C = Kachelrichtung der „Tile Areas“: 0 = horizontal, 1 = vertikal (bestätigt v1.3) |
| 38 | 4 × i32 | D = „Tile Areas“: Bereich 1 (Position, Länge), Bereich 2 (Position, Länge) in Pixeln entlang der Richtung C (bestätigt v1.3) |

Ränder B, C und D gelten nur für das Bild der jeweiligen DPI-Variante; der Editor ändert sie nur
in der bearbeiteten Variante. Der Editor lässt C und D stehen, wenn man auf „Margins“ zurückschaltet.
Ob „Tile Areas“ gilt, entscheidet daher in erster Linie `draw` Bit 2 (§4.3).

**Ausnahme (v1.6): D ohne Bit 2 und ohne Ränder A.** Ist Bit 2 nicht gesetzt, sind alle Ränder A
gleich 0 und hat mindestens ein Bereich in D eine Länge > 0, dann gilt ebenfalls „Tile Areas“
mit D.
- Beobachtet: WMP8, `MainClient.Texture` (670×38, `draw` Flags 1, Streckmodus 0, A = 0,
  D = (208, 30), (238, 30), C = 0). Gezeichnet auf 753 Pixel Breite:
  - Spalten 0 bis etwa 200 erscheinen 1:1,
  - Spalten ab etwa 460 erscheinen 1:1 um genau 83 Pixel (753 − 670) nach rechts verschoben,
  - dazwischen gleichmäßig die Farbe der Kachelbereiche.
  - Ein Strecken des ganzen Bilds hätte das Symbol bei Bildspalte 98…116 auf 110…130 verschoben.
    AIMP zeigt es unverändert unter dem Knopf `MenuBtn` (96…117).
- Häufigkeit im Katalog (Bilder mit D ≠ 0, Bit 2 = 0, A = 0): 41 in ACS4, 4 in ACS5.
  Mit A ≠ 0 (105 in ACS4, 1 in ACS5) gilt weiterhin A; dort ist D vermutlich ein Rest aus dem
  Editor, wie oben beschrieben.
- Die Regel ist nur an diesem einen Bild beobachtet [UNBESTÄTIGT für ACS5 und für
  Bilder, deren Ausgabe kleiner ist als das Bild].

### 4.3 `draw` (5 Bytes) – Zeicheneinstellungen
`u32 Flags; u8 Streckmodus` (v1.3, durch Beobachtung bestätigt):
- **Streckmodus** = Editor „Stretch Mode“: 0 = Stretch (strecken), 1 = Tile (kacheln),
  2 = Center (mittig, ohne Skalierung).
- **Flags**, beobachtet: 0, 1, 3, 5.
  - **Bit 2 (4)** = Size Mode „Tile Areas“. Dann gilt D aus `layt`, sonst gelten die Ränder A
    („Margins“). Bestätigt; in der Stichprobe haben 62 von 63 Bildern mit Bit 2 ein gesetztes D.
  - **Bit 1 (2)** setzt der Editor, sobald Ränder A eingetragen werden (1 → 3). In älteren Skins
    fehlt es oft trotz gesetzter Ränder (1538 Proben). Ein Leser wertet A deshalb **unabhängig**
    von Bit 1 aus [UNBESTÄTIGT: genaue Bedeutung].
  - **Bit 0 (1)** ist fast immer gesetzt; 18 Proben mit Pixeln haben 0 [UNBESTÄTIGT: Bedeutung].
  - Schreiber: Bit 0 setzen, Bit 1 bei A ≠ 0, Bit 2 bei Tile Areas.

### 4.4 `fram` – Wert pro Einzelbild (kurz)
`u8 A; u32 B; n × u8 Wert`. Länge = 5 + n (geprüft an allen Proben). A ∈ {0, 1, 2},
B ∈ 0..5 und meist < n, die Werte ∈ {0, 1, 2}. Bedeutung [UNBESTÄTIGT]. Vermutung: B ist der Index
eines Einzelbilds (z. B. Standardbild), die Werte sind Zeichen- bzw. Füllart pro Einzelbild.

### 4.5 `ifam` – Werte pro Einzelbild (erweitert)
`u8 A; u32 B; n × { u32 X; u32 Y }`. Länge = 5 + 8·n (geprüft an allen Proben). X und Y sind
entweder kleine Codes (0, 1, 2, selten 4) oder **ARGB-Farben** (`0xAARRGGBB`, z. B. `0xFF1D1E1F`).
- Bilder ohne Pixelchunk haben überall X = Y = 0 (leer, transparent).
- Ist ein Einzelbild einfarbig, ist X und/oder Y meist genau diese Farbe.
- **Einfarbige Einzelbilder (v1.5):** Ein Einzelbild, dessen Pixel alle gleich sind, wird als
  Farbfläche über das ganze Zielrechteck gezeichnet, unabhängig von Streckmodus und Rändern.
  - Das gilt auch beim Lesen von ACS3/ACS4. Dort fehlt `ifam`, der Leser prüft die Pixel
    selbst.
  - Beobachtet: Eine 16×76 große einfarbige Textur mit Streckmodus 2 („mittig“) füllt in AIMP
    eine 16×320 große Fläche ganz.
  - AIMPs eigene Umwandlung dieses ACS4-Skins nach ACS5 speichert dazu `ifam` mit
    X = Y = genau dieser Farbe.
  - Passt zur Blog-Aussage „einfarbige Texturen werden durch eine einfache Farbe ersetzt“.
  - **Einschränkung v1.12 (2026-12-31, BUG-130, Werte per `jam-theme res`):** Bei ACS5 gilt die
    Farbfläche nur, wenn `ifam` für das Einzelbild **X = Y = Farbe** enthält (wie AIMPs Umwandlung
    sie für den Fall oben schreibt). Ist X ≠ Y oder fehlt `ifam`, wird das Einzelbild normal nach
    Streckmodus und Rändern gezeichnet (Center ohne Ränder: unverändert mittig). Beobachtet: Charm
    `Skin.Button.Delete.AccentResource` (13×12, 4 einfarbige Einzelbilder je 13×3, Center): `ifam`
    X = Pixelfarbe, Y ≠ X (z. B. X `#DCFCFCFC`, Y `#FFFFFFFF`) → Referenz zeigt einen kleinen Strich
    mittig im 34×34-Knopf, keine Fläche. Bei ACS3/ACS4 (kein `ifam`) bleibt die Pixelprüfung, weil die
    Umwandlung dort X = Y setzt.
  - Nur bei Streckmodus 2 sieht man einen Unterschied. Bei 0 und 1 ist das Ergebnis ohnehin
    gleich.
- Bei 9-Slice-Fenstertexturen ist X oft die Farbe der Mitte, Y ein Code. Bei Registerkarten ist Y
  eine Akzentfarbe aus dem Bild (z. B. Schriftfarbe je Zustand?) [UNBESTÄTIGT].
- Unterscheidung Code/Farbe: Werte ≤ 4 als Code werten [UNBESTÄTIGT, theoretisch mehrdeutig].

### 4.7 Abgleich mit den Einstellungen des Textureditors (v1.2)
Die Hilfe des Skin Editors zeigt, welche Einstellungen eine Textur hat. Abbildung auf die Felder,
soweit sie aus Hilfe **und** Daten folgt:

| Einstellung im Editor | Feld | Beleg |
|---|---|---|
| Frames: Reihenfolge (horizontal/vertikal), Anzahl | `layt` Ausrichtung, n | Hilfe + Teilbarkeit (bestätigt) |
| Sizing: Size Mode „Margins“ (4 Werte) | `layt` Ränder A; `draw` Bit 2 = 0 | beobachtet (v1.3) |
| Sizing: Size Mode „Tile Areas“: Richtung, zwei Bereiche (Position, Länge) | `draw` Bit 2 = 1; `layt` C = Richtung, D = Bereiche | beobachtet (v1.3) |
| Sizing: Stretch Mode „Stretch“/„Tile“/„Center“ | `draw` Byte 4 = 0/1/2 | beobachtet (v1.3) |
| Content Offsets (4 Werte, für automatische Größe) | `layt` Ränder B | beobachtet (v1.3) |
| „Allow users to change hue“ | **nicht im Bild**: Attribut `AllowColoration="1"` am `property`-Element, das die Textur verwendet; fehlt = aus | beobachtet (v1.3) |
| „Adjust for unsupported scale factors“ | **nicht im Bild**: Attribut `Scalable="1"` am `property`-Element; fehlt = aus | beobachtet (v1.3) |

Die Margins-Felder begrenzt der Editor auf die Größe des Einzelbilds (links + rechts ≤ Breite,
oben + unten ≤ Höhe).

Laut Hilfe gehören **nicht** zur Textur, sondern zur Eigenschaft, die die Textur verwendet
(→ `skin-object-model.md` §4):
- Einfärbung (Tint, Hue, Coloration)
- Hit-Test-Ebene: ein Einzelbild, dessen Alpha festlegt, wo das Element auf die Maus reagiert;
  Pixel unter 50 % Deckkraft gelten als durchlässig
- Masken-Ebene: ein Einzelbild, das auf das ganze Element oder nur auf den Inhalt wirkt
- Abdeck-Ebene (Cover): ein Einzelbild, das über dem Inhalt gezeichnet wird

Die Zeichenreihenfolge eines Elements ist laut Hilfe Hintergrund, Inhalt, Abdeckung. Dazu passen
die Zusatzattribute `HitTestMode`/`HitTestMask`, `MaskFrame` und `CoverFrame`, die in den Daten am
`property`-Element stehen.

Die Zuordnungen wurden so geklärt (v1.3): im Skin Editor je Einstellung ändern, den Skin bauen,
die erzeugten Chunks vergleichen (Referenzumgebung, Ausgabedaten, kein Programmcode).

### 4.6 `XDPI` (2 Bytes)
`u16` Auflösung, für die das Bild gezeichnet wurde: 96 (90 %), 120, 144, 192 dpi, also 100, 125,
150 und 200 %. Passt zu den Namensendungen `-120`, `-144`, `-192` im Container. Ein Bild wird mit
Faktor `Ziel-dpi / XDPI` skaliert. Gibt es eine Variante für die Ziel-dpi, wird diese bevorzugt
[UNBESTÄTIGT, Auswahlregel gehört in `skin-resources.md`].

## 5. ASEIMG32 (ACS3 Variante B) und MySknImg (ACS3 Variante A)

Beide haben denselben festen Kopf von 70 Bytes:

| Offset | Typ | Inhalt |
|---|---|---|
| 0 | 8 Bytes | `ASEIMG32` bzw. `MySknImg` |
| 8 | u32 | Version (immer 1) |
| 12 | u32 | P = Pixelbytes = Breite·Höhe·4 (immer erfüllt) |
| 16 | u8 | meist 1 [UNBESTÄTIGT] |
| 17 | u8 | 0/1 [UNBESTÄTIGT]. Bei ASEIMG32 stimmt der Wert 1 mit dem Wert 2 in der Bildtabelle überein, vermutlich verwandt mit `fram` A |
| 18 | u16 | n = Anzahl Einzelbilder |
| 20 | 2 Bytes | 0 |
| 22 | u8 | 0/1/2, vermutlich wie `draw` Modus/Option [UNBESTÄTIGT] |
| 23 | u8 | 0, 4, 1, 3, 24, 6 … [UNBESTÄTIGT, evtl. Animationstakt] |
| 24 | 3 Bytes | 0 |
| 27 | u8 | Ausrichtung: 0 = nebeneinander, 1 = untereinander (sagt Teilbarkeit in 100 % der eindeutigen Proben vorher) |
| 28 | 4 × u32 | Ränder A (§3) |
| 44 | u8 | **Streckmodus** (v1.4): ASEIMG32 0 = Stretch, 1 = Tile, 2 = Center, wie `draw` Byte 4. Bisher fälschlich mit `layt` Offset 37 gleichgesetzt. MySknImg: Abbildung anders, siehe §6 |
| 45 | 4 × i32 | Rechteck D, entspricht `layt` Offset 38 |
| 61 | u8 | meist 0 [UNBESTÄTIGT] |
| 62 | u32 | Breite |
| 66 | u32 | Höhe |
| 70 | P Bytes | Pixel (§1) |

- **ASEIMG32:** Danach folgen genau n Bytes, ein Wert pro Einzelbild (1 oder 2), wie bei `fram`.
- **MySknImg:** Danach folgt nichts.
- Überzählige Bytes kamen in keiner Probe vor; ein Leser soll sie **mit Warnung ignorieren** (v1.1).
- Ausrichtung war in allen Proben 0 oder 1, n immer ≥ 1. Andere Werte: Warnung, Behandlung wie
  „nebeneinander“ bzw. n = 1 (v1.1).
- Ränder B fehlen in beiden alten Formaten; beim Umwandeln nach ACLIMG32 werden sie 0.

## 6. Umwandlung in ACLIMG32 (für ACS3 → ACS5)
Pixel unverändert in `bits` (bzw. `bitz`) übernehmen. Format 2 genau dann, wenn alle Alphawerte 255
sind, sonst 3 [UNBESTÄTIGT: genügt dem Original]. `fram` aus Byte 17 und der Bildtabelle
(ASEIMG32) bzw. Werten 0 (MySknImg) [UNBESTÄTIGT]. `XDPI` = 96.

**v1.4, beobachtet an den ACS5-Dateien, die AIMP selbst aus alten Skins erzeugt**
(`skin-migration.md`, Quellen):
- **ASEIMG32** (853 Bilder aus 4 Skins, alle passend):
  - `draw` = Flags **1**, Streckmodus = **Byte 44**. Flags 1 gilt auch bei Rändern ≠ 0: AIMP setzt
    Bit 1 hier nicht, die Ränder wirken trotzdem (§4.3, Leserregel).
  - `layt`: Ausrichtung, n, Ränder A und Rechteck D übernehmen, Ränder B = 0,
    **Kachelrichtung C = 0**.
  - `Draw::for_new_image` gilt für diese Umwandlung nicht mehr; Grund ist die Gegenprobe:
    Mit Flags 3 und Streckmodus 0 zeichnete AIMP gekachelte Teile (Scrollleisten) gestreckt und
    damit sichtbar falsch.
- **MySknImg** (nur Stufe 1, `skin-migration.md` §7), 1633 Bilder aus 7 Skins:
  - Byte 44 = 0 oder 1 → `draw` (1, 0).
  - Byte 44 = 2 → `draw` (1, 1).
  - `layt` C ist meist 0, in 4 Fällen 1.
  Die Regel gehört zur Folge-Spec für Stufe 1 [UNBESTÄTIGT].

## 7. Windows-Bitmaps (BMP) in ACS2 und ACS3 (v1.2)
Ressourcen mit Datenanfang `BM` sind Windows-Bitmaps im öffentlich dokumentierten Format
(Dateikopf 14 Bytes, danach `BITMAPINFOHEADER`). In der Stichprobe kamen vor:

| Container | Kopfgröße | Bit/Pixel | Kompression | Zeilenrichtung | Anzahl |
|---|---|---|---|---|---|
| ACS2 | 40 | 8, Farbtabelle mit 256 Einträgen | 0 (keine) | von unten | 95 |
| ACS2 | 40 | 24 | 0 | von unten | 382 |
| ACS2 | 40 | 32 | 0 | von unten | 20 |
| ACS3 | 40 | 32 | 0 | von unten | 34 |

Ein Leser **muss** 8, 24 und 32 Bit ohne Kompression lesen, beide Zeilenrichtungen (Höhe < 0 =
von oben) und Zeilen, die auf 4 Bytes aufgefüllt sind. 1 und 4 Bit mit Farbtabelle sowie RLE
kamen nicht vor. Ein Leser sollte sie nach der öffentlichen Formatbeschreibung unterstützen.
Andernfalls meldet er „nicht unterstützt“ als Warnung für diese eine Ressource, und der Skin
bleibt lesbar.

Alpha bei 32 Bit:
- ACS2: 9 Bilder haben überall Alpha 0, 11 Bilder gemischte Werte.
- ACS3: 16 Bilder haben überall 255, 18 Bilder gemischte Werte.

Regel [UNBESTÄTIGT]: Ist Alpha überall 0, gilt das Bild als deckend (Alpha = 255). Sonst ist Alpha
**nicht** vormultipliziert und wird für das gemeinsame Pixelformat (§1) vormultipliziert.
8 und 24 Bit sind deckend.

Ob eine Schlüsselfarbe (z. B. Magenta) Transparenz bedeutet, etwa bei Menü- und Tray-Symbolen,
ist [UNBESTÄTIGT].

Zuvor (bis v1.1) war BMP nicht spezifiziert. Der Kompatibilitätstest scheiterte deshalb an 2 ACS2-Proben, beide
mit 8 Bit.

## Offene Punkte (Beobachtung in der Referenzumgebung nötig)
1. `draw`: Bedeutung der Flags Bit 0 und Bit 1.
2. `fram`/`ifam`: Bedeutung von A, B und der Werte bzw. Codes pro Einzelbild.
3. Wie „Tile Areas“ genau zeichnet (welche Teile gestreckt/gekachelt werden) und warum 13 Proben
   Bereiche außerhalb des Einzelbilds haben.
4. Alte Formate: Bytes 16, 17, 22, 23, 61.
5. Verhalten bei nicht teilbarer Größe.
7. BMP: Alpha-Regel und Schlüsselfarbe (§7).

## Testfälle (synthetische Dateien in `testdata/own/`)
1. ACLIMG32 mit `bits` Format 3, 2×1 Pixel mit bekannten vormultiplizierten Werten, n = 1 → Pixel
   exakt, Zeile 0 oben.
2. `bitz` mit zlib → identisch zu `bits`; falsches L oder falsche Entpacklänge → Fehler.
3. n = 4 nebeneinander und untereinander → Einzelbild-Rechtecke korrekt; Breite 25, n = 12 →
   Einzelbildbreite 2, Rest ignoriert.
4. Ränder (2, 3, 4, 5) → 9 Teilrechtecke korrekt.
5. Ohne Pixelchunk, `ifam` mit (0, 0) → leeres Bild, kein Fehler.
6. Unbekannter Chunk → übersprungen, beim Schreiben erhalten (Lesen → Schreiben → Lesen identisch).
7. `fram`/`ifam` mit falscher Länge, Chunkgröße über das Ende → Fehler ohne Panik.
8. ASEIMG32 und MySknImg mit n = 3 → gleiche Einzelbilder und Ränder wie das entsprechende
   ACLIMG32; Umwandlung nach §6.
9. Riesige Breite/Höhe (Produkt überläuft) → Fehler ohne Allokation.
11. (v1.6) ACLIMG32 40×4 mit `draw` Flags 1, A = 0, D = (10, 5), (15, 5), C = 0, Spalten mit
    unterscheidbaren Farben, Ausgabe 60×4 → Spalten 0…9 und die letzten 20 Spalten 1:1 (Bildspalten
    20…39, um 20 verschoben), dazwischen nur Spalten aus 10…19. Verteilung und Streckmodus der
    Bereiche wie bei gesetztem Bit 2.
12. (v1.9, ersetzt v1.7) ACLIMG32 4×4 mit Streckmodus 2 und A = (1,1,1,1), unterschiedliche
    Zeilen, Ausgabe 8×8 → mittig wie ohne Ränder. Dasselbe Bild 4×3 mit drei gleichen Zeilen,
    Ausgabe 4×10 → alle 10 Zeilen gleich der Bildzeile. Mit drei gleichen Spalten (3×4),
    Ausgabe 10×4 → alle 10 Spalten gleich der Bildspalte.
13. (v1.8) ACLIMG32 10×1 mit A = (6,0,6,0), Ausgabe 20×1 → L' = 4, R' = 5: Bildspalten 0…3 bei
    x 0…3, Bildspalte 4 gestreckt auf x 4…14, Bildspalten 5…9 bei x 15…19. Keine Lücke. Dasselbe Bild mit A = (1, 0, 1, 0) → Ränder A
    (9-Slice), nicht D.
10. BMP 8 Bit mit Farbtabelle, 24 Bit mit Zeilenauffüllung (Breite 3), 32 Bit mit Alpha 0 und
    gemischtem Alpha, Höhe < 0 → Pixel exakt; RLE → Warnung, kein Fehler für den Skin.
