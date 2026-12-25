# Spec: Musikbibliothek im Skin (`MusicLibraryFrame`)

**Zweck:** Aufbau, Datenanbindung und Bedienung des Bibliotheksfensters eines Skins. Grundlage
für Schritt W2 der Testversion 0.5 (`docs/PLAN.md`). Die Listen-Elemente selbst (`MLTable`,
`MLGroupingTree`, `TabControl`, `SearchEdit`) beschreibt `skin-list-controls.md`.

**Stand:** 2026-12-25 · Spec-Team · Version 0.2 (Entwurf; v0.2: §3a Spaltenköpfe, §3b eingebettete Bibliothek)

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

## Offene Punkte
- Beobachtung mit Inhalt (Bibliothek mit den eigenen Testdateien): Baumdarstellung, Zeilen,
  Infotext, Bedienung. Erst nach Neustart des Containers (PID-Limit, siehe Protokoll).

## Testfälle (synthetisch)
1. Leere Bibliothek → Infotext „0 / 00:00:00:00 / 0 B“, Baum mit einem Eintrag „*“.
2. Fünf Einträge, Gruppierung Interpret → Baum: „*“, zwei Interpreten; Auswahl filtert die
   Tabelle.
3. Schnellsuche „riv“ → nur passende Einträge, Infotext passt sich an.
