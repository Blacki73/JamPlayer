# Änderungen

## 0.14.3 – Testversion (2026-12-25)

**Hinweis zum Update:** Playlists speichern „Gruppen nach Album“ (`group_by_album`), der
Fensterzustand die Zähler je Skin (`skin_counters`), die eigenen Fenster der Skins je Skin
(`skin_windows`) und die Text- und Bereichsfilter der Bibliothek (`text`, `ranges`); ältere
Versionen übergehen die Felder.

### Behoben

- **Bibliotheksfenster in Classic (BUG-146):** Das in M5 und Charm per Layout „Classic“
  abgedockte Bibliotheksfenster lässt sich ganz bedienen: Titelleiste (Verschieben, Maximieren,
  Schließen), Größe am Rand, Schnellsuche und Menüknöpfe in der Fußzeile.
- **Startgröße mit eingebetteter Playlist (BUG-145):** Skins wie der Editor-V3-Standardskin
  starten wieder in ihrer richtigen Größe (353×475 statt 353×501); die Vorgabegröße des
  Dock-Bereichs zählt nicht, nur die Mindestgröße der eingebetteten Playlist.
- **Optionsknöpfe in M5 „Skin Settings“ (BUG-144):** Playlist tabs, Cover art und die übrigen
  Optionen zeigen den richtigen Zustand (gewählte Option als oranger Kreis).
- **Equalizer-Fenster beim ersten Start (BUG-143):** Skins, deren Equalizer-Fenster beim Start
  sichtbar sein soll (kein `InitialVisible` = False), zeigen es beim ersten Start; mit
  `Placement` rechts neben dem Hauptfenster (Editor-V3-Standardskin), Schatten überlappend.
- **Fenstergröße nach der Layout-Wahl (BUG-142):** Nach dem Wechsel auf ein Layout mit
  größerer Mindestgröße (M5 Modern) wird das Hauptfenster immer mindestens so groß, auch wenn
  die Layout-Wahl der erste Klick nach dem Start ist; der Inhalt wird nicht mehr abgeschnitten.
  Die neue Größe wird beim Fenstersystem angefordert, bis es sie bestätigt.
- **Skalierung mit eingefärbten Bildern (BUG-141):** Bei 110 %, 125 %, 130 % usw. bleiben in
  M5 „Skin Settings“ die Schalter unter „Layout“, „Theme“ und „Playback buttons“ sichtbar;
  gleich große, verschieden eingefärbte Bilder vertauschen nicht mehr ihren Inhalt.
  Eingefärbte Bilder nutzen bei Skalierung die passende hochauflösende Variante.
- **Skriptmeldungen (BUG-139):** Skins, die Elemente ansprechen, die es nicht gibt (Charm,
  M5), erzeugen keine Fehlermeldung mehr; das Skript läuft weiter wie im Original.

- **Layout-Wahl in Charm und M5 (BUG-137):** Standard, Modern und Classic in „Skin Settings“
  wechseln die sichtbaren Teile des Hauptfensters, docken die Bibliothek an bzw. ab und
  verkleinern das Fenster auf die Mindestgröße des neuen Layouts. In Classic erscheint die
  Bibliothek als eigenes Fenster mittig über dem Hauptfenster, mit allen Titeln und bedienbar;
  Schließen blendet es aus (wieder über das Hauptmenü). Das Hauptfenster bekommt in Classic die
  volle Mindesthöhe. Layout, Lage und Größe bleiben nach einem Neustart erhalten.
- **M5-Visualisierung bei Radio und Podcasts (BUG-134):** Rechtsklick auf das runde bzw. eckige
  Cover-Feld schaltet die Visualisierung auch ohne Cover um.
- **Verweis „old skin“ in Charm (BUG-135):** Skins können per Skript auf einen anderen
  installierten Skin wechseln (Suche über den Namen in allen Skin-Ordnern); fehlt er, erscheint
  ein Hinweis.
- **Bildlaufleisten (BUG-136):** Die Listen im Podcast-Fenster, in „Podcast suchen und
  abonnieren“, im Radio-Browser, in der Filterliste der Bibliothek und in den Aufklapplisten der
  Einstellungen haben eine Bildlaufleiste (Mausrad, Ziehen, Klick in die Bahn).
- **Charm-Navigationsknöpfe (BUG-126):** Wiedergabe, Stopp, Vor und Zurück liegen mittig in
  der Kopfzeile des Hauptfensters statt oberhalb des Fensters.
- **Charm-Symbole (BUG-130):** Die Symbole der unteren Leiste erscheinen als kleine Zeichen
  statt als weiße Balken, auch der Knopf „Entfernen“.
- **Charm-Titelzeilen (BUG-132):** Titel, Interpret und Album erscheinen im Kopf des
  Hauptfensters.
- **Charm-Fortschrittsleiste (BUG-133):** Beim Abspielen erscheint die breite Leiste mit
  Fortschritt statt einer dünnen Linie (vorläufig ohne Wellenform).
- **Charm-Farben (BUG-129):** Skripte färben auch Werkzeugleisten anderer Fenster um, ohne
  Skriptfehler – auch beim Start und in eingebetteten Fenstern.
- **Umgewandelte ACS3/ACS4-Skins:** einfarbige Flächen bleiben nach dem Speichern als ACS5 im
  Skin-Editor erhalten (die Umwandlung schreibt die Farbangaben wie das Original).
- **Verweise und Schnellsuche (Nachträge BUG-119/127):** Pfeiltasten im Suchfeld des Baums
  bewegen die Auswahl im Baum; Verweise in Skins öffnen keine Adresse, wenn der Skin das
  abfängt; Hintergrundfarben in formatiertem Text werden gezeichnet.

- **Bliss-Skins und Startzustand (BUG-125):** Ob eine eingebettete Playlist bzw. Bibliothek
  beim ersten Start sichtbar ist, richtet sich nach dem Skin (`InitialVisible`), nicht mehr nach
  dem Dateiformat; Bliss startet mit Playlist in der vorgesehenen Größe, die Bibliothek als
  eigenes Fenster. JAM Dark startet wie bisher kompakt.
- **Charm-Skripte (BUG-129):** Skripte finden Elemente in allen Fenstern des Skins.
- **M5-Titelzeilen (BUG-131):** Titel, Interpret/Album und Technikzeile erscheinen im
  Infobereich; zu lange Zeilen laufen durch.

- **M5: Fortschrittsleiste und Symbole (BUG-123):** Die Fortschrittsleiste im Hauptfenster
  erscheint beim Abspielen; die Deckkraft von Elementen gilt wieder immer (die Symbole in
  „Skin Settings“ bleiben fast unsichtbar).
- **Formatierter Text in Skins (BUG-127):** Fett, kursiv, Farben und Verweise (BB-Codes) in
  Textanzeigen werden dargestellt, mehrzeilig umbrochen; ein Klick auf einen Verweis löst die
  Aktion des Skins aus.
- **Skript-Fehler „Zugriff auf nil“ in Charm (BUG-128):** Skripte können den Menüstil über
  `Theme:ContextMenu` ändern.

- **Getrennte Schnellsuchen (BUG-119):** Die Suchfelder unter Baum, Tabelle und Playlist
  filtern nur ihre eigene Liste; ✕ und Esc leeren nur das eigene Feld. Findet die Suche in
  der Playlist nichts, steht dort „Keine Treffer für die Suche“.
- **Segoe UI (BUG-120):** Skins mit Segoe UI (M5) werden mit der mitgelieferten Schrift
  Selawik dargestellt statt mit Liberation Sans; Beschriftungen wie „SKIN SETTINGS“ passen
  wieder.
- **Menü und Fenster von M5 (BUG-121, BUG-122):** „Equalizer“ steht nur noch einmal im
  Hauptmenü und öffnet den Equalizer des Skins. Beim Start öffnen keine fremden Fenster mehr
  (`DropWheel` und Formulare ohne Hauptfenster nie, „Visualisierung“ erst nach Rechtsklick auf
  das Cover).
- **M5-Hauptfenster (BUG-123, BUG-124):** Die Fortschrittsleiste ist wieder sichtbar; die
  Anordnung des Hauptfensters ist wieder wie vor der Änderung für „Skin Settings“.

- **Gruppen nach Album (BUG-106):** Nach „Sortieren nach Album“ heißen die Gruppenköpfe der
  Playlist „Interpret – Album“ (aus den Tags) statt des Ordners; ohne Album „Interpret –
  (Ordner)“, ohne Interpret „(Ordner)“. Eine andere Sortierung kehrt zu den Ordnern zurück.
- **Farbschemata der Skins (BUG-112):** Hell/Dunkel/Auto von Skins wie M5 und Messa wirken in
  allen Fenstern des Skins (Hauptfenster, eingebettete Formulare, Bibliothek …), die Wahl wird
  je Skin gespeichert. „Auto“ folgt dem Desktop: Bevorzugt er dunkles Aussehen (XDG-Portal
  `color-scheme`), gilt `NightMode` = 1; Wechsel werden zur Laufzeit übernommen. Der
  Farbschema-Knopf des Skins (M5) öffnet per Rechtsklick das Menü des Skins mit „(Auto)“,
  „Light“, „Dark“ (gewählter Eintrag mit Punkt); der Linksklick behält seine eigene Aktion.
- **Hervorhebung in der Bibliothek (BUG-107, BUG-108):** Die Zeile unter der Maus war in M5
  weiß auf weiß, in Messa dunkelgrau auf dunkelgrau. Sie folgt jetzt den Farben des Skins für
  Hintergrund und Text unter der Maus; durchsichtige Farben gelten als nicht gesetzt (in M5 und
  Messa also keine Hervorhebung).
- **Dialoge fester Größe (BUG-109):** behalten ihre Größe, wenn der Compositor sie verändert
  (etwa beim Öffnen einer Ordnerauswahl); Knöpfe und Klickflächen passen dann zusammen. Unter
  weston nicht nachgestellt, Bestätigung am echten System offen.
- **Skin-Editor, Zoom der Vorschau (BUG-110):** Die Startstufe (z. B. 130 %) ist wieder
  wählbar; bei jeder Stufe treffen Klicks, Rahmen und Ziehen die Elemente.
- **Skin-Editor, verwendete Ressourcen (BUG-111):** folgen Verweisen über das
  Ressourcenverzeichnis: Verzeichniseintrag, Bild, Bildsatz und DPI-Varianten, jeweils
  anklickbar.
- **Bibliotheksfilter als Aufklappfeld (BUG-113):** Text-, Jahres- und Datumsfilter öffnen
  direkt unter dem Spaltenkopf ohne Rahmen und Titel und schließen wie ein Menü: erneuter Klick
  auf den Filterknopf, Klick woanders (auch in ein anderes Fenster), Esc, Verschieben oder
  Größenänderung des Fensters. Ohne OK bleibt der Filter unverändert.
- **Farbschema-Menü lesbar (BUG-114):** Menüs folgen dem Menüstil des Skins vollständig, auch
  der Grundfarbe der Einträge (`ColorItem`) und runden Ecken; im M5-Menü also dunkle Schrift
  auf hellem Grund bzw. umgekehrt. Trennlinien („-“) und Häkchen-Einträge („Show more button“)
  erscheinen wie vorgesehen.
- **Knöpfe in Skin-Fenstern (BUG-118):** Die Radioknöpfe in M5 „Skin Settings“ (Layout,
  Farbschema, Wiedergabe) wirken: Elemente, deren Bild nur an deckenden Stellen auf die Maus
  reagieren soll (`HitTestMode`), lassen Klicks, Mausrad und Hover an durchsichtigen Stellen
  an das Element darunter durch. Außerdem nehmen an eine Quelle gebundene Zähler des Skins
  geschriebene Werte an.
- **Größe und Lage der Skin-Fenster (BUG-116):** „Skin Settings“ in M5 öffnet in seiner
  vorgesehenen Größe (der rollbare Inhalt zählt nicht mit), mittig über dem Hauptfenster und
  ganz im Bildschirm, beim ersten Start sichtbar, sofern der Skin es nicht anders festlegt;
  unter Wayland bleibt es über dem Hauptfenster.
- **Keine schwarzen Symbole mehr (BUG-117):** Symbolzeichen aus Schriften, die nicht
  installiert sind, werden nicht mehr durch andere Schriften ersetzt; die Deckkraft von
  Elementen (`BlendingModeOpacity`) wirkt. Menüs zeichnen die Grundfarbe der Einträge über der
  Textur und glätten die runden Ecken.
- **Eigene Fenster der Skins (BUG-115):** Formulare wie „Skin Settings“ in M5 öffnen über ihren
  Knopf als eigenes Fenster (mittig über dem Hauptfenster), schließen über ihren eigenen Knopf
  und stehen, wenn der Skin es vorsieht, im Hauptmenü. Lage und Sichtbarkeit merkt sich
  JamPlayer je Skin.

### Neu

- **JAM Dark: Aufnahmeanzeige (W-8):** Während einer Aufnahme blinkt unter der Zeitanzeige ein
  rotes „recording“ – auch im ACS5-Export.
- **Skin-Diagnose (`jam-theme layout`, `jam-theme res`):** Das Skin-Werkzeug listet die
  Anordnung eines Formulars (Rechtecke, Sichtbarkeit mit Grund, Mindestgrößen) und den Weg
  einer Verzeichnis-ID bis zum Bild samt Zeichenregel; für Fehlerberichte zu fremden Skins.
  `--playing` zeigt den Zustand mit einem spielenden Testtitel, dazu Bindungen und Provider
  mit ihren Werten.
- **Playlist:** Kontextmenü „Alle Gruppen einklappen“ / „Alle Gruppen ausklappen“ (W-6).
- **Bibliothek, Filter je Spaltenart (W-7):** Titel, Album und Interpret filtern über eine
  Eingabezeile mit bis zu zehn Vorschlägen (Einträge mit ✕, „(leer)“, „alle“; getippter Text
  gilt als „enthält“); Jahr und Zuletzt gespielt über einen Bereich von – bis (Jahr mit ↑/↓ und
  Mausrad, Datum mit kleinem Kalender). Die Auswahlliste bleibt für Genre, Labels und
  Bewertungen; „#“, Dateiname und Dauer haben keinen Filterknopf mehr. Der Zustand gilt je
  Ansicht und wird gespeichert. „Zuletzt gespielt“ zeigt und filtert in Ortszeit. Die Listen
  und Felder des Filterdialogs übernehmen die Farben der Filterliste des Skins (Hintergrund,
  Zeilen, Hervorhebung beim Überfahren, Auswahl, Schrift), sonst die bisherigen.

## 0.14.2 – Testversion (2026-12-25)

**Hinweis zum Update:** Lesezeichen speichern ihren Typ (`kind`, „podcast“ bzw. „radio“);
ältere Versionen übergehen das Feld.

Rückmeldungen zur Prüfliste 0.14.1.

### Behoben

- **Lesezeichen entfernen (BUG-102):** im Lesezeichen-Menü über „Lesezeichen entfernen“, in der
  Bibliothek (Reiter „Lesezeichen“) mit Entf oder Kontextmenü. Dort entfernte Entf bisher
  versehentlich die Dateien aus der Bibliothek.
- **Lesezeichen von Radio und Podcasts (BUG-100, BUG-101):** heißen nach Sender bzw.
  „Folge – Podcast“ und erscheinen in der Bibliothek; ältere Lesezeichen werden beim Laden
  umbenannt.
- **Podcast im Player (BUG-103):** zeigt den Titel der Folge, den Podcast als Album.
- **Podcast-Sortierung (BUG-104):** nach Erscheinungszeitpunkt; „Sortieren nach Datum“
  vergleicht in allen Playlists Zeitpunkte statt Text.
- **Skin-Editor (BUG-105):** `.jamps` im Öffnen-Dialog und beim Ablegen.
- **Fenstergröße unter Wayland bei Ausgabefaktor 2 (Teil von BUG-099):** Betrat ein Fenster
  einen Bildschirm mit Faktor 2, verdoppelte sich seine Größe; nach dem Abdocken der Playlist
  blieb das Hauptfenster deshalb zu groß, nach einem Neustart wurde es noch größer. Die Fenster
  behalten jetzt ihre Größe (nachgestellt unter weston).
- **Datum der Podcast-Folgen:** in Ortszeit und im Format der Sprache (Deutsch 01.12.2026,
  Englisch 2026-12-01), ohne Uhrzeit.

### Neu

- Einstellungen › Wiedergabe: Lautstärkeregler logarithmisch, linear oder gehörrichtig.
- Podcast-Folgen zeigen in der Playlist Erscheinungsdatum und Dauer.
- Lesezeichen zeigen ihren Typ (Datei, Podcast, Radio).
- JAM Dark: höhere Spaltenköpfe in der Bibliothek mit mehr Abstand um den Text.

### Bekannte Grenzen

- **Abdocken unter Wayland mit 130 % (BUG-099):** Auf dem gemeldeten System (Wayland, 4K,
  130 %) ist das Hauptfenster nach dem Abdocken der Playlist weiterhin größer als die reine
  Player-Größe. Die Behebung für Ausgabefaktor 2 reicht dort nicht; der Fall ist
  zurückgestellt (Rückfrage 544).

## 0.14.1 – Testversion (2026-12-25)

**Hinweis zum Update:** Daten und Ablageorte bleiben wie in 0.14.0.

Rückmeldungen zur Prüfliste 0.14.0 (Nachtrag): Playlist abdocken in M5, Andocken durch Ziehen
unter Wayland, Bildlaufleisten, fehlende Zeichen.

### Behoben

- **Playlist abdocken in M5 (BUG-095):** Die Bibliothek übernimmt den frei gewordenen Platz,
  das Hauptfenster behält seine Größe (vorher blieb ein durchsichtiger Streifen in
  Playlist-Breite). Die abgedockte Playlist öffnet dann neben dem Hauptfenster statt darüber. Das gilt für Playlist und Bibliothek in einem Teiler wie in M5 und auch,
  wenn die Playlist in einer eigenen Spalte mit Bild, Knöpfen, fester Größe, als Seite einer
  Registergruppe oder mit gebundener Sichtbarkeit liegt oder die Bibliothek eine feste Breite
  hat. Andocken stellt die Aufteilung von vorher her.
- **Andocken durch Ziehen unter Wayland (BUG-096):** Strg+Ziehen an der Titelleiste bzw. am
  Rand der abgelösten Playlist und Loslassen über dem Hauptfenster dockt sie an (internes
  Ziehen und Ablegen). Ohne Strg wird das Fenster weiter verschoben. Unter X11 wirkt
  Strg+Ziehen auf das Hauptfenster ebenso; das Einrasten an der Andockseite bleibt.
- **Bildlaufleisten (BUG-097):** Senkrechte Bildlaufleisten von Listen, Tabellen und Bäumen
  wurden in keinem Skin gezeichnet (Bilder nicht geladen). JAM Dark hat dazu gut sichtbare
  dunkle Leisten in Playlist und Bibliothek.
- **Fehlende Zeichen (BUG-098):** Hat die Schrift des Skins ein Zeichen nicht (z. B. die
  Bewertungssterne bei Messa), werden nur diese Zeichen in einer Systemschrift gezeichnet,
  die sie hat – in Größe und auf der Grundlinie der Skin-Schrift –, statt Kästchen zu zeigen.
  Symbolschriften bleiben unverändert.

### Bekannte Grenzen

- Das Ziehen zum Andocken (BUG-096) bietet eine Kennmarke als Text an; lässt man über einem
  fremden Programm los, das Text annimmt, erhält es diese Kennmarke.

## 0.14.0 – Testversion „Bibliothek“ (2026-12-25)

**Hinweis zum Update:** Daten und Ablageorte bleiben wie in 0.13.0. Neu in der Sitzung sind
Sortierung, Spaltenfilter und Spaltenbreiten der Musikbibliothek je Ansicht
(`library_columns`); ältere Versionen übergehen das Feld.

Schwerpunkt: Musikbibliothek – eingebettet in M5 voll bedienbar (BUG-082), Spaltenköpfe mit
Sortieren und Filtern, flüssig auch mit großen Sammlungen (BUG-085) –, Anzeigename „JAM|Player“
(BUG-078), JAM Dark mit eigenen Farben und Startzuständen (BUG-077), dazu die Rückmeldungen zur
Prüfliste 0.13.0 (BUG-079 bis BUG-084).

### Behoben

- **Eingebettete Musikbibliothek (BUG-082, Rest):** Liegt die Bibliothek im Hauptfenster (z. B.
  M5), wird sie beim Start geladen; Reiter, Baum, Tabelle, Teiler, Bildlauf und
  Gruppierungswahl reagieren dort wie im eigenen Fenster, die Gruppierung führt ihre
  Beschriftung nach. Escape schließt offene Popup-Menüs. Die Bibliothek wird an Baum und
  Tabelle erkannt, nicht am Formularnamen (M5: Formular `ml`).
- **Anzeigename (BUG-078):** überall „JAM|Player“ (Fenster, Menüs, Dialoge, Hilfe,
  `--version`, Desktop-Einträge, Infobereich, MPRIS). Befehl, Pakete und Pfade heißen weiter
  `jamplayer`.
- **Bibliothek flüssig (BUG-085):** Überfahren, Rollen und Klicken in der Musikbibliothek
  zeichnen in wenigen Millisekunden statt 100–250 ms (Schriftmaße, gekürzte Zellen und
  Trefferprüfung zwischengespeichert, Zeichnen von Flächen und Bildern beschleunigt). Gilt
  auch für alle anderen Fenster mit viel Text.
- **JAM Dark (BUG-077):** Die Farben von Bibliotheksbaum und -tabelle stehen ausdrücklich im
  Skin (`Style`/`StyleTreeList`), damit auch die ACS5-Fassung dunkel bleibt. Equalizer,
  Musikbibliothek und Infobox sind beim ersten Laden verborgen und im Menü geführt
  (`InitialVisible`/`RegisterInMenu` im Schema).
- Aus den Rückmeldungen zur Prüfliste 0.13.0:
  - **Schrift skaliert glatt (BUG-079):** In skalierten Fenstern richtet sich die Glättung nach
    der entstehenden Pixelgröße; Schriften mit eingebetteten Bitmaps werden aus den Konturen
    gezeichnet statt hochgerechnet. Gilt für Skins, Dialoge und den Skin-Editor.
  - **Tastenkürzel ohne Kästchen (BUG-084):** Pfeiltasten heißen jetzt „Pfeil hoch“ usw.
  - **Andocken (BUG-083):** Die abgelöste Playlist dockt wieder an, wenn man sie an die Seite des
    Hauptfensters zieht, an der sie angedockt war (Rückfrage 530). Nach einem Skinwechsel ist die
    Playlist des neuen Skins wieder abdockbar.
  - **Abdocken ohne Loch (BUG-082):** Liegt die Playlist neben der Bibliothek in einem eigenen
    Behälter, nimmt die Bibliothek nach dem Abdocken den Platz ein; keine durchsichtige Fläche
    mehr.
  - **Skin-Editor (BUG-081):** Bildlaufleisten in Struktur und Ressourcen, die rechte Spalte lässt
    sich an der Trennlinie breiter und schmaler ziehen, Schreibmarke im leeren Filterfeld.
- Aus den Rückmeldungen zur Prüfliste 0.14.0:
  - **M5: „Playlist abdocken“ (BUG-086):** löst wieder die Playlist und nicht die eingebettete
    Bibliothek; die Bibliothek wird nie als Playlist abgedockt.
  - **Wiederandocken durch Ziehen (BUG-089):** wirkt auch nach einem Neustart mit abgelöster
    Playlist, nach Abdocken über das Menü und beim Ziehen am Fensterrand. Wiederandocken stellt
    die Aufteilung von vor dem Abdocken wieder her (M5: Playlist wieder neben der Bibliothek in
    alter Breite); bei ACS5-Skins kehrt auch die vorher gewählte Fenstergröße zurück.
  - **Wiederholen und Zufall (BUG-092):** gelten sofort, auch für den schon vorgemerkten nächsten
    Titel am Ende des laufenden.
  - **Equalizer-Voreinstellung (BUG-093):** Die Auswahl zeigt den Namen der gewählten
    Voreinstellung, erst nach Verstellen eines Reglers „benutzerdefiniert“ (Skin:
    „User defined preset“).
  - **Bildlaufleiste am Gruppierungsbaum (BUG-087):** wie an der Tabelle, mit Ziehen, Klick in die
    Spur und Mausrad, im eigenen Fenster und eingebettet; in JAM Dark dunkel.
  - **„Über“ macht den Player nicht mehr träge (BUG-091):** Ein offenes Meldungsfenster brach
    seinen Text bei jedem Takt neu um; beim langen „Über“-Text kostete das spürbar Rechenzeit.
    Die Größe wird jetzt einmal berechnet.
  - **Skin-Editor (BUG-088):** übernimmt die Skalierung des Players (`ui_scale`) oder
    `--scale auto|PROZENT`; die Schrift der Oberfläche ist immer geglättet.

### Neu

- **Spaltenköpfe der Musikbibliothek:** Klick auf einen Spaltenkopf sortiert aufsteigend,
  erneut absteigend, ein dritter Klick hebt die Sortierung auf (Pfeil im Kopf). Der Filterknopf
  öffnet eine Liste aller Werte der Spalte mit Kästchen, „alle“, OK und Abbrechen; ein
  wirksamer Filter färbt das Symbol, der Zähler folgt. Sortierung und Filter gelten je Ansicht
  und bleiben in der Sitzung erhalten, im eigenen Fenster und eingebettet.
- **Logo auf der Seite „Über“ (BUG-080).**
- **Spaltenbreiten der Musikbibliothek (BUG-090):** Ziehen an der Grenze zweier Spaltenköpfe
  (Mauszeiger ↔) ändert die Breite, mindestens 24 px; je Ansicht in der Sitzung gemerkt.
- **JAM Dark mit Spektrumanzeige (BUG-094):** 24 Bänder rechts neben den Titelinformationen,
  links neben der schmalen Pegelanzeige; als ACS5-Element auch im Export.

### Pakete

- `make dist` legt den mitgelieferten Skin zusätzlich als `JAMDark-<version>.jamps` nach
  `dist/` und führt ihn in `SHA256SUMS`.

### Bekannte Grenzen

- Tastatur und Schnellsuche-Tasten der Bibliothek wirken eingebettet noch nicht, nur im
  eigenen Fenster.
- Ein eigenes (nicht eingedocktes) Bibliotheksfenster wird nur unter dem Namen
  `MusicLibraryFrame` erkannt.
- Das erste Öffnen der Bibliothek baut die Ansicht noch im Ereignisablauf auf (bei 50 000
  Einträgen etwa 150 ms, bei 100 000 etwa 300 ms).
- Spaltenköpfe: Bildfolge des Sortierpfeils und Akzentfarbe des Filtersymbols nach der
  Übergangslösung zu Rückfrage 534; das Filter-Popup ist ein Menü mit Kästchen (ohne
  Einklapp-Pfeil).
- JAM Dark als ACS5 in der Referenzumgebung (vom Spec-Team geprüft): Bibliothekslisten dunkel,
  Equalizer/Bibliothek/Infobox beim ersten Laden verborgen; die waagerechte Bildlaufleiste der
  Bibliothekstabelle erscheint dort noch hell.

## 0.13.0 – Testversion „Skalierung“ (2026-12-25)

**Hinweis zum Update:** Daten und Ablageorte bleiben wie in 0.12.0. Neu in `settings.json` ist
`ui_scale` (fehlt = automatisch); in der Sitzung merken sich die Fensterlagen zusätzlich den
Faktor. JAM Dark ist nur beim ersten Start der Standard; ein bisher gewählter Skin bleibt.

Schwerpunkt: Skalierung für hochauflösende Bildschirme (D1–D6), eigener Standard-Skin JAM Dark
und das eigene Skinformat `.jamps` (J1–J4), dazu Rückmeldungen zu 0.12.0 (D0a–D0d).

### Neu

- **Eigenes Skinformat `.jamps` (J1):** Aufbau wie ACS5 mit der Signatur „JAMS“ und
  JamPlayer-Erweiterungen; erkannt wird am Inhalt, nicht an der Endung. Erste Erweiterung:
  Pegelanzeige `jam.LevelMeter` (Rückfragen 516, 517). `.jamps` lässt sich per Doppelklick,
  Ziehen, Menü „Skin installieren“ oder als Programmargument installieren; Dateityp
  `application/x-jamplayer-skin` in den Paketen. `--skin-report` nennt die Erweiterungen.
- **Skin-Editor:** speichert `.jamps` oder `.acs5` nach Dateiendung; „Als ACS5 exportieren …“
  entfernt optionale Erweiterungen und meldet sie, erforderliche verhindern den Export. Unsere
  `.acs5` bleiben streng kompatibel.
- **Baukette für mitgelieferte Skins (J2):** `make themes` baut aus `themes/<name>/` (Text-XML
  und SVG) eine `.jamps` mit Bildvarianten für 96, 120, 144 und 192 dpi (Werkzeug `jam-theme`,
  Rückfragen 518, 519).
- **Standard-Skin JAM Dark (J3):** eigener dunkler Skin mit den Logo-Farben, eigenen
  Liniensymbolen und der Schrift Noto Sans (OFL-1.1, Rückfrage 520). Hauptfenster kompakt mit
  Cover, Informationsblock in bis zu fünf Zeilen (leere Felder rücken nach) und Pegelanzeige;
  Playlist unten angedockt, ein-/ausblendbar und abdockbar (Rückfrage 521); Bibliothek,
  Equalizer, Schnellinfo, Infobox, Tray-Fenster und Menübilder. Liegt in den Paketen unter
  `/usr/share/jamplayer/skins` und ist Standard beim ersten Start.
- **Vorlagen:** `%Total` liefert die Anzahl der Einträge der Playlist (Rückfrage 522).
- **`.jamps`: Fensterhöhe folgt den Dock-Bereichen** (`jamps-format.md` v0.3 §6): Playlist
  ein-/ausblenden oder ab-/andocken vergrößert bzw. verkleinert das Hauptfenster, Start
  kompakt. JAM Dark setzt dafür kein `CompatibilityMode` mehr (Rückfrage 521).
- **Erzeugungsskripte von JAM Dark** unter `themes/jamdark/gen/`, nutzbar mit
  `make themes-gen` (bevorzugte Form zur Bearbeitung im Sinne der GPL).
- **Skalierung (HiDPI, D1–D6, `ui-scaling.md` v0.1):** Skins und eigene Fenster werden mit dem
  Faktor des Desktops gezeichnet (winit `scale_factor`; Wayland gebrochen, X11 `Xft.dpi`), z. B.
  130 % auf 4K. Layout in Skin-Pixeln, Kanten nach `round(x · s)`; Bildsätze liefern die
  passende Variante (kleinste ≥ 96 · s, sonst größte; dazwischen verkleinert bzw. bilinear
  vergrößert), 9-Slice-Ränder und Einzelbilder getrennt skaliert; Schrift scharf in der
  entstehenden Pixelgröße. Mausklicks, Mindest-/Höchstgrößen, Einrasten und Griffzonen
  folgen dem Faktor. Ein Wechsel (anderer Bildschirm, Einstellung) setzt die Fenstergröße auf
  logische Größe · s, die Ecke bleibt, angedockte Fenster bleiben angedockt (Rückfragen
  525–528).
- **Einstellung „Skalierung“** (Seite Oberfläche): Automatisch, 100–200 % und „Eigener Wert“
  (100–300 % in 5-%-Schritten); gilt sofort. Kommandozeile `--scale <Prozent|auto>` mit
  Vorrang vor der Einstellung.
- **Skin-Editor:** Vorschau mit Auswahl „Vorschau: N %“ (100–200 %); die Ressourcenansicht
  eines Bildsatzes markiert die dabei genommene Variante (Rückfrage 529). `jam-theme preview`
  nimmt `--scale=<Prozent>`.

### Geändert

- **Rückmeldung der Bedienelemente (D0c, BUG-073):** Knöpfe, Reiter, Auswahl- und
  Aufklappfelder samt Einträgen, Schalter und Eingabefelder der eigenen Fenster zeigen Hover,
  Drücken, deaktiviert und Tastaturfokus in den Farben des eigenen Farbschemas (Rückfrage 515).

### Behoben

- **Spaltenköpfe der Bibliothek und Suchhinweis englisch (BUG-076):** Die Engine zeichnet sie
  jetzt in der Sprache der Oberfläche (Rückfrage 524).
- **JAM Dark:** Zeitanzeige bündig mit dem Cover und ohne doppelten Abstand (Rückfrage 523).
- **Skin-Bericht:** Textquellen mit Ruhewert (z. B. `Playlist.ContentInfo`) stehen nicht mehr
  unter „Bindings ohne Wert“.

- **Abdocken der Playlist (D0a, BUG-061):** Ziehen der Reiterleiste bzw. einer freien Fläche
  der Playlist aus dem Hauptfenster dockt sie ab; das Hauptfenster wird um ihren Bereich
  kleiner (auch wenn der Bereich eine Mindestgröße hat), Andocken vergrößert es wieder
  (Rückfrage 513).
- **M5: Playlist abdocken (D0d, BUG-074):** Liegt die Playlist neben der Bibliothek, behält
  das Hauptfenster beim Abdocken seine Größe und die Bibliothek nimmt den Platz ein.
- **Maximieren der abgedockten Playlist (D0b, BUG-072):** Minimieren und Maximieren wirken
  auf das Fenster, in dem der Knopf liegt (Rückfrage 514).

### Bekannte Grenzen

- JAM Dark als ACS5 in AIMP: Bibliothekslisten hell, Nebenfenster beim ersten Laden offen (BUG-077); in JamPlayer nicht betroffen.
- Ein Faktor gilt für alle Fenster, nämlich der des Hauptfensters; bei Bildschirmen mit
  verschiedenen Faktoren folgen die übrigen Fenster dem Hauptfenster (Rückfrage 527).
- Textmaße (Kürzen, „…“, Lauftext) werden logisch gemessen; Bitmap-Schriften und Schatten
  werden vergrößert statt in Gerätepixeln gezeichnet und wirken bei s ≠ 1 gröber (Rückfrage
  526). `XDPI` einzelner Bilder ohne Bildsatz wird nicht ausgewertet (Rückfrage 525).
- Beim Ziehen bewegen sich Fenster in Schritten von s Gerätepixeln (Rückfrage 528).
- Skin-Editor: Die Vorschau bei einer anderen Skalierung als der des Editors ist nur zum
  Ansehen (Rückfrage 529).
- JAM Dark: ACS5-Export in der Referenzumgebung und Sichtprüfung beim Projektinhaber stehen aus
  (Prüfliste).
- Weiter gültig: die Grenzen aus 0.12.0 und älter (siehe dort).

## 0.12.0 – Testversion „Feinschliff“ (2026-12-24)

**Hinweis zum Update:** Daten und Ablageorte bleiben wie in 0.11.0; die Datenbank wird nicht
umgestellt. Das AppImage legt beim Start eine eigene Desktop-Datei unter
`~/.local/share/applications` an, wenn keine installiert ist (abschaltbar mit
`appimage_desktop_integration = false` in `settings.toml`). Der Eintrag „Standardgerät“ der
Geräteauswahl heißt jetzt „Systemstandard“; ein gespeichertes Gerät bleibt gültig.

Schwerpunkt: Feinschliff nach den Rückmeldungen zu 0.11.0 (S1–S13) – Podcasts,
Terminal-Oberfläche, Messa und Deep Dark, Geräteliste, PipeWire und Wayland.

### Neu

- **Terminal-Oberfläche: Playlisten verwalten (S4, W8):** Fußzeile mit Funktionstasten – F1
  Hilfe, F2 Playlist-Menü (Neu, Laden …, Speichern unter …, Umbenennen, Schließen), F3 Suche,
  F4 Hinzufügen (Datei, Ordner oder Adresse; Tab ergänzt Pfade), F5 Sortieren, F7 neue
  Playlist, F8 Eintrag entfernen, F10 Beenden (Rückfrage 504). Die Fußzeile passt sich der
  Breite an.
- **Eigenes Equalizer-Fenster (S8, BUG-066):** Skins ohne Equalizer-Formular (etwa Deep Dark,
  Messa) öffnen über „Equalizer“ ein eigenes Fenster mit allen Reglern, Ein/Aus,
  Voreinstellungen und Zurücksetzen (Rückfrage 506).
- **AppImage: Desktop-Integration (S12, BUG-069):** Ohne installierte Desktop-Datei legt das
  AppImage beim Start eine eigene unter `~/.local/share/applications` an (mit Symbolen), damit
  die Anwendungsleiste unter Wayland das JamPlayer-Symbol zeigt; abschaltbar mit
  `appimage_desktop_integration = false` (Rückfrage 511).

### Geändert

- **Podcasts ohne Bewertung (S1, W7):** Folgen zeigen in der Playlist keine Sterne, lassen sich
  nicht bewerten, das Kontextmenü hat für sie keine „Bewertung“; Schnellinfo und Infobox melden
  keine Bewertung (Rückfrage 505).
- **Hauptmenü „Musikbibliothek“ (S8, BUG-066):** schaltet bei eingebetteter Bibliothek den
  Bereich `MusicLibraryFrame`; „Musikbibliothek“ und „Equalizer“ sind nicht mehr ausgegraut.
- **PipeWire (S11, BUG-068):** Der Wiedergabestrom heißt „JAM|Player“, mit Symbol und
  Medienrolle Musik (Rückfrage 510).
- **Geräteauswahl (S13, BUG-070):** kurze Liste – Systemstandard, PipeWire/PulseAudio (falls
  vorhanden), je Kartenausgang ein Eintrag „Karte – Ausgang“; „Alle ALSA-Geräte anzeigen“ in
  den Einstellungen bzw. `--list-devices --all` zeigt zusätzlich die direkten Zugänge (`hw:`,
  bit-genau) und den Rest. Ein gespeichertes Gerät bleibt gültig (Rückfrage 512).

### Behoben

- **Messa: Playlist aus-/abdocken (S2, BUG-061, BUG-062):** Ausblenden der eingedockten
  Playlist verkleinert das Hauptfenster, Einblenden vergrößert es; ebenso Abdocken und
  Andocken. Abgedockt blendet der Knopf ihr Fenster aus und ein, der Schließen-Knopf verbirgt
  sie; keine Meldung „nicht unterstützt“ mehr.
- **Terminal-Oberfläche: Sendertitel (S3, BUG-063):** zeigt „Interpret – Titel“ aus dem Strom
  und daneben den Sender; Titelwechsel erscheinen sofort.
- **AppImage: SIGTERM (S5, BUG-060):** `kill` an die PID des AppImage beendet den Player
  geordnet und speichert (Rückfrage 507).
- **Sortierung der Playlist „Podcasts“ (S7, BUG-064):** bleibt nach „Als gehört markieren“ und
  jedem Abgleich erhalten, auch eine Sortierung nach Titel, Interpret usw. (Rückfrage 508).
- **„Vorheriger Titel“ (S9, BUG-067):** überspringt deaktivierte Einträge wie „Nächster“.
- **Bibliothek: Schriftfarben (S10, BUG-065):** Zeilen in `RowColorText`, fokussiert/ausgewählt
  in `RowColorFocusedText`/`RowColorSelectedText(Inactive)`, unter der Maus in
  `RowColorHoveredText` statt schwarz (Rückfrage 509).
- **Wayland-Symbol (S12, BUG-069):** Fenster schicken ihr Bild zusätzlich über
  `xdg-toplevel-icon-v1`, wo der Compositor es anbietet.
- **Eigenes Equalizer-Fenster (S6):** Beschriftungen überlappen nicht mehr – „Vorverst.“ hat
  eine eigene, breitere Fläche, die Frequenzen stehen abwechselnd in zwei Zeilen; das Fenster
  ist dafür etwas größer (690×356).

### Bekannte Grenzen

- Name des Stroms in PipeWire (S11) und Symbol unter Wayland (S12) sind ohne PipeWire bzw.
  Wayland-Leiste im Testsystem nur in Einheitentests geprüft; Sichtprüfung beim
  Projektinhaber (Prüfliste).
- Der Player startet sich beim Programmstart einmal selbst neu, um `PIPEWIRE_ALSA` zu setzen
  (gleiche PID); eine selbst gesetzte Variable bleibt unverändert (Rückfrage 510).
- Die Geräteliste zeigt ALSA-Namen; eine echte Liste der PipeWire-Senken mit ihren
  Beschreibungen bräuchte eine eigene PipeWire-/Pulse-Ausgabe (vorgemerkt).
- Fette Anfangsbuchstaben in der Bibliothek ohne Schnellsuche (BUG-065) ließen sich mit eigenen
  Mustern nicht nachstellen (Rückfrage 509).
- Weiter gültig: die Grenzen aus 0.11.0, 0.10.0, 0.9.0, 0.8.0 und 0.7.0 (siehe dort), außer
  BUG-060 (AppImage und `kill`, behoben).

## 0.11.0 – Testversion „Rückmeldungen“ (2026-12-24)

**Hinweis zum Update:** Daten und Ablageorte bleiben wie in 0.10.0; die Datenbank wird nicht
umgestellt. Neu geladene Podcast-Folgen landen in `<Musikordner>/Podcasts/<Abo>` (einstellbar
unter Einstellungen › Podcasts); schon geladene Folgen bleiben an ihrem bisherigen Ort und
werden dort weiter gefunden und gelöscht. ACS4-Skins starten beim ersten Mal kompakt
(eingeklappte Playlist und Bibliothek); danach merkt sich JamPlayer den Zustand je Skin.

Schwerpunkt: Rückmeldungen des Projektinhabers (R1–R8) – Schnellinfo und Skins M5, Messa und
Deep Dark im Vergleich mit dem Original, Podcast-Hörstand, Sortierung nach Datum und
Zielordner, „Hinzufügen“-Menü, Aufklapplisten in den Einstellungen, geordnetes Beenden bei
Signalen.

### Neu

- **Schnellinfo der laufenden Datei (R1):** Aktion `acPlayableFileShowFileInfoAtCursor` zeigt
  die Schnellinfo der laufenden Datei an der Maus (Rückfrage 490); Klick auf den Dateinamen
  (`prvQFI.FileName`) öffnet ihren Ordner (486); weitere Angaben `prvQFI.Bitrate`,
  `SampleRate`, `BitDepth`, `Source`, `Duration`.
- **Skin M5 (R2, BUG-056):** Quellen `acPlayerRadioCapture.State/Flashing/RecordingFileName`,
  `acPlayerStop.Flashing` (blinkt bei „nach dem aktuellen Titel stoppen“),
  `acPlayerPauseOnNextTrack.State/Flashing`, `prvScheduler.Flashing`, `TrayControl.State`,
  `prvPlayerState.TrackDuration/TrackPosition/TrackSelection`,
  `prvPlaylistManager.ActivePlaylistName`; Aktionen `TrayControl.MinimizedToTray`,
  `<Zähler>.Position` (schaltet einen Zähler des Skins weiter) und `<Menü>.ContextMenu` eines
  `CustomContextMenu`; Menüs `pmNewPlaylist`, `pmPlaylistTabs`, `pmTray`,
  `CopyToClipboardContextMenu` mit eigenen Inhalten (Rückfragen 487–489).
- **Bindungsausdrücke (R2, Spec v0.2):** ungeklammerte Vergleiche neben `AND`/`OR`
  (`Value > 0 AND Value < 39`) gelten jetzt mit Vergleichen vor `AND`/`OR`/`XOR`, wenn die
  Pascal-Rangfolge scheitert; keine Warnung mehr, Hinweis im `--skin-report`.
- **`--skin-report`:** Abschnitte „Hinweise: Ausdrücke mit Ersatz-Rangfolge“ und
  „Schnellinfo (QFI): Bindungen“.
- **Symbolknöpfe (R2b, BUG-056, `skin-text.md` v0.21):** Eine Beschriftung aus einem
  Zeichen wird nie zu „…“ gekürzt, sondern mittig gezeichnet und beschnitten (mit Schatten,
  soweit er passt) – die Transportknöpfe von M5 zeigen ihre Symbole statt eines Kästchens.
- **Podcast-Hörstand (R4, W1/W2):** Fortschritt in Prozent im Podcast-Fenster („30 % (0:06)“)
  und vor Zeile 2 der Playlist („30 %“, „gehört“); Abspielen aus der Playlist setzt an der
  gemerkten Stelle fort. „Gehört“ erst, wenn der Rest unter 30 s bzw. 2 % der Dauer liegt
  (der kleinere Wert), am Ende oder von Hand; Kontextmenü der Playlist „Als gehört
  markieren“/„Als nicht gehört markieren“ (Rückfragen 492, 493).
- **Playlist „Podcasts“ nach Veröffentlichung (R5, W3):** Sortiermenü „nach Datum (neueste
  zuerst)“/„(älteste zuerst)“, gemerkt als Einstellung (Vorgabe neueste zuerst, auch „wie im
  Feed“); in anderen Playlists einmalig nach Datum. **„Hinzufügen“** im Kontextmenü der
  Playlist bietet „Podcast hinzufügen …“ und „Radiosender hinzufügen …“ (Rückfrage 494).
- **Einstellungen (R6, W5):** Ausgabegerät, Skin und Sprache als Aufklappliste (Rückfrage 495).
- **Podcast-Zielordner (R7, W6):** einstellbar (Seite „Podcasts“), Vorgabe
  `<Musikordner>/Podcasts/<Abo>` wie bei den Aufnahmen; schon geladene Folgen bleiben, wo sie
  sind (Rückfrage 496).
- **Signale (R3, BUG-057):** SIGTERM, SIGINT und SIGHUP beenden geordnet wie das Schließen
  über das Fenster (Sitzung speichern, Datenbank abschließen); ein zweites Signal beendet
  sofort (Rückfrage 491). Neue Abhängigkeit `signal-hook` (MIT/Apache-2.0, schon im Baum).

### Behoben

- BUG-055 (R2c): Die Schnellinfo zeigte beim Überfahren von Einträgen einer anderen Playlist
  (Radio, Podcasts) das Cover des laufenden Titels, wenn der Skin sie an
  `prvPlayingFileInfo` bindet; jetzt immer der überfahrene Eintrag – Sender-Logo, Bild der
  Folge bzw. des Podcasts oder der Platzhalter (Rückfragen 498, 501).
- BUG-058 (R2c): ACS4-Skins starten ohne gemerkten Zustand kompakt – eingebettete Playlist und
  Bibliothek eingeklappt, Fenster in der Grundgröße; die Knöpfe `…Visible` klappen auf und zu,
  das Fenster folgt; Zustand und Größe werden je Skin gemerkt (Rückfragen 499, 500). R2d: Die
  kompakte Größe ist die Mindestgröße des Hauptformulars (`SizeMinimal`); Aufklappen ändert
  nur die Höhe – Deep Dark startet 700 statt 1046 breit, `AutoHide`-Bereiche unter ihrer
  Schwelle bleiben verborgen (Rückfrage 502).
- BUG-058 (R2d, `skin-migration.md` v0.5 §4.7): Die Umwandlung ACS4 → ACS5 stellt jetzt auch
  die Stilgruppen der Listen-Elemente in Layout-Dokumenten um (`StyleContent` → `Style` mit
  den alten Farben, `StyleTreeListContent` → `StyleTreeList`); die Spaltenköpfe der
  Bibliothek von Deep Dark sind nicht mehr klein und schwarz (Rückfrage 503).
- BUG-057: `kill`/Strg+C beendeten ohne Speichern, Nebendateien der Datenbank blieben liegen.
- BUG-056: Befunde des Spec-Teams zu M5 umgesetzt (11 Warnungen, nicht unterstützte Aktionen,
  unbekannte Menüs, Symbolknöpfe als Kästchen); vom Spec-Team an M5, Messa und Deep Dark
  gegen das Original geprüft.
- BUG-054, BUG-059: zeitweise rote Oberflächen-Tests abgesichert (aktueller Titel und Zeile
  der gestreamten Podcast-Folge werden erst nach der Meldung der Wiedergabe geprüft).

### Bekannte Grenzen

- AppImage: `kill` an die PID des AppImage-Prozesses beendet ohne Speichern (BUG-060); Strg+C, Abmelden und das .deb-Paket speichern.
- Inhalte der neuen Menüs, `TrayControl.*` und `<Zähler>.Position` sind eigene Deutungen, vom
  Spec-Team noch nicht beobachtet (487–489). `TrackSelection` bleibt 0.
- Nach Datum sortiert zerfallen die Gruppen je Podcast in der Playlist „Podcasts“, wenn sich
  Folgen verschiedener Podcasts abwechseln („wie im Feed“ hält sie zusammen).
- Die Schnellinfo mit AimpModern (BUG-055) ist mit einem eigenen Muster nachgestellt; die
  Prüfung mit dem Skin selbst steht aus (Rückfrage 498).
- Kompakter Start und Aufklappen von ACS4-Skins folgen einer aus zwei Skins (Messa, Deep Dark)
  abgeleiteten Regel (Mindestgröße, Aufklappen nur in der Höhe; Rückfragen 499–502). Die
  Umstellung der Listen-Stile (`StyleTreeList`, `CheckMark`) ist im Einzelnen eigene Deutung
  (Rückfrage 503).
- Senderlogos und Podcast-Bilder erscheinen in der Schnellinfo nur, wenn sie schon im
  Bildspeicher liegen; das Überfahren lädt nichts herunter (Rückfrage 501).
- Weiter gültig: die Grenzen aus 0.10.0, 0.9.0, 0.8.0 und 0.7.0 (siehe dort).

## 0.10.0 – Testversion „Härtung“ (2026-12-24)

**Hinweis zum Update – neue Ablageorte, einmalige Übernahme:** Sitzung, Playlists,
Musikbibliothek und Podcast-Abos liegen jetzt in einer Datenbank
`~/.config/jamplayer/jamplayer.db` (`$XDG_CONFIG_HOME/jamplayer`), daneben `settings.json`,
`smart-playlists.json`, `scrobble-queue.json` und `scrobble-credentials.json`; zusätzliche Skins
kommen aus `~/.config/jamplayer/skins`. Beim **ersten Start** übernimmt 0.10.0 einmalig die
bisherigen Dateien: `session.json` aus `~/.config/jamplayer`, `library/library.json` und
`podcasts.json` aus `~/.local/share/jamplayer` in die Datenbank (die Bibliothek im Hintergrund,
das Fenster öffnet sofort), Warteschlange und intelligente Playlists nach
`~/.config/jamplayer`. Die Originale bleiben unverändert liegen – auch als Rückweg zu 0.9.0,
die neue Datenbank liest 0.9.0 nicht. Skins im bisherigen Ordner
`~/.local/share/jamplayer/skins` bleiben gültig; heruntergeladene Podcast-Folgen und Caches
bleiben, wo sie waren. Täglich beim Beenden entsteht die Sicherung `jamplayer.db.bak`.

Schwerpunkt: Härtung (H1–H7) – Fuzzing und abgefangene Abstürze, Messungen und schnellere
große Skins und Playlists, Rückgängig/Wiederholen in der Playlist, Sichern bei einem Absturz,
ACS4-Kompatibilität (Bedienprobe mit fremden Skins, Skins installieren, AIMP-Playlists),
gemeinsame SQLite-Datenbank mit neuen Ablageorten und Sicherung; dazu Musepack SV7, Monkey's
Audio mit Gleitkomma, DSDIFF mit DST und DSD als DoP.

### Neu

- **Fuzzing (H1):** eigene Harness `jam-fuzz` auf stable (keine neue Abhängigkeit,
  Rückfrage 436) mit 23 Zielen: Skin-Container ACS2–ACS5 (roh und unverschleiert),
  Skin-XML, Skript-Quelltext und FSXMLBIN samt Interpreter, Bindungsausdrücke,
  Sprachdateien/INI, ganzer Skin bis zum Zeichnen, Skin-Bilder, PNG, Tag-Leser (ID3, APE,
  Dateien über lofty: Vorbis, MP4, RIFF; DSD), Tracker/MIDI/AC-3/DTS/LRC, Playlists
  (M3U/M3U8, PLS, XSPF, CUE, AIMPPL4), ICY, HLS, RSS/Atom, OPML, Radio-Browser- und
  iTunes-JSON, TS/fMP4/Ogg und der Dekoder-Einstieg aller F2/F3-Formate. `make fuzz`
  (`FUZZ_SECS` je Ziel), Kurzlauf in `make ci`.
- **Robustheit (H2):** Paniken in Dekoder, Tag-Lesern, Bibliothek, Radio, Konverter und
  Skript-Interpreter werden abgefangen (`jam_core::guard`): der Titel wird übersprungen bzw.
  der Fehler gemeldet, der Player läuft weiter (Rückfrage 437). Neue Grenzen: Bilder aus
  Dateien höchstens 64 Mpx (PNG, JPEG, Skin-Bilder), entpackte Skin-Daten je Strom höchstens
  256 MiB, Playlist-Dateien 64 MiB, OPML 16 MiB, Bindungsausdrücke Tiefe 64 (Rückfrage 438).
- **Playlist: Rückgängig/Wiederholen (H4):** Strg+Z / Umschalt+Strg+Z (belegbar) und die
  Einträge im Menü „Verschiedenes“ (`pmMisc`) nehmen Hinzufügen, Einfügen (auch aus der
  Zwischenablage), Entfernen (alle Arten), Verschieben, Sortieren, Umbenennen und das Löschen
  einer Playlist zurück bzw. wiederholen es; je Playlist bis zu 50 Schritte (64 MiB), nicht
  über einen Neustart. Die Wiedergabe läuft weiter, wieder eingefügte Einträge sind
  ausgewählt (Rückfrage 442).
- **Sichern bei einem Absturz der Oberfläche (Antwort 437):** Eine Panik im Oberflächen-Thread
  sichert vor dem Beenden Playlists, Sitzung, Einstellungen und Bibliothek; Dateien werden
  atomar geschrieben, jetzt mit `fsync` (Rückfrage 443).
- **`make bench` (H3):** Messungen zu Speicher und Tempo (Rückfrage 441), siehe BUILD.md.
- **Musepack SV7 (H5):** `.mpc` mit Kennung `MP+` wird abgespielt, gapless und sample-genau
  spulbar (Rückfrage 445); ReplayGain aus dem SV7-Kopf gilt, wenn das Tag keine hat
  (Antwort 445, H5b).
- **Monkey's Audio mit Gleitkomma (H5):** 32-Bit-Float-APE (`MACF`) bitgenau (Rückfrage 446).
- **DST-komprimiertes DSDIFF (H5):** `.dff` mit DST wird abgespielt und gespult (Rückfrage 448).
- **DSD als DoP (H5):** Einstellung „DSD als DoP ausgeben“ (Vorgabe aus) unter Wiedergabe:
  DSD geht unverändert als DoP an den Wandler, wenn die Lautstärke 100 % ist, keine
  Klangbearbeitung, Blende oder ReplayGain aktiv ist und das Gerät in der DoP-Rate mit 32 Bit
  Ganzzahl läuft; sonst wie bisher als PCM. Das Gerät wird je Titel nicht umgeschaltet
  (bekannte Grenze, siehe unten).
- **Skin-Bericht (H5b):** `jamplayer --skin-report DATEI` gibt für einen Skin Ladezeiten je
  Stufe, Ressourcen, Warnungen, Skriptfehler, die Knopf-Aktionen mit Stand der Unterstützung,
  unbekannte Menüs, Bindings ohne Wert, Knöpfe ohne Wirkung und die Klassen als Markdown aus
  (Bedienprobe mit fremden Skins, Rückfrage 451).
- **`make audit` und `make msrv` (H6):** Abgleich von `Cargo.lock` mit einer lokal geholten
  RustSec-Datenbank (eigenes Werkzeug `tools/audit.py`); Prüfbau mit der MSRV 1.95.
- **ACS4-Nachtrag (H5c):** Knöpfe, deren Aktion auf einen Pin eines anderen Elements zeigt
  (`Visible`, `ActivePage`, `ScrollUp`, `Cancel`, `Maximize` …), wirken jetzt allgemein,
  auch über Formulargrenzen (Rückfrage 453); angedockte Formulare sehen die Objekte des
  umgebenden (454). Neue Befehle: A-B-Wiederholung, nächste/vorige Visualisierung,
  Playlist-Verwaltung, Abbrechen des Bibliothek-Einlesens, Gruppierungsmodus, DSP-Info,
  `prvVolume` (Stumm); Inhalte für zehn weitere Skin-Menüs (455–468). Große ACS4-Skins
  starten schneller (Formulare und Bilder einmal geladen, Namensindex; Fall C2 in `make bench`).
- **Skins installieren (H5c):** Menü „Skins“ → „Skin installieren …“ oder Ziehen einer
  `.aimppack`/`.zip` aufs Fenster; Rückfrage vor dem Ersetzen, danach „Anwenden“.
  Plugin-Pakete werden mit Hinweis abgelehnt, unsichere Pfade verworfen (472).
- **AIMP-Playlists (H5c):** `.aimppl4` nach Spec v0.2 (deaktivierte Einträge, Texter,
  Stimmung, `+`-Gruppen, `PREIMAGE`); XSPF mit AIMP-Erweiterungen (Name, markierter Eintrag,
  Ausschnitt `clipStart`/`clipFinish`, deaktiviert). Deaktivierte Einträge werden beim
  Weiterschalten übersprungen (469–471).
- **Gemeinsame Datenbank (H5d):** Sitzung mit allen Playlists, Musikbibliothek und
  Podcast-Abos liegen in einer SQLite-Datenbank `~/.config/jamplayer/jamplayer.db` (WAL,
  Schema mit Versionsnummer und schrittweiser Migration). Geschrieben werden nur geänderte
  Zeilen; die Suche der Bibliothek nutzt einen Volltextindex (FTS5, Trigramme) als Vorauswahl
  bei gleichem Ergebnis. Vorhandene `session.json`, `library.json` und `podcasts.json` werden
  beim ersten Start übernommen, die Originale bleiben liegen (473–475, 480).
- **Sicherung der Datenbank (H5e, Antwort 474):** Vor jeder Umstellung des
  Datenbankformats und beim Beenden höchstens einmal je 24 h entsteht `jamplayer.db.bak`
  (`VACUUM INTO` in eine Zwischendatei, dann Umbenennen). Beim Start prüft JamPlayer die
  Datenbank (`PRAGMA quick_check`); eine beschädigte wird als `jamplayer.db.defekt-<Zeit>`
  beiseitegelegt und aus der Sicherung wiederhergestellt, ohne brauchbare Sicherung beginnt
  die Datenbank leer. Ein Hinweisfenster nennt beide Dateien.
- **Übernahme der Bibliothek im Hintergrund (H5e, Antwort 480):** Beim ersten Start mit
  einer vorhandenen `library.json` öffnet das Fenster sofort mit der daraus gelesenen
  Bibliothek; geschrieben wird sie in einem Hintergrund-Faden (Einstellungen › Bibliothek:
  „Bibliothek wird übernommen …“). Die Marke der Übernahme steht erst nach dem Abschluss in
  der Datenbank, ein Abbruch wiederholt die Übernahme beim nächsten Start; Änderungen in der
  Zwischenzeit werden danach geschrieben.
- **Playlist: Einträge deaktivieren (H5d, Antwort zu 470):** Kontextmenü „Deaktivieren“ bzw.
  „Aktivieren“ und Strg+Leertaste (belegbar); deaktivierte Einträge erscheinen gedämpft
  (`FontDisabled` bzw. halbe Deckkraft) (478).
- **ACS4: Fensterbefehle (H5d):** `<Formular>.Visible` blendet eingedockte Formulare bzw.
  Equalizer, Infobox und Bibliothek ein und aus; `<Hauptformular>.Pin` schaltet „Immer im
  Vordergrund“, `PlaylistFrame.Pin` dockt an bzw. ab, `TrayControl.PinChildren` wie „Immer im
  Vordergrund“ der Tray-Steuerung (476, 477).

### Geändert

- **Speicher und Tempo (H3).** Gemessen mit `make bench` (Release, je Fall ein Prozess),
  vorher = Stand 0.9.0/H2 (f4f9602) mit demselben Messwerkzeug:

  | Fall | Größe | vorher | nachher |
  |---|---|---|---|
  | 4K-Skin 1× | Start bis erstes Bild | 88 ms | 27 ms |
  | 4K-Skin 2× | Start bis erstes Bild | 130 ms | 38 ms |
  | 4K-Skin 4× | Start bis erstes Bild | 306 ms | 64 ms |
  | 4K-Skin 4× | Speicher nach Start / Spitze | +153 / +180 MiB | +6 / +16 MiB |
  | 4K-Skin 4× | Skinwechsel zurück | 254 ms | 64 ms |
  | 4K-Skin 4× | Bild im Leerlauf / bei Wiedergabe | 21 / 22 ms | 21 / 21 ms |
  | Playlist 50 000 | Laden bis Bild | 526 ms | 203 ms |
  | Playlist 50 000 | Takt im Leerlauf | 25,6 ms | 0,01 ms |
  | Playlist 50 000 | Takt+Bild bei Wiedergabe | 386 ms | 19 ms |
  | Playlist 50 000 | Bildlauf Seite+Bild | 296 ms | 18 ms |
  | Playlist 50 000 | Sortieren Titel / Pfad | 1455 / 409 ms | 95 / 60 ms |
  | Playlist 50 000 | Speicher Spitze | +150 MiB | +127 MiB |
  | Playlist 50 000 | Sitzung speichern | 43 ms | 70 ms (jetzt mit `fsync`) |
  | Bibliothek 50 000 | Öffnen bis Bild / Suche / Gruppieren (Mittel) | 431 / 68 / 129 ms | 416 / 63 / 129 ms |

  Ursachen und Abhilfen: Skin-Bilder werden erst beim ersten Zeichnen entpackt (verborgene
  Texturen kosten nur die gepackten Daten, Rückfrage 444); die Zeilen der angezeigten
  Playlist werden nur bei geändertem Inhalt neu aufgebaut und zwischen Zustand, Pin-Tabelle
  und Liste geteilt statt je Takt kopiert und verglichen; Gruppen, Kennung und Zeilen der
  Liste werden je Inhalt zwischengespeichert, gezeichnet werden nur die sichtbaren Zeilen;
  Entfernen, Verschieben, Doppelte entfernen und das Ergänzen der Angaben vor dem Sortieren
  waren quadratisch, Sortieren nach Pfad bildet die Schlüssel einmal. Die Bibliothek war
  nicht der Engpass und ist unverändert.

- **Start großer ACS4-Skins (H5b, Rückfrage 450).** Nachgestellt mit einem eigenen ACS4-Skin
  (2085 Einträge: 2000 Bilder, 8 große, 40 Skripte, 6 Sprachdateien; `make bench` Fall C),
  Release-Bau, Mittel aus zwei Läufen:

  | Stufe | vorher | nachher |
  |---|---|---|
  | Container lesen | 92 ms | 88 ms |
  | Umwandeln | 352 ms | 17 ms |
  | Formulare laden (mit Nebenfenstern) | 1614 ms | 81 ms |
  | Start bis erstes Bild | 2060 ms | 188 ms |

  Ursachen: Die Skripte wurden für jedes geladene Formular neu übersetzt, das Hauptformular
  für jedes Nebenfenster neu geladen; das Umwandeln entpackte jedes Bild nur für seinen Kopf;
  Verweise wurden linear über alle Ressourcen gesucht, Doppelte quadratisch. Jetzt teilen
  Haupt- und Nebenformulare einen Ladezustand (Schema, Skripte, Sprachen, Ruhezustände,
  Nachschlagetabelle), das Umwandeln liest nur Bildköpfe.
- `make test-gui`/`make ci`: jede Stufe startet ihr Xvfb selbst und prüft es vor jedem Test
  (BUG-053).
- Abhängigkeiten (H6, Rückfrage 449): `cargo update` auf die neuesten kompatiblen Fassungen;
  winit bleibt bei 0.31.0-beta.5 (0.31.0 noch nicht erschienen). Keine RustSec-Meldung trifft
  zu; als nicht mehr gepflegt gemeldet: chrono, ttf-parser, zvariant/zbus_names (zbus 5),
  paste (nur beim Bauen). Neu: `oxideav-musepack` 0.0.5, `dsd-dst` 0.1.0.
- Beim Sichern nach einem Absturz der Oberfläche bleibt die vorige Fassung von Sitzung und
  Einstellungen als `.bak` erhalten (Antwort 443).
- Beschädigte Skin-Bilder erscheinen beim ersten Entpacken zusätzlich in der Warnliste des
  Skins (Antwort 444).
- **Ablageorte (H5d):** Datenbank und Zustandsdateien unter `$XDG_CONFIG_HOME/jamplayer`
  (Standard `~/.config/jamplayer`); `scrobble-queue.json` und `smart-playlists.json` werden
  vom bisherigen Ort `~/.local/share/jamplayer` übernommen (Original bleibt). Skins kommen
  zusätzlich aus `~/.config/jamplayer/skins` (gewinnt bei gleichem Namen; der bisherige
  Ordner bleibt Suchort); „Skin installieren“ und `.aimppack` schreiben dorthin.
  Podcast-Folgen und Caches bleiben, wo sie waren.
- **Speicherung (H5d)**, `make bench` Fall `bench_d_storage` (vorher JSON → nachher
  Datenbank; Rechner teils unter Last):

  | Messung | 50 000 Titel | 200 000 Titel |
  |---|---|---|
  | Bibliothek laden (Start) | 203 → 162 ms | 848 → 738 ms |
  | Speicher nach Laden | 35 → 20 MiB | 72 → 69 MiB |
  | Suche, wenige Treffer | 6,5 → 0,9 ms | 28 → 1,6 ms |
  | Suche, 1 % / alle | 9,9 / 10,5 → 10,3 / 12,9 ms | 37 / 43 → 39 / 51 ms |
  | Gruppieren (längste) | 6,5 → 6,6 ms | 26 → 40 ms |
  | Eine Änderung speichern | 50 → 23 ms | 213 → 18 ms |
  | Bibliothek ganz speichern | 66 → 950 ms | 211 → 4120 ms |
  | Datei | 16 → 33 MiB | 64 → 134 MiB |
  | Sitzung (50 000 Einträge) laden | 44 → 51 ms | |
  | Sitzung: Änderung speichern | 32 → 31 ms | |

- **Speicherung (H5e)**, `make bench` Fall `bench_d_storage` (H5d → H5e): Schema 2 ohne die
  ungenutzten Nebenindizes, Suchindex nur mit Trigramm-Mengen (`detail='none'`, Abfrage je
  Trigramm), Index beim ganzen Speichern im Speicher gesammelt, Seiten 16 KiB, Migration in
  einer Transaktion, ganzes Speichern ohne Kopie der Titel, geteilte Werte schon beim Lesen;
  Gruppieren ohne Nachschlagen, solange der Schlüssel gleich bleibt (Rückfrage 484):

  | Messung | 50 000 Titel | 200 000 Titel |
  |---|---|---|
  | Bibliothek ganz speichern | 950 → 530 ms | 4120 → 2090 ms |
  | Datei | 33 → 18 MiB | 134 → 74 MiB |
  | Übernahme `library.json`: bereit / fertig | 226 / 685 ms (vorher 2 s vor dem Fenster) | 1030 / 3135 ms (vorher 6 s) |
  | Bibliothek laden (Start) | 162 → 146 ms | 738 → 665 ms |
  | Suche, wenige Treffer | 0,9 → 1,5 ms | 1,6 → 4,7 ms |
  | Suche, 1 % / alle | 10,3 / 12,9 → 7,5 / 9,8 ms | 39 / 51 → 28 / 44 ms |
  | Gruppieren (längste) | 6,6 → 3,5 ms | 40 → 22–27 ms |
  | Eine Änderung speichern | 23 → 23 ms | 18 → 24 ms |

  Richtwert ganz speichern (0,4 s / 1,6 s) nicht erreicht, siehe Rückfrage 481.
- **Start großer ACS4-Skins (H5d):** Layouts je Ladevorgang nur einmal gelesen, Bilder des
  ersten Bildes parallel entpackt; eigenes Muster (`bench_c_acs4_layouts`) 352 → 286 ms, mit
  150 Gruppen 864 → 633 ms (479).

### Behoben

- BUG-046: ID3 in HLS-Segmenten mit ungültigem erweitertem Kopf beendete den Radio-Thread.
- BUG-047: M3U mit `#EXTINF:inf` oder riesiger Dauer ließ das Laden abstürzen.
- BUG-048: CUE mit riesiger Minutenzahl ließ das Laden abstürzen.
- BUG-049: DSDIFF mit riesiger Chunk-Länge ließ Tag-Leser und Dekoder abstürzen.
- BUG-050: Bindungsausdruck mit tausenden Klammern: Stapelüberlauf beim Laden des Skins.
- BUG-051 (lofty 0.26.0, umgangen): DSF mit riesiger Größenangabe; Fehlerbericht vorbereitet.
- BUG-052 (symphonia 0.6.1, umgangen): AIFF mit absurder Kanalzahl, beschädigtes FLAC in MKA;
  Dekoder jetzt selbst abgeschottet; Fehlerbericht vorbereitet.
- BUG-053 (abgesichert, Ursache nicht reproduziert): `make ci` – alle Oberflächentests nach
  einem Zeitpunkt mit „Connection refused“ zum Xvfb.
- BUG-054 (Tests): zwei Oberflächen-Unit-Tests prüften den Zustand der Wiedergabe, bevor der
  Wiedergabe-Faden ihn gemeldet hatte, und waren in `make ci` zeitweise rot.

### Bekannte Grenzen

- **DSD als DoP:** nur, wenn das Ausgabegerät schon in der DoP-Rate (DSD-Rate/16) mit 32 Bit
  Ganzzahl läuft. JamPlayer schaltet das Gerät nicht je Titel um; das bleibt in 0.10.0 so
  (Antwort 447). Sonst wird DSD wie bisher als PCM ausgegeben. „DSD +6 dB“ begrenzt weich je
  Sample, ohne Vorschau (Rückfrage 430).
- **Datenbank:** Die Bibliothek bleibt ganz im Speicher, die Datenbank ist Ablage und
  Suchindex („nur sichtbare Zeilen im Speicher“ folgt nach 0.10.0, Antwort 473). Ganz
  gespeichert wird nur bei der Übernahme und beim ersten Einlesen, im Hintergrund: etwa 0,5 s
  bei 50 000 und 2 s bei 200 000 Titeln (Antwort 481). `settings.json`,
  `smart-playlists.json` und die Scrobbling-Dateien bleiben JSON. 0.9.0 liest die Datenbank
  nicht (die alten Dateien bleiben aber liegen). Eine eigene JSON-Sitzung
  (`--session x.json`) hält die Bibliothek weiter in `library/library.json` daneben.
- **Rückgängig/Wiederholen** nur in der Playlist und nicht über einen Neustart; je Playlist bis
  zu 50 Schritte bzw. 64 MiB (Rückfrage 442).
- **ACS4:** Fensterbefehle `<Formular>.Visible`/`.Pin` und `TrayControl.PinChildren` nach
  eigener Deutung, vom Spec-Team noch nicht bestätigt (476, 477 [UNBESTÄTIGT]). Deaktivierte
  Einträge: Strg+Leertaste (Leertaste bleibt Abspielen/Pause, 478). Skin-Pakete mit Plugins
  werden abgelehnt (472).
- **Ganze Datei im Speicher (F2/F3):** WavPack, TTA, Monkey's Audio, Musepack SV7 sowie
  AC-3/E-AC-3/DTS als Rohstrom werden beim Öffnen ganz in den Speicher gelesen und lassen sich
  nicht als Netzstrom abspielen (Rückfragen 379, 388).
- **Nicht abspielbar:** WMA (Rückfrage 387), HE-AAC/AAC+ (symphonia kann nur AAC-LC),
  Soundtracker-MODs mit 15 Samples, SF3-SoundFonts.
- **DTS, AC-3:** DTS nur Kern ohne HD-Erweiterungen; AC-3/DTS ohne Gapless-Angaben.
- **Spulen:** Tracker-Module nur zeilengenau; bei MIDI fehlen Noten, die vor der
  Sprungstelle angeschlagen wurden.
- **Tags:** DSDIFF, Module und MIDI nur lesbar (DSF schreibbar); AC-3/E-AC-3/DTS-Rohströme
  nur lesen (Antwort 390).
- **Konverter:** Ogg Vorbis, MP3 und Opus brauchen die externen Programme; AAC ist kein Ziel;
  Monkey's Audio nur mit `mac`. Eingebauter WavPack-Encoder etwa 20-fache Echtzeit, FLAC etwa
  ein Viertel so schnell wie `flac`.
- **Podcast-Suche** nur über Apple Podcasts (höchstens 20 Anfragen je Minute); Kurzinfos nur
  in den Skin-Fenstern.
- **Fremd-Crates:** zwei Überläufe in lofty 0.26.0 und symphonia 0.6.1 sind abgeschottet
  (BUG-051, BUG-052), die Fehlerberichte vorbereitet, aber nicht gesendet.
- **Weiter gültig aus 0.8.0 und 0.7.0:** siehe dort (Skin-Editor öffnet kein ACS2/ACS3 A, speichert
  immer als `.acs5`, Skript-Kommentare gehen verloren; HLS ohne LATM-AAC/`SAMPLE-AES`;
  Last.fm/Libre.fm ungetestet gegen die echten Dienste; Ziehen aus der Musikbibliothek nur unter
  X11; winit 0.31.0-beta.5; Wecker nur bei laufendem JamPlayer).

## 0.9.0 – Testversion „Formate“ (2026-12-24)

**Hinweis zu älteren Versionen:** Den Paketen 0.5.0–0.8.0 fehlten die Lizenzhinweise der MIT/BSD/Apache/ISC/Zlib-Bibliotheken; ab 0.9.0 vollständig enthalten. Die alten GitHub-Releases erhalten einen Hinweis und die Lizenzdatei als Anhang.

Schwerpunkt: Formate (F1–F7) – Player und Skin-Editor als getrennte Pakete, neue verlustfreie
und verlustbehaftete Formate, DSD, Tracker-Module und MIDI, eingebaute Encoder im Konverter;
dazu die Fehlerbehebungen aus der Testversion 0.8.0 (Playlist, Titelleiste, Musikbibliothek,
Skin-Editor), Playlist „Podcasts“ mit Podcast-Suche, eigene Aktionsnamen, Kurzinfos und das
Playlist-Menü „Weiteres“ (F6a–F6c).

### Neu

- **Getrennte Pakete (F1), eigenes Editor-Symbol und schnellere CI (F5b):** Player und
  Skin-Editor als eigene .deb und AppImages, der Editor mit eigenem Symbol; `make ci` etwa
  100 s statt 750 s (Details unter „Geändert“).
- **Verlustfreie Formate (F2):** WavPack (`.wv`; Hybrid mit `.wvc` daneben verlustfrei, ohne
  `.wvc` die verlustbehaftete Fassung), TTA (`.tta`, 16/24 Bit, seit F6c auch 8 Bit) und Monkey's Audio (`.ape`,
  alle Kompressionsstufen) spielen bitgleich, mit sample-genauem Spulen und lückenlosen
  Übergängen; 8/16/24/32 Bit, bei WavPack auch Gleitkomma, Mehrkanal mit
  Lautsprecherbelegung. Dekoder: `oxideav-wavpack`, `oxideav-tta`, `oxideav-ape` (reines Rust,
  MIT). Tags: APEv2 lesen und schreiben (Dateiinfo, Bibliothek, Konverter) samt Titelbild
  `Cover Art (Front)`; ID3v1 am Dateiende als Rückfall gelesen und beim Speichern
  mitgeschrieben. Die drei Formate zählen beim Ordner-Durchsuchen und in der Bibliothek,
  der Konverter nimmt sie als Quelle (Rückfragen 376–382).
- **Verlustbehaftete Formate (F3):** Musepack SV8 (`.mpc`, gestreamt, lückenlos, mit
  APEv2-Tags, Titelbild und ReplayGain aus Tag oder Kopf), AC-3 und E-AC-3 (`.ac3`,
  `.eac3`/`.ec3`) und der DTS-Kern (`.dts`, auch DTS in WAV mit 14/16-Bit-Wörtern), die drei
  letzten auch als Spur in MKA/MKV/MP4; Mehrkanal (5.1) mit Lautsprecherbelegung, Spulen,
  Dauer, Bitrate und Dateiinfo aus den Rahmenköpfen. Dekoder: `musepack-rs` (BSD-3),
  `oxideav-ac3`, `oxideav-dts` (MIT), reines Rust. Die Formate zählen beim
  Ordner-Durchsuchen, in der Bibliothek und als Konverter-Quelle. Musepack SV7 wird nicht
  abgespielt: vorher mit `mpc2sv8` (musepack-tools) verlustfrei nach SV8 umwandeln
  (Rückfragen 383–390).
- **Opus (F3/F4):** Ogg Opus spielt mit `symphonia-opus` (reines Rust, MPL-2.0): lückenlos
  (Pre-Skip, Endkürzung), Mehrkanal in Lautsprecherreihenfolge, Spulen, Titelbild
  (`METADATA_BLOCK_PICTURE`), R128-Gain als ReplayGain-Ersatz. `.opus` zählt beim
  Ordner-Durchsuchen, in der Bibliothek, im Dateidialog und als Konverter-Quelle. Die
  Lizenzhinweise der MPL-2.0-Bibliotheken (symphonia, symphonia-opus) liegen im Paket unter
  `/usr/share/doc/jamplayer/` (`THIRD-PARTY`, `MPL-2.0`; Entscheidung 386, Rückfrage 398).
- **DSD (F4):** DSF und DSDIFF (`.dsf`, `.dff`, DSD64 bis DSD512) werden in PCM gewandelt –
  eigener linearphasiger Tiefpass mit Dezimation auf 88,2 kHz (Vorgabe) oder 176,4 kHz
  (Einstellungen → Wiedergabe → „DSD → PCM“), sample-genaues Spulen, Mehrkanal mit
  Lautsprecherbelegung. Pegel nach der −6-dB-Konvention: der SACD-Referenzpegel (50 %
  Modulation) erscheint mit −6 dBFS, nichts wird angehoben. Tags aus ID3v2 (DSF, DSDIFF) bzw.
  `DIIN` (DSDIFF), Dateiinfo mit DSD-Rate (Rückfragen 391–393, 397).
- **Tracker-Module (F4):** MOD, S3M, XM und IT spielen über `xmrsplayer` (reines Rust, MIT);
  Dauer bis zur ersten Wiederholung des Liedes, Spulen auf Zeilenanfang, Liedtitel als Titel,
  Instrumentennamen als Kommentar (Rückfrage 394).
- **MIDI (F4):** `.mid`, `.midi`, `.kar`, `.rmi` mit einer SoundFont (SF2), die in den
  Einstellungen unter „Wiedergabe“ gewählt wird; Synthesizer `rustysynth` (reines Rust,
  MIT), eigener Sequenzer mit Tempokarte. Ohne SoundFont erscheint eine Meldung, Dateiinfo und
  Bibliothek (Titel, Dauer) gehen trotzdem. Es wird keine SoundFont mitgeliefert
  (Rückfragen 395, 396).
- **Konverter mit eingebauten Encodern (F5):** WAV, AIFF, FLAC und WavPack (verlustfrei)
  schreibt JamPlayer selbst (reines Rust: eigene WAV/AIFF-Schreiber, `flac-codec`,
  `oxideav-wavpack`) – das ist die Vorgabe, ein externes Programm ist dafür nicht mehr nötig.
  Externe Encoder bleiben je Format wählbar (Zeile „Format“, rechts „eingebaut“/„extern“):
  `flac`, `wavpack`, `mac` (Monkey's Audio, neu als Ziel), `oggenc`, `lame`, `opusenc`.
  Neue Einstellungen: Bit-Tiefe (WAV/AIFF 16/24; FLAC, WavPack, Monkey's Audio auch „wie die
  Quelle“), Dither (TPDF, Vorgabe an, nur wenn Auflösung verloren geht), Abtastrate auch
  88,2 und 96 kHz; WavPack-Stufen schnell bis sehr hoch. Tags, Titelbild, mehrere Aufträge,
  Fortschritt und Abbruch wie bisher. DSD, Tracker-Module und MIDI (mit SoundFont) lassen
  sich ebenfalls umwandeln (Rückfragen 399–404).
- **Dateidialog-Filter:** „Dateien hinzufügen/öffnen“ zeigen „Audiodateien und Playlists“
  (alle bekannten Endungen), seit F6c je Formatgruppe einen Filter, „Playlists“ und „Alle
  Dateien“ (Portal, zenity, kdialog).
- `jamplayer --help` nennt die unterstützten Formate.
- **Playlist-Menü „Weiteres“ (F6c):** der Knopf mit drei Punkten (`pmMisc`) öffnet über dem
  Knopf: Laufenden Titel zeigen, Tags neu lesen (alle/markierte), Titelliste als Textdatei
  speichern, Rückgängig/Wiederholen (ausgegraut), Neue Dateien suchen, Fehlende Dateien
  suchen…, Alle markieren, Alle verfügbaren markieren, Markierung aufheben (Rückfragen
  421–423).
- **Podcasts in eigener Playlist (F6c):** Playlist „Podcasts“, je Podcast eine Gruppe
  (Titel als Album, Autor als Interpret); nur ungehörte Folgen, gehörte gehen beim nächsten
  Abgleich; neue Folgen landen beim Aktualisieren in ihrer Gruppe. Radio-Einträge bleiben
  unberührt (Rückfrage 424).
- **Podcast-Suche (F6c):** „Podcast abonnieren“ sucht über die iTunes Search API (Apple
  Podcasts): Bild, Titel, Autor, Genre, „Abonnieren“, Link zur Podcast-Seite; Land aus der
  Sprache, einstellbar; höchstens 20 Anfragen je Minute, Ergebnisse eine Stunde
  zwischengespeichert. Die Feed-Adresse lässt sich im selben Dialog eingeben (Rückfrage 428).
- **Eigene Aktionsnamen (F6c):** Tabelle der Skin-Aktionen mit eigenen Namen
  (`docs/spec/eigene-aktionsnamen.md`, `jamplayer --action-names`); Meldungen nennen nur noch
  eigene Namen (Rückfrage 427).
- **Kurzinfos (F6c):** Knöpfe zeigen nach kurzem Verweilen den `Hint` des Skins, sonst die
  Bezeichnung ihrer Aktion (Hauptfenster, abgelöste Playlist, Bibliothek); abschaltbar unter
  „Oberfläche“ (Rückfragen 425, 426).
- **Formate (F6c):** TTA mit 8 Bit (eigene Dekodierung); Einstellung „DSD +6 dB (mit
  Begrenzer)“, Vorgabe aus; ohne gewählte SoundFont wird `/usr/share/sounds/sf2/` durchsucht
  (das .deb schlägt `fluid-soundfont-gm` vor); Tags von DSF schreibbar (ID3v2) (Rückfragen
  430–433).

### Geändert

- **Pakete getrennt (F1):** Player und Skin-Editor sind eigene Pakete – `jamplayer` und
  `jamplayer-skin-editor` (.deb, zusammen installierbar; der Player schlägt den Editor vor,
  der Editor hängt nicht vom Player ab) sowie `JamPlayer-<v>-x86_64.AppImage` (nur Player) und
  `JamSkinEditor-<v>-x86_64.AppImage` (nur Editor, eigene Desktop-Datei und Metainfo
  `io.github.blacki73.JamPlayer.SkinEditor`, Schriften enthalten). Das Player-AppImage kennt
  `--skin-editor` nicht mehr.
- Mindestversion von Rust (MSRV) 1.95 (wegen der neuen Dekoder).
- `.deb`: `flac` ist nicht mehr empfohlen, sondern wie `wavpack` nur vorgeschlagen
  (Suggests), weil der Konverter FLAC und WavPack selbst schreibt.
- AC-3/E-AC-3/DTS-Rohströme: vorhandene Tags (ID3v2 am Anfang, APEv2/ID3v1 am Ende) werden
  gelesen, nie geschrieben (Antwort 390).
- **Eigenes Symbol für den Skin-Editor (F5b):** Desktop-Datei, .deb, AppImage und das
  Fensterbild des Editors zeigen das Editor-Symbol des Projektinhabers (SVG und PNG 32–256
  unter der App-ID `io.github.blacki73.JamPlayer.SkinEditor`). Das Editorfenster meldet als
  WM_CLASS `jam-skin-editor` / `io.github.blacki73.JamPlayer.SkinEditor` und unter Wayland die
  App-ID des Editors; `StartupWMClass` der Desktop-Datei passt dazu (Rückfragen 375, 405).
- **Schnellere CI (F5b):** `make ci` baut einmal und lässt die Teststufen gleichzeitig laufen
  (Oberflächentests in drei Teilen, je eigener Bildschirm und Session-Bus, Protokolle je
  Stufe); Abhängigkeiten auch im Entwicklungsbau optimiert, Unit-Tests mit so vielen Threads
  wie Kerne. Auf der Entwicklungsmaschine etwa 100 s statt 750 s (Rückfragen 406–408, BUG-044, BUILD.md).
- **Aktionen der Skins (F6a):** Viele Katalog-Aktionen sind jetzt angebunden, u. a.
  Einstellungen (`acOptions`), Minimieren (`<Formular>.Minimize`), „Immer im Vordergrund“ und
  Musikbibliothek als Umschalter mit Zustand am Knopf, Entfernen-, Sortier- und
  Playlist-Aktionen, Schnellsuche und erweiterte Suche, Lesezeichen, Bewertung des laufenden
  Titels. Meldungen über nicht unterstützte Aktionen und Menüs nennen eigene Namen
  (`JAMPMainForm.…` statt `AIMPMainForm.…`); auch unbekannte Knopfmenüs werden gemeldet
  (Rückfragen 409–415).

### Behoben

- **Playlist (F6a):** Bildlaufleiste erscheint auch, wenn der Skin sie an `Playlist` bzw. den
  alten Pin `Scrolling` bindet (BUG-026). Knopfmenüs „Entfernen“, „Playlist verwalten“,
  „Schnelleinstellungen“, „Werkzeuge“, Gruppierungsvorlagen und Lesezeichen
  (BUG-027, BUG-033). Sortieren nach Album und nach Ordner (BUG-028). Beim Ziehen eine
  Einfügelinie und die Anzahl neben der Maus; Alben (Gruppenköpfe) lassen sich ziehen
  (BUG-031). Strg+C/X/V kopieren bzw. verschieben Titel zwischen Playlists (auch als
  Dateiliste für andere Programme), Ziehen auf eine Registerkarte verschiebt, mit Strg kopiert
  (BUG-032).
- **Eingabefelder (F6a):** Markierter Text ist im Suchfeld zu sehen (Skin-Farben
  `SelectionColor`/`SelectionTextColor`, sonst Blau mit weißer Schrift) und in den eigenen
  Dialogen kontrastreich (BUG-030). Schreibmarke und Markierung sitzen in Umbenennen,
  Adresse, Dateiinfo und intelligenter Playlist genau am Text; Löschen trifft die markierten
  Zeichen (BUG-034).
- **Hauptfenster (F6a):** Titelleisten-Knöpfe Einstellungen, Minimieren und „Immer im
  Vordergrund“ (BUG-036), Bibliotheksknopf (BUG-037), `acSearchQuick`/`acSearchAdvanced`
  (BUG-029).
- **Musikbibliothek (F6b):** Fenster frei in der Größe änderbar (BUG-038). Die
  Gruppierungsauswahl öffnet ihre Liste (BUG-039). Bildlaufleisten der Titelliste in beide
  Richtungen, auch die des Skins (BUG-040). Der Buchstabenindex zeigt ohne Gruppierung die
  Anfangsbuchstaben der Interpreten (BUG-041). Kein Ruckeln der Visualisierung mehr bei offener
  Bibliothek: der Inhalt wird nicht mehr bei jedem Takt kopiert und neu gezeichnet (BUG-042).
- **Skin-Editor (F6b):** Rückmeldung unter der Maus in Listen, Knöpfen und Vorschau (Rahmen um
  das Element); Doppelklick auf ein Bild bzw. Skript öffnet den Textur- bzw. Skript-Editor
  (BUG-043).
- **Bedienung (F6b):** Escape schließt die eigenen Dialoge auch ohne Fenstermanager (der
  Dialog bekommt die Tastatur selbst). Strg+V fügt nach dem fokussierten Titel ein. Ein
  gesperrter Knopf bzw. ein Knopf ohne Aktion meldet sich auf stderr.
- **Radio/HLS (F6c):** Der Stream-Titel wechselt, wenn der neue Abschnitt hörbar wird, nicht
  schon beim Laden (BUG-045).
- **CI (F5b):** `make ci` baute in jedem Lauf Teile neu (BUG-044).
- Kein Fehler: Das Pandemic-Hauptfenster lässt sich nur in der Höhe ändern – die Breite gibt
  der Skin vor, wie in der Referenz (BUG-035).

### Bekannte Grenzen

- **Ganze Datei im Speicher (F2/F3):** WavPack, TTA, Monkey's Audio sowie AC-3/E-AC-3/DTS
  als Rohstrom werden beim Öffnen ganz in den Speicher gelesen und lassen sich nicht als
  Netzstrom abspielen (Rückfragen 379, 388).
- **Nicht abspielbar:** Musepack SV7 (vorher mit `mpc2sv8` verlustfrei nach SV8 umwandeln),
  Monkey's Audio mit Gleitkomma, DSDIFF mit DST-Kompression (nur erkannt), WMA (Rückfrage
  387), HE-AAC/AAC+ (symphonia kann nur AAC-LC), Soundtracker-MODs mit 15 Samples (ohne
  Kennung, werden nicht erkannt), SF3-SoundFonts.
- **DSD:** kein DoP (DSD an den DAC), immer Wandlung in PCM (Rückfrage 393). „DSD +6 dB“
  begrenzt weich je Sample, ohne Vorschau (Rückfrage 430).
- **DTS, AC-3:** DTS nur Kern ohne HD-Erweiterungen; AC-3/DTS ohne Gapless-Angaben (die
  Kodierverzögerung von 256 bzw. 512 Samples bleibt als kurze Stille am Anfang).
- **Spulen:** Tracker-Module nur zeilengenau; bei MIDI fehlen Noten, die vor der
  Sprungstelle angeschlagen wurden.
- **Tags:** DSDIFF, Module und MIDI nur lesbar (DSF schreibbar); AC-3/E-AC-3/DTS-Rohströme
  nur lesen (Antwort 390).
- **Konverter (F5):** Ogg Vorbis, MP3 und Opus brauchen weiter die externen Programme; AAC ist
  kein Ziel (Rückfragen 400–403); Monkey's Audio nur mit `mac` (kein Debian-Paket).
  **Tempo der eingebauten Encoder:** WavPack etwa 20-fache statt 260-fache Echtzeit von
  `wavpack` bei „normal“, FLAC etwa ein Viertel so schnell wie `flac` bei gleicher Größe.
- **Playlist:** Rückgängig/Wiederholen im Menü „Weiteres“ ist ausgegraut – es gibt noch keinen
  Verlauf (Rückfrage 422, vorgemerkt).
- **Podcast-Suche** nur über Apple Podcasts (iTunes Search API), höchstens 20 Anfragen je
  Minute; Kurzinfos nur in den Skin-Fenstern, nicht in den eigenen Dialogen (Rückfrage 426).
- **Weiter gültig aus 0.8.0:** Skin-Editor öffnet kein ACS2/ACS3 A, speichert immer als
  `.acs5`; Skript-Kommentare gehen beim Speichern verloren, nicht abbildbare Konstrukte lehnt
  der Parser ab; Schriften nur TrueType; Wertebereiche nur teilweise geprüft; Vorgaben teils
  „unbekannt“/`[OCR?]`; Lage nach Ziehen in der Vorschau als Vorschlag zurückgerechnet.
- **Weiter gültig aus 0.7.0:** AAC in Strömen ungetestet mit echtem AAC; HLS ohne
  LATM-AAC/`SAMPLE-AES` und ohne Anpassung der Variante; Last.fm/Libre.fm ungetestet gegen die
  echten Dienste; Scrobbling-Zugangsdaten in einer 0600-Datei; keine Aufnahme von
  WAV/FLAC-Sendern, abgebrochene Neukodierung bleibt als `….part`; Ziehen aus der
  Musikbibliothek nur unter X11; angedockte Musikbibliothek nicht bedienbar; winit
  0.31.0-beta.5; Wecker nur bei laufendem JamPlayer; Podcast-Spulen ohne `Range` liest vor
  (Details in den Abschnitten 0.8.0 und 0.7.0).

## 0.8.0 – Testversion (2026-12-23)

Schwerpunkt: Editor – der Skin-Editor `jam-skin-editor` (Z1–Z6) als eigenes Programm im .deb
und im AppImage (`--skin-editor`). Der Player selbst ist gegenüber 0.7.0 bis auf die
Fehlerbehebungen unverändert.

### Neu

- **Skin-Editor: schreibgeschützter Inspektor (Z1):** `jam-skin-editor [DATEI]` (im AppImage
  `--skin-editor`) öffnet Skins (ACS5, ACS4, ACS3 B) per Befehlszeile, „Öffnen …“ (Strg+O,
  Dateiauswahl über das Portal) oder Ablegen. Strukturbaum aller Formulare und Elemente mit
  Filter nach Name oder Klasse, Auf-/Zuklappen und Tastaturbedienung; Inspektor mit
  Eigenschaften und Ereignissen (Typ, Wert, Vorgabe aus der Spec, abweichende Werte
  hervorgehoben, unbekannte Vorgaben als „unbekannt“, `[OCR?]` gekennzeichnet);
  Ressourcen-Liste (Bilder, Schriften, Skripte) mit Vorschau und „wird verwendet von“;
  Vorschau des gewählten Formulars mit der Engine im Ruhezustand, Klick wählt das Element im
  Baum und umgekehrt. Deutsch/Englisch. Es wird nichts verändert oder gespeichert.

- **Skin-Editor: Bearbeiten (Z2):** Eigenschaften im Inspektor ändern mit Editor je Typ
  (Zahl, Bool, Aufzählung, Farbe mit Hex und Palette, Text, Rechteck/Abstände/Punkt, Schrift,
  Ressourcen-Verweis mit Vorschau, „Auf Vorgabe zurücksetzen“); ungültige Eingaben werden
  abgelehnt und begründet. Elemente anlegen (Klasse aus der Spec), löschen, duplizieren,
  umbenennen (eindeutig, Bindungen nachgezogen), verschieben per Tastatur und Ziehen;
  Formulare anlegen und löschen. Unbegrenztes Rückgängig/Wiederholen (Strg+Z, Strg+Y,
  Strg+Umschalt+Z), Menü „Bearbeiten“ mit Schrittname, Eingaben in ein Feld als ein Schritt,
  „*“ im Titel und Rückfrage vor Schließen/Öffnen. Vorschau aktualisiert sofort. Speichern
  (Strg+S) und „Speichern unter …“ als ACS5 über Temp-Datei; ACS4/ACS3 werden als neue
  `.acs5` gespeichert.
- **Skin-Editor: Ressourcen (Z3):** Menü „Ressourcen“: Bilder (PNG, JPEG, BMP, auch mit
  Alpha), TrueType-Schriften und Skripte importieren (Strg+I, Ablegen, mehrere Dateien; bei
  vergebenem Namen Ersetzen/Umbenennen/Überspringen), Inhalt ersetzen (Vorschau aktualisiert),
  exportieren als PNG oder im Originalformat, alle in einen Ordner; umbenennen mit
  Nachziehen aller Verweise und Liste der geänderten Stellen; löschen mit Warnung
  („wird verwendet von“); „Ungenutzte finden“ (möglicherweise von der Engine geladene
  Ressourcen werden nicht angeboten); Filter „Ungenutzt“; Sprünge zwischen Ressourcen und
  Elementen. Alles mit Rückgängig/Wiederholen.
- **Gemeinsame Zeichenhilfen `jam-ui`:** Player-Dialoge und Skin-Editor zeichnen mit
  derselben Bibliothek (Player sichtbar unverändert).
- **Skin-Editor: Textur-Editor (Z4):** Enter bzw. Strg+T auf einem Bild öffnet es in der
  Vorschau: Zoom 1–16× mit Pixelraster ab 4×, Schachbrett unter Transparenz, Einzelbilder
  (Anzahl, Anordnung, Vorschau je Einzelbild, Abspielen mit dem Takt eines Animators),
  9-Slice-Ränder als ziehbare Linien oder Zahlen, Kachelbereiche, Inhaltsversatz,
  Stretch-Modus; Vorschau in mehreren Zielgrößen mit der Zeichenroutine der Engine.
  DPI-Varianten 96/120/144/192: vorhandene zeigen und umschalten, fehlende melden und
  importieren (Bildbeschreibung wird gepflegt), Export über das Ressourcen-Menü. Pipette
  (Farbe und Lage) und Maße eines aufgezogenen Bereichs. Alles mit Rückgängig/Wiederholen,
  sichtbar im Inspektor, gespeichert wie in Z2.
- **Skin-Editor: Skript-Editor und Bindungen (Z5):** Enter bzw. Strg+T auf einem Skript
  öffnet es als lesbaren Pascal-Quelltext (Rückwandlung des Syntaxbaums) mit
  Zeilennummern, Syntaxhervorhebung (Schlüsselwörter, Zeichenketten, Zahlen, Kommentare),
  Einrücken mit Tab/Umschalt+Tab, Suchen (Strg+F) und laufender Prüfung: Fehler mit Zeile,
  Spalte und Meldung, Strg+G springt hin. Übersetzbarer Text ändert sofort den Syntaxbaum
  (FSXMLBIN), Eingaben sind Schritte im Verlauf; Speichern mit Fehlern nur nach Rückfrage
  (dann der zuletzt gültige Baum). Kommentare gehen beim Speichern verloren (Hinweis).
  Skript-Quelltext (`.pas`, `.script`) lässt sich importieren. Ereignisse wählen Handler aus
  den Skripten; „Handler anlegen“ (Strg+H) erzeugt ein Gerüst bzw. das Formularskript.
  Bindungen sind im Inspektor bearbeitbar (Ziel-Pin, Quelle, Quell-Pin, Ausdruck mit
  Prüfung, Textformat; anlegen, ändern, löschen), die Vorschau folgt. Beim Umbenennen eines
  Elements werden Fundstellen in Skripten zur Änderung angeboten.
- **Skin-Editor: Kopieren/Klonen, neuer Skin, Bearbeiten in der Vorschau (Z6):**
  Ausschneiden, Kopieren, Einfügen (Strg+X/C/V) von Elementen samt Teilbaum, Bindungen,
  Skripten und Ressourcen – auch zwischen Formularen, Fenstern und Skins (Zwischenablage als
  Text-XML mit eigenem Typ). Namen werden eindeutig gemacht, Bindungen und `FindObject` in
  mitkopierten Skripten auf die neuen Namen umgestellt, Verweise nach außen bleiben; fehlende
  Ressourcen werden mitkopiert, bei Namenskonflikt umbenannt. „Formular klonen“ mit allen
  Elementen und Skripten. „Neuer Skin“ (Strg+N) aus eigener Vorlage: Hauptfenster mit
  Titelleiste, Wiedergabeknöpfen, Zeit, Titel, Lautstärke und Playlist; der Player lädt und
  bedient ihn. In der Vorschau: Elemente mit der Maus verschieben und an Griffen in der Größe
  ändern, Pfeiltasten (1 px, Umschalt 10 px), Ausrichtungshilfen an Kanten und Mitten,
  abschaltbares Raster (Strg+G), Mehrfachauswahl (Strg+Klick, Rahmen), Menü „Anordnen“
  (ausrichten, gleichmäßig verteilen). Lage wird in `PlaceInfo` bzw. `AlignmentMargins`
  zurückgerechnet; alles mit Rückgängig, ein Ziehen ist ein Schritt.

### Behoben

- **BUG-024:** Textbreiten in Editor und Player-Dialogen waren etwas größer als der
  gezeichnete Text (Schreibmarke stand rechts daneben); Verweise im Inspektor des Skin-Editors
  sind wieder unterstrichen.
- **BUG-025:** Die MPRIS-Kennung eines Radiotitels konnte unter Last zum vorigen Titel
  gehören (Zustand wurde zweimal gelesen).

### Bekannte Grenzen

- **Formate:** ACS2 und ACS3 Variante A lassen sich im Editor nicht öffnen (nur teilweise
  umwandelbar, Rückfrage 336). ACS4 und ACS3 B werden umgewandelt und als neue
  `.acs5` gespeichert, nie im alten Format.
- **Skripte:** Kommentare und eigene Formatierung gehen beim Speichern verloren (gespeichert
  wird der Syntaxbaum). Was der Baum nicht abbildet, lehnt der Parser mit Meldung ab: globale
  `var`, lokale `const`, `try … except`, Feld-Literale `[a, b]`; Indizes `a[i]` werden wie
  Aufrufe gelesen und als `a(i)` ausgegeben, Parametermodifikatoren `const`/`out` entfallen.
- **Schriften:** Import nur von TrueType-Schriften (`.ttf`).
- **Wertebereiche** sind nur teilweise bekannt: Viele Zahlen werden nur auf ihren Typ, nicht
  auf einen gültigen Bereich geprüft.
- **Vorgaben** sind teils „unbekannt“ oder als `[OCR?]` (aus gescannter Dokumentation, nicht
  gesichert) gekennzeichnet.
- **Vorschau-Bearbeitung:** Lage und Größe nach Ziehen werden als Vorschlag in `PlaceInfo`
  (Ränder für die aktuelle Größe des Elternobjekts, Verankerung bleibt) bzw.
  `AlignmentMargins` zurückgerechnet – bei anderer Fenstergröße im Inspektor prüfen. Die Größe
  von Hintergrundobjekten (`Alignment`) lässt sich nicht mit der Maus ändern, das Formular
  selbst wird nicht verschoben.
- **Weiter gültig aus 0.7.0:** HE-AAC/AAC+ und Opus nicht abspielbar, AAC in Strömen und
  Last.fm/Libre.fm ungetestet gegen echte Dienste, HLS ohne LATM-AAC/`SAMPLE-AES`,
  Scrobbling-Zugangsdaten in einer 0600-Datei, keine Aufnahme von WAV/FLAC-Sendern, Ziehen aus
  der Musikbibliothek nur unter X11, angedockte Musikbibliothek nicht bedienbar, winit
  0.31.0-beta.5, Wecker nur bei laufendem JamPlayer, Podcast-Spulen ohne `Range` (Details im
  Abschnitt 0.7.0).

## 0.7.0 – Testversion (2026-12-22)

Schwerpunkt: Netz – Internetradio (Y1), HLS (Y2), Aufnahme (Y3), Radio-Browser (Y3b),
Scrobbling (Y4), Podcasts (Y5) und Nachbesserungen (Y6). Netzfunktionen brauchen Internet;
alle Tests laufen ohne (nur gegen eigene Server auf 127.0.0.1).

### Neu

- **Internetradio (Y1):** `http://`- und `https://`-Adressen spielen als Radio (Icecast,
  Shoutcast v1 mit `ICY 200 OK`), auch aus M3U/M3U8/PLS/XSPF/`.aimppl4` und von der
  Befehlszeile. Eine Adresse, die auf eine PLS-, M3U- oder XSPF-Datei zeigt, wird aufgelöst.
  „Adresse öffnen …“ im Hauptmenü (Strg+U) hängt die Adresse an die Playlist und spielt sie.
  Der laufende Titel aus den ICY-Metadaten erscheint im Hauptfenster, in der Playlist, im
  Tooltip des Infobereichs und über MPRIS (ohne Titelwechsel), dazu Sendername, Genre und
  Bitrate. Ringpuffer von 5 s (`radio_buffer_secs` in `settings.json`), Füllstand im Tooltip.
  Nach einem Abbruch verbindet JamPlayer bis zu fünfmal neu (wachsende Wartezeit). Formate
  MP3, AAC-LC (ADTS), Ogg Vorbis, FLAC (nativ und in Ogg). Radio hat keine Länge; Spulen ist
  ohne Wirkung. HTTPS prüft die Zertifikate gegen den Speicher des Systems
  (`ca-certificates`).
- **HLS-Radio (Y2):** `.m3u8`-Sender (HTTP Live Streaming) spielen live: Master-Playlist mit
  Wahl der Variante (die höchste bis `radio_max_kbps` in `settings.json`, Vorgabe ohne
  Grenze), Neuladen der Playlist, Segmente als MPEG-TS (AAC/MP3) oder rohe AAC/MP3,
  Diskontinuitäten; Titel aus `#EXTINF` bzw. ID3.
- **Gruppe „Radio“ (Y2):** Radio-Einträge bilden in der Playlist die Gruppe „Radio“ statt
  eines Ordners. „Sender speichern“ im Kontextmenü hängt die gewählten Sender an die Playlist
  „Radio“ (wird bei Bedarf angelegt). Eine eingebaute Senderliste gibt es nicht.
- **Adresse öffnen (Y2):** ↑/↓ blättert durch die letzten 10 Adressen.
- **Stream-Aufnahme (Y3):** „Aufnahme starten/beenden“ im Hauptmenü und im Kontextmenü der
  Playlist (Strg+R, Skin-Aktion `acPlayerRadioCapture`) schneidet den hörbaren Sender mit
  (ICY und HLS), ab der Stelle, die gerade zu hören ist. Vorgabe: Rohdaten ohne Neukodierung
  (MP3, AAC-ADTS, Ogg; bei HLS der ausgepackte Strom), eine Datei je Titel, genau am
  Titelwechsel geteilt, Name nach Vorlage `%Station%/%Artist% - %Title%`, Tags mit Titel,
  Interpret, Sender (Album) und Adresse (Kommentar). Wahlweise neu kodiert über den Konverter
  (WAV, FLAC, Ogg Vorbis, MP3, Opus), ohne Aufteilen oder ohne den angefangenen ersten
  Titel. Nichts wird überschrieben; bis zum Ende heißt die Datei `….part`. Neue Seite
  „Aufnahme“ in den Einstellungen (Zielordner, Dateinamen, Format, Aufteilen); Dauer und
  Größe im Tooltip des Infobereichs und an den Skin-Pins (`State`, `Flashing`,
  `RecordingDuration`, `RecordingFileName`, `RecordingFileSize`).
- **Radio-Browser (Y3b):** „Radio-Browser …“ im Hauptmenü (Strg+Umschalt+R) sucht Sender
  über die öffentliche API von radio-browser.info: Suche nach Namen mit den Filtern Genre,
  Land und Sprache, Listen „Beliebt“ und „Bestbewertet“, „Mehr laden“ für weitere Seiten.
  Doppelklick spielt den Sender, „Zur Playlist ‚Radio‘“ speichert ihn, „Favorit“ merkt ihn
  (auch ohne Netz nutzbar). Senderlogos werden im Hintergrund geladen und zwischengespeichert
  (`~/.cache/jamplayer/radio-logos`) und erscheinen beim Abspielen als Cover im Hauptfenster,
  in der Infobox und über MPRIS. „Abrufe für Beliebtheitsstatistik melden“ (Vorgabe an)
  meldet den Start eines Senders an den Dienst; dieser sieht dabei die IP-Adresse.
  Senderdaten werden nur abgefragt, nicht mitgeliefert.

- **Scrobbling (Y4):** Neue Einstellungsseite „Scrobbling“ für ListenBrainz (Token),
  Last.fm (eigener API-Schlüssel und Secret, Anmeldung über die Freigabe im Browser) und
  Libre.fm (Anmeldung im Browser), auch mehrere zugleich. Gemeldet wird „spielt gerade“ beim
  Start und der Titel nach der Hälfte der Länge bzw. spätestens nach 4 min Hörzeit (nicht
  unter 30 s; Pause und Spulen zählen nicht). Radio optional („Radio scrobbeln“) je ICY-Titel
  nach 30 s. Ohne Netz sammelt eine Warteschlange
  (`$XDG_DATA_HOME/jamplayer/scrobble-queue.json`) und sendet später in Gruppen zu 50, mit
  wachsender Wartezeit; „Jetzt senden“ auf der Seite. Bei ungültiger Anmeldung erscheint
  einmal ein Hinweis. Ordner lassen sich ausschließen. Zugangsdaten liegen getrennt in
  `scrobble-credentials.json` (nur für den Besitzer lesbar). **Alles ist ausgeschaltet, bis es
  eingeschaltet wird**; die Seite sagt, was übertragen wird. Titel ohne Interpret oder Titel
  werden nicht gemeldet.
- **Podcasts (Y5):** Neues Fenster „Podcasts“ (Hauptmenü „Podcasts …“, Strg+Umschalt+P).
  Abonniert wird über „Podcast abonnieren …“ im Hauptmenü, den Knopf „Abonnieren …“ (Einfg)
  im Fenster oder durch Ablegen einer Feed-Adresse auf dem Hauptfenster; RSS 2.0 (mit
  iTunes-Angaben: Bild, Dauer, Folge, Staffel, explizit) und Atom, auch fehlerhafte Einträge,
  relative Adressen und andere Zeichensätze. OPML-Import und -Export. Links die Abos mit
  Bild und Zahl der neuen Folgen, rechts die Folgen mit Datum, Dauer, Status (neu,
  angefangen, gehört, geladen) und der Beschreibung als Klartext. Folgen werden gestreamt
  (spulbar über `Range`-Anfragen) oder nach `$XDG_DATA_HOME/jamplayer/podcasts/<Abo>/`
  geladen (Fortschritt, Abbrechen, `.part`-Datei, Fortsetzen nach Netzfehler). Die
  Wiedergabeposition je Folge bleibt über einen Neustart erhalten; ab 95 % oder am Ende gilt
  eine Folge als gehört (auch von Hand). Aktualisiert wird beim Start und alle 6 Stunden im
  Hintergrund (mit ETag/Last-Modified); neue Einstellungsseite „Podcasts“ (Abstand, neueste
  Folge automatisch laden, gehörte geladene Folgen nach N Tagen löschen – nur eigene Dateien
  im Podcast-Ordner). Abgespielt wird über die Playlist „Podcasts“.
- **Spulen in Netzdateien (Y5):** Eine `http(s)`-Adresse, die eine gewöhnliche Datei liefert
  (Länge bekannt, keine ICY-Angaben), hat jetzt eine Länge und lässt sich spulen.
- **HLS mit fMP4 und AES-128 (Y6):** HLS-Sender mit fMP4-Segmenten (AAC-LC, `#EXT-X-MAP`)
  und mit AES-128-verschlüsselten Segmenten (Schlüssel über die Adresse aus `#EXT-X-KEY`)
  spielen jetzt; Entschlüsselung in reinem Rust (RustCrypto `aes`/`cbc`).
- **Aufnahme „nur dieser Titel“ (Y6):** Skin-Aktion `acPlayerRadioCaptureSingleTrack` nimmt
  den laufenden Titel auf und beendet die Aufnahme beim nächsten Titelwechsel selbst.
- **Kürzel für „Podcast abonnieren …“ (Y6):** Strg+Umschalt+A.

### Verhaltensänderung

- **Tastenkürzel (Y3b, Antwort 300):** Bei Buchstaben zählt Umschalt jetzt mit:
  Strg+Umschalt+R ist nicht mehr dasselbe wie Strg+R. Wer bisher ein Kürzel mit zusätzlich
  gehaltener Umschalttaste ausgelöst hat, muss es jetzt ohne Umschalt drücken oder eigens
  belegen.

### Geändert

- **MPRIS (Y6):** Bei Radio bekommt jeder neue Titel aus ICY bzw. HLS eine eigene Track-ID;
  Desktop-Anzeigen und Scrobbler erkennen den Titelwechsel.
- **Einstellungen, Seite „Tastenkürzel“ (Y6):** Die Liste hat einen Bildlauf (Mausrad,
  Schieber), damit beliebig viele Kürzel passen; die Knöpfe stehen fest darunter.
- **Radio-Browser (Y6):** Die Serverwahl fragt zuerst den SRV-Eintrag
  `_api._tcp.radio-browser.info` ab.
- **Gruppe „Radio“ übersetzbar (Y6):** Der Gruppenname und der Name der Playlist für „Sender
  speichern“ kommen aus der Sprachdatei; vorhandene Playlists „Radio“ werden weiter erkannt.
- **Bibliothek (Y6):** Zelltext ohne `RowContentOffsets` hält rechts denselben Abstand wie
  links (Kürzung mit „…“); Indexbuchstaben stehen linksbündig in ihrer Zelle.
- **Einstellungen, Seite „Tastenkürzel“ (Y3):** Zeilen etwas enger, „Vorgaben
  wiederherstellen“ und „Globale Kürzel neu zuordnen …“ nebeneinander.
- **Verbinden im Hintergrund (Y2):** Das Öffnen eines Senders blockiert die Wiedergabe-
  steuerung nicht mehr; bis zur ersten Antwort steht „Verbinde …“ im Eintrag und in der
  Titelanzeige. Stopp und Weiter brechen den Aufbau ab.
- **Wiederverbinden (Y2):** Nach einem Abbruch fängt der Dekoder mit dem neuen Strom neu an;
  Ogg-Vorbis- und FLAC-Sender spielen weiter. Wechselt das Format (Abtastrate, Kanäle),
  läuft der Sender ohne Titelwechsel weiter.

### Behoben

- Einstellungen, Seite „Tastenkürzel“: der Knopf „Globale Kürzel neu zuordnen …“ lag
  außerhalb des Fensters (BUG-022).
- Nach dem Löschen der laufenden Playlist zeigte die Navigation manchmal noch auf einen
  Eintrag der gelöschten Playlist (BUG-023).

### Bekannte Grenzen

- HE-AAC/AAC+ ist nicht abspielbar (symphonia kann nur AAC-LC), weder in Dateien noch in
  Strömen.
- AAC in Strömen (ADTS, MPEG-TS, fMP4) ist ungetestet mit echtem AAC: im Container gibt es
  keinen AAC-Kodierer, geprüft ist nur der ausgepackte Strom mit eigenen Testdaten.
- HLS: LATM-AAC und `SAMPLE-AES`/CENC werden nicht unterstützt (Meldung, nächster Eintrag);
  keine Anpassung der Variante an die Leitung.
- Opus ist nicht abspielbar, obwohl der Konverter Opus schreibt (Entscheidung des
  Projektinhabers: vorerst kein libopus; reine Rust-Dekoder werden später neu bewertet).
- Scrobbling: **Last.fm/Libre.fm ungetestet gegen den echten Dienst** (Antwort 306; nur
  gegen eigene Attrappen, die API-Doku war nicht erreichbar).
- Zugangsdaten fürs Scrobbling liegen in einer Datei mit Rechten 0600
  (`scrobble-credentials.json`), nicht im Schlüsselbund des Desktops.
- Aufnahme: WAV- und FLAC-Sender (ohne Ogg) lassen sich nicht aufnehmen; eine beim Beenden
  von JamPlayer noch laufende Neukodierung bleibt als `….part`-Datei liegen.
- Ziehen von Titeln aus der Musikbibliothek in die Playlist nur unter X11.
- Eine in das Hauptfenster angedockte Musikbibliothek lässt sich nicht bedienen (eigenes
  Fenster benutzen).
- Die Fensterschicht nutzt weiterhin eine Vorabversion von winit (0.31.0-beta.5).
- Der Wecker weckt nur, solange JamPlayer läuft.
- Podcasts: Spulen in einer gestreamten Folge ohne `Range`-Unterstützung des Servers liest
  bis zur Stelle vor (rückwärts von vorn); ein beim Beenden laufender Download bleibt als
  `….part` liegen und wird beim nächsten Laden fortgesetzt.

## 0.6.0 – Testversion (2026-12-22)

Schwerpunkt: Werkzeuge rund um die Playlist – Playlists verwalten, Schlaftimer und Wecker,
Konverter, synchroner Liedtext, Import aus `.aimppl4` – und der Abgleich der Musikbibliothek.

### Neu

- **Bibliothek sparsamer (X1):** Interpret, Album, Album-Interpret, Genre, Jahr, Format und
  Ordner liegen nur einmal im Speicher; die Suche (ohne Groß-/Kleinschreibung) braucht keinen
  vorberechneten Suchtext mehr; `library.json` wird als Strom gelesen (Format unverändert).
  100 000 Titel belegen 63 MB statt 324 MB und laden in 0,46 s statt 0,86 s; Abfragen sind
  gleich schnell oder schneller.
- **Playlists verwalten (X2):** Neue Playlist (Strg+N), Umbenennen (F2, kleiner Dialog),
  Löschen (Strg+W; mit Nachfrage, wenn die Playlist Einträge hat; die letzte Playlist wird
  geleert; Löschen der laufenden stoppt die Wiedergabe; bei intelligenten Playlists auch die
  Definition) über das Kartenmenü und die Playlist-Liste. Registerkarten per Ziehen
  umsortieren (in der Sitzung gespeichert). Export als M3U8 (Standard), M3U, XSPF oder PLS;
  Import über das Menü oder Ablegen auf der Registerleiste, fehlende Dateien bleiben als
  Einträge mit den Angaben aus der Playlist-Datei.

- **Schlaftimer (X3):** Wiedergabe nach N Minuten, zu einer Uhrzeit, am Ende des Titels oder
  der Playlist anhalten (wahlweise 5–60 s ausklingen lassen), JamPlayer beenden oder den
  Rechner über logind in den Ruhezustand schicken bzw. herunterfahren (30 s Meldung mit
  Abbrechen). Menü „Schlaftimer …“; Restzeit im Tooltip des Symbols im Infobereich.
- **Wecker (X3):** Wiedergabe einer Playlist oder Datei zu einer Uhrzeit an gewählten
  Wochentagen starten, Lautstärke steigt langsam an (nur solange JamPlayer läuft). Wecker und
  Timer-Einstellungen werden gespeichert; ein laufender Timer nicht.
- **Nicht verfügbare Einträge (X3):** Einträge, deren Datei fehlt, zeigen den Dateinamen und
  „< nicht gefunden >“ gedämpft und ohne Dauer; beim Abspielen werden sie übersprungen.
- **Meldungsfenster (X3):** die Nachfrage vor dem Löschen einer Playlist erscheint jetzt in
  einem kleinen Fenster im Stil der Einstellungen.

- **Konverter (X4):** „Konvertieren …“ im Kontextmenü der Playlist und der Musikbibliothek.
  Ziel WAV (16/24 bit), FLAC (Stufe 0–8), Ogg Vorbis (Qualität −1…10), MP3 (CBR 128–320
  kbit/s oder VBR V0–V9) oder Opus; wahlweise 44,1 oder 48 kHz. Zielordner mit Vorlage
  (Vorgabe `%Artist%/%Album%/%TrackNumber% - %Title%`), vorhandene Dateien werden nie
  überschrieben („ (2)“). Tags und Titelbild werden übernommen. Mehrere Titel gleichzeitig mit
  Fortschritt, Abbrechen und Fehlerliste; danach wahlweise „In Playlist aufnehmen“. Die
  Encoder (`flac`, `oggenc`, `lame`, `opusenc`) sind empfohlene Pakete; fehlt einer, ist das
  Format ausgegraut.
- **Synchroner Liedtext (X5):** Liedtexte mit Zeitmarken – LRC im Liedtext-Tag, eine
  `.lrc`-Datei gleichen Namens neben der Audiodatei oder ID3-`SYLT` – laufen in der Infobox und
  in der Dateiinfo (Karte „Liedtext“) mit: die aktuelle Zeile erscheint in der Farbe des
  laufenden Playlist-Eintrags (sonst fett) und rückt weich ins obere Drittel; nach eigenem
  Blättern ruht das Mitscrollen 5 s. Ein Klick auf eine Zeile der Infobox springt zu ihrer
  Zeit. `[offset:]`, mehrere Zeitmarken je Zeile und Wortmarken werden beachtet.
- **`.aimppl4`-Import (X6):** Playlists im Format `.aimppl4` (UTF-16 oder UTF-8) lassen sich
  über „Importieren …“ oder durch Ablegen auf der Registerleiste öffnen: Name aus der Datei,
  Pfade `Z:\…` → `/…`, Dateien neben der Playlist werden gefunden, sonst bleibt der Eintrag
  „nicht gefunden“ mit Titel, Interpret, Album usw. aus der Datei; der markierte Eintrag wird
  (bei gestoppter Wiedergabe) der aktuelle Titel.
- **Freigabe (X7):** Der Smoke-Test (`make smoke`) importiert zusätzlich eine `.aimppl4`,
  konvertiert zwei Titel nach WAV und lässt einen Schlaftimer mit beschleunigter Uhr ablaufen.

### Geändert

- **Bibliothek (X6):** Zeilen in Tabelle und linker Liste sind höher (Schriftzeile + 5 px, Text
  mittig). Ohne Gruppierung zeigt die linke Liste „(alle anzeigen)“ und die Musikordner (Klick
  filtert); über der Liste stehen nach `*` die Anfangsbuchstaben der Einträge (Klick filtert die
  Liste). Die Tabelle ist nach Dateipfad sortiert. Zelltext beginnt 4 px (Tabelle) bzw. 3 px
  (linke Liste) rechts vom Rand, die Buchstabenzellen stehen direkt neben `*` (X7).
- **Hinweise (X6):** „Über JamPlayer“ und Fehlermeldungen (Skin, Playlist-Import/-Export,
  fehlende Dateiauswahl) erscheinen im eigenen Meldungsfenster statt über `zenity`/`kdialog`;
  diese werden nur noch für die Dateiauswahl ohne XDG-Portal gebraucht.

- M3U-Export schreibt `#EXTINF:Sekunden,Interpret - Titel`; beim Import wird dieser Text an
  „ - “ in Interpret und Titel geteilt. XSPF-Export schreibt immer absolute `file://`-URIs.

### Behoben

- Tippen in die Textfelder des Dialogs „Intelligente Playlist“ blieb wirkungslos (BUG-020).
- Nach den GUI-Tests blieben Xvfb, dbus-daemon und weston-Hilfsprogramme als Zombies im
  Container (BUG-021; nur Entwicklung, neues Werkzeug `jam-reap`).

### Bekannte Grenzen

- Ziehen von Titeln aus der Musikbibliothek in die Playlist nur unter X11.
- Eine in das Hauptfenster angedockte Musikbibliothek lässt sich nicht bedienen (eigenes
  Fenster benutzen).
- Die Fensterschicht nutzt weiterhin eine Vorabversion von winit (0.31.0-beta.5; 0.31.0 ist
  noch nicht erschienen).
- Der Wecker weckt nur, solange JamPlayer läuft.
- `.aimppl4`-Playlists werden nur gelesen, nicht geschrieben.
- Der Konverter braucht für FLAC, Ogg Vorbis, MP3 und Opus die externen Encoder (`flac`,
  `oggenc`, `lame`, `opusenc`); WAV geht ohne.
- Wayland: Fenster verstecken heißt minimieren; Einrasten und gemeinsames Verschieben nur
  unter X11.
- Unter weston klappen Menüs am Bildschirmrand nicht um (der Compositor setzt es nicht um).

## 0.5.0 – Testversion (2026-12-22)

Schwerpunkt: Musikbibliothek – Sammlung einlesen, im Skin durchsuchen, bewerten, Cover
anzeigen und als intelligente Playlists nutzen.

### Neu

- **Bibliothek (W1):** Musikordner in den Einstellungen (Seite „Bibliothek“); Einlesen im
  Hintergrund mit Fortschritt und Abbrechen, danach nur Neues und Geändertes; Überwachung
  der Ordner. Wiedergaben (ab der Hälfte bzw. 4 Minuten), zuletzt gespielt, hinzugefügt am,
  Bewertungen 0–5 (übersteht Umbenennen; auf Wunsch auch in die Dateien). Anzeige im Skin
  folgt mit W2/W3; MPRIS meldet die Bewertung. Bewertungen aus vorhandenen Tags werden beim
  ersten Einlesen übernommen.
- **Musikbibliothek im Skin (W2):** Fenster `MusicLibraryFrame` des Skins (Strg+M, Hauptmenü
  „Musikbibliothek“, Knöpfe des Skins): Datenquellen „Lokale Dateien“ und „Lesezeichen“,
  Gruppierung (Interpret, Interpret/Album, Album, Genre, Jahr, Ordner) mit Baum, Tabelle mit
  Schnellsuche und Infotext; Doppelklick/Eingabe spielt, Ziehen in die Playlist fügt an der
  Ablagestelle ein, Kontextmenü mit Bewertung; Entfernen nur aus der Bibliothek (mit
  Nachfrage); Teiler verschiebbar; Lage und Zustand in der Sitzung.
- **Bewertungen und Cover (W3):** Sterne des Skins (`Rating`) in Infobox, Schnellinfo und
  Tray-Steuerung mit Vorschau beim Überfahren; Klick setzt die Bewertung, Klick auf den
  aktuellen Wert löscht sie; Bewertungsbilder der Playlist zeigen und setzen sie;
  „Bewertung ▸“ im Kontextmenü von Playlist und Bibliothek. Auch Titel außerhalb der
  Musikordner lassen sich bewerten. Cover (aus dem Tag oder dem Ordnerbild) erscheinen im
  `CoverArtDisplay` von Hauptfenster, Infobox, Schnellinfo und Tray-Steuerung, eingepasst und
  gefiltert; Zwischenspeicher im Speicher und unter `~/.cache/jamplayer/covers`, der auch das
  Cover für MPRIS liefert.
- **Bildlauf in Textbereichen (W4):** Bildlaufbereiche des Skins (`LayoutScrollView`, z. B.
  der Liedtext der Infobox) zeigen mehrzeiligen Text Zeile für Zeile und blättern mit dem
  Mausrad (3 Zeilen), mit Pfeilen, Bahn und Schieber ihrer Leiste und nach einem Klick hinein
  mit ↑/↓, Bild ↑/↓, Pos1 und Ende. Die Karte „Liedtext“ der Dateiinfo hat eine Leiste und
  blättert mit dem Rad. In der Musikbibliothek setzt ein Klick auf einen Stern in den Spalten
  „Rating“/„User Rating“ die Bewertung.
- **Intelligente Playlists (W5):** gespeicherte Abfragen über die Bibliothek mit Regeln
  (Interpret, Album, Genre, Jahr, Bewertung, Wiedergaben, zuletzt gespielt, hinzugefügt,
  Dauer, Format, Ordner), „alle“ oder „eine“ der Regeln, Sortierung und Begrenzung nach
  Anzahl oder Minuten; Vorlagen „5 Sterne“, „Zuletzt hinzugefügt (30 Tage)“, „Nie gespielt“,
  „Am häufigsten gespielt (50)“, „Zufällige 100“. Sie erscheinen als Registerkarte mit dem
  Zusatz „(intelligent)“ und folgen jeder Änderung der Bibliothek, ohne den laufenden Titel
  herauszunehmen; Entf blendet einen Titel aus. Anlegen über „Neue intelligente Playlist …“
  (Playlist-Liste, Kartenmenü), ändern über „Bearbeiten …“ im Kartenmenü; Dialog mit
  Vorschau. Gespeichert in `smart-playlists.json` neben der Bibliothek. Registerkarten der
  Playlists zeigen jetzt alle Playlists der Sitzung; ein Klick wechselt die Playlist.
- **Liedtexte im LRC-Format:** Infobox und Dateiinfo zeigen sie ohne Zeitmarken; der
  gespeicherte Text bleibt unverändert.
- **Freigabe (W7):** Intelligente Playlists werden zusätzlich einmal täglich und beim Öffnen
  ihrer Registerkarte neu berechnet, wenn ihr Stand älter als ein Tag ist. Messung der
  Bibliotheksdatei mit 10 000 bis 100 000 Einträgen (`make bench-library`). Smoke-Test liest
  zusätzlich einen Musikordner ein, öffnet die Musikbibliothek und legt eine intelligente
  Playlist an.

### Behoben

- Liedtext der Infobox erschien als eine einzige Zeile; das Mausrad im Liedtext der Dateiinfo
  sprang sofort zurück (BUG-019).

### Bekannte Grenzen

- Ziehen von Titeln aus der Musikbibliothek in die Playlist nur unter X11.
- Eine in das Hauptfenster angedockte Musikbibliothek lässt sich nicht bedienen (eigenes
  Fenster benutzen).
- Zeitgestempelte Liedtexte (LRC/SYLT): keine Hervorhebung der aktuellen Zeile; die
  Zeitmarken werden nur ausgeblendet.
- Playlists (auch intelligente) lassen sich nicht löschen.
- Sehr große Bibliotheken: 100 000 Titel brauchen beim Start knapp 1 s und gut 300 MB
  Speicher (Rückfrage 237).
- Die Fensterschicht nutzt weiterhin eine Vorabversion von winit (0.31.0-beta.5; 0.31.0 ist
  noch nicht erschienen). Dateien ziehen läuft über die neue Schnittstelle (bitte von Hand
  prüfen).
- Wayland: Fenster verstecken heißt minimieren; Einrasten und gemeinsames Verschieben nur
  unter X11.
- Unter weston klappen Menüs am Bildschirmrand nicht um (der Compositor setzt es nicht um).

## 0.4.0 – Testversion (2026-12-22)

Schwerpunkt: Funktionen für den täglichen Gebrauch – Desktop, Dateiinfo, die übrigen
Formulare des Skins, Einstellungen und Wayland.

### Neu

- **Infobereich und globale Tastenkürzel (V1):** Symbol im Infobereich mit Menü, Tooltip,
  Zeigen/Verstecken per Klick, Lautstärke per Mausrad; „Beim Schließen in den Infobereich“.
  Globale Kürzel über das XDG Desktop Portal (die Tasten legt der Desktop fest).
- **Dateiinfo (V2):** F4 bzw. Kontextmenü: Pfad, Tags, technische Daten, Cover; Tags
  bearbeiten und speichern (MP3, FLAC, Ogg, MP4, WAV u. a.), Farben aus dem Skin-Menü.
- **Formulare des Skins (V3):** Infobox mit Titeldaten und Liedtext, Schnellinfo über
  Playlist-Einträgen, Tray-Steuerung mit Pegelanzeigen.
- **Anzeigen und Suche (V4):** Schnellsuche im Suchfeld des Skins (Strg+F), Wellenform
  (`WaveformDisplay`), eingebaute Visualisierung per Klick (Spektrum, Oszilloskop).
- **Einstellungen und Sprache (V5):** Dialog (Strg+P) mit Wiedergabe, Oberfläche,
  Tastenkürzeln und Über; Oberfläche Deutsch/Englisch, auch Zeilenmodus und Meldungen zu
  den Kommandozeilenoptionen (V7). Gespeichert in `settings.json`.
- **Wayland (V6):** Menüs, Untermenüs und Schnellinfo als Popups am Fenster (`xdg_popup`),
  Tastatur und Klick außerhalb gehen an das Menü. Fensterschicht auf winit 0.31.
- **Smoke-Test (V7):** zusätzlich Einstellungen mit Sprachwechsel, Dateiinfo und Infobox;
  unter weston das Menü-Popup.

### Behoben

- Erstes Zeichen nach dem Öffnen eines Fensters doppelt (X11, BUG-016).
- Dateiinfo mit dunklem Skin kaum lesbar (BUG-017).
- Testhilfen ernten ihre Hilfsprozesse auch in Fehlerpfaden (BUG-018).

### Bekannte Grenzen

- Liedtext (Infobox) lässt sich noch nicht blättern.
- Infobox und Schnellinfo zeigen kein Cover und keine Bewertung.
- Wayland: Fenster verstecken heißt minimieren; Einrasten und gemeinsames Verschieben nur
  unter X11.
- Die Fensterschicht nutzt eine Vorabversion von winit (0.31.0-beta.5); Wechsel auf 0.31.0
  nach Erscheinen. Dateien ziehen läuft über die neue Schnittstelle (bitte von Hand prüfen).
- Unter weston klappen Menüs am Bildschirmrand nicht um (der Compositor setzt es nicht um).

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
