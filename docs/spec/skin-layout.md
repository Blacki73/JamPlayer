# Spec: Layout und Zeichnen von Formularen

**Zweck:** Wie die Skin-Engine aus dem Objektbaum eines Formulars (`skin-object-model.md`)
Rechtecke berechnet und das Formular zeichnet. Grundlage für Phase 5, Schritt 1: ein Formular
ohne Fenster als Bild rendern und mit AIMP vergleichen.

**Stand:** 2026-12-21 · Spec-Team · Version 0.23 (Entwurf; v0.23: §7.20 Rating mit Wert und Bedienung; v0.22: §7.16 Einzelbilder des Balance-Reglers; v0.21: §7.16 Fortschritt der Balance von der Mitte; v0.20: §7.16 SliderMasked letztes Einzelbild = Wertekarte; v0.19: §7.16 SeekBar-Fortschritt abgeschnitten; v0.18: §7.16 Schieberegler, §7.17 Cover ohne Titel; v0.17: §7.15 Rating; v0.16: §7.14 LayoutSplitView; v0.15: §4.1 zwei Durchgänge; v0.14: §2.2 Schritt 4 quer zur Ausrichtung; v0.13: §7.12 Dock ohne Untergrenze, §7.13 Schieber geklärt; §2.3 korrigiert, §7.2 Ruhezustand, §7.6–§7.12; Bildvergleich und Testskins in §7, Regeln mit
[UNBESTÄTIGT] werden weiter über den Bildvergleich, §6, geprüft)

## Quellen
- Hilfe des AIMP Skin Editors 5.40, gelesen am 2026-12-12 in der Referenzumgebung (öffentliche
  Dokumentation, PROCESS.md Regel 4), sinngemäß wiedergegeben. Seiten:
  - `editor_placeinfo` und Beispiele 1–3
  - `layout_item`, `layout_container`, `layout_texture`
- Häufigkeit der Layout-Eigenschaften in den ACS5-Skins der Stichprobe (5 Dateien, 58 Dokumente),
  als Daten.
- Beobachtung in AIMP: Fenstergrößen umgewandelter Skins (`skin-migration.md` §7c).
- Beobachtung in AIMP mit eigenen Testskins und Bildvergleich (2026-12-12, §7). Die Testskins und
  Fotos bleiben lokal.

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
| `LayoutDirection` | `ldHorizontal`, `ldVertical`, `ldDefault`: Wie mehrere `laClient`-Kinder nebeneinander bzw. untereinander liegen. `ldDefault` nach der Hilfe-Regel unten; an der Wurzel `layout` gilt `ldHorizontal` (v0.11, korrigiert v0.10: beobachtet sind zwei Dock-Bereiche in einer Kette aus `laClient`-Containern bis zur Wurzel, die in AIMP nebeneinander liegen) | `ldDefault` |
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
- Sonst gilt die Richtung des Elternobjekts. Das ist die berechnete Richtung, nicht dessen
  Angabe. Ganz oben, an der Wurzel `layout`, gilt `ldHorizontal` (v0.11).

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
     - Jedes bekommt seine Wunschgröße. Der Rest in `LayoutDirection` wird **im Verhältnis
       der Wunschgrößen** verteilt (v0.12). Ein Kind mit Wunschgröße 0 bekommt nichts. Haben
       alle Wunschgröße 0, wird gleich verteilt [UNBESTÄTIGT].
       - Beobachtet: Wunschbreiten 579 und 318 bei 13 freien Pixeln ergeben in AIMP etwa
         +8 und +5.
       - Wunschbreiten 579 und 128 bei 203 freien Pixeln ergeben 745 und etwa 165 (Messung
         an der Kante ±1 Pixel), ebenso bei einem Testskin.
       - Ein leeres `laClient`-Objekt neben einem anderen bekommt die Breite 0.
       - Rundung: Bruchteile abschneiden, der Rest geht an das letzte Kind [UNBESTÄTIGT].
     - Quer zu `LayoutDirection` bekommt jedes Client-Kind die volle Ausdehnung.
     - **`SizeMaximal` kleiner als der zugeteilte Platz (v0.12):** Das Kind bekommt seine
       Höchstgröße und wird im zugeteilten Platz **mittig** gesetzt. Der Überschuss bleibt
       leer. Ein Wert 0 in `SizeMaximal` heißt „unbegrenzt“ in dieser Richtung.
       - Beobachtet: Container `laClient` mit `SizeMinimal` = `SizeMaximal` = 310,0 auf 510
         Pixeln Platz. In AIMP liegen seine Knöpfe 100 Pixel weiter rechts als am linken
         Rand.
4. Die Größe wird auf `SizeMinimal` und `SizeMaximal` begrenzt. Bei `AllowResizeBy… = False`
   bleibt die Wunschgröße in dieser Richtung fest.
   - **(v0.14)** Das gilt nur **in der Richtung der Ausrichtung**: bei `laTop`/`laBottom` für die
     Höhe, bei `laLeft`/`laRight` für die Breite. Quer dazu bekommt das Kind immer die volle
     Ausdehnung von R, auch wenn `SizeMaximal` (oder `SizeMinimal`) dort kleiner ist.
     - Beobachtet (`JAMTEST-TC2`): `laTop`-Container mit `SizeMinimal` = `SizeMaximal` = 200,30
       in 400 Breite. In AIMP ist er 400 breit: vier Registerkarten zu 80 sind sichtbar, das
       darin verankerte Element ist 400 breit.
     - Für `laLeft`/`laRight` sinngemäß [UNBESTÄTIGT].

### 2.3 Wunschgröße und Mindestgröße
- **Wunschgröße** eines Hintergrundobjekts (v0.4, beobachtet in AIMP, §7.4): je Richtung das
  Maximum aus
  - der eigenen Vorgabe: `SizeMinimal`, falls gesetzt, sonst die Größe eines Einzelbilds seiner
    `Texture`, sonst 0, und
  - dem **Platzbedarf der sichtbaren Kinder**. Er gilt immer, nicht nur bei `AutoSize`.
- **Platzbedarf der Kinder:** Die Kinder werden in umgekehrter Reihenfolge von §2.2 Schritt 2
  verarbeitet, also von innen nach außen.
  1. Start mit dem Bedarf der Client-Kinder. Bei mehreren summiert er sich in `LayoutDirection`;
     quer dazu gilt das Maximum. Ohne Client-Kind: 0×0.
  2. Für jedes `laTop`/`laBottom`-Kind: Höhe += Wunschhöhe des Kindes + oberer + unterer Rand;
     Breite = max(Breite, Wunschbreite + linker + rechter Rand).
  3. Für jedes `laLeft`/`laRight`-Kind sinngemäß mit vertauschten Richtungen.
- `SizeMaximal` begrenzt das Ergebnis, außer wenn es kleiner als das Ergebnis ist [UNBESTÄTIGT].
  Die Bedeutung von `AutoSize` ist damit offen; vermutlich schrumpft das Objekt dann auf den
  Bedarf der Kinder, statt zu wachsen [UNBESTÄTIGT].
- Die **Mindestgröße des Formulars** ist die Wunschgröße der Wurzel.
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
**(v0.15, ersetzt die frühere Reihenfolge „Hintergrund, Hintergrund-Kinder, Steuerelemente“ je
Objekt.)** Ein Formular wird in **zwei Durchgängen** über den ganzen Baum gezeichnet:
1. **Hintergründe:** Für jedes Hintergrundobjekt (Layout-Element), Eltern vor Kindern, Kinder in
   der Reihenfolge von §3:
   - seine `Color`, falls gesetzt;
   - seine `Texture` bzw. `Skin` (§4.2).
2. **Steuerelemente:** Für jedes Hintergrundobjekt in derselben Reihenfolge (Eltern vor
   Kindern) seine Steuerelemente (untereinander nach `ZOrder`, sonst Dokumentreihenfolge).
   Steuerelemente eines Elternobjekts liegen damit **unter** den Steuerelementen seiner
   Hintergrund-Kinder, aber **über** deren Hintergründen.

Beobachtet (`JAMTEST-ZO`):
- Container `Outer` mit einem Kind `Inner` (`laLeft`, gelb) und eigenen Steuerelementen
  (`Panel` rot, `Animator` blau).
- `Inner` hat ein `Panel` (grün).
- AIMP zeigt Rot und Blau über Gelb, Grün über Rot und Blau.
- Die Reihenfolge im Dokument (`items` vor `controls`) ändert daran nichts.

Katalog: WMP12BetaX legt deckende `Animator`-Elemente des äußeren Containers über die Fläche der
Registerkarten, Schnellsuche und Knöpfe in inneren Containern. AIMP zeigt die inneren
Steuerelemente darüber.
- Ein Steuerelement mit eigenen `controls` zeichnet diese direkt nach sich selbst
  [UNBESTÄTIGT].
- Eingedockte Formulare (§7.12) gelten als Hintergrund-Kinder des Dock-Bereichs
  [UNBESTÄTIGT].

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
Skalierung ab 0.13.0: `ui-scaling.md`.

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
| eigener umgewandelter ACS4-Skin, großes Fenster | Hauptformular 964×593 | 58 % | Sichtbarkeit über Bindings nicht ausgewertet (§7.2), daher falsche Mindestgröße |

**Stand nach Schritt 2e** (Commit `93a3ef5`), mit zusätzlich maskierten Einbindungen
(`control link=…`) und Animationen:

| Skin (Format) | Formular, Größe | verschieden |
|---|---|---|
| mitgelieferter Skin, dunkles Hauptfenster (ACS5) | Hauptformular 369×198 | 0,000 % |
| älterer Skin mit festem Fenster (ACS3 B) | Hauptformular 491×418 | 0,063 % (Text) |
| eigener umgewandelter ACS4-Skin, großes Fenster | Hauptformular 964×593 | 0,249 % |
| eigener umgewandelter ACS4-Skin mit Lichteranimation | Hauptformular 380×190 | 0,000 % (Animation maskiert) |
| mitgelieferter Skin mit Farbressourcen | Hauptformular 920×640 | 76 % |
| fremder ACS5-Skin, Fenster mit vielen Bereichen | Hauptformular 752×511 | 83 % |

- Bei den beiden letzten Skins ist die Kopfzeile richtig. Die Abweichung kommt vom Inhalt
  eingebetteter Formulare (Musikbibliothek, Playlist) und vom Text. Beides folgt in späteren
  Schritten.
- **Ergänzung zu §6:** Masken gelten auch für `control link=…` und für Bereiche, die Timer oder
  Skripte animieren.

Die Regeln der §§ 2–4 sind damit für einfache Formulare bestätigt; bestätigt ist insbesondere
9-Slice mit Ecken, Einzelbild 0 von Schaltflächen und ZOrder. Folgende Punkte werden korrigiert
bzw. neu aufgenommen:

### 7.1 Farben aus dem Ressourcen-Verzeichnis
- Eine Farbe kann statt eines Werts einen Verweis `ID` auf das Ressourcen-Verzeichnis tragen.
  Auflösung, Deckkraft (`Opacity`) und die Schreibweise der Zahlen stehen in
  `skin-resources.md` §3. Wichtig für das Zeichnen:
  - Die Elementfarbe im Attribut `value` ist vorzeichenbehaftet; ein Wert ≥ 2³¹ zeichnet nichts.
  - Alpha 0 zeichnet nichts.
- Steuerelemente der Klasse `Panel` zeichnen ihre `Color` als Fläche (beobachtet). Für andere
  Steuerelementklassen bleibt das offen (Rückfrage 35).
- Texturen mit `ColorMode`/`ColorID` werden vor dem Zeichnen eingefärbt
  (`skin-resources.md` §4.3).

### 7.2 Mindestgröße und Sichtbarkeit über Bindings
- **Korrektur zu v0.2:** `SizeMinimal` zählt auch quer zur Ausrichtung. Die Regel aus §2.3 gilt
  unverändert, die Übergangslösung zu Rückfrage 32 ist richtig.
  - Beobachtet mit einem eigenen Testformular: `laTop` 0,30; `laBottom` 600,20; `laRight` 40,500;
    `laLeft` 30,400; `laClient` 100,100.
  - AIMP lässt sich nicht unter 600×550 verkleinern. Das ist genau der Wert nach §2.3.
- **Ursache der Abweichung beim großen ACS4-Skin:** Die Rahmenteile mit großem `SizeMinimal`
  sind dort per Binding unsichtbar:
  `<link Source="SkinSize" SourcePin="Position" TargetPin="Visibility" Expression="Value=1"/>`.
  - `SkinSize` ist ein Provider des Skins der Klasse `LogicalOperatorCounter` mit `Module` = 3.
  - Seine Anfangsposition ist `PositionDefault`, Vorgabe 0 (`skin-data-providers.md` §9).
  - Also sind nur die Teile mit `Value=0` sichtbar.
- **Neue Regel:** Vor dem Layout wird für jedes Objekt mit einem Binding auf den Pin
  `Visibility` der Anfangswert ermittelt. Bei 0 ist das Objekt unsichtbar und zählt weder für
  das Layout noch für die Mindestgröße.
  - Der Ausdruck (`Expression`) wird nach `skin-binding-expressions.md` ausgewertet, mit dem
    Anfangswert der Quelle als `Value`.
  - Quellen:
    - Provider des Skins (`skin/providers`) liefern ihren Anfangswert (§9 der Provider-Spec).
    - Eingebaute Quellen mit einem Eintrag in `skin-data-providers.md` §10 (Ruhezustand)
      liefern diesen Wert (v0.6). Dazu gehört `IsActive` von Objekten (0).
    - Andere Quellen, die die Engine noch nicht anbietet, lassen das Objekt sichtbar. Das ist
      eine Übergangslösung und weicht von `skin-data-providers.md` §8 ab.

### 7.3 Anfangsgröße
- Ein Formular im Schema kann `InitialSize` tragen (`value="B,H"`). AIMP öffnet das Fenster in
  dieser Größe, begrenzt auf Mindest- und Höchstgröße (Beispiel: `InitialSize` 920,640 bei einer
  Höchstbreite von 369 ergibt 369×640). Ohne `InitialSize` gilt die Mindestgröße [UNBESTÄTIGT].
- `skin-render` ohne `--size` soll daher die Anfangsgröße verwenden.

### 7.4 Platzbedarf der Kinder (v0.4)
- Testformular, Wurzel ohne Vorgaben, Kinder in dieser Reihenfolge:
  - `T`: `laTop`, ohne Größe, mit einem `laLeft`-Kind 30×60;
  - `L`: `laLeft`, ohne Größe, mit einem `laTop`-Kind 150×40;
  - `L2`: `laLeft`, ohne Größe, mit einem `laTop`-Kind ohne Größe, aber mit einer Textur von
    29×38;
  - `L3`: `laLeft` mit `SizeMinimal` 50,0, mit einem `laTop`-Kind 120×20;
  - `Cc`: `laClient` 100×100.
- AIMP: Mindestgröße 399×160. T ist 60 hoch, L 150, L2 29 und L3 120 breit; Cc ist 100 hoch.
  Das entspricht genau §2.3 v0.4. Insbesondere überwiegt der Bedarf der Kinder `SizeMinimal`.
- Nebenbefund [UNBESTÄTIGT]: Bei beiden Testformularen ließ sich das Fenster in der Höhe nicht
  über die Mindesthöhe vergrößern, in der Breite schon. Das Anfangsmaß aus `InitialSize`
  wurde in der Höhe ebenso begrenzt. Ursache offen; mitgelieferte Skins wachsen in der Höhe
  über die angedockte Playlist.

### 7.5 `AutoHide` und Bindings zwischen Objekten (v0.4)
- **Bindings zwischen Objekten:** Die Quelle eines Bindings kann auch ein Objekt des Formulars
  sein, gesucht über seinen Namen. Beispiel:
  `<link Source="mwCaptionLayoutSwitcher" SourcePin="Visibility" TargetPin="Visibility" Expression="NOT Value"/>`.
  Der Pin `Visibility` eines Objekts liefert 1, wenn es nach §2.2 Schritt 1 sichtbar ist, sonst 0.
- **`AutoHide`** = True mit `AutoHideParentSizeThreshold` = N: Das Objekt ist unsichtbar, wenn
  die Ausdehnung seines Elternobjekts kleiner als N ist.
  - Bei `laLeft`/`laRight` zählt die Breite des Elternobjekts. Beobachtet an einem
    mitgelieferten Skin: Elternbreite 910, Höhe 153, N = 890; AIMP zeigt das Objekt.
  - Bei `laTop`/`laBottom` zählt sinngemäß die Höhe [UNBESTÄTIGT].
  - Ein Objekt mit `AutoHide` zählt nicht zur Mindestgröße des Elternobjekts [UNBESTÄTIGT];
    sonst könnte das Fenster nie unter N schrumpfen.
- **Ablauf:**
  1. Layout mit den Sichtbarkeiten aus §7.2 berechnen.
  2. `AutoHide` mit den berechneten Elterngrößen auswerten.
  3. Bindings, die die Sichtbarkeit von Objekten als Quelle nehmen, neu auswerten (v0.11):
     **der Reihe nach** in Dokumentreihenfolge. Jedes Binding sieht die schon aktualisierten
     Werte der vorher ausgewerteten Objekte, nicht die Werte vom Anfang des Durchlaufs.
     - Beobachtet: Zwei Container binden sich gegenseitig (`Main`: `Main2.Visibility`,
       `Value=0`; `Main2`: `Main.Visibility`, `Value=0`), `Main` steht zuerst. AIMP zeigt
       `Main2`, nicht `Main`. Der Reihe nach ausgewertet ergibt sich: `Main` = 0, weil
       `Main2` anfangs 1 ist; dann `Main2` = 1. Das ist stabil.
     - Gleichzeitig ausgewertet würden beide Werte bei jedem Durchlauf kippen.
     - Das Layout, das gezeichnet wird, muss zu den Sichtbarkeiten am Ende passen. Auch nach
       einem Abbruch wegen der Grenze wird mit den letzten Werten noch einmal angeordnet.
  4. Hat sich eine Sichtbarkeit geändert, Layout neu berechnen und ab Schritt 2 wiederholen.
     Höchstens 4 Durchläufe, dann mit Warnung abbrechen.

### 7.6 `LayoutTabbedGroup` (v0.5)
- Laut Hilfe (`layout_tabbedgroup`, sinngemäß) ist von den Containern in einer Tabbed Group immer
  nur einer sichtbar. Die Gruppe steuert dabei nicht die Sichtbarkeit anderer Hintergrundobjekte.
- **Regel:**
  - Aktive Seite ist das erste Kind in Dokumentreihenfolge, das nach §7.2/§7.5 sichtbar ist.
    Alle anderen Kinder sind unsichtbar.
  - Die aktive Seite bekommt das ganze Innenrechteck der Gruppe, unabhängig von ihrer
    `Alignment`.
  - Der Platzbedarf der Gruppe ist der der aktiven Seite [UNBESTÄTIGT].
  - Der Pin `Visibility` der übrigen Kinder liefert 0.
- **Beobachtet:** Bei einem älteren Skin hat die Gruppe vier Kinder ohne Bindings. AIMP zeigt nur
  das erste, die Playlist, über die volle Fläche.
- **Daten:** 33 Gruppen in der ACS5-Stichprobe.
  - 17 Gruppen haben Kinder, die alle ein Binding auf `Visibility` tragen. So schaltet der Skin
    die Seiten um.
  - 16 Gruppen haben Kinder ohne solche Bindings; dort gilt das erste Kind.
- `Animation` und `AnimationTime` betreffen nur den Seitenwechsel und haben im Ruhebild keine
  Wirkung.

### 7.7 Binding auf `State` an Hintergrundobjekten (v0.7)
- Ein Binding mit `TargetPin="State"` an einem Hintergrundobjekt wählt das Einzelbild seiner
  `Texture`: Einzelbild = Wert, begrenzt auf 0 … Anzahl−1. Das ist sinngemäß das Hilfebeispiel
  „background objects visibility control (Method 1)“: Die Textur hat zwei Einzelbilder, das
  Binding schaltet beim Andocken der Playlist um.
- **Beobachtet:** Ein mitgelieferter Skin hat ein Hintergrundobjekt mit zwei Einzelbildern und
  dem Binding `PlaylistFrameSite.Visibility` → `State`. Im Referenzfoto ist die Playlist
  angedockt und Einzelbild 1 zu sehen.
- In den Daten gibt es 231 solche Bindings an Hintergrundobjekten, 11 davon mit der Quelle
  `PlaylistFrameSite`.
- Ohne Binding bleibt es bei Einzelbild 0 (§4). Andere `TargetPin` an Hintergrundobjekten
  (`Action`, `Accessibility`) haben im Ruhebild keine Wirkung.

### 7.8 Mehrere Objekte oberster Ebene (v0.8)
- `layout` selbst ist der Wurzel-Container des Formulars. Die `item`-Elemente unter
  `layout/items` sind seine Kinder und werden nach §2.2 angeordnet; die Vorgabe ist wie
  überall `laTop`.
- `layout`-Attribute wie `AllowResizeByWidth`/`AllowResizeByHeight` gelten für diesen
  Container. Die Mindestgröße des Formulars ist seine Wunschgröße (§2.3).
- Bei einem einzigen Kind ändert sich nichts gegenüber v0.7: Das Kind bekommt die volle
  Breite und seine Wunschhöhe, und das Formular ist genau so groß. Ein `laClient`-Kind füllt
  alles. Damit ist Rückfrage 33 beantwortet.
- **Daten:** Vier Katalog-Skins haben 2 bis 4 Objekte oberster Ebene. Ein Beispiel sind oben
  `Top_area` und `CoverArt_area` (Vorgabe `laTop`), dann `Playlist_area` (`laClient`) und
  `Bottom_area` (`laBottom`). Der Bildvergleich nach der Umsetzung prüft die Regel.

### 7.9 Objektnamen gelten für den ganzen Skin (v0.8)
- Die Quelle eines Bindings kann ein Objekt eines **anderen** Formulars sein. Beispiel: Knöpfe
  des Hauptformulars hängen an `Tus1.Visibility`, `Tus1` ist ein Container im Formular `QFI`.
- Der Wert wird im Ruhezustand jenes Formulars berechnet (Layout in seiner Mindestgröße, §7.2,
  §7.5, §7.6). Das gilt unabhängig davon, ob sein Fenster offen ist.
- **Beobachtet:** Das QFI-Fenster ist zu, `Tus1` ist die erste Seite einer Tabbed Group. Der an
  `Tus1.Visibility` gebundene Hilfe-Knopf ist in AIMP sichtbar.
- Suchreihenfolge: das eigene Formular, dann die übrigen Formulare in Schema-Reihenfolge
  [UNBESTÄTIGT].

### 7.10 Einzelbilder von Steuerelementen im Ruhebild (v0.8)
- Schaltflächen und Umschalter zeichnen das Einzelbild nach `skin-data-providers.md` §5.
  - Der Zustand kommt aus dem Binding auf `State`, sonst ist er 0.
  - Ist das Element nicht verfügbar, wird das Bild „nicht verfügbar“ gezeichnet, sonst
    „normal“. Maus und Druck gibt es im Ruhezustand nicht.
- Nicht verfügbar ist ein Element, wenn ein Binding auf `Accessibility` 0 liefert oder wenn
  die über `TargetPin="Action"` gebundene Aktion nicht verfügbar ist.
- **Beobachtet:** Die Blätterknöpfe einer Registerleiste hängen an
  `PlaylistTabs1.ScrollDown`/`ScrollUp` → `Action`. Mit nur einer Playlist zeigt AIMP sie im
  Bild „nicht verfügbar“.
- Verfügbarkeit im Ruhezustand: `skin-data-providers.md` §10.

### 7.11 Höchstgröße aus den Kindern (v0.9)
- **Eigene Höchstgröße** eines Objekts je Richtung:
  - `SizeMaximal`, falls gesetzt, sonst unbegrenzt.
  - Bei `AllowResizeBy… = False` gilt in dieser Richtung die Wunschgröße (§2.3).
- **Begrenzung durch Kinder:** Ein Kind kann seinen Container nur quer zu der Seite begrenzen,
  an der es liegt. In seiner Stapelrichtung kann der Container wachsen, der Rest bleibt leer.
  - Ein sichtbares `laTop`/`laBottom`-Kind begrenzt die Breite des Containers auf seine
    Höchstbreite + linken + rechten Rand.
  - Ein sichtbares `laLeft`/`laRight`-Kind begrenzt die Höhe sinngemäß.
  - Ein sichtbares `laClient`-Kind begrenzt beide Richtungen: seine Höchstgröße plus den Platz,
    den die Rand-Kinder in dieser Richtung belegen (wie §2.3).
  - Die Höchstgröße des Containers ist das Minimum aus seiner eigenen und allen
    Begrenzungen. Sie ist nie kleiner als seine Wunschgröße.
- Die **Höchstgröße des Formulars** ist die Höchstgröße des Wurzel-Containers `layout`
  (§7.8). `InitialSize` wird darauf begrenzt (§7.3).
- **Beobachtet:**
  - Pandemic hat oben `Main` (Vorgabe `laTop`, `AllowResizeByWidth = False`, Wunschbreite 369)
    und darunter ein `laClient`-Dock.
  - `InitialSize` ist 920,640, das Fenster in AIMP hat 369×640.
- Ob die Begrenzung auch tiefer im Baum wirkt, ist nur aus der Formularebene abgeleitet
  [UNBESTÄTIGT].
- Das ersetzt die Übergangslösung zu Rückfrage 52.

### 7.12 Eingebettete Formulare in `LayoutDockSite` (v0.9)
- Ein `LayoutDockSite` zeigt das Formular, das in `AllowedForms` als `default` steht.
  - Der Name ist der Name des Layout-Dokuments im Skin, z. B. `PlaylistFrame`,
    `MusicLibraryFrame`.
  - Groß- und Kleinschreibung werden beim Vergleich ignoriert [UNBESTÄTIGT]. Ein Skin nutzt
    `playlistframe` und `ml`, und so heißen dort auch die Dokumente.
- Das Formular wird mit dem Rechteck des Dock-Bereichs als Fenstergröße angeordnet (§2.2) und
  an dieser Stelle gezeichnet, über dem Hintergrund des Dock-Bereichs.
  - Es gelten dieselben Regeln wie für ein eigenes Fenster: Ruhezustand, Masken, `ClipChildren`.
  - Die Fensterrahmen-Funktionen (Ziehen, Größe ändern) entfallen [UNBESTÄTIGT].
- **Wunschgröße des Dock-Bereichs (v0.12, ersetzt v0.9 und v0.10):**
  - Mit eingebettetem Formular: dessen Mindestgröße, berechnet **im angedockten Zustand**
    (`<Formular>.Docked` = 1, §7.5 vollständig angewandt). Davon werden die `ContentExtends`
    abgezogen, in der Breite L + R, in der Höhe T + B. `SizeMinimal` des Dock-Bereichs zählt
    dann nicht.
  - **(v0.13)** „Zählt nicht“ gilt überall: auch beim Anordnen (§2.2) ist `SizeMinimal` des
    Dock-Bereichs keine Untergrenze für sein Rechteck, solange ein Formular eingebettet ist.
    - Beobachtet: Google Play Music V (ACS3, `ControlName` = `PlaylistFrame`, `SizeMinimal`
      296,381, `laClient`). Die Playlist braucht angedockt 296×321 (40 + 25 + 40 + 200 + 16).
      Das Fenster ist 296×497, der Dock-Bereich in AIMP 321 hoch (y 176…496); die untere
      Leiste der Playlist liegt bei y 440…480 im Bild.
    - Ein Dock-Bereich mit 381 Pixeln ragte über das Fenster hinaus, und die untere Leiste
      fehlte.
  - Ohne eingebettetes Formular: `SizeMinimal` wie bei jedem Hintergrundobjekt.
  - Beobachtet mit Testskins (EuphoriaLux_NY: `Main` 190 hoch, Dock mit `SizeMinimal` 380,216):
    - Eingebettetes Formular mit Mindestgröße 300,300: Das Fenster wird 380×490.
    - Mit 100,100: Das Fenster wird 380×290. Die 216 des Docks zählen also nicht.
  - Das Original hat 380×406. Allein gerendert ist die Playlist 240 hoch, weil ihre Leiste
    `PlsTopDock` (24, `Docked` mit `NOT Value`) sichtbar ist. Angedockt fehlt sie: 216. Die
    Regel aus v0.9 war richtig, nur der Zustand war falsch; v0.10 war falsch.
  - Abzug der `ContentExtends`: abgeleitet aus der Aufteilung nach §2.2 (v0.12) in zwei
    Testskins (Mindestbreite 140, Extends 6+6 bzw. 2+8 ergeben die Gewichte 128 bzw. 130)
    [teilweise beobachtet].
- **Pin `Docked` des Formulars (v0.10):** 1, solange das Formular in einem Dock-Bereich
  eingebettet ist, sonst 0. Skins blenden damit die eigene Titelleiste des Formulars aus
  (`Source="PlaylistFrame" SourcePin="Docked" TargetPin="Visibility" Expression="NOT Value"`).
  Werte im Ruhezustand: `skin-data-providers.md` §10 v0.7.
- **Sichtbarkeit:** Der Dock-Bereich zeigt sein Formular, wenn er selbst sichtbar ist.
  - Das Formular gilt dann im Ruhezustand als sichtbar (`<Formular>.Visible` = 1, siehe
    `skin-data-providers.md` §10 v0.6).
  - Beobachtet: Bliss 4K zeigt beim ersten Anwenden die Musikbibliothek und die Playlist
    nebeneinander in den beiden Dock-Bereichen des Hauptfensters.
- Dynamische Inhalte des eingebetteten Formulars (Playlist-Einträge, Texte) gehören zu den
  maskierten Klassen des Bildvergleichs. Gezeichnet werden müssen Hintergründe, Texturen und
  Knöpfe.
- Ein Formular, das in einem Dock-Bereich eingebettet ist, öffnet kein eigenes Fenster.
- **`ContentExtends` (v0.11)** am Dock-Bereich: `value="L,T,R,B"`, ohne Angabe 0,0,0,0.
  - Das eingebettete Formular wird in einem Rechteck angeordnet, das um diese Werte über das
    Rechteck des Dock-Bereichs hinausgeht: links um L, oben um T, rechts um R, unten um B.
  - Gezeichnet wird nur, was im Rechteck des Dock-Bereichs liegt.
  - Zweck laut Hilfe (`layout_docksite`, sinngemäß): Der Rand zwischen Fensterkante und
    Inhalt, etwa ein Schatten, soll nach dem Andocken nicht zu sehen sein.
  - Beobachtet mit Testskins in AIMP: Ein Dock-Bereich hat `ContentExtends` 6,6,6,6. Das
    Formular hat einen Wurzel-Container mit einem `laTop`-Kind der Höhe 10 und einem
    `laClient`-Kind mit Rand 20. Sichtbar sind 4 Pixel des oberen Kindes, das Client-Kind
    beginnt 14 Pixel innerhalb des Docks.
  - Mit 2,4,8,16 beginnt das Client-Kind 18, 16, 12 und 4 Pixel innerhalb, links, oben,
    rechts und unten. Damit ist die Reihenfolge bestätigt.
  - `BorderWidth`, `SizingHitTestAreaWidth` und `MagnetRectOffsets` des Formulars haben
    darauf keinen Einfluss (beobachtet).
  - Die Wunschgröße des Dock-Bereichs: siehe oben (v0.12).

### 7.13 `ScrollBar` im Ruhebild (v0.11)
- Eigenschaften laut Hilfe (`controls_scrollbar`, sinngemäß):
  - `Skin` ist der Hintergrund.
  - `SkinButtonUp` und `SkinButtonDown` sind die Pfeilknöpfe, `SkinThumb` ist der Schieber.
  - Einzelbilder des Schiebers: normal, Maus darüber, gedrückt, nicht verfügbar.
- `Orientation`: `oVertical` oder `oHorizontal`. Ohne Angabe gilt `oVertical` [UNBESTÄTIGT];
  alle beobachteten Leisten ohne Angabe sind senkrecht.
- **Zeichnen:**
  1. `Skin` als Textur über das ganze Rechteck des Elements, nach den Regeln für Texturen
     (`skin-image-formats.md`). Beobachtet: gestreckt über die volle Höhe, auch unter den Knöpfen.
  2. `SkinButtonUp` oben bzw. links, `SkinButtonDown` unten bzw. rechts. Größe je Knopf ist ein
     Einzelbild, quer zur Richtung auf die Breite bzw. Höhe der Leiste gestreckt [UNBESTÄTIGT].
     Einzelbilder wie bei Schaltflächen (`skin-data-providers.md` §5).
  3. Der Schieber wird nur gezeichnet, wenn es etwas zu blättern gibt.
     - **Geklärt (v0.13):** Der vermeintliche Schieber über die ganze Bahn in WMP11Beta ist der
       Hintergrund `Skin`. Seine Pixel stimmen Zeile für Zeile mit dem Bild überein, nicht mit
       einem Einzelbild von `SkinThumb`. Er füllt die Leiste nach `skin-image-formats.md` v1.9
       §3 (alle Zeilen gleich). Im Ruhezustand gibt es also in keinem beobachteten Skin einen
       Schieber.
- **Ruhezustand:** Die Playlist ist leer, also gibt es keinen Schieber.
  - Die Knöpfe zeigen Einzelbild 0. In allen beobachteten Skins sind Bild 0 und Bild 3
    („nicht verfügbar“) gleich, ob AIMP 0 oder 3 wählt, lässt sich nicht unterscheiden.
    Gezeichnet wird 0.
  - Beobachtet an zwei Skins: Die Pfeile von AIMP stimmen pixelgenau mit Einzelbild 0 überein.
- Bilder, die im Skin fehlen, werden nicht gezeichnet.

### 7.14 `LayoutSplitView` (v0.16)
Ein `LayoutSplitView` mit genau zwei sichtbaren Kindern, von denen eines `laClient` ist,
legt zwischen beide eine **Teilerspur** (Hilfe `layout_splitview`: „fixed mode“).
- Das andere Kind (z. B. `laLeft`) wird wie in einem einfachen Container gelegt (§2.2) und
  behält seine Größe.
- Direkt anschließend, auf der Seite des `laClient`-Kinds, folgt die Teilerspur. Ihre Dicke ist
  bei `laLeft`/`laRight` die **Breite**, bei `laTop`/`laBottom` die **Höhe** von Einzelbild 0
  der Textur `TextureSplitter`. Quer dazu reicht sie über den ganzen Inhalt des SplitView.
- Das `laClient`-Kind bekommt den Rest.
- Gezeichnet wird `TextureSplitter` (Einzelbild 0, Ränder A, Streckmodus wie §4.2) in die
  Teilerspur, im Durchgang der Hintergründe (§4.1) nach `Color`/`Texture` des SplitView.
- Ohne `TextureSplitter` oder mit leerem Bild ist die Spur 0 dick [UNBESTÄTIGT].
- Beide Kinder `laClient` („float mode“), ein Kind unsichtbar oder mehr als zwei Kinder: wie ein
  einfacher Container [UNBESTÄTIGT für „float mode“].
- **Ein Kind übrig (v0.6, Antwort 539):** Ist von zwei Kindern nur eines sichtbar – auch wenn der
  andere ein leerer oder wegen Abdockens verborgener `LayoutDockSite` ist –, bekommt das sichtbare
  Kind den ganzen Inhalt des SplitView, die Teilerspur entfällt, und `SizeMinimal` des verborgenen
  Kinds zählt nicht zur Mindestgröße. Beispiel M5: `LayoutDockSite1` (ml) und `LayoutDockSite`
  (playlistframe, `AlignmentLevel` 1), beide laClient; nach dem Abdocken der Playlist füllt `ml`
  die ganze Breite.

Beobachtet (Bliss 4K, `TextureSplitter` → 1×37, oben 4 Zeilen (222, 226, 226), darunter
(64, 64, 64), Ränder A 0,0,0,35):
- `mlClientArea` (4, 192, 589, 444):
  - `mlTreePane` (`laLeft`) 4..203;
  - Teiler bei x 204 über y 192..635, davon 192..602 hell, 603..635 dunkel;
  - `mlTablePane` (`laClient`) ab x 205; Spalten, Filterknöpfe und Texte der Tabelle liegen in
    AIMP 1 Pixel weiter rechts als ohne Spur.
- `mwDockSites` (5, 158, 910, 477): Teiler bei x 592 über die volle Höhe (444 hell, 33 dunkel),
  Playlist-Dock ab x 593.

### 7.15 `Rating` im Ruhebild (v0.17, beobachtet)
- Die Textur (`Skin`) enthält waagerecht nebeneinander die Einzelbilder eines Sterns (Obsidian
  AIO `Rating_Big_LEFT.Skin`: 80×19, 4 Einzelbilder à 20×19).
- **Größe:** Die Breite des Elements ist **5 × Einzelbildbreite** (5 Sterne), nicht `Size`-Breite;
  die Höhe ist `Size`-Höhe. Platziert wird nach §3 mit dieser Breite.
  - Beleg: Obsidian AIO, `Rating_Big_LEFT`, `PlaceInfo` anchors `0,1,0,0`, margins `54,2,53,8`,
    `Size` `20,19`, Elternobjekt `_LEFT_Section_MARKS` (14,291) 207 breit. AIMP zeichnet 5 Sterne
    mit Tinte x 70…165, y 295…309 → Element bei x 68, 100 breit (54 + (207 − 207)/2 = 54; die
    Entwurfsbreite 54 + 100 + 53 = 207 passt). JamPlayer bis v0.16: ein Stern bei x 108 (Breite 20).
  - Ob `Size`-Breite überhaupt wirkt (z. B. als Mindestbreite), ist offen [UNBESTÄTIGT].
- **Zeichnen:** Bei `Mark` = 0 (Ruhezustand) fünfmal Einzelbild 0 nebeneinander, links beginnend
  am Element, je um die Einzelbildbreite versetzt. Einzelbilder für gesetzte/halbe Sterne und
  „Hot“ sind im Ruhebild nicht zu sehen [UNBESTÄTIGT: Zuordnung der Einzelbilder 1–3].

### 7.16 `Slider` und `SliderMasked` im Ruhebild (v0.18, beobachtet)
Position p (0…1) nach `skin-data-providers.md` §10 (Lautstärke 0,8). Rechteck des Elements
(X, Y, W, H).
- **`Slider`, waagerecht:**
  1. **Bahn:** Einzelbild 0 von `Skin` über das ganze Rechteck (9-Slice nach den Rändern A).
  2. **Fortschritt:** Hat `Skin` mindestens 2 Einzelbilder, wird Einzelbild 1 ebenso über das ganze
     Rechteck gezeichnet und links auf den Bereich bis zur Mitte des Schiebers beschnitten
     [UNBESTÄTIGT: Ende des Beschnitts; in allen Belegen liegt es unter dem Schieber]. Mit nur
     einem Einzelbild (Obsidian AIO, `pfmReplace`) gibt es keinen Fortschritt.
  3. **Schieber:** Einzelbild 0 von `SkinThumb`, Breite tw = Einzelbildbreite,
     x = X + **round(p · (W − tw))**, y = Y + round((H − th) / 2) [UNBESTÄTIGT: senkrecht; in den
     Belegen ist th = H, außer WMP11Beta mit H 14, th 13 → +1].
  - Belege (Lautstärke 0,8; Schieber pixelgleich gefunden):

    | Skin | W | tw | round(0,8 · (W − tw)) | beobachtet |
    |---|---|---|---|---|
    | Bliss 4K `mwsVolume` | 160 | 12 | 118 | 118 |
    | Gilly `VolumeBar` | 94 | 21 | 58 | 58 |
    | Obsidian AIO `VolumeBar_LEFT` | 196 | 53 | 114 | 114 |
    | WMP8 `VolumeBar` | 54 | 16 | 30 | 30 |
    | WMP9 `VolumeBar` | 70 | 9 | 49 (48,8) | 49 |
    | WMP11Beta `VolumeBar` | 65 | 12 | 42 | 42 |

    WMP9 entscheidet für Runden statt Abschneiden.
  - Fortschritt: Gilly (Einzelbild 1 ab x 0, verdeckt bis unter den Schieber) und Bliss 4K
    (orange ab dem Rand A links = 4, durchgehend bis zum Schieber) stimmen pixelgleich.
- **`Slider`, senkrecht** (ohne `Orientation` und W < H, z. B. SnowPie `Volume_slider` 10×30)
  [UNBESTÄTIGT: Erkennung]: Fortschritt wächst von **unten**. Mit `Segmentation` = s wird die
  Fortschrittslänge auf ein Vielfaches von s abgerundet: SnowPie s = 5, 0,8 · 30 = 24 → 20, also
  vier von sechs Segmenten in Einzelbild 1, darüber Einzelbild 0. Einzelbild 2 wird im Ruhebild
  nicht gezeichnet.
- **`SliderMasked`:** Das **letzte** Einzelbild von `Skin` (Index n − 1) ist die **Wertekarte**
  (Graustufen, siehe `ui-behaviour.md` §2.3) und wird **nie gezeichnet**. Das Element zeigt genau
  ein Einzelbild mit Index **min(⌊p · (n − 1)⌋, n − 2)** bei n Einzelbildern (v0.20).
  - Belege: Fantasy `Volume` (102 Einzelbilder 94×94; Bild 101 ist ein Graustufenverlauf mit
    255 Stufen) zeigt pixelgleich Einzelbild 80 bei p = 0,8 (80,8), Einzelbild 100 bei p = 0,995
    (100,5) und Einzelbild **100** bei p = 1 (beobachtet 2026-12-21; v0.19 ergab 101 = die
    Wertekarte, BUG-014). WMP11Beta `SliderMasked` (23 Einzelbilder) Einzelbild 17 bei p = 0,8
    (17,6); dort sind die Bilder 20–22 gleich, p = 1 ist nicht unterscheidbar. Runden (81 bzw.
    18) passt nicht.
  - Bei n = 1 wird Einzelbild 0 gezeichnet [UNBESTÄTIGT].
- **Balance (v0.21, beobachtet):** Ein `Slider` an `prvBalance` zeichnet den Fortschritt nicht von
  links, sondern **von der Mitte (p = 0,5) bis zur Schiebermitte**; bei p = 0,5 gar nicht. Beleg
  Pandemic `BalanceSlider` (121 breit, Schieber 9, `ProgressFillingMode` `pfmReplace`): Balance −50
  → Schieber links bei 28, Fortschritt sichtbar x 34…60 (Schiebermitte 32 bis Mitte 60,5); Balance 0
  → kein Fortschritt. Ob die Regel an `pfmReplace` oder am Provider hängt: [UNBESTÄTIGT];
  Vorschlag: an Pins mit symmetrischem Bereich (Balance), unabhängig vom Füllmodus.
- **Einzelbilder des Balance-Reglers (v0.22, beobachtet und als Daten geprüft):** Beim
  Fortschritt von der Mitte ist **keines** der beiden `Skin`-Einzelbilder eine Bahn. Einzelbild 0
  ist der Fortschritt **links** der Mitte, Einzelbild 1 der Fortschritt **rechts** der Mitte; die
  Bahn kommt aus dem Hintergrund des Elternelements. Gezeichnet wird nur der Ausschnitt zwischen
  Mitte und Schiebermitte, aus dem zur Seite gehörenden Einzelbild an derselben Stelle. Beleg
  Pandemic `BalanceSlider` (`Skin` 121×24, 2 Einzelbilder je 121×12; Einzelbild 0 nur links
  orange, rechts durchsichtig; Einzelbild 1 umgekehrt): Balance −50 → orange x 34…60, +50 → x 60…86,
  0 → nichts. Ob die Regel an `pfmReplace` oder an der Mitte-Regel hängt: [UNBESTÄTIGT];
  Vorschlag: an der Mitte-Regel.
- Im Bildvergleich waren Schieberegler bisher maskiert; ab v0.18 werden sie verglichen.
- **Ergänzung zu §6 (v0.18):** Nicht mehr maskiert werden `Slider`, `SliderMasked`, `SeekBar`,
  `Gauge`, `Rating`, `CoverArtDisplay`; ihr Ruhebild ist festgelegt. Maskiert bleiben Text,
  Zeit-/Ziffernanzeigen, Spektrum, Wellenform, Visualisierung, Animationen, Listen und
  `RunningLine`.

**`SeekBar` (v0.19, Antwort 130 (a)):** wird wie ein waagerechter `Slider` gezeichnet. Ohne
`SkinThumb` ist die Breite des Fortschritts (Einzelbild 1) **⌊p · W⌋** (abgeschnitten). Beobachtet
Pandemic pausiert, p ≈ 0,058, W 339: 19 px (gerundet wären es 20) [UNBESTÄTIGT: eine Probe].

### 7.17 `CoverArtDisplay` ohne Cover (v0.18, beobachtet)
- Hat `Skin` 3 Einzelbilder, zeichnet AIMP im Ruhezustand (kein Cover):
  1. Einzelbild 0 über das Rechteck (Platzhalter; bisherige Umsetzung);
  2. darüber **Einzelbild 2** (Glanz/Rahmen), vormultipliziert überblendet.
- Einzelbild 1 ist in allen Belegen völlig durchsichtig (vermutlich Maske für das Cover)
  [UNBESTÄTIGT].
- Die Attribute `CoverFrame`/`MaskFrame`/`MaskMode` am `Skin` ändern das im Ruhebild nicht:
  Obsidian AIO (`CoverFrame="2" MaskFrame="3" MaskMode="1"`) und Gilly/SnowPie (ohne Attribute)
  verhalten sich gleich.
- Belege: Obsidian AIO `CoverArtDisplay_LEFT` (189×188), Gilly `CoverArt_Display` (91×91),
  SnowPie `CoverArt` (230×230): mit Einzelbild 2 darüber 0 abweichende Pixel, ohne 14 224 / 3 328 /
  1 275.
- Andere Anzahl Einzelbilder: nur Einzelbild 0 [UNBESTÄTIGT].

### 7.20 `Rating` mit Wert und Bedienung (v0.23; Ergänzung zu §7.15)
- **Pandemic** (`ibwTrackRating`, `QFIRating`): `Skin` 13×42, **senkrecht** 3 Einzelbilder je
  13×14 (Element 65×14 = 5 × 13). Einzelbild 0 fast ganz durchsichtig, 1 oranger (gefüllter)
  Stern, 2 grauer Stern.
- **Beobachtet** (Infobox während der Wiedergabe eines unbewerteten Titels, `V3C`): fünf **graue**
  Sterne sichtbar → bei `Mark` = 0 und `MarkAvailable` wird bei Pandemic Einzelbild 2 gezeigt,
  nicht das durchsichtige Einzelbild 0. Ruhezustand ohne Datei (§7.15, Obsidian): Einzelbild 0.
- **Zuordnung (Vorschlag, [UNBESTÄTIGT]):** Einzelbild 0 = keine Datei / nicht verfügbar
  (Ruhezustand), 1 = gesetzter Stern, 2 = nicht gesetzter Stern einer verfügbaren Datei;
  4 Einzelbilder (Obsidian): 3 = Stern unter der Maus. Stern i (0…4): i < Wert → 1, sonst 2.
- **Bindung:** `DisplayValue` ← `Mark` (0…5), `Visibility` ← `MarkAvailable`.
- **Bedienung (Vorschlag):** Maus über Stern k → Vorschau k+1 Sterne (Einzelbild 1, bzw. 3 falls
  vorhanden); Klick setzt k+1; Klick auf den Stern des aktuellen Werts setzt 0. Speichern über
  die Bibliothek (W1).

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
6. Sichtbarkeit über Binding (§7.2): Provider `Z` der Klasse `LogicalOperatorCounter` mit
   `Module` 3. Drei `laBottom`-Kinder mit `SizeMinimal` 100,10, 300,10 und 500,10 und den
   Bindings `Visibility` = `Value=0`, `Value=1` bzw. `Value=2` auf `Z.Position`. Erwartet:
   Mindestbreite 100; nur das erste Kind wird gezeichnet.
7. `Panel` mit `Color`/`Value` `0xFFFF0000` → rote Fläche. Hintergrundobjekt mit
   `Color value="4278190335"` (≥ 2³¹) → keine Fläche.
8. Platzbedarf der Kinder (§2.3 v0.4): das Testformular aus §7.4 ergibt die Mindestgröße
   399×160 und die dort genannten Maße.
9. `AutoHide` (§7.5): Container 600 breit. Kinder: `S` (`laRight`, 10 breit, `AutoHide`,
   Schwelle 500); `A` (`laClient`, Binding `Visibility` von `S.Visibility`); `B` (`laClient`,
   Binding `Visibility` von `S.Visibility` mit `NOT Value`).
   - Bei 600 Breite sind S und A sichtbar, B nicht.
   - Bei 400 Breite sind S und A unsichtbar, B sichtbar.
10. `LayoutTabbedGroup` (§7.6), 300×100:
    - Mit drei Kindern ohne Bindings, je mit `SizeMinimal` 50,50 und eigener Farbe, wird nur
      das erste gezeichnet, und zwar 300×100.
    - Hat das erste Kind ein Binding `Visibility` = 0, wird das zweite gezeichnet.
11. Ruhezustand (§7.2 v0.6): Ein Objekt mit Binding `Visibility` von `prvPlayerState.State` ist
    unsichtbar. Mit `NOT Value` ist es sichtbar. Ein Objekt mit Binding von `X.IsActive`
    (X ist ein Objekt des Formulars) ist unsichtbar.
12. `State` an Hintergrundobjekten (§7.7): Textur mit zwei Einzelbildern (oben rot, unten
    grün). Ein Binding auf `State` mit Wert 1 aus dem Ruhezustand ergibt grün, ohne Binding rot.
13. Mehrere Objekte oberster Ebene (§7.8): `layout` mit `A` (Vorgabe `laTop`, 0,20),
    `B` (`laClient`, 100,50) und `C` (`laBottom`, 0,10). Mindestgröße 100×80. A liegt oben, C
    unten, B dazwischen.
14. Formularübergreifende Quelle (§7.9): Formular `F2` mit einer Tabbed Group aus `P1` und `P2`.
    Im Hauptformular sind Objekte an `P1.Visibility` bzw. `P2.Visibility` gebunden. Erwartet:
    das erste sichtbar, das zweite nicht.
15. Einzelbild „nicht verfügbar“ (§7.10): Button mit 4 Einzelbildern und Binding
    `X.ScrollDown` → `Action`, X ist ein `TabControl`. Gezeichnet wird Einzelbild 3. Ohne
    Binding Einzelbild 0.
16. Höchstgröße (§7.11): `layout` mit `A` (Vorgabe `laTop`, `SizeMinimal` 300,50,
    `AllowResizeByWidth = False`) und `B` (`laClient`, 100,100), `InitialSize` 900,600.
    Erwartet: Fenster 300×600, B ist 300×550.
17. Höchstgröße bei laClient (§7.11): Wurzel mit einem `laClient`-Kind mit `SizeMaximal`
    400,300 und einem `laTop`-Kind der Höhe 20. Erwartet: Formular höchstens 400×320.
18. Dock-Bereich (§7.12): Formular `F1` mit `LayoutDockSite` (`laClient`, `AllowedForms`
    default `f2`) und Formular `F2`, dessen Wurzel eine Farbe zeichnet. F1 in 200×100 rendern.
    Erwartet: Die Farbe von F2 füllt das Rechteck des Dock-Bereichs; F2 bekommt kein eigenes
    Fenster.
19. Dock-Wunschgröße (§7.12 v0.12): `SizeMinimal` des Docks 50,50, Mindestgröße von F2 120,80,
    `ContentExtends` 2,4,8,16. Erwartet: Wunschgröße des Docks 110×60. Zusatz: In F2 ist
    ein Container der Höhe 30 mit `F2.Docked` → `Visibility`, `NOT Value` oben angeordnet.
    Er zählt nicht mit, weil angedockt gerechnet wird.
20. `Docked` (§7.12): F2 hat einen Container `T` mit `F2.Docked` → `Visibility`, `NOT Value`.
    In F1 eingebettet ist T unsichtbar; F2 allein gerendert ist T sichtbar.
21. `ldDefault` (§2.1, v0.11): Wurzel mit zwei `laClient`-Kindern (100,50 und 60,50) in 200×50.
    Erwartet: nebeneinander, Breiten 125 und 75 (Verteilung nach §2.2 v0.12). Dasselbe in einem `laLeft`-Container der
    Größe 50×200 mit zwei `laClient`-Kindern: untereinander.
22. Sichtbarkeit der Reihe nach (§7.5, v0.11): `A` mit Binding `B.Visibility`, `Value=0`, danach
    `B` mit Binding `A.Visibility`, `Value=0`. Erwartet: A unsichtbar, B sichtbar. Das
    Layout passt dazu, und B hat seine Wunschgröße.
23. `ContentExtends` (§7.12): Dock 100×100 mit `ContentExtends` 2,4,8,16. F2 hat ein
    `laClient`-Kind mit Rand 20 in roter Farbe. Erwartet: Rot von x = 18 bis 87, y = 16 bis 95
    (jeweils einschließlich, relativ zum Dock); außerhalb des Docks nichts.
24. `ScrollBar` (§7.13): Leiste 17×100, `SkinButtonUp`/`SkinButtonDown` je 4 Einzelbilder zu
    17×24, Hintergrund 17×10. Erwartet: Hintergrund gestreckt auf 17×100, Pfeil oben y 0–23,
    Pfeil unten y 76–99, jeweils Einzelbild 0, kein Schieber.
25. Verteilung nach Wunschgröße (§2.2 v0.12): Wurzel 1000 breit mit zwei `laClient`-Kindern,
    Wunschbreiten 600 und 200. Erwartet: 750 und 250. Mit 600 und 0: 1000 und 0.
26. `SizeMaximal` mittig (§2.2 v0.12): Wurzel 500×100 mit einem `laClient`-Kind, `SizeMaximal`
    300,0. Erwartet: Kind bei x = 100, 300×100.
27. Dock-Bereich ohne Untergrenze (§7.12 v0.13): Wurzel mit `laTop`-Kind der Höhe 50 und einem
    `LayoutDockSite` (`laClient`, `SizeMinimal` 100,300) mit eingebettetem Formular der
    Mindestgröße 100,100. Erwartet: Formular 100×150, Dock-Bereich (0,50,100,100).
28. SplitView 300×100, Kind A `laLeft` 100 breit, Kind B `laClient`, `TextureSplitter` 3×10
   einfarbig rot: A = (0, 0, 100, 100), Teiler rot bei x 100..102, B = (103, 0, 197, 100). Ohne
   `TextureSplitter`: B = (100, 0, 200, 100).

## Nachtrag (2026-12-31, Antwort 567): `SizeMaximal` 0 und `AllowResizeBy…`
- Eine 0 in einer Richtung von `SizeMaximal` bedeutet dort „keine Obergrenze“, auch wenn
  `AllowResizeByWidth`/`AllowResizeByHeight` = False gesetzt ist: Die Größe ist in dieser Richtung
  frei (folgt der Anordnung). Eine 0 in `SizeMinimal` bedeutet „keine Untergrenze“. Beleg: Charm
  `mwNavigation` (`SizeMinimal`/`SizeMaximal` 310,0, AllowResizeBy… False, laClient) ist in der
  Referenz 310 breit und so hoch wie die Zeile (117) [aus Daten und Bild abgeleitet].
- Ohne `SizeMaximal` hält `AllowResizeBy…` = False weiter die Wunschgröße (§7.11). Ob
  `AllowResizeBy…` bei `laClient`-Kindern sonst wirkt: [UNBESTÄTIGT], bisheriges Verhalten behalten.
