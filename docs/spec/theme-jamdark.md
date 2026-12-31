# Spec: Mitgelieferter Standard-Skin „JAM Dark“ (`JAMDark.jamps`, v0.6)

**Stand:** 2026-12-25 · Spec-Team · Entwurf

**Änderungen:** v0.7: Aufnahmeanzeige „recording“ (§5 Nr. 1, Wunsch W-8). v0.6: Spaltenköpfe mit mehr Innenabstand: 10 px höher als in v0.4, Text 8 px vom linken und rechten Rand (§5 Nr. 3, Wunsch W-5 aus der Prüfliste 0.14.2). v0.5: Spaltenköpfe der Bibliothek 5 px höher (§5 Nr. 3, Wunsch W-4 aus der Prüfliste 0.14.1). v0.4: Bildlaufleisten (§5 Nr. 7, BUG-097). v0.3: Spektrumanzeige (`SpectrumDisplay`) zwischen Informationsblock und Pegelanzeige (BUG-094, Entscheidung Spec-Team, §5.1). v0.2: Wünsche des Projektinhabers vom 2026-12-25 – mehr Titelinformationen neben dem Cover, Pegelanzeige rechts neben der Dateiinfo (§5.1).

## Quellen
- Wunsch und Entscheidungen des Projektinhabers vom 2026-12-25:
  - ein ungebrandeter Standard-Skin, der mit JamPlayer ausgeliefert wird;
  - eigenes Design;
  - Logo-Farben;
  - Format `.jamps` (`jamps-format.md`).
- Funktionsumfang nach den vorhandenen Specs: `skin-forms.md`, `skin-data-providers*.md`,
  `skin-object-model-katalog.md`, `ui-window.md`.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien.

## 1. Regeln (nicht verhandelbar)
- **Ganz eigene Arbeit:** Keine Datei, kein Bild, kein XML-Ausschnitt und kein Skript aus fremden
  Skins (Messa, M5, Deep Dark, Katalog) und keine Nachzeichnung nach Bildschirmfotos. Messa war nur
  der Anlass für den Wunsch („dunkel, ruhig“); allgemeine Bedienkonzepte wie ein kompakter Player
  mit andockbarer Playlist sind frei.
- **Kein fremdes Markenzeichen:** kein AIMP-Logo und keine AIMP-Namen in Bildern oder Texten.
  „Ungebrandet“ heißt: auch kein großes JamPlayer-Logo in der Oberfläche. Das kleine Programmsymbol
  im Menüknopf ist erlaubt.
- **Quellen im Repo:** unter `themes/jamdark/`, als Text-XML und SVG; **auch die Erzeugungsskripte** (bevorzugte Form zur Bearbeitung im Sinne der GPL), z. B. unter `themes/jamdark/gen/`. Die `.jamps` wird beim Bauen
  erzeugt (`make themes`) und nicht eingecheckt. Lizenz `GPL-3.0-or-later`, eingebettete Schriften
  unter ihrer eigenen Lizenz (OFL-1.1) mit Lizenztext im Paket.
- **Bildvarianten:** 96, 120, 144 und 192 dpi, aus den SVG-Quellen gerastert. Das bereitet die
  Skalierung in 0.13.0 vor.

## 2. Farben
| Rolle | Wert |
|---|---|
| Grund Fenster | `#1B1B1E` |
| Grund Fläche (Listen, Felder) | `#222226` |
| Linien, Ränder | `#303036` |
| Hover-Fläche | `#2A2A30` |
| Text | `#DADADA` |
| Text zweitrangig | `#8E8E94` |
| Text deaktiviert | `#56565C` |
| **Akzent 1 (Logo-Orange)** | `#F5622D` – Fortschritt, Lautstärke, Auswahl, gedrückt, Fokus |
| Akzent 1 hell (Hover auf Akzent) | `#F78155` |
| **Akzent 2 (Logo-Grün)** | `#2D8D6C` – Zustand „an“ (Zufall, Wiederholen, Equalizer ein), laufender Titel |
| Akzent 2 dunkel | `#167B63` |

Die Farben kommen als `Skin.Color.*` in `Schema.xml`, damit spätere Varianten (z. B. „JAM Light“)
nur das Schema tauschen.

## 3. Schrift
- Eine eingebettete Schrift unter OFL-1.1 mit Latein, Latein-erweitert, Griechisch und Kyrillisch,
  in den Schnitten Regular und Bold: Noto Sans (Rückfrage 520).
- Größen: 12 px Grundtext, 11 px zweitrangig, 14 px Titel im Player, 10 px Spaltenköpfe.

## 4. Symbole
- Eigene, einfache Liniensymbole mit 1,5 px Strich bei 96 dpi, als SVG:
  - Wiedergabe, Pause, Stopp, Zurück, Vor;
  - Zufall, Wiederholen, Equalizer, Bibliothek, Playlist, Menü;
  - Minimieren, Maximieren, Schließen, Abdocken;
  - Plus, Minus, Suchen, Sortieren, Stern.
- Zustände je Symbol: normal (Text zweitrangig), Hover (Text), gedrückt (Akzent 1), an (Akzent 2),
  deaktiviert.

## 5. Formulare und Bereiche
1. **Hauptfenster, kompakt (Grundzustand):**
   - Kleinstgröße 560 × 230, Breite veränderbar.
   - Cover 128 × 128 links.
   - **Titelinformation rechts neben dem Cover** (Wunsch des Projektinhabers: mehr als nur das Album):
     1. Titel (14 px SemiBold, Lauftext bei Überlänge);
     2. Interpret (12 px);
     3. Album · Jahr (12 px, zweitrangig);
     4. Genre · Platz in der Playlist „3 / 12“ (11 px, zweitrangig);
     5. Technikzeile: Format · kHz · Bit · kbit/s · Kanäle · Dateigröße (11 px, zweitrangig);
     6. bei Radiosendern statt 3./4.: Sendername und laufender Strom-Titel; bei Podcast-Folgen: Abo und Datum.
     Leere Felder fallen weg, die Zeilen rücken nach (keine Lücken, keine „unbekannt“-Texte).
   - **Pegelanzeige** rechts neben dem Informationsblock, links von der rechten Knopfleiste:
     `jam.LevelMeter` (`jamps-format.md` §3.1), vertikal, Stereo, etwa 2 × 6 × 110 px, 24 Stufen,
     Farben Akzent 2 (grün) bis −12 dBFS, Akzent 1 (orange) bis −3 dBFS, darüber `#E0443A`,
     Spitzenmarke Text-Farbe. Im ACS5-Export entfällt sie, der Platz bleibt frei.
   - **Spektrumanzeige** (v0.3, BUG-094) rechts neben dem Informationsblock, links von der
     Pegelanzeige (8 px Abstand): ACS5-`SpectrumDisplay`, `Source` `ssCommon`, 24 Bänder
     (`ColumnsCount` 24, `ColumnsIndent` 1, Säulen 2 px breit, 71 × 110 px, oben bündig mit der
     Pegelanzeige), Säulen in Akzent 2, Spitzenmarke in Akzent 1. Sie gehört zu ACS5 und bleibt im
     Export erhalten. Der Informationsblock wird um ihre Breite schmaler.
   - Zeitleiste über die volle Breite, Zeit links („0:00 / 3:45“), Klick wechselt zur Restzeit.
   - Transportknöpfe mittig, Lautstärke rechts.
   - **Aufnahmeanzeige (v0.7, W-8):** In der Zeile der Transportknöpfe, unter der Zeitanzeige und
     linksbündig mit ihr, steht der Text „recording“ (nicht übersetzt, Kleinbuchstaben, 11 px,
     Farbe Rot `#E04040` [Vorschlag]), nur solange eine Aufnahme läuft (Sichtbarkeit an
     `acPlayerRadioCapture.State`). Er blinkt langsam: 1 s sichtbar, 1 s unsichtbar [Vorschlag],
     umgesetzt mit Skin-Mitteln (z. B. Zähler/Zeitgeber-Provider), damit es auch im Export/ACS5
     funktioniert. Nimmt keinen Platz weg, den die Knöpfe brauchen; bei sehr schmalem Fenster darf
     er ausgeblendet werden.
   - Rechts oben Fensterknöpfe (Menü, Minimieren, Maximieren, Schließen).
   - Rechte Leiste: Equalizer, Zufall, Wiederholen, Bibliothek, Playlist ein/aus.
2. **Playlist-Bereich (`PlaylistFrame`):**
   - Unten angedockt, abdockbar durch Ziehen des Kopfs.
   - Kopf mit Reitern der Playlisten, Plus-Knopf.
   - Liste mit Gruppenköpfen (Album/Ordner), Zeilen „Nr. Interpret – Titel“, rechts die Dauer,
     zweite Zeile mit der Technik.
   - Bewertung als Sterne. Bei Podcast-Folgen keine Sterne (W7).
   - Fuß mit Schnellsuche, Zähler (Anzahl / Dauer / Größe) und Knöpfen Hinzufügen, Entfernen,
     Sortieren, Menü.
   - Abgedockt als eigenes Fenster mit Kopf „Playlist“, Maximieren und Schließen.
3. **Musikbibliothek (`MusicLibraryFrame`):** Eigenes Fenster bzw. andockbar rechts. Gruppierungsbaum links mit
   Alphabet-Index, Tabelle rechts, Reiter (Lokale Dateien, Lesezeichen, Podcasts), Schnellsuche.
   - Spaltenköpfe (v0.6, W-4/W-5): Höhe = Zeilenhöhe der 10-px-Schrift + 10 px (Inhaltsabstand
     oben und unten je 5 px), Text 8 px vom linken und rechten Rand (Bild `ML.ColumnHeader`,
     `content="8,5,8,5"` in `theme.xml`).
4. **Equalizer (`EqualizerFrame`):**
   - Eigenes Fenster.
   - Ein/Aus, Voreinstellungen, Zurücksetzen.
   - Schieber für Vorverstärkung und alle Bänder der Engine, Balance.
   - Effekte, soweit die Datenquellen sie anbieten.
5. **Schnellinfo (`QFI`), Infobox, Taskleisten-/Tray-Steuerung (`TrayControl`), Visualisierung:**
   im selben Stil.
6. **Menübilder (`MenuImages`)** für das Hauptmenü und die Kontextmenüs.
7. **Bildlaufleisten** (v0.4, BUG-097): Playlist (`ScrollBar`), Bibliothekstabelle (senkrecht und
   waagerecht) und Gruppierungsbaum (senkrecht) mit denselben Bildern, 8 px breit:
   - Spur in Grund Fenster `#1B1B1E` (abgesetzt von der Listenfläche `#222226`);
   - Schieber als abgerundeter Balken (5 px, 1,5 px Abstand zum Rand) in Text zweitrangig
     `#8E8E94`, damit er auf Spur und Liste deutlich sichtbar ist (vorher Linienfarbe
     `#303036`: auf der Fläche kaum zu sehen).

Alle Knöpfe und Elemente brauchen die Zustände normal, Hover, gedrückt, deaktiviert und an, wo es
passt.

## 6. Auslieferung und Standard
- Pakete: `/usr/share/jamplayer/skins/JAMDark.jamps` (deb) bzw. derselbe Pfad im AppImage.
- **Erster Start ohne gespeicherten Skin:** JAM Dark. Wer schon einen Skin gewählt hat, behält ihn.
- Ist JAM Dark beschädigt oder fehlt er, nimmt JamPlayer die eingebaute Notoberfläche wie bisher.
- Die Skin-Auswahl zeigt mitgelieferte Skins zuerst, mit dem Merkmal „mitgeliefert“; sie lassen
  sich nicht löschen.

## 7. Abnahme
- `jamplayer --skin-report JAMDark.jamps`: 0 Warnungen, 0 unbekannte Elemente und Aktionen.
- Alle Datenquellen und Aktionen der Formulare in §5 sind angebunden (Liste im Bericht).
- GUI-Tests:
  - Playlist aus- und einblenden, ab- und andocken;
  - Equalizer, Bibliothek, Schnellinfo;
  - Hover- und Klickzustände.
- Export als `.acs5` (Skin-Editor) lädt in der Referenzumgebung des Spec-Teams. Das zeigt die
  Kompatibilität zu ACS5.
- Sichtprüfung durch den Projektinhaber.
