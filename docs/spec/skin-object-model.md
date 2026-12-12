# Spec: Objektmodell der Skins (Struktur)

**Zweck:** Aufbau der Layout- und Schema-Dokumente (nach dem Decodieren gemäß
`skin-binary-xml.md`): Objekte, Eigenschaften, Platzierung, Bindings, Provider, Formulare. Diese
Version beschreibt die **Struktur** vollständig und die **Semantik** nur so weit, wie sie aus den
Daten folgt. Das Verhalten (Layout-Algorithmus, Zustände, Ereignisse) ist [UNBESTÄTIGT] und wird
in der Referenzumgebung beobachtet (`docs/cleanroom/REFERENZUMGEBUNG.md`). Katalog aller Klassen,
Eigenschaften und Binding-Quellen: `skin-object-model-katalog.md`.

**Stand:** 2026-12-11 · Spec-Team · Version 0.1 (Struktur)

## Quellen
- 197 Layout-/Schema-Dokumente aus 21 Katalog-Skins (ACS3 A/B, ACS4, ACS5), als Daten analysiert
  (lokal, nicht eingecheckt, heruntergeladen am 2026-12-11), strukturell vollständig ausgewertet.
- Öffentliches Blog aimp.ru (<https://www.aimp.ru/blogs/?p=1025>, gelesen 2026-12-11):
  Klassennamen mit Präfix `TASE…` (z. B. TASERating, TASEStateDisplay, TASEAnimator), Provider
  mit „access points“.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Dokumentarten
| Wurzel | Ressource | Inhalt |
|---|---|---|
| `skin` | `Schema` (genau eine je Skin) | globale Eigenschaften, Formulare, Provider, Lokalisierungen, Variablen |
| `layout` | je Formular/Rahmen (z. B. `AIMPMainForm`, `LyricsFrame`, `DropWheel`) | Objektbaum |

## 2. Schema (`skin`)
Attribute: `target` (Ziel-Engine, z. B. `450`), `edition`, `ID` (Kennung, Hex-Text),
`AllowColoration` (0/1, Einfärben durch den Benutzer erlaubt). `ID` erzeugt der Skin Editor bei jedem Bauen neu (128 Bit, 32 Hex-Ziffern, beobachtet), optional `CompatibilityMode`,
`ScaleFactors`, `AutoAdjustForInBetweenScaleFactors`, `AutoAdjustForUnsupportedScaleFactors`.
Kinder:
- `properties` mit Gruppen `menu`/`Menu`, `hint`/`Hint`, `blur`, `resources`, `misc`: je
  `property`-Liste. Groß-/Kleinschreibung der Gruppennamen variiert, **Namen sind ohne Beachtung
  der Groß-/Kleinschreibung zu vergleichen**. `resources` enthält `item`-Einträge mit
  `property`-Listen (Ressourcen-Repository: Farben, Schriften, Texturen nach ID, siehe
  `skin-resources.md`).
- `forms`: `form name="…" master="…"?` mit `properties`. `master` verweist auf ein anderes
  Formular (Vererbung/Andocken [UNBESTÄTIGT]).
- `providers`: Skin-eigene Provider `provider name="…" class="…"` mit `properties` und
  optional `items` (Klassen: siehe Katalog, z. B. `LogicalOperatorCounter`,
  `ScriptableEventHandler`, `CustomContextMenu`).
- `localizations default="…"`: `item`-Einträge mit Text (Verweis auf Sprachressource Typ 6).
- `variables` (nur ACS5): Benutzervariablen [UNBESTÄTIGT].

## 3. Objektbaum (`layout`), neuer Dialekt (ACS3 B, ACS4, ACS5)
```xml
<layout AllowResizeByWidth? AllowResizeByHeight?>
  <items>
    <item class="Klasse" name="Name">          <!-- Container-Objekt -->
      <properties> property* </properties>
      <items> item* </items>                     <!-- untergeordnete Container -->
      <controls> control* </controls>            <!-- Steuerelemente darin -->
    </item>
  </items>
</layout>
```
- `item` = Container-artige Objekte, die nach `Alignment` angeordnet werden (z. B.
  `LayoutContainer`, `LayoutTabbedGroup`, `LayoutSplitView`). `control` = Steuerelemente mit
  absoluter/verankerter Platzierung (`PlaceInfo`, §5). Ein `control` kann selbst `controls`
  enthalten (Verschachtelung, z. B. `Panel`).
- `control link="Name"` ohne `class`/`name` (120 Vorkommen) verweist auf ein anderswo definiertes
  Objekt. Das Ziel ließ sich in der Stichprobe keiner Definition mit `name` zuordnen
  [UNBESTÄTIGT: vermutlich Formular- oder Altdialekt-Name].
- Objektnamen sind eindeutig innerhalb eines Skins [UNBESTÄTIGT] und Ziel von Bindings (§6) und
  Skripten (`FindObject('Name')`).

### Alter Dialekt (ACS3 Variante A)
`layout` enthält `item`-Elemente direkt mit Attributen statt Eigenschaften: `Class`, `Name`,
`Align`, `AlignLevel`, `AlignMargins`, `MinSize`, `MaxSize`, `ClipChildrens`,
`AllowResizeByWidth`/`AllowResizeByHeight`. Verschachtelung über `item` in `item`. Abbildung
auf den neuen Dialekt: `Align`→`Alignment`, `AlignLevel`→`AlignmentLevel`,
`AlignMargins`→`AlignmentMargins`, `MinSize`→`SizeMinimal`, `MaxSize`→`SizeMaximal`,
`ClipChildrens`→`ClipChildren` [UNBESTÄTIGT, aus Namensgleichheit abgeleitet].

## 4. Eigenschaften
```xml
<property name="N" value="W" [Zusatzattribute]>  [<property …/>* | <link …/>*]  </property>
```
- **Einfach:** `name` + `value`.
- **Zusammengesetzt:** Unter-`property`-Elemente, adressiert als `Eltern.Kind` (z. B. `Font.Height`,
  `Fonts.Hot.Color`, `Color.Value`). Fehlt `value`, gilt der Vorgabewert.
- **Zusatzattribute** am `property`-Element: `AllowColoration` (Einfärbung für diese Ressource),
  `link` (Wert wird aus einer Ressource/einem anderen Objekt übernommen [UNBESTÄTIGT]),
  `HitTestMode`/`HitTestMask`, `MaskFrame`, `CoverFrame`, `ColorMode`/`ColorID`, `ShadowColor`,
  `Scalable`.
  Beobachtet im Skin Editor (2026-12-12): Textureinstellung „Allow users to change hue“ =
  `AllowColoration="1"`, „Adjust for unsupported scale factors“ = `Scalable="1"`; fehlendes
  Attribut = aus (Details: `skin-image-formats.md` §4.7). `PlaceInfo` trägt seine Werte nur als Attribute (§5).
- **Wertformate** (aus allen Vorkommen abgeleitet): Ganzzahl; Bool `True`/`False` (vereinzelt
  klein geschrieben → ohne Beachtung der Groß-/Kleinschreibung lesen); Paare/Listen mit Komma
  (`SizeMinimal="210,220"`, `AlignmentMargins="l,o,r,u"`); Aufzählungen mit Präfix
  (`laClient`, `taCenter`, `fqAntialiased`, `fsBold`, `pmMainMenu`, `ldHorizontal`); Mengen als
  Komma-Liste (`csWidth,csHeight`); Farben als vorzeichenlose 32-Bit-Dezimalzahl `0xAARRGGBB`
  [UNBESTÄTIGT: Kanalreihenfolge; Werte wie `4294967295` = Weiß deckend sind konsistent];
  Ressourcennamen (`Name.Skin`, `Name.Texture`); Ressourcen-IDs (`Skin.Fonts.Buttons`,
  `Skin.Color.…`); Textvorlagen (`%T`, `%time(HMS;:;Z)`, → `skin-templates.md`).
- Schriften: kompakt `Name,Farbe,Höhe,Stil` (z. B. `Tahoma,5855577,12,2`) oder zusammengesetzt
  (`Font.Name`, `.Height` – negativ = Pixel, positiv = Punkt [UNBESTÄTIGT], `.Color`, `.Style`,
  `.Quality`, `.Shadow.*`, `.ID` = Verweis ins Ressourcen-Repository).

## 5. Platzierung
- `control`: `<property name="PlaceInfo" anchors="L,O,R,U" margins="l,o,r,u" Size="B,H"/>`.
  `anchors` = 0/1 je Seite, `margins` = Abstände zu den Seiten des Elternobjekts, `Size` =
  Größe. Vermutete Regel: Seite verankert → Abstand fest; links und rechts verankert → Breite
  folgt dem Elternobjekt; nur rechts → rechtsbündig [UNBESTÄTIGT, Beobachtung nötig].
- `item`: `Alignment` (`laClient`, `laTop`, `laBottom`, `laLeft`, `laRight`, …),
  `AlignmentLevel` (Reihenfolge), `AlignmentMargins`, `SizeMinimal`/`SizeMaximal`, `AutoSize`,
  `AutoHide` + `AutoHideParentSizeThreshold`, `ClipChildren`. Andocken nach Seiten wie bei
  Docking-Layouts [UNBESTÄTIGT].

## 6. Bindings
```xml
<property name="Bindings">
  <link Source="Quelle" SourcePin="Pin" TargetPin="Pin" [Expression="…"] [TextFormat="…"]/>*
</property>
```
- Verbindet einen Ausgang (`SourcePin`) einer Quelle mit einem Eingang (`TargetPin`) dieses
  Objekts. Quellen: eingebaute Provider (`prv…`, z. B. `prvPlayerState.TrackPosition`),
  eingebaute Aktionen (`ac…`, Pins `Action`, `State`, `Flashing`), andere Objekte des Skins
  (Name), Skin-eigene Provider (§2). Liste: Katalog Abschnitt B.
- `Expression`: Umrechnung des Werts, eigene Ausdruckssprache, z. B. `(value + 1) MOD 3`,
  `NOT Value`, `If(Value = 0,1,Value)`, `Value + ScrollDelta` → `skin-binding-expressions.md`.
  Schlüsselwörter und Bezeichner ohne Beachtung der Groß-/Kleinschreibung.
- `TextFormat`: Textvorlage für die Ausgabe (`%IF(%Title,%Title,%FileName)`) →
  `skin-templates.md`.
- Richtung, Aktualisierungszeitpunkt, Rückkanal (z. B. Schieberegler setzt Lautstärke):
  [UNBESTÄTIGT].

## 7. Skripte
Objekte und Provider verweisen auf Skriptressourcen über Eigenschaften (z. B. `OnClick` =
Ressourcenname, Provider `ScriptableEventHandler`/`ScriptableOperatorCounter`). Format:
`skin-script.md`. Aufrufkonvention und API: `skin-script-runtime.md`.

## Offene Punkte
1. Layout-Algorithmus (§5) und Vorgabewerte aller Eigenschaften.
2. Zustände der Steuerelemente ↔ Einzelbilder: für Buttons geklärt in `skin-data-providers.md` §5;
   übrige Elementklassen offen.
3. Semantik der Provider/Aktionen: `skin-data-providers.md` (+ Katalog); offen sind die Quellen
   ohne Hilfeseite.
4. Ziel von `control link`.
5. Ausdruckssprache der Bindings und Textvorlagen (eigene Specs).

## Testfälle
Strukturtests mit synthetischen Dokumenten: beide Dialekte → gleiches Modell; zusammengesetzte
Eigenschaften mit Punktnamen; alle Wertformate aus §4 (inkl. Fehlerfälle: kaputte Listen,
unbekannte Aufzählung → Warnung, Vorgabewert); Bindings mit/ohne Expression.
