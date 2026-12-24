# Spec: Playlist-Datei `.aimppl4` (v0.2)

Stand: 2026-12-22. Quelle: Dateien, die die Referenzumgebung beim Beenden in `Profile/PLS/` schreibt,
als Daten gelesen (eigene Test-WAVs unter `spec-ref/own/audio*`, Beenden über das Fenster, keine
Programmanalyse). **v0.2 (2026-12-24):** ergänzt nach der Formatbeschreibung im AIMP-SDK 5.40
(Dokument „AIMP Playlist File Format v4“, in eigenen Worten; PROCESS.md 4a). Ziel: JamPlayer **liest** solche Dateien (Import); Schreiben ist nicht verlangt.

## 1. Kodierung und Aufbau

- UTF-16 LE **mit BOM** (`FF FE`), Zeilenende CRLF. Leser: BOM auswerten, UTF-8 ohne BOM ebenfalls
  annehmen, LF allein annehmen.
- Abschnitte beginnen mit einer Kopfzeile `#-----NAME-----#`; danach Zeilen bis zur nächsten Kopfzeile.
  Leere Zeilen trennen die Abschnitte und sind ohne Bedeutung.
- Bekannte Abschnitte in dieser Reihenfolge: `SUMMARY`, `SETTINGS`, `CONTENT` (fehlt bei leerer Playlist).
  Unbekannte Abschnitte überspringen.

## 2. `SUMMARY` und `SETTINGS` (Schlüssel=Wert)

| Schlüssel | Beispiel | Bedeutung |
|---|---|---|
| `ID` | `{B2729D85-2F1E-4D01-9AA5-CE2D6B728FB3}` | GUID der Playlist |
| `Name` | `Default` | Name der Registerkarte → Playlist-Name |
| `NameIsAutoSet` | `0` | 1 = Name wurde aus dem Inhalt erzeugt (SDK-Doku) |
| `ContentDuration` | `518000` | Summe der Dauern in ms (nur bei Inhalt) |
| `ContentFiles` | `5` | Anzahl Einträge |
| `ContentSize` | `91375990` | Summe der Dateigrößen in Byte |
| `PlaybackCursor` | `0` / `-1` | Lage des Wiedergabezeigers in der **Wiedergabereihenfolge** der Playlist (kann vom Eintragsindex abweichen, z. B. bei Zufall), −1 = keiner (SDK-Doku) |
| `PlaybackCursorAutoBookmark` | `0` | – |
| `Shuffled`, `UserReordered` | `0` | Flags |
| `Flags` (SETTINGS) | `2047` | Bitmaske der Ansichts-/Verhaltenseinstellungen, Bedeutung der Bits siehe §2a |
| `FormatMainLine`, `FormatSecondLine`, `GroupFormatLine` | `%IF(%Artist,%Artist - %Title,%Title)` | Anzeigeformate |

Laut SDK-Doku: `SUMMARY` steht immer zuerst; beide Abschnitte dürfen zusätzliche, fremde Schlüssel
enthalten (ignorieren). Weitere Schlüssel: `SortingTemplate` (Sortiervorlage), `Shuffled` (Wiedergabe-
reihenfolge gemischt), `UserReordered` (Reihenfolge von Hand geändert).

### 2a. Bits von `Flags`
Nach der SDK-Doku (XSPF-Erweiterungen, gleiche Einstellungen): 1 fortlaufende Titelnummern über Gruppen
hinweg · 2 Gruppen erlaubt · 4 Spalte Dauer · 8 Spalte Nummer · 16 Spalte Schalter (Wiedergabe-Schalter) ·
32 zweite Zeile · 64 globale Formatierung verwenden · 128 globale Gruppierung verwenden · 256 globales
Layout verwenden · 512 Auf-/Zuklapp-Knöpfe · 1024 Bewertung zeigen · 2048 Gruppen zusammenführen ·
4096 ungenutzte Gruppen zuklappen. (Beobachtet 2047 = alle Bits 1–1024.) Beim Import: nur 2, 4, 8, 32,
1024 auf entsprechende JamPlayer-Einstellungen abbilden, soweit vorhanden; Rest ignorieren.

JamPlayer übernimmt `Name` und `PlaybackCursor` (als markierten Eintrag); die Summen sind nur zur Prüfung
(nicht verlassen). Übrige Schlüssel ignorieren. Fehlender `Name` → Dateiname ohne Endung.

## 3. `CONTENT`

- Zeile beginnt mit `-` oder `+`: **Gruppenkopf** (Text = Gruppenwert nach `GroupFormatLine`, z. B.
  Ordner); `-` = aufgeklappt, `+` = zugeklappt (SDK-Doku). Beim Import ignorieren – JamPlayer gruppiert
  selbst; den Zustand zugeklappt optional übernehmen.
- Jede andere nicht leere Zeile: **ein Eintrag**, Felder durch `|` getrennt. Ein `|` innerhalb eines
  Werts wird beim Schreiben durch `_` ersetzt (beobachtet: Titel `Pipe|Test` → `Pipe_Test`); es gibt kein
  Escape. Anführungszeichen, `;`, `&` und Nicht-ASCII-Zeichen erscheinen unverändert.
- Beobachtete Felder (1-basiert; 27 Felder, das letzte leer):

| Nr. | Inhalt | Beobachtet |
|---|---|---|
| 1 | Dateipfad (Windows-Form) | `Z:\ref\own\audio\01 Morning Light.wav` |
| 2 | Titel | `Morning Light` |
| 3 | Interpret | |
| 4 | Album | |
| 5 | Album-Interpret | (ID3 `TPE2`) |
| 6 | Genre | |
| 7 | Jahr/Datum | `2026` |
| 8 | Titelnummer (ohne Gesamtzahl) | `7` aus `7/9` |
| 9 | CD-Nummer (ohne Gesamtzahl) | `2` aus `2/3` |
| 10 | Komponist | (`TCOM`) |
| 11 | Verlag | (`TPUB`) |
| 12 | Bitrate kbit/s | `1411` |
| 13 | Kanäle | `2` |
| 14 | Abtastrate Hz | `44100` |
| 15 | Dauer ms | `95000` |
| 16 | Dateigröße Byte | `16758158` |
| 17 | BPM | `123` (sonst `0`) |
| 18 | Wiedergabe-Schalter: `0` = beim automatischen Weiterschalten überspringen | `1` (SDK-Doku) |
| 19 | Lage in der Wiedergabereihenfolge der Playlist | `0`,`1`,… (SDK-Doku) |
| 20 | frei verwendbares Feld („Custom“) | (SDK-Doku) |
| 21 | Texter | (`TEXT`) |
| 22 | Stimmung („Mood“) | (SDK-Doku) |
| 23 | Bits je Sample | `16` |
| 24 | URL | (SDK-Doku) |
| 25 | Format-Kurzname | `WAV` |
| 26 | Kommentar | |
| 27 | leer (Zeile endet mit `|`) | |

- Laut SDK-Doku sind Zahlfelder 64-Bit-Ganzzahlen; Werte dürfen kein `|`, CR oder LF enthalten (der
  Schreiber ersetzt sie).
- Weitere Abschnitte laut SDK-Doku: `PREIMAGE` (Regeln einer intelligenten Playlist, hexkodiert,
  Inhalt programmspezifisch – beim Import ignorieren, Playlist als normale Playlist übernehmen) und
  beliebige fremde Abschnitte.
- Nicht im Eintrag: Bewertung (ID3 `POPM` wurde nicht übernommen), Dirigent, Copyright, ISRC.
- Datei ohne Tags: Felder 2–11 leer, technische Felder gefüllt.
- Nicht vorhandene Datei: Felder 2–11 leer, 12–17 `0`, 23 `0`, 25 leer.

## 4. Regeln für den Import in JamPlayer

1. Pfad umsetzen: `X:\a\b` → Laufwerksbuchstabe entfernen, `\` → `/`. Liegt die Datei unter dem
   gleichen relativen Teil neben der `.aimppl4` (gleicher Ordnername) oder unter einem in den
   Einstellungen angegebenen Wurzel-Ersatz, diesen Pfad nehmen; sonst **nicht verfügbarer Eintrag**
   mit dem umgesetzten Pfad. (Wine-Laufwerk `Z:` = `/`: `Z:\home\x.mp3` → `/home/x.mp3`.)
2. Feld 18 = `0` → Eintrag deaktiviert (JamPlayer-Funktion „Deaktivieren“); Feld 19 → Wiedergabe-
   reihenfolge, falls `Shuffled=1` (sonst ignorieren); Felder 21, 22 (Texter, Stimmung) als Metadaten.
2b. Felder 2–11, 15 als Vorgabe-Metadaten übernehmen, bis die Datei gelesen ist (wie `#EXTINF` bei M3U).
3. Zu wenige Felder: fehlende als leer behandeln; mehr Felder: ignorieren. Nicht-Zahlen in Zahlfeldern → 0.
4. Leere Playlist (kein `CONTENT`) → leere Playlist mit dem Namen.

## Testfälle (synthetisch nachbauen, keine fremden Dateien)

- Beispiel mit 5 Einträgen, Gruppenkopf, BOM, CRLF → 5 Einträge, Name `Default`, Cursor 0.
- Eintrag mit `_` im Titel bleibt `_` (keine Rückübersetzung).
- Leere Playlist; Datei ohne BOM in UTF-8; fehlende Datei → nicht verfügbar.
- Zeile mit 20 Feldern (verkürzt) → keine Panik.
