# Änderungen

## 0.4.0 – in Arbeit

### Neu

- **Infobereich (V1):** Symbol im Infobereich (StatusNotifierItem) mit dem Programmbild,
  Tooltip mit dem aktuellen Titel und Menü (Abspielen/Pause, Stopp, Weiter, Zurück, Fenster
  zeigen/verstecken, Beenden). Linksklick zeigt oder versteckt alle Fenster, Mittelklick
  schaltet Abspielen/Pause, das Mausrad ändert die Lautstärke. Hauptmenü „Beim Schließen in
  den Infobereich“ (Vorgabe aus, in der Sitzung gespeichert): Schließen versteckt dann die
  Fenster, solange ein Infobereich da ist.
- **Globale Tastenkürzel (V1):** über das XDG Desktop Portal `GlobalShortcuts`: Abspielen/
  Pause, Stopp, Weiter, Zurück, Lauter, Leiser, Fenster zeigen. Vorschläge Strg+Alt+Pos1/
  Ende/Bild↓/Bild↑/Plus/Minus/J; die Tasten legt der Desktop fest. Ohne Portal keine
  globalen Kürzel (Hinweis nur mit `JAMPLAYER_DEBUG=1`).
- **Dateiinfo (V2):** F4 bzw. „Dateiinfo“ im Kontextmenü der Playlist öffnet ein eigenes
  Fenster mit Pfad (kopieren, Ordner öffnen, Blättern), Tags (Titel, Interpret, Album,
  Albuminterpret, Genre, Jahr, Titelnummer, Kommentar, Liedtext), technischen Daten in
  deutscher Schreibweise und Cover. Tags lassen sich bearbeiten und speichern (MP3, FLAC,
  Ogg, MP4, WAV u. a. über `lofty`); gespeichert wird nur, wenn die Datei seit dem Öffnen
  unverändert ist. Playlist und MPRIS übernehmen die neuen Werte sofort. Bei ungespeicherten
  Änderungen fragen Schließen und Blättern nach („Änderungen speichern?“). Farben und Schrift
  kommen ganz aus dem Skin-Menü oder ganz aus der Vorgabe (Kontrast mindestens 4,5:1).
- **Weitere Formulare des Skins (V3):** Infobox (`InfoBoxWindow`, Hauptmenü „Infobox“,
  öffnet mittig): Titeldaten und Liedtext des laufenden Titels, Knöpfe Tags bearbeiten
  (Dateiinfo), Info kopieren („Interpret – Titel (Album, Jahr)“), Datei kopieren
  (`text/uri-list`). Schnellinfo (`QFI`) nach 1 s über einem Playlist-Eintrag neben der Maus;
  schließt beim Wegbewegen, Klick, Mausrad und Tastendruck; Hauptmenü „Schnellinfo“ (Vorgabe
  an). Tray-Steuerung (`TrayControl`) über „Steuerung zeigen“ im Menü des Symbols, an der Maus,
  mit Anheften und Vordergrund; schließt bei Fokusverlust. Pegelanzeigen (`Gauge`) folgen der
  Ausgabe. Skins ohne diese Formulare: Einträge ausgegraut.
- **Schnellsuche (V4):** Das Suchfeld des Skins (`SearchEdit`) nimmt Eingaben an (Klick ins
  Feld oder Strg+F). Beim Tippen zeigt die Playlist nur Einträge, deren Titel, Interpret,
  Album oder Dateiname den Text enthält (ohne Groß-/Kleinschreibung); Nummern und
  Gruppensummen bleiben, der erste Treffer wird ausgewählt, Eingabe spielt ihn. Escape leert
  das Feld und behält die Auswahl.
- **Wellenform und Visualisierung (V4):** `WaveformDisplay` zeigt die Echtzeit-Wellenform der
  Ausgabe. `VisualDisplay` hat eine eingebaute Visualisierung: Klick schaltet zwischen aus,
  Spektrum (Fläche mit Farbverlauf auf Schwarz) und Oszilloskop; die Wahl bleibt in der
  Sitzung.
- **Bildlaufleisten (V4):** Leisten an anderen Bereichen als der Playlist (z. B. Liedtext der
  Infobox) erscheinen nur, wenn es etwas zu blättern gibt. V5: Leisten an einem
  `LayoutScrollView` (Pin `ScrollBarVert`, z. B. der Container der Liedtext-Leiste) erscheinen,
  sobald der Inhalt höher ist als die Ansicht; sonst nimmt der Inhalt die ganze Breite ein.
- **Einstellungen (V5):** Hauptmenü „Einstellungen …“ oder Strg+P öffnet einen eigenen Dialog
  (Farben aus dem Skin-Menü wie die Dateiinfo) mit den Seiten Wiedergabe (Ausgabegerät ab dem
  nächsten Start, ReplayGain, Überblendung, Pause zwischen Titeln, Lautstärkeschritt),
  Oberfläche (Skin sofort, Sprache, Schnellinfo, Immer im Vordergrund, Schließen in den
  Infobereich), Tastenkürzel (lokale Kürzel neu belegen, Konflikte werden gemeldet; globale
  Kürzel beim Desktop neu anfragen) und Über (Version, Lizenz GPL-3.0-or-later,
  Cleanroom-Hinweis). Gespeichert in `settings.json` neben der Sitzungsdatei.
- **Mehrsprachigkeit (V5):** Oberfläche auf Deutsch und Englisch (eigene Sprachdateien):
  Menüs, Dialoge, Meldungen, Infobereich, Terminal-Oberfläche, Hilfe. Vorgabe aus `LANG`
  (`en…` = Englisch, sonst Deutsch), Wahl im Dialog „Einstellungen“.
- **Wayland (V6):** Menüs und Untermenüs sind echte Popups (`xdg_popup`) am Fenster: das
  Menü hängt am Knopf bzw. Mauspunkt, Untermenüs am Eintrag; am Bildschirmrand klappt der
  Compositor sie um oder schiebt sie hinein; Tastatur und Klick außerhalb gehen an das Menü
  (Klick außerhalb schließt). Die Schnellinfo geht jetzt auch unter Wayland (Popup an der
  Maus). Fensterschicht auf `winit` 0.31 (Vorabversion) umgestellt; Dateien ziehen über die
  neue Datenübergabe von winit (`text/uri-list`).

### Bekannte Grenzen

- Unter Wayland lassen sich Fenster nicht verstecken; dort werden sie minimiert.
- Ohne Infobereich (z. B. GNOME ohne Erweiterung) gibt es kein Symbol; Schließen beendet dann
  wie bisher.
- Dateiinfo: noch keine Karte „Wellenform“; Cover nur anzeigen. Zwischenablage des Desktops
  nur mit `wl-clipboard` (Wayland) bzw. `xclip`/`xsel` (X11).
- Tray-Steuerung unter Wayland an der Stelle, die der Compositor wählt. Infobox und
  Schnellinfo zeigen noch kein Cover und keine Bewertung.
- Wayland: Umklappen/Verschieben der Menüs am Bildschirmrand macht der Compositor; weston 10
  tut es nicht (Menüs können dort abgeschnitten sein). Ein Menü am Knopf weicht nach oben
  ab der Unterkante des Knopfes aus (es kann den Knopf überdecken).
- Schnellsuche: markierter Text wird nicht hervorgehoben; Liedtext und andere Textbereiche
  lassen sich noch nicht blättern. Visualisierung: kein Menü `pmDisplay`, kein Vollbild.
- Einstellungen: das Ausgabegerät wechselt erst beim nächsten Start. Zeilenmodus (`--line`),
  Fehlermeldungen einzelner Optionen und Hinweise mit `JAMPLAYER_DEBUG` bleiben Deutsch.

## 0.3.0 – Testversion (2026-12-22)

Schwerpunkt: die Lücken, die beim Test der 0.2.0 sofort auffielen – Bedienung, Menüs,
Desktop-Einbindung, Anzeigen und Fenster.

### Neu

- **Desktop (U1):** Steuerung über MPRIS 2 (`org.mpris.MediaPlayer2.jamplayer`: Wiedergabe,
  Titelwechsel, Spulen, Lautstärke, Metadaten), damit auch Medientasten und die
  Mediensteuerung der Leiste. Eine Instanz: Ein zweiter Aufruf übergibt seine Dateien an das
  laufende Fenster (`--new-instance` startet trotzdem ein weiteres). Fensterbild unter X11
  und Wayland.
- **Playlist-Bedienung (U2):** Mehrfachauswahl mit Umschalt/Strg, Gruppen wählen und
  zuklappen, Tastatur (Pfeile, Pos1/Ende, Bild ↑/↓, Strg+A, Eingabe, Entf), Mausrad und
  Bildlaufleiste, Umsortieren per Ziehen; Änderungen bleiben in der Sitzung.
- **Menüs und Tastenkürzel (U3):** Kontextmenü der Playlist (Abspielen, Hinzufügen, Entfernen,
  Sortieren, Dateiordner öffnen), Hauptmenü am Menüknopf des Skins (Dateien/Ordner öffnen,
  Skinwechsel zur Laufzeit, Immer im Vordergrund, Beenden), Liste der Playlists; Aussehen aus
  dem Skin. Dateiauswahl über das XDG Desktop Portal, sonst `zenity`/`kdialog`. Lokale
  Tastenkürzel (Leertaste, Strg+→/←, →/←, +/−, Einfg, Strg+Einfg, Alt+O, Entf, Eingabe).
- **Spektrum (U4):** `SpectrumDisplay` zeigt die Ausgabe mit 25 Bildern/s (Säulen fallen nach,
  Spitzenmarken); `EqualizerDisplay` zeigt die Equalizer-Kurve.
- **Equalizer-Fenster (U5):** Das Equalizer-Formular des Skins öffnet als eigenes Fenster
  (Skin-Knopf oder Hauptmenü): Bänder, Vorverstärkung, Balance, Ein/Aus, Voreinstellungen;
  Werte und offenes Fenster bleiben in der Sitzung.
- **Fenster (U6):** Größe ändern am Fensterrand (soweit der Skin es erlaubt), eingebettete
  Playlist als eigenes Fenster ablösen (Ziehen oder Hauptmenü) und wieder andocken, Einrasten
  bis 8 px an anderen Fenstern und am Bildschirmrand, eingerastete Fenster gehen mit dem
  Hauptfenster mit; Lagen, Größen und Andockzustand bleiben in der Sitzung.
- **Smoke-Test (U7):** `make smoke` prüft zusätzlich Hauptmenü, Equalizer-Fenster und Spektrum
  unter Xvfb und, wenn weston vorhanden ist, Start, Equalizer-Fenster, Spektrum und Beenden
  unter Wayland.

### Behoben

- Keine `ALSA lib`-Meldungen mehr auf stderr beim Start ohne Audiogerät (BUG-015).
- Balance-Regler: Füllung nach den Einzelbildern des Skins (links Bild 0, rechts Bild 1).

### Bekannte Grenzen

- **Wayland:** Die Lage der Menüs bestimmt der Compositor; Fensterlagen sind weder abfragbar
  noch setzbar, daher kein Ablösen durch Ziehen, kein Einrasten und kein gemeinsames
  Verschieben (Ablösen/Andocken über das Hauptmenü geht).
- **Einrasten** und gemeinsames Verschieben nur unter X11.
- **Dateiinfo** (F4) im Kontextmenü ist ausgegraut.
- **Wellenform** (`WaveformDisplay`) und Vollbild-Visualisierungen (`VisualDisplay`) zeigen nur
  ihren Hintergrund.
- Playlist ohne Registerkarten und Schnellsuche; die Bibliothek ist leer.

## 0.2.0 – Testversion (2026-12-21)

Skin-Oberfläche (ACS3/ACS4/ACS5) mit Playlist, Skripten der Skins, Sitzung und Drag and Drop;
Pakete als .deb und AppImage.
