# Spec: Spektrumanzeige (`SpectrumDisplay`)

**Zweck:** Wie `SpectrumDisplay` die Audiodaten zeigt: Säulen, Frequenzbänder, Pegel, Zeitverhalten,
Spitzen. Grundlage für Schritt U4 der Testversion 0.3 (`docs/PLAN.md`). `WaveformDisplay`,
`VisualDisplay` (Vollbild-Visualisierungen) und `EqualizerDisplay` folgen in eigenen Abschnitten.

**Stand:** 2026-12-21 · Spec-Team · Version 0.3 (Entwurf; v0.3: §9 WaveformDisplay; v0.2: §8 EqualizerDisplay)

## Quellen
- Beobachtung in der Referenzumgebung (AIMP 5.40 unter Wine, Xvfb, 96 DPI), 2026-12-21, Skin
  Pandemic (`Spectrum`, 90×44, `ColumnsCount` 18), **eigene Testtöne** (Sinus, Stereo, 44,1 kHz,
  16 Bit; `spec-ref/own/vis/`, selbst erzeugt):
  - Frequenzreihe 31 Hz … 16 kHz bei −6 dBFS (`VIS2`);
  - Halbtonreihe 27,5 Hz … 23,7 kHz bei −40 dBFS, 118 Töne (`VIS3`);
  - Pegelreihe 1 kHz bei 0 … −60 dBFS und Stille (`VIS2`);
  - Zeitreihe: 2 s Stille, 2 s 1 kHz bei −12 dBFS, 4 s Stille; Bilder etwa alle 40 ms (`VIST1`).
  Bilder nur lokal unter `spec-ref/shots/ref/VIS*`.
- Skin-Dateien als Daten: Eigenschaften und Texturen von `SpectrumDisplay` (Pandemic, Fantasy),
  Katalog `skin-object-model-katalog.md`.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Eigenschaften
| Eigenschaft | Bedeutung |
|---|---|
| `Skin` | Hintergrund der Fläche (Pandemic: Gitter 90×44) |
| `PeakColumns` | Bild der **Säulen**: wird je Säule von unten bis zur Säulenhöhe gezeigt (Pandemic 90×44, orange Segmente) |
| `Color` | Säulenfarbe, wenn `PeakColumns` leer ist [UNBESTÄTIGT] |
| `PeakColor` | Farbe der Spitzenmarke (1 px hoch) |
| `PeakLimits` | Bild der Spitzenmarke statt `PeakColor` [UNBESTÄTIGT; Pandemic/Fantasy leer] |
| `ColumnsCount` | Anzahl Säulen |
| `ColumnsIndent` | Abstand zwischen Säulen in px (Vorgabe 1, aus Pandemic abgeleitet) |
| `DisablePeaks` | keine Spitzenmarken |
| `FlipVertically` | Säulen von oben nach unten [UNBESTÄTIGT] |
| `Source` | `ssCommon` (beide Kanäle), `ssLeft`, `ssRight` |
| `PeakSegmentation` | Säulenhöhe in Stufen [UNBESTÄTIGT] |

## 2. Säulen
- Säulenbreite w = ⌊(Breite − (n − 1) · Abstand) / n⌋, Säule c (ab 0) bei x = c · (w + Abstand).
  Beleg Pandemic: n 18, Abstand 1 → w 4; Säule 1 bei x 5…8, Säule 16 bei 80…83.
- Säulenhöhe h (px, von unten). Gezeichnet: `PeakColumns` im Rechteck
  (c·(w+Abstand), Höhe − h, w, h) an derselben Stelle des Bilds (kein Strecken).
- Ohne `PeakColumns`: Rechteck in `Color` [UNBESTÄTIGT].
- Ohne `ColumnsCount`: n = ⌊(Breite + Abstand) / (Säulenbildbreite + Abstand)⌋ [UNBESTÄTIGT,
  Fantasy: `PeakColumns` 9×61, Abstand 5, Breite 293 → 21].
- Stille und gestoppt: alle Säulen 0, nur `Skin` sichtbar.

## 3. Pegel → Höhe (beobachtet, Pandemic H = 44)
Sinus 1 kHz, Amplitude A (1 = Vollaussteuerung), Säule 5:

| dBFS | A | h beobachtet | Formel |
|---|---|---|---|
| −60 | 0,001 | 6 | 5,9 |
| −48 | 0,004 | 15 | 15,0 |
| −40 | 0,010 | 22–23 | 23,3 |
| −36 | 0,016 | 28 | 27,9 |
| −24 | 0,063 | 42 | 42,5 |
| −12 … 0 | | 44 (voll) | ≥ 44 |

**Formel:** h = min(H, H · ln(1 + 720 · A) / 3,975), A = geschätzte Amplitude des Bands (§4).
Für andere Höhen H wird proportional skaliert [UNBESTÄTIGT]. Die Spitzenmarke liegt in der Zeile
direkt über der Säule und zählt in den Messungen mit.

## 4. Frequenzbänder (beobachtet, n = 18)
Säule c zeigt den größten Wert der Frequenzen in ihrem Band (ein Sinus irgendwo im Band gibt
volle Höhe nach §3). Bänder aus der Halbtonreihe (Frequenzen mit h ≥ halbe Höhe):

| Säule | Band etwa (Hz) | Säule | Band etwa (Hz) |
|---|---|---|---|
| 0 | < 28 … 125 | 9 | 2200 … 2700 |
| 1 | 100 … 250 | 10 | 2750 … 3400 |
| 2 | 250 … 415 | 11 | 3450 … 4300 |
| 3 | 415 … 590 | 12 | 4400 … 5100 |
| 4 | 590 … 800 | 13 | 5500 … 6800 |
| 5 | 800 … 1040 | 14 | 7000 … 8600 |
| 6 | 1040 … 1350 | 15 | 8800 … 9400 (schwach) |
| 7 | 1380 … 1700 | 16 | 11800 … 12700 |
| 8 | 1720 … 2150 | 17 | um 15800 (schwach) |

- Nachbarsäulen überlappen am Rand (125 Hz: Säule 0 und 1 halb). Über ≈ 4 kHz hat AIMP
  **Lücken** (z. B. 5274 Hz, 10–11 kHz, 13–15 kHz, > 16,7 kHz: keine Säule) [Ursache
  UNBESTÄTIGT]. JamPlayer darf die Bänder lückenlos aneinanderfügen (Abweichung zulässig,
  Rückfrage).
- **Allgemeine Regel (Vorschlag, [UNBESTÄTIGT]):** obere Bandgrenze der Säule c bei
  u = (c + 1) / n: e(u) = 395 · (41,5^u − 1) Hz; untere Grenze = obere Grenze der Vorsäule.
  Für n = 18 die Tabelle verwenden.
- `ssCommon`: Mittel aus linkem und rechtem Kanal [UNBESTÄTIGT, Testtöne beidkanalig gleich].

## 5. Zeitverhalten (Zeitreihe `VIST1`, Bilder etwa alle 40 ms)
- **Anstieg:** sofort; spätestens im zweiten Bild nach Tonbeginn volle Höhe (Zwischenbild 26 px).
- **Ruhe bei Dauerton:** Höhe schwankt um ±2 px [UNBESTÄTIGT: Ursache Fensterung].
- **Abfall der Säule** nach Tonende: von voll auf 0 in etwa 0,3 s, zunehmend schneller
  (Oberkante 3 → 6 → 10 → 18 → 22 → 27 → 33 → 42 → leer, je 40 ms).
  Vorschlag: Höhe sinkt je Bild (25 Bilder/s) um max(4, 0,15 · H) px [UNBESTÄTIGT].
- **Spitzenmarke:** steht auf der höchsten Säulenhöhe; sinkt ohne Haltezeit, sobald die Säule
  fällt, zunächst etwa 1 px je 40 ms, dann schneller (beschleunigt), nach etwa 1 s unten:
  Lage 1, 2, 4, 5, 6, 7, 9, 10, 12, 13, 14, 15, 17, 18, 20, 21, 22, 24, 26, 28, 32, 34, 36, 40,
  42, weg. Vorschlag: Fallgeschwindigkeit beginnt bei 30 px/s und wächst um 30 px/s² [UNBESTÄTIGT].
- Takt der Anzeige: etwa 25 Bilder/s [UNBESTÄTIGT].

## 6. Pause und Stopp
- Pause: Säulen fallen wie nach Tonende [UNBESTÄTIGT, nicht beobachtet].
- Stopp: sofort leer [UNBESTÄTIGT].

## 7. Bildvergleich
- Einzelbild bei Dauerton (Sinus fester Frequenz und Pegel): Säulenhöhen ±2 px gegen die
  Referenz.
- Zeitverhalten als Kurvenvergleich (Höhe/Spitze über die Zeit) mit Toleranz ±3 px.

## 8. `EqualizerDisplay` (v0.2, beobachtet an Pandemic `AIMPEQDisplay` 225×21)
- **Mittellinie** y_m = ⌊Höhe / 2⌋ (21 → 10). Maßstab k = (Höhe − 1) / 2 / 15 px je dB
  (21 → 0,667).
- **Kurve:** Linienzug in `ColorCurve`, 1 px, durch die Punkte der Bänder i = 0…17 bei
  x_i = 2 + i · Breite / 18 (225 → 2 + 12,5 i) und y_i = y_m − v_i · k, auf 1 … Höhe − 2 begrenzt
  [UNBESTÄTIGT: Rand]; links bis x 3 und rechts bis zum Rand waagerecht verlängert.
  Belege: alle Bänder +6 → Linie bei 6 (= 10 − 4); Bänder 1…13 dB steigen gleichmäßig von 9 auf
  1, Sprung von +15 auf −1 zwischen x 177 und 190.
- **Vorverstärkung:** gestrichelte Linie in `ColorPreamp` (3 px an, 1 px aus, ab x 0) bei
  y = y_m + Preamp · k′ (positiv **nach unten**, beobachtet). Belege: 0 → 10; +12 → 17
  (k′ ≈ 0,58) [UNBESTÄTIGT: Maßstab, Vorzeichen].
- `ColorCurveArea1`/`ColorCurveArea2`: Fläche unter/über der Kurve [UNBESTÄTIGT; Pandemic 0].
- Alle Bänder 0 und Vorverstärkung 0: Kurve und gestrichelte Linie liegen auf der Mittellinie;
  sichtbar ist die gestrichelte Linie in Kurvenfarbe [UNBESTÄTIGT: Reihenfolge].
- Equalizer aus: Kurve wird trotzdem gezeigt [UNBESTÄTIGT].

## 9. `WaveformDisplay` (v0.3, aus Skin-Daten; Zeichenregel Vorschlag)
- Vorkommen: M5 (mehrere im Hauptfenster, `PopupMenu` `pmJump`), Bliss 4K (Hauptfenster,
  Sichtbarkeit über ein Skript-Element), K-2 (zwei in der Playlist, `Source` `ssLeft`/`ssRight`).
- Bindung immer `prvVisual.DisplayValue` → `DisplayValue`: **Echtzeit-Wellenform**
  (Oszilloskop) der Ausgabe, nicht die Wellenform der ganzen Datei.
- Eigenschaften: `Skin` (Hintergrund), `ColorBackground` (Fläche, 0 = durchsichtig),
  `ColorContent` (Linie/Fläche der Welle; Bliss über Schema-Farbe), `Source` wie §1.
- **Zeichenregel (Vorschlag, [UNBESTÄTIGT], AIMP-Beobachtung steht aus):** je Bildspalte x ein
  Abtastwert-Bereich aus dem letzten Block (2048 Werte über die Breite verteilt); senkrechte
  Linie von min bis max der Werte dieser Spalte um die Mittellinie, Ausschlag ±(Höhe/2 − 1)
  bei Vollaussteuerung; Farbe `ColorContent`, sonst `Skin`-Farbe. Stille/Stopp: Mittellinie
  bzw. leer (wie §6).
- Takt wie §5 (25 Bilder/s).

## Testfälle (synthetisch)
1. Fläche 90×44, n 18, Abstand 1: Säule c bei x = 5c, Breite 4.
2. Sinus 1 kHz, A = 0,01 → Säule 5 Höhe 23 (±1), alle anderen 0.
3. Sinus 125 Hz, −6 dBFS → Säulen 0 und 1 voll; 177 Hz → nur Säule 1; 707 Hz → nur Säule 4.
4. Pegelreihe §3 → Höhen 6, 15, 28, 42 (±1).
5. Ton aus nach Dauerton: Säule nach 0,3 s (±0,1 s) leer; Spitze nach 1,0 s (±0,2 s) unten.
6. `DisablePeaks`: keine Spitzenmarke.
7. `EqualizerDisplay` 225×21, alle Bänder +6 → Kurve bei y 6; Band i bei x 2 + 12,5 i.
8. Balance −50 an einem Regler 121×12 mit Schieber 9 → Fortschritt x 32…60; Balance 0 → keiner.

9. `WaveformDisplay` 100×50, Sinus 1 kHz Vollaussteuerung → Ausschlag bis Zeile 1 bzw. 48;
   Stille → nur Mittellinie (Zeile 25) oder leer.
