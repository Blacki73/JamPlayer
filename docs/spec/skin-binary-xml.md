# Spec: Binäres XML in Skins (BXML, SXML) und Bildsätze (imageSet)

**Zweck:** Kodierung der Layout-, Schema- und Bildsatz-Beschreibungen in Skin-Ressourcen. ACS3
speichert sie als Text-XML, ACS4 als `BXML`, ACS5 als `SXML`. Alle drei kodieren dasselbe
Datenmodell: einen Elementbaum mit Attributen und optionalem Text. Die Bedeutung der Elemente
(Elementklassen, Eigenschaften) gehört in `skin-object-model.md`. Hier steht nur die Kodierung,
dazu der kleine, vollständig belegte Bildsatz `imageSet`.

**Stand:** 2026-12-11 · Spec-Team · Version 1

## Quellen
- Analyse der Ressourcen aus 21 Katalog-Skins als Daten (lokal, nicht eingecheckt, heruntergeladen
  am 2026-12-11; Erlaubnis wie in `skin-container-acs3-acs4.md`). Geprüft durch vollständiges
  Parsen: 132 `BXML` (ACS4), 369 `SXML` (ACS5), Vergleich mit 78 Text-XML-Dateien aus ACS3.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Datenmodell (alle drei Formen)

```
Element  = Name, Text (optional), Attribute (geordnete Liste Name → Wert), Kinder (geordnet)
```
- Namen (Elemente, Attribute): in allen Proben ASCII.
- Werte und Text: Unicode (UTF-16 in den Binärformen).
- Reihenfolge von Attributen und Kindern ist zu erhalten.
- Gemischter Inhalt (Text zwischen Kindern) kommt nicht vor. Ein Element hat Text **oder**
  Kinder [UNBESTÄTIGT: beide Bits gleichzeitig wurden nicht gesehen].
- Ein leeres Attribut (`value=""`) und ein fehlendes Attribut sind verschieden.

### Art-Byte (gemeinsam für BXML und SXML)
Bitmaske: `1` = hat Attribute, `2` = hat Kinder, `4` = hat Text. Beobachtet: 0, 1, 2, 3, 4, 5.
Andere Bits sind ungültig. Felder folgen immer in der Reihenfolge **Text, Attribute, Kinder**.

## 2. BXML (ACS4)

```
4 Bytes  "BXML"
u32      Version (immer 1)
Element  Wurzel (genau eine)
Dateiende
```
Element:
```
u16 n; n Bytes      Name (ASCII)
u8                  Art
Art & 4:  u32 m; 2·m Bytes UTF-16LE         Text
Art & 1:  u32 k; k × { u16 n; n Bytes Name; u16 m; 2·m Bytes UTF-16LE Wert }
Art & 2:  u32 c; c × Element
```
Zu beachten: Die Textlänge ist u32, die Länge von Attributwerten nur u16.

## 3. SXML (ACS5)

```
4 Bytes  "SXML"
u32      R = Länge des Rumpfs in Bytes
u32      immer 0 [UNBESTÄTIGT: Bedeutung]
R Bytes  Rumpf
...      Namenstabelle bis zum Dateiende
```
Alle Zahlen in Rumpf und Namenstabelle sind **vorzeichenlose LEB128-Varints** (7 Bit pro Byte,
niederwertige Gruppe zuerst, Bit 7 = weiteres Byte folgt). Die meisten Werte passen in ein Byte;
mehrbytige Werte kommen vor und sind durch exaktes Parsen bestätigt.

Namenstabelle:
```
var N; N × { var n; n Bytes Name (ASCII) }
```
Namen werden über den **0-basierten** Index in dieser Tabelle referenziert, für Element- und
Attributnamen gemeinsam. In allen 369 Proben ist jeder Name genau einmal enthalten, jeder wird
benutzt, und die Reihenfolge ist die des ersten Auftretens (Tiefensuche, Elementname vor seinen
Attributnamen).

Rumpf:
```
var w; w × Element       (in allen Proben w = 1)
```
Element:
```
var  Namensindex
u8   Art
Art & 4:  var m; 2·m Bytes UTF-16LE                    Text
Art & 1:  var k; k × { var Namensindex; var m; 2·m Bytes UTF-16LE Wert }
Art & 2:  var c; c × Element
```
Der Rumpf muss genau R Bytes umfassen und die Namenstabelle genau bis zum Dateiende reichen.
Sonst ist die Ressource fehlerhaft.

## 4. Text-XML (ACS3, ACS2)
Normales XML 1.0 mit Deklaration `<?xml version="1.0" encoding="utf-8"?>`, Einrückung mit
Tabulatoren. Leerraum zwischen Elementen ist bedeutungslos. Umwandlung in das Datenmodell:
Elemente, Attribute und Text übernehmen. Text, der nur aus Leerraum besteht, wird verworfen.

**Fragmente (v1.1, 2026-12-12):** Die Layout-Dateien in ACS2 Version 3 (`MainLayout.xml`,
`PlaylistLayout.xml`) haben **mehrere Elemente auf oberster Ebene** und kein gemeinsames
Wurzelelement, z. B. mehrere `<item Align="top" Level="0" Control="…"/>` hintereinander. Ein Leser
muss daher allgemein eine **Liste** von Elementen oberster Ebene liefern. ACS3 und alle BXML/SXML
der Stichprobe haben genau eines. Mehrere Elemente oberster Ebene sind bei Text-XML gültig; bei
BXML/SXML wurden sie nicht beobachtet und sollen mit Warnung gelesen werden (SXML kodiert die
Anzahl w ohnehin).

## 5. Wurzelelemente (beobachtet)
| Ressource | Wurzel |
|---|---|
| ACS5 Typ 2, ACS4 `*.imgset` | `imageSet` (§6) |
| ACS5 Typ 3, ACS4/ACS3 `*.xml` | `layout` (Formulare/Rahmen), `skin` (Ressource `Schema`) |

`skin` hat die Attribute `target`, `ID`, `AllowColoration`, teils `edition`, `CompatibilityMode`,
`ScaleFactors`, `AutoAdjustForInBetweenScaleFactors`, `AutoAdjustForUnsupportedScaleFactors`.
Die Kinder sind `properties`, `variables` (nur ACS5), `forms`, `providers` und `localizations`.
Die Bedeutung ist Gegenstand von `skin-object-model.md`.

## 6. Bildsatz `imageSet`
```xml
<imageSet>
  <image dpi="96">Name.Skin</image>
  <image dpi="120">Name.Skin-120</image>
  <image dpi="144">Name.Skin-144</image>
  <image dpi="192">Name.Skin-192</image>
</imageSet>
```
- Kinder `image` mit Attribut `dpi` und Text = Name einer Bildressource (ACS5 Typ 1,
  ACS4 `<Name>.img`). In allen 1324 Fällen existiert die Bildressource.
- Die Ressource `imageSet` hat denselben Namen wie ihre 96-dpi-Variante (382 von 382). Ein Element
  verweist also auf „Name.Skin“. Gibt es einen Bildsatz dieses Namens, stehen die DPI-Varianten zur
  Wahl, sonst nur das einzelne Bild.
- 1–4 Kinder, aufsteigend nach `dpi`. Werte: 96, 120, 144, 192.
- Auswahlregel bei anderer Skalierung: [UNBESTÄTIGT]. Vorschlag bis zur Beobachtung: kleinste
  Variante mit dpi ≥ Ziel, sonst größte; dann mit Faktor Ziel/dpi skalieren. Die Schema-Attribute
  `ScaleFactors`/`AutoAdjust…` beeinflussen das vermutlich (→ `skin-resources.md`).

## 7. Schreiben (Skin-Editor, ACS5)
SXML: Namenstabelle in der Reihenfolge des ersten Auftretens (Tiefensuche, Element vor seinen
Attributen), Varints minimal kodiert, u32 bei Offset 8 = 0. Ob AIMP andere Reihenfolgen akzeptiert:
[UNBESTÄTIGT], deshalb so schreiben.

## Offene Punkte
1. Bedeutung des u32 bei SXML-Offset 8.
2. Ob BXML/SXML mehrere Wurzeln oder gemischten Inhalt zulassen.
3. Auswahlregel für DPI-Varianten.

## Testfälle (synthetische Dateien in `testdata/own/`)
1. Dasselbe Dokument als Text-XML, BXML und SXML → identisches Datenmodell.
2. Alle Art-Werte 0–5, darunter Text und Attribute zusammen (Art 5).
3. SXML mit Varint ≥ 128 (Attributwert mit 200 Zeichen, Element mit 130 Kindern).
4. Nicht-ASCII-Werte (Kyrillisch, Emoji/Surrogatpaar).
5. Fehler: unbekanntes Art-Bit, Namensindex außerhalb der Tabelle, Rumpflänge R falsch, Text über
   das Dateiende, übergroße Zähler, Varint mit mehr als 5 Bytes → Fehler ohne Panik.
6. Lesen → Schreiben (SXML) → Lesen ergibt identisches Modell und identische Bytes für Dateien,
   die nach §7 geschrieben wurden.
7. imageSet mit 1 und 4 Varianten, fehlende Zielressource → Warnung.
