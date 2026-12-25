# Spec: JamPlayer-Skinpaket `.jamps` (v0.1)

**Stand:** 2026-12-25 · Spec-Team · Entwurf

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
  - „Als ACS5 exportieren“ ist nur möglich, wenn keine Erweiterung benutzt wird. Sonst nennt eine
    Meldung die betroffenen Elemente.
- **Pakete:**
  - Die Desktop-Datei bekommt den MIME-Typ `application/x-jamplayer-skin` (Endung `.jamps`),
    eingetragen über eine shared-mime-info-Datei.
  - Doppelklick auf eine `.jamps` installiert den Skin und wendet ihn an.

## Testfälle
1. Eine `.jamps` (Signatur JAMS, Version 1, ohne Erweiterungen) lädt mit demselben Ergebnis wie
   dieselbe Datei als ACS5. Das Bild beider Fassungen muss gleich sein.
2. `.jamps` → Export `.acs5` → laden: gleiches Bild; der Kopf trägt Signatur „ACS5“ und Version 500.
3. Version 2 mit `JamExtensions=jam.Foo:required` → abgelehnt mit Meldung.
4. Version 2 mit `JamExtensions=jam.Foo` und einem Element `jam.Foo` → geladen, Element übergangen,
   Hinweis im Bericht.
5. Datei `x.jamps` mit Signatur „ACS5“ → geladen.
