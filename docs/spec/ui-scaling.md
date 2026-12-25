# Spec: Skalierung (HiDPI) (v0.2)

**Stand:** 2026-12-25 · Spec-Team · Entwurf

**Änderungen:** v0.2 nach der Umsetzung (Rückfragen 525–529):
- §3.2: `XDPI` einzelner Bilder ohne Bildsatz wird vorerst nicht ausgewertet; es gilt 96.
- §2: In 0.13.0 gilt ein Faktor für alle Fenster, nämlich der des Hauptfensters.
- Vorgemerkte Nacharbeit:
  - gerätegenaue Textmaße (§3.4);
  - Bitmap-Schriften und Schatten in Gerätepixeln;
  - Faktor je Fenster bei gemischten Bildschirmen;
  - Bearbeiten in der skalierten Editor-Vorschau.

## Quellen
- Entscheidung des Projektinhabers vom 2026-12-24 (Meilenstein 0.13.0). Sein System: 4K-Bildschirm,
  130 % Desktop-Skalierung.
- `skin-binary-xml.md` §6: Bildsätze `imageSet` und die Auswahlregel.
- `skin-image-formats.md` §4.6: `XDPI`.
- `skin-layout.md` §5.
- Beobachtung in der Referenzumgebung am 2026-12-25:
  - AIMP 5.40 unter Wine, Wine-Einstellung `LogPixels` = 144, Skin Messa.
  - Das Hauptfenster blieb 562 × 247 und unverändert gezeichnet (`spec-ref/shots/dpi144-messa.png`).
  - Unter Wine lässt sich das Verhalten von AIMP bei hoher DPI also nicht beobachten.
- Daher sind die Regeln unten **Festlegungen von JamPlayer**, nicht nachgebildetes AIMP-Verhalten.
  Davon ausgenommen ist die Auswahlregel für Bildvarianten, die aus den Skin-Daten stammt.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien.

## 1. Begriffe
- **Skin-Pixel (logisch):** Koordinaten und Größen, wie sie im Skin stehen (Skalierung 100 % =
  96 dpi).
- **Gerätepixel (physisch):** Pixel des Fensterpuffers.
- **Faktor s:** Gerätepixel je Skin-Pixel, z. B. 1,3. Ziel-dpi = 96 · s.

## 2. Herkunft des Faktors
1. **Einstellung „Skalierung“** (Seite Oberfläche):
   - Auswahl „Automatisch“ (Vorgabe), 100 %, 125 %, 150 %, 175 %, 200 % und „Eigener Wert“.
   - Der eigene Wert reicht von 100 % bis 300 % in 5-%-Schritten.
   - Kommandozeile: `--scale <Prozent|auto>`.
2. **Automatisch:**
   - Faktor des Fensters, wie die Fensterschicht ihn meldet (winit `scale_factor`).
   - Unter Wayland mit gebrochener Skalierung (`wp_fractional_scale_v1` und `wp_viewporter`),
     sonst die ganzzahlige Skalierung der Ausgabe.
   - Unter X11 aus `Xft.dpi` (geteilt durch 96).
   - Ist nichts verfügbar, gilt 1,0.
3. Der Faktor wird auf 2 Nachkommastellen gerundet und auf 1,0 bis 3,0 begrenzt.
4. **Wechsel** durch einen anderen Bildschirm, eine geänderte Desktop-Einstellung oder eine
   geänderte Einstellung in JamPlayer:
   - Layout neu berechnen und die Fenstergröße auf logische Größe · neues s setzen.
   - Die linke obere Ecke bleibt, wo sie ist.
   - Angedockte Fenster bleiben angedockt.

## 3. Zeichnen
1. **Layout logisch:** Das Layout wird wie bisher in Skin-Pixeln berechnet. Erst beim Zeichnen
   werden **Kanten** umgerechnet: `x0 = round(x · s)`, `x1 = round((x + w) · s)`, Breite
   `x1 − x0`, ebenso für y. Benachbarte Elemente schließen so ohne Lücke und ohne Überlappung
   aneinander.
2. **Bildvarianten:**
   - Gibt es einen Bildsatz, wird die kleinste Variante mit dpi ≥ Ziel-dpi gewählt, sonst die
     größte. Ohne Bildsatz gilt das Bild selbst mit seinem `XDPI` (fehlt er: 96).
   - Ist Ziel-dpi / Varianten-dpi = 1, wird pixelgenau kopiert.
   - Sonst wird skaliert: beim Verkleinern mit Flächenmittelung, beim Vergrößern bilinear.
   - Bei Vielfachen von 1 ohne passende Variante (z. B. 200 % mit nur 96 dpi) wird ebenfalls
     bilinear vergrößert. Ob schärfere Kanten besser aussehen, entscheidet die Sichtprüfung;
     eine Umstellung wäre eine Rückfrage.
3. **Ränder (9-Slice) und Kacheln:**
   - Randbreiten (B/C/D, `skin-image-formats.md`) gelten in Pixeln der gewählten Variante. Sie
     werden mit Ziel-dpi / Varianten-dpi umgerechnet und gerundet, Ecken werden als Ganzes
     skaliert.
   - Kacheln werden zuerst skaliert, dann gekachelt.
   - Einzelbilder eines Streifens (Zustände, Frames) werden **einzeln** skaliert. Sie dürfen nicht
     ineinanderlaufen.
4. **Schriften:**
   - Schriftgröße · s, gehintet und gerastert in der entstehenden Pixelgröße.
   - Textmaße (Abschneiden, „…“, Lauftext) werden in Gerätepixeln gemessen und für das Layout
     durch s geteilt.
5. **Linien und Farbflächen:** Breite `max(1, round(w · s))`.
6. **Spektrum und Pegel:** Säulenzahl und Abstände aus den logischen Maßen, gezeichnet in
   Gerätepixeln.
7. **Durchsichtigkeit und Masken:** werden mit derselben Kantenregel skaliert. Region und
   Eingabe-Form des Fensters folgen dem skalierten Bild.
8. **Zwischenspeicher:** Skalierte Bilder je (Ressource, Variante, Ziel-Größe). Bei einem Wechsel
   des Faktors wird der Speicher verworfen.

## 4. Fenster und Eingabe
- Mindest-, Höchst- und Andockgrößen, Einrastabstand (`ui-window.md`) und Randbreite zum
  Größenändern werden mit s umgerechnet.
- **Gespeichert** werden Fensterlage und -größe sowie Andockzustand **in Skin-Pixeln** und
  zusätzlich die Bildschirmlage in Gerätepixeln. Bei anderem s bleibt so das Layout erhalten.
- Mauskoordinaten werden durch s geteilt und dann wie bisher geprüft (Treffer, Ziehen, Schieber).
  Schieber und Spulleiste behalten dabei die Auflösung in Gerätepixeln.
- Menüs, Schnellinfo und Popups nehmen den Faktor ihres Elternfensters.

## 5. Eigene Oberflächen
- Einstellungen, Dialoge, Equalizer-Fenster, Notoberfläche, Terminal-unabhängige Meldungen und
  Menüs ohne Skin-Vorgabe werden ebenfalls in logischen Pixeln gestaltet und mit s gezeichnet.
- Schrift, Abstände, Linien und Hover-Zustände (BUG-073) werden mitskaliert.
- Eigene Symbole kommen aus Vektorquellen, aus Bildern mit mehreren Varianten oder werden
  skaliert gezeichnet.

## 6. Skin-Editor
- Die Vorschau hat eine Auswahl „Skalierung“ (100/125/150/175/200 %, Vorgabe: Faktor des
  Editorfensters). Sie zeigt das Ergebnis der Regeln aus §3.
- Der Zoom der Arbeitsfläche ist davon getrennt.
- In der Ressourcenansicht wird die Variante, die bei der gewählten Skalierung genommen wird,
  markiert.

## 7. Tests
1. Bei s = 1,0 bleiben alle bestehenden Bildvergleiche pixelgleich, ebenso die GUI-Tests.
2. **Eigener Testskin mit 96- und 192-dpi-Varianten:**
   - bei 200 % ist das Ergebnis pixelgleich zur 192er-Variante;
   - bei 150 % wird die 192er-Variante auf 0,75 verkleinert;
   - bei 125 % (Ziel 120) wird ohne 120er-Variante die 192er auf 0,625 verkleinert.
3. **Kantenregel:** Bei 130 % und drei nebeneinanderliegenden Elementen von je 7 px entstehen
   keine Lücke und keine Überlappung.
4. **Fenstergröße:** Ein Hauptfenster mit Mindestgröße 560 × 230 wird bei 130 % 728 × 299 groß.
   Ein Wechsel auf 100 % ergibt wieder 560 × 230 mit derselben linken oberen Ecke.
5. **Eingabe:** Ein Klick auf die Mitte eines Knopfs trifft bei 100, 130 und 200 %.
6. **Wayland:** Unter `make test-wayland` mit erzwungenem Faktor 1,5 entspricht die Puffergröße
   der logischen Größe · 1,5.
7. Die Einstellung bleibt über einen Neustart erhalten. `--scale 150` hat Vorrang vor der
   Einstellung.
