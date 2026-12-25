# Spec: JamPlayer-Skinpaket `.jamps` (v0.3)

**Stand:** 2026-12-25 · Spec-Team · Entwurf

**Änderungen:** v0.3: §6 Fenstergröße folgt den Dock-Bereichen (Rückfrage 521). v0.2: erste Erweiterung `jam.LevelMeter` (§3.1); Export nach ACS5 entfernt optionale Erweiterungen (§5).

## Quellen
- Entscheidung des Projektinhabers vom 2026-12-25: „jamps lädt wie acs5, auf lange Sicht wird jamps
  aber Erweiterungen erhalten, die von acs5 nicht abgedeckt werden, und wird in AIMP nicht
  funktionieren. Unser acs5-Standard bleibt zu AIMP kompatibel.“
- Eigene Festlegung von JamPlayer. Grundlage für das Containerformat ist `skin-container-acs5.md`.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien.

## 1. Ziel und Abgrenzung
- `.jamps` ist das eigene Skinformat von JamPlayer. Es kann alles, was ACS5 kann, und soll später
  Erweiterungen bekommen, die AIMP nicht kennt (z. B. Vektorbilder, weitere Zustände, eigene
  Datenquellen).
- `.acs5`, das JamPlayer schreibt (Skin-Editor, Umwandlung ACS4 → ACS5), bleibt **streng
  AIMP-kompatibel**: Es enthält nie eine `.jamps`-Erweiterung.
- JamPlayer lädt `.jamps` und `.acs5` mit derselben Engine. Ein `.jamps` ohne Erweiterungen lässt
  sich verlustfrei als `.acs5` ausgeben.

## 2. Dateiaufbau (Version 1)
Gleich aufgebaut wie ACS5 (`skin-container-acs5.md` §1–§5), mit eigener Signatur im Kopf:

| Offset | Typ | Inhalt |
|---|---|---|
| 0 | 4 Bytes | Signatur `4A 41 4D 53` („JAMS“) |
| 4 | u8 | 0 |
| 5 | u32 | Formatversion von `.jamps`, hier **1** |
| 9 | u8 | 0 |
| 10 | u8 | K = Schlüssellänge (16; K = 0 ungültig) |
| 11 | K Bytes | Schlüssel |

- Verschleierung, Info-Block, Ressourcentabelle, Ressourcentypen und XML-Dokumente wie bei ACS5.
- Erkannt wird nach der **Signatur**, nicht nach der Endung. Liegt hinter `.jamps` eine Datei mit
  Signatur „ACS5“, wird sie als ACS5 geladen; das ist kein Fehler.
- Eine Formatversion > 1 wird geladen, wenn alle *erforderlichen* Erweiterungen bekannt sind (§3).
  Sonst lehnt JamPlayer die Datei ab: „Dieser Skin braucht eine neuere JamPlayer-Version
  (Erweiterung „…“).“

## 3. Erweiterungen
- Der Info-Block bekommt den Schlüssel `JamExtensions`. Sein Wert ist eine Liste aus
  `Name[:required]`, durch Kommas getrennt. In Version 1 ist die Liste leer oder fehlt.
- Ressourcen und XML-Elemente einer Erweiterung tragen den Präfix `jam.` im Namen bzw. in der
  Klasse, z. B. `jam.VectorImage`.
- **Unbekannte Erweiterungen:**
  - optionale Erweiterung: Elemente und Ressourcen werden übergangen, ein Hinweis erscheint im
    Skin-Bericht;
  - erforderliche Erweiterung (`:required`): die Datei wird abgelehnt (§2).
- Jede künftige Erweiterung bekommt einen eigenen Abschnitt in dieser Spec, mit Ausweichverhalten.

### 3.1 Erweiterung `jam.LevelMeter` (optional, ab Formatversion 1)
- **Zweck:** Pegelanzeige links/rechts. ACS5 hat dafür kein Element; `SpectrumDisplay` zeigt
  Frequenzbänder, keinen Kanalpegel.
- **Element:** Klasse `jam.LevelMeter`, Platzierung wie jedes sichtbare Element.
- **Eigenschaften:**
  - `Orientation` (`Vertical` | `Horizontal`, Vorgabe vertikal), `Channels` (`Stereo` | `Mono`);
  - `Segments` (0 = durchgehend, sonst Anzahl der Stufen), `SegmentGap` (px);
  - `ColorLow`, `ColorMid`, `ColorHigh` mit den Schwellen `MidFrom` (Vorgabe −12 dBFS) und
    `HighFrom` (Vorgabe −3 dBFS);
  - `ColorBackground`, `PeakColor`, `PeakHold` (ms, Vorgabe 1000), `Range` (dB, Vorgabe 48);
  - `Texture` (optional): Bild statt Farben, wird je Kanal bis zur Pegelhöhe gezeigt.
- **Messung:**
  - Spitzenwert je Kanal nach Lautstärke und Equalizer (das, was ausgegeben wird), in dBFS.
  - Anstieg sofort, Abfall 20 dB/s, Spitzenmarke hält `PeakHold` und fällt dann ebenso.
  - Takt wie `SpectrumDisplay`.
  - Bei Pause und Stopp fällt die Anzeige auf null.
- **Ausweichverhalten:** Ein Leser ohne diese Erweiterung übergeht das Element. Der Platz bleibt
  leer, das übrige Layout bleibt unverändert.

## 4. Metadaten
Der Info-Block enthält wie bei ACS5 Name, Autor, Version, Beschreibung und Vorschaubild. Dazu kommen:
- `JamFormat` = `1`;
- `License` = SPDX-Kennung (für JAMDark `GPL-3.0-or-later`, eingebettete Schriften zusätzlich
  `OFL-1.1`).

## 5. Verhalten in JamPlayer und im Skin-Editor
- **Player:**
  - Skin-Auswahl, „Skin installieren …“, Ziehen auf das Fenster und `--skin` nehmen `.jamps` an.
  - Installationsort wie bei Skins: `$XDG_DATA_HOME/jamplayer/skins`.
  - Mitgelieferte Skins liegen unter `/usr/share/jamplayer/skins` (deb) bzw. `usr/share/jamplayer/skins`
    im AppImage.
- **Skin-Editor:**
  - Öffnen und Speichern als `.jamps` und als `.acs5`.
  - „Als ACS5 exportieren“ entfernt Elemente und Ressourcen **optionaler** Erweiterungen und listet
    sie in einer Meldung auf. Bei **erforderlichen** Erweiterungen ist der Export nicht möglich;
    eine Meldung nennt die betroffenen Elemente.
- **Pakete:**
  - Die Desktop-Datei bekommt den MIME-Typ `application/x-jamplayer-skin` (Endung `.jamps`),
    eingetragen über eine shared-mime-info-Datei.
  - Doppelklick auf eine `.jamps` installiert den Skin und wendet ihn an.

## 6. Verhaltensregeln für `.jamps`
- **Fenstergröße und Dock-Bereiche:** Bei einer `.jamps` (Signatur JAMS) folgt die Höhe des
  Hauptfensters den Dock-Bereichen. Ausblenden oder Abdocken verkleinert das Fenster um den
  Bereich, Einblenden oder Andocken vergrößert es. Das entspricht dem Verhalten im ACS4-Modus
  (BUG-061). `CompatibilityMode` wird dafür nicht gesetzt; andere ACS4-Regeln gelten nicht.

## Testfälle
1. Eine `.jamps` (Signatur JAMS, Version 1, ohne Erweiterungen) lädt mit demselben Ergebnis wie
   dieselbe Datei als ACS5. Das Bild beider Fassungen muss gleich sein.
2. `.jamps` → Export `.acs5` → laden: gleiches Bild; der Kopf trägt Signatur „ACS5“ und Version 500.
3. Version 2 mit `JamExtensions=jam.Foo:required` → abgelehnt mit Meldung.
4. Version 2 mit `JamExtensions=jam.Foo` und einem Element `jam.Foo` → geladen, Element übergangen,
   Hinweis im Bericht.
5. Datei `x.jamps` mit Signatur „ACS5“ → geladen.
6. `jam.LevelMeter` in einer `.jamps` → angezeigt (Pegel eines 1-kHz-Tons bei −6 dBFS links, Stille rechts); Export als `.acs5` → Element entfernt, Meldung, Datei lädt.
7. `.jamps` ohne `CompatibilityMode`: Playlist ausblenden verkleinert das Hauptfenster; dieselbe Datei als `.acs5` ausgegeben behält die Größe (ACS5-Regel).
