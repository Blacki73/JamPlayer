# JAM|Player – Just another (vibecoded) media Player

<img src="assets/JAMPlayer-Logo.svg" alt="JAM|Player-Logo" width="360">

Skinfähiger Audioplayer für Linux in reinem Rust – eine **Cleanroom-Neuimplementierung**
des Funktionsumfangs von AIMP, inklusive Unterstützung der originalen AIMP-Skins
(ACS3/ACS4/ACS5) und eines eigenen Skin-/Theme-Editors.

Lizenz: [GPL-3.0-or-later](LICENSE).

> JAM|Player ist ein unabhängiges Projekt und steht in keiner Verbindung zu AIMP
> oder dessen Entwicklern. „AIMP“ wird nur zur Beschreibung der Kompatibilität genannt.

Status: **Testversion 0.14.0 „Bibliothek“** – Musikbibliothek mit sortier- und filterbaren
Spaltenköpfen, eingebettet (z. B. M5) voll bedienbar und flüssig auch mit großen Sammlungen;
Anzeigename „JAM|Player“; JAM Dark setzt Farben und Startzustände selbst. Seit 0.13.0:
Skalierung für hochauflösende Bildschirme (automatisch nach dem Desktop oder von Hand, scharfe
Schrift, Bildvarianten), eigener Standard-Skin JAM Dark, eigenes Skinformat `.jamps`,
Rückmeldung der Bedienelemente in den Dialogen. Seit 0.12.0: Podcast-Folgen ohne Bewertung,
Terminal-Oberfläche mit Funktionstasten und Playlist-Verwaltung, eigenes Equalizer-Fenster für
Skins ohne Equalizer-Formular, Messa: Playlist aus-/abdocken, kurze Geräteliste, Strom in
PipeWire als „JAM|Player“, Wayland-Symbol auch für das AppImage. Seit 0.11.0: Schnellinfo immer
zum überfahrenen Eintrag, Podcast-Fortschritt mit Fortsetzen und „gehört“, Sortierung nach
Datum, Aufklapplisten in den Einstellungen, Skins M5, Messa und Deep Dark wie im Original,
geordnetes Beenden bei Strg+C bzw. `kill`. Seit
0.10.0: gemeinsame Datenbank für Sitzung, Playlists, Bibliothek und Podcasts unter
`~/.config/jamplayer` (einmalige Übernahme, tägliche Sicherung), Rückgängig/Wiederholen in der
Playlist, deaktivierte Einträge, vollständigere ACS4-Skins, Skins installieren (`.aimppack`),
`.aimppl4`/XSPF mit AIMP-Erweiterungen, Fuzzing und abgefangene Abstürze. Seit 0.9.0: WavPack, TTA, Monkey's Audio, Musepack, AC-3/E-AC-3,
DTS, Opus, DSD, Tracker-Module und MIDI; Konverter mit eingebauten Encodern; Player und
Skin-Editor als getrennte Pakete; Playlist „Podcasts“ mit Podcast-Suche, Kurzinfos.
Skin-Editor (`jam-skin-editor`): Skins ansehen, bearbeiten,
neu anlegen und als ACS5 speichern; Internetradio (auch HLS) mit Aufnahme, Radio-Browser,
Scrobbling und Podcasts; Skin-Oberfläche mit Playlist (verwalten, Export/Import),
Musikbibliothek, Bewertungen, Cover, intelligenten Playlists, Schlaftimer und Wecker, Konverter,
synchronem Liedtext, Menüs, Spektrum, Dateiinfo, Einstellungen, Equalizer-Fenster,
Fensterverwaltung, Skripten und Sitzung (siehe [Testen](#testen),
Änderungen: [CHANGELOG.md](CHANGELOG.md)); dazu Terminal- und Zeilenoberfläche. Plan: [docs/PLAN.md](docs/PLAN.md) ·
Cleanroom-Regeln: [docs/cleanroom/PROCESS.md](docs/cleanroom/PROCESS.md) ·
Build: [BUILD.md](BUILD.md)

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

Die Testversion 0.14.0 bringt die Spaltenköpfe der Musikbibliothek (Sortieren, Filtern), die
voll bedienbare eingebettete Bibliothek (M5) und eine flüssige Bibliothek; 0.13.0 brachte die
Skalierung für hochauflösende Bildschirme, den eigenen Standard-Skin JAM Dark und das Format
`.jamps`; 0.12.0 brachte den Feinschliff nach den
Rückmeldungen zu 0.11.0 (Podcasts, Terminal-Oberfläche, Messa und Deep Dark, Geräteliste,
PipeWire, Wayland); 0.11.0 setzte die
Rückmeldungen zu 0.10.0 um (Schnellinfo, Podcasts, Menüs, Einstellungen, Skins M5, Messa und
Deep Dark, Signale); seit 0.10.0 die gemeinsame Datenbank
mit neuen Ablageorten, Rückgängig in der Playlist, ACS4-Nachträge und viele Härtungen; seit
0.9.0 neue Formate, eingebaute Encoder
und getrennte Pakete für Player und Skin-Editor (siehe [Skin-Editor](#skin-editor)). Sie zeigt
AIMP-kompatible Skins (ACS3/ACS4/ACS5) im Fenster, mit Internetradio, Aufnahme, Radio-Browser, Scrobbling, Podcasts, Playlist,
Musikbibliothek, Bewertungen, Cover, intelligenten Playlists, Schlaftimer und Wecker,
Konverter, synchronem Liedtext, Menüs, Spektrum,
Equalizer-Fenster, Dateiinfo, Infobox, Schnellinfo, Einstellungen, Wiedergabe und den
Skripten der Skins. Mitgeliefert wird nur der eigene Skin JAM Dark; AIMP-Skins liegen
**nicht** bei, es werden eigene, lokal vorhandene Skin-Dateien benutzt. Neu seit 0.10.0: [CHANGELOG.md](CHANGELOG.md).

### Prüfliste 0.14.0

Für den Projektinhaber vor der Freigabe. Daten und Ablageorte sind dieselben wie in 0.13.0;
eine Kopie von `~/.config/jamplayer` schadet trotzdem nicht. Für den ersten Start mit leerem
Profil: `HOME=$(mktemp -d) jamplayer`.

- [ ] **Anzeigename:** Fenstertitel, Hauptmenü („Über JAM|Player“), Über-Dialog, Hilfe,
  Infobereich, Anwendungsmenü und `jamplayer --version` bzw. `jam-skin-editor --version`
  zeigen „JAM|Player“ (bzw. „JAM|Player Skin Editor“); Befehl und Pakete heißen weiter
  `jamplayer`.
- [ ] **M5-Bibliothek:** mit M5 und gesetzten Musikordnern starten – die eingebettete
  Bibliothek zeigt die Titel (Zähler im Fuß stimmt). Reiter „Local files“/„Bookmarks“ wechseln
  die Quelle; Klick auf einen Spaltenkopf sortiert auf → ab → unsortiert (Pfeil im Kopf);
  Filterknopf öffnet die Werteliste unter dem Kopf, ein Wert abgewählt + OK filtert (Symbol
  orange, Zähler folgt), „alle“ + OK hebt auf. Gruppierung „No grouping“ → „Interpret“ füllt
  den Baum und führt die Beschriftung nach; Escape schließt Gruppierungs- und Filtermenü.
  Nach einem Neustart sind Sortierung und Filter noch da.
- [ ] **Bibliothek flüssig (BUG-085):** mit der eigenen Sammlung (eingebettet und im eigenen
  Fenster) Maus über die Tabelle bewegen, rollen, Zeilen und Baumknoten anklicken,
  Gruppierung wechseln – ohne spürbare Verzögerung, auch bei laufender Visualisierung.
- [ ] **Spaltenköpfe in Messa und JAM Dark:** Bibliotheksfenster öffnen – Sortieren und
  Filtern wie oben; „Dateiname“ und „Dauer“ haben keinen Filterknopf; ein Klick auf den
  Filterknopf sortiert nicht; Abbrechen und Klick daneben ändern nichts. In JAM Dark ist das
  Filtersymbol bei wirksamem Filter orange.
- [ ] **Schrift bei Skalierung (BUG-079):** bei 130 % bzw. 150 % – Schrift in Skins (M5,
  Messa, JAM Dark), Dialogen und im Skin-Editor glatt, ohne Treppen oder grobe Pixel.
- [ ] **Logo im Über-Dialog:** Hauptmenü › Über JAM|Player – das JAM|Player-Logo steht oben,
  scharf auch bei Skalierung.
- [ ] **Skin-Editor:** einen großen Skin öffnen – Struktur und Ressourcen haben
  Bildlaufleisten (Rad und Ziehen); die rechte Spalte lässt sich an der Trennlinie breiter
  und schmaler ziehen; im leeren Filterfeld blinkt die Schreibmarke.
- [ ] **Wiederandocken durch Ziehen:** Messa bzw. JAM Dark – Playlist abdocken, dann zurück an
  die Seite des Hauptfensters ziehen, an der sie angedockt war: sie dockt wieder an. Nach einem
  Skinwechsel ist die Playlist des neuen Skins wieder abdockbar; Pfeiltasten heißen in den
  Tastenkürzeln „Pfeil hoch“ usw.
- [ ] **JAMDark-0.14.0.jamps in dist:** neben den vier Paketen liegt
  `JAMDark-0.14.0.jamps` (in `SHA256SUMS`); per Doppelklick installieren und anwenden.

### Prüfliste 0.13.0 (bisheriges)

Daten und Ablageorte sind dieselben wie in 0.12.0.

- [ ] **JAM Dark beim ersten Start:** mit leerem Profil starten – JAM Dark erscheint kompakt
  (560 × 230 bei 100 %) mit Cover, Informationsblock und Pegelanzeige. Knöpfe zeigen Hover und
  Drücken; ein Titel läuft: Informationsblock mit Titel, Interpret, Album, Format und „3 / 12“
  (leere Felder rücken nach), Pegel bewegt sich, Zeitanzeige „0:14 / 2:00“ bündig mit dem
  Cover. Playlist-Knopf blendet die Playlist ein und aus (Fenster wächst und schrumpft);
  Reiterleiste ziehen dockt sie ab (Hauptfenster wieder kompakt), zurückziehen dockt an.
  Bibliothek (Spaltenköpfe deutsch), Equalizer, Schnellinfo und Tray-Fenster öffnen.
- [ ] **Skalierung automatisch (130 %):** Desktop auf 130 % – JAM Dark kompakt 728 × 299, Schrift
  scharf, Symbole ohne Treppen; Klicks, Schieber, Einrasten und Griffzonen treffen; Menüs,
  Schnellinfo und Dialoge gleich groß skaliert. Desktop-Skalierung während des Laufs ändern
  bzw. Fenster auf einen anderen Bildschirm ziehen – Größe folgt, die linke obere Ecke bleibt,
  die angedockte Playlist bleibt angedockt.
- [ ] **Skalierung von Hand:** Einstellungen › Oberfläche › Skalierung: 100 %, 150 %, 200 % und
  „Eigener Wert“ (zweite Zeile, 5-%-Schritte) wirken sofort; nach einem Neustart gilt der Wert
  weiter. `jamplayer --scale 150` hat Vorrang vor der Einstellung, `--scale auto` folgt dem
  Desktop.
- [ ] **Messa:** Playlist abdocken verkleinert das Hauptfenster, andocken vergrößert es; die
  abgedockte Playlist maximiert sich mit ihrem eigenen Knopf (nicht das Hauptfenster).
- [ ] **M5 abdocken:** Reiterkopf der Playlist ziehen – sie wird ein eigenes Fenster, das
  Hauptfenster behält die Größe, die Bibliothek nimmt den Platz ein.
- [ ] **Hover in den Dialogen:** Einstellungen, Dateiinfo, Konverter u. a. – Knöpfe, Reiter,
  Auswahl- und Aufklappfelder samt Einträgen, Schalter und Eingabefelder zeigen Hover, Drücken,
  deaktiviert und Tastaturfokus (Tab).
- [ ] **`.jamps` per Doppelklick:** eine `.jamps` (z. B. aus `/usr/share/jamplayer/skins`
  kopiert und umbenannt) im Dateimanager doppelklicken – JAM|Player installiert sie nach
  `~/.config/jamplayer/skins` und wendet sie an; sie steht danach in der Skinauswahl.
- [ ] **Skin-Editor-Vorschau mit Skalierung:** JAM Dark öffnen, in der Werkzeugleiste
  „Vorschau: N %“ durchschalten (100 → 125 → 150 → 175 → 200 %) – die Vorschau zeigt das
  skalierte Bild; Ressourcen › Bildsatz markiert die bei N % genommene Variante; „Als ACS5
  exportieren …“ meldet entfernte Erweiterungen.

### Prüfliste 0.12.0 (bisheriges)

Daten und Ablageorte sind dieselben wie in 0.11.0.

- [ ] **PipeWire-Name:** einen Titel abspielen, dann `pactl list sink-inputs` (bzw.
  `pw-dump | grep -A3 '"application.name"'`) – der Strom heißt „JAM|Player“
  (`application.name`, `node.description`), `media.role` = „Music“,
  `application.icon-name` = `io.github.blacki73.JamPlayer`; in der Lautstärkeregelung mit
  JAM|Player-Symbol. Mit selbst gesetztem `PIPEWIRE_ALSA` bleibt dessen Inhalt.
- [ ] **Wayland-Symbol mit dem AppImage:** ohne installiertes .deb das AppImage starten – die
  Anwendungsleiste zeigt das JAM|Player-Symbol, auch für die abgedockte Playlist und das
  Einstellungsfenster. `~/.local/share/applications/io.github.blacki73.JamPlayer.desktop`
  (mit `X-JamPlayer-AppImage=true`) ist angelegt; mit `appimage_desktop_integration = false`
  in `~/.config/jamplayer/settings.toml` ist sie nach dem nächsten Start wieder weg. Mit
  installiertem .deb legt das AppImage nichts an.
- [ ] **Geräteliste:** Einstellungen › Wiedergabe › Ausgabegerät – Systemstandard, PipeWire
  bzw. PulseAudio, dann je Ausgang ein Eintrag „Karte – Ausgang“ (etwa „Arctis Nova 7 – USB
  Audio“), keine Doppel mit Kartennummer, kein `usbstream`. „Alle ALSA-Geräte anzeigen“ zeigt
  zusätzlich „… – direkt, bit-genau“ (mit Hinweis bei der Wahl) und den Rest.
  `jamplayer --list-devices` bzw. `--list-devices --all` entsprechend. Ein vorher gewähltes
  Gerät steht weiter in der Liste.
- [ ] **Terminal-Fußzeile:** `jamplayer --tui` – Fußzeile F1 Hilfe … F10 Beenden; F2
  Playlist-Menü (Neu, Laden, Speichern unter, Umbenennen, Schließen), F4 Hinzufügen mit
  Tab-Vervollständigung, F5 Sortieren, F7 neue Playlist, F8 Eintrag entfernen; bei einem
  Radiosender „Interpret – Titel · Sender“ mit sofortigem Titelwechsel. Schmale Terminals
  kürzen die Fußzeile.
- [ ] **Messa abdocken:** Playlist ausblenden (Knopf) verkleinert das Hauptfenster, einblenden
  vergrößert es; abdocken und andocken ebenso. Abgedockt blendet der Knopf das Playlist-Fenster
  aus und ein, ihr Schließen-Knopf verbirgt sie; keine Meldung „nicht unterstützt“.
- [ ] **Equalizer ohne Skin-Formular (Messa, Deep Dark):** Hauptmenü › Equalizer öffnet das
  eigene Fenster; „Vorverst.“ und alle Frequenzen lesbar, nichts überlappt; Regler, Ein/Aus,
  Voreinstellungen, Zurücksetzen wirken. Hauptmenü › Musikbibliothek schaltet die eingebettete
  Bibliothek; nichts ist ausgegraut.
- [ ] **Bibliotheksfarben (Messa, Deep Dark):** Zeilentext in den Farben des Skins, nicht
  schwarz; ausgewählte bzw. fokussierte Zeile und Zeile unter der Maus in ihren Farben.
- [ ] **Podcasts:** Folgen ohne Sterne und ohne „Bewertung“ im Kontextmenü; Sortierung (etwa
  nach Titel) bleibt nach „Als gehört markieren“ und „Aktualisieren“.
- [ ] **Zurück überspringt deaktivierte Einträge:** A, B (deaktiviert), C; bei C „Vorheriger
  Titel“ – A.
- [ ] **AppImage und `kill`:** AppImage im Terminal starten, Playlist ändern, `kill <PID des
  AppImage>` – beim nächsten Start ist die Änderung da.

### Prüfliste 0.11.0 (bisheriges)

Daten und Ablageorte sind dieselben wie in 0.10.0.

- [ ] **Schnellinfo in Radio und Podcasts (AimpModern):** Skin AimpModern, ein Titel aus
  „Default“ läuft; in den Playlists „Radio“ und „Podcasts“ über Einträgen verweilen – die
  Schnellinfo zeigt Name und Bild des überfahrenen Eintrags (Senderlogo, Bild der Folge bzw.
  des Podcasts, sonst den Platzhalter), nie das Cover des laufenden Titels.
- [ ] **Podcast-Fortschritt und Fortsetzen:** eine Folge anspielen und nach etwa einem Drittel
  stoppen – Podcast-Fenster und Playlist „Podcasts“ zeigen „33 %“; aus der Playlist erneut
  starten, sie setzt an der Stelle fort.
- [ ] **„Gehört“:** bis kurz vor Schluss spulen (Rest unter 30 s) bzw. ans Ende laufen lassen –
  „gehört“; Kontextmenü der Playlist „Als gehört markieren“/„Als nicht gehört markieren“.
- [ ] **Sortierung nach Datum:** Playlist „Podcasts“, Sortiermenü „nach Datum (neueste
  zuerst)“ bzw. „(älteste zuerst)“ – bleibt nach „Aktualisieren“ und einem Neustart erhalten
  (Einstellungen › Podcasts › Reihenfolge, auch „wie im Feed“).
- [ ] **Zielordner:** Einstellungen › Podcasts › Ordner zeigt `<Musikordner>/Podcasts`; einen
  anderen wählen, eine Folge laden – sie liegt dort unter dem Namen des Abos; ältere Folgen
  bleiben, wo sie waren, und lassen sich weiter abspielen und löschen.
- [ ] **„Hinzufügen“-Menü:** Kontextmenü der Playlist › Hinzufügen › „Podcast hinzufügen …“
  öffnet die Podcast-Suche, „Radiosender hinzufügen …“ den Radio-Browser.
- [ ] **Aufklapplisten in den Einstellungen:** Ausgabegerät, Skin und Sprache öffnen eine Liste
  unter dem Feld; Mausrad blättert, Escape bzw. Klick daneben schließt.
- [ ] **M5:** Transport- und weitere Symbolknöpfe zeigen ihre Symbole (keine Kästchen);
  `jamplayer --skin-report M5.acs5` ohne Warnungen.
- [ ] **Messa und Deep Dark:** erster Start (Skin noch nie benutzt) kompakt – Messa etwa
  550×235, Deep Dark 700×190 mit der Knopfgruppe ⏪ ■ ▶ ❚❚ ⏩; ≡ klappt die Playlist nach unten
  auf, der Bibliotheksknopf die Bibliothek (Deep Dark: helle Spaltenköpfe auf dunklem Grund);
  nach einem Neustart derselbe Zustand.
- [ ] **Strg+C bzw. `kill` speichert:** im Terminal gestartet, Playlist ändern, Strg+C (bzw.
  `kill <pid>`) – beim nächsten Start ist die Änderung da; keine `jamplayer.db-wal`/`-journal`
  liegen geblieben.

### Prüfliste 0.10.0 (bisheriges)

Für den Projektinhaber vor der Freigabe. **Vorher sichern:** `~/.local/share/jamplayer` und
`~/.config/jamplayer` kopieren (0.10.0 lässt die alten Dateien zwar liegen, schreibt aber
neue daneben).

- [ ] **Start mit der echten Sammlung, Übernahme:** 0.10.0 zum ersten Mal starten (bisherige
  Daten aus 0.9.0 in `~/.local/share/jamplayer` bzw. `~/.config/jamplayer/session.json`). Das
  Fenster öffnet sofort; Playlists, aktueller Titel und Position, Lautstärke, Skin, Podcast-Abos
  und intelligente Playlists sind da. Einstellungen › Bibliothek zeigt kurz „Bibliothek wird
  übernommen …“, danach die gewohnte Zahl der Titel; Suche, Gruppierungen, Bewertungen und
  Wiedergabezähler der Musikbibliothek stimmen. Auf stderr stehen Meldungen zur Übernahme
  („Übernommen vom bisherigen Ort …“, „Bibliothek wird übernommen aus …“). Danach liegt `~/.config/jamplayer/jamplayer.db`, die alten Dateien sind
  unverändert. Zweiter Start: nichts wird erneut übernommen, Änderungen aus dem ersten Lauf
  sind da.
- [ ] **Skins in `~/.config/jamplayer/skins`:** einen Skin dorthin legen – er erscheint im Menü
  „Skins“ und mit `jamplayer --skin NAME`; ein gleichnamiger Skin im bisherigen Ordner
  `~/.local/share/jamplayer/skins` tritt dahinter zurück, die übrigen dort bleiben wählbar.
- [ ] **ACS4-Skins:** WMP11, WMP12BetaX und eigene ACS4-Skins starten (etwa 0,5 s), Knöpfe für
  eingebettete Fenster, Equalizer, Bibliothek und „Immer im Vordergrund“ wirken;
  `jamplayer --skin-report DATEI` ohne Warnungen.
- [ ] **`.aimppack` installieren:** Menü „Skins“ → „Skin installieren …“ bzw. Paket aufs Fenster
  ziehen; Rückfrage beim Ersetzen, danach „Anwenden“; landet in `~/.config/jamplayer/skins`.
- [ ] **`.aimppl4`/XSPF importieren:** Playlist aus AIMP (`.aimppl4`) bzw. XSPF mit
  AIMP-Erweiterungen importieren – Namen, Gruppen, Ausschnitte und deaktivierte Einträge
  stimmen; Export und erneuter Import ergeben dieselbe Playlist.
- [ ] **Deaktivierte Einträge:** Kontextmenü „Deaktivieren“ bzw. Strg+Leertaste – der Eintrag
  wird gedämpft gezeigt und beim Weiterschalten übersprungen; „Aktivieren“ hebt es auf; bleibt
  nach einem Neustart erhalten.
- [ ] **Rückgängig in der Playlist:** Hinzufügen, Entfernen, Verschieben, Sortieren,
  Umbenennen und Löschen einer Playlist mit Strg+Z zurücknehmen und mit Umschalt+Strg+Z
  wiederholen (auch Menü „Weiteres“); die Wiedergabe läuft dabei weiter.
- [ ] **Sicherung `jamplayer.db.bak`:** nach dem ersten Beenden liegt
  `~/.config/jamplayer/jamplayer.db.bak` daneben (höchstens einmal je 24 h neu). Probe der
  Wiederherstellung an einer **Kopie**: `~/.config/jamplayer` nach `/tmp/probe/jamplayer`
  kopieren, dort `jamplayer.db` mit Unsinn überschreiben (`echo x > jamplayer.db`), dann
  `XDG_CONFIG_HOME=/tmp/probe jamplayer`: Hinweis „Datenbank beschädigt“, die Datei liegt als
  `jamplayer.db.defekt-<Zeit>` daneben, Playlists und Bibliothek kommen aus der Sicherung.

### Checkliste 0.9.0 (bisheriges)

Bitte ausprobieren und Abweichungen melden (am besten mit Skin, Sitzung X11/Wayland, Datei
bzw. Format und Schritten). Testdateien lassen sich mit den üblichen Encodern aus einer
eigenen WAV erzeugen (`wavpack`, `ttaenc`, `mac`, `mpcenc`, `opusenc`; DSD, Module und MIDI aus
eigenen Quellen).

- [ ] **Je ein neues Format abspielen**, spulen und die Dateiinfo ansehen: WavPack (`.wv`), TTA
  (`.tta`), Monkey's Audio (`.ape`), Musepack SV8 (`.mpc`), AC-3/E-AC-3 (`.ac3`/`.eac3`), DTS
  (`.dts`), Opus (`.opus`), DSD (`.dsf`/`.dff`, Einstellungen „DSD → PCM“ und „DSD +6 dB“),
  Tracker-Modul (`.mod`/`.s3m`/`.xm`/`.it`), MIDI (`.mid`; SoundFont wählen oder
  `fluid-soundfont-gm` installieren – dann automatisch). Übergänge zwischen zwei Titeln eines
  verlustfreien Albums ohne Lücke.
- [ ] **Konverter eingebaut nach FLAC:** Titel markieren, „Umwandeln“, Format FLAC
  („eingebaut“, ohne installiertes `flac`), Ergebnis abspielen; Tags und Titelbild sind dabei.
- [ ] **Podcast suchen und abonnieren:** Podcasts-Fenster (Strg+Umschalt+P), Einfg bzw.
  „Abonnieren“, Suchwort eingeben, Enter – Treffer mit Bild, Titel, Autor, Genre; einen
  „Abonnieren“, „Podcast-Seite öffnen“ öffnet den Browser. Eine Feed-Adresse im Suchfeld
  abonniert direkt. **Braucht Internet.**
- [ ] **Playlist „Podcasts“:** erscheint nach dem Abonnieren mit den ungehörten Folgen – seit
  0.11.0 nach Datum (neueste zuerst) über alle Podcasts; mit der Reihenfolge „wie im Feed“
  (Einstellungen › Podcasts) je Podcast eine Gruppe; eine Folge abspielen, als gehört markieren – sie verschwindet nach dem
  Wechsel; „Aktualisieren“ fügt neue Folgen in ihre Gruppe ein. Die Playlist „Radio“ bleibt
  unverändert.
- [ ] **Kurzinfos:** Maus kurz über einem Knopf im Hauptfenster, in der Playlist und in der
  Bibliothek ruhen lassen – Text des Skins bzw. Name der Aktion; unter Einstellungen →
  Oberfläche abschaltbar.
- [ ] **Pandemic-Knöpfe:** Fußleiste der Playlist („−“ Entfernen, Blatt „Playlist verwalten“,
  Lupe „Erweiterte Suche“ – Escape schließt, Doppelpfeil Schnellsuche, drei Punkte Menü
  „Weiteres“ über dem Knopf); Titelleiste (Hauptmenü, Einstellungen, Werkzeuge, Minimieren,
  „Immer im Vordergrund“, Bibliothek).
- [ ] **Musikbibliothek:** Fenster in der Größe ändern, Buchstabenindex (ohne Gruppierung
  Interpreten), Gruppierungsauswahl öffnet ihre Liste, Bildlauf der Titelliste senkrecht und
  waagerecht; die Visualisierung ruckelt bei offener Bibliothek nicht.
- [ ] **Kopieren zwischen Playlists:** Titel markieren, Strg+C bzw. Strg+X, andere Playlist,
  Strg+V (fügt nach dem fokussierten Titel ein); Ziehen auf eine Registerkarte verschiebt, mit
  Strg kopiert.
- [ ] **Bisheriges (0.8.0, Skin-Editor):** Skin öffnen und Element wählen
  (`jam-skin-editor skin.acs5` bzw. `JamSkinEditor-0.14.0-x86_64.AppImage skin.acs5`), Wert
  ändern mit Strg+Z/Strg+Y und speichern (im Player prüfen), Bild importieren und zuweisen,
  Textur-Ränder, Skript-Fehler und -Korrektur (Strg+G), neuer Skin aus Vorlage (Strg+N),
  Kopieren zwischen Skins. Vorher eine Kopie des Skins anlegen – gespeichert wird als ACS5.
- [ ] **Bisheriges (0.7.0):** Adresse öffnen (Strg+U), Radio mit ICY-Titel (Hauptfenster,
  Playlist, Infobereich, MPRIS), HLS-Sender, Aufnahme mit Aufteilen (Strg+R), Radio-Browser
  (Strg+Umschalt+R, Favoriten, Senderlogo), Scrobbling mit ListenBrainz-Token, Podcast
  abonnieren, streamen und fortsetzen. **Die Netzfunktionen brauchen Internet**; die
  automatischen Tests laufen ohne (nur gegen eigene Server auf 127.0.0.1).
- [ ] **Bisheriges (0.6.0 und älter):** Playlists verwalten (neu, umbenennen, löschen,
  umsortieren), Export und Import (M3U8, M3U, XSPF, PLS, `.aimppl4`), nicht verfügbare
  Einträge, Schlaftimer und Wecker, Konverter, synchroner Liedtext, Musikbibliothek mit Inhalt
  („(alle anzeigen)“, Musikordner, Anfangsbuchstaben), eigenes Meldungsfenster; Musikordner
  einlesen und überwachen, Bewertungen, Cover, intelligente Playlists, Drag & Drop aus dem
  Dateimanager; Infobereich, globale Kürzel (Seite „Tastenkürzel“ jetzt mit Bildlauf),
  Dateiinfo, Infobox/Schnellinfo/Tray-Steuerung, Schnellsuche, Visualisierung, Einstellungen
  und Sprache, Wayland-Menüs; MPRIS/Medientasten, Equalizer-Fenster,
  Fenstergröße/Ablösen/Einrasten (X11); Skins Fantasy und Pandemic ohne `Skriptfehler:` auf
  stderr.

### Installation

Player und Skin-Editor sind getrennte Pakete (seit F1); jedes läuft ohne das andere.

- **.deb** (Debian 12, Ubuntu 22.04 und neuer):
  `sudo apt install ./jamplayer_0.14.0-1_amd64.deb` (Player). Das Paket zieht die Schriften
  (`fonts-liberation`, `fonts-wine`, `fonts-dejavu-core`), die X11-Bibliotheken und ALSA nach;
  empfohlen sind u. a. `ca-certificates` (HTTPS-Sender und -Dienste) und die Encoder für den
  Konverter, vorgeschlagen `fluid-soundfont-gm` (SoundFont für MIDI). Der Skin-Editor:
  `sudo apt install ./jamplayer-skin-editor_0.14.0-1_amd64.deb`
  (Menüeintrag „JAM|Player Skin-Editor“; empfohlen `wl-clipboard`, `xclip` oder `xsel` für die
  Zwischenablage). Beide lassen sich zusammen installieren.
- **AppImage** (x86_64, glibc ≥ 2.35): `chmod +x JamPlayer-0.14.0-x86_64.AppImage`, dann
  direkt starten; der Skin-Editor ist `JamSkinEditor-0.14.0-x86_64.AppImage`. Die Schriften
  sind jeweils enthalten.
- Die vier Pakete der Testversion 0.14.0 (dazu `JAMDark-0.14.0.jamps`): `jamplayer_0.14.0-1_amd64.deb`,
  `jamplayer-skin-editor_0.14.0-1_amd64.deb`, `JamPlayer-0.14.0-x86_64.AppImage`,
  `JamSkinEditor-0.14.0-x86_64.AppImage` (Prüfsummen in `SHA256SUMS`). Lizenzhinweise der
  eingebundenen Bibliotheken: `/usr/share/doc/<paket>/THIRD-PARTY` bzw. im AppImage unter
  `usr/share/doc/`.
- Selbst bauen: `make dist` (Pakete unter `dist/`; Rust ab 1.95), siehe [BUILD.md](BUILD.md).

### Start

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
  aneinander und am Bildschirmrand ein; das Hauptfenster nimmt eingerastete Fenster mit. Unter
  Wayland nur Größe ändern und Ablösen über das Menü. Lagen, Größen und der Andockzustand
  bleiben in der Sitzung.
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

### Skin-Editor

Start: `jam-skin-editor [DATEI]` (Paket `jamplayer-skin-editor` mit Menüeintrag „JAM|Player
Skin-Editor“) bzw. `JamSkinEditor-0.14.0-x86_64.AppImage [DATEI]`; `--help`, `--version`.
Öffnet ACS5, ACS4 und ACS3 Variante B (ältere Formate werden als neue `.acs5` gespeichert),
auch per Strg+O oder Ablegen. Fenster: links Struktur bzw. Ressourcen (F4 wechselt), Mitte die
Vorschau mit der Engine, rechts der Inspektor. Deutsch/Englisch nach `LANG`.

| Bereich | Tasten |
|---|---|
| Datei | Strg+N neuer Skin, Strg+O öffnen, Strg+S speichern (ACS5), Strg+Umschalt+S speichern unter, Strg+Q beenden |
| Rückgängig | Strg+Z, Strg+Y bzw. Strg+Umschalt+Z (unbegrenzt; Menü zeigt den Schritt) |
| Liste | Tippen filtert, ↑/↓, Bild ↑/↓, Pos1/Ende wählen, ←/→ klappen, Tab zum Inspektor |
| Elemente | Einfg anlegen, Entf löschen, F2 umbenennen, Strg+D duplizieren, Alt+Pfeile verschieben, Strg+C/X/V kopieren/ausschneiden/einfügen (auch zwischen Fenstern und Skins), Strg+Umschalt+N neues Formular, Menü „Bearbeiten › Formular klonen …“ |
| Inspektor | Eingabe/F2 öffnet den Editor des Werts, Entf setzt auf die Vorgabe zurück |
| Vorschau | Klick wählt, Ziehen verschiebt, Griffe ändern die Größe, Pfeile 1 px (Umschalt 10 px), Strg+Klick oder Rahmen wählt mehrere, Strg+G Raster, Menü „Anordnen“ (ausrichten, verteilen), Escape bricht ab |
| Ressourcen | Strg+I importieren, Strg+E exportieren (Strg+Umschalt+E alle), Menü „Ressourcen“ (ersetzen, umbenennen, löschen, ungenutzte finden) |
| Textur | Enter/Strg+T öffnet, Strg+Plus/Minus bzw. Strg+Rad zoomt, Strg+P spielt Einzelbilder ab, Escape schließt |
| Skript | Enter/Strg+T öffnet, Strg+F suchen, Strg+G zum Fehler, Tab/Umschalt+Tab einrücken, Strg+H Handler anlegen, Escape schließt |

### Bekannte Einschränkungen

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
- Die Bibliothek ist leer.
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

### Geprüfte Skins

Prüfliste des Spec-Teams (Bildvergleich mit dem Original in der Referenzumgebung; Anteil
abweichender Pixel). Die Skins gehören ihren Autoren und liegen nicht bei.

| Zustand | Skin | Abweichung |
|---|---|---|
| gestoppt mit Playlist | Pandemic | 0,17 % |
| | Bliss 4K | 1,6 % |
| | Fantasy | 1,2 % |
| | WMP8 | 4,4 % |
| Ruhebild | Obsidian AIO, EuphoriaLux, WMP8, WMP12BetaX | 0 % |
| | GPM, WMP11, Pandemic | < 0,01 % |
| | Fantasy, WMP11Beta | < 0,04 % |
| | WMP9 | 0,12 % |
| | Bliss | 0,25 % |
| | M5 | 0,55 % |
