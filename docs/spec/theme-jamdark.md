# Spec: Mitgelieferter Standard-Skin „JAM Dark“ (`JAMDark.jamps`, v0.1)

**Stand:** 2026-12-25 · Spec-Team · Entwurf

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
- **Quellen im Repo:** unter `themes/jamdark/`, als Text-XML und SVG. Die `.jamps` wird beim Bauen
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
  in den Schnitten Regular und SemiBold. Vorschlag: Noto Sans; die Wahl ist eine Rückfrage des
  Agenten.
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
   - Rechts daneben:
     - Titel (14 px, Lauftext bei Überlänge), darunter Interpret · Album;
     - darunter Technikzeile (Format, kHz, kbit/s), zweitrangig.
   - Zeitleiste über die volle Breite, Zeit links („0:00 / 3:45“), Klick wechselt zur Restzeit.
   - Transportknöpfe mittig, Lautstärke rechts.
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
4. **Equalizer (`EqualizerFrame`):**
   - Eigenes Fenster.
   - Ein/Aus, Voreinstellungen, Zurücksetzen.
   - Schieber für Vorverstärkung und alle Bänder der Engine, Balance.
   - Effekte, soweit die Datenquellen sie anbieten.
5. **Schnellinfo (`QFI`), Infobox, Taskleisten-/Tray-Steuerung (`TrayControl`), Visualisierung:**
   im selben Stil.
6. **Menübilder (`MenuImages`)** für das Hauptmenü und die Kontextmenüs.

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
