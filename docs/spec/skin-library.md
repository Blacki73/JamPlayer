# Spec: Musikbibliothek im Skin (`MusicLibraryFrame`)

**Zweck:** Aufbau, Datenanbindung und Bedienung des Bibliotheksfensters eines Skins. Grundlage
für Schritt W2 der Testversion 0.5 (`docs/PLAN.md`). Die Listen-Elemente selbst (`MLTable`,
`MLGroupingTree`, `TabControl`, `SearchEdit`) beschreibt `skin-list-controls.md`.

**Stand:** 2026-12-25 · Spec-Team · Version 0.5 (Entwurf; v0.5: §3e getrennte Schnellsuchen; v0.4: §3c Filter als Aufklappfeld am Spaltenkopf, §3d Menüstil; v0.3: §3c Filter je Spaltenart (Wunsch Projektinhaber); v0.2: §3a Spaltenköpfe, §3b eingebettete Bibliothek)

## Quellen
- Skin-Dateien als Daten: Formular `MusicLibraryFrame` von Pandemic (Elemente, Bindungen).
- Beobachtung in der Referenzumgebung (AIMP 5.40, Wine, Xvfb): Fenster „Music Library“ im
  Ruhezustand ohne Bibliotheksinhalt (Pandemic, 640×476, Bilder aus den Ruhebild-Aufnahmen,
  nur lokal). Beobachtungen mit Inhalt folgen [offen].

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Aufbau (Pandemic, beobachtet im Ruhezustand)
- Eigenes Fenster 640×476 mit Rahmen (`MLWindowTopBorder` mit Titel „MUSIC LIBRARY“ und zwei
  Knöpfen, Ränder als `LayoutTexture`).
- **Kopfzeile:** `TabControl` mit den **Datenquellen** aus `prvMusicLibraryManager.DataSources`
  (beobachtet: „Local files“ gewählt, „Bookmarks“, „My Clouds“); rechts Infotext
  `MLTable.ContentInfo` („0 / 00:00:00:00 / 0 B“ = Anzahl / Gesamtdauer / Größe) und zwei Knöpfe.
- **Inhalt** `MLContent` (`LayoutSplitView`, Teiler verschiebbar [UNBESTÄTIGT]):
  - links Gruppierungswahl (Klappliste „No grouping“, Vorlagen aus
    `prvMusicLibraryManager.GroupingPresets`, gebunden an `MLTable.GroupMode`) und darunter der
    Gruppierungsbaum (`MLGroupingTree`, im Ruhezustand ein Eintrag „*“ = alle, hervorgehoben);
  - rechts die Tabelle (`MLTable`) mit Spaltenköpfen „#“, „File Name“, „Title“, „Album“, … ;
    je Spaltenkopf rechts ein Filter-Symbol; waagerechte Bildlaufleiste unten.
- **Fußleiste** `MLBottomBar`: Knöpfe Hinzufügen (`acMLAddFiles`), Entfernen, Menü;
  `SearchEdit` „Quick search“ (an `MLTable.QuickSearch`); Knopf rechts.
- Pin `MusicLibraryFrame.Visible` (öffnen/schließen), `PlaylistFrame.Docked` (Abhängigkeit vom
  Andockzustand der Playlist) [UNBESTÄTIGT: Zweck].

## 2. Datenanbindung (Vorschlag JamPlayer, [UNBESTÄTIGT] bis zur Beobachtung mit Inhalt)
- `DataSources`: JamPlayer zeigt „Lokale Dateien“ (jam-library, W1) und „Lesezeichen“ (Phase 3);
  weitere Quellen entfallen.
- `GroupingPresets`: Keine Gruppierung, Interpret, Interpret/Album, Album, Genre, Jahr, Ordner.
- Tabelle: Spalten nach `skin-list-controls.md` §3.2; Inhalt = Einträge der gewählten Gruppe
  im Baum, gefiltert durch die Schnellsuche (§3.8 dort, gleiche Regel).
- `ContentInfo`: Anzahl / Gesamtdauer (T:HH:MM:SS) / Gesamtgröße der angezeigten Einträge.

## 3. Bedienung (Vorschlag)
- Doppelklick auf einen Eintrag: zur aktiven Playlist hinzufügen und abspielen; Eingabe ebenso.
- Ziehen von Einträgen oder Baumknoten in die Playlist: hinzufügen an der Ablagestelle.
- Kontextmenü: Abspielen, Zur Playlist hinzufügen, Dateiinfo, Bewertung ▸, Ordner öffnen.
- Hauptmenü-Eintrag „Musikbibliothek“ (Haken) und Strg+M (wie AIMP-Hauptmenü, `ui-menus.md` §5).

## 3a. Spaltenköpfe der Tabelle (beobachtet, 2026-12-25)
Beobachtet in der Referenzumgebung mit AIMP 5.40, Skin Messa, Bibliothek aus 5 eigenen Titeln.
Bilder: `spec-ref/shots/h0`–`h5.png`.
1. **Klick auf den Spaltenkopf** wechselt reihum zwischen drei Zuständen:
   - **aufsteigend**, Pfeil ▲ rechts im Kopf (`ColumnHeaderSortingArrow`, Zustand „auf“);
   - **absteigend**, Pfeil ▼;
   - **unsortiert**, kein Pfeil; die Reihenfolge der Ansicht ist dann die Vorgabe (hier nach Nr.).

   Es gilt nur eine Sortierspalte; ein Klick auf eine andere Spalte beginnt dort mit
   aufsteigend. [UNBESTÄTIGT: Umschalt+Klick für Mehrfachsortierung nicht geprüft]
2. **Filterknopf ▾ rechts im Kopf:** Spalten mit Filter haben ein Trichter-/Pfeilsymbol, z. B.
   Titel, Album, Interpret, aber nicht „Dateiname“. Ein Klick öffnet ein Popup unter dem Kopf:
   - eine oberste Zeile mit Kästchen „alle“ und einem Pfeil zum Einklappen;
   - darunter je **unterschiedlichem Wert** der Spalte eine Zeile mit Kästchen, alphabetisch und
     anfangs alle angehakt;
   - die Knöpfe **OK** und **Abbrechen** (englisch „OK“/„Cancel“).
3. **OK:** Die Tabelle zeigt nur Zeilen mit angehakten Werten. Der Zähler im Fuß folgt (z. B.
   „4 / 00:00:07:51 / 79.24 MB“). Das Filtersymbol des Kopfs erscheint in der Akzentfarbe
   (orange statt grau), solange der Filter wirkt. Sortierung und Filter sind unabhängig.
4. **Abbrechen** schließt das Popup ohne Änderung. Escape und ein Klick außerhalb schließen es
   ebenso [UNBESTÄTIGT].
5. Der Filter wird zurückgesetzt, indem man „alle“ anhakt und OK drückt.
6. Ein Klick auf den Kopf außerhalb des Filterknopfs sortiert; ein Klick auf den Filterknopf
   sortiert nicht.

Zustände merken: Sortierspalte, Richtung und Filter je Ansicht (Reiter/Gruppierung) bis zum
Neustart. Ob AIMP sie speichert, wurde nicht geprüft; JamPlayer speichert sie in der Sitzung.

## 3b. Eingebettete Bibliothek
- `MusicLibraryFrame` kann ein eigenes Fenster sein (Messa) oder im Hauptfenster eingebettet
  (M5, `LayoutDockSite`).
- In beiden Fällen gelten dieselben Datenquellen und dieselbe Bedienung: Laden beim Start, wenn
  sichtbar; Reiter, Baum, Tabelle, Spaltenköpfe, Schnellsuche und Tastatur (BUG-082).

## 3c. Filter je Spaltenart (v0.3, Wunsch des Projektinhabers 2026-12-25, JamPlayer-eigen)
Die Auswahlliste mit einem Haken je Wert (§3a Nr. 3) wird bei großen Sammlungen unbrauchbar und
passt nicht zu jeder Spalte. Der Filter richtet sich nach der Art der Spalte:
1. **Textfilter mit Ergänzung** – Album, Interpret, Titel (auch Albuminterpret, Komponist):
   - Oben eine Eingabezeile; beim Tippen erscheinen passende vorhandene Werte (enthält, ohne
     Groß-/Kleinschreibung, höchstens ~10, häufigste/alphabetisch). Eingabe/Klick fügt den Wert der
     **Filterliste** darunter hinzu; jeder Eintrag dort hat ein ✕ zum Entfernen.
   - Feste Einträge: **„(leer)“** = Titel ohne Wert in dieser Spalte (an-/abwählbar) und
     **„alle“** = Filter dieser Spalte löschen.
   - Wirkung: Titel, deren Wert einem Eintrag der Filterliste gleicht (ODER innerhalb der Spalte;
     UND zwischen Spalten). OK/Abbrechen wie bisher; Eingabe ohne Auswahl übernimmt den getippten
     Text als „enthält“-Eintrag [Vorschlag].
2. **Bereichsfilter** – Jahr, Zuletzt gespielt (auch Hinzugefügt):
   - Zwei Felder **von – bis**, jedes darf leer sein (offen). Jahr: nur Jahreszahlen (vierstellig,
     Pfeil ↑/↓ und Mausrad ändern um 1). Zuletzt gespielt: Datum `TT.MM.JJJJ` bzw. `JJJJ-MM-TT`
     nach Sprache, daneben ein kleiner Kalender (Monat blättern, Tag anklicken).
   - Dazu „(leer)“ (nie gespielt bzw. ohne Jahr) und „alle“.
3. **Auswahlliste** (wie bisher) – nur Spalten mit wenigen Werten: Genre, Bewertung, Format/Typ.
4. **Kein Filter** – #, Dateiname, Pfad, Dauer, Größe, Bitrate, Abtastrate, Spielzähler [Vorschlag;
   der Projektinhaber kann Spalten umstellen]. Der Filterknopf entfällt dort.
Aktiver Filter: Symbol in Akzentfarbe, Zähler folgt (wie §3a). Zustand je Ansicht in der Sitzung.
**Darstellung (v0.4, Projektinhaber 2026-12-26):** Alle Filter erscheinen wie bisher als
**Aufklappfeld direkt unter dem Spaltenkopf** (kein eigenes Dialogfenster): links am Kopf
ausgerichtet, ohne Fensterrahmen/Titel, über der Tabelle. Es schließt sich bei erneutem Klick auf
den Filterknopf, bei Klick irgendwo außerhalb (auch in dieselbe Tabelle oder ein anderes Fenster),
bei Esc und beim Verschieben/Verkleinern des Fensters. Schließen ohne OK verwirft die Änderung
[Vorschlag; bisheriges Verhalten der Auswahlliste beibehalten, falls es anders war]. Eingabe-
zeile, Vorschlagsliste und Kalender liegen innerhalb des Aufklappfelds; die Vorschlagsliste ist
Teil davon (kein zweites schwebendes Fenster), der Kalender klappt im Feld auf.

## 3d. Farbschemata des Skins (Hell/Dunkel, beobachtet in Skin-Daten M5 und Messa, 2026-12-25)
- Skins können ein Farbschema umschalten: Ein Skript (`ThemeSwitcher`, Messa) ruft für eine Liste
  von Farbeinträgen (`Skin.Color.Content.Background`, `….Item.Selected`, `….Item.SelectedText`, …)
  `FindResource(Name).Set('ID', Name + '.' + Suffix)` mit Suffix `Light` bzw. `Dark` auf, gebündelt
  in `BeginUpdateResources`/`EndUpdateResources` – die Einträge verweisen danach auf die Varianten
  `Name.Light`/`Name.Dark`.
- Auslöser: `ThemeSwitcherHelper` (`LogicalOperatorCommutator`) mit
  `If(Value1=0, Value2, Value1=2)`; `Value1` = `ThemeController.Position` (0 = Auto, 1 = Hell,
  2 = Dunkel; `LogicalOperatorCounter` mit `Module` 3, also gespeicherte Einstellung), `Value2` =
  `AIMPMainForm.NightMode`. Ergebnis 1 → dunkel.
- Bedienung im Skin: ein Knopf (Textur `Skin.TextureEx.Button.Themes…`) öffnet das eigene
  Kontextmenü `ThemeSwitcherMenu` (`CustomContextMenu`) mit „(Auto)“, „Light“, „Dark“ (Radio-
  Einträge, Bindung `Action`/`State` an `ThemeController.Position`). M5 hat eine entsprechende
  Logik (`ThemeSettingLayout`, `ThemeClickHandler`).
- **JamPlayer:** `AIMPMainForm.NightMode` = 1, wenn der Desktop dunkles Aussehen bevorzugt
  (XDG-Portal `org.freedesktop.appearance` `color-scheme` = 1), sonst 0; Änderungen zur Laufzeit
  werden übernommen [UNBESTÄTIGT, wie AIMP NightMode unter Windows ermittelt – dort vermutlich die
  App-Einstellung „dunkel“]. `ThemeController.Position` wird wie andere `Module`-Zähler je Skin
  gespeichert. Nach `EndUpdateResources` werden alle abhängigen Farben neu aufgelöst und neu
  gezeichnet (Listen, Bibliothek, Playlist).
- Bedienung (Antwort 548): Das Menü ist das Kontextmenü eines Knopfs (Bindung `ContextMenu`);
  Einträge `<items><item>` mit `Caption`, `RadioItem`, `RadioGroupIndex`, `Glyph`, Bindungen
  `Action` (Klick schreibt den Ausdruckswert in den Quell-Pin) und `State` (gewählt, solange wahr).
  Messa bindet das Menü nirgends (nur Auto); M5 an Button10 (Hauptfenster) und in der Playlist,
  zusätzlich Knöpfe im Einstellungsfeld `opt`.
- **Menüstil (Skin-Daten M5, 2026-12-26):** Ein `CustomContextMenu` wird mit dem Menüstil des Skins
  gezeichnet wie das Hauptmenü (Abschnitt `<menu>` im Schema: `Texture`, `TextureGutter`,
  `ColorItem`, `ColorItemSelected`, `Font`/`FontSelected`/`FontDisabled`, `Borders`,
  `ColorBorder1/2`, `CornerRadius`, `TextureSeparator`, `Glyphs`). Die Schriften tragen in M5
  `ID` **und** `ColorID` (`Skin.Color.ContextMenu`): `ColorID` bestimmt die Farbe und hat Vorrang
  vor der Farbe der Schrift aus `ID`. Diese Einträge (`Skin.Color.ContextMenu`, `….Menu.Item`,
  `….Menu.ItemSelected`, `….Skinopt.Opacity`, Texturen `Skin.TextureEx.CmTexture…` per `link`)
  schaltet das Farbschema um; der Menüstil muss bei jedem Öffnen aus dem aktuellen Verzeichnis
  aufgelöst werden. M5: hell = Schrift `FF323232` auf hellem Grund, dunkel = `FFEBEBEB` auf dunklem.
- **Einträge (M5):** `Caption` = `-` ist eine **Trennlinie**. Ein Eintrag ohne `RadioItem` mit
  `State`-Bindung ohne Ausdruck ist ein **Häkchen-Eintrag** (angehakt bei Wert ≠ 0); `Action`
  mit Ausdruck `(value + 1) mod 2` schaltet um (`value` = aktueller Quellwert). M5 hat 5 Einträge:
  „Use app settings“, „Light“, „Dark“, Trennlinie, „Show more button“ (Zähler `SMB`).
- Hervorhebung beim Überfahren (Skin-Daten und Beobachtung in der Referenz, 2026-12-26): In M5 und
  Messa steht `Skin.Color.Item.Hovered` (orange) **nur** in `MLTable` › `StyleFilterBox` ›
  `StyleTreeList…` – der Liste im Spaltenfilter. Tabelle (`StyleContent`) und Baum haben
  `Skin.Color.None`; die Referenz zeigt dort beim Überfahren keine Hervorhebung. JamPlayer
  verwendet die `StyleFilterBox`-Farben (Hintergrund, Zeilen, Hover, Auswahl, Schrift) für die
  Listen des Filterdialogs (§3c).
- Bisheriger Satz: Einige Listen von M5/Messa verwenden `Skin.Color.Item.Hovered`
  (Messa hell: ARGB `FFEDA559`) und `Skin.Color.Item.Hovered.Text` (→ `Skin.Color.Item.FocusedText`),
  andere `Skin.Color.None`; es gilt die Regel aus Antwort 545 je Liste.

## 3e. Getrennte Schnellsuchen (v0.5, Skin-Daten M5 und Referenz, 2026-12-31)
Jedes `SearchEdit` sucht nur in der Liste, an deren Pin `QuickSearch` seine Bindung
(`TargetPin="Action"`) hängt:
- `<link Source="MLGroupingTree" SourcePin="QuickSearch" TargetPin="Action"/>` → filtert nur die
  Einträge des Gruppierungsbaums. Beobachtet: „xyz“ blendet `Z:/ref/own/audio` aus, „(alle
  anzeigen)“ bleibt; Tabelle und Playlist unverändert.
- `MLTable.QuickSearch` → filtert nur die Tabelle (Zähler/Statuszeile darunter folgt:
  „1 / 00:00:01:08 / 11.44 MB“); Baum und Playlist unverändert.
- `Playlist.QuickSearch` → filtert nur die Playlist; ohne Treffer steht mittig oben „No results
  matching search query“ (übersetzbar); Statuszeile unverändert.
- Mehrere Suchfelder an derselben Liste (M5 hat je zwei für Tabelle und Playlist, für
  verschiedene Layouts) teilen denselben Suchtext [Vorschlag].
- Der Abbrechen-Knopf (`<Edit>.Cancel` → `Action`) leert nur sein Feld; Esc im Feld ebenso.
  `<Edit>.Text` als `Visibility` = 1, solange Text drinsteht (M5: ✕ nur bei Text).
- Suchtext je Feld bleibt in der Sitzung; ein Wechsel der Baumauswahl leert die Tabellensuche
  nicht [UNBESTÄTIGT].

## Offene Punkte
- Beobachtung mit Inhalt (Bibliothek mit den eigenen Testdateien): Baumdarstellung, Zeilen,
  Infotext, Bedienung. Erst nach Neustart des Containers (PID-Limit, siehe Protokoll).

## Testfälle (synthetisch)
1. Leere Bibliothek → Infotext „0 / 00:00:00:00 / 0 B“, Baum mit einem Eintrag „*“.
2. Fünf Einträge, Gruppierung Interpret → Baum: „*“, zwei Interpreten; Auswahl filtert die
   Tabelle.
3. Schnellsuche „riv“ → nur passende Einträge, Infotext passt sich an.
