# Spec: Menüs (Hauptmenü, Kontextmenüs)

**Zweck:** Aussehen, Lage und Bedienung der Menüs eines Skins. Grundlage für Schritt U3 der
Testversion 0.3 (`docs/PLAN.md`). Welche Befehle JamPlayer anbietet, legt JamPlayer selbst fest
(§5); hier steht, was in AIMP beobachtet wurde.

**Stand:** 2026-12-21 · Spec-Team · Version 0.1 (Entwurf)

## Quellen
- Beobachtung in der Referenzumgebung (AIMP 5.40 unter Wine, Xvfb, 96 DPI), 2026-12-21, Skin
  Pandemic mit den fünf eigenen Testdateien: Rechtsklick auf einen Playlist-Eintrag, Maus über
  „Add“ (Untermenü), Klick auf den Menü-Knopf `MenuBtn` (Hauptmenü) und auf
  `btnPlaylistsListMenu`; Bildschirmfotos des ganzen Bildschirms (`U2C`, `U3A`, nur lokal).
- Skin-Dateien als Daten: Schema-Eigenschaften `menu` (Pandemic, Fantasy), Texturen `Texture`,
  `TextureGutter`, `TextureSeparator`, `Glyphs` (Pandemic).
- `skin-object-model.md` §2 (Gruppe `menu` im Schema), `skin-image-formats.md`.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Eigenschaften im Skin
Gruppe `menu` (Groß-/Kleinschreibung egal) in den Schema-Eigenschaften:

| Eigenschaft | Bedeutung (beobachtet an Pandemic) |
|---|---|
| `Font` | Schrift der Einträge (Pandemic Tahoma 13, Farbe FFCBCBCB) |
| `FontDisabled` | Schrift nicht verfügbarer Einträge (FF808080) |
| `FontSelected` | Schrift des Eintrags unter der Maus [UNBESTÄTIGT, nicht gemessen] |
| `ColorBorder1` | äußerer Rahmen, 1 px (Pandemic FF383838) |
| `ColorBorder2` | innerer Rahmen, 1 px (Pandemic FF969696) |
| `Texture` | Hintergrund eines Eintrags; Einzelbild 0 normal, 1 unter der Maus; 9-Teilung mit Rändern A (Pandemic 75×20 je Bild, Ränder 4) |
| `TextureGutter` | linke Spalte (25×20 je Bild, 6 Einzelbilder): 0 normal, 2 mit Haken, 4 mit Radio-Punkt; 1, 3, 5 vermutlich dieselben unter der Maus [UNBESTÄTIGT] |
| `TextureSeparator` | Trennlinie (Pandemic 100×5, Ränder A 28,0,4,0) |
| `Glyphs` | Symbole der Befehle, 16×16 je Einzelbild (Pandemic 57 Bilder) |
| `TextureScrollBar…` | Bildlauf langer Menüs (Pandemic leer) |

Ein Skin ohne Gruppe `menu`: Vorgaben [UNBESTÄTIGT; Vorschlag: Systemfarben-ähnlich, Tahoma 13].

## 2. Aufbau (Pandemic gemessen)
- **Rahmen:** außen `ColorBorder1`, innen `ColorBorder2`, je 1 px; Inhalt 2 px eingerückt.
- **Einträge:** Höhe 20 (= Höhe eines `Texture`-Bilds). Über die ganze Inhaltsbreite
  `Texture` Einzelbild 0, links darüber die Randspalte `TextureGutter` (Breite 25 = Bildbreite).
- **Trennlinie:** Höhe 5 (= Höhe von `TextureSeparator`); gezeichnet in der Inhaltsbreite.
  Pandemic: zwei Linien (66,66,66) und (80,80,80) auf Zeile 2 und 3 der Trennzeile.
- **Höhe des Menüs:** 2 + Σ Einträge·20 + Σ Trennlinien·5 + 2. Belege: Kontextmenü 16 Einträge,
  7 Trennlinien → 359; Hauptmenü 15 und 5 → 329; Untermenü „Add“ 4 → 84; Playlist-Liste 1 → 24.
- **Symbol:** `Glyphs`-Bild bei (Inhalt-x + 4, Eintrag-y + 2) bzw. im Hauptmenü + 4/+ 2 relativ
  zur Randspalte [Lage ±1 UNBESTÄTIGT]. Nicht verfügbarer Eintrag: Symbol grau
  (Umrechnung [UNBESTÄTIGT]).
- **Text:** beginnt bei x = 31 vom linken Rand des Menüs (2 + 25 + 4), senkrecht mittig;
  Standardbefehl (Kontextmenü „Play“) **fett**.
- **Tastenkürzel:** rechtsbündig, letztes Pixel bei Breite − 12 (±1).
- **Untermenü-Pfeil:** kleines Dreieck, x Breite − 17 … Breite − 15 [Quelle der Form
  UNBESTÄTIGT: vermutlich `Glyphs` oder gezeichnet].
- **Breite:** aus dem breitesten Eintrag (Text, Tastenkürzel, Pfeil). Gemessen: Kontextmenü 222,
  Hauptmenü 176, Untermenü „Add“ 148, Playlist-Liste 118 (ein Eintrag „Default“). Die genaue Regel
  ist offen; Vorschlag: 31 + max(Textbreite + (Abstand + Kürzelbreite, falls Kürzel)) + rechter
  Rand, mit Abstand und Rand so gewählt, dass die vier Belege stimmen (Textbreiten mit
  `skin-text.md`-Vorschüben) [UNBESTÄTIGT].
- **Unter der Maus:** Eintrag mit `Texture` Einzelbild 1 über die ganze Inhaltsbreite
  (Pandemic heller Verlauf 130 → 59), Text in `FontSelected`.

## 3. Lage
- **Kontextmenü:** linke obere Ecke (äußerer Rahmen) genau an der Mausposition des Rechtsklicks
  (beobachtet: Klick bei (420, 532) → Menü ab (420, 532)).
- **Menü an einem Knopf** (`MenuBtn`, `btnPlaylistsListMenu`): linke obere Ecke bei
  (Knopf-x, Knopf-y + Knopfhöhe) in Bildschirmkoordinaten. Belege: `MenuBtn` (20, 6, 16, 15) →
  Menü bei Fenster + (20, 21); `btnPlaylistsListMenu` (310, 228, 12, 11) → (310, 239).
- **Untermenü:** öffnet beim Verweilen der Maus über dem Eintrag (nach ≤ 1 s beobachtet,
  Verzögerung [UNBESTÄTIGT]); x = Elternmenü-x + Elternbreite − 2 (die beiden Rahmen
  überdecken sich: Elternmenü 420…641, Untermenü ab 640), y = Eintrag-y − 2 (der erste Eintrag
  liegt auf Höhe des Elterneintrags).
- Am Bildschirmrand: nach links bzw. oben verschoben [UNBESTÄTIGT, Windows-Konvention].

## 4. Bedienung
- Klick auf einen Eintrag führt ihn aus und schließt alle Menüs; Escape schließt das oberste
  Menü [beobachtet: zweimal Escape bei offenem Untermenü schließt beide].
- Klick außerhalb schließt alle Menüs [UNBESTÄTIGT].
- Tasten ↑/↓, →/←, Eingabe: Windows-Konvention [UNBESTÄTIGT].
- Nicht verfügbare Einträge reagieren nicht.

## 5. Inhalt der beobachteten Menüs (Pandemic, englische Sprachdatei)
Zur Orientierung; JamPlayer wählt die Befehle selbst (Rückfrage), deutschsprachige Texte über die
eigene Sprachdatei.

- **Kontextmenü eines Playlist-Eintrags:** Play (fett, Enter) · — · Add ▸ (Files Ins, Folder
  Ctrl+Ins, Playlist, URL Ctrl+U) · Add to bookmarks · — · Queue ▸ · — · File info (F4) ·
  File location… (Alt+O) · Play last playlist (nicht verfügbar) · Find in Music Library ·
  Copy selected files to clipboard · — · User Rating ▸ · — · Insert after playing (nicht
  verfügbar) · Send to ▸ · Send to other playlist ▸ · — · Removal ▸ · Remove selected files (Del) ·
  — · Disable.
- **Hauptmenü (`MenuBtn`):** About · Help · — · Open files · Open folder · — · Scheduler · Sound
  Effects · — · Information Box · Music Library (Haken, Ctrl+M) · Playlist (Haken) · — · Utilities ▸
  · Preferences (Ctrl+P) · Plugins · Skins · Hotkeys · — · Exit.
- **Playlist-Liste (`btnPlaylistsListMenu`):** je Playlist ein Eintrag mit Radio-Punkt
  (aktive Playlist).
- **Menü `pmMisc`** (Knopf mit drei Punkten rechts neben „−“ in der Playlist-Fußleiste, beobachtet
  2026-12-24, leere Playlist, `spec-ref/shots/ref/pmmisc/menu-c.png`): Show current (nicht verfügbar) ·
  Reload tags for all entries (Symbol) · Reload tags for selected entries · Save tracklist (Symbol) ·
  — · Undo (Ctrl+Z, nicht verfügbar) · Redo (Shift+Ctrl+Z, nicht verfügbar) · — · Find new files ·
  Find missed files… · — · Select all files (nicht verfügbar) · Select all enabled · Clear selection.
  Öffnet oberhalb des Knopfs, linksbündig am Knopf.
- **Symbole (`Glyphs`-Index, Pandemic):** Play 4, Add 17, File info 3, File location 5,
  User Rating 50, Send to 7, Removal 18, Remove selected files 15, Scheduler 2, Utilities 28,
  Preferences 8, Plugins 46, Skins 39, Hotkeys 36. Ob die Zuordnung Index → Befehl für alle
  Skins gleich ist: [UNBESTÄTIGT, an einem zweiten Skin prüfen].

## 6. Offene Punkte
- Breitenregel; `FontSelected`; Gutter-Bilder 1/3/5; graues Symbol.
- Menüs anderer Skins (Fantasy, WMP8), Skins ohne `menu`-Gruppe.
- Tastaturbedienung, Bildlauf langer Menüs, Lage am Bildschirmrand.
- `CustomContextMenu`-Provider und `ContextMenu`-Ressource der Skins.

## Testfälle (synthetisch)
1. Menü mit 3 Einträgen und 1 Trennlinie, `Texture` 2 Bilder 75×20, Gutter 25×20:
   Höhe 2 + 3·20 + 5 + 2 = 69; Rahmenfarben außen/innen; Text bei x 31.
2. Eintrag unter der Maus → `Texture` Einzelbild 1; nicht verfügbarer Eintrag → `FontDisabled`.
3. Eintrag mit Haken → Gutter Einzelbild 2; Radio → 4; Symbol `Glyphs` k bei (+4, +2).
4. Kontextmenü bei Maus (x, y) → Menü bei (x, y); Knopf (20, 6, 16, 15) → (20, 21);
   Untermenü von Eintrag i → x = Elternbreite − 2 relativ, y = Eintrag-y − 2.
