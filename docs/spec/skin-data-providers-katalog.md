# Katalog: eingebaute Provider und Aktionen

Automatisch erzeugt aus der Hilfe des Skin Editors 5.40 (Seiten `prv…` und `ac…`; Struktur aus den
Tabellen übernommen, Beschreibungen sinngemäß auf Deutsch) und abgeglichen mit den Binding-Quellen
der Stichprobe (`skin-object-model-katalog.md` Abschnitt B). Erklärung der Spalten und Dienstarten:
`skin-data-providers.md`. Spalte „Daten“: Anzahl Bindings an diesen Pin in der Stichprobe; „–“ = in
der Stichprobe nicht benutzt.

Die Standarddienste einer Aktion (Pin `Action` mit `Action`, `Accessibility`, `Hint`,
`ContextMenu`) sind nur aufgeführt, wenn sie abweichen.

**Erklärung:** Keine Quelle dieses Katalogs beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.


## A. Provider

### `prvBalance`
Klangeffekt Balance.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 11 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 11 |
| `Action` | Hint | Tooltip für das gebundene Element | 11 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | 1 |
| `Progress` | Data: Text | formatierter Wert | 1 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | -1.0 |
| `PositionMax` | +1.0 |
| `PositionDefault` | 0.0 |

### `prvBookmarks`
Lesezeichen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `ContextMenu` | ContextMenu | zeigt ein Kontextmenü mit den Lesezeichen | 25 |
| `ContextMenu` | Hint |  | 25 |

### `prvChorus`
Klangeffekt Chorus.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 6 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 6 |
| `Action` | Hint | Tooltip für das gebundene Element | 6 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.0 |
| `PositionMax` | 1.0 |
| `PositionDefault` | 0.0 |

### `prvEcho`
Klangeffekt Echo.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 11 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 11 |
| `Action` | Hint | Tooltip für das gebundene Element | 11 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.0 |
| `PositionMax` | 1.0 |
| `PositionDefault` | 0.0 |

### `prvEnhancer`
Klangeffekt Enhancer.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 7 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 7 |
| `Action` | Hint | Tooltip für das gebundene Element | 7 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 1.0 |
| `PositionMax` | 5.0 |
| `PositionDefault` | 1.0 |

### `prvEqualizer`
Equalizer.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Auto` | Action | schaltet „Equalizer automatisch nach Genre einstellen“ um | – |
| `Auto` | Data: Boolean | ob „Equalizer automatisch nach Genre einstellen“ an ist | – |
| `Band0 - Band19` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 319 |
| `Band0 - Band19` | Data: Integer | Bandwert in dB × 100 | 319 |
| `Band0 - Band19` | Data: Text | Bandwert als formatierter Text | 319 |
| `Band0 - Band19` | Hint | Bandwert als formatierter Text | 319 |
| `Enabled` | Action | schaltet den Equalizer ein/aus | – |
| `Enabled` | Data: Boolean | ob der Equalizer eingeschaltet ist | – |
| `Curve` | Action | Bindung für die Equalizer-Anzeige (`EqualizerDisplay`) | 20 |
| `Preamp` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 16 |
| `Preamp` | Data: Integer | Vorverstärkung in dB × 100 | 16 |
| `Preamp` | Data: Text | Vorverstärkung als formatierter Text | 16 |
| `Preamp` | Hint | Vorverstärkung als formatierter Text | 16 |
| `Preset` | Data: Text | Name des aktuellen Presets | 18 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Auto` | Boolean |
| `BandValue0 - BandValue19` | Bandwert in dB; Double |
| `Enabled` | Boolean |
| `PreampValue` | Vorverstärkung in dB; Double |

### `prvFlanger`
Klangeffekt Flanger.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 9 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 9 |
| `Action` | Hint | Tooltip für das gebundene Element | 9 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.0 |
| `PositionMax` | 1.0 |
| `PositionDefault` | 0.0 |

### `prvLocalization`
aktuelle Sprache des Players.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Name` | Data: Text | Name der Sprachdatei ohne Pfad und Endung, klein geschrieben | – |

### `prvPitch`
Klangeffekt Tonhöhe.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 9 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 9 |
| `Action` | Hint | Tooltip für das gebundene Element | 9 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | -10.0 Halbtöne |
| `PositionMax` | +10.0 Halbtöne |
| `PositionDefault` | 0.0 |

### `prvPlaybackQueue`
Wiedergabereihenfolge (nächster Titel).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `NextTrackInfo` | Data: Text | Angaben zur nächsten Datei nach der Vorlage der ersten Playlist-Zeile | – |
| `NextTrackInfo` | Data: Text (Formatted) | Angaben zur nächsten Datei nach eigener Vorlage | – |
| `Status` | Data: Text | Warteschlangenstatus als `<Position in der Warteschlange> / <Länge>` | – |

### `prvPlayerState`
Zustand des Players, Position, Dauer.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 127 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 127 |
| `Action` | Hint | Tooltip für das gebundene Element | 127 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | 6 |
| `Progress` | Data: Text | formatierter Wert | 6 |
| `State` | Data: Integer | Wiedergabezustand: 0 = gestoppt, 1 = spielt, 2 = angehalten | 130 |
| `TrackBuffering` | Data: Integer | Pufferfortschritt in Prozent; 0 = Puffern aus | 16 |
| `TrackDuration` | Data: Integer | Titeldauer in Sekunden | 31 |
| `TrackDuration` | Data: Text | Titeldauer als HH:MM:SS | 31 |
| `TrackDuration` | Data: Text (Formatted) | Titeldauer über `%time`-Vorlage | 31 |
| `TrackPosition / TrackPositionRemaining` | Action | schaltet die Restzeitanzeige um | 120 |
| `TrackPosition / TrackPositionRemaining` | Accessibility | ob die Aktion gerade ausführbar ist | 120 |
| `TrackPosition / TrackPositionRemaining` | Data: Integer | Wiedergabeposition in Sekunden | 120 |
| `TrackPosition / TrackPositionRemaining` | Data: Text | Wiedergabeposition als HH:MM:SS | 120 |
| `TrackPosition / TrackPositionRemaining` | Data: Text (Formatted) | Wiedergabeposition über `%time`-Vorlage | 120 |
| `TrackPosition / TrackPositionRemaining` | Hint | Tooltip für das gebundene Element | 120 |
| `TrackSelection` | Data: Range | Bereich der A-B-Wiederholung (siehe `SeekBar.Selection`) | 39 |
| `OnTrackStarted` | Event | ruft beim Titelstart den gebundenen `ScriptableEventHandler` auf | – |
| `OnTrackFinished` | Event | ruft am Titelende den gebundenen `ScriptableEventHandler` auf | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `CountdownTime` | Restzeitanzeige an; bei True sind die Werte von `TrackPosition` und `TrackPositionRemaining` vertauscht; Boolean |
| `Position` | aktuelle Position in Sekunden; Double |
| `PositionMin` | kleinste Position, nur lesbar, bei diesem Provider immer 0; Double |
| `PositionMax` | Titeldauer in Sekunden, nur lesbar; Double |
| `PositionDefault` | ungenutzt; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |
| `PlaylistPosition` | Wiedergabeposition innerhalb der Playlist in Sekunden, nur lesbar; Int64 |
| `PlaylistDuration` | Gesamtdauer der Playlist in Sekunden, nur lesbar; Int64 |
| `State` | Wiedergabezustand, nur lesbar: `'opsStop'`, `'opsPause'` oder `'opsPlay'`; String |

### `prvPlayingFileInfo`
Angaben zur laufenden Datei.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `BitDepth` | Data: Integer | Bittiefe als Zahl | – |
| `BitDepth` | Data: Text | Bittiefe als Text, leer wenn unbekannt | – |
| `Bitrate` | Data: Integer | Bitrate in kbit/s | 34 |
| `CoverArt` | Action | öffnet das Cover in einem externen Bildbetrachter | 116 |
| `CoverArt` | Accessibility | ob ein Cover vorhanden ist | 116 |
| `CoverArt` | Data: Image | Cover | 116 |
| `Duration` | Data: Integer | Dauer in Sekunden | – |
| `Duration` | Data: Text | Dauer als HH:MM:SS | – |
| `FileInfo` | Data: Text (Formatted) | Metadaten der Datei über die AIMP-Makros (`skin-templates.md`) | 318 |
| `Mark` | Data: Integer | Bewertung 0 bis 5 | 20 |
| `Mark` | Data: Rating | Bindung für das Bewertungselement (`Rating`), anzeigen und ändern | 20 |
| `MarkAvailable` | Data: Boolean | ob für die Datei Bewertungen möglich sind | 12 |
| `SampleRate` | Data: Integer | Abtastrate in kHz | 34 |
| `SampleRate` | Data: Text | Abtastrate als Text | 34 |
| `Source` | Data: Integer | Herkunft: 0 = lokale Datei, 2 = entfernte Datei | 3 |
| `LiveLyrics` | Accessibility | ob Liedtext vorhanden ist | 22 |
| `LiveLyrics` | Data: Text | Liedtext | 22 |
| `LiveLyrics` | Data: Text (Formatted) | Liedtext, aktuelle Zeile nach eigener Vorlage hervorgehoben | 22 |
| `LiveLyricsCurrentLine` | Accessibility | ob eine aktuelle Zeile anzeigbar ist (Liedtext mit Zeitmarken) | – |
| `LiveLyricsCurrentLine` | Data: Text | aktuelle Liedtextzeile | – |
| `LiveLyricsCurrentLine` | Data: Text (Formatted) | aktuelle Liedtextzeile nach eigener Vorlage | – |
| `Waveform` | Accessibility | ob für die Datei eine Wellenform vorliegt | 30 |
| `Waveform` | Data: Region |  | 30 |
| `WaveformEnabled` | Data: Boolean | ob der Wellenform-Navigator in den Einstellungen an ist | 4 |

### `prvPlaylistFileInfo`
Angaben zur fokussierten Datei der Playlist.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `BitDepth` | Data: Integer | Bittiefe als Zahl | – |
| `BitDepth` | Data: Text | Bittiefe als Text, leer wenn unbekannt | – |
| `Bitrate` | Data: Integer | Bitrate in kbit/s | – |
| `CoverArt` | Action | öffnet das Cover in einem externen Bildbetrachter | – |
| `CoverArt` | Accessibility | ob ein Cover vorhanden ist | – |
| `CoverArt` | Data: Image | Cover | – |
| `Duration` | Data: Integer | Dauer in Sekunden | – |
| `Duration` | Data: Text | Dauer als HH:MM:SS | – |
| `FileInfo` | Data: Text (Formatted) | Metadaten der Datei über die AIMP-Makros (`skin-templates.md`) | – |
| `Mark` | Data: Integer | Bewertung 0 bis 5 | – |
| `Mark` | Data: Rating | Bindung für das Bewertungselement (`Rating`), anzeigen und ändern | – |
| `MarkAvailable` | Data: Boolean | ob für die Datei Bewertungen möglich sind | – |
| `SampleRate` | Data: Integer | Abtastrate in kHz | – |
| `SampleRate` | Data: Text | Abtastrate als Text | – |
| `Source` | Data: Integer | Herkunft: 0 = lokale Datei, 2 = entfernte Datei | – |

### `prvPlaylistManager`
Playlists (Registerkarten, aktive Playlist).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: TabControl | Bindung für das Registerkarten-Element (`TabControl`) der Playlists | 15 |
| `ActivePlaylistName` | Data: Text | Name der aktiven Playlist | 8 |
| `SingleMode` | Data: Boolean | ob der Modus „eine einzige Playlist“ aktiv ist | – |

### `prvQFI`
Dateiangaben der Infokarte („Quick File Information“).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `ActionClose` | Action | schließt die Karte | 18 |
| `ActionClose` | Accessibility | ob die Aktion gerade ausführbar ist | 18 |
| `ActionClose` | Hint | Tooltip für das gebundene Element | 18 |
| `ActionCopyFile` | Action | kopiert die Datei in die Zwischenablage | 13 |
| `ActionCopyFile` | Accessibility | ob die Aktion gerade ausführbar ist | 13 |
| `ActionCopyFile` | Hint | Tooltip für das gebundene Element | 13 |
| `ActionCopyInfo` | Action | kopiert Angaben zur Datei nach der Vorlage aus den Einstellungen in die Zwischenablage | 13 |
| `ActionCopyInfo` | Accessibility | ob die Aktion gerade ausführbar ist | 13 |
| `ActionCopyInfo` | Hint | Tooltip für das gebundene Element | 13 |
| `ActionEditInfo` | Action | öffnet den Schnell-Tag-Editor für die Datei | 13 |
| `ActionEditInfo` | Accessibility | ob die Aktion gerade ausführbar ist | 13 |
| `ActionEditInfo` | Hint | Tooltip für das gebundene Element | 13 |
| `BitDepth` | Data: Integer | Bittiefe als Zahl | – |
| `BitDepth` | Data: Text | Bittiefe als Text, leer wenn unbekannt | – |
| `Bitrate` | Data: Integer | Bitrate in kbit/s | – |
| `CoverArt` | Action | öffnet das Cover in einem externen Bildbetrachter | 14 |
| `CoverArt` | Accessibility | ob ein Cover vorhanden ist | 14 |
| `CoverArt` | Data: Image | Cover | 14 |
| `Duration` | Data: Integer | Dauer in Sekunden | 1 |
| `Duration` | Data: Text | Dauer als HH:MM:SS | 1 |
| `FileInfo` | Data: Text (Formatted) | Metadaten der Datei über die AIMP-Makros (`skin-templates.md`) | 115 |
| `Mark` | Data: Integer | Bewertung 0 bis 5 | 17 |
| `Mark` | Data: Rating | Bindung für das Bewertungselement (`Rating`), anzeigen und ändern | 17 |
| `MarkAvailable` | Data: Boolean | ob für die Datei Bewertungen möglich sind | 15 |
| `SampleRate` | Data: Integer | Abtastrate in kHz | – |
| `SampleRate` | Data: Text | Abtastrate als Text | – |
| `Source` | Data: Integer | Herkunft: 0 = lokale Datei, 2 = entfernte Datei | – |

### `prvQueue`
Zustand der Benutzer-Warteschlange.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Enabled` | Action | schaltet die Benutzer-Warteschlange zwischen angehalten und aktiv um | – |
| `Enabled` | Data: Boolean | Zustand der Benutzer-Warteschlange: angehalten / aktiv | – |
| `Size` | Data: Integer | Anzahl Titel in der Benutzer-Warteschlange | – |

### `prvReverb`
Klangeffekt Hall.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 9 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 9 |
| `Action` | Hint | Tooltip für das gebundene Element | 9 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.0 |
| `PositionMax` | 1.0 |
| `PositionDefault` | 0.0 |

### `prvScheduler`
Zustand des Planers.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Flashing` | Data: Boolean | wechselt per Timer zwischen 0 und 1 | 1 |
| `DisplayValue` | Data: Text | Name der laufenden oder nächsten Aufgabe und Restzeit, falls vorhanden | 6 |
| `State` | Data: Boolean | ob der Planer eine aktive Aufgabe hat | 7 |
| `Task` | Data: Text | Name der laufenden oder nächsten Aufgabe | – |
| `Time` | Data: Integer | Zeit in Sekunden | – |
| `Time` | Data: Text | Zeit als HH:MM:SS | – |
| `Time` | Data: Text (Formatted) | Zeit über `%time`-Vorlage | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `HideDots` | Zustand des Pins `Flashing`; Boolean |
| `State` | Zustand des Pins `State`; Boolean |
| `Value` | aktuelle Uhrzeit; TDateTime |

### `prvScrobbler`
Scrobbler-Plugin (Last.fm, Libre.fm, ListenBrainz).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Available` | Data: Boolean | ob das Scrobbler-Plugin geladen und verfügbar ist | – |
| `Scrobbling` | Action | schaltet das Scrobbeln ein/aus | – |
| `Scrobbling` | Accessibility | ob die Aktion gerade ausführbar ist | – |
| `Scrobbling` | Data: Boolean | ob das Scrobbeln an ist | – |
| `Settings` | Action | öffnet die Scrobbler-Einstellungen | – |
| `Settings` | Accessibility | ob die Aktion gerade ausführbar ist | – |
| `TrackIsLiked` | Action | markiert den laufenden Titel als „gefällt mir“ bzw. hebt das auf (je nach Zustand) | – |
| `TrackIsLiked` | Accessibility | ob die Aktion gerade ausführbar ist | – |
| `TrackIsLiked` | Data: Boolean | ob der laufende Titel als „gefällt mir“ markiert ist | – |
| `TrackIsScrobbled` | Data: Boolean | ob der laufende Titel gescrobbelt wurde | – |
| `TrackWiki` | Data: Text | Angaben zum laufenden Titel, mit BB-Codes formatiert | 4 |
| `TrackWikiTags` | Data: Text | Tag-Liste des laufenden Titels, mit BB-Codes formatiert | 1 |

### `prvSpeed`
Wiedergabegeschwindigkeit.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 10 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 10 |
| `Action` | Hint | Tooltip für das gebundene Element | 10 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | 4 |
| `Progress` | Data: Text | formatierter Wert | 4 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.5 |
| `PositionMax` | 3.0 |
| `PositionDefault` | 1.0 |

### `prvSystemTime`
lokale Systemzeit.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Flashing` | Data: Boolean | wechselt per Timer zwischen 0 und 1 | 3 |
| `Time` | Data: Integer | Zeit in Sekunden | 12 |
| `Time` | Data: Text | Zeit als HH:MM:SS | 12 |
| `Time` | Data: Text (Formatted) | Zeit über `%time`-Vorlage | 12 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `HideDots` | Zustand des Pins `Flashing`; Boolean |
| `Value` | aktuelle Uhrzeit; TDateTime |

### `prvTempo`
Wiedergabetempo.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 9 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 9 |
| `Action` | Hint | Tooltip für das gebundene Element | 9 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.8 |
| `PositionMax` | 3.0 |
| `PositionDefault` | 0.0 |

### `prvTrueBass`
Klangeffekt True Bass.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 6 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 6 |
| `Action` | Hint | Tooltip für das gebundene Element | 6 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | – |
| `Progress` | Data: Text | formatierter Wert | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.0 |
| `PositionMax` | 2.0 |
| `PositionDefault` | 0.0 |

### `prvVisual`
Visualisierungsdaten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `ContextMenu` | ContextMenu | Kontextmenü mit der Liste der Visualisierungen | 251 |
| `ContextMenu` | Hint |  | 251 |
| `DisplayValue` | Accessibility | ob ein Anzeigewert verfügbar ist | 296 |
| `DisplayValue` | Data: Image | aktuelles Bild der Visualisierung | 296 |
| `DisplayValue` | Data: Text | Name der aktuellen Visualisierung | 296 |
| `FullScreen` | Action | schaltet die Vollbild-Visualisierung um | – |
| `FullScreen` | Accessibility | ob Vollbild-Visualisierung verfügbar ist | – |
| `FullScreen` | Data: Boolean | ob die Vollbild-Visualisierung aktiv ist | – |
| `LevelL / LevelR` | Data: Integer | Lautstärke links/rechts, 0 % bis 3000 % (bis +49 dB) | 154 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `AutoSwitch` | Einstellung „Visualisierung automatisch wechseln“; Boolean |
| `AutoSwitchInterval` | Wechselintervall der Visualisierung in Minuten, 0 bis 60; Integer |
| `FullScreenMonitorIndex` | Monitor für Vollbild; 0 = Monitor mit dem Hauptfenster; wirkt nur beim Einschalten des Vollbilds; Integer |
| `SmoothStretch` | Einstellung „Glättung“ der Visualisierung; Boolean |

### `prvVolume`
Lautstärke.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Action: Slider | Bindung für Schieberegler (`Slider`, `SliderMasked`) | 111 |
| `Action` | Accessibility | ob die Aktion gerade ausführbar ist | 111 |
| `Action` | Hint | Tooltip für das gebundene Element | 111 |
| `Progress` | Data: Integer | aktueller Wert in Prozent | 2 |
| `Progress` | Data: Text | formatierter Wert | 2 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Mute` | ob stummgeschaltet ist, nur lesbar; Boolean |
| `Position` | aktuelle Position zwischen PositionMin (0 %) und PositionMax (100 %); Double |
| `PositionMin` | kleinste Position, nur lesbar; Double |
| `PositionMax` | größte Position, nur lesbar; Double |
| `PositionDefault` | Vorgabeposition; Änderung gilt für alle Skins der Sitzung; Double |
| `PositionImmediateChanging` | True = Position sofort übernehmen, False = erst am Ende der Änderung; gilt für alle Skins der Sitzung; Boolean |
| `PositionSmallChange` | Schrittweite pro Tastendruck/Mausrad; gilt für alle Skins der Sitzung; Double |

Vorgaben:

| Name | Wert |
|---|---|
| `PositionMin` | 0.0 |
| `PositionMax` | 1.0 |
| `PositionDefault` | nicht festgelegt |


## B. Aktionen

### `acCopyTo`
Dialog „Kopieren nach“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acEqualizerSwitch`
Equalizer ein/aus.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 17 |
| `State` | Data: Integer | 0 = aus, 1 = an | 21 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acFormsTogglePlaylistVisibility`
Playlist-Fenster ein-/ausblenden (wenn es ein eigenes Fenster ist).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | 0 = verborgen, 1 = sichtbar | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acFormsToggleTrayControlVisibility`
Mini-Player ein-/ausblenden (nur wenn ins Tray minimiert).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | 0 = verborgen, 1 = sichtbar | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acHelp`
Hilfe öffnen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 10 |
| `State` | Data: Integer | ungenutzt | 10 |

### `acMLAddFiles`
Dialog „Dateien hinzufügen“ der aktiven Musikbibliothek.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 18 |
| `State` | Data: Integer | ungenutzt | – |

### `acMLGroupingTreeDeleteSelected`
ausgewählte Einträge im Gruppierungsbaum der Musikbibliothek löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLPlaySelectedFiles`
ausgewählte Einträge der Musikbibliothek abspielen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLReloadTagsForAllFiles`
Tags aller Dateien der Musikbibliothek neu einlesen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLReloadTagsForSelectedFiles`
Tags der ausgewählten Dateien neu einlesen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLSendFilesToActivePlaylist`
ausgewählte Dateien der Musikbibliothek an die aktive Playlist senden.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLTableDeleteSelected`
ausgewählte Einträge aus der Datenbank der Musikbibliothek entfernen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLTableDeleteSelectedPhysically`
ausgewählte Einträge aus der Datenbank und vom Datenträger löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLTableFileFolder`
Ordner bzw. URL des ausgewählten Eintrags öffnen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMLTableFocusedItemShowQTE`
Schnell-Tag-Editor für den fokussierten Eintrag.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainAbout`
Dialog „Über“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |
| `Version` | Data: Integer | Programmversion als Zahl YXXZ (z. B. 5000 = v5.00.0, 4701 = v4.70.1) | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acMainAddFiles`
Dialog „Dateien hinzufügen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainAddFolder`
Dialog „Ordner hinzufügen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 1 |
| `State` | Data: Integer | ungenutzt | – |

### `acMainAddPlaylist`
Dialog „Playlists hinzufügen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainAddURL`
Dialog „URL hinzufügen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 4 |
| `State` | Data: Integer | ungenutzt | 4 |

### `acMainBookmarksManager`
Lesezeichen-Verwaltung.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainDSPManager`
DSP-Verwaltung mit der zuletzt gewählten Registerkarte.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 13 |
| `State` | Data: Integer | ungenutzt | 11 |

### `acMainDSPManagerCrossMixing`
DSP-Verwaltung, Registerkarte „Mischen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 1 |
| `State` | Data: Integer | ungenutzt | 1 |

### `acMainDSPManagerDSP`
DSP-Verwaltung, Registerkarte „DSP/VST“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainDSPManagerEQ`
DSP-Verwaltung, Registerkarte „Equalizer“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 2 |
| `State` | Data: Integer | ungenutzt | 1 |

### `acMainDSPManagerSilenceRemover`
DSP-Verwaltung, Registerkarte „Stille entfernen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainDSPManagerSoundEffects`
DSP-Verwaltung, Registerkarte „Klangeffekte“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainDSPManagerVolumeNormalization`
DSP-Verwaltung, Registerkarte „Lautstärke“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainExit`
Programm beenden.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 66 |
| `State` | Data: Integer | ungenutzt | 58 |

### `acMainMinimize`
minimieren (Taskleiste oder Tray, je nach Einstellung).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 3 |
| `State` | Data: Integer | ungenutzt | 2 |

### `acMainOpenFiles`
Dateien öffnen; Verarbeitung nach den Einstellungen „Playlist → Dateien hinzufügen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 19 |
| `State` | Data: Integer | ungenutzt | 16 |

### `acMainOpenFolder`
Ordner öffnen; Verarbeitung nach den Einstellungen „Playlist → Dateien hinzufügen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainOpenFolderInNewPlaylist`
Ordner in einer neuen Playlist öffnen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acMainOpenPlaylist`
Playlist öffnen; Verarbeitung nach den Einstellungen „Playlist → Dateien hinzufügen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 1 |
| `State` | Data: Integer | ungenutzt | – |

### `acMainStayOnTop`
„Immer im Vordergrund“ umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 36 |
| `State` | Data: Integer | 0 = aus, 1 = an | 36 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acMoveTo`
Dialog „Verschieben nach“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acOptionHotkeys`
Einstellungen, Seite „Tastenkürzel“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acOptionLangs`
Einstellungen, Seite „Sprache“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acOptionPlugins`
Einstellungen, Seite „Plugins“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acOptionShutdown`
Einstellungen des Planers.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 28 |
| `State` | Data: Integer | 1, wenn Sleep-Timer oder Wecker aktiv ist, sonst 0 | 36 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acOptionSkins`
Einstellungen, Seite „Skins“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 4 |
| `State` | Data: Integer | ungenutzt | 5 |

### `acOptions`
Einstellungen mit der zuletzt gewählten Seite.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 64 |
| `State` | Data: Integer | ungenutzt | 60 |

### `acPlayableFileAddBookmark`
Lesezeichen für die laufende Datei anlegen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileCopyFileToClipboard`
laufende Datei in die Zwischenablage kopieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 14 |
| `State` | Data: Integer | ungenutzt | 12 |

### `acPlayableFileCopyInfoToClipboard`
Angaben zur laufenden Datei nach der Vorlage aus den Einstellungen kopieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 6 |
| `State` | Data: Integer | ungenutzt | 4 |

### `acPlayableFileCopyToLastPath`
laufende Datei in den zuletzt bei „Kopieren nach“ gewählten Ordner kopieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileDeletePhysically`
laufende Datei vom Datenträger löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileFindInML`
laufende Datei in der Musikbibliothek suchen und fokussieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileFolder`
Ordner bzw. URL der laufenden Datei öffnen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 2 |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileNextBookmark`
zum nächsten Lesezeichen/Kapitel springen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFilePrevBookmark`
zum vorigen Lesezeichen/Kapitel springen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileSetMark0`
laufende Datei mit 0 Sternen bewerten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileSetMark1`
laufende Datei mit 1 Stern bewerten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileSetMark2`
laufende Datei mit 2 Sternen bewerten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileSetMark3`
laufende Datei mit 3 Sternen bewerten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileSetMark4`
laufende Datei mit 4 Sternen bewerten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileSetMark5`
laufende Datei mit 5 Sternen bewerten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileShowFileInfo`
Infokarte der laufenden Datei im Benachrichtigungsbereich.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileShowFileInfoAtCursor`
Infokarte der laufenden Datei am Mauszeiger.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 8 |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayableFileShowQTE`
Schnell-Tag-Editor für die laufende Datei.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 39 |
| `State` | Data: Integer | ungenutzt | 9 |

### `acPlayableFileToggleSwitchInPlaylist`
Abspiel-Schalter der laufenden Datei in der Playlist umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerAutoJumpToNextTrack`
„automatisch zum nächsten Titel“ umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | 0 = aus, 1 = an | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerCrossMixing`
Überblenden zwischen Titeln umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | 0 = aus, 1 = an | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerJumpToTime`
Dialog „Zu Zeit springen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 1 |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerNextTrack`
nächster Titel.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 148 |
| `State` | Data: Integer | ungenutzt | 130 |

### `acPlayerPause`
Pause bzw. fortsetzen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 19 |
| `State` | Data: Integer | 0 = pausiert, 1 = spielt | 8 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerPauseOnNextTrack`
„am Anfang des nächsten Titels anhalten“ umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 5 |
| `State` | Data: Integer | 0 = aus, 1 = an | – |
| `Flashing` | Data: Boolean | wechselt per Timer zwischen 0 und 1, solange State = 1 | 10 |
| `GlobalState` | Data: Integer | Einstellung „automatisch zum nächsten Titel springen und anhalten“: 0 = aus, 1 = an | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerPlay`
Wiedergabe der aktuellen Playlist starten; läuft bereits etwas, den Titel neu starten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 20 |
| `State` | Data: Integer | ungenutzt | 8 |

### `acPlayerPlayPause`
Wiedergabe starten; läuft bereits etwas, wie `acPlayerPause`.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 57 |
| `State` | Data: Integer | ungenutzt | 66 |

### `acPlayerPrevTrack`
voriger Titel.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 149 |
| `State` | Data: Integer | ungenutzt | 130 |

### `acPlayerRadioCapture`
Radioaufnahme ein/aus.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 69 |
| `State` | Data: Integer | 0 = aus, 1 = an | 25 |
| `Flashing` | Data: Boolean | wechselt per Timer zwischen 0 und 1, solange State = 1 | 25 |
| `RecordingDuration` | Data: Integer | Aufnahmedauer in Sekunden | 1 |
| `RecordingDuration` | Data: Text | Aufnahmedauer als HH:MM:SS | 1 |
| `RecordingDuration` | Data: Text (Formatted) | Aufnahmedauer über `%time`-Vorlage | 1 |
| `RecordingFileName` | Action | öffnet den Ordner der Datei | 3 |
| `RecordingFileName` | Accessibility | ob die Aktion gerade ausführbar ist | 3 |
| `RecordingFileName` | Data: Text | Dateiname ohne Pfad | 3 |
| `RecordingFileSize` | Data: Integer | Dateigröße in Bytes | 1 |
| `RecordingFileSize` | Data: Text | Dateigröße als Text mit automatisch gewählter Einheit | 1 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerRadioCaptureSingleTrack`
Radioaufnahme „nur einen Titel“ umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | 0 = aus, 1 = an | – |
| `Flashing` | Data: Boolean | wechselt per Timer zwischen 0 und 1, solange eine Radioaufnahme läuft | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerRepeat`
Titelwiederholung umschalten; Kontextmenü mit weiteren Wiederholungsoptionen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 124 |
| `State` | Data: Integer | 0 = aus, 1 = an | 125 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerRepeatPartAB`
A-B-Wiederholung umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 33 |
| `State` | Data: Integer | A-B-Wiederholung: 0 = aus, 1 = Startpunkt gesetzt, 2 = Endpunkt gesetzt (aktiv) | 13 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerSeekBackward`
zurückspulen (Schritt nach Einstellungen).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 29 |
| `State` | Data: Integer | 1, solange zurückgespult wird, sonst 0 | 8 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `Continuous` | Spulen über Titelgrenzen: bei True springt Zurückspulen am Titelanfang ans Ende des vorigen Titels; Boolean |

### `acPlayerSeekForward`
vorspulen (Schritt nach Einstellungen).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 29 |
| `State` | Data: Integer | 1, solange vorgespult wird, sonst 0 | 8 |

### `acPlayerShuffle`
Zufallswiedergabe umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 123 |
| `State` | Data: Integer | 0 = aus, 1 = an | 124 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerSpeedDecrease`
Geschwindigkeit um 0,01× verringern.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerSpeedIncrease`
Geschwindigkeit um 0,01× erhöhen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerSpeedResetToDefaults`
Geschwindigkeit auf 1,0× zurücksetzen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerStop`
Wiedergabe stoppen; Kontextmenü mit weiteren Optionen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 140 |
| `State` | Data: Integer | ungenutzt | 131 |
| `Flashing` | Data: Boolean | wechselt per Timer zwischen 0 und 1, wenn „nach aktueller Datei stoppen“ oder „am Anfang der nächsten Datei anhalten“ gewählt ist | 142 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerStopAtEnd`
„nach aktueller Datei stoppen“ umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 38 |
| `State` | Data: Integer | 0 = aus, 1 = an | – |
| `Flashing` | Data: Boolean | wechselt per Timer zwischen 0 und 1, solange State = 1 | – |
| `GlobalState` | Data: Integer | Einstellung „automatisch zum nächsten Titel“: 0 = an, 1 = aus (laut Hilfe so herum [UNBESTÄTIGT]) | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerTempoDecrease`
Tempo um 0,01× verringern.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerTempoIncrease`
Tempo um 0,01× erhöhen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerTempoResetToDefaults`
Tempo auf 1,0× zurücksetzen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerVolumeDown`
leiser (Schritt nach Einstellungen).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlayerVolumeMute`
Stummschaltung umschalten (Seite ohne Beschreibung).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 130 |
| `State` | Data: Integer | 0 = aus, 1 = an | 121 |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acPlayerVolumeUp`
lauter (Schritt nach Einstellungen).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistAddSelectedToBookmarks`
ausgewählte Playlist-Einträge zu den Lesezeichen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistAddSelectedToQueue`
ausgewählte Playlist-Einträge an die Warteschlange anhängen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistClose`
aktive Playlist schließen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 1 |
| `State` | Data: Integer | ungenutzt | 1 |

### `acPlaylistCloseOthers`
alle Playlists außer der aktiven schließen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistCopySelectedToClipboard`
ausgewählte Einträge in die Zwischenablage.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistDeleteAll`
alle Einträge der aktiven Playlist löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 2 |
| `State` | Data: Integer | ungenutzt | 2 |

### `acPlaylistDeleteDuplicates`
doppelte Einträge löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistDeleteNonExists`
Einträge nicht vorhandener Dateien löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistDeleteNonSelected`
alle nicht ausgewählten Einträge löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistDeleteSelected`
ausgewählte Einträge löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistDeleteSelectedPhysically`
ausgewählte Einträge aus Playlist und vom Datenträger löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistDeleteSwitchedOff`
ausgeschaltete Einträge löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistDeleteSwitchedOffPhysically`
ausgeschaltete Einträge aus Playlist und vom Datenträger löschen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistFindInML`
ausgewählte Datei in der Musikbibliothek suchen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistFindNewFiles`
Dialog „Nach neuen Dateien suchen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 2 |
| `State` | Data: Integer | ungenutzt | 2 |

### `acPlaylistFocusedItemShowQTE`
Schnell-Tag-Editor für den fokussierten Playlist-Eintrag.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 19 |
| `State` | Data: Integer | ungenutzt | 17 |

### `acPlaylistInsertAfterPlayingItem`
fokussierten Eintrag in die laufende Playlist hinter den laufenden Titel verschieben.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistInsertToQueueBeginning`
ausgewählte Einträge an den Anfang der Warteschlange.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistManager`
Playlist-Verwaltung.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 9 |
| `State` | Data: Integer | ungenutzt | 6 |

### `acPlaylistNew`
neue Playlist (nach Einstellungen).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 2 |
| `State` | Data: Integer | ungenutzt | 1 |

### `acPlaylistNext`
nächste Playlist aktivieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 11 |
| `State` | Data: Integer | ungenutzt | 11 |

### `acPlaylistNextAndPlay`
nächste Playlist aktivieren und abspielen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistOpenFolderWithSelectedFile`
Ordner bzw. URL der fokussierten Datei öffnen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 3 |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistPlayFocusedItem`
fokussierte Datei abspielen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistPlayPrevious`
die zuvor gespielte Playlist abspielen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistPrev`
vorige Playlist aktivieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 9 |
| `State` | Data: Integer | ungenutzt | 9 |

### `acPlaylistPrevAndPlay`
vorige Playlist aktivieren und abspielen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistReloadFromPreimage`
Playlist aus ihrer verknüpften Vorlage (Preimage) neu laden.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistReloadTags`
Tags aller Dateien der Playlist im Hintergrund neu einlesen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistReloadTagsForSelectedFiles`
Tags der ausgewählten Dateien im Hintergrund neu einlesen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistRename`
aktive Playlist umbenennen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistReverse`
Reihenfolge der Einträge umkehren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistSave`
aktive Playlist speichern unter.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistSaveAsTrackList`
Dialog „Titelliste erzeugen“.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistShowPlayable`
Playlist mit der laufenden Datei aktivieren und diese fokussieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 3 |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistSortByArtist`
nach Interpret sortieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistSortByDuration`
nach Dauer sortieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistSortByFileName`
nach Dateiname sortieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistSortByTitle`
nach Titel sortieren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acPlaylistSortRandomize`
Einträge mischen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acQueueClear`
Warteschlange leeren.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acQueueManager`
Warteschlangen-Verwaltung.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acSearchAdvanced`
erweiterte Suche.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 17 |
| `State` | Data: Integer | ungenutzt | 15 |

### `acSearchQuick`
Fokus in die Schnellsuche; ist er schon dort, zum nächsten Treffer.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 12 |
| `State` | Data: Integer | ungenutzt | 12 |

### `acSendToAudioConverter`
Auswahl (Playlist bzw. fokussierte Musikbibliothek) an den Audiokonverter.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | ungenutzt | – |

### `acSendToTagEditor`
Auswahl (Playlist bzw. fokussierte Musikbibliothek) an den Tag-Editor.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 1 |
| `State` | Data: Integer | ungenutzt | – |

### `acUtilsAudioConverter`
Audiokonverter öffnen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 4 |
| `State` | Data: Integer | ungenutzt | 4 |

### `acUtilsAudioLibrary`
Fenster der Musikbibliothek ein-/ausblenden (wenn eigenes Fenster).

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | – |
| `State` | Data: Integer | 0 = verborgen, 1 = sichtbar | – |

Eigenschaften für Skripte (`Get`/`Set`):

| Name | Bedeutung |
|---|---|
| `StateIndex` | übersetzter Wert des Pins `State`; Integer |

### `acUtilsTagEditor`
Tag-Editor öffnen.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 17 |
| `State` | Data: Integer | ungenutzt | 15 |

### `acVisualFullscreen`
Vollbild-Visualisierung umschalten.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 4 |
| `State` | Data: Integer | ungenutzt | 4 |

### `acVisualNext`
nächste Visualisierung; nach der letzten aus.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 23 |
| `State` | Data: Integer | ungenutzt | 21 |

### `acVisualPrev`
vorige Visualisierung; vor der ersten aus.

| Pin | Dienst | Bedeutung | Daten |
|---|---|---|---|
| `Action` | Standard | Aktion ausführen (Standarddienste) | 23 |
| `State` | Data: Integer | ungenutzt | 21 |


## C. Abgleich mit der Stichprobe

Pins, die Skins benutzen, die Hilfe aber nicht nennt [UNBESTÄTIGT: Bedeutung aus dem Namen]:

| Quelle | Pin | Bindings |
|---|---|---|
| `prvQFI` | `FileName` | 17 |

Quellen der Stichprobe ohne Hilfeseite (Skin-eigene Objekte sind schon ausgeschlossen):

| Quelle | Pins |
|---|---|
| `prvMusicLibraryManager` | `GroupingPresets` 35, `DataSources` 25, `BackgroundTaskCount` 21, `BackgroundTaskCancelAction` 20, `BackgroundTask` 10 |
| `Playlist` | `Count` 27, `Size` 17, `Duration` 17, `Scrolling` 13, `QuickSearch` 13, `Viewport` 4, `ContentInfo` 1 |
| `MLTable` | `GroupMode` 49, `QuickSearch` 11, `Size` 10, `Duration` 10, `Count` 10 |
| `prvSleepTime` | `Time` 52, `Flashing` 20 |
| `DSPPluginInfo` | `Info` 12, `Action` 9 |
| `MLGroupingTree` | `QuickSearch` 9 |
