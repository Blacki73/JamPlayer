# Spec: Weitere Formulare des Skins (Infobox, Schnellinfo, Tray-Steuerung)

**Zweck:** Welche Formulare ein Skin außer Hauptfenster, Playlist und Equalizer mitbringt, wann
sie erscheinen und woher ihre Daten kommen. Grundlage für Schritt V3 der Testversion 0.4
(`docs/PLAN.md`).

**Stand:** 2026-12-22 · Spec-Team · Version 0.1 (Entwurf)

## Quellen
- Skin-Dateien als Daten (Formularliste, Bedienelemente, Bindungen): Pandemic, Fantasy.
- Beobachtung in der Referenzumgebung (AIMP 5.40, Wine, Xvfb), 2026-12-22, Pandemic mit den eigenen
  Testdateien: Hauptmenü → „Information Box“ während der Wiedergabe (`V3C`); Überfahren eines
  Playlist-Eintrags (`V3A`, keine Schnellinfo erschienen). Bilder nur lokal.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Formulare (Namen der Layouts)
| Formular | Pandemic | Fantasy | Zweck |
|---|---|---|---|
| `AIMPMainForm` | ja | ja | Hauptfenster |
| `PlaylistFrame` / `PL_Win` | ja | ja (eigener Name) | Playlist (angedockt oder eigenes Fenster) |
| `EqualizerFrame` | ja | – | Equalizer |
| `MusicLibraryFrame` | ja | ja | Musikbibliothek (Phase 7) |
| `InfoBoxWindow` | ja | – | Infobox zum laufenden Titel |
| `QFI` | ja | ja | Schnellinfo zu einem Playlist-Eintrag |
| `TrayControl`, `TrayControlFlow` | ja | ja | Steuerung am Infobereich |
| `LyricsFrame`, `CA_Win` | – | ja | Liedtext, Cover (skin-eigen) |
| `DropWheel` | ja | ja | Auswahl beim Ziehen von Dateien [UNBESTÄTIGT] |
| `ContextMenu`, `Schema` | ja | ja | keine Fenster (Menü-Ressourcen, Schema) |

Ein Skin ohne ein Formular: die Funktion fehlt oder JamPlayer zeigt eine eigene Vorgabe
(Rückfrage).

## 2. `InfoBoxWindow` (beobachtet)
- Öffnet über den Hauptmenüeintrag „Information Box“ als eigenes Fenster in Formulargröße
  (Pandemic 328×170), **mittig auf dem Bildschirm** (beobachtet (1600 − 328)/2,
  (1000 − 170)/2).
- Daten aus `prvPlayingFileInfo` (`FileInfo`, `CoverArt`, `Mark`, `LiveLyrics`), Sichtbarkeit über
  den Pin `InfoBoxWindow.Visible`. Knöpfe: Tags bearbeiten (`acPlayableFileShowQTE` →
  Dateiinfo, V2), Info kopieren, Datei kopieren, Schließen.
- Ohne Cover: Ersatzbild des Skins (`CoverArtDisplay` §7 in `skin-layout.md`).

## 3. `QFI` (Schnellinfo)
- Bedienelemente: Titel, Interpret, Album, Jahr, Dauer, Dateiinfo, Dateiname, Bewertung, Cover;
  Knöpfe Tags bearbeiten, Schließen, Info kopieren, Datei kopieren.
- Provider **`prvQFI`** mit Pins `FileInfo`, `FileName`, `CoverArt`, `Mark`, `MarkAvailable`,
  `ActionEditInfo`, `ActionCopyInfo`, `ActionCopyFile`, `ActionClose` – Daten des Eintrags, für
  den die Schnellinfo gezeigt wird.
- Auslöser: im Versuch erschien beim Verweilen über einem Eintrag (5 s) **keine** Schnellinfo
  [UNBESTÄTIGT: Auslöser, Einstellung]. Vorschlag JamPlayer: nach 1 s Verweilen über einem
  Eintrag neben der Maus, schließen beim Verlassen; abschaltbar (Rückfrage).

## 4. `TrayControl` / `TrayControlFlow`
- Kleines Steuerfenster am Infobereich: Laufschrift, Zeit/Dauer, Zustand, Pegel (`Gauge`
  links/rechts), Lautstärke, Knöpfe Zurück/Stopp/Pause/Abspielen/Weiter/Zufall; Pins
  `TrayControl.Pin`, `RestoreFromTray`, `PinChildren`, `StayOnTop`.
- Unter Linux gibt es kein Überfahren des Tray-Symbols (StatusNotifierItem); Vorschlag:
  Öffnen über einen Eintrag im Tray-Menü bzw. Mittelklick-Alternative, Lage an der Maus
  (Rückfrage). [Aussehen in AIMP nicht beobachtet.]

## Offene Punkte
- Auslöser der Schnellinfo; `DropWheel`; Mini-Modus (kein eigenes Formular in Pandemic/Fantasy
  gefunden; vermutlich Zustände des Hauptformulars) [UNBESTÄTIGT].

## Testfälle (synthetisch)
1. Formular `InfoBoxWindow` mit Bindung an `prvPlayingFileInfo.FileInfo` → zeigt Titel des
   laufenden Eintrags; öffnet mittig.
2. `QFI` für Eintrag 3 → `prvQFI.FileName` = Dateiname von Eintrag 3.
3. Skin ohne `QFI` → keine Schnellinfo, kein Fehler.
