# Spec: Skin-Container ACS3, ACS4 (und ACS2)

**Zweck:** Byte-Layout der älteren Skin-Container `.acs3` und `.acs4` bis zur Ebene einzelner
Ressourcen (Name, Rohdaten), dazu im Anhang das noch ältere `.acs2`. Die Formate der Ressourcen
selbst sind nicht Teil dieser Spec. Das Umwandeln in ACS5 (Feature „ACS3/ACS4 laden inkl.
Umwandlung“) braucht zusätzlich die Ressourcen-Specs.

**Stand:** 2026-12-11 · Spec-Team · Version 1

## Quellen
- Analyse von Skin-Dateien als Daten (Hexdump, Entropie, Strukturvergleich, Prüfung durch
  vollständiges Entpacken inkl. Prüfsumme), erlaubt durch Projektentscheidung vom 2026-12-11
  (`docs/cleanroom/PROCESS.md` Regel 4, `docs/PLAN.md` §6).
- Stichprobe: öffentlicher Skin-Katalog von aimp.ru, lokal unter `testdata/thirdparty/skins/`
  (nicht eingecheckt), heruntergeladen am 2026-12-11. Katalog-IDs:
  - ACS3 Variante A: 93, 334, 336, 341, 342, 345, 498
  - ACS3 Variante B: 566, 576, 579, 580
  - ACS4: 941 (2 Dateien), 1068, 1071, 1073, 1075, 1076
  - ACS2: 101–105

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.
Untersucht wurden ausschließlich Skin-Dateien als Datenströme.

## Konventionen
Wie `skin-container-acs5.md`: Little-Endian; `str16` = `u16 n` + n UTF-16LE-Codeeinheiten.
`MAGIC = 0x41435333`.

## 1. Varianten

Die Datei beginnt mit 4 Bytes Signatur und einem Byte V. Die Kombination bestimmt die Variante:

| Signatur | V | Variante | Info-Block | Größenfeld vor zlib | Ressourcen beginnen typisch mit |
|---|---|---|---|---|---|
| `ACS3` | 2 | A (ältere ACS3) | nein | nein | `MySk`, `<?xml`, `BM`, `FF FE`, `00 01 00 00` |
| `ACS3` | 6 | B (neuere ACS3) | ja | nein | `ASEI`, `<?xml`, `BM`, `00 01 00 00` |
| `ACS4` | 0 | ACS4 | ja | ja | `ACLIMG32`, `BXML`, `FSXM`, `FF FE` |

Andere Kombinationen kamen nicht vor; ein Leser soll sie als „nicht unterstützt“ ablehnen.

## 2. Dateikopf (unverschleiert)

**Variante A:**

| Offset | Typ | Inhalt |
|---|---|---|
| 0 | 4 Bytes | `ACS3` |
| 4 | u8 | V = 2 |
| 5 | u32 | W (Schlüsselwort) |

Beginn des verschleierten Bereichs: S = 9.

**Variante B und ACS4:**

| Offset | Typ | Inhalt |
|---|---|---|
| 0 | 4 Bytes | `ACS3` bzw. `ACS4` |
| 4 | u8 | V = 6 bzw. 0 |
| 5 | u32 | B: in allen Proben 0x0001015E; ACS4: in allen Proben 450 (0x1C2). Vermutlich Version [UNBESTÄTIGT] |
| 9 | u32 | W (Schlüsselwort) |
| 13 | u32 | L = Länge des Info-Blocks (unverschleiert) |

Beginn des verschleierten Bereichs: S = 17.

## 3. Verschleierung

Schlüssel: die 4 Bytes von `W XOR MAGIC` in Little-Endian-Reihenfolge (`k[0..4]`). Für alle
drei Varianten gleich.

Sei `R = Dateilänge − S` und `R4 = R − (R mod 4)`. Dann gilt für den Nutzdatenstrom `P`
(Index i ab 0, P[i] gehört zu Dateiposition S + i):

```
P[i] = datei[S+i] XOR k[i mod 4]     für i < R4
P[i] = datei[S+i]                    für R4 ≤ i < R  (die letzten R mod 4 Bytes bleiben unverändert)
```

Die Ausnahme für die letzten 0–3 Bytes ist durch die Adler-32-Prüfsumme des zlib-Stroms in allen
Proben bestätigt (bei R mod 4 ≠ 0 schlägt die Prüfung sonst fehl).

**ACS4-Sonderfall:** Das Größenfeld U (Abschnitt 5) steht **unverschleiert** in der Datei, obwohl es
im verschleierten Bereich liegt; die Schlüsselposition läuft dennoch über diese 4 Bytes weiter
(d. h. die 4 Bytes werden aus der Datei genommen, nicht aus P; für die folgenden Bytes gilt weiter
`k[i mod 4]`).

## 4. Info-Block (nur Variante B und ACS4)

`P[0 .. L]`:

```
str16    Name des Skins
str16    Autor
str16    Beschreibung (mehrzeilig, CR LF)
u8       Vorschau vorhanden (in allen Proben 1) [UNBESTÄTIGT, wie ACS5]
...      Vorschaubild (BMP „BM“…) bis zum Blockende
```

- Proben: 120 × 90 Pixel, 32 Bit, unkomprimiert. ACS4 und Variante B mit 54-Byte-Kopf:
  43254 Bytes, danach 1–3 Nullbytes bis zum Blockende (ignorieren).
- In 2 von 4 Proben der Variante B gibt der BMP-Kopf eine Farbtabelle mit 256 Einträgen an
  (Pixeldaten ab Offset 2102, `bfSize` 45302), obwohl das Bild 32 Bit hat; der Block ist dann
  **1023 Bytes kürzer** als `bfSize`. Ein Leser muss abgeschnittene Vorschaubilder akzeptieren:
  Pixeldaten bis zum Blockende lesen, fehlende Pixel transparent. Maßgeblich für das Blockende ist
  immer L, nie `bfSize`.

## 5. Datenteil

Variante A: ab `P[0]`. Variante B: ab `P[L]`. ACS4: ab `P[L]` zuerst `u32 U` (siehe Sonderfall in
Abschnitt 3; U = Größe des entpackten Archivs), danach der zlib-Strom.

Der Datenteil ist **ein einziger zlib-Strom** (RFC 1950, in den Proben Kopf `78 DA`) bis zum
Dateiende; der Strom endet genau mit seiner Adler-32-Prüfsumme (in allen Proben 0 Restbytes).
Eine falsche Prüfsumme oder (ACS4) ein Entpackergebnis ≠ U ist ein Fehler.

## 6. Archiv (entpackter Datenstrom, alle drei Varianten gleich)

```
u32      N                         Anzahl Einträge
N ×      { str16 Name; u32 Offset; u32 Größe }     Inhaltsverzeichnis
...      Datenbereich bis zum Ende
```

- Offset zählt ab Beginn des Datenbereichs (= Ende des Inhaltsverzeichnisses).
- Mehrere Einträge dürfen dieselben Daten (gleicher Offset und Größe) teilen; in den Proben häufig
  (z. B. 185 Einträge, 121 verschiedene Offsets). Ein Leser darf nicht annehmen, dass Bereiche
  disjunkt oder sortiert sind.
- In allen Proben gilt: `max(Offset + Größe)` = Länge des Datenbereichs. Ein Eintrag, dessen
  Bereich über das Ende hinausreicht, wurde nie beobachtet; er wird **mit Warnung übersprungen**,
  die übrigen Einträge bleiben lesbar (v1.1).
- Es gibt kein Typfeld; die Art der Ressource ergibt sich aus der Namensendung (z. B. `.myimg`,
  `.img`, `.xml`, `.bmp`, `.lng`, `.script`, `.ttf`) und dem Datenanfang (Tabelle in Abschnitt 1).
  Beispiele: Variante B `TI_Icon_Title.Skin.myimg`, `DropWheel.xml`; ACS4 `LyricsFrame.xml`
  (Inhalt binär, beginnt mit `BXML`), Endungen `img`, `lng`, `script`, `xml`.
- Namen sind in allen 18 Proben eindeutig, auch ohne Beachtung der Groß-/Kleinschreibung (geprüft,
  v1.1). Doppelte Namen soll ein Leser melden und den ersten Eintrag verwenden; der Vergleich erfolgt
  **ohne** Beachtung der Groß-/Kleinschreibung, wie bei allen Namen im Skin.

**Art der Ressource nach Endung (v1.1, an allen 18 Proben belegt; Endung ohne Beachtung der
Groß-/Kleinschreibung, Datenanfang zur Kontrolle):**

| Variante | Endung | Datenanfang | Art (ACS5-Typ bei Umwandlung) |
|---|---|---|---|
| A, B | `.myimg` | `MySknImg` / `ASEIMG32` | Bild (1) |
| ACS4 | `.img` | `ACLIMG32` | Bild (1) |
| ACS4 | `.imgset` | `BXML` | Bildsatz (2) |
| A, B | `.xml` | `<?xml` | Layout/Schema (3) |
| ACS4 | `.xml` | `BXML` | Layout/Schema (3) |
| A, B | `.ttf` | `00 01 00 00` | Schrift (4) |
| ACS4 | `.lng` | `FF FE [` | Sprache (6) |
| ACS4 | `.script` | `FSXMLBIN` | Skript (7) |
| A | `.ini` (`main.ini`) | `FF FE [` | Einstellungen des alten Skins, UTF-16-INI [UNBESTÄTIGT: Inhalt] |
| A | `.txt` (`info.txt`) | `FF FE` | Infotext, UTF-16 |
| A, B | `.bmp` (`preview`, `menu`, `MenuImages`, `trayicons`, `imglist`) | `BM` | Windows-Bitmap für Vorschau/Menü-/Tray-Symbole [UNBESTÄTIGT: Verwendung] |

Einträge der letzten drei Zeilen haben keinen ACS5-Typ: Beim Umwandeln nach ACS5 werden sie **mit
Warnung weggelassen** (kein Fehler), bis ihre Verwendung geklärt ist.

## 7. Schreiben
Nicht erforderlich: JamPlayer und sein Skin-Editor schreiben nur ACS5. Ältere Container werden nur
gelesen bzw. umgewandelt.

## Offene Punkte
1. Bedeutung von V und des u32 bei Offset 5 (Version?).
2. Bedeutung des Bytes vor dem Vorschaubild.
3. Warum ACS4 das Größenfeld unverschleiert ablegt (für das Lesen unerheblich).
4. Formate `MySk…`, `ASEI…`, `ACLIMG32`, `BXML`, `FSXM` → Folge-Specs (`skin-resources.md`,
   `skin-object-model.md`, `skin-script.md`).
5. Abgleich, welche Varianten das Original heute noch lädt (Beobachtung in der Referenzumgebung).

## Testfälle
Synthetische Dateien nach dieser Spec (`testdata/own/`):
1. Je Variante (A, B, ACS4) ein Archiv mit 3 Einträgen, davon zwei mit gemeinsamem Datenbereich →
   Namen, Daten, Info-Block.
2. Nutzdatenlänge mit R mod 4 = 0, 1, 2, 3 → Prüfsumme stimmt, alle Bytes korrekt.
3. ACS4 mit falschem U, beschädigter Adler-32, Eintrag über das Datenende → Fehler ohne Panik.
4. Vorschaubild kürzer als `bfSize` → Bild wird geladen, fehlende Zeilen transparent.
5. Unbekannte Kombination Signatur/V, L über Dateigröße, riesiges N → Fehler ohne große
   Vorab-Allokation.

Lokaler Kompatibilitätstest (nur `testdata/thirdparty/`, nicht in `make ci`): alle 18 Proben
vollständig lesbar; erwartete Einträge u. a. Gilly 185, Obsidian AIO 469, Snow Pie 72,
Google Play Music V 166, Siveria 212, Amazonite v0.9.5 333, EuphoriaLux_NY 255, WMP9 536,
WMP11 2109.

---

## Anhang: ACS2 (Signatur `ACSP`)

Niedrige Priorität: ob das Original ACS2 noch lädt, ist [UNBESTÄTIGT]. Unverschleiert.

| Offset | Typ | Inhalt |
|---|---|---|
| 0 | 4 Bytes | `ACSP` |
| 4 | u8 | Version: 2 oder 3 |
| 5 | 67 Bytes | Version 2: Name (ab 5) und Autor (ab 0x25) als nullterminierte 8-Bit-Zeichenketten, Rest Nullbytes; Feldgrenzen und Zeichensatz (Windows-1252?) [UNBESTÄTIGT]. Version 3: alles 0 |
| 0x48 | u32 | N = Anzahl Einträge |
| 0x4C | … | ein zlib-Strom bis zum Dateiende (mit Adler-32) |

Entpackter Strom = N Einträge hintereinander, ohne Inhaltsverzeichnis:

- Version 2: `Name` (32 Bytes, nullterminiert und mit Nullbytes aufgefüllt), `u32 Größe`, Daten.
- Version 3: `u8 n`, `Name` (n Bytes, ohne Terminator), `u32 Größe`, Daten.

Namenszeichensatz: 8 Bit, in den Proben nur ASCII [UNBESTÄTIGT]. Inhalte: BMP-Bilder, bei Version 3
zusätzlich XML-Layouts (`MainLayout.xml` u. a.), dazu je eine `.ini`-, `.txt`- und `.system`-Datei.
Proben 101–105 (87–121 Einträge je Datei, alle vollständig bis zum Stromende gelesen).
