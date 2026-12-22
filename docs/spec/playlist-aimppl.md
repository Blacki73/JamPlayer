# Spec: Playlist-Datei `.aimppl4` (v0.1)

Stand: 2026-12-22. Quelle: Dateien, die die Referenzumgebung beim Beenden in `Profile/PLS/` schreibt,
als Daten gelesen (eigene Test-WAVs unter `spec-ref/own/audio*`, Beenden über das Fenster, keine
Programmanalyse). Ziel: JamPlayer **liest** solche Dateien (Import); Schreiben ist nicht verlangt.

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
| `NameIsAutoSet` | `0` | 1 = Name automatisch vergeben [UNBESTÄTIGT] |
| `ContentDuration` | `518000` | Summe der Dauern in ms (nur bei Inhalt) |
| `ContentFiles` | `5` | Anzahl Einträge |
| `ContentSize` | `91375990` | Summe der Dateigrößen in Byte |
| `PlaybackCursor` | `0` / `-1` | Index des aktuellen Eintrags, −1 = keiner |
| `PlaybackCursorAutoBookmark` | `0` | – |
| `Shuffled`, `UserReordered` | `0` | Flags |
| `Flags` (SETTINGS) | `2047` | Bitmaske der Playlist-Einstellungen [UNBESTÄTIGT] |
| `FormatMainLine`, `FormatSecondLine`, `GroupFormatLine` | `%IF(%Artist,%Artist - %Title,%Title)` | Anzeigeformate |

JamPlayer übernimmt `Name` und `PlaybackCursor` (als markierten Eintrag); die Summen sind nur zur Prüfung
(nicht verlassen). Übrige Schlüssel ignorieren. Fehlender `Name` → Dateiname ohne Endung.

## 3. `CONTENT`

- Zeile beginnt mit `-`: **Gruppenkopf** (Text = Gruppenwert nach `GroupFormatLine`, z. B. Ordner).
  Beim Import ignorieren – JamPlayer gruppiert selbst.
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
| 18 | unbekannt, stets `1` | [UNBESTÄTIGT] |
| 19 | laufende Nummer ab 0 je Datei | `0`,`1`,… [UNBESTÄTIGT: Bedeutung] |
| 20 | unbekannt, leer | |
| 21 | Texter | (`TEXT`) |
| 22 | unbekannt, leer | |
| 23 | Bits je Sample | `16` |
| 24 | unbekannt, leer | |
| 25 | Format-Kurzname | `WAV` |
| 26 | Kommentar | |
| 27 | leer (Zeile endet mit `|`) | |

- Nicht im Eintrag: Bewertung (ID3 `POPM` wurde nicht übernommen), Dirigent, Copyright, ISRC.
- Datei ohne Tags: Felder 2–11 leer, technische Felder gefüllt.
- Nicht vorhandene Datei: Felder 2–11 leer, 12–17 `0`, 23 `0`, 25 leer.

## 4. Regeln für den Import in JamPlayer

1. Pfad umsetzen: `X:\a\b` → Laufwerksbuchstabe entfernen, `\` → `/`. Liegt die Datei unter dem
   gleichen relativen Teil neben der `.aimppl4` (gleicher Ordnername) oder unter einem in den
   Einstellungen angegebenen Wurzel-Ersatz, diesen Pfad nehmen; sonst **nicht verfügbarer Eintrag**
   mit dem umgesetzten Pfad. (Wine-Laufwerk `Z:` = `/`: `Z:\home\x.mp3` → `/home/x.mp3`.)
2. Felder 2–11, 15 als Vorgabe-Metadaten übernehmen, bis die Datei gelesen ist (wie `#EXTINF` bei M3U).
3. Zu wenige Felder: fehlende als leer behandeln; mehr Felder: ignorieren. Nicht-Zahlen in Zahlfeldern → 0.
4. Leere Playlist (kein `CONTENT`) → leere Playlist mit dem Namen.

## Testfälle (synthetisch nachbauen, keine fremden Dateien)

- Beispiel mit 5 Einträgen, Gruppenkopf, BOM, CRLF → 5 Einträge, Name `Default`, Cursor 0.
- Eintrag mit `_` im Titel bleibt `_` (keine Rückübersetzung).
- Leere Playlist; Datei ohne BOM in UTF-8; fehlende Datei → nicht verfügbar.
- Zeile mit 20 Feldern (verkürzt) → keine Panik.
