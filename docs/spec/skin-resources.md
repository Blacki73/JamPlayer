# Spec: Ressourcen-Verzeichnis, Farben und Einfärben von Texturen

**Zweck:** Wie Farben, Schriften und Texturen über das Ressourcen-Verzeichnis eines Skins
aufgelöst werden. Außerdem: Schreibweise von Farbwerten, Deckkraft (`Opacity`) und Einfärben
von Texturen (`ColorMode`). Grundlage für Phase 5, Schritt 2.

**Stand:** 2026-12-12 · Spec-Team · Version 0.3 (Entwurf; v0.3: §5 Regel nur für Elemente außerhalb der Listen; v0.2: §5 Verweis vom Element auf `TACLResourceFont`)

## Quellen
- Hilfe des AIMP Skin Editors 5.40, Seiten `ResourceRepository` und `ResourceProperties`,
  gelesen am 2026-12-12 in der Referenzumgebung (öffentliche Dokumentation, PROCESS.md Regel 4),
  sinngemäß wiedergegeben. Außerdem die Seite `LogicalOperatorCounter` (für §7).
- Auswertung der Schema- und Formular-Dokumente der ACS5-Skins der Stichprobe als Daten:
  - 5 Dateien, alle mit Ressourcen-Verzeichnis, zusammen 1004 Einträge;
  - dazu die von AIMP umgewandelten Skins.
- Beobachtung in AIMP mit eigenen Testskins (2026-12-12). Ein vorhandener Skin wurde nur als
  Hülle genutzt, Testobjekte wurden ergänzt, angewendet und fotografiert. Die Testskins und Fotos
  bleiben lokal und kommen nicht ins Repo.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Aufbau
Das Verzeichnis steht im Schema-Dokument unter `skin/properties/resources`. Der Gruppenname wird
ohne Beachtung der Groß-/Kleinschreibung verglichen (`skin-object-model.md` §2).

```xml
<resources>
  <item>
    <property name="ID" value="Skin.Color.ControlPanel.Background"/>
    <property name="ResourceClassName" value="TACLResourceColor"/>
    <property name="Resource"> … </property>
  </item>
</resources>
```

Jeder Eintrag hat genau die drei Eigenschaften `ID`, `ResourceClassName` und `Resource`
(1004 von 1004).

| `ResourceClassName` | Art | Häufigkeit |
|---|---|---|
| `TACLResourceColor` | Farbe | 217 |
| `TASEFont`, `TACLResourceFont` | Schrift; `TASEFont` ist die erweiterte Form (FontEx) | 132 bzw. 84 |
| `TASETexture`, `TACLResourceTexture` | Textur; `TASETexture` ist die erweiterte Form (TextureEx) | 527 bzw. 44 |

- **IDs:**
  - Sie sind Texte mit Punkten, z. B. `Skin.Color.Hot` oder `Skin.TextureEx.Button.Close`.
  - Innerhalb eines Skins kommt keine ID doppelt vor, auch nicht bei Vergleich ohne Beachtung
    der Groß-/Kleinschreibung.
  - **Beim Nachschlagen zählt die Groß-/Kleinschreibung.** Beobachtet: `test.blue` findet den
    Eintrag `Test.Blue` nicht.
- **Unbekannte ID:** Sie gilt wie eine nicht gesetzte Eigenschaft. Eine Farbe zeichnet dann
  nichts, eine Einfärbung entfällt, das Bild bleibt unverändert. AIMP meldet keinen Fehler
  (beobachtet).

## 2. Vererbung
Ein Eintrag kann auf einen anderen Eintrag verweisen. Laut Hilfe gilt:
- Farben und Texturen übernehmen alle Daten des Eintrags, auf den sie verweisen.
- Schriften kombinieren: Die Werte des Verweisziels gelten, soweit der Eintrag selbst sie nicht
  setzt (§5).

Verweisketten kommen in den Daten mit bis zu 5 Gliedern vor.
- **Zyklen:** Die Hilfe verbietet rekursive Vererbung. In einem fremden Skin verweisen
  trotzdem 14 Einträge auf sich selbst, alle Schriften und eine Farbe. Beispiel:
  `Skin.Font.Button` → `Skin.Font.Button`, mit eigenen Werten.
- **Regel:** Ein Verweis auf eine ID, die in der aktuellen Kette schon vorkommt, wird
  ignoriert. Es gelten dann die eigenen Werte des Eintrags. Wie AIMP diese Fälle behandelt,
  ist [UNBESTÄTIGT]; der Skin lädt in AIMP.
- **Klassenwechsel:** In der Kette kommt er nur zwischen den beiden Schriftklassen vor
  (`TACLResourceFont` → `TASEFont`, 28 Fälle). Für Ketten zwischen Einträgen werden beide
  gleich behandelt [UNBESTÄTIGT]. Ein Verweis **vom Element** auf `TACLResourceFont` wirkt
  dagegen nicht (§5, v0.2).

## 3. Farben
### 3.1 Formen am Element
Eine Farbeigenschaft eines Elements (z. B. `Color` eines Hintergrundobjekts oder eines `Panel`)
kommt in drei Formen vor. In Klammern: Häufigkeit an `item`/`control` in den Daten.

| Form | Beispiel |
|---|---|
| Attribut | `<property name="Color" value="-16514044"/>` (225) |
| Unterwert | `<property name="Color"><property name="Value" value="4278190335"/></property>` (2014) |
| Verweis | `<property name="Color"><property name="ID" value="Skin.Color.Line"/></property>` (266) |

Dazu kann das Unterelement `Opacity` kommen (10 Fälle). In 8 Fällen steht dort nur
`AllowColoration` (§6). Ohne Wert oder mit leerem Element (1103 Fälle) ist die Farbe nicht
gesetzt und zeichnet nichts.

### 3.2 Schreibweise der Zahlen
Die Formen unterscheiden sich im Zahlbereich. Beobachtet in AIMP:

| Form | Bereich | negativer Wert | Wert ≥ 2³¹ |
|---|---|---|---|
| Attribut `value` an der Elementfarbe | vorzeichenbehaftet 32 Bit | gültig (`-16776961` = `0xFF0000FF`) | wird ignoriert: kein Fehler, keine Farbe |
| Unterwert `Value`, auch im Verzeichnis | vorzeichenlos 32 Bit | **AIMP lädt den Skin nicht** („Range check error“) | gültig |

- Die Daten passen dazu: AIMP schreibt Elementfarben im Attribut nur negativ oder < 2³¹. Fremde
  Skins enthalten keine Elementfarbe im Attribut mit einem Wert ≥ 2³¹.
- Farben in Schriften (`Font/Color`) und in `Shadow` stehen dagegen auch mit Werten ≥ 2³¹ im
  Attribut. Für sie gilt `skin-migration.md` §4.5: Wert modulo 2³².
- **Lesen in JamPlayer:**
  - Elementfarbe im Attribut ≥ 2³¹: als nicht gesetzt behandeln, mit Warnung.
  - Negativer Unterwert: Warnung, dann modulo 2³² verwenden. JamPlayer lehnt den Skin nicht ab.
- **Schreiben in JamPlayer:** Elementfarbe im Attribut vorzeichenbehaftet, Unterwert `Value`
  vorzeichenlos.
- Alle Werte sind ARGB (`0xAARRGGBB`). Ein Wert mit Alpha 0 zeichnet nichts. Beispiel:
  `Value` = 255 ist durchsichtig, nicht Blau. Die TColor-Regel aus `skin-migration.md` gilt nur
  beim Umwandeln alter Skins.

### 3.3 Auflösung und Deckkraft
1. Ausgangswert ist der eigene Wert (`value`/`Value`) oder der aufgelöste Verweis (`ID`).
2. Ein Verzeichniseintrag der Klasse `TACLResourceColor` hat unter `Resource` die Unterwerte
   `Value`, `ID` (Verweis) und optional `Opacity`. Kommen `Value` und `ID` beide vor (1 Fall,
   ein Selbstverweis), gilt nach §2 `Value`.
3. **Deckkraft** `Opacity`, 0 bis 255: `A' = round(A · Opacity / 255)`. RGB bleibt.
   - Beispiel der Hilfe: `#70AAAAAA` mit `Opacity` 128 ergibt `#38AAAAAA`.
   - Beobachtet: `Opacity` 0 zeichnet nichts, 255 zeichnet unverändert, 128 auf `0xFF0000FF`
     ergibt halbes Blau, 128 auf `0x800000FF` ein Viertel.
4. Die Deckkraft wirkt auf jeder Stufe.
   - Steht `Opacity` im Verzeichniseintrag, gilt sie auch über einen weiteren Verweis auf diesen
     Eintrag (beobachtet). Die Hilfe sagt „value is not inherited“; gemeint ist vermutlich, dass
     der Opacity-Wert nicht an Einträge weitergegeben wird, die selbst eine Opacity setzen
     [UNBESTÄTIGT].
   - Steht `Opacity` am Element, wirkt sie auf die aufgelöste Farbe (beobachtet).
   - Treffen mehrere Opacity-Werte aufeinander, wird multipliziert [UNBESTÄTIGT].

## 4. Texturen
### 4.1 Verweis am Element
Eine Bildeigenschaft (`Texture` an Hintergrundobjekten, `Skin` an Steuerelementen) nennt
entweder:
- mit `value` den Namen einer Bildressource (Typ 1 oder 2, `skin-binary-xml.md`), oder
- mit `link` die ID eines Texturen-Eintrags im Verzeichnis.

In den Daten sind alle `link`-Werte an Bildeigenschaften IDs des Verzeichnisses (630 Fälle).

Ein Texturen-Eintrag trägt seine Angaben als Attribute des Elements `Resource`:
- `value`: Name der Bildressource, oder `link`: weiterer Texturen-Eintrag;
- Zusatzattribute wie am Element: `AllowColoration`, `Scalable`, `ColorMode`, `ColorID`,
  `MaskFrame`, `MaskMode`, `HitTestMask`, `HitTestMode`, `CoverFrame`.

Zusatzattribute am Element überschreiben die des Eintrags [UNBESTÄTIGT].

### 4.2 Zusatzattribute (Bedeutung laut Hilfe)
| Attribut | Bedeutung | Werte in den Daten |
|---|---|---|
| `ColorMode` | Einfärbemodus, §4.3 | `0` |
| `ColorID` | Farbe für die Einfärbung, ID im Verzeichnis | |
| `Color` | Farbe direkt; laut Hilfe vorhanden, in den Daten nicht. Ein Attribut `Color="4278190335"` hatte in AIMP keine Wirkung [UNBESTÄTIGT] | – |
| `CoverFrame` | Einzelbild, das über den Inhalt des Elements gezeichnet wird | 1, 2 |
| `MaskFrame`, `MaskMode` | Einzelbild als Maske; Modus 0 = ganzes Element, 1 = nur Inhalt [Reihenfolge nach der Hilfe, UNBESTÄTIGT] | 0, 1 bzw. 0 |
| `HitTestMode`, `HitTestMask` | Mauserkennung: 0 = immer, 1 = nie, 2 = nach Maskenbild [Reihenfolge nach der Hilfe, UNBESTÄTIGT] | 1, 2 bzw. 0 |
| `Scalable` | Anpassung an nicht unterstützte Skalierungen (Default/False/True) | 1 |
| `AllowColoration` | Einfärbung durch die Benutzereinstellung erlaubt, §6 | 1 |

Masken, Cover und HitTest folgen in einem späteren Schritt. Schritt 2 setzt `ColorMode` und
`ColorID` um.

### 4.3 Einfärben (`ColorMode`), beobachtet in AIMP
Eingefärbt wird jedes Pixel des Bildes ohne Vormultiplikation. Das Alpha des Bildes bleibt
erhalten. `c` ist die aufgelöste Farbe mit Alpha `ca`. Ohne `ColorMode` gilt Modus 0. Ohne
auflösbare Farbe bleibt das Bild unverändert.

| Modus | Name in der Hilfe | Regel |
|---|---|---|
| 0 | `cmTint` | `rgb' = rgb + (c.rgb − rgb) · ca/255`, also bei deckender Farbe einfarbig |
| 1 | `cmHue` | in HSL: `H' = H(c)`, `S' = S · S(c)`, `L' = L` |
| 2 | `cmColor` | in HSL: `H' = H(c)`, `S' = S(c)`, `L' = L` |

- HSL ist das übliche Doppelkegelmodell: L = (max+min)/2, S relativ zu L.
- Bei den Modi 1 und 2 spielt das Alpha der Farbe keine Rolle (beobachtet mit `0x800000FF`),
  ebenso die Helligkeit der Farbe (beobachtet mit `0xFF000080`).
- Messpunkte aus AIMP, Original (255,182,119):

  | Farbe | Modus 0 | Modus 1 | Modus 2 |
  |---|---|---|---|
  | Blau | (0,0,255) | (119,119,255) | (119,119,255) |
  | halbtransparentes Blau | (127,91,187) | wie Blau | wie Blau |
  | `0xFF4040BF` (S = 0,5) | – | (153,153,221) | (153,153,221) |

- Original (127,73,25): Modus 1 mit Blau ergibt (26,26,126), Modus 2 (0,0,152). Graue Pixel
  bleiben in Modus 1 grau.
- Rundung: Abweichungen um 1 gegenüber AIMP sind zulässig.

## 5. Schriften
Schriftangaben werden erst mit der Textausgabe (Phase 5, Schritt 4) gebraucht. Die Auflösung
steht schon hier:
- Am Element: `<property name="Font">` mit Unterwerten. Mit dem Unterwert `ID` wird ein
  Schrift-Eintrag zur Basis, die übrigen Unterwerte überschreiben ihn.
- Unterwerte laut Hilfe und Daten:
  - `Name`, `Height` (Pixel; negative Werte kommen vor, §Offene Punkte), `Color`, `ColorID`,
    `Style` (Komma-Liste aus `fsBold`, `fsItalic`, `fsUnderline`, `fsStrikeout`, auch leer),
    `Quality` (`fqDefault`, `fqAntialiased`, `fqClearType` …), `AllowColoration`;
  - bei `TASEFont` zusätzlich `Shadow` mit `Blur`, `Color`, `Direction`, `Size`.
- Kombination: Beginne mit dem Ende der Verweiskette und überschreibe Stufe für Stufe mit den
  gesetzten Unterwerten. `ColorID` wird wie eine Farbe nach §3.3 aufgelöst und hat Vorrang vor
  `Color` derselben Stufe [UNBESTÄTIGT].
- **Verweis vom Element auf `TACLResourceFont` (v0.2, v0.3 eingeschränkt):** Zeigt `ID` in der
  Schriftangabe eines Elements außerhalb der Listen (`TextDisplay`, `TextDisplayEx`, `Button`,
  `TabControl`, `SearchEdit`, `SeekBar` …; beobachtet nur für `TextDisplay`, übrige
  [UNBESTÄTIGT]) auf einen Eintrag der Klasse `TACLResourceFont`, wirkt der Verweis nicht.
  - **Listen** (`Playlist`, `MLTable`, `MLTree` und ihre Schrifteigenschaften wie
    `ColumnHeaderFont`, `GroupHeaderFont`, `HeaderFonts`, Zeilenschriften,
    `AlphabeticIndexCellFont…`, `GroupDetailsTitleFont`) und die Menüschriften des Schemas
    übernehmen `TACLResourceFont` normal. Beobachtet: Bliss, `ColumnHeaderFont` →
    `Skin.Fonts.Column` (`TACLResourceFont`, Farbe 0xFF232323) → Spaltenköpfe in (35,35,35).
    Gegenprobe mit eigenen Test-Skins `JAMTEST-ML4a` bis `-ML4f`: `ColumnHeaderFont` und
    `AlphabeticIndexCellFontSelected` mit Verweis auf `TACLResourceFont` (Tahoma 16 blau)
    zeichnen blau in Tahoma 16; mit Verweis auf `TASEFont` (Tahoma 20 rot) rot; leer schwarz
    in der Vorgabeschrift. Die Größe der Indexzelle ändert sich dabei nicht.
  - Katalog: Verweise auf `TACLResourceFont` kommen nur aus Listen und dem Menü vor, nie aus
    den übrigen Elementen; die Einschränkung ändert an fremden Skins nichts.
  - Wirkung außerhalb der Listen: Der Verweis wird ignoriert, samt allem, worauf der Eintrag weiter verweist. Es gelten nur die eigenen
  Unterwerte des Elements, der Rest nach `skin-text.md` §2 (ohne Name: Liberation Sans, Höhe
  −11, Farbe Schwarz).
  - Beobachtet mit `JAMTEST-FC2` bis `-FC6`:
    - `TACLResourceFont` mit eigenem Namen, eigener Höhe und Farbe Blau, Element ohne eigene
      Werte: schwarzer Standardtext.
    - `TACLResourceFont` → `TASEFont` (rot, Tahoma 20): ebenso.
    - Element mit eigener Farbe Grün: grüner Standardtext. Eigene Höhe, eigener Name, eigener
      Stil wirken.
    - 17 Höhen mit und ohne diesen Verweis: pixelgleich.
  - `TASEFont` als Verweisziel wirkt dagegen voll, auch über Ketten (`JAMTEST-FC`), und die
    Unterwerte des Elements überschreiben jede Stufe.
  - Ob ein `TASEFont`-Eintrag, der seinerseits auf `TACLResourceFont` verweist, dessen Werte
    erbt: [UNBESTÄTIGT, bis zur Klärung ja wie bisher].

## 6. `AllowColoration`
Erlaubt, dass AIMP Farben und Bilder nach der Farbeinstellung des Benutzers (Farbton) umfärbt.
Im Anfangszustand (keine Benutzereinstellung) wirkt es nicht. Schritt 2 wertet es nicht aus;
die Benutzereinfärbung folgt mit den Einstellungen.

## 7. Änderungen zur Laufzeit
- Laut Hilfe bleiben gebundene Elemente mit dem Verzeichnis verbunden: Ändert sich ein Eintrag,
  werden alle Elemente aktualisiert, die ihn benutzen.
- Skripte ändern Einträge über `FindResource`/`SetupResource` und bündeln Änderungen mit
  `BeginUpdateResources`/`EndUpdateResources` (`skin-script-runtime.md`). Beispiel: Ein
  mitgelieferter Skin schaltet so zwischen hellen und dunklen Einträgen um (Skript
  `ThemeSwitcher`, Einträge `….Light`/`….Dark`).
- Die Engine muss deshalb Verweise beim Zeichnen auflösen oder bei Änderungen neu auflösen,
  nicht einmal beim Laden kopieren.
- Für den Bildvergleich in Schritt 2 laufen noch keine Skripte. Skins mit Themenumschaltung
  weichen daher ab; das wird in der Auswertung berücksichtigt.

## Offene Punkte
1. Wirkung von `Opacity` bei mehrfacher Angabe (§3.3 Nr. 4).
2. Attribut `Color` direkt an einer Textur (§4.2).
3. Negative `Height` bei Schriften (Pixel- oder Punktmaß; vermutlich wie bei Windows-Schriften
   die Zeichenhöhe ohne Durchschuss [UNBESTÄTIGT]).
4. Verhalten von AIMP bei Selbstverweisen (§2).
5. Ungültiger Wert für `ColorMode` (z. B. 3): noch nicht getrennt geprüft.

## Testfälle (synthetisch)
1. Verzeichnis mit `A` (Value `0xFF0000FF`), `B` → `A` mit Opacity 128, `C` → `B`.
   Hintergrundobjekte mit `ID` `A`, `B`, `C` und `a` (falsche Schreibung). Erwartet: Blau,
   halbes Blau, halbes Blau, nichts.
2. Elementfarbe im Attribut `-16776961` → Blau; `4278190335` → nichts, mit Warnung.
3. Unterwert `Value` = 255 → nichts. `Opacity` 0 → nichts. `Opacity` 128 auf `0x800000FF`
   → Alpha 64.
4. Einfärben eines Bildes mit den Pixeln (255,182,119,255), (127,73,25,255), (128,128,128,255)
   und (16,16,16,255) in Modus 0, 1 und 2 mit Blau. Erwartet werden die Werte aus §4.3 (±1).
   Dazu Modus 0 mit `0x80000000`: Werte halbiert.
5. Selbstverweis `X` → `X` mit eigenem `Value`: ergibt den eigenen Wert, ohne Endlosschleife.
6. Schrift `F1` (Name `Segoe UI`, Height 13, Color Weiß), `F2` → `F1` mit Height 16. Element mit
   `ID` `F2` und `Style` `fsBold`. Erwartet: Segoe UI, 16, Weiß, fett.
7. (v0.2) Wie 6, aber `F1` und `F2` der Klasse `TACLResourceFont`, Element mit `ID` `F2` und
   `Color` Grün: Liberation Sans ppem 11, Grün, nicht fett. Ohne `Color`: Schwarz.
7. (v0.2) Wie 6, aber `F1` und `F2` der Klasse `TACLResourceFont`, Element mit `ID` `F2` und
   `Color` Grün: Liberation Sans ppem 11, Grün, nicht fett. Ohne `Color`: Schwarz.

## Nachtrag (2026-12-31): `HitTestMode` = 2 lässt Klicks durch (BUG-118)
- Beobachtet mit M5 „Skin Settings“: Über jedem Einstellungsblock (`Panel` mit Knöpfen) liegt als
  späteres Geschwister ein gleich großes `Panel` „…line“ (Rahmenbild, Skin mit
  `HitTestMode="2" HitTestMask="0"`). In der Referenz sind die Knöpfe darunter bedienbar.
- Regel: Ein Element, dessen `Skin`/`Texture` `HitTestMode` = 2 hat, nimmt die Maus nur dort an,
  wo sein gezeichnetes Bild **nicht durchsichtig** ist (Alpha > 0) [UNBESTÄTIGT: Schwelle;
  `HitTestMask` = 0 = Alphakanal des Bildes selbst]. Überall sonst geht der Klick (auch Hover,
  Mausrad, Kontextmenü) an das darunterliegende Element. `HitTestMode` = 1: nie (immer durch-
  lassen); 0 bzw. fehlend: wie bisher (ganzes Rechteck).

