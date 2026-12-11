# Spec: Skin-Container ACS5

**Zweck:** Byte-Layout von Skin-Dateien mit der Endung `.acs5` bis zur Ebene einzelner Ressourcen
(Name, Typ, Rohdaten). Die Formate der Ressourcen selbst (Bilder, Layouts, Skripte, Schriften,
Sprachdateien) sind **nicht** Teil dieser Spec, siehe „Folge-Specs“.

**Stand:** 2026-12-11 · Spec-Team · Version 1

## Quellen
- Analyse von Skin-Dateien als Daten (Hexdump, Entropie, Strukturvergleich, Prüfung durch
  vollständiges Durchlaufen und Entpacken), erlaubt durch Projektentscheidung vom 2026-12-11
  (`docs/cleanroom/PROCESS.md` Regel 4, `docs/PLAN.md` §6).
- Stichprobe: öffentlicher Skin-Katalog von aimp.ru, lokal unter `testdata/thirdparty/skins/`
  (nicht eingecheckt), heruntergeladen am 2026-12-11. Katalog-IDs: 558 (Fantasy), 1246 (M5),
  1326 (K-2).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.
Untersucht wurden ausschließlich Skin-Dateien als Datenströme.

## Konventionen
- Alle Ganzzahlen Little-Endian. `u8`, `u16`, `u32` vorzeichenlos.
- `str16` = `u16 n` gefolgt von `n` UTF-16LE-Codeeinheiten (2·n Bytes), ohne Nullterminator.
  `n` zählt Codeeinheiten, nicht Zeichen (Surrogatpaare zählen doppelt).
- Offsets beziehen sich auf den Dateianfang, wenn nicht anders angegeben.

## 1. Dateikopf (unverschleiert, 11 + K Bytes)

| Offset | Typ | Inhalt |
|---|---|---|
| 0 | 4 Bytes | Signatur `41 43 53 35` („ACS5“) |
| 4 | u8 | in allen Proben 0 [UNBESTÄTIGT: Bedeutung unbekannt] |
| 5 | u32 | in allen Proben 500 (0x1F4); vermutlich Formatversion [UNBESTÄTIGT] |
| 9 | u8 | in allen Proben 0 [UNBESTÄTIGT] |
| 10 | u8 | K = Schlüssellänge, in allen Proben 16 |
| 11 | K Bytes | Schlüssel |

Ein Leser soll Dateien mit anderer Signatur ablehnen. Abweichende Werte bei Offset 4, 5 oder 9
sollen als Warnung gemeldet, aber nicht abgelehnt werden. K = 0 ist ungültig.

## 2. Verschleierung

Alle Bytes ab Offset `S = 11 + K` bis zum Dateiende sind mit dem Schlüssel per XOR verknüpft.
Der Schlüsselindex ergibt sich aus der **absoluten Dateiposition**:

```
klar[p] = datei[p] XOR schlüssel[p mod K]     für alle p ≥ S
```

Es gibt keine Ausnahme für einen unvollständigen letzten Block (geprüft an einer Datei, deren
Nutzdatenlänge kein Vielfaches von K ist). Der entschlüsselte Strom („Nutzdaten“) beginnt bei S;
alle weiteren Offsets in dieser Spec beziehen sich auf die Nutzdaten.

## 3. Nutzdaten

```
u32      L                 Länge des Info-Blocks in Bytes
L Bytes  Info-Block        (Abschnitt 4)
u32      N                 Anzahl der Ressourcen
N ×      Ressource         (Abschnitt 5), lückenlos hintereinander
```

Nach der letzten Ressource endet die Datei genau (in allen Proben 0 Restbytes). Ein Leser soll
überzählige Bytes als Warnung melden und fehlende Bytes als Fehler behandeln.

## 4. Info-Block

```
str16    Name des Skins
str16    Autor
str16    Beschreibung (mehrzeilig, Zeilenende CR LF)
u8       Vorschau vorhanden (in allen Proben 1)
...      Vorschaubild: vollständige BMP-Datei („BM“…), Rest des Blocks
```

- In allen Proben ist die Vorschau ein BMP mit 40-Byte-Infokopf, 120 × 90 Pixel, 32 Bit,
  unkomprimiert, unten beginnend (positive Höhe), 43254 Bytes. Ob 120 × 90 fest ist: [UNBESTÄTIGT].
- Das Byte vor dem Bild als „vorhanden“-Kennzeichen ist eine Vermutung; mit dem Wert 0 wurde keine
  Probe gesehen [UNBESTÄTIGT]. Ein Leser soll bei 0 kein Bild erwarten und den Rest des Blocks
  ignorieren.
- Der Leser darf sich nicht auf das Feld `bfSize` des BMP verlassen, um das Blockende zu finden:
  maßgeblich ist L. Ist das Bild kürzer als `bfSize` (siehe ACS3, Spec `skin-container-acs3-acs4.md`
  §4), gelten fehlende Pixel als transparent.

## 5. Ressource

```
str16    Name
u8       Typ               (Tabelle unten)
u32      U                 Größe der Daten nach dem Entpacken
u8       Z                 0 = gespeichert, 1 = zlib-komprimiert
falls Z = 1:
  u32    C                 Länge des komprimierten Datenstroms
  C Bytes                  zlib-Strom (RFC 1950: Kopf, Deflate, Adler-32)
falls Z = 0:
  U Bytes                  Daten unverändert
```

- Bei Z = 1 muss das Entpacken genau U Bytes liefern und die Adler-32-Prüfsumme stimmen; sonst ist
  die Ressource fehlerhaft. Ein Leser soll fehlerhafte Ressourcen melden und überspringen können,
  ohne den ganzen Skin abzulehnen (C erlaubt das Weiterlesen).
- Andere Werte für Z als 0/1 wurden nicht gesehen; ein Leser soll sie als Fehler melden.
- Namen sind innerhalb eines Typs in allen Proben eindeutig; zwischen Typen kommen gleiche Namen
  vor (z. B. „AIMPMainForm“ als Typ 3 und Typ 7). **Schlüssel einer Ressource ist daher (Typ, Name).**
- Groß-/Kleinschreibung bei Namen: [UNBESTÄTIGT]; der Leser soll Namen unverändert speichern und
  Suchen ohne Beachtung der Groß-/Kleinschreibung anbieten.

### Ressourcentypen (beobachtet)

| Typ | Z in Proben | Beginn der entpackten Daten | Bedeutung (aus Namen und Inhalt abgeleitet) | Anzahl in Proben |
|---|---|---|---|---|
| 1 | 0 | `ACLIMG32` | Bild/Textur (Namen wie `*.Skin`, `*.Texture`, `*.Skin-120`, `*.Skin-144`, `*.Skin-192`) | 291 / 2149 / 556 |
| 2 | 1 | `SXML` | Bildbeschreibung (Namen wie Typ 1, z. B. `*.Skin`, `*.DarkResource`) [UNBESTÄTIGT] | 1 / 294 / 37 |
| 3 | 1 | `SXML` | Formular-/Layout-Beschreibung (Namen wie `AIMPMainForm`, `ContextMenu`, `LyricsFrame`) | 11 / 14 / 12 |
| 4 | 1 | `00 01 00 00` | Schrift (TrueType; Namen sind Schriftnamen, teils mit `.ttf`) | 3 / 10 / 3 |
| 6 | 1 | `FF FE` | Sprachdatei, UTF-16LE mit BOM, INI-artig (`[`…) | 2 / 2 / 2 |
| 7 | 1 | `FSXM` | Skript (Namen wie `*_Handler`, `*_Counter`, `*Helper`) | 13 / 24 / 25 |

(Anzahlen in der Reihenfolge Fantasy / M5 / K-2.) Typ 5 und Typen über 7 kamen nicht vor. Ein
Leser soll unbekannte Typen mit Name und Rohdaten erhalten (für verlustfreies Neuschreiben im
Skin-Editor) und eine Warnung ausgeben.

Die Endung von Bildnamen (`.Skin-120`/`-144`/`-192`) bezeichnet vermutlich DPI-Varianten
(120/144/192 dpi = 125/150/200 %) [UNBESTÄTIGT]; Details gehören in `skin-resources.md`.

## 6. Schreiben (für den Skin-Editor)
- Ein Schreiber soll K = 16 und einen zufälligen Schlüssel verwenden; die Werte bei Offset 4/5/9
  wie in den Proben (0, 500, 0).
- Ob AIMP Dateien mit anderen Schlüssellängen oder mit Z = 0 für Typen ≠ 1 akzeptiert:
  [UNBESTÄTIGT] – bis zur Prüfung am Original genau die beobachtete Kombination schreiben.
- Kompressionsstufe beliebig (die Proben verwenden zlib-Kopf `78 DA`).

## Offene Punkte
1. Bedeutung der Kopfbytes 4 und 9; ob 500 eine Versionsnummer ist.
2. Info-Block: Bedeutung des Bytes vor dem Vorschaubild; Verhalten ohne Vorschau.
3. Typ 2: genaue Rolle der `SXML`-Beschreibungen neben den Bildern des Typs 1.
4. Ob die Reihenfolge der Ressourcen bedeutsam ist (in den Proben: zuerst alle Typ 1, dann aufsteigend
   nach Typ [UNBESTÄTIGT]).
5. Prüfung mit selbst erstellten Skins aus dem offiziellen Skin-Editor (Referenzumgebung unter Wine).

## Folge-Specs
- `skin-resources.md`: Formate `ACLIMG32` (Typ 1) und die Bildbeschreibungen (Typ 2).
- `skin-object-model.md` / `skin-binary-xml.md`: Format `SXML` (Typ 2/3).
- `skin-script.md`: Format `FSXM` (Typ 7).
- Sprachdateien (Typ 6): `config-files.md`.

## Testfälle
Eingecheckt werden dürfen nur selbst erzeugte Dateien (`testdata/own/`). Das
Implementierungs-Team erzeugt dafür synthetische ACS5-Dateien nach dieser Spec:
1. Minimaler Skin: 0 Ressourcen, Info-Block mit 3 Zeichenketten (inkl. Nicht-ASCII, z. B. „©“ und
   Kyrillisch) und 120 × 90-BMP → Name/Autor/Beschreibung/Vorschau werden gelesen.
2. Je eine Ressource jedes Typs, Typ 1 gespeichert, die anderen komprimiert → Typ, Name, Daten.
3. Nutzdatenlänge kein Vielfaches von 16 → Entschlüsselung bis zum letzten Byte korrekt.
4. Gleicher Name bei zwei Typen → beide Ressourcen getrennt abrufbar.
5. Beschädigter zlib-Strom (Adler-32 falsch, falsche Länge U) → Fehler für diese Ressource,
   übrige Ressourcen lesbar.
6. Abgeschnittene Datei → Fehler mit Angabe der Ressource, kein Absturz, keine Panik.
7. Falsche Signatur, K = 0, L oder N über Dateigröße → Fehler, keine großen Vorab-Allokationen.
8. Lesen → Schreiben → Lesen ergibt identische Ressourcen (Typ, Name, Daten, Reihenfolge).

Lokaler Kompatibilitätstest (nur mit Dateien unter `testdata/thirdparty/`, nicht in `make ci`):
alle Proben vollständig lesbar mit 0 Restbytes und 0 Prüfsummenfehlern; erwartete Ressourcenzahl
Fantasy 321, M5 2493, K-2 635.
