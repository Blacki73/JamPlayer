# Spec: AIMP-Erweiterungen in XSPF-Playlists (v0.1)

**Stand:** 2026-12-24 · Spec-Team · Entwurf

## Quellen
- AIMP-SDK 5.40, Dokument „AIMP Extensions for XSPF“, in eigenen Worten wiedergegeben
  (`docs/cleanroom/PROCESS.md` 4a).
- XSPF 1 (xspf.org): Erweiterungen über `<extension application="…">` in `<playlist>` und `<track>`.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien.

**Ziel:** JamPlayer liest XSPF-Dateien, die AIMP geschrieben hat, und übernimmt die zusätzlichen Angaben.
Unbekannte Erweiterungen werden wie bisher übersprungen. Schreiben der Erweiterungen ist **nicht**
verlangt (Rückfrage, falls gewünscht).

## 1. Namensraum
Alle Elemente liegen im Namensraum `http://www.aimp.ru/playlist/ns/0/` (übliches Präfix `aimp`).
Die Art der Erweiterung steht im Attribut `application` von `<extension>`:

| Ort | `application` | Inhalt |
|---|---|---|
| `<playlist>` | `http://www.aimp.ru/playlist/summary/0` | Zusammenfassung (§2) |
| `<playlist>` | `http://www.aimp.ru/playlist/settings/0` | Ansichtseinstellungen (§3) |
| `<playlist>` | `http://www.aimp.ru/playlist/preimage/0` | Regeln einer intelligenten Playlist (§6) |
| `<track>` | `http://www.aimp.ru/playlist/track/0` | technische Angaben des Eintrags (§4) |
| `<track>` | `http://www.aimp.ru/playlist/group/0` | Beginn einer Gruppe (§5) |

## 2. Zusammenfassung
Schlüssel-Wert-Paare als Elemente `prop` mit Attribut `name`, Wert als Text. Die Schlüssel entsprechen
`SUMMARY` in `playlist-aimppl.md` §2 (`ID`, `Name`, `NameIsAutoSet`, `ContentDuration` ms,
`ContentFiles`, `ContentSize` Byte, `PlaybackCursor`, `PlaybackCursorAutoBookmark`, `SortingTemplate`,
`Shuffled`, `UserReordered`); fremde Schlüssel sind erlaubt. Steht laut Doku vor der Titelliste.
Import: `Name` → Playlist-Name (Vorrang vor `<title>`? [UNBESTÄTIGT; Vorschlag: `<title>` zuerst, sonst
`Name`]); `PlaybackCursor` wie bei AIMPPL.

## 3. Ansichtseinstellungen
Ebenfalls `prop`-Paare: `FormatMainLine`, `FormatSecondLine`, `GroupFormatLine` (Vorlagen) und
`Flags` (Bitmaske wie `playlist-aimppl.md` §2a). Import wie dort.

## 4. Angaben eines Eintrags
Je ein Element im AIMP-Namensraum mit dem Wert als Text:

| Element | Typ | Bedeutung |
|---|---|---|
| `bits` | Ganzzahl | Bits je Sample |
| `chans` | Ganzzahl | Kanäle |
| `samplerate` | Ganzzahl | Abtastrate Hz |
| `size` | Ganzzahl (64 Bit) | Dateigröße Byte |
| `format` | Text | lesbarer Formatname (z. B. MP3) |
| `clipStart`, `clipFinish` | Gleitkomma, Sekunden | Ausschnitt einer Datei (CUE, Kapitel); immer als Paar; Differenz = Dauer |
| `fileURI` | Text | programminterne Adresse, nur zur Beschleunigung – **ignorieren** |
| `state` | Ganzzahl | Wert 10 = beim automatischen Weiterschalten überspringen |
| `queueIndex` | Ganzzahl | Lage in der Wiedergabereihenfolge |

Import: `clipStart`/`clipFinish` → Eintrag als Ausschnitt der Datei (wie CUE-Eintrag); `state` = 10 →
Eintrag deaktiviert; technische Werte nur als Vorgabe bis zum Lesen der Datei.

## 5. Gruppenbeginn
Steht an dem Eintrag, mit dem eine neue Gruppe beginnt: `title` (Text) und `state` (0 oder leer =
unbestimmt, 1 = aufgeklappt, 2 = zugeklappt). Import: ignorieren (JamPlayer gruppiert selbst), Zustand
zugeklappt optional übernehmen.

## 6. Intelligente Playlist
Inhalt programmspezifisch, abhängig von der Art der Regel. Import: ignorieren, Playlist als normale
Playlist übernehmen.

## Testfälle (synthetisch)
1. XSPF mit Zusammenfassung (`Name`, `PlaybackCursor` 1) und drei Einträgen → Name, Cursor.
2. Eintrag mit `clipStart` 10,5 und `clipFinish` 70,5 → Ausschnitt 60 s ab 10,5 s.
3. Eintrag mit `state` 10 → deaktiviert; `fileURI` vorhanden → ohne Wirkung.
4. Fremde `application` und fremder Namensraum → übersprungen, keine Warnung.
5. `clipStart` ohne `clipFinish` → Eintrag als ganze Datei.
