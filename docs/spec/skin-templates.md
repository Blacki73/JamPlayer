# Spec: Textvorlagen (`TextFormat`) und Textauszeichnung

**Zweck:** Vorlagen, mit denen Text-Ausgänge formatiert werden: das Attribut `TextFormat` an
Bindings, Vorlagen-Eigenschaften von Elementen und die BB-Codes in Textfeldern.

**Stand:** 2026-12-18 · Spec-Team · Version 0.4 (v0.4: Makroname = ganzer Name, §3; v0.3: Kurzformen und Werteformate beobachtet, unbekannte Makros, §3; v0.2: Makroliste aus AIMP, §3)

## Quellen
- Hilfe des AIMP Skin Editors 5.40, gelesen am 2026-12-12 in der Referenzumgebung (öffentliche
  Dokumentation, PROCESS.md Regel 4), sinngemäß wiedergegeben. Benutzte Seiten:
  - `bindings_functions` (Abschnitt Makros)
  - `bindings_service_types`
  - `macro_time`
  - `bbcodes`
  - `bindings_text_example3`/`4`
- AIMP-Hilfe, Seite `faq_templates`: Die vollständige Makroliste zeigt das Programm im
  Kontextmenü jedes Vorlagenfelds.
- Alle `TextFormat`-Werte der Stichprobe als Daten: 16 verschiedene.
- v0.2: Makroliste, die AIMP 5.40 im Einstellungsdialog anzeigt (Playlist → Templates,
  Info-Knopf; Untermenüs General, Case, Conditions, Strings, Meta, File, Stats). Abgelesen am
  2026-12-12 in der Referenzumgebung per Bildschirmfoto der Benutzeroberfläche. Namen und
  Argumente übernommen, Beschreibungen sinngemäß.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Grundform
Eine Vorlage ist Text mit Makros. Ein Makro beginnt mit `%`, danach folgt ein Name aus Buchstaben
und Ziffern, optional mit Argumenten in `( … )`, getrennt durch `,`. Argumente sind selbst
Vorlagen, Verschachtelung ist also erlaubt:
`%Replace(%IF(%R,%R,),;,%Char(44) )`. Alles andere ist wörtlicher Text, auch Leerzeichen am Ende.

Beispiele aus der Stichprobe:
- `%IF(%Title,%Title,%FileName)`
- `%IF(%Artist,%Artist,@Lng:41;) - %Title`
- `%time(HMS;:;Z)`
- `%UserTemplate1`
- Reiner Text ohne Makro, z. B. `Close`

Ein Ausgang kann zwei Arten von Text-Dienst haben (laut Hilfe):
- **Text:** Nur `%v` steht für den gelieferten Wert.
- **Text (Formatting supports):** Zusätzlich gibt es die Titelmakros (§3).

Lokalisierte Texte: `@Lng:<Nummer>;` wird durch Eintrag Nummer der aktiven Sprachressource ersetzt
[UNBESTÄTIGT: Ressource und Zählweise, → Spec Sprachdateien].

Zeichen, die sonst Syntax wären, gibt man über `%Char(44)` (Komma) ein. Ein Maskierzeichen ist
nicht beobachtet.

## 2. Funktionsmakros (laut Hilfe)
| Makro | Ergebnis |
|---|---|
| `%Caps(X)` | jedes Wort mit großem Anfangsbuchstaben |
| `%Case(A, B, …)` | erstes nicht leeres Argument |
| `%Char(X)` | Zeichen mit dem Code X |
| `%Format(A, B)` | Zahl B nach Formatbeschreibung A (Delphi `FormatFloat` [UNBESTÄTIGT]) |
| `%IF(X, A, B)` | Ist X Text: A, wenn X nicht leer ist, sonst B. Ist X Zahl: A, wenn X ≠ 0, sonst B |
| `%IFEqual(X1, X2, A, B)` | A bei X1 = X2, sonst B; Text oder Zahl |
| `%IFGreater(X1, X2, A, B)` | A bei X1 > X2 |
| `%IFGreaterOrEqual(X1, X2, A, B)` | A bei X1 ≥ X2 |
| `%Length(X)` | Länge |
| `%Low(X)`, `%Up(X)` | klein- bzw. großgeschrieben |
| `%Replace(X, A, B)` | jedes A in X durch B ersetzen |
| `%StrLeft(A, n)`, `%StrRight(A, n)` | erste bzw. letzte n Zeichen |
| `%StrCopy(A, p, n)` | n Zeichen ab Position p (1-basiert) |
| `%StrPos(A, X)` | Position von A in X, 1-basiert; 0 = nicht enthalten |
| `%StrTrim(A)` | Leerraum vorne und hinten entfernen |
| `%Transliterate(A)`, `%Detransliterate(A)` | Kyrillisch ↔ Lateinisch [UNBESTÄTIGT: Tabelle] |

Ob Zahl oder Text verglichen wird, wenn beide Argumente wie Zahlen aussehen, ist [UNBESTÄTIGT].
Vorschlag: numerisch.

## 3. Makros laut AIMP-Oberfläche (v0.2)
Die Liste stammt aus dem Vorlagenfeld der Playlist-Sortierung. Dass in Skin-Vorlagen dieselben
Makros gelten, ist [UNBESTÄTIGT], liegt aber nahe; die Hilfe verweist für die Liste auf genau diese
Oberfläche.

**Titeldaten (Meta):**

| Makro | Inhalt |
|---|---|
| `%Album` | Album |
| `%AlbumArtist` | Album-Interpret |
| `%Artist` | Interpret |
| `%BitDepth` | Bittiefe |
| `%Bitrate` | Bitrate |
| `%BPM` | Schläge pro Minute |
| `%Channels` | Kanalzahl |
| `%Comment` | Kommentar |
| `%Composer` | Komponist |
| `%DiskNumber` | Nummer der CD |
| `%Duration` | Dauer |
| `%Genre` | Genre |
| `%Index` | Position in der Liste |
| `%Lyricist` | Textdichter |
| `%Mood` | Stimmung |
| `%Publisher` | Verlag |
| `%SampleRate` | Abtastrate |
| `%Title` | Titel |
| `%Total` | Anzahl Einträge der Liste |
| `%TrackNumber` | Titelnummer |
| `%Year` | Erscheinungsjahr |

**Statistik (Stats):**

| Makro | Inhalt |
|---|---|
| `%LastPlayDate` | Datum der letzten Wiedergabe |
| `%LastPlayTime` | Uhrzeit der letzten Wiedergabe |
| `%Mark` | Bewertung durch den Benutzer |
| `%PlayCount` | Anzahl Wiedergaben |
| `%Rating` | automatische Bewertung |

**Datei (File):**

| Makro | Inhalt |
|---|---|
| `%ExtractFileExt(A)` | Endung des Dateinamens A |
| `%RemoveFileExt(A)` | A ohne Endung |
| `%FileCreatedDate`, `%FileCreatedTime`, `%FileCreatedDateAndTime` | Erstellungszeitpunkt der Datei |
| `%FileModifiedDate`, `%FileModifiedTime`, `%FileModifiedDateAndTime` | Änderungszeitpunkt der Datei |
| `%FileDir(..)` | Pfad des Elternverzeichnisses |
| `%FileParentDir(..)` | Name des Elternverzeichnisses; mit Argument die Verschachtelungsebene |
| `%FileFormat` | Dateiformat |
| `%FileName(..)` | Dateiname |
| `%FileSize` | Dateigröße |

Ergänzungen zu §2:

| Makro | Inhalt |
|---|---|
| `%Custom` | (General) [UNBESTÄTIGT: Bedeutung] |
| `%Dec(A,B)` | A um B vermindert |
| `%Inc(A,B)` | A um B erhöht |
| `%Random(..)` | Zufallszahl von 1 bis zum Argument |
| `%Today(..)` | aktuelles Datum und Uhrzeit, Vorgabeformat `yyyy.MM.dd hh:mm:ss` |
| `%Caps2(A)` | wie `%Caps`, ignoriert aber die Schreibweise der Quelle (alles außer Wortanfängen klein) |
| `%PrefixToTail(A)` | Artikel „The“ bzw. „A“ vom Anfang ans Ende verschieben |
| `%PrefixTrim(A)` | Artikel „The“ bzw. „A“ am Anfang entfernen |
| `%Remove(A, B1, B2, …)` | alle Bᵢ aus A entfernen |
| `%ReplaceEx(A, B1, C1, B2, C2, …)` | mehrere Ersetzungen Bᵢ → Cᵢ |
| `%StrTrimDiacritic(A)` | diakritische Zeichen entfernen |

Beim Sortieren kehrt `%!` vor einem Makro die Reihenfolge um.

**Kurzformen und Werte (v0.3, beobachtet; ersetzt die Vermutungen aus v0.2):**
Testskin `JAMTEST-TM` (Pandemic mit 62 `TextDisplay`-Elementen, je Vorlage `X=[%X]`, gebunden an
`prvPlayingFileInfo.FileInfo`), AIMP pausiert bei 0:05 im Titel `01 Morning Light.wav` aus den
eigenen Testdateien (44,1 kHz, 16 Bit, Stereo, 95 s, 16 758 158 Bytes, RIFF-INFO-Tags: Titel
„Morning Light“, Interpret „Jam Test Band“, Album „First Album“, Titelnummer 1, Jahr 2026,
Genre „Test“).

| Makro | Wert im Beispiel | Regel |
|---|---|---|
| `%A`, `%Album` | `First Album` | Album |
| `%R`, `%Artist` | `Jam Test Band` | Interpret (v0.2-Vermutung `%A` = Interpret ist **falsch**) |
| `%T`, `%Title` | `Morning Light` | Titel |
| `%Y`, `%Year` | `2026` | Jahr |
| `%G`, `%Genre` | `Test` | Genre |
| `%B`, `%Bitrate`, `%BitRate` | `1411 kbps` | Bitrate in kbit/s, ganzzahlig, + ` kbps` (1 411,2 → 1411; Rundung [UNBESTÄTIGT]) |
| `%H`, `%SampleRate` | `44 kHz` | Abtastrate in kHz, ganzzahlig, + ` kHz` (44 100 → 44; abgeschnitten oder gerundet [UNBESTÄTIGT]) |
| `%C`, `%Channels` | `Stereo` | 2 → `Stereo`, 1 → `Mono` [UNBESTÄTIGT], andere [UNBESTÄTIGT] |
| `%S`, `%FileSize` | `15.98 MB` | Bytes / 1 048 576, zwei Nachkommastellen, Punkt, + ` MB`; kleinere Einheiten [UNBESTÄTIGT]. Weitere Belege aus der Playlist: 22 050 156 → `21.03 MB`, 8 290 954 → `7.91 MB`, Summe → `87.14 MB` (gerundet) |
| `%L`, `%Duration` | `1:35` | Dauer m:ss; ab 1 h h:mm:ss [UNBESTÄTIGT] |
| `%E`, `%FileFormat` | `WAV` | Formatname, hier = Dateiendung in Großbuchstaben [UNBESTÄTIGT für andere Formate] |
| `%F`, `%FileName` | `01 Morning Light` | Dateiname ohne Endung |
| `%D`, `%FileDir` | `Z:\ref\own\audio` | Ordner ohne abschließenden Trenner; JamPlayer: Linux-Pfad mit `/` |
| `%BitDepth` | `16 bit` | Bittiefe + ` bit` |
| `%TrackNumber` | `1` | Titelnummer ohne führende Null |
| `%Index` | `01` | Position, zweistellig mit führender Null (Regel für > 99 [UNBESTÄTIGT]) |
| `%PlayCount`, `%Rating` | `-` | ohne Bibliotheksdaten `-` |
| `%M`, `%AlbumArtist`, `%Comment`, `%Total` | leer | bekannt, hier ohne Wert |
| `%I %J %K %N %O %P %Q %U %V %W %X %Z`, `%Codec`, `%FileExt`, `%FilePath`, `%v` | – | **unbekannt** |

- **Unbekanntes Makro:** Die Ausgabe endet an dieser Stelle; der Rest der Vorlage entfällt
  (`I=[%I]` → `I=[`). Das gilt auch für `%v` in Vorlagen an `FileInfo`.
- **Ohne laufende Datei** (gestoppt): Ein an `prvPlayingFileInfo.FileInfo` gebundenes Element
  zeigt **nichts**, auch nicht den festen Text der Vorlage (beobachtet, `PL-TM`).
- **Makroname (v0.4):** Der Name reicht nach `%` bis zum ersten Zeichen, das weder Buchstabe noch
  Ziffer ist; verglichen wird ohne Groß-/Kleinschreibung. Nur der ganze Name zählt, kein Präfix:
  `%Rating` ergab `-` (nicht Interpret + `ating`), `%Codec` und `%FileExt` sind unbekannt (nicht
  `%C` + `odec`). Beobachtet, Antwort 129.

## 4. Zeitmakro `%time(Teile;Trenner;Schalter)`
Gilt nur für zeitbasierte Dienste, etwa Wiedergabeposition und Systemzeit. Ohne Vorlage ist die
Ausgabe `HH:MM:SS`.
- **Teile:** Folge aus `D` (Tage), `H` (Stunden), `M` (Minuten), `S` (Sekunden) und `Z`
  (Millisekunden).
- **Trenner:** beliebiger Text zwischen D, H, M und S. Vor den Millisekunden steht immer `.`.
- **Schalter:** `Z` unterdrückt führende Nullen.

Verhalten nach den Beispielen der Hilfe:
- Die größte angeforderte Einheit läuft nicht über: Mit `MS` werden 1:05:21 zu `65:21`.
- Ohne `Z` haben alle Teile zwei Stellen, Millisekunden drei: `00:00:34`, `00:34.307`.
- Mit `Z` fallen führende Teile weg, die 0 sind, und der erste verbliebene Teil hat keine führende
  Null: 34 s → `0:34`, 20:43 → `20:43`, 1:05:21 → `1:05:21`. Mindestens Minuten und Sekunden
  bleiben stehen [UNBESTÄTIGT: genaue Regel für den kleinsten Fall].

## 5. BB-Codes in Textfeldern
Textfelder (Eigenschaft für Text mit Formatierung [UNBESTÄTIGT: welche Elemente]) verstehen:

| Code | Wirkung |
|---|---|
| `[B]…[/B]` | fett |
| `[I]…[/I]` | kursiv |
| `[U]…[/U]` | unterstrichen |
| `[S]…[/S]` | durchgestrichen |
| `[COLOR=#RRGGBB]…[/COLOR]` | Textfarbe |
| `[BACKCOLOR=#RRGGBB]…[/BACKCOLOR]` | Hintergrundfarbe |
| `[URL=Adresse]…[/URL]` | Verweis, öffnet die Adresse |

Groß-/Kleinschreibung der Codes, Verschachtelung und Verhalten bei fehlendem Schluss-Code:
[UNBESTÄTIGT]. Vorschlag: ohne Beachtung der Groß-/Kleinschreibung, verschachtelbar, ein offener
Code gilt bis zum Textende.

## Testfälle
1. Alle 16 Vorlagen der Stichprobe als synthetische Vorlagen mit einem Test-Titel, darunter
   leere und gefüllte Felder (`%IF` greift in beide Zweige).
2. `%time` mit allen Beispielen aus §4 (34 s, 20:43, 1:05:21, 65:21.851) mit und ohne `Z`.
3. Verschachtelung `%Replace(%Up(%IF(%A,«%A»,)),;,%Char(46) )` ergibt den erwarteten Text.
4. BB-Codes: Verschachtelung `[B][I]x[/I][/B]`, Farbe, fehlender Schluss-Code.
5. Fehler: `%IF(` ohne Schluss → Text wörtlich ausgeben, Warnung.

## Nachtrag (2026-12-31): Vorgaben der Benutzervorlagen `%UserTemplate1`…`5`
Die Referenz hat diese Vorlagen fest eingebaut (in keiner Einstellungsseite und keinem Profil
gefunden). Vorgaben aus der Anzeige mit dem Testtitel (Jam Test Band – Morning Light, Album
„First Album“, WAV 44,1 kHz, 1411 kbps, 16 bit, Stereo) in Charm und M5 [UNBESTÄTIGT: genaue
Makros, Leerfälle]:
| Vorlage | angezeigt | Vorgabe |
|---|---|---|
| `%UserTemplate1` | „Morning Light“ | `%IF(%Title,%Title,%FileName)` |
| `%UserTemplate2` | „Jam Test Band“ | `%Artist` |
| `%UserTemplate3` | „First Album“ | `%Album` |
| `%UserTemplate4` | „Jam Test Band - First Album“ | `%IF(%Artist,%Artist,) - %Album` |
| `%UserTemplate5` | „WAV, 44 kHz, 1411 kbps, 16 bit, Stereo“ | `%FileFormat, %SampleRate, %BitRate, %BitDepth, %Channels` |

