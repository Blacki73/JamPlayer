# Spec: Layout und Zeichnen von Formularen

**Zweck:** Wie die Skin-Engine aus dem Objektbaum eines Formulars (`skin-object-model.md`)
Rechtecke berechnet und das Formular zeichnet. Grundlage für Phase 5, Schritt 1: ein Formular
ohne Fenster als Bild rendern und mit AIMP vergleichen.

**Stand:** 2026-12-12 · Spec-Team · Version 0.2 (Entwurf; erster Bildvergleich in §7, Regeln mit
[UNBESTÄTIGT] werden weiter über den Bildvergleich, §6, geprüft)

## Quellen
- Hilfe des AIMP Skin Editors 5.40, gelesen am 2026-12-12 in der Referenzumgebung (öffentliche
  Dokumentation, PROCESS.md Regel 4), sinngemäß wiedergegeben. Seiten:
  - `editor_placeinfo` und Beispiele 1–3
  - `layout_item`, `layout_container`, `layout_texture`
- Häufigkeit der Layout-Eigenschaften in den ACS5-Skins der Stichprobe (5 Dateien, 58 Dokumente),
  als Daten.
- Beobachtung in AIMP: Fenstergrößen umgewandelter Skins (`skin-migration.md` §7c).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Begriffe
- **Hintergrundobjekt:** `item` mit Klasse `LayoutItem` (Gruppe), `LayoutContainer`,
  `LayoutTexture`, `LayoutTabbedGroup`, `LayoutSplitView`, `LayoutScrollView`, `LayoutDockSite`.
  Diese Objekte werden nach `Alignment` angeordnet (§2).
- **Steuerelement:** `control`, angeordnet nach `PlaceInfo` (§3) innerhalb des Rechtecks seines
  Elternobjekts.
- Koordinaten sind ganze Pixel bei Skalierung 100 %. DPI-Varianten regelt §5.

## 2. Hintergrundobjekte (`Alignment`)
### 2.1 Eigenschaften (laut Hilfe)
| Eigenschaft | Bedeutung | Vorgabe |
|---|---|---|
| `Alignment` | `laTop`, `laBottom`, `laLeft`, `laRight`, `laClient` | `laTop` [UNBESTÄTIGT: `laTop` kommt in 302 + 53 + 39 + 25 gesetzten Werten nie vor, ist also offenbar die Vorgabe und wird nicht gespeichert] |
| `AlignmentLevel` | Reihenfolge bei gleicher Ausrichtung | 0 |
| `AlignmentMargins` | Abstand zum Elternobjekt `l,o,r,u` | 0,0,0,0 |
| `AllowResizeByWidth`/`ByHeight` | darf in dieser Richtung wachsen | True |
| `AutoSize` | Mindest-/Höchstgröße aus den Kindern berechnen; Werte `True`/`False` oder Menge aus `csWidth`, `csHeight` | False [UNBESTÄTIGT] |
| `SizeMinimal`/`SizeMaximal` | `B,H`; mit Textur ist das Minimum mindestens die Texturgröße | — |
| `LayoutDirection` | `ldHorizontal`, `ldVertical`, `ldDefault`: Wie mehrere `laClient`-Kinder nebeneinander bzw. untereinander liegen | `ldDefault` |
| `ZOrder` | Zeichenreihenfolge unter Geschwistern; größer = weiter oben | Dokumentreihenfolge |
| `ClipChildren` (Container) | Kinder an den Grenzen abschneiden | False; bei umgewandelten Skins True (`skin-migration.md` §4.2) |
| `Texture`, `Color` | Hintergrundbild bzw. -farbe hinter dem Bild | — |
| `AutoHide` + `AutoHideParentSizeThreshold` | Ausblenden unter einer Elterngröße | False |
| `KeepAspectRatioOnResize` | Seitenverhältnis beim Vergrößern halten | False |

Laut Hilfe wachsen `laTop`/`laBottom` nur in der Breite, `laLeft`/`laRight` nur in der Höhe,
`laClient` in beide Richtungen.

`ldDefault` bedeutet laut Hilfe:
- Bei Ausrichtung oben/unten liegen die Client-Kinder nebeneinander.
- Bei links/rechts liegen sie untereinander.
- Sonst gilt die Richtung des Elternobjekts.

### 2.2 Algorithmus [UNBESTÄTIGT, Vorschlag nach dem bekannten Andock-Modell]
Gegeben ist das Innenrechteck R des Elternobjekts.
1. Kinder ohne `Visibility` oder mit `AutoHide`-Treffer fallen weg.
2. Reihenfolge:
   - Zuerst alle `laTop`, dann `laBottom`, `laLeft`, `laRight` und zuletzt `laClient`.
   - Innerhalb einer Gruppe aufsteigend nach `AlignmentLevel`, bei Gleichstand in
     Dokumentreihenfolge. Das kleinere Level liegt näher am Rand.
3. Für jedes Kind wird zuerst das Rechteck R um seine `AlignmentMargins` verkleinert.
   - **`laTop`:** volle Breite; Höhe = Wunschhöhe (§2.3); oben an R. Danach R oben um
     Höhe + oberer + unterer Rand kürzen.
   - **`laBottom`, `laLeft`, `laRight`:** sinngemäß an der jeweiligen Seite.
   - **`laClient`:**
     - Ein Client-Kind bekommt das verbleibende R abzüglich seiner Ränder.
     - Mehrere Client-Kinder teilen R in `LayoutDirection`.
     - Jedes bekommt seine Wunschgröße; der Rest geht zu gleichen Teilen an die Kinder, die
       wachsen dürfen [UNBESTÄTIGT].
4. Die Größe wird auf `SizeMinimal` und `SizeMaximal` begrenzt. Bei `AllowResizeBy… = False`
   bleibt die Wunschgröße in dieser Richtung fest.

### 2.3 Wunschgröße und Mindestgröße
- **Wunschgröße** eines Hintergrundobjekts:
  - `SizeMinimal`, falls gesetzt, sonst die Größe eines Einzelbilds seiner `Texture`, sonst 0.
  - Mit `AutoSize` (bzw. `csWidth`/`csHeight` für die jeweilige Richtung) wird zusätzlich aus
    den Kindern gerechnet. Bei `laTop`/`laBottom`-Kindern summieren sich die Höhen, bei
    `laLeft`/`laRight` die Breiten; dazu kommen Client-Kinder und Ränder [UNBESTÄTIGT].
- **Formular:** Die Wurzel ist das oberste `item`. Die Fenstergröße beim ersten Anwenden ist ihre
  Mindestgröße [UNBESTÄTIGT].
  - Beobachtung: EuphoriaLux_NY mit eingedockter Playlist hat 380×406, die Playlist allein
    380×240.
  - Spätere Fenstergrößen liest AIMP aus seinen Einstellungen. JamPlayer speichert sie
    selbst (Phase 6).

## 3. Steuerelemente (`PlaceInfo`)
`<property name="PlaceInfo" anchors="L,O,R,U" margins="l,o,r,u" Size="B,H"/>`. Die Ränder
beziehen sich auf das Rechteck des Elternobjekts (Hilfe: „relativ zur Grenze des
Master-Containers“). In den Daten gilt bei der Entwurfsgröße des Elternobjekts
`l + B + r` = Elternbreite und `o + H + u` = Elternhöhe [UNBESTÄTIGT, Prüfung im Bildvergleich].

Waagerecht, für die Elternbreite W (senkrecht entsprechend mit O/U, o/u, H):

| L | R | x | Breite |
|---|---|---|---|
| 1 | 0 | l | B |
| 0 | 1 | W − r − B | B |
| 1 | 1 | l | W − l − r (Hilfe: „Linking with stretching“) |
| 0 | 0 | l + (W − (l + B + r)) / 2 (Hilfe: „Symmetric linking“, Abstände ändern sich gleichmäßig) | B |

- Rundung bei ungerader Differenz: abrunden [UNBESTÄTIGT].
- Eine Breite < 0 wird 0.
- Nur Elemente, die sich laut Klasse dehnen lassen, ändern ihre Größe [UNBESTÄTIGT, welche
  Klassen].
- **Z-Reihenfolge:** Steuerelemente liegen über den Hintergrundobjekten desselben Elternobjekts.
  Untereinander gilt `ZOrder`, sonst die Dokumentreihenfolge; das spätere liegt oben
  [UNBESTÄTIGT].
- Ein `control` mit eigenen `controls` ist für diese das Elternobjekt.

## 4. Zeichnen
### 4.1 Reihenfolge
Ein Objekt wird so gezeichnet:
1. Seine `Color`, falls gesetzt.
2. Seine `Texture` bzw. `Skin` (§4.2).
3. Seine Hintergrund-Kinder (in der Reihenfolge von §3).
4. Seine Steuerelemente.

Mit `ClipChildren` werden Kinder auf das eigene Rechteck beschnitten.

### 4.2 Bilder in ein Rechteck zeichnen
Bildformat, Einzelbilder, Ränder und `draw`/`layt` regelt `skin-image-formats.md` (§3, §4).
- **Einzelbild:** Gezeichnet wird das Einzelbild Nr. `State` (Hintergrund) bzw. das Bild des
  aktuellen Zustands (Steuerelement, `skin-data-providers.md`). Im Ruhezustand ist es Nr. 0.
- **Ohne Ränder:** Das Einzelbild füllt das Rechteck nach dem Streckmodus:
  - 0: gestreckt.
  - 1: gekachelt ab der linken oberen Ecke.
  - 2: unverändert mittig.
  - Skaliert wird nächster Nachbar [UNBESTÄTIGT]; Prüfung im Bildvergleich, Alternative
    bilinear.
- **Mit Rändern A** (9-Slice):
  - Die vier Ecken werden unverändert gezeichnet.
  - Die Kanten werden in einer Richtung, die Mitte in beiden Richtungen nach dem Streckmodus
    gefüllt.
  - Ist das Rechteck kleiner als die Summe der Ränder, werden die Ränder anteilig gekürzt
    [UNBESTÄTIGT].
- **Tile Areas** (`draw` Bit 2): Nur die zwei Bereiche aus `layt` D werden gedehnt bzw. gekachelt,
  in Richtung C [UNBESTÄTIGT: genaue Aufteilung].
- **Content Offsets** (`layt` B): Verkleinern den Bereich für Inhalte des Elements (Text, Cover,
  Schieber). Auf das Bild selbst wirken sie nicht.
- **Mischen:** Die Pixel sind vormultipliziert (PARGB). Gemischt wird mit „source over“:
  `ziel = quelle + ziel · (255 − quelle.a) / 255`.
- Einfarbige Bilder darf die Engine als Farbfläche zeichnen (Blog: AIMP ersetzt sie durch eine
  Farbe). Das Ergebnis muss gleich sein.

## 5. DPI-Varianten
Bildsätze (`imageSet`, `skin-binary-xml.md`) haben Varianten je Skalierung. Schritt 1 rendert
nur bei 100 % und nimmt die Variante mit `XDPI` 96 bzw. die Grundvariante.

## 6. Bildvergleich (Abnahme Schritt 1)
- **Referenz:**
  - Das Spec-Team wendet einen Skin in AIMP an und fotografiert das Formularfenster
    (`import -window`), ohne Titel, Wiedergabe oder Mauszeiger.
  - Die Bilder liegen lokal unter `spec-ref/shots/ref/<Skin>/<Formular>.png` und gelangen nicht
    ins Repo.
- **Prüfling:** JamPlayer rendert dasselbe Formular in derselben Größe ohne Fenster als PNG.
- **Vergleich:**
  - Pixel mit einer Abweichung > 6 % in einem Kanal zählen als verschieden.
  - Text, Spektrum und Zeitanzeigen werden in Schritt 1 ausgeblendet (Maskenrechtecke je
    Referenz).
  - Ziel für Schritt 1: weniger als 0,5 % verschiedene Pixel.
  - Durchsichtige Pixel des Prüflings werden vor dem Vergleich auf Schwarz gelegt, weil die
    Referenz dort den (schwarzen) Desktop zeigt.
  - Gerendert wird in der Größe des Referenzfensters. Liegt ein anderes Formular angedockt im
    selben Fenster, wird nur der Bereich des geprüften Formulars verglichen.
- Abweichungen wertet das Spec-Team aus. Daraus entstehen Korrekturen dieser Spec. Das
  Implementierungs-Team bekommt keine Referenzbilder, sondern nur die Spec.

## 7. Ergebnisse des ersten Bildvergleichs (v0.2)
Stand der Implementierung: Phase 5, Schritt 1 (Commit `ed0f7ec`).

| Skin (Format) | Formular, Größe | verschieden | Ursache der Rest-Abweichung |
|---|---|---|---|
| mitgelieferter Skin, dunkles Hauptfenster mit angedockter Playlist (ACS5) | Hauptformular 369×198 | 0,07 % | Kantenpixel; erfüllt |
| älterer Skin mit festem Fenster (ACS3 B, umgewandelt) | Hauptformular 491×418 | 0,54 % | nur Text in der unteren Leiste (Text folgt später) |
| mitgelieferter Skin mit Farbressourcen (ACS5) | Hauptformular 920×640 | 98 % | `Color.ID` nicht aufgelöst (§7.1), falsche Mindestgröße |
| eigener umgewandelter ACS4-Skin, großes Fenster | Hauptformular 964×593 | 58 % | Mindestgröße (§7.2), danach Folgefehler |

Die Regeln der §§ 2–4 sind damit für einfache Formulare bestätigt; bestätigt ist insbesondere
9-Slice mit Ecken, Einzelbild 0 von Schaltflächen und ZOrder. Folgende Punkte werden korrigiert
bzw. neu aufgenommen:

### 7.1 Farben aus dem Ressourcen-Verzeichnis
- Eine Farbe kann statt `value` ein Unterelement `ID` tragen (`<property name="Color"><property
  name="ID" value="Skin.Color.…"/></property>`). Die ID verweist auf einen Eintrag im
  Ressourcen-Verzeichnis des Schemas (`skin/properties/resources/item`, Eigenschaften `ID`,
  `ResourceClassName`, `Resource`).
- Einträge der Klasse `TACLResourceColor` enthalten unter `Resource` entweder `Value` (ARGB)
  oder wieder eine `ID` (Verweis auf einen anderen Farbeintrag, auch mehrstufig).
- Das Verzeichnis enthält außerdem Schriften (`TACLResourceFont`, `TASEFont`) und Texturen
  (`TACLResourceTexture`, `TASETexture` mit `value`/`link` und Zusatzattributen).
- Die vollständige Beschreibung folgt in `skin-resources.md` (Phase 5, Schritt 2). Bis dahin:
  Farb-IDs über die `Value`/`ID`-Kette auflösen; unbekannte ID → keine Fläche.

### 7.2 Mindestgröße des Fensters
- Beobachtung: Ein Hauptformular, dessen `laBottom`-Kinder `SizeMinimal` mit großer Breite
  (z. B. 1150) und dessen `laRight`-Kinder `SizeMinimal` mit großer Höhe (z. B. 766) tragen,
  lässt sich in AIMP auf 964×593 verkleinern, also kleiner als diese Werte.
- Regel [UNBESTÄTIGT]: Bei `laTop`/`laBottom` zählt für den Platzbedarf des Elternobjekts nur die
  Höhe aus `SizeMinimal`, bei `laLeft`/`laRight` nur die Breite. Die Ausdehnung quer zur
  Ausrichtung folgt dem Elternobjekt. Das korrigiert die Übergangslösung zu Rückfrage 32.
- Woraus sich 964×593 genau ergibt, ist noch offen (passt zu den Texturgrößen der Rahmenteile).
  Das Spec-Team prüft es mit einem eigenen Testskin.

### 7.3 Anfangsgröße
- Ein Formular im Schema kann `InitialSize` tragen (`value="B,H"`). AIMP öffnet das Fenster in
  dieser Größe, begrenzt auf Mindest- und Höchstgröße (Beispiel: `InitialSize` 920,640 bei einer
  Höchstbreite von 369 ergibt 369×640). Ohne `InitialSize` gilt die Mindestgröße [UNBESTÄTIGT].
- `skin-render` ohne `--size` soll daher die Anfangsgröße verwenden.

## Testfälle (synthetisch)
1. Formular 200×100. Darin: ein `laTop`-Kind mit Höhe 20, ein `laLeft`-Kind mit Breite 30 und
   `AlignmentLevel` 1, ein `laClient`-Kind.
   - Erwartung: (0,0,200,20), (0,20,30,80) und (30,20,170,80).
2. `PlaceInfo`-Tabelle §3 mit W = 300 für alle vier Ankerkombinationen. Beispiel: anchors
   `0,1,0,0`, margins `100,0,100,0`, Size `50,10`, Entwurfsbreite 250 → x = 125.
3. 9-Slice: Ein 10×10-Bild mit Rändern 3 in ein 30×20-Rechteck. Die Ecken sind gleich dem
   Original, die Kanten gestreckt bzw. gekachelt je Streckmodus.
4. PARGB-Mischung: halbtransparentes Rot über Blau ergibt den erwarteten Wert.
5. `ClipChildren`: Ein Kind ragt über die Elterngrenze und wird beschnitten bzw. nicht.
