# JAM|Player – Just another (vibecoded) media Player

**Deutsch** · [English](README.md)

<img src="assets/JAMPlayer-Logo.svg" alt="JAM|Player-Logo" width="360">

> [!WARNING]
> **Sehr frühe Alpha-Version.** JAM|Player ist eine Testversion in aktiver Entwicklung und
> kann Fehler enthalten, die Dateien verändern – etwa beim Bearbeiten von Tags, beim
> Konvertieren oder in der Bibliothek. **Bitte nicht mit der echten Musiksammlung benutzen,
> sondern mit einer Kopie.** Eine Sicherung von `~/.config/jamplayer` vor jedem Update ist
> ebenfalls ratsam.

<img src="manual/images/TerminalUI.png" alt="JAM|Player TerminalUI" width="260">
<img src="manual/images/JAMDarkPlayer.png" alt="JAM|Player JAMDark" width="160">
<img src="manual/images/skin-m5.png" alt="JAM|Player mit dem Skin M5" width="240">
<img src="manual/images/skin-pandemic.png" alt="JAM|Player mit dem Skin Pandemic" width="160">

<sub>Bildschirmfotos: Terminal-Oberfläche, JAM Dark sowie die fremden Skins M5 und Pandemic in JAM|Player. Die fremden Skins und Cover gehören ihren Urhebern und sind nicht enthalten.</sub>

Skinfähiger Audioplayer für Linux in reinem Rust – eine **Cleanroom-Neuimplementierung**
des Funktionsumfangs von AIMP, inklusive Unterstützung der originalen AIMP-Skins
(ACS3/ACS4/ACS5), eines eigenen Skinformats `.jamps` und eines eigenen Skin-/Theme-Editors.

Lizenz: [GPL-3.0-or-later](LICENSE).

> JAM|Player ist ein unabhängiges Projekt und steht in keiner Verbindung zu AIMP
> oder dessen Entwicklern. „AIMP“ wird nur zur Beschreibung der Kompatibilität genannt.

Status: **Testversion 0.14.1 (Alpha).** Änderungen je Version:
[CHANGELOG.md](CHANGELOG.md) · Plan: [docs/PLAN.md](docs/PLAN.md) · Cleanroom-Regeln:
[docs/cleanroom/PROCESS.md](docs/cleanroom/PROCESS.md) · Build: [BUILD.md](BUILD.md) ·
Prüflisten der Testversionen: [docs/pruefliste.md](docs/pruefliste.md)

## Funktionen

- **Skins:** AIMP-Skins ACS5, ACS4 und ACS3 (ACS2 nur grob), Skin-Skripte; mitgeliefert wird
  nur der eigene Standard-Skin **JAM Dark** (`.jamps`). AIMP-Skins liegen **nicht** bei, es
  werden eigene, lokal vorhandene Skin-Dateien benutzt.
- **Wiedergabe:** MP3, AAC, ALAC, FLAC, Ogg Vorbis, Opus, WAV/AIFF/CAF, WavPack, TTA, Monkey's
  Audio, Musepack, AC-3/E-AC-3, DTS, DSD, Tracker-Module, MIDI; Equalizer, ReplayGain,
  Überblendung; Spektrum und Pegelanzeigen.
- **Playlists:** mehrere Playlists, Rückgängig/Wiederholen, deaktivierte Einträge, intelligente
  Playlists, M3U/M3U8/PLS/XSPF/CUE/`.aimppl4`.
- **Musikbibliothek:** Gruppierung, sortier- und filterbare Spaltenköpfe, Bewertungen, Cover;
  auch eingebettet im Hauptfenster (z. B. M5).
- **Internet:** Internetradio (auch HLS) mit Aufnahme, Radio-Browser, Podcasts, Scrobbling.
- **Werkzeuge:** Konverter mit eingebauten Encodern, synchroner Liedtext, Schlaftimer und
  Wecker, Dateiinfo mit Tag-Bearbeitung.
- **Desktop:** MPRIS, Infobereich, globale Tastenkürzel, Skalierung für hochauflösende
  Bildschirme, X11 und Wayland; dazu Terminal- und Zeilenoberfläche (`--tui`).
- **Skin-Editor** (`jam-skin-editor`): Skins ansehen, bearbeiten, neu anlegen und als ACS5
  speichern.

## Struktur

```
apps/jamplayer         Player (Binary)
apps/jam-skin-editor   Skin-/Theme-Editor (Binary)
crates/jam-core        Typen, Ereignisbus, Konfiguration
crates/jam-audio       Decoder, Pipeline, Ausgabe
crates/jam-dsp         EQ, Effekte, ReplayGain, Crossfade
crates/jam-tags        Tags & Cover
crates/jam-playlist    Playlists, Wiedergabereihenfolge, Queue, CUE, Playlist-Formate
crates/jam-session     Wiedergabesitzung (Player + Playlists + Navigation)
crates/jam-library     Musikbibliothek
crates/jam-skin-format Skin-Container (Cleanroom)
crates/jam-skin-engine Skin-Objektmodell, Provider, Bindings, Skripte
crates/jam-render      2D-Rendering, Fenster, Eingabe
crates/jam-net         Radio, Aufnahme, Scrobbling, Podcasts
crates/jam-tools       Konverter, CD-Grabber, Scheduler
crates/jam-plugin-api  Plugin-Schnittstelle
docs/spec              Spezifikationen (Spec-Team, Cleanroom)
```

## Testen

Die Pakete der Testversionen werden vom Projektinhaber vor jeder Freigabe anhand der
[Prüflisten](docs/pruefliste.md) geprüft. Bitte vorher die Warnung oben beachten: **nur mit
einer Kopie der Musiksammlung testen.**

## Installation

Player und Skin-Editor sind getrennte Pakete (seit F1); jedes läuft ohne das andere.

- **.deb** (Debian 12, Ubuntu 22.04 und neuer):
  `sudo apt install ./jamplayer_0.14.1-1_amd64.deb` (Player). Das Paket zieht die Schriften
  (`fonts-liberation`, `fonts-wine`, `fonts-dejavu-core`), die X11-Bibliotheken und ALSA nach;
  empfohlen sind u. a. `ca-certificates` (HTTPS-Sender und -Dienste) und die Encoder für den
  Konverter, vorgeschlagen `fluid-soundfont-gm` (SoundFont für MIDI). Der Skin-Editor:
  `sudo apt install ./jamplayer-skin-editor_0.14.1-1_amd64.deb`
  (Menüeintrag „JAM|Player Skin-Editor“; empfohlen `wl-clipboard`, `xclip` oder `xsel` für die
  Zwischenablage). Beide lassen sich zusammen installieren.
- **AppImage** (x86_64, glibc ≥ 2.35): `chmod +x JamPlayer-0.14.1-x86_64.AppImage`, dann
  direkt starten; der Skin-Editor ist `JamSkinEditor-0.14.1-x86_64.AppImage`. Die Schriften
  sind jeweils enthalten.
- Die vier Pakete der Testversion 0.14.1 (dazu `JAMDark-0.14.1.jamps`): `jamplayer_0.14.1-1_amd64.deb`,
  `jamplayer-skin-editor_0.14.1-1_amd64.deb`, `JamPlayer-0.14.1-x86_64.AppImage`,
  `JamSkinEditor-0.14.1-x86_64.AppImage` (Prüfsummen in `SHA256SUMS`). Lizenzhinweise der
  eingebundenen Bibliotheken: `/usr/share/doc/<paket>/THIRD-PARTY` bzw. im AppImage unter
  `usr/share/doc/`.
- Selbst bauen: `make dist` (Pakete unter `dist/`; Rust ab 1.95), siehe [BUILD.md](BUILD.md).

## Start

```
jamplayer --skin /pfad/zum/skin.acs5 musik/ liste.m3u titel.flac
jamplayer                       # letzte Sitzung, gestoppt am gespeicherten Titel
jamplayer --tui musik/          # Terminal-Oberfläche
jamplayer --help
jam-skin-editor skin.acs5       # Skin-Editor (siehe unten)
```

- **Eingaben:** Dateien, Ordner (rekursiv) und Playlists ersetzen die gespeicherte Playlist;
  Dateien und Ordner lassen sich auch auf das Fenster ziehen (angehängt).
- **Formate:** MP3, AAC-LC, ALAC, FLAC, Ogg Vorbis, WAV/AIFF/CAF, seit 0.9 auch Opus, WavPack
  (`.wv`, Hybrid mit `.wvc`), TTA (`.tta`), Monkey's Audio (`.ape`), Musepack SV8, AC-3/E-AC-3,
  DTS-Kern, DSD (`.dsf`/`.dff`), Tracker-Module (MOD/S3M/XM/IT) und MIDI mit eigener SoundFont
  (Einstellungen → Wiedergabe) (`jamplayer --help`, Abschnitt „Formate“).
- **Skin-Ordner:** Ohne `--skin` gilt der zuletzt benutzte Skin, sonst der erste Skin
  (`.acs5`/`.acs4`/`.acs3`) in `~/.config/jamplayer/skins` (`$XDG_CONFIG_HOME/jamplayer/skins`)
  und im bisherigen Ordner `~/.local/share/jamplayer/skins` (`$XDG_DATA_HOME/jamplayer/skins`);
  bei gleichem Namen gilt `~/.config`. „Skin installieren“ und `.aimppack`-Pakete schreiben nach
  `~/.config/jamplayer/skins`. `--skin` nimmt einen Pfad oder den Namen eines Skins in diesen
  Ordnern, mit oder ohne Endung und ohne Groß-/Kleinschreibung (`jamplayer --skin MeinSkin`).
- **Sitzung und Daten (seit 0.10):** Playlists, aktueller Titel, Position, Lautstärke und Skin,
  die Musikbibliothek und die Podcast-Abos liegen in einer SQLite-Datenbank
  `~/.config/jamplayer/jamplayer.db` (`$XDG_CONFIG_HOME/jamplayer`); geschrieben werden nur
  geänderte Zeilen. Daneben bleiben `settings.json`, `smart-playlists.json`,
  `scrobble-queue.json` und `scrobble-credentials.json`. Beim ersten Start werden vorhandene
  Daten übernommen: `session.json` aus demselben Ordner, `library/library.json` und
  `podcasts.json` aus `~/.local/share/jamplayer` in die Datenbank, Warteschlange und intelligente
  Playlists nach `~/.config/jamplayer`; die Originale bleiben als Sicherung liegen. Die
  Bibliothek steht dabei sofort bereit, in die Datenbank schreibt sie ein Hintergrund-Faden
  (Einstellungen › Bibliothek: „Bibliothek wird übernommen …“); bricht das Programm vorher ab,
  wiederholt der nächste Start die Übernahme. Vor jeder Umstellung des Datenbankformats und
  beim Beenden höchstens einmal am Tag entsteht die Sicherung `jamplayer.db.bak`. Ist die
  Datenbank beim Start beschädigt, wird sie als `jamplayer.db.defekt-<Zeit>` beiseitegelegt
  und aus der Sicherung wiederhergestellt (sonst beginnt sie leer); ein Hinweis erklärt das.
  Heruntergeladene Podcast-Folgen und Caches bleiben unter `~/.local/share/jamplayer` bzw.
  `~/.cache`. `--session DATEI` wählt eine andere Datenbank (`.db`) oder eine JSON-Sitzung
  (`.json`, Bibliothek dann in `library/` daneben); `--no-session`.
- **Playlist bedienen:** Klick wählt, Umschalt+Klick einen Bereich, Strg+Klick einzelne
  Einträge dazu; Klick auf den Gruppenkopf wählt die Gruppe, sein Knopf klappt sie zu.
  Doppelklick oder Eingabe spielt; ↑/↓ (mit Umschalt: Bereich), Pos1, Ende, Bild ↑/↓,
  Strg+A, Entf entfernt die Auswahl. Einträge lassen sich per Ziehen umsortieren (auch
  mehrere). Mausrad und Bildlaufleiste blättern zeilenweise. Entfernen und Reihenfolge
  landen beim Beenden in der Sitzung.
- **Menüs:** Rechtsklick in die Playlist öffnet das Kontextmenü (Abspielen, Hinzufügen ▸
  Dateien/Ordner, Dateiordner öffnen, Ausgewählte/Doppelte/Nicht vorhandene entfernen,
  Sortieren ▸). Ein Menüknopf des Skins öffnet das Hauptmenü (Über, Dateien öffnen, Ordner
  öffnen, Skins ▸ mit Wechsel zur Laufzeit, Immer im Vordergrund, Beenden) bzw. die Liste der
  Playlists. Aussehen aus dem Skin (Gruppe `menu`), sonst hellgrau. Bedienung mit Maus,
  ↑/↓/←/→, Eingabe und Escape. Die Dateiauswahl nutzt das XDG Desktop Portal, sonst `zenity`
  oder `kdialog`.
- **Tastenkürzel** (Fenster mit Fokus): Leertaste Abspielen/Pause, Strg+→/← nächster/
  vorheriger Titel, →/← 5 s spulen, +/− Lautstärke (2 %), Einfg Dateien hinzufügen,
  Strg+Einfg Ordner hinzufügen, Alt+O Dateiordner öffnen, F4 Dateiinfo, Strg+F Schnellsuche,
  Strg+P Einstellungen, Entf entfernen, Eingabe abspielen, Strg+N neue Playlist, F2 Playlist
  umbenennen, Strg+W Playlist löschen. Seit 0.4 im Dialog „Einstellungen“ neu belegbar.
- **Playlists verwalten (0.6, in Arbeit):** Rechtsklick auf eine Registerkarte bzw. die
  Playlist-Liste: Neue Playlist, Umbenennen …, Löschen (mit Nachfrage, wenn sie Einträge hat;
  die letzte Playlist wird geleert), Exportieren … (M3U8, M3U, XSPF, PLS), Importieren ….
  Registerkarten lassen sich per Ziehen umsortieren. Playlist-Dateien auf die Registerleiste
  gezogen werden als neue Playlists geöffnet. Fehlende Dateien erscheinen gedämpft als
  „< nicht gefunden >“ und werden beim Abspielen übersprungen. Auch `.aimppl4`-Playlists
  lassen sich so importieren (Pfade `Z:\…` werden zu `/…`).
- **Konverter (0.6, in Arbeit):** Titel in der Playlist oder Bibliothek wählen, Rechtsklick →
  „Konvertieren …“. WAV, AIFF, FLAC, WavPack, Monkey's Audio, Ogg Vorbis, MP3 oder Opus,
  Zielordner mit Vorlage (`%Artist%/%Album%/%TrackNumber% - %Title%`), Tags und Cover werden
  übernommen, mehrere Titel gleichzeitig. WAV, AIFF, FLAC und WavPack schreibt JAM|Player
  selbst (seit 0.9/F5); wahlweise und für Ogg/MP3/Opus/Monkey's Audio externe Programme:
  `flac`, `wavpack`, `vorbis-tools`, `lame`, `opus-tools` bzw. `mac`.
- **Synchroner Liedtext (0.6, in Arbeit):** Liedtext mit LRC-Zeitmarken im Tag, als
  `.lrc`-Datei gleichen Namens neben der Audiodatei (z. B. `Lied.mp3` + `Lied.lrc`) oder als
  ID3-`SYLT` läuft in der Infobox und der Dateiinfo mit; die aktuelle Zeile ist hervorgehoben
  und bleibt im oberen Drittel. Selbst blättern hält das Mitscrollen 5 s an; ein Klick auf eine
  Zeile der Infobox springt dorthin.
- **Schlaftimer und Wecker (0.6, in Arbeit):** Hauptmenü „Schlaftimer …“ bzw. „Wecker …“.
  Schlaftimer nach N Minuten, zu einer Uhrzeit, am Ende des Titels oder der Playlist: anhalten
  (wahlweise ausklingen lassen), JAM|Player beenden, Ruhezustand oder Herunterfahren (über
  logind, 30 s Meldung mit Abbrechen); Restzeit im Tooltip des Infobereichs. Wecker startet
  eine Playlist oder Datei zu einer Uhrzeit an gewählten Wochentagen mit ansteigender
  Lautstärke, solange JAM|Player läuft.
- **Einstellungen (0.4, in Arbeit):** Hauptmenü „Einstellungen …“ oder Strg+P. Seiten
  Wiedergabe (Ausgabegerät – gilt ab dem nächsten Start, `--device` hat Vorrang –,
  ReplayGain, Überblendung, Pause zwischen Titeln, Lautstärkeschritt), Oberfläche (Skin,
  Sprache Deutsch/Englisch, Schnellinfo, Immer im Vordergrund, Schließen in den Infobereich),
  Tastenkürzel (Taste anklicken, neue Taste drücken; Escape bricht ab, Rücktaste entfernt;
  belegte und feste Tasten werden abgelehnt; globale Kürzel beim Desktop neu anfragen) und
  Über. Alles gilt sofort und steht in `settings.json` neben der Sitzungsdatei
  (`~/.config/jamplayer/settings.json`).
- **Sprache (0.4, in Arbeit):** Deutsch oder Englisch; ohne Wahl im Dialog aus `LANG`
  (`LANG=en_US.UTF-8 jamplayer` = Englisch).
- **Spektrum:** `SpectrumDisplay` des Skins zeigt die Ausgabe (nach der Klangbearbeitung,
  unabhängig von der Lautstärke) mit 25 Bildern/s: Säulen fallen nach, Spitzenmarken sinken
  beschleunigt; gestoppt ist die Anzeige leer und braucht keine Rechenzeit.
  `EqualizerDisplay` zeigt die Equalizer-Kurve und die Vorverstärkung.
- **Equalizer-Fenster:** Hat der Skin ein Formular `EqualizerFrame`, öffnet und schließt es
  der Equalizer-Knopf des Skins oder „Equalizer“ im Hauptmenü; es erscheint als eigenes
  Fenster unter dem Hauptfenster. Die Schieber stellen die Bänder (±15 dB, 0,1-dB-Schritte),
  die Vorverstärkung und die Balance ein und wirken sofort; der Schalter des Skins schaltet
  den Equalizer ein/aus. Voreinstellungen (Flat, Rock, Pop, Jazz, Klassik, Bass, Höhen,
  Stimme) und „Zurücksetzen“ stehen im Menü am Voreinstellungsknopf des Skins, sonst im
  Hauptmenü unter „Equalizer-Einstellungen ▸“. Werte, Ein/Aus, Balance und ob das Fenster
  offen ist, bleiben in der Sitzung.
- **Fenster:** Am Rand des Fensters (bis 4 px nach innen vom sichtbaren Rand) ändert Ziehen
  die Größe, soweit der Skin es erlaubt; sonst verschiebt es das Fenster. Die eingebettete
  Playlist lässt sich durch Ziehen an einer freien Fläche als eigenes Fenster ablösen
  (Hauptmenü „Playlist abdocken“/„Playlist andocken“ geht ebenso). Fenster rasten bis 8 px
  aneinander und am Bildschirmrand ein; das Hauptfenster nimmt eingerastete Fenster mit. Zum
  Wiederandocken die abgelöste Playlist mit Strg an der Titelzeile ziehen und über dem
  Hauptfenster loslassen (auch unter Wayland) oder das Hauptmenü nutzen. Unter Wayland Ablösen
  nur über das Menü. Lagen, Größen und der Andockzustand
  bleiben in der Sitzung.
- **Lautstärkeregler:** Einstellungen › Wiedergabe › „Lautstärkeregler“ wählt den Verlauf: logarithmisch (Standard), linear oder gehörrichtig.
- **Lesezeichen** zeigen ihren Typ (Datei, Podcast, Radio) und lassen sich über das Hauptmenü („Lesezeichen entfernen“) oder mit Entf im Bibliotheksreiter „Lesezeichen“ entfernen.
- **Ohne Audiogerät** öffnet das Fenster trotzdem; die Wiedergabe läuft dann ohne Ton
  (eine Meldung auf stderr; die Meldungen der ALSA-Bibliothek nur mit `JAMPLAYER_DEBUG=1`).
- Skriptfehler eines Skins stehen als `Skriptfehler: …` auf stderr; der Skin läuft weiter.
  Weitere Hinweise zum Skin (z. B. noch nicht unterstützte Datenquellen) nur mit
  `JAMPLAYER_DEBUG=1`.
- **Desktop (MPRIS):** Skin- und Terminal-Oberfläche lassen sich über den Desktop steuern
  (Medientasten, Mediensteuerung der Leiste, `playerctl play-pause`, `playerctl next`,
  `playerctl volume 0.5`, `playerctl metadata`); Name `jamplayer`. Ohne Session-Bus läuft
  JAM|Player ohne diese Einbindung (Hinweis nur mit `JAMPLAYER_DEBUG=1`).
- **Infobereich (0.4, in Arbeit):** Symbol mit Tooltip (aktueller Titel) und Menü
  (Abspielen/Pause, Stopp, Weiter, Zurück, Fenster zeigen/verstecken, Beenden); Linksklick
  zeigt/versteckt alle Fenster, Mittelklick Abspielen/Pause, Mausrad Lautstärke. Mit
  „Beim Schließen in den Infobereich“ im Hauptmenü versteckt Schließen die Fenster, statt zu
  beenden (nur wenn ein Infobereich da ist; unter Wayland: minimieren).
- **Dateiinfo (0.4, in Arbeit):** F4 oder „Dateiinfo“ im Kontextmenü der Playlist öffnet ein
  eigenes Fenster (Farben und Schrift aus dem Skin-Menü, bei zu wenig Kontrast ganz in der
  Vorgabe) zum Eintrag mit Fokus: Pfad mit
  Knöpfen Pfad kopieren, Ordner öffnen, vorheriger/nächster Eintrag (durch die markierten
  bzw. alle Einträge, Zähler „i / n“); Karten „Allgemein“ (Titel, Interpret, Album,
  Albuminterpret, Genre, Jahr, Titelnummer, Kommentar; Format, Dauer, Qualität, Größe,
  Geändert, ReplayGain; Cover aus der Datei oder `cover`/`folder`/`front`/`album` im Ordner)
  und „Liedtext“. Felder: Tab/Eingabe nächstes Feld, Strg+A/C/X/V, Strg+S speichert, Escape
  schließt; bei ungespeicherten Änderungen fragen Schließen und Blättern „Änderungen
  speichern?“ (Ja/Nein/Abbrechen, Tasten J/N/Escape). Gespeichert wird nur,
  wenn die Datei seit dem Öffnen unverändert ist; Playlist und MPRIS zeigen die neuen Werte
  sofort. Nicht beschreibbare Formate sind nur lesbar. Die Zwischenablage des Desktops nutzt
  `wl-copy`/`wl-paste` (Wayland) bzw. `xclip`/`xsel` (X11), sonst nur innerhalb von JAM|Player.
- **Infobox, Schnellinfo, Tray-Steuerung (0.4, in Arbeit):** bringt der Skin die Formulare
  mit, öffnet „Infobox“ im Hauptmenü die Infobox zum laufenden Titel (mittig, danach an der
  gemerkten Stelle; Knöpfe Tags bearbeiten, Info/Datei kopieren). Nach 1 s über einem
  Playlist-Eintrag erscheint die Schnellinfo neben der Maus (Hauptmenü „Schnellinfo“, unter
  Wayland aus). „Steuerung zeigen“ im Menü des Symbols öffnet die Tray-Steuerung an der Maus
  (Anheften, Im Vordergrund, Wiederherstellen; schließt bei Fokusverlust). Pegelanzeigen
  folgen der Ausgabe.
- **Schnellsuche (0.4, in Arbeit):** Klick ins Suchfeld des Skins oder Strg+F, dann tippen:
  die Playlist zeigt nur Treffer in Titel, Interpret, Album oder Dateiname (Nummern und
  Gruppensummen bleiben); Eingabe spielt den ausgewählten Treffer, Escape leert das Feld.
- **Wellenform und Visualisierung (0.4, in Arbeit):** `WaveformDisplay` zeigt die Wellenform
  der Ausgabe; ein Klick auf `VisualDisplay` schaltet die eingebaute Visualisierung um (aus,
  Spektrum, Oszilloskop; in der Sitzung gespeichert). Bildlaufleisten an anderen Bereichen als
  der Playlist erscheinen nur, wenn es etwas zu blättern gibt.
- **Globale Tastenkürzel (0.4, in Arbeit):** über das XDG Desktop Portal (`GlobalShortcuts`,
  z. B. KDE Plasma, GNOME ab 48): Abspielen/Pause, Stopp, Weiter, Zurück, Lauter, Leiser,
  Fenster zeigen; Vorschläge Strg+Alt+Pos1/Ende/Bild↓/Bild↑/Plus/Minus/J, der Desktop fragt
  beim ersten Start nach und legt die Tasten fest.
- **Eine Instanz:** Läuft JAM|Player schon, hängt `jamplayer titel.flac` (auch Doppelklick im
  Dateimanager) die Eingaben an die Playlist der laufenden Instanz an, spielt den ersten neuen
  Titel und endet sofort; `jamplayer` ohne Eingaben holt das Fenster nach vorn.
  `jamplayer --new-instance …` startet trotzdem ein weiteres Fenster.
- Selbsttest unter Xvfb: `make smoke` (eigener Testskin, erzeugte WAV-Dateien, Klicks auf
  Abspielen/Pause/Weiter/Stopp/Beenden; Hauptmenü, Equalizer-Fenster, Spektrum beim Testton;
  Einstellungen mit Sprachwechsel, Dateiinfo, Infobox; mit weston zusätzlich unter Wayland
  ohne Klicks: Equalizer-Fenster, Spektrum, Menü-Popup über den Testzugang
  `JAMPLAYER_TEST_MENU`, Beenden über MPRIS; Skin-Editor: ändern/Strg+Z/speichern,
  Skriptfehler korrigieren, neuer Skin → kopieren/ziehen/einfügen → im Player öffnen). Eigene Skins zusätzlich prüfen:
  `make smoke SMOKE_SKINS=/pfad/a.acs5:/pfad/b.acs4`. MPRIS, eine Instanz und Fensterbild:
  `make test-desktop` (privater Session-Bus, braucht `dbus-run-session` und `playerctl`;
  dazu Infobereich und globale Kürzel mit Test-Watcher und Test-Portal).

## Skin-Editor

Start: `jam-skin-editor [DATEI]` (Paket `jamplayer-skin-editor` mit Menüeintrag „JAM|Player
Skin-Editor“) bzw. `JamSkinEditor-0.14.1-x86_64.AppImage [DATEI]`; `--help`, `--version`.
Öffnet ACS5, ACS4 und ACS3 Variante B (ältere Formate werden als neue `.acs5` gespeichert),
auch per Strg+O oder Ablegen. Fenster: links Struktur bzw. Ressourcen (F4 wechselt), Mitte die
Vorschau mit der Engine, rechts der Inspektor. Deutsch/Englisch nach `LANG`. `--scale auto|PROZENT` setzt die Skalierung; ohne Angabe gilt die Einstellung `ui_scale` des Players.

| Bereich    | Tasten                                                                                                                                                                                                                                      |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Datei      | Strg+N neuer Skin, Strg+O öffnen, Strg+S speichern (ACS5), Strg+Umschalt+S speichern unter, Strg+Q beenden                                                                                                                                  |
| Rückgängig | Strg+Z, Strg+Y bzw. Strg+Umschalt+Z (unbegrenzt; Menü zeigt den Schritt)                                                                                                                                                                    |
| Liste      | Tippen filtert, ↑/↓, Bild ↑/↓, Pos1/Ende wählen, ←/→ klappen, Tab zum Inspektor                                                                                                                                                             |
| Elemente   | Einfg anlegen, Entf löschen, F2 umbenennen, Strg+D duplizieren, Alt+Pfeile verschieben, Strg+C/X/V kopieren/ausschneiden/einfügen (auch zwischen Fenstern und Skins), Strg+Umschalt+N neues Formular, Menü „Bearbeiten › Formular klonen …“ |
| Inspektor  | Eingabe/F2 öffnet den Editor des Werts, Entf setzt auf die Vorgabe zurück                                                                                                                                                                   |
| Vorschau   | Klick wählt, Ziehen verschiebt, Griffe ändern die Größe, Pfeile 1 px (Umschalt 10 px), Strg+Klick oder Rahmen wählt mehrere, Strg+G Raster, Menü „Anordnen“ (ausrichten, verteilen), Escape bricht ab                                       |
| Ressourcen | Strg+I importieren, Strg+E exportieren (Strg+Umschalt+E alle), Menü „Ressourcen“ (ersetzen, umbenennen, löschen, ungenutzte finden)                                                                                                         |
| Textur     | Enter/Strg+T öffnet, Strg+Plus/Minus bzw. Strg+Rad zoomt, Strg+P spielt Einzelbilder ab, Escape schließt                                                                                                                                    |
| Skript     | Enter/Strg+T öffnet, Strg+F suchen, Strg+G zum Fehler, Tab/Umschalt+Tab einrücken, Strg+H Handler anlegen, Escape schließt                                                                                                                  |

## Bekannte Einschränkungen

- `VisualDisplay`: nur die eingebaute Visualisierung, keine Vollbild-Visualisierungen.
- Laufschrift: Bewegung nur angenähert.
- Playlist: keine Registerkarten. Beim Ziehen zum Umsortieren gibt es
  noch keine Einfügemarke.
- Menüs unter Wayland: Popups am Fenster (seit 0.4/V6); Umklappen am Bildschirmrand macht
  der Compositor (weston 10 nicht).
- Dateiinfo: keine Karte „Wellenform“; Cover nur anzeigen (nicht ändern); CUE-Abschnitte
  werden nicht beschrieben.
- Infobox und Schnellinfo: kein Cover, keine Bewertung; Liedtext nicht blätterbar.
- Fensterschicht mit winit 0.31.0-beta.5 (Vorabversion); Drag & Drop bitte von Hand prüfen.
- Unter Wayland lassen sich Fenster nicht verstecken (Infobereich); dort werden sie minimiert.
- Fenster unter Wayland: Lagen sind weder abfragbar noch setzbar; kein Ablösen durch Ziehen,
  kein Einrasten, kein gemeinsames Verschieben (X11: alles).
- AIMP2-Skins (ACS2, ACS3 Variante A) nur grob; im Skin-Editor nicht zu öffnen.
- Skin-Editor: Skript-Kommentare gehen beim Speichern verloren; Grenzen im
  [CHANGELOG.md](CHANGELOG.md) (0.8.0, „Bekannte Grenzen“).
- Formate und Konverter: Grenzen im [CHANGELOG.md](CHANGELOG.md) (0.9.0, „Bekannte
  Grenzen“; Stand 0.14.0 ebenda), u. a. keine WMA. WavPack-, TTA-, APE-, Musepack-SV7- und AC-3/DTS-Dateien
  werden beim Öffnen ganz in den Speicher gelesen. MIDI braucht eine SoundFont (SF2): selbst
  gewählt oder aus `/usr/share/sounds/sf2/` (z. B. Paket `fluid-soundfont-gm`).
- DSD als DoP nur, wenn das Ausgabegerät schon in der DoP-Rate (DSD-Rate/16) mit 32 Bit
  Ganzzahl läuft. JAM|Player schaltet das Gerät nicht je Titel um, auch nicht in 0.14.0
  (bekannte Grenze, Antwort 447); sonst wird DSD wie bisher als PCM ausgegeben.
- Scrobbling: Last.fm/Libre.fm ungetestet gegen den echten Dienst (nur gegen eigene
  Attrappen; deren API-Doku war nicht erreichbar, Antwort 306). ListenBrainz nach der
  öffentlichen Doku.
- Podcasts: nur gegen eigene lokale Feeds getestet; Spulen in gestreamten Folgen braucht
  Bereichsanfragen (`Range`) des Servers, sonst wird bis zur Stelle vorgelesen.

## Geprüfte Skins

Prüfliste des Spec-Teams (Bildvergleich mit dem Original in der Referenzumgebung; Anteil
abweichender Pixel). Die Skins gehören ihren Autoren und liegen nicht bei.

| Zustand               | Skin                                        | Abweichung |
| --------------------- | ------------------------------------------- | ---------- |
| gestoppt mit Playlist | Pandemic                                    | 0,17 %     |
|                       | Bliss 4K                                    | 1,6 %      |
|                       | Fantasy                                     | 1,2 %      |
|                       | WMP8                                        | 4,4 %      |
| Ruhebild              | Obsidian AIO, EuphoriaLux, WMP8, WMP12BetaX | 0 %        |
|                       | GPM, WMP11, Pandemic                        | < 0,01 %   |
|                       | Fantasy, WMP11Beta                          | < 0,04 %   |
|                       | WMP9                                        | 0,12 %     |
|                       | Bliss                                       | 0,25 %     |
|                       | M5                                          | 0,55 %     |
