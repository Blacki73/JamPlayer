# Prüflisten der Testversionen

Prüflisten für den Projektinhaber vor jeder Freigabe, neueste zuerst. Sie standen bis 0.14.0
im README. Installation und Bedienung: [README.de.md](README.de.md) (Deutsch) bzw.
[README.md](README.md) (English).

> **Hinweis:** JAM|Player ist eine frühe Alpha-Version. Bitte nur mit einer **Kopie** der
> Musiksammlung testen, nicht mit den Originaldateien (siehe README).

## Prüfliste 0.14.3 (siebte Runde, kurz)

Pakete in `dist/` mit 0.14.3 im Namen (neu gebaut).

- [ ] **Bibliotheksfenster in Classic (BUG-146), M5 und Charm:** Titelleiste ziehen verschiebt das Fenster; am Rand vergrößern; Maximieren; Schließen blendet aus (über das Hauptmenü wieder öffnen); Schnellsuche in der Fußzeile filtert; Menüknöpfe öffnen ihr Menü.

## Prüfliste 0.14.3 (sechste Runde: Layout-Wahl)

Pakete in `dist/` mit 0.14.3 im Namen (neu gebaut). Bitte mit deiner üblichen Skalierung (130 %) unter Wayland.

- [ ] **M5 „Skin Settings“ bei 130 % (BUG-141):** Unter „Layout“, „Theme“, „Playback buttons“ … stehen die Optionen mit Schaltern (keine leeren grauen Flächen).
- [ ] **M5 Layout-Wahl (BUG-137/142):** In „Skin Settings“ Modern wählen → Hauptfenster wird größer (linke Leiste mit großem Cover, unten orange Leiste mit Transport/Lautstärke). Classic → kompaktes Hauptfenster mit Playlist, Bibliothek als eigenes Fenster mit Titeln. Standard → wieder wie beim Start. Nach Neustart bleibt das gewählte Layout.
- [ ] **Charm (falls installiert):** dieselbe Probe; Modern 1018×626, Classic mit eigenem Bibliotheksfenster.
- [ ] **Bibliotheksfenster in Classic:** schließen über ✕ und über das Hauptmenü wieder öffnen.
- [ ] **M5 Optionsknöpfe (BUG-144):** „Playlist tabs“, „Cover art“ usw. zeigen die gewählte Option orange markiert (die andere leer); Klick auf den Kreis wechselt.
- [ ] **ACS3-Skins mit Equalizer-Fenster (BUG-143):** beim ersten Start offen, rechts neben dem Hauptfenster (nur ohne gespeicherten Zustand).
- [ ] **Fenstergrößen beim Start (BUG-145):** eigene ältere Skins mit angedockter Playlist – Höhe wie in AIMP.

## Prüfliste 0.14.3 (fünfte Runde)

Pakete in `dist/` mit 0.14.3 im Namen (neu gebaut).

- [ ] **M5 Rechtsklick aufs Cover bei Radio/Podcast (BUG-134):** öffnet/schließt die Visualisierung auch ohne Cover.
- [ ] **Link „old skin“ in Charm (BUG-135):** wechselt zu „Bliss 4K“, wenn installiert; sonst Hinweis „Skin nicht installiert“.
- [ ] **Bildlaufleisten (BUG-136):** Podcast-Fenster (Abos, Folgen), „Podcast suchen und abonnieren“, Radio-Browser, Filterliste der Bibliothek, Aufklapplisten der Einstellungen – Mausrad, Schieber ziehen, Klick in die Bahn.
- [ ] **JAM Dark „recording“ (W-8):** Radio-Aufnahme starten: rotes „recording“ unter der Zeitanzeige blinkt langsam; verschwindet beim Stoppen.
- [ ] **Schrift (BUG-120):** noch offen aus Runde 4.

## Prüfliste 0.14.3 (vierte Runde)

Pakete in `dist/` mit 0.14.3 im Namen (neu gebaut). Seit der dritten Runde: getrennte Suchfelder, Selawik, Skin-Fenster, Kompatibilität.

- [ ] **Suchfelder (BUG-119):** Suche unter Baum, Tabelle und Playlist filtert nur die jeweilige Liste; ✕/Esc leert nur das eigene Feld; ↑/↓ im Baum-Suchfeld bewegt die Baumauswahl; Playlist ohne Treffer zeigt einen Hinweis.
- [ ] **Schrift (BUG-120):** Skins mit Segoe UI (M5, Charm) – Beschriftungen nicht mehr abgeschnitten (Ersatz Selawik).
- [ ] **M5 Hauptmenü (BUG-121):** „Equalizer“ nur einmal, öffnet den Equalizer von M5.
- [ ] **M5 Visualisierung (BUG-122):** beim Start zu; Rechtsklick auf das Cover öffnet/schließt das Visualisierungsfenster.
- [ ] **M5 beim Abspielen (BUG-123/131):** Cover, Titel, „Interpret - Album“, Technikzeile und Fortschrittsleiste mit Zeiten sichtbar; Symbole in Skin Settings nur ganz schwach.
- [ ] **M5 Hauptfenster (BUG-124):** Aufteilung/Visualisierung nicht mehr verschoben.
- [ ] **Bliss 4K / Messa (BUG-125):** Bliss 4K startet groß mit Bibliothek und Playlist, Messa kompakt (wie AIMP). Bei schon benutztem Skin gilt der gespeicherte Zustand.
- [ ] **Skins mit Link-Text (BUG-127):** z. B. Charm „Skin Settings“ – „old skin“ als Link, Klick wechselt zu Bliss 4K (falls installiert).
- [ ] **Optional, eigene Skins:** auffällige Unterschiede zum Original notieren (Fenstergröße beim ersten Start, fehlende Texte/Symbole).
- [ ] **Bekannt offen:** M5 Layout-Wahl Modern/Classic wirkt noch nicht aufs Hauptfenster.

## Prüfliste 0.14.3 (dritte Runde)

Rückmeldungen zur zweiten Runde und neue Skin-Fenster. Pakete in `dist/` mit 0.14.3 im Namen (neu gebaut).

- [ ] **Spaltenfilter als Aufklappfeld** (BUG-113): Filterknopf am Spaltenkopf öffnet das Feld direkt darunter; schließt bei erneutem Klick auf den Knopf, Klick woanders (auch anderes Fenster) und Esc. Text- (Titel/Album/Interpret), Bereichs- (Jahr, Zuletzt gespielt mit Kalender) und Auswahlfilter (Genre usw.).
- [ ] **Farbschema-Menü M5** (BUG-114): Rechtsklick auf die Palette: lesbar, 5 Einträge mit Trennlinie, „Show more button“ mit Häkchen; Hell/Dunkel wechselt alle Fenster.
- [ ] **M5 „Skin Settings“** (BUG-115–118): Linksklick auf die Palette öffnet/schließt das Fenster, 314×526 mittig über dem Hauptfenster, keine schwarzen Symbole; Knöpfe Theme und Playback buttons wirken, Rollen im Fenster.
- [ ] **Auto-Farbschema:** Desktop hell/dunkel umstellen, M5 („Use app settings“) und Messa folgen.
- [ ] **Bekannt offen:** „Layout“ (Modern/Classic) in Skin Settings stellt nur den Knopf um, das Hauptfenster wechselt noch nicht (Skript mit Docking). Überschriften teils abgeschnitten (fehlende Schrift Segoe UI). Andere eigene M5-Fenster (Equalizer, Lyrics, Info) bitte nur kurz ansehen und Auffälliges notieren.

## Prüfliste 0.14.3 (zweite Runde)

Rückmeldungen zur ersten Prüfliste 0.14.3. Pakete in `dist/` mit 0.14.3 im Namen (neu gebaut).

- [ ] **M5 Farbschema:** Rechtsklick auf den Farbschema-Knopf im Hauptfenster bzw. in der Playlist: Menü „(Auto)“ / „Light“ / „Dark“; Wahl wechselt die Farben in allen Fenstern und bleibt nach Neustart erhalten (BUG-112). Linksklick öffnet weiter das Einstellungsfeld.
- [ ] **Auto:** Desktop auf hell/dunkel umstellen: Messa und M5 („Auto“) folgen, auch während JamPlayer läuft.
- [ ] **Filterdialog in M5/Messa:** Liste im Spaltenfilter zeigt die Skin-Farben, Zeile unter der Maus orange hervorgehoben. Tabelle und Baum ohne Hervorhebung (wie im Original).
- [ ] **Textfilter** (Titel, Album, Interpret): Tippen zeigt Vorschläge; Übernehmen, ✕ entfernen, „(leer)“, „alle“.
- [ ] **Bereichsfilter** Jahr (Zahlen, ↑/↓, Mausrad) und Zuletzt gespielt (Kalender, Ortszeit). Genre/Bewertung/Labels weiter mit Liste; #, Dateiname, Dauer ohne Filterknopf.
- [ ] **Sortieren nach Album:** „Interpret – Album“; ohne Album „Interpret – (Ordner)“.

## Prüfliste 0.14.3

Rückmeldungen nach 0.14.2. Pakete in `dist/` mit 0.14.3 im Namen.

- [ ] **Dateidialog aus Eingabefeld:** Einstellungen › Zielordner für Radioaufnahmen anklicken: Fenster behält seine Größe, Schließen-Knopf wirkt danach (BUG-109). Falls nicht: welches Fenster, größer/kleiner, öffnet sich ein Ordnerdialog des Desktops oder eine Meldung?
- [ ] **Skin-Editor Zoom:** Vorschau bei allen Zoomstufen inkl. 130 %: Rahmen passen, Elemente lassen sich anklicken, ziehen und in der Größe ändern (BUG-110).
- [ ] **Skin-Editor verwendete Ressourcen:** Messa öffnen, `mwbMenu` wählen: Kette `Skin.TextureEx.Button.Menu` → `…MenuResource` → Bildsatz → Varianten -120/-144/-192 sichtbar und anklickbar (BUG-111).
- [ ] **Bibliothek M5/Messa:** Zeile beim Überfahren lesbar (keine Hervorhebung, wie im Skin vorgesehen) (BUG-107/108).
- [ ] **Sortieren nach Album:** Gruppenüberschriften zeigen den Albumnamen (BUG-106).
- [ ] **Playlist-Kontextmenü:** „Alle Gruppen einklappen“ / „Alle Gruppen ausklappen“ (W-6).

## Prüfliste 0.14.2

Korrekturen und Wünsche aus der Prüfliste 0.14.1. Pakete in `dist/` mit 0.14.2 im Namen.

- [ ] **JAM Dark abdocken (Wayland, 130 %):** Playlist einblenden, über das Menü abdocken: das Hauptfenster hat wieder die reine Player-Größe; auch nach einem Neustart mit abgedockter Playlist (BUG-099). Bitte notieren: Skalierung in den Einstellungen „Automatisch“ oder fest 130 %?
- [ ] **Lesezeichen entfernen:** Hauptmenü › „Lesezeichen entfernen“ bzw. in der Bibliothek Reiter „Lesezeichen“ › Entf (mit Rückfrage) (BUG-102).
- [ ] **Radio-Lesezeichen:** heißen wie der Sender, erscheinen in der Bibliothek; alte Lesezeichen mit kryptischem Namen sind umbenannt (BUG-100).
- [ ] **Podcast-Lesezeichen:** „Folgentitel – Podcast“, erscheinen in der Bibliothek (BUG-101).
- [ ] **Typ der Lesezeichen:** Datei/Podcast/Radio rechts im Menü und in der Spalte „Labels“ der Bibliothek.
- [ ] **Podcast-Wiedergabe:** der Player zeigt den Titel der laufenden Folge (BUG-103).
- [ ] **Podcast-Playlist:** nach Erscheinungsdatum sortiert; zweite Zeile zeigt Datum (TT.MM.JJJJ) und Dauer (BUG-104).
- [ ] **Skin-Editor:** „Öffnen“ zeigt `.jamps`; `JAMDark-0.14.2.jamps` lässt sich öffnen, auch per Ziehen (BUG-105).
- [ ] **Lautstärkeregler:** Einstellungen › Wiedergabe › „Lautstärkeregler“: logarithmisch / linear / gehörrichtig, wirkt sofort.
- [ ] **JAM Dark:** Spaltenköpfe der Bibliothek höher.

## Prüfliste 0.14.1

Korrekturen aus den Nachträgen zu 0.14.0. Pakete in `dist/` mit 0.14.1 im Namen.

- [ ] **M5 abdocken:** Hauptmenü › „Playlist abdocken“: die Bibliothek nimmt die ganze Breite ein, das Playlist-Fenster öffnet neben dem Hauptfenster; „Playlist andocken“ stellt die alte Aufteilung wieder her (BUG-095).
- [ ] **Wiederandocken durch Ziehen (Wayland und X11):** abgelöste Playlist mit gedrückter **Strg** an der Titelzeile ziehen und über dem Hauptfenster loslassen → dockt an. Ohne Strg verschiebt Ziehen das Fenster wie bisher (BUG-096).
- [ ] **JAM Dark:** Bibliothek mit dunklen senkrechten Bildlaufleisten in Tabelle und Baum (BUG-097).
- [ ] **Messa:** Bewertung der Titel zeigt Sterne statt Kästchen (BUG-098).
- [ ] **Andere Skins:** Symbole (z. B. in M5) sehen aus wie vorher (Ersatzschrift gilt nur für fehlende Zeichen in Textschriften).

## Prüfliste 0.14.0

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

### Nachträge 0.14.0 (nach den Rückmeldungen, N9)

- [ ] **M5 abdocken:** „Playlist abdocken“ löst die Playlist, nicht die Bibliothek; „andocken“ holt sie zurück (BUG-086).
- [ ] **Wiederandocken durch Ziehen:** abgedocktes Fenster an seine Stelle ziehen, auch nach einem Neustart (BUG-089).
- [ ] **Wiederholen/Zufall:** wirken sofort, auch für den nächsten Titel beim laufenden (BUG-092).
- [ ] **Equalizer:** die Auswahl zeigt den Namen der Voreinstellung, erst nach Verstellen „User defined preset“ (BUG-093).
- [ ] **Bibliothek:** senkrechte Bildlaufleiste am Gruppierungsbaum (BUG-087); Spaltenbreiten durch Ziehen an der Kopftrennlinie, bleiben nach Neustart (BUG-090).
- [ ] **Skin-Editor:** Schrift geglättet und in der Größe deiner Skalierung (130 %), ggf. `jam-skin-editor --scale 130` (BUG-088).
- [ ] **JAM Dark:** Spektrumanzeige links neben der Pegelanzeige (BUG-094).
- [ ] **„Über“-Dialog:** über Hauptmenü öffnen und offen lassen; Player bleibt flüssig, CPU-Last des Prozesses steigt nicht spürbar (vorher 8–9 %) (BUG-091).

## Prüfliste 0.13.0 (bisheriges)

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

## Prüfliste 0.12.0 (bisheriges)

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

## Prüfliste 0.11.0 (bisheriges)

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

## Prüfliste 0.10.0 (bisheriges)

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

## Checkliste 0.9.0 (bisheriges)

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
