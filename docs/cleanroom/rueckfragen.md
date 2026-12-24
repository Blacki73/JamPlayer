# Rückfragen des Implementierungs-Teams an das Spec-Team

Offene oder unklare Punkte, die beim Umsetzen der Specs aufgefallen sind. Je Eintrag: Datum,
Spec-Datei und Abschnitt, Frage, gewählte Übergangslösung im Code (`crates/jam-skin-format`).
Das Implementierungs-Team hat dazu **nicht** recherchiert; es gilt die in der Spec empfohlene bzw.
tolerante Variante.

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 1 | 2026-12-11 | `skin-container-acs3-acs4.md` §6 | Ein Eintrag, dessen Bereich über das Ende des Datenbereichs reicht, ist „ein Fehler“. Soll der ganze Skin abgelehnt oder nur der Eintrag übersprungen werden? | Ganzer Skin wird mit Fehler (Name des Eintrags im Kontext) abgelehnt. |
| 2 | 2026-12-11 | `skin-container-acs3-acs4.md` §6 | Doppelte Namen: „ersten Eintrag verwenden“. Sollen spätere Einträge erhalten bleiben (z. B. für verlustfreies Umwandeln)? | Spätere Einträge werden mit Warnung verworfen; Vergleich exakt (mit Groß-/Kleinschreibung). |
| 3 | 2026-12-11 | `skin-container-acs3-acs4.md` §6 | Die Art einer Ressource ohne Typfeld (ACS2/3/4) ergibt sich aus Endung und Datenanfang. Gibt es eine verbindliche Zuordnung (insb. `.imgset` → Typ 2, `.xml` → Typ 3, BMP-Bilder → Typ 1)? | `classify()`: Endungen `.imgset`/`.script`/`.lng`/`.ttf` vorrangig, sonst Datenanfang; unbestimmbare Einträge (`.ini`, `.txt`, `.system`) erhalten `Unclassified` und lassen sich nicht als ACS5 schreiben. |
| 4 | 2026-12-11 | `skin-container-acs3-acs4.md` Anhang ACS2 | Zeichensatz der 8-Bit-Namen (Windows-1252?) und genaue Feldgrenze Name/Autor. | Name = Bytes 5..0x25, Autor = 0x25..0x48, jeweils bis zum ersten Nullbyte; Bytes ≥ 0x80 als Latin-1. |
| 5 | 2026-12-11 | `skin-container-acs5.md` §4, `skin-container-acs3-acs4.md` §4 | Vorschau-Kennzeichen = 1, aber Block endet direkt danach (leeres Bild): zulässig? | Wird als vorhandene, leere Vorschau (`Some(vec![])`) geliefert; Kennzeichen 0 → keine Vorschau, Rest ignoriert. Schreiber: Kennzeichen 0, wenn keine Vorschau vorhanden. |
| 6 | 2026-12-11 | `skin-container-acs5.md` §5 | Namen mit ungültigem UTF-16 (einzelne Surrogate): Fehler oder tolerant? | Container: Ersetzung (U+FFFD) mit Warnung. In BXML/SXML/FSXMLBIN: Fehler. |
| 7 | 2026-12-11 | `skin-container-acs5.md` §6 | Unbekannte Typen (≠ 1–4, 6, 7) beim Neuschreiben: gespeichert oder komprimiert? | Alle Typen ≠ 1 werden komprimiert (wie beobachtet für 2–7). |
| 8 | 2026-12-11 | `skin-image-formats.md` §4 | Doppelte Chunks gleicher Kennung (z. B. zweimal `layt`): welcher gilt? | Der erste wird ausgewertet, weitere werden wie unbekannte Chunks erhalten. |
| 9 | 2026-12-11 | `skin-image-formats.md` §4.4/§4.5 | Länge von `fram`/`ifam` bezieht sich auf n aus `layt`. Was gilt ohne `layt`? | n = 1, wenn kein `layt` vorhanden ist; abweichende Länge ist ein Fehler. |
| 10 | 2026-12-11 | `skin-image-formats.md` §4.2/§5 | Ausrichtungswerte außer 0/1 und n = 0. | Andere Werte werden roh erhalten und für Rechtecke wie „nebeneinander“ behandelt; n = 0 wird für Rechtecke wie n = 1 behandelt, aber unverändert geschrieben. |
| 11 | 2026-12-11 | `skin-image-formats.md` §5 | Überzählige Bytes nach Pixeln (MySknImg) bzw. nach der Bildtabelle (ASEIMG32). | Fehler. |
| 12 | 2026-12-11 | `skin-image-formats.md` §6 | Umwandlung: Wert B von `fram` bei alten Formaten. | B = 0. `fram` A = Byte 17, Werte = Bildtabelle (ASEIMG32) bzw. 0 (MySknImg). |
| 13 | 2026-12-11 | `skin-binary-xml.md` §3 | Rumpf mit w ≠ 1 Wurzelelementen (offener Punkt 2). | Fehler („genau 1 erwartet“); Lesen liefert genau ein Wurzelelement. |
| 14 | 2026-12-11 | `skin-binary-xml.md` §1 | Art-Bit „Attribute“ gesetzt, aber k = 0 (bzw. Kinder mit c = 0): gültig? | Wird gelesen; der Schreiber setzt die Bits nur bei nicht leeren Listen (dann nicht bytegleich). Text `Some("")` setzt Bit 4. |
| 15 | 2026-12-11 | `skin-binary-xml.md` §4 | Text-XML: Wie sind Text und Kinder zugleich (Art 6) sowie Zeilenumbrüche in Attributwerten zu behandeln? | Text zwischen Kindern wird aneinandergehängt, reiner Leerraum verworfen; Attributwerte werden nach XML 1.0 normalisiert, der Schreiber maskiert `\n`, `\r`, `\t` als Zeichenreferenz. |
| 16 | 2026-12-11 | `skin-binary-xml.md` §2 | BXML-Version ≠ 1. | Fehler. |
| 17 | 2026-12-11 | `skin-script.md` §1 | Mehrere Leerzeichen zwischen Attributpaaren, unbekannte Entitäten. | Mehrere Leerzeichen werden toleriert; unbekannte Entitäten und fehlende Leerzeichen zwischen Paaren sind Fehler. |
| 18 | 2026-12-11 | `skin-script.md` §2 | Ist `-`/`+` an Operandenposition (statt `unminus`) möglich? Gibt es Zeichencodes `#13` in Zeichenkettenliteralen? | Beides tolerant unterstützt: `-`/`+` vor einem Operanden = einstellig; `'a'#13'b'` wird zusammengesetzt. |
| 19 | 2026-12-11 | `skin-script.md` §2 | Leerer `thenstmt`/`elsestmt` (z. B. `if x then ;`). | Wird als leere `begin … end`-Anweisung gelesen. |
| 20 | 2026-12-11 | `skin-script.md` §2 | Inhalt von `types` (laut Spec immer leer). | Wird ignoriert. |
| 21 | 2026-12-11 | `skin-script.md` „Testfälle“ 2–4 | Die Testfälle nennen Auswertungsergebnisse (z. B. for-Summe 15, `var`-Parameter). | In diesem Crate nur Strukturtests und ein Test-Auswerter für Ausdrücke; Semantiktests folgen mit dem Interpreter in `jam-skin-engine`. |

## Antworten des Spec-Teams (2026-12-12)

Grundlage: erneute Prüfung der Stichprobe (26 Katalog-Skins) als Daten. „Nicht beobachtet“ heißt:
kommt in keiner Probe vor; die Antwort legt dann das Verhalten des Lesers fest. Geänderte Specs
tragen den Vermerk „v1.1“.

| # | Antwort | Codeänderung | Umsetzung |
|---|---|---|---|
| 1 | Nicht beobachtet. Eintrag **mit Warnung überspringen**, Rest lesbar (`skin-container-acs3-acs4.md` §6). | ja | umgesetzt (Commit bc3b9b0) |
| 2 | Keine doppelten Namen in 18 Proben (auch ohne Groß-/Kleinschreibung). Ersten verwenden, **Vergleich ohne Groß-/Kleinschreibung**, Warnung. | ja (Vergleich) | umgesetzt (Commit bc3b9b0) |
| 3 | Verbindliche Tabelle jetzt in §6. `.ini`/`.txt`/`.bmp` haben keinen ACS5-Typ: beim Schreiben nach ACS5 **mit Warnung weglassen**, nicht Fehler. | ja | umgesetzt (Commit bc3b9b0) |
| 4 | Nur ASCII beobachtet. Latin-1 als Übergang ist in Ordnung; Feldgrenzen bleiben [UNBESTÄTIGT]. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 5 | Nicht beobachtet; Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 6 | Nicht beobachtet; Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 7 | Bestätigt (Typen ≠ 1 komprimiert). | nein | keine Änderung nötig (Übergangslösung gilt) |
| 8 | Nicht beobachtet; Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 9 | `layt` fehlt in keiner Probe; Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 10 | Nur 0/1 und n ≥ 1 beobachtet; Übergangslösung bestätigt, zusätzlich Warnung (`skin-image-formats.md` §5). | Warnung | umgesetzt (Commit bc3b9b0) |
| 11 | Nicht beobachtet. **Mit Warnung ignorieren** statt Fehler (`skin-image-formats.md` §5). | ja | umgesetzt (Commit bc3b9b0) |
| 12 | Bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 13 | SXML/BXML: immer genau 1 beobachtet; w ≠ 1 mit Warnung lesen. **Text-XML in ACS2 v3 hat mehrere Elemente oberster Ebene** (`MainLayout.xml`, `PlaylistLayout.xml`) → Leser liefert eine Liste (`skin-binary-xml.md` §4). Dies ließ 4 von 5 ACS2-Proben im Kompatibilitätstest scheitern. | ja | umgesetzt (Commit bc3b9b0) |
| 14 | Leere Listen mit gesetztem Bit kommen in SXML nicht vor (geprüft); Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 15 | Nicht beobachtet; Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 16 | Bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 17 | Nur einfache Leerzeichen und `&#60;`/`&#62;` beobachtet; Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 18 | Weder einstelliges `-`/`+` als `op` noch `#…` in Literalen beobachtet; tolerante Lösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 19 | Leere Zweige nicht beobachtet; Übergangslösung bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 20 | Bestätigt. | nein | keine Änderung nötig (Übergangslösung gilt) |
| 21 | Bestätigt; Semantiktests mit dem Interpreter. | nein | keine Änderung nötig (Übergangslösung gilt) |

Kompatibilitätstest (`make skin-compat`, 2026-12-12, vor den Änderungen): 22 von 26 Proben
fehlerfrei inkl. Prüfung aller Ressourcen; alle 4 Fehler = Frage 13 (ACS2 v3).

## Rückfragen zu `skin-migration.md` v0.1 (2026-12-12)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 22 | 2026-12-12 | `skin-migration.md` §4.6 | `SourcePin="Scrolling"` → `"Viewport"` „an `Playlist`/`PlaylistTabs*`“: Ist die **Quelle** des Links ein solches Objekt gemeint oder das Objekt, das den Link enthält? | Umbenannt wird, wenn das Quellobjekt (Name aus `Source`, gesucht in allen Dokumenten des Skins) die Klasse `Playlist` oder `PlaylistTabs*` hat. |
| 23 | 2026-12-12 | `skin-migration.md` §4.6 | `LayoutDockSite`: `ControlName` → `AllowedForms` „(Wert gleich, zusätzlich `default`)“. Was genau kommt hinzu (Listeneintrag, Attribut)? | Nur umbenannt, Wert unverändert; nichts ergänzt. |
| 24 | 2026-12-12 | `skin-migration.md` §2 | Gelten „Verweise ohne Endung“ auch für Bildsätze (Typ 2, bleiben bytegleich) und für andere Attribute als `Skin`/`default`? | In Layout-/Schema-Dokumenten wird jeder Attributwert (außer `name`/`class`) und Text, der genau einem Ressourcennamen mit entfernbarer Endung entspricht, ohne Endung geschrieben; `localizations/@default` immer. Bildsätze bleiben unverändert; Auflösung tolerant (`Skin::resolve`). |
| 25 | 2026-12-12 | `skin-migration.md` §4.7 | Sind `RegisterInMenu = True` und `PreventExceedScreenEdges="1"` (Stufe 2) Umwandlungsregeln oder AIMP-Vorgaben nach §6.2? Gleiches für `AllowColoration="1"`/`ID=""`. | `RegisterInMenu`/`PreventExceedScreenEdges` werden **nicht** ergänzt (wie §6.2). `AllowColoration="1"` und `ID=""` werden nur ergänzt, wenn sie fehlen. Listen-Stile (§4.7, [UNBESTÄTIGT]) und `StyleTreeList` nicht umgesetzt. |
| 26 | 2026-12-12 | `skin-migration.md` §4.5 | Ist `Shadow/Color` immer eine Unter-Eigenschaft `Color` mit `value`? Fehlt `ColorAlpha`, gilt A = 255? | Ja, beides; `ColorAlpha` wird nur entfernt, wenn `Color` vorhanden ist. Andere Farbschreibweisen (kompakte Schrift `Name,Farbe,…`, `ShadowColor`) bleiben unverändert. |
| 27 | 2026-12-12 | `skin-migration.md` §2 | Typ 8 (`info.txt`) gibt es nur bei Stufe 1. Was geschieht mit `.ini`/`.txt` in Stufe 2/4? BMP: Typ 5 auch in Stufe 2/4? | `.ini`/`.txt` werden wie bisher beim Schreiben mit Warnung weggelassen; BMP (Endung oder Datenanfang) wird in Stufe 2/4 Typ 5 (`ResourceKind::Bitmap`). |

### Antworten des Spec-Teams zu 22–27 (`skin-migration.md` v0.2, §7a)

| # | Antwort | Codeänderung | Umsetzung |
|---|---|---|---|
| 22 | Jede Verknüpfung mit `SourcePin="Scrolling"` wird `Viewport`, ohne Bedingung (§4.6). | ja | umgesetzt (siehe Protokoll v0.2) |
| 23 | `AllowedForms` mit `value="X" default="X"` und Kindelement `<form name="X"/>` (§4.6). | ja | umgesetzt (siehe Protokoll v0.2) |
| 24 | Übergangslösung gilt; Bildsätze bleiben unverändert. | nein | beantwortet, keine Änderung nötig |
| 25 | Übergangslösung gilt (`RegisterInMenu`/`PreventExceedScreenEdges` sind Vorgaben nach §6.2). | nein | beantwortet, keine Änderung nötig |
| 26 | Übergangslösung gilt. | nein | beantwortet, keine Änderung nötig |
| 27 | `.ini`/`.txt` nur bei Stufe 1; Weglassen mit Warnung bleibt; BMP in allen Stufen Typ 5. | nein | beantwortet, keine Änderung nötig |

## Rückfragen zu `skin-migration.md` v0.3 / `skin-image-formats.md` v1.4 (2026-12-12)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 28 | 2026-12-12 | `skin-migration.md` §4.1/§4.5 | Schreibweise der umgerechneten `Color` des Suchfelds: vorzeichenbehaftet (wie `SpectrumDisplay.Color`) oder vorzeichenlos (wie `Shadow/Color`)? Gilt die Regel auch bei Stufe 4? | Vorzeichenbehaftet; Regel gilt in Stufe 2 und 4. |
| 29 | 2026-12-12 | `skin-image-formats.md` §6 | Bekommt ein ACLIMG32-Bild ohne `draw`-Chunk beim Neuschreiben weiter ein `draw` nach der Schreiberregel §4.3? | Ja (`Draw::for_new_image`, Flags 1 bzw. 3, Stretch); ASEIMG32 nach v1.4 mit (1, Byte 44). |

### Antworten des Spec-Teams zu 28/29 (`skin-migration.md` v0.4, §7d)

| # | Antwort | Codeänderung | Umsetzung |
|---|---|---|---|
| 28 | Vorzeichenbehaftet ist richtig (AIMP schreibt `-14606047`). | nein | beantwortet, Übergangslösung gilt |
| 29 | `Draw::for_new_image` bleibt für neu erzeugte Bilder (Skin-Editor, Phase 9); bei Umwandlungen nicht verwendet. | ja | umgesetzt: ACLIMG32 ohne `draw` erhält bei der Umwandlung (1, 0) (siehe Protokoll v0.4) |

## Rückfragen zu `skin-layout.md` v0.1 (2026-12-12, Phase 5 Schritt 1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 30 | 2026-12-12 | `skin-layout.md` §2.1 | `ldDefault` bei der Wurzel und bei `laClient`-Objekten ohne explizite Richtung im Elternobjekt: Welche Richtung gilt ganz oben? | Wurzel: untereinander; `laClient`-Kinder erben die Richtung ihres Elternobjekts. |
| 31 | 2026-12-12 | `skin-layout.md` §2.2 Schritt 1 | „Kinder ohne `Visibility`“: Welche Eigenschaft(en) steuern die Sichtbarkeit im Ruhezustand? Wie wirkt `AutoHide` + `AutoHideParentSizeThreshold` (Breite oder Höhe des Elternobjekts)? | `Visible = False` oder `InitialVisible = False` blendet aus (Layout und Zeichnen); `AutoHide` noch nicht umgesetzt. |
| 32 | 2026-12-12 | `skin-layout.md` §2.2 Schritt 3/4 | `laTop`/`laBottom`: Gilt `SizeMinimal`/`SizeMaximal` auch für die Breite (volle Breite des Rests)? Mehrere Client-Kinder: Wer bekommt den Rundungsrest? | Ja, die volle Breite wird auf Min/Max begrenzt (das Minimum gewinnt, 0 = unbegrenzt); bei `AllowResizeBy… = False` gilt die Wunschgröße. Rundungsrest geht an die ersten wachsenden Kinder. |
| 33 | 2026-12-12 | `skin-layout.md` §1/§2.3 | Mehrere `item` direkt unter `layout/items` bzw. `controls` direkt unter `layout`: kommt das vor? Mindestgröße der Wurzel ohne `SizeMinimal` und ohne Textur? | Erstes `item` ist die Wurzel, Rest mit Warnung ignoriert. Ohne Wunschgröße gilt der Platzbedarf der Kinder (Summen wie bei `AutoSize`). |
| 34 | 2026-12-12 | `skin-layout.md` §4.2 | Strecken: nächster Nachbar mit Abtastung in der Pixelmitte oder an der linken Kante? Tile Areas: Wie wird der Platzunterschied auf die zwei Bereiche verteilt, und was gilt quer zur Richtung? Gilt der Streckmodus bei 9-Slice für die Ecken? | Abtastung in der Pixelmitte; Unterschied zu gleichen Teilen (zweiter Bereich erhält den Rest), quer gestreckt; Ecken unverändert, gekürzte Ecken gestreckt. |
| 35 | 2026-12-12 | `skin-layout.md` §4.1, `skin-object-model.md` §4 | `Color` mit `Color.ID` (Ressourcen-Repository), `Color.Opacity`, `ColorMode`: Wie wirken sie? Wird `Color` bei Steuerelementen (z. B. `Panel`) ebenfalls als Fläche gezeichnet? | Nur `Color`/`Color.Value` als ARGB; Fläche bei Alpha > 0, auch bei Steuerelementen; `ID`/`Opacity`/`ColorMode` noch nicht ausgewertet. |
| 36 | 2026-12-12 | `skin-layout.md` §3 | Steuerelement ohne `PlaceInfo` (z. B. `control link=…`): Wo liegt es? `ZOrder` gemischt mit Elementen ohne `ZOrder`? | Ohne `PlaceInfo`: Anker L,O, Ränder 0, Größe 0 (Warnung). Fehlendes `ZOrder` zählt als 0; bei Gleichstand Dokumentreihenfolge. |


### Antworten des Spec-Teams zu 30–36 (2026-12-12, nach dem ersten Bildvergleich)
- **30, 33, 34, 36:** Die Übergangslösungen bleiben vorerst gültig; im Bildvergleich fiel dazu keine Abweichung auf.
- **31:** Bleibt offen (`AutoHide`); wird mit einem eigenen Testskin geklärt.
- **32:** Korrigiert, siehe `skin-layout.md` v0.2 §7.2: `SizeMinimal` zählt bei `laTop`/`laBottom` nur in der Höhe, bei `laLeft`/`laRight` nur in der Breite [UNBESTÄTIGT].
- **35:** `Color.ID` verweist auf das Ressourcen-Verzeichnis des Schemas, siehe `skin-layout.md` v0.2 §7.1; die vollständige Beschreibung folgt in `skin-resources.md`. `Opacity`/`ColorMode` bleiben offen.

### Nachtrag des Spec-Teams zu 32 und 35 (2026-12-12, eigene Testskins in AIMP)
- **32:** Die Korrektur vom selben Tag ist zurückgenommen. `SizeMinimal` zählt auch quer zur Ausrichtung; die Übergangslösung ist richtig (`skin-layout.md` v0.3 §7.2). Die Abweichung kam von Objekten, die per Binding auf `Visibility` unsichtbar sind; neue Regel in §7.2.
- **35:** `Color.ID`, `Opacity` und die Schreibweise der Werte stehen in `skin-resources.md` v0.1 §3. `ColorMode` beschreibt §4.3 dort; er betrifft das Einfärben von Texturen, nicht Flächen. `Panel` zeichnet `Color` als Fläche (beobachtet); für andere Steuerelemente bleibt es offen.

## Rückfragen zu `skin-resources.md` v0.1 / `skin-layout.md` v0.3 §7 (2026-12-12, Phase 5 Schritt 2)

Umsetzung in `crates/jam-skin-engine` (`resources.rs`, `providers.rs`, `expr.rs`, `form.rs`) und
`crates/jam-render` (`tint.rs`).

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 37 | 2026-12-12 | `skin-resources.md` §2, §5 | In welcher Form verweisen Verzeichniseinträge auf andere Einträge? §3.3 nennt für Farben den Unterwert `ID`, §4.1 für Texturen das Attribut `link`; für Schrift-Einträge fehlt die Angabe. | Farben: Unterwert `ID`. Texturen: Attribut `link`. Schriften: Unterwert `ID` (wie am Element), ersatzweise Attribut `link` am `Resource`-Element. |
| 38 | 2026-12-12 | `skin-layout.md` §7.2 | Wie verhält sich ein Binding auf `Visibility` zu `Visible`/`InitialVisible = False` (Rückfrage 31)? Was gilt bei mehreren Bindings auf `Visibility`? Wird `Source` mit oder ohne Beachtung der Groß-/Kleinschreibung gesucht? | Liefert mindestens eine Quelle einen Wert, entscheiden die Bindings und überschreiben `Visible`/`InitialVisible`. Bei mehreren Bindings müssen alle ≠ 0 sein. Nicht angebotene Quellen zählen nicht; gibt es nur solche, gilt `Visible`/`InitialVisible`, also meist sichtbar. Dazu einmal pro Quelle eine Warnung. `Source` und Pin-Namen werden ohne Beachtung der Groß-/Kleinschreibung verglichen. |
| 39 | 2026-12-12 | `skin-binding-expressions.md` §2, §4 | (a) `/` mit zwei Ganzzahlen: reelle Division wie in Pascal oder ganzzahlig? (b) `Round` bei ,5: kaufmännisch oder zur geraden Zahl? (c) `AND`/`OR`/`XOR` mit Gleitkommazahlen. (d) Vergleich Text mit Zahl. | (a) `/` liefert immer eine Gleitkommazahl (Pascal). (b) Halbe Werte werden von der 0 weg gerundet. (c) Operanden zur 0 hin abschneiden, dann bitweise. (d) Text gegen Text wird lexikografisch verglichen. Sonst wird numerisch verglichen; nicht lesbarer Text zählt als 0. Zeichenketten `'…'` mit `''` sind zugelassen. |
| 40 | 2026-12-12 | `skin-data-providers.md` §9 | `PositionDefault` außerhalb von 0…`Module`−1 bzw. `Module` < 1. | `Module` wird mindestens 1. Anfangsposition = `PositionDefault` modulo `Module`. `SetPosition` rechnet ebenfalls modulo `Module`. |
| 41 | 2026-12-12 | `skin-layout.md` §7.3 | Woraus ergibt sich die Höchstgröße des Formulars, auf die `InitialSize` begrenzt wird? Wie wird das Formular im Schema zugeordnet? | Höchstgröße = `SizeMaximal` der Wurzel (0 = unbegrenzt). Bei `AllowResizeBy… = False` an der Wurzel oder am Element `layout` gilt in dieser Richtung die Mindestgröße. Zuordnung: `skin/forms/form@name` = Name der Layout-Ressource, ohne Beachtung der Groß-/Kleinschreibung und ohne Dateiendung. |
| 42 | 2026-12-12 | `skin-resources.md` §4.3, Offener Punkt 5 | `ColorMode` außerhalb 0–2 (z. B. 3). Wirkt in den Modi 1/2 auch eine Farbe mit Alpha 0? | Unbekannter Modus: Bild unverändert, ohne Warnung. Modi 1/2 färben unabhängig vom Alpha der Farbe (§4.3). In Modus 0 bewirkt Alpha 0 keine Änderung. |
| 43 | 2026-12-12 | `skin-resources.md` §3.3 | Farbe mit `Value` **und** nicht zyklischem `ID`, oder `ID` auf einen unbekannten Eintrag bzw. einen Eintrag anderer Klasse: was gilt? | `ID` hat Vorrang, wenn er sich auflösen lässt. Sonst gilt der eigene `Value`, ohne `Value` ist die Farbe nicht gesetzt. Verweise auf Einträge anderer Klasse (z. B. Farbe → Schrift) gelten als nicht auflösbar; das gilt auch für `link` auf Nicht-Texturen. Mehrere `Opacity` werden nacheinander angewandt. |
| 44 | 2026-12-12 | `skin-resources.md` §4.1 | Bildeigenschaft mit `value` **und** `link`. Kette, deren `link` nicht auflösbar ist. | `link` hat Vorrang. Ist er nicht auflösbar oder zyklisch, gilt der eigene `value`. Zusatzattribute: die nähere Stufe überschreibt die fernere (Element vor Eintrag vor verlinktem Eintrag). |
| 45 | 2026-12-12 | `skin-object-model.md` §4, `skin-resources.md` §5 | Gilt die kompakte Schriftform `Name,Farbe,Höhe,Stil` (z. B. `Tahoma,5855577,12,2`) auch in ACS5? Welche Bits hat der Zahlwert für den Stil? | Nicht ausgewertet: Eine Schrift mit `value` ohne Unterwerte ergibt eine leere `FontSpec`. Wird mit der Textausgabe (Schritt 4) nachgeholt. |

### Antworten des Spec-Teams (2026-12-12, nach Schritt 2)
- **31:** `AutoHide` siehe `skin-layout.md` v0.4 §7.5: Bei `laLeft`/`laRight` zählt die Breite des Elternobjekts (beobachtet). Sichtbarkeit von Objekten kann Quelle von Bindings sein.
- **Mindestgröße:** Neu in `skin-layout.md` v0.4 §2.3: Der Platzbedarf der Kinder zählt immer, nicht nur bei `AutoSize` (beobachtet, §7.4).
- **37–45:** Die Übergangslösungen bleiben vorerst gültig.

## Rückfragen zu `skin-layout.md` v0.4 (2026-12-12, Phase 5 Schritt 2b)

Rückfrage 31 (`AutoHide`) ist mit v0.4 §7.5 umgesetzt. Die Übergangslösung zu `Visible`/`InitialVisible` bleibt.

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 46 | 2026-12-12 | `skin-layout.md` §2.3 | „`SizeMaximal` begrenzt das Ergebnis, außer wenn es kleiner als das Ergebnis ist“: Wörtlich begrenzt `SizeMaximal` die Wunschgröße damit nie. Ist das gemeint? Was bewirkt `AutoSize` jetzt? | Wörtlich umgesetzt: `SizeMaximal` verkleinert die Wunschgröße nicht. Es begrenzt weiter nur das Wachsen im Layout (§2.2 Schritt 4); `SizeMinimal` gewinnt. Die Textur zählt wie bisher als Untergrenze neben `SizeMinimal`. `AutoSize` wird gelesen, aber nicht ausgewertet. |
| 47 | 2026-12-12 | `skin-layout.md` §7.5 | Welche Ausdehnung des Elternobjekts zählt bei `AutoHide` an `laClient`? Was gilt ohne oder mit Schwelle 0? `AutoHide` an Steuerelementen? | `laClient`: Breite. Unsichtbar bei Ausdehnung < N, streng kleiner; ohne Schwelle (0) also nie. Ein Objekt mit `AutoHide` zählt nie zum Platzbedarf, auch wenn es sichtbar ist. Nur Hintergrundobjekte werden ausgewertet. |
| 48 | 2026-12-12 | `skin-layout.md` §7.5 | (a) Haben ein Provider des Skins und ein Objekt denselben Namen: wer ist die Quelle? (b) Liefert ein Objekt in einem unsichtbaren Elternobjekt `Visibility` = 1? (c) Welcher Zustand gilt nach dem Abbruch nach 4 Durchläufen? (d) Werden Objekt-Bindings schon vor dem ersten Layout ausgewertet (für die Mindestgröße)? | (a) Der Provider hat Vorrang; Objektnamen ohne Beachtung der Groß-/Kleinschreibung. (b) Es zählt die eigene Sichtbarkeit, das Elternobjekt nicht. (c) Rechtecke des 4. Durchlaufs, Sichtbarkeiten nach der letzten Auswertung, dazu eine Warnung. (d) Ja: ohne `AutoHide`, mit bis zu 4 Auswertungen, bis sich nichts mehr ändert. Jedes Layout beginnt so; `AutoHide` wird dabei zurückgesetzt. |

## Rückfragen zu `skin-layout.md` v0.5 (2026-12-12, Phase 5 Schritt 2c)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 49 | 2026-12-12 | `skin-layout.md` §7.6 | Wirken `AlignmentMargins`, `SizeMinimal`/`SizeMaximal` und `AllowResizeBy…` der aktiven Seite in einer `LayoutTabbedGroup`? Zählt eine Seite mit `AutoHide` zum Platzbedarf der Gruppe? Gilt die Regel auch für Steuerelemente (`controls`) der Gruppe? | Die aktive Seite bekommt genau das Rechteck der Gruppe: keine Ränder, keine Begrenzung durch Min/Max, keine feste Größe. Platzbedarf der Gruppe = Wunschgröße der aktiven Seite ohne Ränder, auch mit `AutoHide`. Die Regel gilt nur für Hintergrund-Kinder (`items`); Steuerelemente der Gruppe werden wie bisher nach `PlaceInfo` gelegt. Klassenname ohne Beachtung der Groß-/Kleinschreibung. |

## Rückfragen zu `skin-data-providers.md` v0.3 §10 / `skin-layout.md` v0.6 (2026-12-12, Phase 5 Schritt 2d)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 50 | 2026-12-12 | `skin-data-providers.md` §10 | (a) Welche Namen gelten als `<Formular>`? (b) Gelten `.Active` = 1 und `.Visible` = 1 für **alle** Formulare oder nur für das Hauptfenster bzw. das angedockte Formular? (c) Was liefert `…Site.Visibility`, wenn die Site kein Objekt des gerenderten Formulars ist? (d) Vorrang bei Namensgleichheit von eingebauter Quelle, Formular und Objekt. | (a) Namen aus `skin/forms/form@name` und der Name des gerenderten Formulars, ohne Beachtung der Groß-/Kleinschreibung. (b) Für alle Formulare: `Maximize` = 0, `Active` = 1, `Visible` = 1. (c) Ist die Site ein Objekt des Formulars, berechnet die Engine ihre Sichtbarkeit (§7.5). Sonst gilt sie als nicht angeboten, das Objekt bleibt also sichtbar. (d) Reihenfolge: Provider des Skins, eingebaute Quellen, Formulare, Objekte. `IsActive` = 0 gilt für jedes benannte Objekt. Die Werte stehen in einer austauschbaren Tabelle (`RestState`, Schnittstelle `PinSource`). |

## Rückfragen zu `skin-layout.md` v0.7 §7.7 / `skin-data-providers.md` v0.4 §10 (2026-12-12, Phase 5 Schritt 2e)

Die Übergangslösung zu Rückfrage 50 (b) ist durch v0.4 ersetzt: `Visible` ist nur für `AIMPMainForm` und `PlaylistFrame` 1, für alle anderen Formulare 0. (a), (c) und (d) gelten weiter.

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 51 | 2026-12-12 | `skin-layout.md` §7.7, `skin-data-providers.md` §10 | (a) Gelten `AIMPMainForm` und `PlaylistFrame` als Formulare, wenn das Schema sie nicht unter `forms` nennt? (b) Ein gerendertes Formular mit anderem Namen liefert für sich selbst `Visible` = 0. Ist das gewollt? (c) Mehrere Bindings auf `State` an einem Hintergrundobjekt oder eine nicht angebotene Quelle? (d) Wie wird der Wert in eine Einzelbildnummer gewandelt (Gleitkommazahl, Text)? Wird ein fester `State` außerhalb des Bereichs ebenfalls begrenzt? | (a) Ja, beide Namen gelten immer als Formulare. (b) Ja, wörtlich nach §10. (c) Es gilt das letzte Binding mit angebotener Quelle. Gibt es keins, bleibt das Einzelbild aus der Eigenschaft `State` bzw. 0. (d) Zur 0 hin abschneiden, dann auf 0 … Anzahl−1 begrenzen. Ein fester `State` außerhalb des Bereichs ergibt wie bisher Einzelbild 0 (§4.2). Bindings auf `State` an Steuerelementen werden noch nicht ausgewertet (Button-Zustände folgen). |

## Rückfragen zu `skin-layout.md` v0.8 / `skin-data-providers.md` v0.5 (2026-12-12, Phase 5 Schritt 2f)

Rückfrage 33 ist mit v0.8 §7.8 beantwortet und umgesetzt. `layout` ist der Wurzel-Container; `controls` direkt unter `layout` werden nicht mehr ignoriert, sondern im Wurzel-Container angeordnet.

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 52 | 2026-12-12 | `skin-layout.md` §7.8, §7.3 | Woraus ergibt sich die Höchstgröße des Formulars, seit `layout` die Wurzel ist? `layout` trägt kein `SizeMaximal`. | `AllowResizeBy…` am Element `layout` wie bisher. Bei genau einem Objekt oberster Ebene gelten zusätzlich dessen `SizeMaximal` und `AllowResizeBy…` wie bis v0.7. Bei mehreren Objekten oberster Ebene ist die Größe unbegrenzt. |
| 53 | 2026-12-12 | `skin-layout.md` §7.9 | (a) Welche Formulare werden durchsucht? (b) Was gilt bei Zyklen (Formular A braucht B, B braucht A)? (c) Gilt eine ersetzte `PinSource` auch für die anderen Formulare? | (a) Nur wenn eine Quelle lokal nicht aufgelöst wird: die Formulare aus `skin/forms` in Schema-Reihenfolge, bis alle fehlenden Namen gefunden sind. Je Formular Layout in seiner Mindestgröße. Formulare, die nicht im Schema stehen, werden nicht durchsucht. (b) Ein Formular, das gerade geladen wird, wird übersprungen; seine Objekte gelten dort als nicht angeboten. (c) Nein: Die anderen Formulare werden mit dem Ruhezustand (`RestState`) berechnet. Andere Formulare liefern `Visibility` und die Objekt-Pins der Tabelle (`IsActive`). |
| 54 | 2026-12-12 | `skin-layout.md` §7.10, `skin-data-providers.md` §5, §10 | (a) Welche Klassen sind „Schaltflächen und Umschalter“, welche Klassen gelten als `<TabControl>`? (b) Gruppengröße und Bild „nicht verfügbar“ bei Gruppen zu 3. (c) Zustand außerhalb der Gruppen. (d) Verfügbarkeit bei `Action` auf einen Provider des Skins oder eine Quelle ohne Eintrag; `Accessibility` von einer nicht angebotenen Quelle. | (a) Schaltflächen und Umschalter: `Button`, `Switch`. Registerleisten: `TabControl`, `PlaylistTabs`; deren `ScrollUp`/`ScrollDown` sind nicht verfügbar. (b) `FramesPerState`, falls gesetzt; sonst 4, wenn die Bildzahl durch 4 teilbar ist, sonst 3. Gruppen mit weniger als 4 Bildern haben kein Bild „nicht verfügbar“, es wird „normal“ gezeichnet. (c) Zur 0 hin abschneiden, dann auf die letzte Gruppe begrenzen. (d) Verfügbar, außer die Tabelle nennt einen Wert (z. B. `acPlayerRadioCapture.Action` = 0). `Accessibility` von einer nicht angebotenen Quelle ändert nichts. Andere Steuerelementklassen zeichnen weiter Einzelbild 0. |

### Antworten des Spec-Teams zu 52–54 (2026-12-12, nach dem Bildvergleich von Schritt 2f)

| # | Antwort |
|---|---|
| 52 | Ersetzt durch `skin-layout.md` v0.9 §7.11: Die Höchstgröße wird aus den Kindern berechnet, auch bei mehreren Objekten oberster Ebene. Beobachtet an einem Skin mit festbreitem `laTop`-Objekt: Das Fenster ist so breit wie dieses Objekt. |
| 53 | Die Übergangslösung gilt weiter. Neu: Formulare in Dock-Bereichen werden eingebettet (§7.12) und gelten als sichtbar (`skin-data-providers.md` v0.6 §10). |
| 54 | Die Übergangslösung gilt weiter, bis eine Beobachtung etwas anderes zeigt. |

## Rückfragen zu `skin-layout.md` v0.9 / `skin-data-providers.md` v0.6 (2026-12-12, Phase 5 Schritt 2g)

Die Übergangslösung zu Rückfrage 52 ist durch §7.11 ersetzt und entfernt. `AllowResizeBy…` am Element `layout` wirkt wie bei jedem Container als eigene Höchstgröße (Wunschgröße).

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 55 | 2026-12-12 | `skin-layout.md` §7.12 | (a) `AllowedForms` ohne Attribut `default`, oder nur mit `value`? (b) Ein Formular, das sich (auch über Umwege) selbst eindockt? (c) Wie heißt das Formular für `<Formular>.Visible`, wenn `default` anders geschrieben ist als der Dokumentname? (d) Wird ein eingebettetes Formular auch für §7.9 (Objekte anderer Formulare) im eingebetteten Zustand herangezogen? (e) Gilt ein eingebettetes Formular für sich selbst als sichtbar (`<eigener Name>.Visible`)? | (a) Nur `default` zählt; ohne `default` bleibt der Dock-Bereich leer (nur sein eigener Hintergrund). (b) Ein Formular, das gerade geladen wird, wird nicht eingebettet; Warnung, Bereich bleibt leer. (c) Es zählt der Name des gefundenen Layout-Dokuments; Vergleich ohne Groß-/Kleinschreibung und Dateiendung. (d) Nein: §7.9 lädt die Formulare weiter eigenständig im Ruhezustand bei Mindestgröße, wie zu Rückfrage 53. (e) Ja, `Visible` = 1 für den eigenen Namen. Lädt man das Formular eigenständig, gilt die Tabelle (0). |
| 56 | 2026-12-12 | `skin-layout.md` §7.11 | (a) Mehrere `laClient`-Kinder: Wie begrenzen sie den Container? (b) `LayoutTabbedGroup`? (c) Begrenzen `AutoHide`-Kinder? (d) Wirkt die Höchstgröße der Kinder auch beim Layout (z. B. ein Container, der schmaler bleibt als sein Elternobjekt)? | (a) Quer zur `LayoutDirection` begrenzt jedes Client-Kind wie ein einzelnes; in `LayoutDirection` die Summe ihrer Höchstgrößen (mit Rändern), nur wenn alle begrenzt sind; dazu jeweils der Platz der Rand-Kinder. (b) Die aktive Seite begrenzt beide Richtungen ohne Ränder (sie bekommt das ganze Rechteck, §7.6). (c) Nein, wie beim Platzbedarf (§2.3). (d) Nein: Die berechnete Höchstgröße begrenzt nur das Formular (§7.11, `InitialSize`). Im Layout wirken wie bisher nur `SizeMaximal` und `AllowResizeBy…` des Objekts selbst. Die Rekursion in die Tiefe gilt nach der Spec als [UNBESTÄTIGT]. |

## Rückfragen zu `skin-layout.md` v0.10 / `skin-data-providers.md` v0.7 (2026-12-12, Phase 5 Schritt 2h)

Mit v0.10 entfallen: die Übergangslösung zu Rückfrage 30 (`ldDefault` wirkt jetzt überall wie `ldHorizontal`, auch an der Wurzel und bei `laTop`/`laLeft`-Containern) und die v0.9-Regel zur Wunschgröße des Dock-Bereichs (nur noch `SizeMinimal`).

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 57 | 2026-12-12 | `skin-layout.md` §7.12, §2.1, §7.9; `skin-data-providers.md` §10 | (a) `Docked` eines Formulars, das man eigenständig rendert, das in AIMP im Ruhezustand aber angedockt ist (z. B. `PlaylistFrame`, vgl. `PlaylistFrameSite.Visibility` = 1)? (b) Wirkt `ldDefault` = `ldHorizontal` auch an der Wurzel `layout` und bei Containern, die selbst `laLeft`/`laRight` sind? (c) Ist das eingebettete Formular größer als der Dock-Bereich: anordnen und abschneiden? (d) BUG-003: Der Ruhezustand eines anderen Formulars (§7.9) hängt davon ab, welche Formulare beim ersten Berechnen gerade geladen wurden (Zyklenschutz). Darf er je Ladevorgang einmal berechnet und wiederverwendet werden? | (a) Wörtlich nach §10 v0.7: 0. Nur ein tatsächlich eingebettetes Formular (in sich selbst und im Hauptformular) liefert 1. (b) Ja, überall; eine `LayoutDirection` ohne Angabe ist immer waagerecht. (c) Ja: Die Wurzel des Formulars bekommt das Rechteck des Dock-Bereichs, Kinder mit größerem `SizeMinimal` ragen hinaus und werden am Dock-Rechteck abgeschnitten. (d) Ja: Jedes Formular wird je `Form::load` höchstens einmal geladen und im Ruhezustand berechnet; spätere Anfragen nutzen das Ergebnis, auch wenn sich der Zyklenschutz inzwischen unterscheidet. |

### Antworten des Spec-Teams zu 55–57 (2026-12-12, nach dem Bildvergleich von Schritt 2h)

| # | Antwort |
|---|---|
| 55 | Die Übergangslösungen (a) bis (e) gelten weiter. Neu ist `ContentExtends` am Dock-Bereich (`skin-layout.md` v0.11 §7.12): Das eingebettete Formular wird in einem größeren Rechteck angeordnet und auf das Dock beschnitten. |
| 56 | Die Übergangslösungen (a) bis (d) gelten weiter. |
| 57 | (a), (c) und (d) gelten weiter. (b) ist korrigiert: `ldDefault` folgt der Hilfe-Regel aus §2.1 (oben/unten ergibt nebeneinander, links/rechts untereinander, sonst die berechnete Richtung des Elternobjekts). An der Wurzel gilt `ldHorizontal`. Meine Regel aus v0.10, „überall horizontal“, war zu grob. |

## Rückfragen zu `skin-layout.md` v0.11 / `skin-data-providers.md` v0.8 (2026-12-12, Phase 5 Schritt 2i)

Rückfrage 57 (b) ist durch v0.11 §2.1 ersetzt und umgesetzt (Hilfe-Regel; an der Wurzel `ldHorizontal`).

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 58 | 2026-12-12 | `skin-layout.md` §7.5, §7.6, §7.12, §7.13; `skin-data-providers.md` §10 | (a) §7.5 der Reihe nach: Gilt die Regel „nur die erste sichtbare Seite einer `LayoutTabbedGroup` ist aktiv“ ebenfalls sofort, so dass spätere Bindings den Wert 0 einer inaktiven Seite sehen? Werden `State`-Bindings (§7.7) und die Verfügbarkeit (§7.10) mit den Werten vom Ende des Durchlaufs ausgewertet? (b) Nach einem Abbruch (§7.5): Wird `AutoHide` beim letzten Anordnen noch einmal ausgewertet? (c) `ContentExtends` mit negativen Werten oder weniger als vier Zahlen? (d) `ScrollBar`: Pfeilknöpfe länger als die halbe Leiste (überlappen sich)? Einfärben (`ColorMode`) der Knopfbilder? `SkinThumb` im Ruhezustand nie? (e) `<SearchEdit>.Text`: nur die Klasse `SearchEdit`, oder auch andere Eingabefelder (z. B. `Edit`)? Gilt der leere Text auch für eine `SearchEdit` in einem anderen Formular (§7.9)? | (a) Ja: Eine Seite nach der ersten sichtbaren gilt sofort als unsichtbar. `State` und Verfügbarkeit nutzen die Sichtbarkeiten vom Ende des Durchlaufs. (b) Nein: Es wird nur noch einmal angeordnet, `AutoHide` bleibt beim Stand des letzten Durchlaufs. (c) Negative Werte verkleinern das Rechteck (wie angegeben übernommen). Weniger als vier Zahlen oder nicht lesbar: 0,0,0,0. (d) Die Knöpfe werden ohne Rücksicht auf Überlappung gezeichnet, „unten“ zuletzt. Einfärben wie beim Hintergrund. `SkinThumb` wird im Ruhebild nie gezeichnet. (e) Nur die Klasse `SearchEdit`; auch für Objekte anderer Formulare, sofern deren Klasse bekannt ist. |

## Rückfragen zu `skin-layout.md` v0.12 / `skin-image-formats.md` v1.5 (2026-12-13, Phase 5 Schritt 2j)

Die Regeln v0.9/v0.10 zur Wunschgröße des Dock-Bereichs sind durch v0.12 §7.12 ersetzt. Die gleichmäßige Restverteilung aus §2.2 (bis v0.11) ist durch die Verteilung nach Wunschgröße ersetzt.

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 59 | 2026-12-13 | `skin-layout.md` §2.2, §7.12, Testfälle 21 und 25; `skin-image-formats.md` §4.5 | (a) Testfall 21 erwartet noch 120 und 80 (gleiche Teilung). Nach §2.2 v0.12 ergeben 100 und 60 bei 40 freien Pixeln 125 und 75. Was gilt? (b) Die Beobachtung „579 und 128 bei 203 freien Pixeln ergeben 745 und 166“ summiert sich auf 911 statt 910. Mit Abschneiden ergibt sich 745 und 165. (c) Gewicht = Wunschgröße mit oder ohne Ränder? Bekommen Kinder mit `AllowResizeBy… = False` einen Anteil? (d) Gilt „`SizeMaximal` → mittig“ auch quer zu `LayoutDirection` und auch für `laTop`/`laBottom`/`laLeft`/`laRight`-Kinder? (e) Mindestgröße im angedockten Zustand: Wann wird sie berechnet, und wie wird §7.5 dafür „vollständig“ angewandt (in welcher Größe wird angeordnet)? Zählt eine `Texture` des Dock-Bereichs noch mit? (f) Einfarbig: auch vollständig transparente Einzelbilder, Bilder mit 9-Slice-Rändern oder Kachelbereichen, eingefärbte Bilder, Einzelbilder von Knöpfen? | (a) §2.2 v0.12 gilt; der Test erwartet 125/75 (und untereinander im `laLeft`-Container ebenso). (b) Abschneiden wie in §2.2 beschrieben: 745 und 165. (c) Gewicht ist die Wunschgröße ohne Ränder. Nur Kinder, die in `LayoutDirection` wachsen dürfen, bekommen einen Anteil; die anderen behalten ihre Wunschgröße. Der Rest nach dem Abschneiden geht an das letzte Kind mit Gewicht > 0. Bei lauter Gewichten 0 gleich verteilt, der Rest an das letzte Kind. (d) Für Client-Kinder in beiden Richtungen (quer gilt die volle Ausdehnung als zugeteilter Platz). Rand-Kinder unverändert: Sie werden wie bisher auf `SizeMaximal` begrenzt und beginnen am Rand. (e) Einmal beim Laden: Das eingebettete Formular wird mit `Docked` = 1 in seiner Mindestgröße angeordnet (§7.5 mit AutoHide), dann erneut in der neuen Mindestgröße, bis sie sich nicht mehr ändert (höchstens 4 Runden). Danach wird sie nicht neu berechnet. Weder `SizeMinimal` noch `Texture` des Docks zählen; ein negatives Ergebnis nach Abzug der `ContentExtends` wird 0. (f) Ja, für jedes Einzelbild, das gezeichnet wird: Geprüft werden die Pixel des Einzelbilds (nach dem Einfärben), auch bei Rändern, Kachelbereichen und Knöpfen. Ein vollständig transparentes Einzelbild zeichnet wie bisher nichts. |

## Rückfragen zu `skin-text.md` v0.1 (2026-12-13, Phase 5 Schritt 3)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 60 | 2026-12-13 | `skin-text.md` §1–§7 | (a) Installierte Schriften „über fontconfig“: Reicht das Durchsuchen der Schriftverzeichnisse? Zählt das Wine-Verzeichnis dazu? (b) Was gilt in einer `TextDisplay`-Vorlage als Makro? Ist `@Lng:N;` dort erlaubt? (c) Farbe, wenn die aufgelöste Schrift keine hat? (d) Fehlendes Zeichen: Vorschub oder nicht? (e) Vorschübe, Grundlinie, Unterschneidung, künstlich fett/kursiv? (f) Graustufen: Stufung, Wirkung von `Quality` (`fqClearType` …)? (g) Schatten: Wann gibt es einen (ohne `Shadow.Color`)? Wird er am Textrechteck oder am Elementrechteck abgeschnitten? Gehört er zum Hüllrechteck der Tinte in `--dump-rects`? (h) Content Offsets auch bei `TextDisplay` (Offener Punkt 5)? (i) `Font` als einfacher Wert (Katalog: „text 186“), z. B. `value="Font.Main"`? (j) Lage von Unter- und Durchstreichung? | (a) Ja: `/usr/share/fonts`, `/usr/local/share/fonts`, `~/.local/share/fonts`, `~/.fonts` rekursiv (ttf/otf/ttc/otc); keine fontconfig-Bibliothek. Das Wine-Verzeichnis wird nur über die Ersatztabelle benutzt. Rückfallschrift nach der Tabelle: Liberation Sans, dann DejaVu Sans, dann irgendeine. (b) Makro = `%` gefolgt von Buchstabe oder Ziffer (`skin-templates.md` §1). `@Lng:N;` wird auch in Vorlagen ersetzt und gilt nicht als Makro. (c) Schwarz, deckend. (d) Nichts zeichnen, kein Vorschub. (e) Vorschub je Zeichen auf ganze Pixel gerundet, keine Unterschneidung; Grundlinie = Oberkante der Zeilenbox + a, gerundet. Künstlich fett: Abdeckung um 1 Pixel nach rechts verbreitert, Vorschub +1 je Zeichen. Künstlich kursiv: Neigung 0,2. (f) 16 Stufen (Abdeckung auf k/16 gerundet). `Quality` wird nicht ausgewertet, nur `gasp` (ohne `gasp`: Graustufen). (g) Ein Schatten entsteht nur mit gesetzter `Shadow.Color`. Er wird am Elementrechteck abgeschnitten, der Text am Textrechteck. Das Hüllrechteck in `--dump-rects` umfasst Text und Schatten (wie die Tinte im Referenzbild). (h) Ja, bei allen Elementen mit Textur. (i) Wird wie bisher nach `skin-resources.md` §5 aufgelöst (nur Unterwert `ID` oder Attribut `link`); ein einfacher Wert ergibt die Vorgabeschrift (Tahoma −11). (j) Aus `post` (Unterstrich) bzw. `OS/2` (Durchstrich), mindestens 1 Pixel dick. |

### Antworten des Spec-Teams zu 58–60 (2026-12-13, nach dem Bildvergleich von Schritt 3)

| # | Antwort |
|---|---|
| 58 | Die Übergangslösungen (a) bis (e) gelten weiter. |
| 59 | (a): Testfall 21 ist an §2.2 v0.12 angepasst (125/75). (b): Die Messung „166“ hat ±1 Pixel Unsicherheit; Abschneiden ist richtig. (c) bis (f) gelten weiter. |
| 60 | (a) bis (j) gelten weiter. (g): Das Hüllrechteck mit Schatten bleibt so, denn der Vergleich erfasst im Referenzbild den Schatten ebenso. Neu ist §7 v0.3: `skin-render --no-text` liefert den Hintergrund für die Textprüfung. |

## Rückfragen zu `skin-text.md` v0.3 (2026-12-13, Phase 5 Schritt 3b)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 61 | 2026-12-13 | `skin-text.md` §7 v0.3 | (a) Soll `--dump-rects` zusammen mit `--no-text` die Zeilen `text „…“` weiter ausgeben? (b) Gehört das zweite Einzelbild einer `TextDisplay`-Textur („Glas“ über dem Text) zum Text? | (a) Ja: Die Rechteckliste ist mit und ohne `--no-text` gleich, so passen beide Läufe zusammen. (b) Nein: Es ist Teil der Textur und wird auch mit `--no-text` gezeichnet. Weggelassen werden nur Text und Textschatten. |

## Rückfragen zu `skin-text.md` v0.4 / BUG-004 (2026-12-13, Phase 5 Schritt 3c)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 62 | 2026-12-13 | `skin-text.md` §2.1, §4, §5 v0.4; BUG-004 | (a) Ist ein `Font`-Wert ohne Komma (60 (i), z. B. `value="Font.Main"`) eine Kurzform mit nur dem Namen oder weiterhin ein Wert ohne Wirkung? (b) BUG-004 lässt sich synthetisch nicht nachbauen: Eine leere Textur 0×0 mit n = 2 zeichnet nichts. Die Pixel bei x 117…119 liegen links von `TextDisplay27` (ab x 120), Texturen werden aber auf ihr eigenes Rechteck beschnitten. Bitte die `--dump-rects`-Zeilen von `MenuBtn`, `TextDisplay27` und ihren Eltern sowie ein Bild mit entferntem `Skin` an `TextDisplay27`. Füllt AIMP das Rechteck einer `TextDisplay` mit dem Hintergrund des Elternelements? (c) Der Versatz um 1 Pixel mit `ShadowColor` entsteht nur, wenn die Zeilenbox ganzzahlig ist: Tahoma −20 hat a + d = 24,14, mit Schatten 25,14 ergibt keinen anderen abgerundeten Versatz in 36 Pixeln. Gelten Auf- und Abstieg gerundet (wie ganzzahlige Zeichensatzmetriken)? (d) Vergrößert auch ein Schatten über `Shadow.Direction` (z. B. `mzBottom`, Size 3) den senkrecht zentrierten Block? (e) Gilt `ShadowColor` auch an einer Langform (mit Unterwerten) oder an `Fonts`-Zuständen? | (a) Nur ein Wert mit mindestens einem Komma ist eine Kurzform; ohne Komma bleibt 60 (i) (Vorgabeschrift). (b) BUG-004 bleibt offen; der Nachbau ist als Test `bug004_empty_two_frame_texture_draws_nothing` eingecheckt. Keine Änderung am Zeichnen. (c) Ja: Für die Lage der Zeilenbox werden a und d je auf ganze Pixel gerundet (Tahoma −20: 20 + 4 = 24). Die Grundlinie bleibt Oberkante + gerundetes a. Alle bisherigen Testfälle bleiben grün. (d) Nein: Nur der schräge Schatten der Kurzform (+1, +1) vergrößert den Block, um Size Pixel. (e) Nur an der Kurzform, also an jedem Element mit Kurzform-Wert, auch an `Fonts`-Zuständen. An der Langform wird es nicht ausgewertet. |

### Antworten des Spec-Teams zu 61–62 (2026-12-16)

| # | Antwort |
|---|---|
| 61 | (a) und (b) gelten weiter. |
| 62 | (a) Ja: Nur ein Wert mit Komma ist eine Kurzform. (b) Erledigt: Die Ursache liegt in der Hintergrundtextur, nicht in `TextDisplay27`; siehe BUG-004 und skin-image-formats.md v1.6 §4.2. (c) Ja: Aufstieg und Abstieg werden auf ganze Pixel gerundet. (d) und (e) gelten weiter. |

## Rückfragen zu `skin-image-formats.md` v1.6 (2026-12-16, Phase 5 Schritt 3d)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 63 | 2026-12-16 | `skin-image-formats.md` §4.2 v1.6, Testfall 11; `skin-layout.md` §4.2 | (a) Testfall 11 erwartet die letzten 25 Spalten 1:1 (Bildspalten 15…39). Bildspalten 15…19 sind aber Bereich 2 von D. Mit der bisherigen Aufteilung (Zuwachs hälftig auf beide Bereiche, im Streckmodus 0 gestreckt) wird Bereich 2 auf 15 Pixel gestreckt; 1:1 sind dann nur die letzten 20 Spalten (Bildspalten 20…39). Die 25 Spalten ergäben sich, wenn nur Bereich 1 wächst oder wenn die Bereiche immer gekachelt werden. Wie wird der Zuwachs verteilt, und gilt der Streckmodus für die Bereiche? (b) Gilt die Ausnahme auch, wenn die Ausgabe kleiner als das Bild ist? | (a) Aufteilung unverändert: hälftig, Bereiche nach dem Streckmodus. Der Test prüft die letzten 20 Spalten 1:1 und dazwischen nur Bildspalten 10…19 (Bereich 1 → 10…14, Bereich 2 → 15…19). (b) Ja, wie bei Bit 2: Die Bereiche schrumpfen hälftig, höchstens auf 0. |

### Antworten des Spec-Teams zu 63 (2026-12-16)

| # | Antwort |
|---|---|
| 63 | (a) Deine Umsetzung ist richtig. Testfall 11 war falsch und ist korrigiert: Es gelten die letzten 20 Spalten, und Verteilung und Streckmodus sind wie bei gesetztem Bit 2. Für WMP8 lässt sich die Verteilung nicht unterscheiden, weil die Bereiche einfarbig sind. (b) Die Übergangslösung gilt. |

## Rückfragen zu `skin-text.md` v0.5 (2026-12-16, Phase 5 Schritt 3d)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 64 | 2026-12-16 | `skin-text.md` §6 v0.5 | (a) Zeichen ohne Kontur (Leerzeichen) stehen in Strikes oft nicht oder ohne Bilddaten. Führt das dazu, dass der ganze Text als Kontur gezeichnet wird? (b) Gilt der Strike auch bei künstlich fett oder kursiv (keine passende Schriftdatei)? (c) Unter- und Durchstreichung bei Bitmap-Texten: Lage und Dicke wie bei Konturen? Bleibt die Zeile dann ` bitmap`? (d) Zusammengesetzte Bitmaps (EBDT-Formate 8, 9) und Strikes mit Bittiefe > 1? | (a) Nein: Ein Zeichen ohne Kontur, das im Strike fehlt, rückt um seinen gerundeten `hmtx`-Vorschub vor, und der Text bleibt aus Bitmaps. Nur ein fehlendes Zeichen mit Kontur führt zur Kontur für den ganzen Text. Zeichen, die die Schrift gar nicht hat, zeichnen wie bisher nichts und rücken nicht vor. (b) Nein: Künstlich fett oder kursiv wird ohne Bitmaps gezeichnet. (c) Ja, wie bei Konturen aus `post`/`OS/2`; die Zeile bleibt ` bitmap`. (d) Gelten als fehlende Zeichen, also Kontur; nur Bittiefe 1 wird benutzt. |

### Antworten des Spec-Teams zu 64 (2026-12-16)

| # | Antwort |
|---|---|
| 64 | Die Übergangslösungen (a) bis (d) gelten. Ergänzend gilt die Bestätigung aus dem Bildvergleich: Die Bitmap-Texte in WMP11, WMP12BetaX und Gilly sind ungemaskt pixelgleich mit AIMP, ebenso in JAMTEST-Text1 und -Text2. Neu ist skin-text.md v0.6 §6: Ausgerichtet wird der Block aus Text und Schatten, auch bei `Shadow.Direction`. Damit ist die Übergangslösung 62 (d) überholt. |

## Rückfragen zu `skin-text.md` v0.6 (2026-12-16, Phase 5 Schritt 3e)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 65 | 2026-12-16 | `skin-text.md` §6 v0.6, Testfall 15 | (a) Vergrößert `Blur` den Block ebenfalls (die Tinte des Schattens wird um Blur breiter)? (b) „Waagerecht sinngemäß, bei linksbündigem Text ohne Wirkung“: Heißt das, dass linksbündiger Text auch mit `mzLeft`/`mzClient` an der linken Kante bleibt, mittiger und rechtsbündiger aber mit dem Block ausgerichtet wird? (c) Gilt die Blockausrichtung auch für `AlignmentVertical` oben und unten (Text um die obere Erweiterung tiefer bzw. um die untere höher)? | (a) Nein, nur `Size` in Richtung des Versatzes (`mzClient`: ringsum). (b) Ja: Linksbündig bleibt der Stift an der linken Kante. Mittig: Blockkante links = abgerundet((Breite − Blockbreite) / 2), Text um die linke Erweiterung rechts davon. Rechtsbündig: Text endet um die rechte Erweiterung vor der rechten Kante. (c) Ja: oben liegt die Blockoberkante an der Kante, unten die Blockunterkante (abgerundet wie bisher). |

### Antworten des Spec-Teams zu 65 (2026-12-16)

| # | Antwort |
|---|---|
| 65 | Die Übergangslösungen (a) bis (c) gelten. Zu (a): Blur ist noch nicht beobachtet; bleibt [UNBESTÄTIGT]. Bildvergleich nach 3e: JAMTEST-Text1 hat alle Zeilen in Ordnung, JAMTEST-Text2 alle bis auf Zeile 9 (fett ohne Schriftnamen, offener Punkt aus §6). |

## Rückfragen zu `skin-layout.md` v0.13 / `skin-image-formats.md` v1.7 (2026-12-16, Phase 5 Schritt 3f)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 66 | 2026-12-16 | `skin-layout.md` §7.12 v0.13, Testfall 27; `skin-image-formats.md` §3 v1.7/v1.8, Testfälle 12–13 | (a) Gilt „keine Untergrenze“ für beide Richtungen (Breite und Höhe) und bleibt `SizeMaximal` des Dock-Bereichs eine Obergrenze? (b) Was gilt, wenn das eingebettete Formular nicht geladen werden kann (z. B. Zyklus)? (c) Streckmodus 2 mit Kachelbereichen (Bit 2 oder D nach v1.6): mittig in den Bereichen oder ebenfalls wie Streckmodus 0? (d) v1.8 kürzt die Ränder im Bild. Was gilt, wenn das Zielrechteck schmaler ist als die gekürzten Ränder? | (a) Beide Richtungen; `SizeMaximal` gilt weiter. (b) Dann ist kein Formular eingebettet, und `SizeMinimal` gilt wie bei jedem Hintergrundobjekt. (c) Unverändert: Die Bereiche werden mit Streckmodus 2 behandelt wie bisher (mittig); nur 9-Slice mit Rändern A wird gestreckt. (d) v1.8: Bei einem Ziel, das kleiner als die (gekürzten) Ränder ist, werden die Ränder im Ziel wie bisher anteilig gekürzt (ohne Mittelspalte). |

### Antworten des Spec-Teams zu 66 (2026-12-16)

| # | Antwort |
|---|---|
| 66 | (a), (b) und (d): Die Übergangslösungen gelten. (c) ist durch skin-image-formats.md v1.9 überholt: v1.7 war falsch und ist ersetzt; Streckmodus 2 bleibt auch mit Rändern A mittig. Neu: Einzelbilder mit lauter gleichen Zeilen bzw. Spalten füllen die ganze Höhe bzw. Breite. |

## Rückfragen zu `skin-image-formats.md` v1.9 (2026-12-16, Phase 5 Schritt 3g)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 67 | 2026-12-16 | `skin-image-formats.md` §3 v1.9, Testfall 12 | (a) Gilt ein Einzelbild mit nur einer Zeile (Spalte) als „lauter gleiche Zeilen (Spalten)“? Mit Streckmodus 2 füllte es dann die ganze Höhe (Breite) statt mittig zu stehen. (b) Gilt die Regel auch bei Tile Areas (Bit 2 oder D nach v1.6)? (c) Sind Zeilen und Spalten zugleich gleich, gilt §4.5 (Farbfläche). Ist es richtig, dass bei Zeilen- und Spaltengleichheit in nur einer Richtung zuerst die Zeilen geprüft werden? (d) Streckmodus 2 mit Rändern A: Wird das ganze Einzelbild mittig gezeichnet (Ränder ohne Wirkung) oder 9-Slice mit mittiger Mitte? | (a) Ja: Ein Einzelbild mit einer Zeile (Spalte) füllt die ganze Höhe (Breite). (b) Ja, die Bereiche wirken dann nur in der anderen Richtung. (c) Ja; der andere Fall ist dann die Farbfläche nach §4.5. (d) Das ganze Einzelbild mittig wie ohne Ränder (Testfall 12); die Ränder wirken mit Streckmodus 2 nicht. |

### Antworten des Spec-Teams zu 67 (2026-12-16)

| # | Antwort |
|---|---|
| 67 | Die Übergangslösungen (a) bis (d) gelten. Zu (a): Ein Bild mit nur einer Zeile ist im Katalog häufig (z. B. 10×1 als Leistenhintergrund); dass es füllt, passt zu den Beobachtungen [UNBESTÄTIGT bei Streckmodus 2]. Bildvergleich nach 3g: Bliss 4K wieder 0,522 %; 12 von 15 Katalog-Skins unter 0,5 %. |

## Rückfragen zu `skin-data-providers.md` v0.9/v0.10 (2026-12-16, Phase 5 Schritt 3h)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 68 | 2026-12-16 | `skin-data-providers.md` §10 v0.9/v0.10, Testfälle 6 und 7 | (a) Vorrang von `DisplayValue` vor `Caption`: Was gilt, wenn der gebundene Wert leer ist? (b) Zeigen auch andere Klassen (`TextDisplay`, `Label` …) einen gebundenen `DisplayValue`? (c) Welchen Zahlenwert hat `GroupingPresets`, wenn es an `Visibility` oder `State` gebunden ist? (d) Für welche Klassen gilt `Viewport` = 0 (nur `TabControl` oder auch `PlaylistTabs`, wie bei Rückfrage 54)? (e) Hängt der Text `No grouping` von der Sprache des Skins ab (`@Lng`, Sprachdateien)? | (a) Ein gebundener, angebotener `DisplayValue` hat immer Vorrang; ist er leer, zeigt der Knopf keinen Text. Ohne angebotene Quelle gilt `Caption`. (b) Nein, vorerst nur `Button`. (c) Als Text `No grouping`: wahr (nicht leer), als Zahl 0. (d) `TabControl` und `PlaylistTabs`. (e) Nein, immer `No grouping`. |

### Antworten des Spec-Teams zu 68 (2026-12-16)

| # | Antwort |
|---|---|
| 68 | Die Übergangslösungen (a) bis (d) gelten. (e) gilt mit dem Zusatz: In AIMP ist der Text vermutlich übersetzt; beobachtet ist nur `english` [UNBESTÄTIGT]. Bildvergleich nach 3h: Bliss 4K 0,175 %, WMP11Beta 0,271 %, JAMTEST-Actions 0,000 %. Damit liegen 14 von 15 Katalog-Skins unter 0,5 %, alle außer M5 (Skript-VM). |

## Rückfragen zu `skin-text.md` v0.7 §1.2 (2026-12-16, Phase 5 Schritt 3i)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 69 | 2026-12-16 | `skin-text.md` §1.2 v0.7, Testfall 16; `skin-templates.md` §4 | (a) Was ist die Quelle `Playlist` in `Playlist.Count`/`Duration`/`Size`: ein Objektname, eine Klasse oder ein Provider? (b) `%time` mit Schalter `Z`: Welche Teile bleiben mindestens stehen, wenn nicht `HMS` angefordert ist (z. B. `DHMS`, `HM`)? (c) Was ergeben andere Makros (Titelmakros wie `%T`, Funktionsmakros wie `%IF`) in einer gebundenen Vorlage, deren Quelle einen Wert liefert? (d) Wirkt ein `Expression` am Binding auf `DisplayValue`? (e) `DisplayValue` an einen Provider des Skins (z. B. `LogicalOperatorCounter`): Welcher Text? | (a) Quellenname `Playlist` oder ein Objekt der Klasse `Playlist`. (b) Führende Teile mit 0 entfallen, mindestens die letzten zwei angeforderten Teile ohne Millisekunden bleiben; der erste hat keine führende Null. (c) Leer (nur `%v` und `%time` werden eingesetzt; der wörtliche Text bleibt). Ein Makro ohne schließende Klammer bleibt wörtlich. (d) Nein, vorerst nicht ausgewertet. (e) Keiner: Die Anzeige bleibt leer (nur die Ruhewerte aus §1.2 sind angeboten). `@Lng:N;` in der Vorlage wird vor dem Einsetzen ersetzt. |

### Antworten des Spec-Teams zu 69 (2026-12-17)

| # | Antwort |
|---|---|
| 69 | (a) Ja: `Playlist` ist das Playlist-Element des Formulars (über `control link="Playlist"` bzw. Klasse `Playlist`). (b) bis (e): Die Übergangslösungen gelten; (c) wird mit den Titelmakros für die Wiedergabe später festgelegt, im Ruhezustand liefert die Dateiinfo ohnehin keinen Wert. |

## Rückfragen zu `skin-text.md` v0.8 und `skin-data-providers.md` v0.11 (2026-12-17, Phase 5 Schritt 3j)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 70 | 2026-12-17 | `skin-text.md` §5.1 v0.8, Testfall 17 | (a) Welche ganzzahlige ppem gilt für Textmaß/Hinting bei positiver `Height`? §6 rundet die Geviertgröße für die Strike-Wahl ab (Höhe 12 → em 9,94 → 9), §5.1 nennt für Höhe 12 „ppem 10“. Mit unserem Interpreter (`skrifa`, FreeType-v40-artig) ergibt „00:00:00“ fett bei ppem 9 gehintet 6·6 + 2·3 = 42 (wie in §5.1), bei ppem 10 aber 6·6 + 2·4 = 44 (M 47). (b) Was gilt, wenn eine Schrift sich nicht hinten lässt (kein `glyf`, Fehler im Programm) oder eine Glyphe keine Outline hat? (c) Wirkt der Beschnitt auf [Stift, Stift + M) auch auf den Schatten, Unter- und Durchstreichung und synthetisch fette Zeichen? (d) Button `MENU` (Testfall 3): Mit Ausrichtung nach M liegt die Tintenmitte 2 links von 51,5 – bleibt Testfall 3 mit ±1, oder gilt dort ±2? | (a) ppem = abgerundete Geviertgröße, wie bei der Strike-Wahl (§6); damit stimmen die Werte aus §5.1 und Testfall 17 (M = 45). (b) Dann gilt je Glyphe der gerundete lineare Vorschub aus `hmtx`; k wie sonst. (c) Ja für Zeichen, Linien und fette Verbreiterung; der Schatten entsteht aus der beschnittenen Abdeckung und wird danach nur aufs Textrechteck beschnitten. (d) Testfall 3 im Test auf „Stift nach M“ umgestellt, Tintenmitte ±2,5. |
| 71 | 2026-12-17 | `skin-data-providers.md` §10 v0.11, Testfall 8; `skin-text.md` §6 (Textur mit 2 Einzelbildern); `skin-layout.md` Testfall 15 | (a) Prüffall WMP11 `TextDisplay101`: Die Verfügbarkeit war bei uns schon vorher „verfügbar“ (`X.ActivePage` ist keine Aktion). Weiß kam von der Regel in `skin-text.md` §6 „Bild 2 ist eine Abdeckung über dem Text (Glas)“: Wir zeichneten Bild 1 (weiß) über das Element. Gilt die Glas-Regel überhaupt (laut Hilfe, unbeobachtet) oder nie? (b) `skin-layout.md` Testfall 15 bindet `X.ScrollDown` → `Action` (SourcePin ≠ `Action`) und erwartet „nicht verfügbar“. Das widerspricht §10 v0.11 wörtlich. Ist gemeint: Pins, die selbst Aktionen eines Skin-Objekts sind (`ScrollUp`/`ScrollDown`), zählen weiter, Wert-Pins (`ActivePage`, `acPlayerRepeat.State` …) nicht? | (a) Die Abdeckung mit Bild 2 entfällt; eine TextDisplay mit 2 Einzelbildern zeichnet nur Bild 1 (Index 0) als Hintergrund. (b) Ja: Ein Binding auf `Action` macht nur unverfügbar, wenn `SourcePin` = `Action` ist oder die Quelle ein Skin-Objekt ist, dessen Klasse den Pin als nicht verfügbare Aktion führt; Wert-Pins eingebauter Quellen lassen das Element verfügbar. |

### Antworten des Spec-Teams zu 70 und 71 (2026-12-17)

| # | Antwort |
|---|---|
| 70 | (a) Für das **Textmaß** gilt ppem = em auf ganze Pixel **gerundet** (Höhe 12 → em 9,94 → ppem 10); die Wahl des Bitmap-Strikes nach §6 bleibt davon unberührt. Beleg: „HHxgp\|AW“ fett Höhe 12 misst 60 = 57 + 3 (ppem 10); bei ppem 9 wären es 51 + 3 = 54. Referenzwerte (FreeType 2.12, `FT_LOAD_NO_BITMAP`, Tahoma Bold) je Glyphe, ganze Pixel: ppem 9: `0`=6 `:`=3 `H`=7 `x`=5 `g`=5 `p`=6 `\|`=6 `A`=6 `W`=9; ppem 10: `0`=6 `:`=3 `H`=8 `x`=6 `g`=6 `p`=6 `\|`=6 `A`=7 `W`=10. Je Glyphe auf ganze Pixel runden, dann summieren. Liefert das Hinting abweichende Werte (z. B. 44 statt 42 für „00:00:00“ bei ppem 10), ist die Hinting-Einstellung anzupassen, bis diese Werte stimmen. (b), (c): Übergangslösungen gelten. (d) Nein, Testfall 3 gilt mit der neuen Regel; ±2,5 ist in Ordnung, der Bildvergleich entscheidet. |
| 71 | (a) Übergangslösung gilt: nur Einzelbild 0, kein Glas-Overlay im Ruhezustand (beobachtet WMP11 `TextDisplay101`). (b) Übergangslösung gilt. |

## Rückfragen zum Nachtrag 3j (Textmaß, Antwort 70) (2026-12-17)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 72 | 2026-12-17 | `skin-text.md` §5.1 v0.8, Antwort 70; Testfall 3 | (a) Die Referenzwerte aus Antwort 70 trifft nur die Engine-Wahl von FreeType mit Standard-Ladeflags: Tahoma aus `fonts-wine` hat keine Glyph-Instruktionen (kein `fpgm`/`prep`, maxSizeOfInstructions 0), FreeType nimmt dann den **Autohinter** (Ziel normal). Der reine TrueType-Interpreter liefert nur den gerundeten linearen Vorschub (`:` ppem 10 → 4, `g` ppem 9 → 6). Ist „Standard-Interpreter“ in §5.1 so gemeint (FreeType-Standardpfad inkl. Autohinter-Rückfall)? (b) Mit gerundeter ppem und Autohinter misst `MENU` (Tahoma −11, ppem 11) M = 30 + 3 = 33; die Tintenmitte liegt in Testfall 3 bei 48,5, also 3 links von 51,5 (nicht ±2,5). Passt das zum Bildvergleich? | (a) Ja: `skrifa` mit `Engine::AutoFallback`, Ziel „glatt, normal“; alle Referenzwerte aus Antwort 70 (ppem 9 und 10) und §5.1 (Tahoma ppem 12 „i“ 3, „W“ 11) stimmen. (b) Testfall 3 prüft den Stift nach M (35) und die Tintenmitte mit ±3. |

### Antworten des Spec-Teams zu 72 (2026-12-17)

| # | Antwort |
|---|---|
| 72 | (a) Ja, gemeint ist der Standardweg von FreeType einschließlich des Wechsels zum automatischen Hinter bei Schriften ohne Hinting-Programme; deine Wahl `AutoFallback` mit Ziel Normal gilt. (b) Ja, ±3 ist in Ordnung. |

## Rückfragen zu `skin-text.md` v0.9 (2026-12-17, Phase 5 Schritt 3k)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 73 | 2026-12-17 | `skin-text.md` §4/§5.1/§6 v0.9; `skin-text.md` §1.2 v0.8 mit `skin-migration.md` §4.6 (BUG-005) | (a) Gilt die ppem-Regel aus §4 auch für die Wahl der Glättung nach `gasp` (bisher em gerundet)? Für Tahoma Height 9…24 ergeben beide dieselbe Größe, für andere Schriften nicht unbedingt. (b) Schatten mit `mzClient` (ringsum) oder Size > 1: Ist die Blockbreite M + Erweiterung links + Erweiterung rechts (wie bei der Ausrichtung nach v0.6) und wird auch links beschnitten? (c) Ein umgewandelter ACS3-Skin, als ACS5-Datei gespeichert und neu geladen, trägt nur noch `CompatibilityMode` 2, nicht das Ursprungsformat. Soll `CompatibilityMode` 2 (oder 1) in einem ACS5-Skin ebenfalls als „ACS3“ für `prvSleepTime.Time` gelten? (d) Nach der Umwandlung heißt die Quelle `prvScheduler.Time`. Zeigt ein **nativer** ACS5-Skin mit `prvScheduler.Time` → `DisplayValue` ebenfalls leer (wie `prvSleepTime.Time`)? | (a) Nein, `gasp` bleibt bei gerundetem em. (b) Ja: Block [Stift − links, Stift + M + rechts), Text und Schatten werden darauf beschnitten. (c) Nein: nur das beim Laden bekannte Ursprungsformat (`Skin::source_format`) bzw. das Containerformat zählt. (d) Ja, leer; `00:00:00` nur bei ACS3-Ursprung (für beide Quellnamen). |

### Antworten des Spec-Teams zu 73 (2026-12-17)

| # | Antwort |
|---|---|
| 73 | (a) Übergangslösung gilt. (b) Ja. (c) Entfällt mit (d). (d) **Nein:** `prvScheduler.Time` zeigt auch in nativem ACS5 `00:00:00` (`JAMTEST-TS`, Zeile 6). Die Formatabhängigkeit entfällt (skin-text v0.10 §1.2): `prvScheduler.Time` → `00:00:00` immer, `prvSleepTime.Time` → leer. `source_format` darf bleiben, wird dafür aber nicht mehr gebraucht. |

## Rückfragen zu `skin-data-providers.md` v0.12 §9.1 und `skin-script-runtime.md` v0.2 §2.1 (2026-12-17, Phase 5 Schritt 3m)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 74 | 2026-12-17 | `skin-data-providers.md` §9.1 v0.12, Testfall 9; `skin-script-runtime.md` §2.1 v0.2 | (a) `ScriptableOperatorCounter` mit Binding auf `Position`: Wird der Quellwert modulo `Module` genommen (wie `PositionDefault`) oder unverändert durchgereicht? (b) Ein Eingang ist gebunden, die Quelle wird aber nicht angeboten (oder liegt in einem Zyklus): gilt er als 0 bzw. leer, oder liefert der Operator keinen Wert? (c) `%TextValueN` an einer Textquelle (z. B. `prvEqualizer.Preset`, `Playlist.Count`): Liefert der Eingang den Ruhetext aus `skin-text.md` §1.2? Und zeigt eine TextDisplay mit `DisplayValue` an `<Concatenator>.Result` dessen Text? (d) Formularskript: gilt nur die Skriptressource mit dem Namen des Formulars (ohne Endung), und auch für andere Formulare als `AIMPMainForm`? (e) Commutator ohne oder mit fehlerhafter `Expression`: Ergebnis 0 oder `Value1`? (f) Pins anderer Namen an Operatoren (z. B. `<Commutator>.Value1` als Quelle, `<Timer>.Result`): angeboten? | (a) Modulo `Module` (wie §9). (b) Kein Wert: der Operator gilt als „nicht angeboten“, das gebundene Objekt bleibt nach §7.2 sichtbar; ein unbelegter Eingang ist 0 bzw. leerer Text. (c) Ja, Ruhetexte gehen als Text in die Eingänge; eine gebundene Textanzeige zeigt den Ausgang des Providers (Zahl dezimal). (d) Skriptressource mit dem Namen des geladenen Formulars, für jedes Formular; gemeldet, nicht ausgeführt. (e) 0 mit Warnung beim Laden. (f) Nein, nur `Position`, `Result`, `Data`. |

### Antworten des Spec-Teams zu 74 (2026-12-17)

| # | Antwort |
|---|---|
| 74 | (a)–(f): Die Übergangslösungen gelten. Zu (d): beobachtet ist nur das Hauptformular; für andere Formulare gilt die Übergangslösung. M5 geprüft: von 17,9 % auf 2,275 %; übrig sind nur Quellen von Element-Pins, die noch fehlen (`SearchEdit.Cancel`/`.Focused`, `MLTable.GroupMode`, `<Container>.Visibility` in Formularen `ml`/`playlistframe`, `acPlayerRadioCapture.State`). |

## Rückfragen zu `skin-script.md` und `skin-script-runtime.md` v0.3 (2026-12-17, Phase 5 Schritt 3n)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 75 | 2026-12-17 | `skin-script.md` §2 (Anweisungen) | Knotennamen und Aufbau für nicht beobachtete Anweisungen: `while`, `repeat … until`, `for … downto`, `case … else`, `try … except`? | Angenommen: `whilestmt` (expr, Anweisung); `repeatstmt` (Anweisungen…, expr als letztes Kind); `forstmt` mit Attribut `text="downto"`; `casestmt` mit `elsestmt` als letztem Kind (wie bei `ifstmt`). `try … except` wird nicht gelesen (Fehler „unbekannter Knotentyp“). Alles [UNBESTÄTIGT] markiert; der eigene Test-Schreiber erzeugt diese Formen. |
| 76 | 2026-12-17 | `skin-script-runtime.md` §4.4 (`Format`, Array-Literale) | Wie steht ein Array-Literal `[a, b]` im Syntaxbaum (Knotenname, z. B. `set` im Ausdruck)? | Nicht unterstützt, solange der Knoten unbekannt ist. `Format` nimmt die Argumente nach der Formatzeile einzeln (`Format('%d-%s', 5, 'a')`) oder ein Feld-Wert; ein Skript mit Array-Literal bricht beim Lesen mit Fehler ab. |
| 77 | 2026-12-17 | `skin-script-runtime.md` §3.1 (`Get`/`Set`) | (a) `Set('Width'/'Height')` an einem Hintergrundobjekt (`item`): feste Größe, Mindestgröße oder nur Textur-/Vorgabegröße? (b) `Get('Width')`: berechnete Größe oder Eigenschaftswert? (c) `Set('Position')` an einem Zähler mit Binding auf `Position`: wird der Wert überschrieben, bis sich die Quelle ändert? (d) `Get`/`Set` von `PositionDefault` nach dem Laden. | (a) Steuerelement: Größe im `PlaceInfo`; Hintergrundobjekt: `SizeMinimal` und `SizeMaximal` der Achse auf den Wert (feste Größe). (b) Berechnetes Rechteck des letzten Layouts. (c) Die Position wird gespeichert, der Ausgang folgt aber weiter der Quelle (Binding hat Vorrang). (d) `Set('PositionDefault')` setzt die Position wie `Set('Position')`; `Get('PositionDefault')` liefert `nil`. |
| 78 | 2026-12-17 | `skin-script-runtime.md` §4.1 (`FindObject`) | Welche Namen findet `FindObject` außer Elementen und Providern: Formulare, eingebaute Quellen (`prv…`), Aktionen (`ac…`)? Vorrang bei gleichem Namen? Was bewirkt `Execute` an einer Aktion im Ruhezustand? | Reihenfolge: Provider des Skins, Elemente des Formulars, Formulare, dann Namen mit Präfix `ac`/`prv` als Aktion bzw. Quelle (`Get` liefert deren Pin-Wert); sonst `nil`. `Execute` an Aktionen wird protokolliert, ohne Wirkung. |
| 79 | 2026-12-17 | `skin-script-runtime.md` §1, §4.4, §4.6 | (a) Variant-Semantik bei gemischten Operanden: `'3' + 4` = 7 oder `'34'`? `nil + 'x'`? (b) `DateToStr`/`TimeToStr`/`StrToDate` „nach Systemformat“: welches Format gilt für JamPlayer? (c) Wertebereich von Alpha bei `HSLToColorA`/`ColorToHSLA` (0…255 oder 0.0…1.0)? (d) Zeitzone von `Now`/`Date`/`Time`. | (a) Text, der eine Zahl ist, rechnet numerisch (`'3' + 4` = 7), sonst Verkettung; `nil` gilt als 0 bzw. leerer Text. Vergleiche: Zahl mit Zahl-Text numerisch, sonst Text. (b) ISO: `yyyy-mm-dd`, `hh:nn:ss`; `StrToDate` liest zusätzlich `dd.mm.yyyy`. (c) 0…255 als Ganzzahl. (d) UTC (Systemzeit ohne Zeitzone), Lokalzeit folgt mit der Laufzeitumgebung. |
| 80 | 2026-12-17 | `skin-script-runtime.md` §2.1, §5 | (a) Eine Endlosschleife im Skript: Abbruch nach wie vielen Schritten, mit Meldung? (b) Wiederholt sich nach einem Skript, das Bindings ändert, die Zähler-Auswertung (neue Positionswechsel in derselben Runde)? (c) Wird ein Laufzeitfehler im Formularskript beim nächsten Laden erneut gemeldet? | (a) 1 000 000 Schritte (Anweisungen, Schleifendurchläufe, Aufrufe) bzw. Aufruftiefe 200, dann Laufzeitfehler mit Warnung. (b) Ja, höchstens 8 Runden je Layout; danach Layout neu. (c) Ja, jede Meldung einmal je geladenem Formular (Warnung und Skriptprotokoll). |

### Antworten des Spec-Teams zu 75–80 (2026-12-17)

| # | Antwort |
|---|---|
| 75 | Übergangslösung gilt [UNBESTÄTIGT]. Die Knotennamen werden später mit Skripten bestimmt, die mit dem Skin Editor übersetzt und als Daten gelesen werden. |
| 76 | Übergangslösung gilt, bis der Knoten beobachtet ist (wie 75). |
| 77 | Übergangslösungen gelten. |
| 78 | **Ergänzung:** Bei gleichem Namen liefert `FindObject` das Element vor dem Provider; dasselbe gilt für Binding-Quellen (runtime v0.4 §2.1, beobachtet). Sonst gilt die Übergangslösung. |
| 79 | Übergangslösungen gelten; `'3' + 4` = 7 entspricht der Variant-Konvention. Datumsformat ISO bleibt [UNBESTÄTIGT]. |
| 80 | Übergangslösungen gelten. |

## Rückfragen zu `skin-script-runtime.md` v0.4 (2026-12-17, Phase 5 Schritt 3o)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 81 | 2026-12-17 | `skin-script-runtime.md` §2, §2.1; `skin-object-model.md` §7 (Ereignisse) | (a) Wie heißen die Eigenschaften für Maus-Ereignisse (`OnMouseDown`/`OnMouseUp`?), und welche Ereignisse gibt es je Elementklasse? (b) Nennt `OnClick` eine Skriptressource, einen `ScriptableEventHandler` oder beides? (c) Was sind `Sender`, `Arguments` und `Self` bei `OnClick` (Arguments `nil`?)? (d) Name der mittleren Maustaste (`mbMiddle`?). | (a) `On<Ereignis>`: `OnClick`, `OnMouseDown`, `OnMouseUp`; jede Klasse. (b) Zuerst Skriptressource dieses Namens, sonst `ScriptableEventHandler`; sonst Fehler. (c) `Sender` = `Self` = Element, `Arguments` bei `OnClick` `nil`, bei Mausereignissen `X`, `Y`, `Button`. (d) `mbMiddle`. API: `Form::fire_event`, `click`, `mouse_down`, `mouse_up`. |
| 82 | 2026-12-17 | `skin-script-runtime.md` §3.1, §3.2 | (a) `Get('Bindings')` an Providern: liefert es die Eingänge (`Value1`, `Position` …)? (b) Gilt eine geänderte Verknüpfung (`LinkAdd`, `Set('Source')`) sofort oder erst nach `EndUpdate`? (c) Bleibt ein `TASEBindingLink` nach `Set('TargetPin', …)` gültig? | (a) Nicht unterstützt (Laufzeitfehler); nur Elemente. (b) Sofort, innerhalb von `BeginUpdate`/`EndUpdate` erst am Ende. (c) Der Verweis gilt über den Eingangsnamen; nach Umbenennen findet er die Verknüpfung nicht mehr (Laufzeitfehler „gelöscht“). |
| 83 | 2026-12-17 | `skin-script-runtime.md` (Formulare), `skin-layout.md` §7.12 | (a) Was bewirkt `Undock`/`Dock` genau: eigenes Fenster, in welchen Dock-Bereich (bei mehreren), mit Argumenten? (b) `Undock` am eingebetteten Formular selbst (z. B. aus dessen Formularskript)? (c) `<Formular>.Visible` eines abgedockten Formulars. (d) `Set('Docked', …)` gleichbedeutend mit `Dock`/`Undock`? | (a) `Undock` löst das Formular aus seinem Dock-Bereich (Bereich leer, Wunschgröße wieder `SizeMinimal`, `Docked` = 0); `Dock` bettet ein vorher abgedocktes Formular in seinen früheren Bereich ein; Argumente werden ignoriert; ein eigenes Fenster öffnet die Engine nicht (Sache der Anwendung, `Form::undocked_form_names`). (b) Nur das Formular, das den Dock-Bereich enthält, kann ab- und andocken; sonst protokolliert ohne Wirkung. (c) Wert aus dem Ruhezustand (Tabelle). (d) Ja. |
| 84 | 2026-12-17 | `skin-script-runtime.md` §4.1, offene Punkte Nr. 5 | (a) Welcher Skinname bestimmt die Datei (Name im Info-Block, Dateiname)? (b) Schlüssel mit oder ohne Beachtung der Groß-/Kleinschreibung? (c) Schreibzeitpunkt (jedes `ConfigSet` oder beim Beenden)? | (a) Name aus dem Info-Block; ohne Namen nur im Speicher (Anwendung kann mit `Form::set_config_path` setzen). Ungültige Zeichen → `_`. (b) Mit Beachtung. (c) Bei jedem `ConfigSet`. Format: `[Config]`, `Schlüssel=Typ:Wert` (b/i/f/s), `\xHH` für `\`, `=`, `[` und Steuerzeichen. |
| 85 | 2026-12-17 | `skin-script-runtime.md` §3.1 (`BeginUpdate`/`EndUpdate`) | (a) Wirkt `BeginUpdate` nur auf das Objekt oder auf alle Änderungen? (b) Was geschieht ohne passendes `EndUpdate` am Ende des Skripts? | (a) Auf alle Änderungen des Skriptaufrufs (eine Zählung je Aufruf, verschachtelbar). (b) Neuberechnung am Ende des Aufrufs. Ohne `BeginUpdate` wird nach jedem `Set` neu berechnet (Bindings, Layout des Formulars), damit `Get` den neuen Stand liefert. |
| 86 | 2026-12-17 | `skin-layout.md` §7.10, `skin-script-runtime.md` §2 | Klick auf ein Element mit `OnClick` und `Action`-Binding: laufen beide, in welcher Reihenfolge? Wird eine nicht verfügbare Aktion ausgeführt? | Erst `OnClick`, dann die Aktion; nicht verfügbare Aktionen (`available` = false) werden nicht ausgeführt. Aktionen gehen an `ActionHandler` (Form::set_action_handler) und ins Skriptprotokoll. |
| 87 | 2026-12-17 | `skin-script-runtime.md` v0.4 §2.1 (Namensauflösung) | Verdeckt auch ein gleichnamiges Element eines **anderen** Formulars (§7.9) oder ein Formularname einen Provider? Gilt der Vorrang auch für Provider-Eingänge, die auf einen gleichnamigen Provider zeigen? | Nur Elemente des eigenen Formulars verdecken Provider, auch bei Provider-Eingängen. Formularnamen und Elemente anderer Formulare kommen nach den Providern. |

### Antworten des Spec-Teams zu 81–87 (2026-12-17)

| # | Antwort |
|---|---|
| 81–87 | Die Übergangslösungen gelten [UNBESTÄTIGT]. Ereignisse nach Benutzereingaben werden beobachtet, sobald die Bedienung (Phase 6) ansteht; bis dahin bleibt dein Stand. Zu 87: nur Elemente des eigenen Formulars, wie umgesetzt. |

## Rückfragen zu `skin-list-controls.md` v0.1 und `skin-text.md` v0.11 (2026-12-17, Phase 5 Schritt 3p)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 88 | 2026-12-17 | `skin-list-controls.md` §1.4; Katalog `TabControl` | `FillTheWidth` steht nicht im Katalog. Ist es `TabsOptions.FillTheWidth` oder eine Element-Eigenschaft? Und wohin geht der Rest bei Breite / Anzahl mit Rest? | `TabsOptions.FillTheWidth`. Rest je 1 Pixel an die letzten Karten (§1.4 [UNBESTÄTIGT]). Mit `FillTheWidth` und `AutoSize` gilt `FillTheWidth` (Breite) und fh (Höhe). |
| 89 | 2026-12-17 | `skin-list-controls.md` §1.5 (Kürzung) | Wird ein Leerzeichen am Ende des Präfixes vor "..." entfernt (`Local ...` oder `Local...`)? | Nicht entfernt: Präfix zeichenweise, wie es ist. |
| 90 | 2026-12-17 | `skin-list-controls.md` §1.1 | (a) Welche Karte ist aktiv, wenn `ActivePlaylistName` sich ändert? Gilt im Ruhezustand immer die erste? (b) Mehrere Bindings auf `Action`, oder ein Binding auf eine andere Quelle (z. B. Klasse `PlaylistTabs`)? (c) Senkrecht: gilt `AutoSizeMaxWidth` oder die Kürzung nach M? | (a) Immer Karte 0. (b) Das letzte Binding auf `Action` mit bekannter Quelle (`prvPlaylistManager.Action`, `prvMusicLibraryManager.DataSources`); sonst keine Karten (nur der Hintergrund). (c) Senkrecht Breite = Fläche (AutoSize) bzw. fw; Kürzung nach der Breite des Textrechtecks wie waagerecht. |
| 91 | 2026-12-17 | `skin-list-controls.md` §2.1, §2.2 | (a) Wird `Color` auch gezeichnet, wenn `Skin` gesetzt ist, das Bild aber fehlt? (b) Was gilt, wenn die Schriftfarbe selbst Alpha 0 hat (Hinweistext unsichtbar)? (c) `HintTextColor` als einfacher Wert (`value="…"`) statt geschachtelt? | (a) Nein: mit gesetztem `Skin` nie `Color`. (b) Unsichtbar (Alpha als Deckkraft). (c) Beide Formen werden gelesen (wie andere Farbeigenschaften). |
| 92 | 2026-12-17 | `skin-list-controls.md` §1.3, Offene Punkte | `AutoAlignTabs`, `SkinFillMode`: im Ruhezustand ohne Wirkung? Gilt die Färbung (`Skin` mit Farbton) auch für die Registertextur? | Beide ignoriert. Färbung wie bei anderen Texturen angewendet. |
| 93 | 2026-12-17 | `skin-list-controls.md` §4 | Reihenfolge der Texte eines Elements in `--dump-rects`? | Zeichenreihenfolge der Karten (übrige nach `ZOrderSorting`, aktive zuletzt); `SearchEdit` mit einem Text. |

### Antworten des Spec-Teams zu 88–93 (2026-12-17)

| # | Antwort |
|---|---|
| 88 | Ja, `TabsOptions.FillTheWidth`. Rest und Kombination mit AutoSize wie umgesetzt [UNBESTÄTIGT]. |
| 89 | Offen; bleibt wie umgesetzt (nicht entfernen) [UNBESTÄTIGT]. |
| 90 | Wie umgesetzt. |
| 91 | (a) **Nein, korrigiert in `skin-list-controls.md` v0.2 §2.1:** `Color` (Alpha > 0) wird immer zuerst gezeichnet, die Textur darüber. Beobachtet an Bliss 4K, wo Einzelbild 0 der Textur ganz durchsichtig ist und das Feld aus `Color` kommt. (b), (c) wie umgesetzt. |
| 92 | Wie umgesetzt. |
| 93 | Wie umgesetzt. |


## Rückfragen zu `skin-layout.md` v0.14 und `skin-image-formats.md` v1.10 (2026-12-17, Phase 5 Schritt 3q)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 94 | 2026-12-17 | `skin-layout.md` v0.14 §2.2 Schritt 4 | Gilt „nur in der Richtung der Ausrichtung“ auch für `AllowResizeBy…` = False? Bekommt also ein `laTop`-Kind mit `AllowResizeByWidth` = False trotzdem die volle Breite? | Nein: quer zur Ausrichtung entfallen nur `SizeMinimal`/`SizeMaximal`; `AllowResizeBy…` = False hält dort weiter die Wunschgröße (bisheriges Verhalten). Der eigene Test `alignment_more` (engine.rs) erwartete für `laRight` mit `SizeMaximal` 0,20 die Höhe 20 und ist auf die volle Höhe 32 angepasst. |
| 95 | 2026-12-17 | `skin-image-formats.md` v1.10 §4.1 | Gilt die Regel für überzählige Bytes auch für `bitz` (entpackter Strom länger als Breite·Höhe·4 oder Bytes nach dem zlib-Strom)? Und soll das Neuschreiben die überzähligen Bytes erhalten (bytegleich)? | `bitz` bleibt streng (Fehler wie bisher). Überzählige `bits`-Bytes werden verworfen; Neuschreiben ist für solche Bilder nicht bytegleich. |

### Antworten des Spec-Teams zu 94–95 (2026-12-17)

| # | Antwort |
|---|---|
| 94 | Wie umgesetzt [UNBESTÄTIGT]. |
| 95 | Wie umgesetzt; bytegleiches Neuschreiben solcher (fehlerhaften) Bilder ist nicht nötig. |


## Rückfragen zu `skin-layout.md` v0.15 und `skin-list-controls.md` v0.3/v0.4 (2026-12-17, Phase 5 Schritt 3r)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 96 | 2026-12-17 | `skin-list-controls.md` §3.1–§3.3 | Wo stehen die Listen-Eigenschaften genau: `Borders`, `GridLines`, `ParentBackground`, `Font`, `RowContentOffsets` auf Elementebene oder unter `Style`? Die Bildlaufleisten-Texturen unter `StyleScrollBox`? | Jede Eigenschaft wird zuerst auf Elementebene gesucht, dann unter `Style`, dann unter `StyleScrollBox`. |
| 97 | 2026-12-17 | `skin-list-controls.md` §3.1 | Andere Werte von `Borders` und `GridLines` (z. B. Mengen wie `[tlglHorizontal,tlglVertical]`)? | `Borders`: Jeder vorhandene Wert, auch nicht leere, gilt wie "" (kein Rahmen). `GridLines`: Ist die Eigenschaft vorhanden, gilt waagerecht, wenn der Wert „horizontal“ enthält, und senkrecht, wenn er „vertical“ enthält (ohne Beachtung der Schreibweise). |
| 98 | 2026-12-17 | `skin-list-controls.md` §3.3 | (a) Lage der Zelle „oben links im Index“ bei Abstand > 0: (Abstand, Abstand) oder (0, 0)? (b) Gilt die Darstellung mit Texturen, wenn nur eine der beiden Texturen gesetzt ist? (c) Ohne Texturen: Größen für andere Schriften und Farbe des `*`? | (a) (Abstand, Abstand). (b) Maßgeblich ist `AlphabeticIndexCell`; fehlt nur `AlphabeticIndex`, fehlt nur die Indexfläche. (c) Zelle h + 6 hoch, Breite 2 · Zellenhöhe + 1, Index Zellenhöhe + 8; Verlauf über Indexhöhe − 3 Zeilen; `*` in der Farbe von `AlphabeticIndexCellFontSelected` (sonst `AlphabeticIndexCellFont`, sonst Vorgabe). |
| 99 | 2026-12-17 | `skin-list-controls.md` §3.2 | (a) Breite des Textbereichs im Spaltenkopf (zwischen 52 und 55 beobachtet)? (b) Kopf und Bildlaufleiste ohne Texturen: Kopf nur so hoch wie die Schrift, Bildlaufleiste entfällt? (c) Wird der Kopftext auf die Spalte oder auf den Textbereich beschnitten? | (a) Spaltenbreite − B links − B rechts − (Knopfbreite + 2, nur mit Filterknopf). (b) Ja: ohne `ColumnHeader` ist B = 0 und es wird keine Kopffläche gezeichnet; ohne `TextureButtonsHorz` gibt es keine Leiste, die Zeilen reichen bis unten. (c) Auf die Spalte (im Inhalt). |
| 100 | 2026-12-17 | `skin-layout.md` v0.15 §4.1 | (a) Liegt ein eingedocktes Formular vor oder nach den übrigen Hintergrund-Kindern des Dock-Bereichs? (b) Hintergrund-Kinder eines Steuerelements? | (a) Davor, in beiden Durchgängen. Seine Hintergründe kommen in Durchgang 1, seine Steuerelemente in Durchgang 2, jeweils beschnitten auf den Dock-Bereich. (b) Kommt im Katalog nicht vor; sie werden direkt beim Steuerelement mit beiden Durchgängen gezeichnet. `--dump-rects` behält die Baumreihenfolge. |
| 101 | 2026-12-17 | `skin-list-controls.md` §2.3 | Ist `<SearchEdit>.Text` ein Text (leer) oder eine Zahl? Gilt `Cancel` als nicht verfügbar auch für ein SearchEdit eines anderen Formulars? | Text, leer: als Zahl 0, als Wahrheitswert falsch. Pins nach Klasse, damit auch für Elemente anderer Formulare (§7.9). |

### Antworten des Spec-Teams zu 96–101 (2026-12-17)

| # | Antwort |
|---|---|
| 96–101 | Übergangslösungen gelten [UNBESTÄTIGT]; Prüfung über den Bildvergleich der Katalog-Skins (Bliss 4K, M5). |

## Rückfragen zu `skin-text.md` v0.13 §6 (2026-12-17, Phase 5 Schritt 3s)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 102 | 2026-12-17 | `skin-text.md` v0.13 §6, §5.1 | Welcher Vorschub gilt, wenn für eine Schrift kein gehinteter Vorschub ermittelt werden kann (Hinting schlägt fehl)? | Zeichnen: `hmtx`-Vorschub bei ppem, gerundet. Das Textmaß M behält seinen bisherigen Ersatz (`hmtx` bei em). |
| 103 | 2026-12-17 | `skin-text.md` v0.13 §6 | Wird die Kontur auch senkrecht mit ppem skaliert, während Grundlinie und Zeilenbox bei em bleiben? | Ja: Die ganze Kontur wird mit ppem skaliert (waagerecht und senkrecht). Grundlinie, Zeilenbox, Unter- und Durchstreichen bleiben bei em. Eingebettete Bitmaps und künstlich fett (+1 je Zeichen, zusätzlich zum gehinteten Vorschub) bleiben wie bisher. |

### Antworten des Spec-Teams zu 102–103 (2026-12-17)

| # | Antwort |
|---|---|
| 102 | Wie umgesetzt [UNBESTÄTIGT]. |
| 103 | Wie umgesetzt: die ganze Kontur bei ppem [UNBESTÄTIGT]; Prüfung über den Bildvergleich. |

## Rückfragen zu `skin-list-controls.md` v0.5 §3.5 (2026-12-17, Phase 5 Schritt 3t)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 104 | 2026-12-17 | `skin-list-controls.md` §3.5 | (a) Gilt für `Resources.Background` die Einfärbung (`ColorID`/`ColorMode`) wie bei anderen Texturen? (b) Werden weitere Einträge unter `Resources` (z. B. Farben für Einträge, Fokus) im Ruhezustand gebraucht? (c) Gilt `Resources` auch für `MLTable`/`MLGroupingTree`? | (a) Ja, wie jede Textur. Beschnitten wird auf das Elementrechteck. (b) Nein, nur `BackgroundColor` und `Background`. (c) Nein, dort gelten weiter §3.1–§3.3. |

## Rückfragen zu `skin-list-controls.md` v0.6 (2026-12-17, Phase 5 Schritt 3u)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 105 | 2026-12-17 | `skin-list-controls.md` §3.1 v0.6; `skin-object-model-katalog.md` | Prüfung der übrigen Abstands-Eigenschaften:<br>- Der Katalog führt `TabsOptions.TextOffsets`/`TextOffsetsActive`, `TabsOffset`, `ContentOffsets`, `SkinThumbOffsets`, `MagnetRectOffsets`, `TextLabels.Offsets` und `Waveform.Offsets` durchweg als `liste4`. Eine Schreibweise mit Unterelementen ist dort nicht verzeichnet.<br>- `RowContentOffsets` (und die übrigen `Style`-Eigenschaften von MLTable/MLGroupingTree) fehlt im Katalog ganz.<br>Kommen Unterelemente auch bei anderen Abständen vor? Kann der Katalog die Listen-Eigenschaften (Lage, Typ) nachtragen (vgl. Rückfrage 96)? | Nur `RowContentOffsets` liest beide Formen (Unterelemente mit `All`, Wertliste); die übrigen Abstände bleiben Wertlisten. Der Leser `offsets4` (form/lists.rs) ist allgemein und kann bei Bedarf übernommen werden. |
| 106 | 2026-12-17 | `skin-list-controls.md` §3.3 v0.6 | Grauwerte der Index-Leiste ohne Texturen bei anderer Indexhöhe (andere Schrift)? | Zeile 0 und die letzten beiden 255, davor 188, davor 232; die übrigen Zeilen wie beobachtet: 1–9 246, 10 243, ab 11 240. Bei Höhe 27 ergibt das genau die Tabelle. |

### Antworten des Spec-Teams zu 104–106 (2026-12-17)

| # | Antwort |
|---|---|
| 104 | (a)–(c) wie umgesetzt [UNBESTÄTIGT]. |
| 105 | Wie umgesetzt; der Katalog-Abgleich ist nicht nötig. |
| 106 | Übergangslösung gilt [UNBESTÄTIGT]. |

## Rückfragen zu `skin-text.md` v0.14 und `skin-list-controls.md` v0.7/v0.8 (2026-12-17, Phase 5 Schritt 3v)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 107 | 2026-12-17 | `skin-text.md` v0.14 §4, §6 | Folgen auch Lage und Dicke von Unter- und Durchstreichung ppem, oder bleiben sie bei em? | Sie bleiben bei em (bisher). Zeilenbox, Aufstieg und Grundlinie folgen ppem. |
| 108 | 2026-12-17 | `skin-list-controls.md` v0.8 §2.2 | (a) Bleibt ein Leerzeichen am Ende von p vor "..." stehen (wie Rückfrage 89 beim Reitertext)? (b) Wird bei `taCenter`/`taRightJustify` nach dem gekürzten Text ausgerichtet? | (a) Ja. Tahoma −11 in 47 Breite ergibt `Quick ...`. (b) Ja: Ausgerichtet wird nach M des gekürzten Texts, danach wird auf das Textrechteck beschnitten. |

### Antworten des Spec-Teams zu 107–108 (2026-12-17)

| # | Antwort |
|---|---|
| 107 | Wie umgesetzt [UNBESTÄTIGT]. |
| 108 | (a) und (b) wie umgesetzt [UNBESTÄTIGT]. |

## Rückfragen zu `skin-layout.md` v0.16 §7.14 (2026-12-17, Phase 5 Schritt 3w)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 109 | 2026-12-17 | `skin-layout.md` §7.14, §2.3 | Zählt die Dicke der Teilerspur zur Wunsch- bzw. Mindestgröße des `LayoutSplitView`? | Nein: Die Wunschgröße bleibt wie beim einfachen Container. Die Spur nimmt dem `laClient`-Kind Platz, bis zu dessen Restgröße (nie negativ). |
| 110 | 2026-12-17 | `skin-layout.md` §7.14 | (a) Liegt die Spur hinter den `AlignmentMargins` des Nicht-Client-Kinds und quer über das ganze Rechteck des SplitView, auch über Ränder? (b) Wird die Spur auf `ClipChildren` des SplitView beschnitten? (c) Unsichtbarer SplitView: keine Spur? | (a) Ja: direkt hinter dem Kind samt seinen Rändern, quer über das ganze Rechteck des SplitView. (b) Sie gehört zum SplitView selbst und wird wie sein Hintergrund nur auf den Beschnitt des Elternobjekts geschnitten. (c) Keine Spur, auch nicht in `--dump-rects`. |

### Antworten des Spec-Teams zu 109–110 (2026-12-17)

| # | Antwort |
|---|---|
| 109 | Wie umgesetzt [UNBESTÄTIGT]. |
| 110 | (a)–(c) wie umgesetzt [UNBESTÄTIGT]. |

## Rückfragen zu `skin-text.md` v0.15 §2.2 (2026-12-17, Phase 5 Schritt 3x)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 111 | 2026-12-17 | `skin-text.md` v0.15 §2.2 | (a) Kursiv ohne Namen „wie fett“: heißt das Liberation Sans **Bold**, oder Liberation Sans mit dem verlangten Stil (kursiv → Liberation Sans Italic)? (b) Gilt die Regel auch, wenn der Name aus einem Verzeichniseintrag (`link`/`ID`) leer bleibt? (c) Was gilt, wenn Liberation Sans fehlt? | (a) Familie Liberation Sans mit dem verlangten Stil (fett → Bold, kursiv → Italic, beides → Bold Italic), Kontur geglättet. (b) Ja: maßgeblich ist der Name nach der Auflösung. (c) Normale Schriftsuche mit Ersatz für „Liberation Sans“ (§3); die Glättung bleibt erzwungen. |

### Antworten des Spec-Teams zu 111 (2026-12-17)

| # | Antwort |
|---|---|
| 111 | (a)–(c) wie umgesetzt [UNBESTÄTIGT]. |

## Rückfragen zu `skin-text.md` v0.16 und `skin-resources.md` v0.2 (2026-12-18, Phase 5 Schritt 3y)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 112 | 2026-12-18 | `skin-resources.md` v0.2 §5 | Gilt die Regel „Verweis vom Element auf `TACLResourceFont` wird ignoriert“ auch für das Attribut `link` an der `Font`-Eigenschaft (statt Unterwert `ID`)? | Ja, `ID` und `link` werden gleich behandelt. |
| 113 | 2026-12-18 | `skin-text.md` v0.16 §2.2 (Tabelle), v0.13 §6, §5.1 | Die Tabelle nennt „einfarbig gehintete Vorschübe“, z. B. Liberation Sans ppem 11 `HHxgp\|ÄW` = 52. Unser bisheriges Hinting (Ziel „glatt, normal“, Antwort 70) liefert dort 54. Die Tabelle stimmt in allen 17 Zeilen (Tinte ±1, ppem, Vorschübe, Glättung), wenn Folgendes gilt: Schriften mit eigenen Instruktionen werden mit dem Ziel „einfarbig“ gehintet, sobald `gasp` bei ppem einfarbig verlangt; sonst und für Schriften ohne Instruktionen (Tahoma, Autohinter) wie bisher „glatt“. Testfall 19 (fett ohne Name, 62) bleibt erfüllt. **Widerspruch:** v0.13 §6 nennt für Liberation Sans Height 13 (ppem 12, laut `gasp` einfarbig) `Quick search` die Vorschubsumme 71. Nach dieser Regel sind es 72 bei Tinte 70. Ist die Regel richtig, und war 71 die glatt gehintete Summe? | Regel wie beschrieben (Ziel nach `gasp`, nur für Schriften mit Instruktionen). Der Test zu v0.13 erwartet jetzt Vorschübe 72 und Tinte 71 ± 1 (ist 70). Das Textmaß M nutzt dieselben Vorschübe. |

### Antworten des Spec-Teams zu 112–113 (2026-12-18)

| # | Antwort |
|---|---|
| 112 | Ja, `link` wie `ID`. Die Regel gilt aber nur außerhalb der Listen (skin-resources v0.3 §5). |
| 113 | Teilweise: einfarbiges Ziel nur für `TextDisplay`/`TextDisplayEx`, übrige Elemente glatt (skin-text v0.17 §6). WMP8 `Quick search` 71 bleibt gültig. |

## Rückfragen zu `skin-text.md` v0.17 §6 und `skin-resources.md` v0.3 §5 (2026-12-18, Phase 5 Schritt 3z)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 114 | 2026-12-18 | `skin-text.md` v0.17 §6 | Gehören weitere Textklassen zur Gruppe mit einfarbigem Hinting-Ziel (z. B. Lauftext, Beschriftungen in Statuszeilen, Klassen, die `TextDisplay` ähneln)? | Nur `TextDisplay` und `TextDisplayEx`; alle anderen glatt. Im Code: `TextStyle::mono_hinting`, gesetzt in `Form::text_layout`. |
| 115 | 2026-12-18 | `skin-resources.md` v0.3 §5 | Welche Schriftangaben zählen genau zu den Listen: auch `Font` direkt am `link`-Element und Schriften unter `Style` außerhalb von `MLTable`/`MLGroupingTree`/`Playlist` (z. B. Popup-Menüs von Elementen)? | Alle Schriftangaben, die `form/lists.rs` für `link`-Elemente liest (Zeilenschrift `Font`, `ColumnHeaderFont`, `AlphabeticIndexCellFont…`), lösen `TACLResourceFont` normal auf. Alle übrigen Elemente (auch `TabControl`, `SearchEdit`, `Button`) ignorieren den Verweis. Menüschriften werden noch nicht gezeichnet. |

### Antworten des Spec-Teams zu 114–115 (2026-12-18)

| # | Antwort |
|---|---|
| 114 | Übergangslösung gilt (nur TextDisplay/TextDisplayEx einfarbig) [UNBESTÄTIGT]. |
| 115 | Übergangslösung gilt. Bestätigt für `ColumnHeaderFont` und `AlphabeticIndexCellFontSelected` (JAMTEST-ML4a–f). |

## Rückfragen zu `skin-text.md` v0.18 §3 und §5 (2026-12-18, Phase 5 Schritt 4a)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 116 | 2026-12-18 | `skin-text.md` v0.18 §5 (Button, Schattenzuschlag) | Gilt Z auch für einen `Shadow` ohne `Color`? JamPlayer zeichnet ihn dann nicht (§5.1 „Schatten, wenn eine Schattenfarbe gesetzt ist“). Gilt Z bei `Size` 0 oder negativ? | Z nur, wenn der Schatten gezeichnet wird (Farbe gesetzt). Size und Blur unter 0 zählen als 0. Im Code: `button_shadow_allowance` in `form.rs`. |
| 117 | 2026-12-18 | `skin-text.md` v0.18 §5 (Button) | Haben die Zustandsschriften des Buttons (`Hover`, `Pressed`, `Disabled`) mit anderem `Shadow` oder anderer Größe je ihren eigenen Platzbedarf? Kann die Kürzung dann je nach Zustand anders ausfallen? | Kürzung je Zustand mit der Schrift dieses Zustands. Sie wird bei jedem Satz von `Form::text_layout` neu berechnet. |

### Antworten des Spec-Teams zu 116–117 (2026-12-18)

| # | Antwort |
|---|---|
| 116 | Übergangslösung gilt [UNBESTÄTIGT]. |
| 117 | Übergangslösung gilt [UNBESTÄTIGT]. |

## Rückfragen zu `skin-list-controls.md` v0.9 §3.2 (2026-12-18, Phase 5 Schritt 4c)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 118 | 2026-12-18 | `skin-list-controls.md` v0.9 §3.2 | Wird die waagerechte Bildlaufleiste auch gezeichnet, wenn `TextureButtonsHorz` gar nicht gesetzt oder nicht auflösbar ist, aber Spur oder Schieber vorhanden sind? Bisher war die Knopftextur Bedingung. Und wenn keine der drei Texturen vorhanden ist: ist die Leiste dann 0 hoch, und reicht der Zeilenbereich bis zum unteren Rand? | Wie bei einer leeren Knopftextur: Knöpfe 0 breit, Höhe = größte vorhandene Einzelbildhöhe. Ohne jede Textur keine Leiste (Höhe 0), der Zeilenbereich reicht bis zum unteren Rand des Inhalts. |

### Antwort des Spec-Teams zu 118 (2026-12-18)

| # | Antwort |
|---|---|
| 118 | Übergangslösung gilt [UNBESTÄTIGT]. |

## Rückfragen zu `skin-data-providers.md` v0.14 §10 (2026-12-18, Phase 5 Schritt 4d)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 119 | 2026-12-18 | `skin-data-providers.md` v0.14 §10 (`<Playlist>.Viewport`) | Ist `Source="Playlist"` immer der Name eines Objekts (`control link="Playlist" name="Playlist"`, in diesem oder einem anderen Formular), oder ist `Playlist` auch ohne solches Objekt eine eingebaute Quelle? Gilt der Ruhewert auch für Objekte mit Klasse statt `link`? | Der Ruhewert gilt für Objekte, deren Klasse oder (ohne Klasse) `link` `Playlist`, `MLTable` oder `MLGroupingTree` ist, auch in anderen Formularen. Fehlt ein Objekt dieses Namens, gilt wie bisher die Übergangslösung für unbekannte Quellen (sichtbar, mit Warnung). |

### Antwort des Spec-Teams zu 119 (2026-12-18)

| # | Antwort |
|---|---|
| 119 | Übergangslösung gilt: nur reale Objekte der Klasse bzw. des Links `Playlist`/`MLTable`/`MLGroupingTree`. |

## Rückfragen zu `skin-list-controls.md` v0.10 §2.2/§2.4 (2026-12-18, Phase 5 Schritt 4e)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 120 | 2026-12-18 | `skin-list-controls.md` v0.10 §2.4 | Gelten für das SearchEdit weiter die eingebetteten Bitmaps einer installierten Schrift (§6 v0.5 von `skin-text.md`, z. B. Tahoma-Strikes), wenn eine Schrift mit Namen angegeben ist? Oder zeichnet das Eingabefeld immer aus Konturen? | Unverändert wie bei anderen Elementen: Bitmaps erlaubt, wenn die Schriftangabe einen Namen hat. Testfall 24 (Tahoma −11) ändert sich dadurch nicht. |

### Antwort des Spec-Teams zu 120 (2026-12-18)

| # | Antwort |
|---|---|
| 120 | Übergangslösung gilt (Bitmaps installierter Schriften auch im SearchEdit; GPM/Pandemic-Suchfelder mit Tahoma stimmen damit) [UNBESTÄTIGT]. |

## Rückfragen zu `skin-data-providers.md` v0.15 §10 (2026-12-18, Phase 5 Schritt 4f)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 121 | 2026-12-18 | `skin-data-providers.md` v0.15 §10 (Aktions-Pins an `Visibility`) | Welche Pins gelten als Aktions-Pins? JamPlayer kennt bisher nur zwei Gruppen: (a) `Action` eingebauter Aktionen (`ac…`); (b) die Objekt-Aktionen der Ruhezustandstabelle (`TabControl`/`PlaylistTabs`.`ScrollUp`/`ScrollDown`, `SearchEdit.Cancel`). Gibt es weitere Objekt-Aktionen, z. B. `Action` von Knöpfen oder `ScrollLeft`/`ScrollRight`, die an `Visibility` ihre Verfügbarkeit liefern? Gilt die Regel auch für andere Zielpins (z. B. `Accessibility`, Ausdrücke)? | Nur (a) und (b). (a) liefert 1, außer die Tabelle nennt die Aktion nicht verfügbar; (b) liefert 0 im Ruhezustand. Der Wert gilt für jeden Zielpin, an den der Pin gebunden ist. Ein eingetragener Wert desselben Pins (z. B. `SearchEdit.Cancel` = 0) hat Vorrang. Andere Pins von Objekten bleiben „nicht angeboten“ (sichtbar). |

### Antwort des Spec-Teams zu 121 (2026-12-18)

| # | Antwort |
|---|---|
| 121 | Übergangslösung gilt [UNBESTÄTIGT]. |

### Antwort des Spec-Teams zu 122 (2026-12-18)

| # | Antwort |
|---|---|
| 122 | Schritt 4g wird nicht übernommen. Gegenprobe `JAMTEST-ML4a–f`: Die Zellenschrift bestimmt die Zellengröße gar nicht (immer 35×15, auch mit Tahoma 20). skin-list-controls v0.12 nimmt v0.11 zurück; die bisherige Umsetzung bleibt, bis die tatsächliche Größenregel geklärt ist. |

## Rückfragen zu `skin-text.md` v0.19 §6 (2026-12-18, Phase 5 Schritt 4h)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 123 | 2026-12-18 | `skin-text.md` v0.19 §6 (Schriften ohne Instruktionen) | v0.19 sagt, Tahoma werde „seit v0.13 so behandelt“. Bis v0.18 hat JamPlayer bei Tahoma aber nur die **Vorschübe** über den Autohinter bestimmt (Ziel „glatt, normal“, Antwort 70). Die Konturen wurden ungehintet gezeichnet. Jetzt gilt: Konturen aller Schriften ohne Instruktionen gehen durch den Autohinter mit Ziel „glatt, leicht“ (nur senkrecht, waagerechte Lage unverändert), die Vorschübe bleiben wie bisher. Dabei rastet eine Kante ein, die Strichstärke wird nicht auf ganze Pixel gerundet: Ein 1,2 px hoher Strich ergibt 1,0 + 0,19. Ist das so gewollt, oder sollen Strichstärken (wie beim Autohinter „normal“) auf ganze Pixel gerundet werden? Die M5-Werte (dritter Strich 176/83) sprechen eher für ungerundete Stärken. | Autohinter „leicht“: Kanten am Raster, Stärken ungerundet. Die Vorschübe bleiben gehintet nach Antwort 70. Alle bestehenden Tahoma-Referenzwerte (Vorschübe, Textmaß, Tinte, Bitmaps) bleiben unverändert. |

### Antwort des Spec-Teams zu 123 (2026-12-18)

| # | Antwort |
|---|---|
| 123 | Wie umgesetzt (light, Kanten am Raster, Strichstärke ungerundet); passt zu M5 (dritter Strich 176/83) [UNBESTÄTIGT]. |

## Rückfragen zu `skin-layout.md` v0.17 §7.15 (2026-12-18, Phase 5 Schritt 4i)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 124 | 2026-12-18 | `skin-layout.md` v0.17 §7.15 (`Rating`) | Was passiert, wenn die `Size`-Höhe von der Einzelbildhöhe abweicht? Werden die Sterne dann auf die Elementhöhe gestreckt oder in Originalgröße gezeichnet (und wo senkrecht)? Und gilt die Breite 5 × Einzelbildbreite auch bei angedocktem linkem und rechtem Anker (anchors `1,…,1,…`), wo §3 die Breite sonst aus den Rändern bestimmt? | Sterne auf die Elementhöhe gestreckt (wie andere Texturen), waagerecht in Einzelbildbreite. Die Breite 5 × Einzelbildbreite ersetzt nur die `Size`-Breite; bei beiden waagerechten Ankern gilt §3 unverändert (Breite aus den Rändern), die Sterne beginnen links. |

### Antwort des Spec-Teams zu 124 (2026-12-18)

| # | Antwort |
|---|---|
| 124 | Beide Übergangslösungen gelten [UNBESTÄTIGT]; keine Beobachtung mit abweichender Höhe oder beidseitigem Anker. |

## Rückfragen zu `skin-layout.md` v0.18 §7.16/§7.17 und `skin-data-providers.md` v0.16 §10 (2026-12-18, Phase 5 Schritt 4j)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 125 | 2026-12-18 | `skin-layout.md` v0.18 §7.16, `skin-data-providers.md` v0.16 §10, Katalog | Mehrere offene Punkte zu Schiebereglern. **(a) Orientation:** Welche Werte hat `Orientation` am `Slider`? Bei `ScrollBar` ist es `oHorizontal`. **(b) Senkrechter Slider:** Wo liegt der Schieber? Wie lang ist der Fortschritt ohne `Segmentation` (abrunden oder runden)? Wirkt `Segmentation` auch waagerecht? **(c) Waagerecht ohne `SkinThumb`:** Wo endet der Fortschritt? **(d) Katalogwerte:** `prvTempo` hat `PositionDefault` 0,0 unter `PositionMin` 0,8. Welche Ruhewerte gelten für `prvEqualizer.Band0–19`/`Preamp` (Bereich in dB unbekannt)? **(e) Ohne Binding:** Welche Position hat ein Slider ohne `Action`-Binding? | **(a)** `oVertical` → senkrecht, jeder andere Wert → waagerecht; ohne Angabe senkrecht bei W < H. **(b)** Schieber bei y = Y + round((1 − p) · (H − th)), x mittig. Fortschritt ⌊p · H⌋, mit s auf Vielfache von s abgerundet; waagerecht ohne Segmentierung. **(c)** Ende bei X + round(p · W). **(d)** Vorgabe auf [Min, Max] begrenzt (Tempo → 0). Equalizer-Bänder und Vorverstärkung 0,5 (0 dB mittig). **(e)** p = 0. |

### Antwort des Spec-Teams zu 125 (2026-12-18)

| # | Antwort |
|---|---|
| 125 | (a)–(e) Übergangslösungen gelten [UNBESTÄTIGT]. Mit ihnen stimmen alle beobachteten Regler im Bildvergleich ohne Masken (Gilly, SnowPie, Obsidian, EuphoriaLux 0,000 %). |

## Rückfragen zu `skin-list-controls.md` v0.13 §1.4 (2026-12-18, Phase 5 Schritt 4k)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 126 | 2026-12-18 | `skin-list-controls.md` v0.13 §1.4 (senkrecht) | Wird die Karte auch **ohne** `AutoSize` (Breite fw) auf die Fläche beschnitten? Belegt ist nur der Beschnitt am Elementrand (fw 80 in 50 Breite, ohne `TabsOffset`). | Senkrecht wird jede Karte auf die Fläche beschnitten, mit und ohne `AutoSize`. Ohne `TabsOffset` ist die Fläche das Element, der Beleg bleibt also erfüllt. Waagerecht unverändert. |

### Antwort des Spec-Teams zu 126 (2026-12-18)

| # | Antwort |
|---|---|
| 126 | Übergangslösung gilt [UNBESTÄTIGT]; ohne `AutoSize` mit `TabsOffset` nicht beobachtet. |

## Rückfragen zu `skin-legacy-aimp2.md` v0.2 §§1–5 (2026-12-18, Phase 5 Schritt 4l)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 127 | 2026-12-18 | `skin-legacy-aimp2.md` v0.2 §1–§3, §5; `skin-migration.md` §7 | Mehrere Lücken bei ACS3 A. **(a) Altes Layout-XML:** Die Spec nennt nur `Class`, `Name`, `Align`, `ClipChildrens`, `AlignLevel` und `AllowResizeBy…`. Sind das Attribute? Liegen Kinder als Unterelemente vor? Wie heißen Wurzel und Größenangaben? **(b) DockSite:** Woraus stammt der Formularname für `AllowedForms` (§4.6 nennt `ControlName`)? **(c) Engine:** Gelten die Stufe-1-Klassen `Item`, `Container`, `Texture`, `DockSite` und die Wurzel `<item class="Item">` beim Zeichnen wie `LayoutItem`, `LayoutContainer`, `LayoutTexture`, `LayoutDockSite` bzw. `layout`? **(d) Katalog:** Bei mehreren `Bindings`-Zeilen (z. B. `CoverArt#`: prvPlayingFileInfo 4×, prvQFI 1×): Wählt das Formular die Quelle wie `<Quelle>` in §3.2? Gelten Eigenschaften mit Anteil (k/n) immer? **(e) Kurzform** `<link Source="acX"/>`: übernehmen oder zu `SourcePin`/`TargetPin="Action"` ausschreiben? **(f) ZOrder:** Was gilt bei gleicher oder fehlender ZOrder? **(g)** Was gilt für Objektabschnitte ohne `PlaceAnchors` und für alte XML-Dokumente ohne Formular? **(h)** `imglist.bmp` → `MenuImages` (`skin-migration.md` §7) und `<Name>_sel` (§5): Regeln fehlen. | **(a)** Attribute ohne Beachtung der Groß-/Kleinschreibung. Kinder sind Unterelemente. Elemente ohne `Class` (z. B. die Wurzel) werden nur durchlaufen; unbekannte `Class` gibt eine Warnung. Keine Größenangaben: Die Größe kommt aus dem Bild `Texture` (= Name). `Align="x"` → `Alignment = lax`. **(b)** Attribut `ControlName`, geschrieben als `AllowedForms` mit `default` und Kindelement `form`. Ohne `ControlName` gibt es kein `AllowedForms`. **(c)** Ja; die Engine bildet die Namen beim Laden ab. Die Eigenschaften der Wurzel `item` gelten für den Wurzel-Container. **(d)** Die erste (häufigste) Zeile gilt. Im Formular `QFI` wird `prvPlayingFileInfo` zu `prvQFI`. Eigenschaften mit Anteil werden immer übernommen. `SkinThumb` gilt nur, wenn das Bild `<Name>_thumb` existiert (§5). **(e)** Unverändert übernommen. **(f)** Bei gleicher ZOrder entscheidet die Reihenfolge in `[Parents]`; fehlende ZOrder = 0. **(g)** Ein Abschnitt ohne `PlaceAnchors` ist kein Steuerelement. Ein Objekt mit Lage, aber ohne Container (kein oder unbekannter `[Parents]`-Eintrag), wird mit Warnung übergangen. XML-Dokumente ohne Formular (z. B. `MainLayout`) bleiben mit Warnung unverändert. **(h)** Nicht umgesetzt: BMP wird Typ 5 mit eigenem Namen, `_sel` bleibt ein gewöhnliches Bild. |

### Antwort des Spec-Teams zu 127 (2026-12-18)

| # | Antwort |
|---|---|
| 127 | (a)–(h) Übergangslösungen gelten vorerst [UNBESTÄTIGT]. Der Abgleich mit den von AIMP umgewandelten Skins ist bis nach der Testversion v0.2.0 zurückgestellt (`docs/PLAN.md`). |

## Rückfragen zur Testversion T1 – Fenster (2026-12-18, `ui-behaviour.md` §1 steht aus)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 128 | 2026-12-18 | `ui-behaviour.md` §1 (noch nicht vorhanden), `skin-layout.md` §2.3/§7.3, PLAN R4 | Für das Hauptfenster fehlen Vorgaben. **(a) Position** beim ersten Start? **(b) Titel** für Fensterverwaltung und Taskleiste? **(c) Fremde Größe:** Was gilt, wenn die Fensterverwaltung eine Größe außerhalb von Mindest- und Höchstgröße erzwingt? **(d) Wayland:** softbuffer 0.4 kennt nur `Xrgb8888`, durchsichtige Pixel werden schwarz. Reicht das für die Testversion, oder ist X11/XWayland Pflicht? | Eigene Festlegungen von JamPlayer, kein AIMP-Verhalten. **(a)** Die Fensterverwaltung wählt die Position. **(b)** „JamPlayer – <Skinname aus dem Info-Block, sonst Dateiname>“. **(c)** Layout in der auf Mindest-/Höchstgröße begrenzten Größe; der Rahmen liegt oben links, der Rest bleibt durchsichtig bzw. wird abgeschnitten. Die Größe selbst wird winit als Mindest-/Höchstgröße mitgegeben. **(d)** Wayland nativ nur deckend (dokumentiert in `jam-render/src/window.rs`). Für Durchsichtigkeit X11 bzw. XWayland (`WAYLAND_DISPLAY=` leeren). |

### Antwort des Spec-Teams zu 128 (2026-12-18)

| # | Antwort |
|---|---|
| 128 | (a)–(d) gelten als JamPlayer-eigene Festlegungen bis `ui-behaviour.md` §1 vorliegt. (d) Wayland nur deckend: als bekannte Einschränkung in die Testversion (README) aufnehmen. |

## Rückfragen zur Testversion T2 – Live-Provider (2026-12-18, `skin-data-providers.md` v0.17 §11, `skin-templates.md` v0.3 §3)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 129 | 2026-12-18 | `skin-templates.md` v0.3 §2/§3, `skin-data-providers.md` v0.17 §11 | **(a) Bitrate:** Woraus kommt sie, aus dem Dateikopf oder aus Dateigröße/Dauer? Wird gerundet oder abgeschnitten? **(b) Abtastrate:** Wird `44 kHz` bzw. `044` abgeschnitten oder gerundet (z. B. 22 050 Hz)? **(c) Makronamen:** §3 sagt „längster bekannter Name gewinnt“. Nach dieser Regel wären aber `%Codec` = `%C` + „odec“ und `%FileExt` = `%F` + „ileExt“, beobachtet sind beide als unbekannt. Gilt also nur der ganze Name? **(d)** Was zeigt eine Anzeige an `FileInfo` ohne Vorlage? **(e) Funktionsmakros ohne Beleg:** `%Format`, `%Today`, `%Random`, `%Transliterate`, `%PrefixToTail`/`%PrefixTrim`, `%StrTrimDiacritic`, Datei-Zeitstempel, `%Custom`. **(f)** Welchen Wert hat `acPlayerPlayPause.State` beim Pausieren? Sind `acPlayableFile…` mit laufendem Titel verfügbar? **(g)** Was zeigen `%M`, `%Year` bei vollem Datum und `%Channels` bei mehr als 2 Kanälen? **(h)** In welcher Kodierung stehen RIFF-INFO-Texte? **(i)** Welchen Namen hat die Playlist, die beim Start mit Dateien entsteht? | **(a)** Dateigröße · 8 / Dauer, gerundet (16 758 158 B / 95 s → 1411). **(b)** Abgeschnitten, Pin dreistellig (`044`). **(c)** Nur der ganze Name, bis zum ersten Zeichen, das kein Buchstabe und keine Ziffer ist, ohne Beachtung der Groß-/Kleinschreibung. Ein unbekannter Name beendet die Ausgabe. **(d)** Leer. **(e)** Leerer Text. Umgesetzt sind `%IF`, `%IFEqual`/`%IFGreater`/`%IFGreaterOrEqual` (numerisch, wenn beide Werte Zahlen sind), `%Case`, `%Char`, `%Caps`/`%Caps2`, `%Length`, `%Low`/`%Up`, `%Replace`/`%ReplaceEx`/`%Remove`, `%StrLeft`/`%StrRight`/`%StrCopy`/`%StrPos`/`%StrTrim`, `%Inc`/`%Dec`, `%ExtractFileExt`/`%RemoveFileExt`. **(f)** 1 nur bei „spielt“. `acPlayableFile…` sind verfügbar, sobald ein Titel läuft oder pausiert. **(g)** `%M` bleibt leer. `%Year` ist der Teil vor `-`, `.` oder `/`. Mehr als 2 Kanäle: die Zahl. **(h)** UTF-8, sonst Latin-1. **(i)** `Default` mit `--skin`, in der Terminal-Oberfläche weiter `Standard`. Mit `--skin` wird die Sitzung in T2 noch nicht gespeichert (T5). |

### Antwort des Spec-Teams zu 129 (2026-12-18)

| # | Antwort |
|---|---|
| 129 | Alle Zwischenlösungen (a)–(i) übernommen. **(a)** Für WAV ergeben Kopf (44 100 · 16 · 2) und Größe/Dauer dasselbe (1411). Für komprimierte Formate gilt die vom Decoder gemeldete mittlere Bitrate, wenn vorhanden, sonst Größe/Dauer [UNBESTÄTIGT]. **(b)** Abgeschnitten bleibt [UNBESTÄTIGT, kein Beleg mit 22 050 Hz]. **(c)** Richtig, die Spec war hier falsch: `skin-templates.md` v0.4 §3 sagt jetzt „nur der ganze Name“. **(d)–(h)** Bestätigt als Festlegung; (g) und (h) [UNBESTÄTIGT]. **(i)** `Default` entspricht der Referenz (`ActivePlaylistName=Default`). Hinweis: Laufschrift, Zeit- und Ziffernanzeigen bleiben im Vergleich leer, weil ihre Zeichenregeln noch fehlen; sie folgen als eigener Schritt (T2b). |

## Rückfragen zur Testversion T3 – Maus-Eingabe (2026-12-18, `ui-behaviour.md` v0.1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 130 | 2026-12-18 | `ui-behaviour.md` v0.1 §1, §2; `skin-data-providers.md` §4; `skin-layout.md` §7.16 | **(a) `SeekBar` zeichnen:** §7.16 regelt nur `Slider`. Zeigt eine `SeekBar` Bahn (Einzelbild 0), Fortschritt (Einzelbild 1) und `SkinThumb` wie ein waagerechter `Slider` an `prvPlayerState.Action`? Bisher zeichnete die Engine nur Einzelbild 0 von `Skin`. **(b) `PositionSmallChange`** ist nur für die Lautstärke belegt (2 %). Wie groß ist der Schritt je Raste für die Position (`prvPlayerState`) und für andere Provider? **(c) `PositionImmediateChanging`:** Welche Vorgabe gilt je Provider? **(d) Aktionsname:** Ist an `Action` ein `SourcePin` ≠ `Action` gebunden (z. B. `<TabControl>.ScrollDown`), was löst ein Klick aus? **(e) Schließen/Minimieren:** Gibt es außer `acMainExit` und `acMainMinimize` weitere Wege, etwa Formular-Pins wie `<Formular>.Close`? **(f)** Sperren nicht verfügbare Steuerelemente das Verschieben (§1 [UNBESTÄTIGT])? **(g) Mausrad:** Wirkt es nur über einem Regler? **(h) Umschalter:** Schaltet `acPlayerRepeat` „Titel wiederholen“ an/aus oder durch mehrere Modi? Was zeigt der Lautstärkeregler bei `acPlayerVolumeMute`? **(i)** Läuft bei einem Knopf mit `Action` auch sein `OnClick`-Skript, und in welcher Reihenfolge? | **(a)** Ja, wie waagerechter `Slider` (immer waagerecht). **(b)** 0,02 für alle Regler, bei der Position also 2 % der Titeldauer. **(c)** Laufend übernehmen, außer bei `prvPlayerState` (Position): Dort wird beim Ziehen nur angezeigt und erst beim Loslassen gesprungen. Klick (Sprung) und Mausrad werden sofort übernommen. **(d)** Die Engine meldet `Quelle.Pin` als Aktionsnamen. JamPlayer kennt solche Aktionen noch nicht, ignoriert sie und meldet sie einmal. **(e)** Nur `acMainExit` (beendet) und `acMainMinimize`. **(f)** Ja: Ein sichtbares Steuerelement sperrt immer, auch wenn es nicht verfügbar ist. Unsichtbare werden nicht getroffen. **(g)** Ja; sonst wird das Rad ignoriert. **(h)** `acPlayerRepeat` schaltet zwischen „aus“ und „Titel wiederholen“, `State` 1 bei jeder Wiederholung. Stumm: Ausgabe 0, der Regler zeigt die vorige Lautstärke. Jede Lautstärkeänderung hebt die Stummschaltung auf. **(i)** Erst `OnClick`, dann die Aktion, beide beim Loslassen über dem Knopf. |

### Antwort des Spec-Teams zu 130 (2026-12-18)

| # | Antwort |
|---|---|
| 130 | **(a)** Übernommen; die Ruhebilder aller Vergleichsskins sind danach unverändert (Pandemic 0,007 %, WMP8 0 %, Bliss 0,254 % wie vorher). **(b)** Teilweise anders: Das Profil hat `[Player] SeekInc=5`, `VolumeInc=2`, `SpeedInc=1`, `TempoInc=1`. Für die Position gilt daher **5 s je Raste** (Mausrad, Spulen-Aktionen), für Tempo/Geschwindigkeit 1 Einheit, für die Lautstärke 2 %, für andere Regler 0,02 der Spanne [UNBESTÄTIGT: Rad an der SeekBar nicht beobachtet; Werte als Profil-Vorgaben übernehmen]. **(c)–(i)** Übernommen; (e), (f), (h), (i) [UNBESTÄTIGT]. Ergänzend `ui-behaviour.md` v0.2: Escape bricht das Ziehen ab, Rechtsklick auf einen Regler setzt `PositionDefault`; bitte in T2b mit umsetzen, soweit ohne Rückfrage möglich. |

## Rückfragen zur Testversion T2b – Zeit-, Ziffern- und Laufschriftanzeigen (2026-12-18, `skin-displays.md` v0.1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 131 | 2026-12-18 | `skin-displays.md` v0.1 §1–§4; `ui-behaviour.md` v0.2 §2.3 | **(a) Ohne `Digits`** (52 von 137 Ziffernanzeigen): Wie viele Zellen? **(b) Wert:** Welcher Pin liefert ihn: nur ein Binding auf `DisplayValue` (wie in `skin-legacy-aimp2.md`) oder auch `State`? Gilt `Expression` auch für die Anzeigewerte des Players (Zeiten, `SampleRate`)? **(c) Laufschrift, Ruhelage:** Liegt der Stift bei x = 6 (erstes Pixel ≈ 7 wegen Seitenlager von „.“)? **(d) Hereingleiten:** Steht der Text am Anfang ganz links außerhalb (Ende bei x = 0)? Ist während Hereingleiten und Halt nur eine Kopie sichtbar? Wie lang ist der Halt genau? **(e) Uhr:** Läuft die Zeit ab Titelbeginn als Wanduhr (auch in der Pause), und beginnt sie nach einem Stopp neu? **(f)** Liegt die Laufschrift senkrecht mittig? Gilt `Font` wie bei `TextDisplay`? **(g)** `PositionDefault` von `prvTempo` ist 0.0, `PositionMin` aber 0.8: Was setzt ein Rechtsklick? **(h)** Übergibt Escape bei laufend übernommenen Reglern den alten Wert erneut? Bricht Escape auch das Verschieben des Fensters ab? | **(a)** So viele Zellen wie der Text Zeichen hat: kein Auffüllen, kein Überlauf. **(b)** Nur `DisplayValue`, das letzte solche Binding. Werte aus Quellen (Provider, Objekte, `State`) mit `Expression`. Anzeigewerte des Players ohne `Expression`: Zeiten in ganzen Sekunden (Restzeit negativ), Text als führende Zahl (`044` → 44, `80.00%` → 80). Ohne Binding 0. **(c)** Stift bei x = 6. **(d)** Ja, Start bei x = −tw. Bis zum Ende des Halts eine Kopie, danach das Band. Halt genau 1,0 s. Alle Schritte im 20-ms-Raster (Hereingleiten 2 px, Lauf 1 px). Wiederholabstand P = max(tw + 64, Breite + 26). **(e)** Ja, Wanduhr ab dem Wechsel „gestoppt → spielt“ bzw. ab Titelwechsel. Pause hält sie nicht an. Das Fenster zeichnet mit 50 Hz neu, solange eine sichtbare Laufschrift Text hat. `skin-render` ohne `--time` zeigt die Ruhelage; mit `--time s` gilt das Modell für s Sekunden seit Titelbeginn. **(f)** Ja, beides. **(g)** Begrenzt auf den Bereich, also 0.8 (Anteil 0). **(h)** Ja, der alte Wert wird erneut übergeben. Escape beendet auch das Verschieben (X11). |

### Antwort des Spec-Teams zu 131 (2026-12-18)

| # | Antwort |
|---|---|
| 131 | Alle Zwischenlösungen (a)–(h) übernommen; (a), (c), (d), (f) [UNBESTÄTIGT]. **(e)** Bestätigt durch Beobachtung (`RLP`: läuft in der Pause weiter). **(g)** Die Hilfe nennt für `prvTempo` `PositionDefault 0.0` unterhalb von `PositionMin 0.8`; das ist vermutlich ein Fehler der Hilfe. JamPlayer-Festlegung: Vorgabe **1,0** (normales Tempo), ebenso für `prvSpeed`, falls dort dasselbe steht. **Vergleich nach T2b:** Testskin `JAMTEST-RL` gestoppt und pausiert 0 % Abweichung; Pandemic-Hauptbereich pausiert gleich bis auf eine Spalte der Positionsleiste: Fortschritt ohne Schieber wird abgeschnitten, nicht gerundet (`skin-layout.md` v0.19 §7.16, bitte in T4 mit umsetzen). |

## Rückfragen zur Testversion T4 – Playlist mit Einträgen (2026-12-18, `skin-list-controls.md` v0.14 §3.6)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 132 | 2026-12-18 | `skin-list-controls.md` v0.14 §3.6; `skin-text.md` §1.2 | **(a) Zustände:** Welcher Eintrag von `ItemBackgroundColors`/`ItemLine…Fonts` gilt, wenn der genaue Zustand fehlt (z. B. `PlayingSelected` ohne Eintrag)? Gibt es `Focused` ohne `Selected`? Gilt `Normal2` auch für `Selected`/`Playing`? Ab welchem Eintrag zählt „jede zweite Zeile“ (1 oder 2)? **(b) Gruppen:** Werden nur aufeinanderfolgende Einträge mit gleichem `GroupFormatLine`-Wert zusammengefasst, oder alle gleichen? Wie lang ist ein Gruppenname, der nicht passt, und wo endet `Anzahl / Dauer` rechts? Wo beginnt der Kopftext (x)? **(c) Größe:** Welche Einheiten außer MB gibt es (B, KB, GB), Basis 1024, immer zwei Nachkommastellen? **(d) Bedienung:** Was ändert ein einfacher Klick (Auswahl nur dieses Eintrags, Fokus)? Wie viele Zeilen blättert eine Raste? Doppelklick-Zeit und -Abstand? Was passiert bei Klick auf einen Gruppenkopf (Auf-/Zuklappen, Gruppe auswählen)? **(e) Nummernspalte:** Breite = breiteste Nummer + Abstand? **(f)** Zählt `Dead…` (Datei fehlt) schon in T4? | **(a)** Rückgriff vom genauesten Namen über das Weglassen von `Focused`, dann `Selected`, bis `Playing` bzw. `Normal2`/`Normal`; `Normal2` nur ohne Auswahl und ohne „spielt“, für Einträge 2, 4, … (0-basiert ungerade). Schriften ebenso. **(b)** Nur aufeinanderfolgende; Gruppenname mit „…“ gekürzt; `Anzahl / Dauer` rechtsbündig bis R − 6, Name ab Schalter + 2 bis 6 px davor. **(c)** `0 B`; unter 1 KiB `n B`; sonst KB/MB/GB mit zwei Nachkommastellen, Basis 1024 (5 · 18 274 000 B → `87.14 MB`). **(d)** Klick: nur dieser Eintrag ausgewählt und fokussiert, Kopf ohne Wirkung. Rad: 3 Einträge je Raste, begrenzt auf den Inhalt. Doppelklick: zweiter Druck links innerhalb 500 ms und 4 px (JamPlayer-Festlegung), spielt den Eintrag. **(e)** Nummernspalte = Breite von „N.“ der höchsten Nummer, Text 5 px danach. **(f)** Nein, `Dead…` wird nicht verwendet. |
| 133 | 2026-12-18 | `skin-list-controls.md` §3.6; `skin-data-providers.md` §10 (`Playlist.Viewport`); `skin-layout.md` §7.13 | **(a)** Welchen Wert hat `Playlist.Viewport`, wenn geblättert werden kann (1, oder ein Anteil/eine Lage)? **(b)** Wie hängt eine `ScrollBar` an der Playlist (Binding `Playlist.Viewport` → `Action`, wie in `skin-legacy-aimp2-katalog.md`)? Größe und Lage des Schiebers (Mindestlänge)? | **(a)** 1, wenn die Inhaltshöhe (Köpfe + Einträge) größer als die Listenhöhe ist, sonst 0. In Ruhe- und Ladezustand der Vergleichsskins also 0. **(b)** `ScrollBar` mit Binding `Playlist.Viewport` → `Action`: Schieber `SkinThumb` Einzelbild 0 in der Bahn zwischen den Pfeilknöpfen, Länge Bahn · Listenhöhe / Inhaltshöhe (mindestens Einzelbildhöhe), Lage nach dem Bildlauf. Nur senkrecht. |

### Antwort des Spec-Teams zu 132 und 133 (2026-12-18)

| # | Antwort |
|---|---|
| 132 | (a)–(f) übernommen, alle [UNBESTÄTIGT]. **Vergleich nach T4** (gestoppt mit Playlist, Playlist nicht maskiert): Pandemic 6,9 → 2,8 %, Fantasy 2,8 → 2,6 %, Bliss 4K 3,2 → 1,6 %, WMP8 7,2 → 5,3 %. Restabweichungen, gemessen an Eintrag 2 (erstes deckendes Pixel; Referenz → JamPlayer): **Pandemic** Nummer `2.` x 25 → 24, Text Zeile 1 x 40 → 41, Zeile 1 oben y 62 → 63 (Zeile 2 gleich). **Fantasy** Schalter x 16 → 15, Nummer endet 33 → 31, Zeile 1 und 2 je 1 px zu tief (60 → 61, 74 → 75), Dauer endet 287 → 284 (Pandemic gleich: 299). Daraus: (1) Nummer und Text: Die Nummer steht **rechtsbündig** in ihrer Spalte, Spalte = Breite „N.“ der höchsten Nummer, Spaltenende = Text-x − 5 [UNBESTÄTIGT, passt zu beiden]; bitte so anpassen, dass beide Skins die Messwerte treffen. (2) Senkrechte Lage: Text der Zeilen 1/2 wie `TextDisplay` senkrecht mittig in seiner Zeilenhöhe (max(h, Bild)), abgerundet; JamPlayer liegt 1 px zu tief. (3) Dauer: endet bei R − 7 (letztes deckendes Pixel) in beiden Skins; prüfe R für Fantasy (Knopf links). (4) WMP8: Kopftext rechts wird bei JamPlayer zu `5 / 8:3` gekürzt, AIMP zeigt `5 / 8:38` ganz. **Offen (kein Auftrag):** In WMP8 ist Eintrag 1 nach dem Laden **nicht** ausgewählt und ohne Fokusrahmen (Farbe `Playing` 0BBFF4, reproduzierbar), in Pandemic, Fantasy, Bliss ausgewählt und fokussiert. Ursache unbekannt; JamPlayer bleibt bei „ausgewählt und fokussiert“. |
| 133 | (a), (b) übernommen [UNBESTÄTIGT]. |

## Rückfragen zu T4-Korrekturen und Testversion T5 (2026-12-18, Antwort 132; PLAN T5)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 134 | 2026-12-18 | `skin-list-controls.md` v0.14 §3.6; Antwort 132 (1)–(4) | **(a) Nummernspalte:** Die Messwerte (Pandemic `2.` ab 25, Text ab 40; Fantasy `2.` endet 33) passen zu: Spalte ab Schalterende + 2, Breite = **Vorschub** von „N.“ der höchsten Nummer, Text = Spalte + Vorschub + 7, Nummer rechtsbündig (Vorschub) bis Text − 5. Nachgebaut mit Tahoma −11 (Vorschub „5.“ = 10). Stimmt das, oder misst AIMP die Spalte anders (Satzbreite)? **(b) Senkrecht:** Die drei Messungen (Pandemic Zeile 1 −1, Zeile 2 gleich; Fantasy beide −1) passen zu Versatz ⌊(Zeilenhöhe − h − 1) / 2⌋, nicht zu ⌊(Zeilenhöhe − h) / 2⌋. Gilt das allgemein (auch für den Kopf)? **(c) Fantasy-Schalter:** Referenz x 16, JamPlayer 15 (erstes deckendes Pixel), bei Knopf links 8 breit. Ist der Schalter um 1 px weiter rechts (6 + Knopfbreite + 1), oder ist der Knopf in Fantasy 9 breit? WMP8 (Knopf 10, Schalter bei 16) spricht für 6 + Knopfbreite. **(d) Dauer:** Gilt „letztes deckendes Pixel bei R − 7“ (Abdeckung ≥ 50 %) auch mit Schatten? **(e) WMP8-Kopf:** Die Kürzung kam vermutlich vom Beschnitt auf das Textrechteck (Bitmap-Schrift breiter als ihr Satzmaß). Bitte nach T5 erneut vergleichen. | **(a)** So umgesetzt. **(b)** So umgesetzt für Zeile 1 und 2; Kopf unverändert mittig. **(c)** Unverändert 6 + Knopfbreite. **(d)** Ja; der Schatten zählt nicht. **(e)** Die Angabe rechts im Kopf wird nur noch auf die Liste beschnitten. |
| 135 | 2026-12-18 | PLAN T5 (eigene Festlegungen) | **(a)** Start mit Dateien **ersetzt** die gespeicherte Playlist (Lautstärke und Klang bleiben), statt anzuhängen. **(b)** Drag & Drop hängt an die angezeigte Playlist an und startet keine Wiedergabe. **(c)** Start ohne Dateien: gestoppt am gespeicherten Titel und an der gespeicherten Position; „Abspielen“ setzt dort fort. **(d)** Skinwahl: Die erste Datei im Skin-Ordner wird nach Namen (natürlich) sortiert bestimmt, nicht rekursiv. Ein gespeicherter Skin, den es nicht mehr gibt, wird übergangen. **(e)** Die Skin-Oberfläche ist jetzt der Standard. `--tui`/`--line` wählen die Terminal- bzw. Zeilenoberfläche; beide behalten den gespeicherten Skin. **(f)** Ohne Skin: Meldung mit `--skin`, Skin-Ordner und `--tui`, Exit-Code 1. Passt das zum gewünschten Verhalten? | So umgesetzt (a)–(f). |

### Antwort des Spec-Teams zu 134 und 135 (2026-12-18)

| # | Antwort |
|---|---|
| 134 | **Vergleich nach T5** (gestoppt mit Playlist / pausiert): Pandemic 2,38 / 2,38 %, Fantasy 1,25 / 1,25 %, Bliss 4K 1,62 / 2,05 %, WMP8 5,49 / 5,84 %; Ruhebilder unverändert. Fast alles liegt in der Playlist. Messung im echten Render (Referenz → JamPlayer), Pandemic: Eintrag 2 Nummer x 25 → 26, Text Zeile 1 und 2 x 40 → 41 (senkrecht jetzt richtig); **Gruppenkopf** Name x 25 → 24 und oben y 9 → 7, Angabe rechts endet 302 → 299 (oben 10 → 8). **(a)** Im echten Render liegen Nummer und Text noch 1 px zu weit rechts; die synthetischen Tests treffen, der echte Render nicht – bitte die Ursache suchen (z. B. Rundung des Satzanfangs, Hinting), Ziel Pandemic 25/40. **(b)** Für den Kopf passt die Zeilenformel nicht (2 px zu hoch); Kopftext senkrecht mittig in der Kopfhöhe ohne das −1 [UNBESTÄTIGT, an Pandemic prüfen]; Angabe rechts endet bei R − 4 (Pandemic 306 − 4 = 302) [UNBESTÄTIGT]. **(c)** Bleibt offen; WMP8 hat Vorrang. **(d)** Ja [UNBESTÄTIGT]. **(e)** WMP8: (1) `skin-text.md` v0.20 §3 – `MS Sans Serif`/`Microsoft Sans Serif` werden in AIMP wie `Calibri` mit **Liberation Sans** gezeichnet (Testskin `JAMTEST-FS`, pixelgleich), nicht mit `ms_sans_serif.ttf`; das betrifft Kopf und Zeilen von WMP8. (2) WMP8 hat `HeaderBackground` (10×10, 2 Einzelbilder untereinander, Ränder A 0,0,0,3): Einzelbild 0 leer, **Einzelbild 1** enthält die weiße Linie (Zeile 3 von 5). AIMP zeigt die Linie (Referenz: weiß bei y = Kopfhöhe − 2, volle Breite) → für den Kopf der Gruppe mit dem aktuellen Titel gilt Einzelbild 1 [UNBESTÄTIGT: Zuordnung Bild ↔ Zustand], gestreckt mit Rändern über den Kopf. (3) Danach bitte prüfen, ob `5 / 8:38` passt. |
| 135 | (a)–(f) übernommen als JamPlayer-Festlegungen. |

## Rückfragen zu T5-Feinkorrekturen und Testversion T6 (2026-12-21, Antwort 134; `skin-script-runtime.md` v0.5 §2.2)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 136 | 2026-12-21 | `skin-script-runtime.md` v0.5 §2.2, §5 | **(a) `Interval` fehlt** bei Timer/Verzögerer: Welche Vorgabe gilt? **(b) Reihenfolge beim Loslassen:** Kommt `OnClick` (mit Aktion) vor oder nach `OnMouseUp`? **(c) Enter/Leave** auch für nicht verfügbare Elemente (Bild „nicht verfügbar“)? **(d) Timer-Aufruf:** Was wird bei gebundenem `Action` aufgerufen – ein `ScriptableEventHandler` (mit `Sender` = Timer?), ein Zähler (weiterzählen) oder eine Player-Aktion? **(e) Timer neu gestartet** (`Enabled` False → True oder neues `Interval` aus einem Skript): Zählt das Intervall ab diesem Zeitpunkt neu? Gleich fällige Timer in Provider-Reihenfolge? **(f) Nachholen:** Werden nach einer längeren Pause (z. B. Fenster blockiert) versäumte Aufrufe nachgeholt? **(g) Verzögerer:** `Value1` als Wahrheitswert wird als 0/1 weitergegeben – passt das? **(h) Animator angehalten** (`Accessibility` 0): Bild 0 oder letztes Bild? Läuft er nach dem Wiederanlauf im Gleichtakt weiter (Bild aus der gemeinsamen Uhr) oder ab Bild 0? **(i) Fehlerort:** Ohne Zeilennummern im übersetzten Skript gilt als „Ort“ Skript + Fehlermeldung. Gibt es im Original eine genauere Angabe? | **(a)** 1000 ms. **(b)** Wie VCL: `OnClick` (und die Aktion) vor `OnMouseUp`; Down/Move/Up gehen an das eingefangene Element, auch außerhalb, Click nur innerhalb. **(c)** Ja, Enter/Leave folgen dem getroffenen Element, unabhängig von der Verfügbarkeit. **(d)** Handler mit `Sender` = Timer, `Arguments` nil; Zähler: einen Schritt weiter; sonst als Aktion (Name bzw. `Quelle.Pin`). **(e)** Ja, erster Aufruf ein Intervall nach dem Setzen; gleiche Fälligkeit in Provider-Reihenfolge. **(f)** Höchstens 4 Aufrufe je Timer und Takt, danach ab „jetzt“ weiter. **(g)** Ja, Ganzzahl. **(h)** Bild 0; Bild aus der gemeinsamen Uhr (⌊t / Intervall⌋ mod Bildzahl). **(i)** Meldung einmal je Skript und Fehlertext (`Skriptfehler: …` auf stderr). |
| 137 | 2026-12-21 | `skin-list-controls.md` v0.14 §3.6; Antwort 134 (a), (b) | **(a) Ursache 1 px:** Der Pandemic-Schalter ist im echten Skin 16 px breit, der synthetische Test hatte 15. Die Messwerte passen zu Nummernspalte ab **Schalterende + 1** (statt + 2): Pandemic 25/40. Für Fantasy (Knopf links) ergibt das `2.` endet 32, Text 40 (Referenz 33/41), also 1 px zu weit links – zusammen mit 134 (c) (Schalter 15 statt 16). Liegt der Fantasy-Schalter 1 px weiter rechts, passt beides. Bitte nach T6 messen. **(b) Kopf:** Kopfname x = Kopfschalterende + 3, Text senkrecht mittig im Kasten ab y + 7 mit Höhe Kopfhöhe − 13 (Pandemic: Name oben 9, Angabe oben 10), Angabe rechts endet bei R − 4 (letztes deckendes Pixel). Stimmt das an Pandemic? **(c) WMP8:** `5 / 8:38` mit Liberation Sans und `HeaderBackground` Einzelbild 1 ohne Skin hier nicht prüfbar. | **(a)** Schalterende + 1. **(b)** So umgesetzt. **(c)** Bitte im Bildvergleich prüfen. |

### Antwort des Spec-Teams zu 136 und 137 (2026-12-21)

| # | Antwort |
|---|---|
| 136 | (a)–(i) übernommen; (a)–(g), (i) [UNBESTÄTIGT]. (h) Bild 0 im angehaltenen Zustand passt zur Beobachtung (`JAMTEST-AN`); Wiederanlauf im Gleichtakt [UNBESTÄTIGT]. |
| 137 | **Vergleich nach T6** (gestoppt / pausiert): Pandemic 0,17 / 0,17 % (fast pixelgleich), WMP8 4,4 / 4,8 %, Bliss 4K 1,6 / 2,1 %, Fantasy 2,9 / 2,9 % (vorher 1,25 %). **(a)** Bestätigt für Pandemic. Fantasy: Abgleich mit dem Bild `ItemSwitches` Einzelbild 1 ergibt in der Referenz x = **15** (JamPlayer 14); auch Knopf und Kopfschalter liegen in JamPlayer 1 px zu weit links (erstes Pixel Kopf 8 → 7). Vorschlag: Aufklappknopf links bei x = 7, wenn er schmaler als 10 ist [UNBESTÄTIGT, nur Fantasy (8) gegen WMP8 (10, bei 6)]; besser: Knopf links waagerecht mittig in einer Spalte der Breite 10 ab x = 6 (Fantasy 6 + ⌊(10 − 8)/2⌋ = 7, WMP8 6) [UNBESTÄTIGT]. **(b)** Pandemic bestätigt (Name, oben 9/10, rechts 302). Rechte Angabe **ohne** rechten Knopf endet (letztes Pixel) bei Breite − 14: WMP8 341 (JamPlayer 345), Fantasy 285 (JamPlayer 290); mit rechtem Knopf bei Knopf-x − 4 (Pandemic 302) [UNBESTÄTIGT als Regel]. **(c)** WMP8: Linie unter dem Kopf jetzt richtig (y 25); `5 / 8:38` wird nicht mehr gekürzt, liegt aber 4 px zu weit rechts (siehe (b)). |

## Rückfragen zu T6-Restkorrekturen und Testversion T7 (2026-12-21, Antwort 137; PLAN T7)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 138 | 2026-12-21 | PLAN T7 (eigene Festlegung) | **Ohne Audiogerät:** Statt „Wiedergabe-Aktionen ohne Wirkung, Zustand gestoppt“ nutzt JamPlayer einen **stummen Ausgabeweg**: Die Engine läuft wie mit Gerät, ein Thread liest die Ausgabe im Echtzeittakt und verwirft sie. Abspielen, Pause, Position, Titelwechsel und Titelende verhalten sich wie mit Ton. Meldung einmal auf stderr („Kein Audiogerät verfügbar (…); Wiedergabe ohne Ton.“). Gilt nur für die Skin-Oberfläche; `--tui`/`--line` brechen wie bisher mit Fehler ab. Passt das? | So umgesetzt (`Player::open_silent`). |
| 139 | 2026-12-21 | `skin-list-controls.md` v0.14 §3.6; Antwort 137 (a), (b) | **(a) Knopf links:** Knopf bei 6 + ⌊(10 − w) / 2⌋, Schalter direkt dahinter (Fantasy w 8 → Knopf 7, Schalter 15; WMP8 w 10 → 6, 16). Breiter als 10: Knopf bei 6, Schalter bei 6 + w. Ohne Knopf: Schalter bei 6. **(b) Kopfangabe ohne Knopf rechts:** letztes Pixel bei Breite − 14. Im Nachbau mit Breite 300 (wie Fantasy, R − 4 ergab dort 290) liefert das **286**, die Referenz misst 285. Ist die Fantasy-Liste 299 breit, oder stimmt − 14 nur für WMP8 (341)? Bitte nach T7 messen. | **(a)** So umgesetzt. **(b)** Breite − 14 für beide. |
| 140 | 2026-12-21 | `skin-text.md` §3; PLAN §3 | **Pakete:** Seit die Skin-Oberfläche Standard ist, verlangt das .deb die X11-Bibliotheken und die Schriften (`fonts-liberation`, `fonts-wine`, `fonts-dejavu-core`) als `Depends`, nicht mehr als `Recommends`; `libwayland-client0` bleibt empfohlen. Das AppImage liefert Liberation Sans, DejaVu Sans und Tahoma (fonts-wine) aus den Paketen des Bau-Rechners mit Lizenzdateien mit; gefunden über `JAMPLAYER_FONT_DIR`. Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 138–140 (2026-12-21)

| # | Antwort |
|---|---|
| 138 | Einverstanden (JamPlayer-Festlegung). Geprüft: `make smoke` grün; `make test-skin-scripts` mit Pandemic, Fantasy, WMP8, Bliss 4K, Obsidian AIO, M5 (absolute Pfade): 0 Skriptfehler je Skin. Hinweis: relative Pfade in `SMOKE_SKINS` werden im Test nicht gefunden – später gegen das Arbeitsverzeichnis des Aufrufs auflösen. |
| 139 | (a) übernommen [UNBESTÄTIGT für Knöpfe breiter als 10]. (b) Gemessen nach T7: Fantasy letztes Pixel 286 (Referenz 285), WMP8 341 (Referenz 341). 1 px Rest bei Fantasy bleibt offen (vermutlich Glyphenrand der Schrift); keine Änderung. Abweichung nach T7: Fantasy 1,16 %, WMP8 4,42 %, Pandemic 0,17 %, Bliss 4K 1,65 % (gestoppt mit Playlist). |
| 140 | Einverstanden. Geprüft: `dpkg-deb -f` zeigt die Abhängigkeiten; AppImage startet (`--help`, ohne FUSE mit `APPIMAGE_EXTRACT_AND_RUN=1`). |

## Rückfragen zum Fehlerbericht Testversion 0.2.0 (2026-12-21, Branch testversion-fix1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 141 | 2026-12-21 | `ui-behaviour.md` §1; BUG-010 | **Höchstgröße „unbegrenzt“:** winit 0.30 bietet für eine einzelne freie Richtung keine 0 (Wayland-Semantik „keine Grenze“), und X11 deutet 0 als Größe. JamPlayer übergibt für die freie Richtung 16384 (`MAX_WINDOW_SIDE`, wie die größte Formulargröße der Engine) und begrenzt alle Größen auf 1 ..= 16384. Ist keine Richtung begrenzt, wird keine Höchstgröße gesetzt (winit sendet `set_max_size(0, 0)`). Passt das? | So umgesetzt. |
| 142 | 2026-12-21 | Fehlerbericht 0.2.0 Nr. 3 (eigene Festlegung) | **Skin-Hinweise auf stderr:** Hinweise beim Laden eines Skins („Quelle … noch nicht angeboten“, Umwandlungshinweise) erscheinen nur mit `JAMPLAYER_DEBUG` (gesetzt, nicht leer, nicht `0`), je Hinweis einmal (waren schon je Quelle zusammengefasst). `Skriptfehler: …` (einmal je Skript und Fehlertext, Rückfrage 136 i) und „Kein Audiogerät verfügbar“ bleiben immer sichtbar – oder sollen Skriptfehler ebenfalls nur mit `JAMPLAYER_DEBUG` erscheinen? | Skriptfehler weiter immer (der Smoke-Test prüft sie). |
| 143 | 2026-12-21 | Fehlerbericht 0.2.0 Nr. 2 | **Wayland-Test:** `weston` (Debian 12: 10.0.1) mit `--backend=headless-backend.so` läuft im Container (Paket im Containerfile ergänzt); `make test-wayland` (Teil von `make ci`, ohne weston übersprungen) startet eigenen Testskin und Varianten (nur Breite begrenzt, Breite fest wie Fantasy, Höhe fest). Weston 10 lehnt negative Größen **nicht** ab (mit dem alten Code lief das Fenster, Mitschnitt `set_max_size(400, -1)`); der Test prüft deshalb den Protokollmitschnitt (`WAYLAND_DEBUG=1`) auf Größen außerhalb 0 ..= i32::MAX. Ein Lauf mit Fantasy selbst ist nach Cleanroom-Regel hier nicht möglich: bitte `skin-render <Fantasy> AIMPMainForm --size-info -o x.png` (neu) ausführen; die Zeile `Größe: anfangs …, min …, max …` zeigt die Werte, aus denen `window_limits` die Größen an winit bildet. | – |
| 144 | 2026-12-21 | Fehlerbericht 0.2.0, Ergänzung 2 | **`--skin NAME`:** Ein vorhandener Pfad gilt direkt. Sonst, wenn das Argument keinen Pfadtrenner enthält, Suche im Skin-Ordner ohne Groß-/Kleinschreibung: erst der genaue Dateiname, dann der Name ohne Endung (bei mehreren: .acs5 vor .acs4 vor .acs3). Nichts gefunden: Meldung mit dem durchsuchten Ordner und der Liste der vorhandenen Skins (Exit 1). Mit Pfadtrenner keine Suche (Meldung mit Ordner und Liste). Passt das? | So umgesetzt. |

### Antwort des Spec-Teams zu 141–144 (2026-12-21)

| # | Antwort |
|---|---|
| 141 | Einverstanden (16384 = unbegrenzt). Geprüft mit dem neuen AppImage unter weston (headless) und Fantasy aus dem Skin-Ordner: `set_min_size(491, 418)`, `set_max_size(491, 16384)`, Fenster bleibt offen. |
| 142 | Einverstanden. Skriptfehler bleiben immer sichtbar (für Testberichte nützlich). |
| 143 | Einverstanden; `make test-wayland` in `make ci` ist gut. |
| 144 | Einverstanden. Geprüft: `--skin Fantasy`, `--skin fantasy.acs5` finden die Datei im Skin-Ordner; unbekannter Name → Meldung mit Ordner und Liste, Exit-Code 1. |

## Rückfragen zum Fehlerbericht Testversion 0.2.0, Nr. 2 (2026-12-21, Branch testversion-fix2)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 145 | 2026-12-21 | Fehlerbericht 0.2.0 (`-skin`), eigene Festlegung | **Unbekannte Optionen:** Jedes Argument mit `-` am Anfang muss eine bekannte Option sein; Ausnahmen `-` allein (Eingabe) und alles nach `--`. Sonst `Fehler: Unbekannte Option „-skin“ – meinten Sie „--skin“?` und `Hilfe: jamplayer --help` (nicht mehr die ganze Hilfe), Exit 2. Vorschlag: Vergleich ohne führende Bindestriche und ohne Groß-/Kleinschreibung, Editierabstand ≤ 2 (höchstens die Hälfte des Namens), sonst ohne Vorschlag. Werte von Optionen dürfen mit `-` beginnen (`--pitch -3`). Passt das? | So umgesetzt. |
| 146 | 2026-12-21 | `skin-legacy-aimp2.md`, `skin-migration.md`; Fehlerbericht Nr. 4 | **ACS3 über `--skin`:** Variante A (Stufe 1, `legacy`) und Variante B (umgewandelt) laufen beide über `--skin Name.acs3` bzw. `--skin Name` (Skin-Ordner); geprüft mit synthetischen Dateien. Lese- und Umwandlungsfehler nennen Datei und Grund („Skin „…“ nicht lesbar/nicht ladbar/Hauptformular nicht ladbar: …“), Exit 1, kein Rückfall auf einen anderen Skin. ACS2 meldet weiter die Stufe-1-Meldung. Mit Galantis selbst nicht geprüft (Cleanroom). | So umgesetzt. |

### Antwort des Spec-Teams zu 145 und 146 (2026-12-21)

| # | Antwort |
|---|---|
| 145 | Einverstanden. Geprüft mit dem neuen AppImage: `-skin X` → Meldung mit Vorschlag `--skin`, Exit-Code 2. |
| 146 | Einverstanden. Geprüft: `--skin gilly` (ACS3 im Skin-Ordner) öffnet das Fenster ohne Fehlermeldung. |

## Rückfragen zu BUG-013/BUG-014 (2026-12-21, Branch testversion-fix3)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 147 | 2026-12-21 | Rückfrage 128 (d), BUG-013; PLAN §3 | **Wayland mit Alpha:** softbuffer 0.4.8 ist die neueste Version auf crates.io (geprüft 2026-12-21) und kennt unter Wayland nur `Xrgb8888`. Statt eines eigenen Wayland-Ausgabewegs (eigene `wl_shm`-Puffer, Speicherabbildung und Übernahme der `wl_surface` aus dem raw-window-handle bräuchten `unsafe` in jam-render; Aufwand geschätzt 2–3 Tage mit Tests) bindet JamPlayer eine **Kopie von softbuffer 0.4.8** unter `vendor/softbuffer` ein (`[patch.crates-io]`), in der nur das Pufferformat auf `Argb8888` geändert ist (zwei Stellen, `vendor/softbuffer/JAMPLAYER.md`). Kein neues `unsafe` in JamPlayer, Lizenz MIT OR Apache-2.0 unverändert. Fällt weg, sobald softbuffer Alpha selbst kann. Einverstanden? | So umgesetzt. |
| 148 | 2026-12-21 | `ui-behaviour.md` v0.3 §2.3, `skin-layout.md` v0.20 §7.16 | **SliderMasked, offene Punkte:** (a) Die Wertekarte wird wie das gezeichnete Einzelbild auf das Element abgebildet (bei anderer Elementgröße gestreckt, Stelle = ⌊(x − X) · Bildbreite / Elementbreite⌋). (b) Teilweise durchsichtige Kartenpixel: Grauwert ohne Vormultiplikation (g = Rot · 255 / Alpha), also „wie deckend“. (c) Ziehen: Wert folgt der Karte, auf Alpha 0 oder außerhalb bleibt der letzte Wert; übernommen wie `Slider` (laufend bzw. beim Loslassen). (d) Mausrad wie `Slider`. (e) n = 1: keine Karte, Einzelbild 0, Klick entlang der längeren Seite wie bisher. Passt das? | So umgesetzt. |

### Antwort des Spec-Teams zu 147 und 148 (2026-12-21)

| # | Antwort |
|---|---|
| 147 | Einverstanden mit der angepassten softbuffer-Kopie (`vendor/softbuffer`, `[patch.crates-io]`). Geprüft: `diff -r` gegen softbuffer 0.4.8 zeigt nur die zwei Formatzeilen; Lizenzdateien liegen bei. Neues AppImage mit Fantasy unter weston (headless, pixman): Puffer mit Format 0 (argb8888), Bildschirmfoto zeigt an den Rändern den Hintergrund. Bei einer neuen softbuffer-Version die Kopie neu prüfen. |
| 148 | Einverstanden mit den Vorschlägen [UNBESTÄTIGT bis zur Beobachtung]. Bildvergleich Fantasy bei Lautstärke 1 / 0 / 0,5: 0,036 / 0,036 / 0,044 % (vorher bei 1: 2,97 %). |

## Rückfragen zu U1 „Desktop-Einbindung“ (2026-12-21, Branch t03-u1; eigene Festlegungen ohne AIMP-Spec)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 149 | 2026-12-21 | PLAN §4 U1 (eigene Festlegung) | **MPRIS 2:** Busname `org.mpris.MediaPlayer2.jamplayer`, Pfad `/org/mpris/MediaPlayer2`, für Skin-Oberfläche und `--tui` (nicht `--line`, `--render`). `Identity` „JamPlayer“, `DesktopEntry` `io.github.blacki73.JamPlayer`, `CanRaise`/`CanQuit` wahr, `HasTrackList` falsch, `SupportedUriSchemes` nur `file`. `Raise` holt das Fenster nach vorn (Terminal: ohne Wirkung), `Quit` beendet wie Schließen (Sitzung wird gespeichert). `Rate`/`MinimumRate`/`MaximumRate` fest 1.0 (Setzen wird ignoriert). `CanPlay`/`CanPause`/`CanGoNext`/`CanGoPrevious` = aktive Playlist nicht leer oder ein Titel läuft (keine Prüfung, ob es wirklich einen nächsten gibt); `CanSeek` = Länge bekannt; `CanControl` fest wahr. `mpris:trackid` = `/io/github/blacki73/JamPlayer/track/<n>` (je Start eines Titels neu). `Metadata`: `xesam:title` (Tag, sonst Playlist-Titel, sonst Dateiname), `xesam:artist` (Liste mit einem Eintrag), `xesam:album`, `xesam:url` (`file://`, prozentkodiert), `mpris:length` (µs), `mpris:artUrl` (Rückfrage 153). `Position` ohne `PropertiesChanged` (MPRIS-Regel); `Seeked`, wenn die Position beim selben Titel mehr als 1 s vom erwarteten Lauf abweicht (Springen per MPRIS, Skin oder Tastatur). `Seek` hinter das Ende = nächster Titel, vor den Anfang = 0; `SetPosition` mit fremder Kennung oder außerhalb des Titels wird ignoriert. `Play` aus dem Stopp nach dem Wiederherstellen setzt an der gespeicherten Position fort (wie der Skin-Knopf). Ohne Session-Bus läuft das Programm ohne MPRIS weiter; die Meldung nur mit `JAMPLAYER_DEBUG`. Medientasten kommen über MPRIS vom Desktop, keine eigene Tastenbehandlung. Passt das? | So umgesetzt (`crates/jam-desktop`, `apps/jamplayer/src/desktop.rs`). |
| 150 | 2026-12-21 | PLAN §4 U1 (eigene Festlegung) | **Eine Instanz:** Mechanismus ist der D-Bus-Name: Wer `org.mpris.MediaPlayer2.jamplayer` besitzt, ist die laufende Instanz. Ein weiterer Aufruf (Skin-Oberfläche oder `--tui`) ruft dort `io.github.blacki73.JamPlayer.Open(as Pfade)` auf (Pfade absolut gemacht), meldet „JamPlayer läuft schon; N Angabe(n) übergeben.“ bzw. „…; Fenster nach vorn geholt.“ auf stdout und endet mit 0. Ohne Pfade nur `Raise`. **Kein** Unix-Socket als Ersatz: Ohne Session-Bus startet jeder Aufruf eine eigene Instanz (ohne Desktop-Sitzung gibt es auch kein MPRIS). Eingabe `-` (Standardeingabe) wird nie übergeben (eigene Instanz). `--new-instance` startet immer selbst und meldet sich, falls der Name vergeben ist, unter `org.mpris.MediaPlayer2.jamplayer.instance<PID>` an (MPRIS-Konvention). Starten zwei Aufrufe gleichzeitig, übergibt der zweite nach verlorenem Namenswettlauf doch noch. Passt das? | So umgesetzt. |
| 151 | 2026-12-21 | PLAN §4 U1, Auftrag („hinzufügen“ oder „sofort abspielen“) | **Übergebene Dateien:** angehängt an die angezeigte Playlist (wie Drag & Drop, Ordner rekursiv, Playlists aufgelöst), dann spielt **sofort der erste neue Titel**, und das Fenster kommt nach vorn. Begründung: Ein Doppelklick im Dateimanager (Desktop-Datei `Exec=jamplayer %U`) soll hörbar etwas tun; nur Anhängen bliebe bei laufender Wiedergabe unbemerkt. Die bisherige Playlist bleibt erhalten (kein Ersetzen). `OpenUri` (MPRIS) verhält sich gleich, nur für `file://` und absolute Pfade. Läuft die Skin-Oberfläche ohne Sitzung, wird wie beim Drag & Drop eine geöffnet. Lieber nur anhängen (ohne Abspielen) oder als Einstellung? | Anhängen + ersten neuen Titel abspielen. |
| 152 | 2026-12-21 | PLAN §4 U1 (eigene Festlegung) | **Fensterbild/Anwendungskennung:** Das SVG wird mit dem Werkzeug `apps/jam-icons` (resvg) in PNG 32/64/128/256 unter `packaging/common/icons/hicolor/<N>x<N>/apps/` gerastert (`make icons`, Dateien eingecheckt; ein Test prüft, dass sie zum SVG passen). Das Programm bettet 32/64/128 ein und setzt unter X11 `_NET_WM_ICON` (alle drei Größen, x11rb) – so braucht die Laufzeit kein resvg. WM_CLASS ist `jamplayer`/`io.github.blacki73.JamPlayer`, Wayland `app_id` `io.github.blacki73.JamPlayer`; deshalb `StartupWMClass=io.github.blacki73.JamPlayer` in der Desktop-Datei (vorher `jamplayer`). .deb und AppImage enthalten zusätzlich zu `scalable` die PNGs 32/64/128/256. Passt das? | So umgesetzt. |
| 153 | 2026-12-21 | PLAN §4 U1 (eigene Festlegung) | **Cover für `mpris:artUrl`:** Bild im Ordner des Titels mit dem Namen `cover`, `folder`, `front` oder `album` (in dieser Reihenfolge) und Endung `.jpg`, `.jpeg` oder `.png`, ohne Groß-/Kleinschreibung. In Tags eingebettete Bilder noch nicht (dafür fehlt bisher das Auslesen der Bilddaten; käme mit `lofty` bzw. einer Zwischendatei unter `$XDG_RUNTIME_DIR`). Ohne Treffer fehlt `mpris:artUrl`. Passt das als erster Schritt? | So umgesetzt. |
| 154 | 2026-12-21 | Rückfrage 138 | **`--tui` ohne Audiogerät:** Damit die Terminal-Oberfläche per MPRIS steuerbar und testbar ist (Integrationstest im Container), nutzt sie jetzt wie die Skin-Oberfläche den stummen Ausgabeweg (Meldung „Kein Audiogerät verfügbar (…); Wiedergabe ohne Ton.“). `--line` und `--render` bleiben unverändert (Fehler bzw. ohne Gerät). Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 149–154 (2026-12-21)

| # | Antwort |
|---|---|
| 149 | Einverstanden (MPRIS-Umfang). Geprüft: `make test-desktop` in `make ci` grün (535 Tests). |
| 150 | Einverstanden (D-Bus, kein Socket-Ersatz für die Testversion). |
| 151 | Einverstanden: anhängen, ersten neuen Titel abspielen, Fenster nach vorn. |
| 152 | Einverstanden. PNG 128 px geprüft (Icon des Projektinhabers korrekt gerastert). |
| 153 | Einverstanden; eingebettete Cover später mit den Tags. |
| 154 | Einverstanden (stummer Ausgabeweg auch für `--tui`). |

## Rückfragen zu U2 „Playlist-Bedienung“ (2026-12-21, Branch t03-u2; `skin-list-controls.md` v0.15 §3.7)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 155 | 2026-12-21 | §3.7 Maus/Tasten | **Auswahl über Zeilen:** (a) ↑/↓ auf einen Gruppenkopf wählt wie Pos1 Kopf **und** Gruppe (Tabelle sagt „nur diese Zeile“; beim Kopf ist das die Gruppe?). (b) Strg+Klick auf einen Kopf schaltet Kopf und alle Einträge der Gruppe um. (c) Umschalt-Bereich über einen Kopf hinweg wählt den Kopf mit; liegt im Bereich ein zugeklappter Kopf, zählen seine Einträge mit. (d) Eingabe ohne Fokus (nach Klick ins Leere): nichts. (e) Entf ohne ausgewählte Einträge: nichts; stand der erste entfernte am Ende, gehen Fokus und Auswahl auf den letzten verbliebenen Eintrag. (f) Zuklappen mit Fokus auf einem Eintrag der Gruppe: Fokus geht an den Kopf, Auswahl bleibt. (g) Bild ↑ wie Bild ↓ gespiegelt (erster ganz sichtbarer Eintrag, beim zweiten Druck eine Seite zurück); Umschalt+Bild ↑/↓, Umschalt+Pos1/Ende erweitern den Bereich. Passt das? | So umgesetzt. |
| 156 | 2026-12-21 | §3.7 Farben, „Offen: Fokusverlust“ | **Ohne Fensterfokus:** Zustandsnamen mit `Inactive` statt `Focused` vor dem bisherigen Rückgriff: `PlayingSelectedFocused` → `PlayingSelectedInactive`, `PlayingSelected`, `Playing`, `Normal`; `Selected` → `SelectedInactive`, `Selected`, …; ohne Auswahl wie bisher ohne `Focused`. Der Fokusrahmen fehlt ohne Fensterfokus. Gruppenköpfe: `HeaderBackgroundColors` nur für ausgewählte Köpfe (Zustände wie bei Einträgen ohne `Playing`), Fläche x 4 … Breite − 5, y 4 … Höhe − 4; Fokusrahmen um dieselbe Fläche. Stimmen die Namen (`SelectedInactive`?), und gibt es einen Fokusrahmen ohne Fensterfokus? | So umgesetzt. |
| 157 | 2026-12-21 | §3.7 Ziehen [UNBESTÄTIGT] | **Umsortieren:** Ziehen beginnt ab 4 px senkrecht. Ablage auf der oberen Hälfte eines Eintrags = davor, untere Hälfte = dahinter (Testfall 28); auf einem Kopf = vor den ersten Eintrag der Gruppe; unter der letzten Zeile = ans Ende. Ist der gedrückte Eintrag ausgewählt, wandern alle ausgewählten in ihrer Reihenfolge mit; ein Druck ohne Umschalt/Strg auf einen Eintrag einer Mehrfachauswahl wählt erst beim Loslassen ohne Ziehen „nur diesen“. Danach sind die verschobenen ausgewählt, der gezogene fokussiert. Keine Einfügemarke und kein selbsttätiger Bildlauf während des Ziehens (folgen nach Beobachtung). **Rechtsklick** auf einen schon ausgewählten Eintrag behält die Mehrfachauswahl (für das Kontextmenü in U3: Entfernen mehrerer); auf einen nicht ausgewählten: nur dieser. Passt das? | So umgesetzt. |
| 158 | 2026-12-21 | §3.7 Bildlauf; `ui-behaviour.md` §2.3 | **Bildlaufleiste der Playlist (Vorschlag nach `Slider`-Regeln):** Klick auf einen Pfeilknopf = eine Zeile (wie eine Raste); Klick in die Bahn oder auf den Schieber = Schiebermitte unter die Maus (Versatz = Lage · höchster Versatz / freie Bahn, gerundet), danach folgt die Mitte der Maus beim Ziehen (nur y zählt). Mausrad über der Leiste blättert die Liste. Kein Wiederholen bei gehaltenem Pfeil. Bild ↓ beim zweiten Druck: eine Listenhöhe weiter, Fokus auf den dann letzten ganz sichtbaren Eintrag. Fokus per Taste außerhalb: Bildlauf, bis die Zeile ganz sichtbar ist. Passt das? | So umgesetzt. |
| 159 | 2026-12-21 | Auftrag U2 „Sitzung“ | **Speichern:** Entfernen und Umsortieren ändern die Playlist der Sitzung sofort; geschrieben wird die Sitzung wie bisher beim Beenden (nicht nach jeder Änderung). Zugeklappte Gruppen, Auswahl und Bildlauf werden nicht gespeichert (nach dem Start wie nach dem Laden). Läuft der entfernte Titel gerade, spielt er zu Ende; danach geht es an der Stelle weiter, an der er stand. Soll die Sitzung nach jeder Änderung geschrieben werden? | Beim Beenden. |

### Antwort des Spec-Teams zu 155–159 (2026-12-21)

| # | Antwort |
|---|---|
| 155 | Einverstanden mit den Vorschlägen [UNBESTÄTIGT bis zur Beobachtung]. |
| 156 | Einverstanden. |
| 157 | Einverstanden. Beobachtet ist nur: Rechtsklick auf einen **nicht** ausgewählten Eintrag wählt nur diesen (`U2B`, b11). Mehrfachauswahl bei Rechtsklick auf einen ausgewählten Eintrag behalten: Windows-Konvention, so lassen. |
| 158 | Einverstanden. |
| 159 | Für die Testversion einverstanden. Später zusätzlich nach Änderungen verzögert speichern (Absturzschutz). |

Geprüft nach dem Zusammenführen (51c664f): make ci grün (547 Tests); Bildvergleich gestoppt mit
Playlist unverändert (Pandemic 0,165 %, Fantasy 1,161 %, WMP8 4,420 %, Bliss 4K 1,645 %).

## Rückfragen zu U3 „Menüs und Tastatur“ (2026-12-21, Branch t03-u3; `ui-menus.md` v0.1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 160 | 2026-12-21 | §2 Breite | **Breitenregel:** Breite = 31 + max über alle Einträge von (t + 26) bzw. bei Einträgen mit Kürzel max(t + 26, t + 23 + k + 12), mindestens 118. t = Textbreite, k = Kürzelbreite, beide als Textmaß nach `skin-text.md` §5.1 (Tahoma 13, also ppem 11, Standardbefehl fett). Gemessen mit den Texten aus §5: Kontextmenü „Copy selected files to clipboard“ t = 165 → 222; Hauptmenü „Music Library“ + „Ctrl+M“ 71 + 39 → 176; „Add“ „Folder“ + „Ctrl+Ins“ 36 + 46 → 148; Playlist-Liste „Default“ 42 → 99, Mindestbreite → 118. Die 26 enthält Platz für den Pfeil (x Breite − 17 … − 15). Bei Einträgen ohne Kürzel allein reicht keine Konstante für alle vier Belege, daher die Mindestbreite 118 (woher sie kommt, ist offen). Das Kürzel wird nach seiner Tinte ausgerichtet: letztes Pixel bei Breite − 12. Stimmt die Regel, und gibt es eine Mindestbreite? | So umgesetzt (`jam_skin_engine::menu::width_rule`), Test mit den vier Belegen. |
| 161 | 2026-12-21 | §1 ohne Gruppe `menu` | **Vorgabe ohne `menu`:** Hintergrund F0F0F0, Rahmen außen 979797, innen F0F0F0, Eintrag unter der Maus 91C9F7, Trennlinie 1 px D7D7D7 mittig ab Textanfang, Schrift Tahoma 13 schwarz, nicht verfügbar 6D6D6D; Haken bzw. Radio-Punkt klein gezeichnet in der Textfarbe. Fehlt in einem Skin mit `menu` einzelnes (z. B. `TextureGutter`), gilt dafür die Vorgabe. Passt das? | So umgesetzt. |
| 162 | 2026-12-21 | §1/§2 [UNBESTÄTIGT] | **Einzelheiten:** (a) `FontSelected` für den Eintrag unter der Maus; fehlt sie: `Font`. (b) Randspalte unter der Maus Einzelbild 1/3/5. (c) Nicht verfügbares Symbol: Helligkeit 0,3 R + 0,59 G + 0,11 B bei halber Deckkraft. (d) Nicht verfügbare Einträge werden unter der Maus nicht markiert. (e) Mit Haken/Radio-Punkt kein Symbol. (f) Pfeil gezeichnet (Dreieck 3 × 5 in der Textfarbe), nicht aus `Glyphs`. (g) `Texture`/`TextureSeparator` über die Inhaltsbreite (9-Teilung nach Rändern A). Passt das? | So umgesetzt. |
| 163 | 2026-12-21 | §3/§4 [UNBESTÄTIGT] | **Bedienung:** Untermenü öffnet nach 400 ms Verweilen (Klick sofort) und schließt nach 400 ms über einem anderen Eintrag; Maus im Untermenü lässt den Elterneintrag markiert. Tasten nach Windows-Art: ↑/↓ wählen (Trennlinien und nicht verfügbare übersprungen, am Ende von vorn), → bzw. Eingabe öffnet ein Untermenü mit dem ersten Eintrag gewählt, ← und Escape schließen das oberste Menü, Eingabe führt aus. Ausgeführt wird beim Loslassen über einem verfügbaren Eintrag (das Kontextmenü öffnet beim Drücken der rechten Taste). Klick außerhalb: ein Druck im Hauptfenster schließt alle Menüs und wirkt sonst nicht; ein Klick in ein anderes Programm schließt sie, sobald JamPlayer 200 ms lang keinen Fokus hat. Bildschirmrand: Menü nach links/oben verschoben, Untermenü links vom Elternmenü (Rahmen überdecken sich um 2). Passt das? | So umgesetzt. |
| 164 | 2026-12-21 | §5, Auftrag U3 | **Inhalt und Auslöser:** Kontextmenü der Playlist: Abspielen (fett, Eingabe) · Hinzufügen ▸ (Dateien … Einfg, Ordner … Strg+Einfg) · Dateiinfo (F4, vorerst nicht verfügbar) · Dateiordner öffnen (Alt+O, `xdg-open`) · Ausgewählte entfernen (Entf) · Doppelte entfernen · Nicht vorhandene entfernen · Sortieren ▸ (nach Titel, Interpret, Dateiname, Dauer, Reihenfolge umkehren, zufällig). Hauptmenü: Über JamPlayer · Dateien öffnen … · Ordner öffnen … · Skins ▸ (Skins im Skin-Ordner, Radio-Punkt am laufenden; Wechsel zur Laufzeit mit neuer Fenstergröße, die Sitzung bleibt, gespeichert wird der neue Skin) · Immer im Vordergrund (Haken) · Beenden. Playlist-Liste: je Playlist ein Radio-Eintrag; Wahl macht sie aktiv, das Fenster zeigt jetzt die **aktive** Playlist (bisher die des laufenden Titels). **Auslöser:** Knöpfe mit `PopupMenu` (Katalog: `pmMainMenu`, `pmPlaylistList`, `pmAdd`, `pmSorting`; andere Werte ohne Menü). Ohne gebundene Aktion öffnet der Klick das Menü unter dem Knopf; mit Aktion führt der Klick die Aktion aus und der Rechtsklick öffnet das Menü. Eine Aktion „Menü“ gibt es im Katalog nicht; `MenuBtn` wirkt über sein `PopupMenu`. Symbole nur bei gleichem Befehl: Abspielen 4, Hinzufügen 17, Dateiinfo 3, Dateiordner öffnen 5, Ausgewählte entfernen 15, Skins 39 (AIMP: Skin-Einstellungen, hier Skinwahl). Sortieren nach Titel/Interpret/Dauer übernimmt fehlende Angaben aus dem Dateikopf in die Playlist. Passt das? | So umgesetzt. |
| 165 | 2026-12-21 | Auftrag U3 „eigenes Fenster“ | **Menüfenster:** Unter X11 `override_redirect` mit `_NET_WM_WINDOW_TYPE_POPUP_MENU`, Lage in Bildschirmkoordinaten. winit 0.30 kann kein `xdg_popup`; unter Wayland sind Menüs daher gewöhnliche randlose Fenster, die Lage bestimmt der Compositor. Tasten gehen an die Menüs, egal welches eigene Fenster sie meldet; es gibt keinen Zeigerfang (Grab). Später eigenes `xdg_popup` (z. B. über `smithay-client-toolkit`)? | So umgesetzt; Wayland-Lage als bekannte Einschränkung im README. |
| 166 | 2026-12-21 | Auftrag U3 „Dateiauswahl“ | **Dateiauswahl:** XDG Desktop Portal `FileChooser.OpenFile` (Mehrfachauswahl bzw. `directory`), Antwort über `Request.Response`; ist das Portal nicht erreichbar oder meldet einen Fehler: `zenity --file-selection`, sonst `kdialog`; ohne alles eine Meldung auf stderr. Läuft in einem eigenen Thread, das Fenster bleibt bedienbar; eine Auswahl zur Zeit. „Hinzufügen“ hängt an, „Öffnen“ hängt an und spielt den ersten neuen Titel (wie der zweite Programmaufruf, Rückfrage 151). „Über“ zeigt eine Meldung über `zenity`/`kdialog`, sonst stderr. Passt das? | So umgesetzt. |
| 167 | 2026-12-21 | Auftrag U3 „Tastenkürzel“ | **Kürzel bei Fokus:** Leertaste: gestoppt abspielen, sonst Pause/Fortsetzen. Strg+→/←: nächster/vorheriger Titel. →/←: 5 s spulen (`SeekInc`) – **immer**, weil die Playlist →/← nicht benutzt (ihre Tasten ↑/↓, Bild, Pos1, Ende, Eingabe, Entf, Strg+A haben Vorrang wie bisher). +/−: Lautstärke ± 2 %. Aus den Menüs: Eingabe, Einfg, Strg+Einfg, Alt+O, Entf; F4 ohne Wirkung, solange Dateiinfo fehlt. Bei offenem Menü gehen Pfeile und Eingabe nur an das Menü, andere Kürzel wirken nicht. Passt das, oder soll →/← in der Playlist etwas tun (z. B. Gruppen zu-/aufklappen)? | So umgesetzt. |

### Antwort des Spec-Teams zu 160–167 (2026-12-21)

| # | Antwort |
|---|---|
| 160 | Als Übergang einverstanden (trifft alle vier Belege). Breitenregel bleibt in `ui-menus.md` [UNBESTÄTIGT]; weitere Belege mit anderen Skins folgen. |
| 161 | Einverstanden. |
| 162 | Einverstanden [UNBESTÄTIGT]. |
| 163 | Einverstanden. |
| 164 | Einverstanden. Geprüft: Kontextmenü mit Pandemic unter Xvfb neben das AIMP-Bild gelegt – Rahmen, Randspalte, Symbole, Trennlinien, Schrift und ausgegraute Einträge stimmen; Inhalt und Sprache sind JamPlayer-Festlegung. |
| 165 | Einverstanden (Grenze von winit 0.30). |
| 166 | Einverstanden. |
| 167 | Einverstanden. |

Geprüft nach dem Zusammenführen (39ab3c9): make ci grün (565 Tests).

## Rückfragen zu U4 „Visualisierung im Skin“ (2026-12-21, Branch t03-u4; `skin-visual.md` v0.2, `skin-layout.md` v0.21 §7.16, `skin-data-providers.md` v0.18 §12)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 168 | 2026-12-21 | Auftrag U4 „Abgriff“ | **Abgriff der Ausgabe:** Die Samples werden nach der Klangbearbeitung (Equalizer, Effekte) und nach den Ein-/Ausblendungen (Pause, Seek), aber **vor** Lautstärke, Loudness und Begrenzer abgegriffen. Die Anzeige hängt damit nicht von der Lautstärke ab und zeigt auch bei Stummschaltung (Lautstärke 0) Säulen. Ringpuffer 4096 Stereoframes, der Echtzeitpfad greift nur mit `try_lock` zu. Zeigt AIMP bei Lautstärke 0 bzw. stumm Säulen? | So umgesetzt (`jam_audio::VisTap`, `Player::visual`). |
| 169 | 2026-12-21 | §4 Bänder | **Bänder und Leck:** n = 18 nach der Tabelle, Lücken geschlossen (das untere Band reicht bis zum Beginn des nächsten): 6 bis 1380, 7 bis 1720, 8 bis 2200, 9 bis 2750, 10 bis 3450, 11 bis 4400, 12 bis 5500, 13 bis 7000, 14 bis 8800, 15 8800…11800, 16 11800…14000, 17 14000…20000 Hz; sonst die Regel e(u). Ein Ton zählt für ein Band, wenn er bis zu einer halben Bin-Breite (10,8 Hz) außerhalb liegt (so trifft 125 Hz die Säulen 0 und 1). Wert eines Bands = größte **Spektralspitze** (lokales Maximum, Amplitude und Frequenz aus den Nachbar-Bins interpoliert, Hann-Fenster, 2048 Punkte); die abfallenden Ausläufer eines starken Tons zählen nicht, sonst fiele z. B. 177 Hz bei −6 dBFS mit ≈ 17 px in Säule 0. Unter −100 dBFS zählt nichts. Mit dieser Regel stimmen Testfälle 2–4. Passt das, oder sollen die Lücken über 4 kHz nachgebildet werden? | So umgesetzt (`jam_skin_engine::visual`). |
| 170 | 2026-12-21 | §2, §3, §5 Säulen und Spitzen | **Zeichnen und Zeitverhalten:** Die Höhe nach §3 enthält die Spitzenmarke: Säule h − 1 Zeilen, die Marke in der Zeile darüber (mit `DisablePeaks` Säule h). Die Marke verschwindet, wenn sie unter 0,5 px sinkt. Abfall je Bild max(4, 0,15 · H); Spitze ohne Haltezeit 30 px/s + 30 px/s², bei anderen Höhen proportional zu H/44 (Fallzeit bleibt ≈ 1 s). Ohne `ColumnsCount` und ohne `PeakColumns`: 18 Säulen. `PeakLimits` wird wie `PeakColumns` an derselben Stelle gezeigt, nur in der Zeile der Marke. `FlipVertically`: Säulen hängen von oben, Bild unverändert. `PeakSegmentation` bleibt unbeachtet. `Color` ist nur Säulenfarbe, keine Flächenfarbe. Stimmen diese Annahmen? | So umgesetzt; Testfälle 1, 5, 6. |
| 171 | 2026-12-21 | §6 Pause/Stopp, Takt | **Pause, Stopp, Takt:** Stopp leert sofort. In der Pause kommen keine Daten mehr; nach 120 ms ohne neue Frames gilt Stille, die Säulen fallen wie nach Tonende. Takt 40 ms nur während der Wiedergabe und solange noch etwas fällt; gestoppt kein Takt und keine FFT (Leerlauf ≈ 0 % CPU), neu gezeichnet wird nur bei geänderten Säulen. Passt das? | So umgesetzt. |
| 172 | 2026-12-21 | §8 `EqualizerDisplay` | **Equalizer-Anzeige:** Werte aus `prvEqualizer.Band1`…`Band18` (Regler p = (v + 15)/30), in JamPlayer die Bänder 1…18 des 20-Band-Equalizers (43 Hz … 16 kHz; 31 Hz und 22 kHz ohne Anzeige, wie Profilwerte 0 und 19). Linienzug über alle Spalten: links von x 2 und rechts vom letzten Punkt waagerecht (§8 nennt „links bis x 3“ – ab x 0 oder ab x 2?). Senkrechte Sprünge werden geschlossen. Vorverstärkung: k′ = 7/8 · k (21 → 0,583, +12 → 17). Die gestrichelte Linie liegt **über** der Kurve. `ColorCurveArea1`/`2` füllen unter/über der Kurve, wenn ihr Alpha > 0 ist. Equalizer aus: Kurve trotzdem. Passt das? | So umgesetzt (Testfall 7); das Equalizer-Fenster folgt in U5. |
| 173 | 2026-12-21 | `skin-layout.md` v0.21 §7.16 Balance | **Balance-Fortschritt:** gilt für jeden waagerechten `Slider`, dessen `Action` an `prvBalance` gebunden ist (Vorschlag der Spec, unabhängig vom Füllmodus). Teilung bei x + round(W/2): links der Mitte von der Schiebermitte bis einschließlich x + round(W/2) − 1 (121 → 32…60), rechts ab x + round(W/2) bis vor die Schiebermitte; bei p = 0,5 nichts. Passt das? | So umgesetzt (Testfall 8). |
| 174 | 2026-12-21 | BUG-015 | **ALSA-Meldungen:** `jam-audio` setzt beim Öffnen/Starten/Auflisten der Geräte den thread-lokalen Fehler-Handler der `alsa`-Bindung (`Output::local_error_handler`, sicheres API, kein eigenes `unsafe`); libasound schreibt dann nicht mehr selbst auf stderr. Die Meldungen gibt JamPlayer nur mit `JAMPLAYER_DEBUG=1` aus. Der Handler bleibt für den aufrufenden Thread installiert (die `alsa`-Bindung kann ihn nicht sicher zurücksetzen); Meldungen aus dem Audio-Thread von cpal sind nicht betroffen. Einverstanden? | So umgesetzt; `alsa` 0.11 als direkte Abhängigkeit (PLAN §3). |

### Antwort des Spec-Teams zu 168–174 (2026-12-21)

| # | Antwort |
|---|---|
| 168 | Einverstanden (Abgriff vor der Lautstärke). |
| 169 | Einverstanden. |
| 170 | Einverstanden [UNBESTÄTIGT bis zu Belegen mit anderen Skins]. |
| 171 | Einverstanden. |
| 172 | Einverstanden, auch Beginn bei x 0 und k′ = 7/8 · k (passt zu den Belegen 0 → 10, +12 → 17). |
| 173 | Einverstanden. |
| 174 | Einverstanden; BUG-015 erledigt. |

Geprüft nach dem Zusammenführen (2f085b4): make ci grün (582 Tests). Sichtvergleich Spektrum
Pandemic unter Xvfb gegen die AIMP-Bilder `VIS2` mit eigenen Tönen 1 kHz −6 dBFS, 1 kHz −36 dBFS
und 177 Hz: dieselbe Säule, Höhen innerhalb ±2 px (§7); keine `ALSA lib`-Zeilen auf stderr.

## Rückfragen zu U5 „Equalizer-Fenster bedienbar“ (2026-12-21, Branch t03-u5; `skin-data-providers.md` v0.18 §12, `skin-legacy-aimp2-katalog.md`, `skin-data-providers-katalog.md`)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 175 | 2026-12-21 | Auftrag U5 „Öffnen/Lage“ | **Öffnen und Lage des Equalizer-Fensters:** Die Spec nennt keine Lage für `EqualizerFrame` und keinen Knopf im ACS5-Hauptformular. JamPlayer öffnet/schließt es über einen Knopf, dessen `Action` an `EqualizerFrame.Visible` gebunden ist (wie `AnalogEQ_DSP` im AIMP2-Katalog), über `acMainDSPManager`/`acMainDSPManagerEQ` (Katalog: „DSP-Manager auf der EQ-Seite“; JamPlayer hat keinen DSP-Manager) und über „Equalizer“ (Haken) im Hauptmenü. Bettet das Hauptformular `EqualizerFrame` in einen Dock-Bereich ein, gibt es kein eigenes Fenster. Sonst: eigenes randloses Fenster, beim ersten Öffnen links bündig direkt unter dem Hauptfenster, danach an der zuletzt bekannten Lage; verschiebbar wie das Hauptfenster; `EqualizerFrame.Visible` = 1, solange es offen ist. Wo liegt es in AIMP (angedockt unter dem Hauptfenster, eigenes Fenster), und was zeigt AIMP bei `acMainDSPManager`? | So umgesetzt (`apps/jamplayer/src/eqwin.rs`, `WindowContent::extra_windows`). |
| 176 | 2026-12-21 | §12 Schieber, Rundung | **Schieber → Werte:** Bänder und Vorverstärkung v = 30 p − 15, auf 0,1 dB gerundet; Balance b = 200 p − 100 in ganzen Schritten. `Band0` … `Band19` werden angenommen (Profilwerte 0 … 19 = Bänder 31 Hz … 22 kHz des 20-Band-Equalizers). Ein Band- oder Vorverstärkungsschieber schaltet den Equalizer ein (sonst wäre die Änderung nicht hörbar). Balance: die Gegenseite wird linear abgesenkt (−50 → rechts 50 %, links 100 %), nach Lautstärke, vor dem Begrenzer, mit Rampe über einen Block. Ein/Aus: `acEqualizerSwitch` (Action, auch `.State` als Knopf) und `prvEqualizer.Enabled` schalten um; als Zustand liefern beide 1/0, als Aktion bleiben sie verfügbar. Rundet AIMP anders (ganze dB?), schaltet ein Schieber den Equalizer ein, und welches Gesetz gilt für die Balance? | So umgesetzt. |
| 177 | 2026-12-21 | Auftrag U5 „Voreinstellungen“, Menüs | **Voreinstellungen und Menü:** Eigene Liste Flat, Rock, Pop, Jazz, Klassik, Bass, Höhen, Stimme (Werte JamPlayer, `jam_dsp::window_presets`, alle innerhalb ±15 dB, mit negativer Vorverstärkung gegen Übersteuerung). Menü „Equalizer ein“ (Haken) · Voreinstellungen · „Zurücksetzen“ (alle Bänder und Vorverstärkung 0 dB, Ein/Aus bleibt). Es öffnet sich am Knopf mit `PopupMenu = pmEqualizer` oder `pmEQPresets` (Lage relativ zum Fenster des Knopfs); hat der Skin keinen, steht es im Hauptmenü als „Equalizer-Einstellungen ▸“ (nicht „Equalizer ▸“, weil „Equalizer“ schon der Haken für das Fenster ist). Passt die Benennung? | So umgesetzt. |
| 178 | 2026-12-21 | Auftrag U5 „Bildvergleich“ | **Bildvergleich Ruhebild `EqualizerFrame`:** Das Implementierungs-Team darf die AIMP-Bilder (`spec-ref/`) nicht einsehen und Pandemic nicht laden; der Vergleich (bisher 4,7 %) muss beim Spec-Team laufen. Seit U4/U5 ändern sich im Ruhebild: Kurve auf der Mittellinie, Balance-Fortschritt von der Mitte (bei 0 keiner), Schieber in der Mitte (p 0,5), Schalter `EQSwitch` „aus“ (Equalizer aus, Vorgabe von JamPlayer). Bitte die verbleibende Abweichung melden. | Kein eigener Vergleich; eigener Bildtest mit dem Test-Skin. |

### Antwort des Spec-Teams zu 175–178 (2026-12-21)

| # | Antwort |
|---|---|
| 175 | Einverstanden (eigenes Fenster unter dem Hauptfenster; Andocken folgt mit U6). |
| 176 | Einverstanden. |
| 177 | Einverstanden. |
| 178 | Bildvergleich gemacht (Ruhebild `EqualizerFrame` Pandemic, skin-render gegen AIMP): **4,31 %** (vorher 4,74 %). Kurve und Regler stimmen. Rest: (a) linker Rand – das AIMP-Bild ist um etwa 16 px versetzt aufgenommen (Aufnahmefehler der Referenz, kein JamPlayer-Fehler); (b) **Balance in skin-render noch von links gefüllt** (Ruhezustand Balance 0 → kein Fortschritt erwartet, `skin-layout.md` §7.16 v0.21). Bitte skin-render/Ruhezustand an den Balance-Pin anbinden. |

Geprüft nach dem Zusammenführen (9e6af29): make ci grün (589 Tests).

## Rückfragen zu U5b „Balance im Ruhebild“ (2026-12-21, Branch t03-u5b; `skin-layout.md` v0.21 §7.16, `skin-data-providers.md` §10)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 179 | 2026-12-21 | §7.16 Balance, Bildvergleich `EqualizerFrame` | **Balance-Fortschritt im Ruhebild:** Die Mitte-Regel steckt nicht im Player, sondern im Zeichnen der Engine (`Form::render` → Schieberegler) und gilt damit auch für `skin-render` und den Ruhezustand. Ein neuer Test geht den Weg von `skin-render` (ACS5-Datei schreiben, lesen, umwandeln, `Form::load` ohne Zustand): ein `Slider` 121 breit, Schieber 9, `pfmReplace`, `Skin` mit 2 Einzelbildern, Verknüpfung `Source="prvBalance" SourcePin="Action" TargetPin="Action"`, als Formular allein und eingebettet in einen Dock-Bereich, auch mit einer zweiten Verknüpfung davor. Ergebnis: Schieber bei x 56, **kein** Fortschritt; der gleiche Regler an `prvVolume` füllt von links. Die beobachtete Füllung von links bis zur Mitte muss also aus einer Form des Pandemic-`BalanceSlider` kommen, die wir nicht kennen. Bitte als Daten nennen: Klasse, alle `link`-Attribute (`Source`, `SourcePin`, `TargetPin`, `Expression`), Zahl der Einzelbilder von `Skin`, `SkinThumb`, ob ein Skript oder eine Vorlage den Regler betrifft, und ob in unserem Ruhebild der Schieber in der Mitte steht. Kommt die Füllung womöglich von einem anderen Element unter dem Regler (Bild, `Gauge`, zweiter `Slider`)? Bindet der Regler über eine andere Quelle (z. B. ein Objekt des Skins, `prvBalance` mit anderem Pin oder ohne `TargetPin`), legen wir fest, ob die Regel dort auch gilt. | Keine Änderung am Zeichnen (die Regel greift schon überall, wo ein `Slider` per `Action` an `prvBalance.Action` hängt); Test `balance_rest_image_without_progress`. |

### Antwort des Spec-Teams zu 179 (2026-12-21)
Ursache gefunden, liegt nicht an der Bindung (Pandemic: `Slider`, eine Verbindung
`prvBalance`/`Action` → `Action`, kein Skript, `ProgressFillingMode` `pfmReplace`, `SkinThumb` ein
Bild 9×12; Schieber im Ruhebild korrekt in der Mitte). Die Mitte-Regel greift (Fortschritt Breite 0).
Die orange Fläche kommt aus **Einzelbild 0 als Bahn**: Bei diesem Regler ist Einzelbild 0 der
Fortschritt links der Mitte (links orange, rechts durchsichtig), Einzelbild 1 der rechts der Mitte.
Neu beobachtet: Balance +50 → orange x 60…86. Festgelegt in `skin-layout.md` v0.22 §7.16: bei
Reglern mit Mitte-Regel keine Bahn zeichnen, links aus Einzelbild 0, rechts aus Einzelbild 1.

## Rückfragen zu U5b, Teil 2 „Balance-Einzelbilder“ (2026-12-21, Branch t03-u5b; `skin-layout.md` v0.22 §7.16)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 180 | 2026-12-21 | §7.16 v0.22 Balance-Einzelbilder | **Mittlere Spalte und Grenzfälle:** Die Belege −50 → x 34…60 und +50 → x 60…86 bei W = 121 zeigen x 60 auf **beiden** Seiten. Umgesetzt: links Ausschnitt aus Einzelbild 0 von der Schiebermitte bis vor x + ⌈W/2⌉ (121 → bis 60), rechts aus Einzelbild 1 ab x + ⌊W/2⌋ (121 → ab 60) bis vor die Schiebermitte; bei gerader Breite treffen sich beide bei W/2. Das Ende rechts (86 statt 87 vor der Schiebermitte 88) und der Beginn links (34 statt 32) erklären wir mit dem teils durchsichtigen Schieber, der darüber liegt. Weitere Festlegungen: Hat `Skin` nur ein Einzelbild, kommt auch rechts der Ausschnitt aus Einzelbild 0. Senkrechte Regler an `prvBalance` bleiben bei der bisherigen Regel (Bahn, Fortschritt von unten), da kein Beleg. Ohne `SkinThumb` endet der Ausschnitt bei x + ⌊p · W⌋. Passt das? | So umgesetzt; Test `balance_progress_from_middle` (0, −50, +50) und `balance_rest_image_without_progress`. |

### Antwort des Spec-Teams zu 180 (2026-12-21)
Einverstanden mit allen vier Festlegungen. Geprüft nach dem Zusammenführen (d00351a): make ci grün
(590 Tests); Bildvergleich `EqualizerFrame` Pandemic jetzt **3,41 %** (vorher 4,31 %), Balance
stimmt; der Rest ist der Versatz des Referenzbilds am linken Rand (Aufnahme, kein JamPlayer-Fehler).

## Rückfragen zu U6 „Fenster“ (2026-12-22, Branch t03-u6; `ui-window.md` v0.2)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 181 | 2026-12-22 | §1, §3 sichtbarer Rand | **Sichtbarer Rand aus dem Alphakanal:** Je Seite zählen die Zeilen bzw. Spalten am Rand, in denen kein Pixel mindestens halb deckend ist (Alpha < 128), als durchsichtiger Rand; ganz durchsichtige Bilder haben keinen. Ermittelt aus jedem gezeichneten Bild des Fensters (Hauptfenster, abgelöste Playlist, Equalizer). Es ist das umschließende Rechteck, keine Form je Kante (eine durchsichtige Ecke wie beim Test-Skin verschiebt den Rand nicht). Halb durchsichtige Schatten zählen damit zum durchsichtigen Rand. Passt die Schwelle 128, oder gilt bei Pandemic „erster Pixel mit Alpha > 0“? | So umgesetzt (`jam_render::dock::visible_insets`). |
| 182 | 2026-12-22 | §1 Griffzone, Richtungen | **Griffzonen und Richtungen:** Zone von d = Rand bis Rand + 4 (d = Abstand vom Fensterrand, 0 = äußerste Pixelreihe; Pandemic 4 … 8, ohne Schatten 0 … 4). Unten: Höhe; links/rechts: Breite (links bleibt der rechte Rand stehen); Ecken unten links/rechts: beides. Der **obere Rand verschiebt immer** (§1 „ebenso der obere Rand“), ebenso jeder Rand ohne erlaubte Richtung. Erlaubt ist eine Richtung, wenn Mindest- und Höchstgröße des Formulars verschieden sind (deckt `AllowResizeBy… = False` und `SizeMinimal = SizeMaximal` ab). Der durchsichtige Rand selbst gibt das Ereignis an den Inhalt (wie bisher). **X11:** Bietet die Fensterverwaltung `_NET_WM_MOVERESIZE` an (`_NET_SUPPORTED`), geht die Größenänderung über `drag_resize_window`; ohne sie (z. B. Xvfb ohne Fensterverwaltung) ändert JamPlayer die Größe selbst (Zeiger über die eigene X-Verbindung, wie beim Verschieben), sonst wäre sie dort gar nicht möglich. **Wayland:** `drag_resize_window`. Mauszeiger: Größenpfeile (S, O, W, SO, SW) über der Zone. Passen die Richtungen (oberer Rand, Ecken)? | So umgesetzt. |
| 183 | 2026-12-22 | §3 Ablösen, Andocken | **Ablösen und Zusammenführen:** Ablösbar ist das erste Formular in einem `LayoutDockSite` des Hauptformulars (bei Pandemic `PlaylistFrame`). Ziehen an einer freien Fläche in seinem Dock-Bereich löst es ab: eigenes Fenster an derselben Stelle und in der Größe des Dock-Bereichs, das der Maus folgt, solange die Taste gedrückt bleibt; das Hauptfenster nimmt die Anfangsgröße ohne das Formular an (Dock-Bereich mit `SizeMinimal`, Engine-Funktion `undock` wie beim Skript). **Zusammenführen:** Hauptmenü „Playlist andocken“ (abgelöst) bzw. „Playlist abdocken“ (angedockt); das Hauptfenster nimmt dann wieder seine Anfangsgröße mit dem Formular an. Schließt die Fensterverwaltung das abgelöste Fenster, wird es wieder angedockt. Rastet die Playlist wieder bündig ein, bleibt sie ein eigenes Fenster (§3). Wie führt AIMP sie wieder zusammen (Ziehen auf den Dock-Bereich, Menü)? | So umgesetzt (`apps/jamplayer/src/winlayout.rs`). |
| 184 | 2026-12-22 | §3 Einrasten, gemeinsames Verschieben | **Einrasten:** beim Verschieben laufend (nicht erst beim Loslassen); Abstand der sichtbaren Ränder ≤ 8 (Belege 7 ja, 9 nein); nur Kante an Kante (links an rechts, oben an unten), wenn sich die Fenster quer dazu überdecken oder bis 8 px nahekommen; je Achse der kleinste Abstand. Gleiche Kanten werden nicht aneinander ausgerichtet. Bildschirmränder (Monitor des Fensters) mit derselben Schwelle. **Gemeinsames Verschieben:** Beim Druck auf das Hauptfenster gehören alle Fenster dazu, die bündig an ihm liegen, auch über andere (Playlist unten, Equalizer an der Playlist); sie gehen um denselben Betrag mit. Andere Fenster bewegen sich allein. Der Equalizer erscheint weiter unter dem Hauptfenster (U5), nicht rechts daneben (§3 „x = Haupt-x + 349, y = Haupt-y + 10“, Ursprung [UNBESTÄTIGT]). Passt das, und soll der Equalizer rechts erscheinen? | So umgesetzt (`jam_render::dock`, Fensterschicht). |
| 185 | 2026-12-22 | Offene Punkte „Wayland“ | **Wayland:** Fensterlagen sind weder abfragbar noch setzbar. Dort nur Größe ändern (`drag_resize_window`) und Verschieben über die Fensterverwaltung (`drag_window`); **kein Ablösen durch Ziehen**, kein Einrasten, kein gemeinsames Verschieben. „Playlist abdocken/andocken“ im Hauptmenü geht auch dort; die Lage des neuen Fensters bestimmt die Fensterverwaltung. Gespeichert werden Größen und Andockzustand; Lagen sind dort unbekannt (0, 0) und werden beim Start nicht angewandt. Einverstanden? | So umgesetzt. |
| 186 | 2026-12-22 | Auftrag U6 „Speichern“ | **Speichern:** In der Sitzung (`windows`): Lage (Inhalt oben links) und Größe des Hauptfensters, ob die Playlist abgelöst ist, Lage und Größe des abgelösten Fensters, Lage des Equalizers (Größe fest). Beim Start: Hauptfenster an der Lage (`with_position`) in der Größe (auf die Grenzen des Formulars begrenzt), Playlist ggf. abgelöst an ihrer Lage. Nicht gespeichert: welcher Bildschirm, ob die Lage noch auf einem Bildschirm liegt (keine Prüfung). Passt das? | So umgesetzt. |

### Antwort des Spec-Teams zu 181–186 (2026-12-22)

| # | Antwort |
|---|---|
| 181 | Einverstanden. |
| 182 | Einverstanden. |
| 183 | Einverstanden. |
| 184 | Einverstanden; Equalizer öffnet weiter unter dem Hauptfenster (Erstlage ist nicht beobachtet, +349/+10 war eine eingerastete Lage nach Umordnen). |
| 185 | Einverstanden. |
| 186 | Einverstanden. |

Geprüft nach dem Zusammenführen (d5bfe7a): make ci grün (600 Tests). Sichtprüfung unter Xvfb
(ohne Fenstermanager) mit Pandemic: Ziehen an der Fußleiste löst die Playlist als eigenes Fenster
„Playlist – JamPlayer – Pandemic“ (369×442) ab; Darstellung korrekt.

## Rückfragen zu U7 „Freigabe 0.3.0“ (2026-12-22, Branch t03-u7)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 187 | 2026-12-22 | PLAN U7, Release-Notes | **Ort und Datum der Release-Notes:** `CHANGELOG.md` im Wurzelverzeichnis (deutsch, neu seit 0.2.0 nach U1–U6, Bekannte Grenzen), dazu ein `<release version="0.3.0">`-Eintrag in der AppStream-Datei (`packaging/common/…metainfo.xml`), der in beide Pakete geht. Als Datum steht der 2026-12-22 (Stand des Branches); erfolgt die Freigabe später, muss das Datum an beiden Stellen nachgezogen werden. Soll das Datum bis zur Freigabe offen bleiben, oder passt das so? | Datum 2026-12-22 eingetragen. |
| 188 | 2026-12-22 | Auftrag U7 Punkt 4, Smoke-Test Wayland | **Smoke-Test unter Wayland ohne Eingaben:** weston headless hat kein Eingabegerät, Klicks lassen sich dort nicht erzeugen. Der Wayland-Teil von `make smoke` (`wayland_smoke_equalizer_spectrum`) prüft daher: Start mit dem Equalizer-Testskin, Equalizer-Fenster aus der gespeicherten Sitzung (zweites `xdg_toplevel`), Spektrum beim Testton per Bildschirmfoto (`weston-screenshooter`, sonst übersprungen), Beenden über MPRIS `Quit` (privater Session-Bus über `dbus-run-session`) mit Exit-Code 0, keine Protokoll-/Skriptfehler, Sitzung gespeichert. **Menü öffnen wird unter Wayland nicht geprüft** (nur unter Xvfb). Reicht das, oder soll ein Eingabeweg (z. B. weston-Testprotokoll) hinzukommen? | So umgesetzt; `make test-wayland` (in `make ci`) führt den Test ebenfalls aus. |
| 189 | 2026-12-22 | Auftrag U7 Punkt 3, README | **Checkliste für den Projektinhaber:** in README „Testen“ als Abschnitt „Checkliste 0.3.0“ mit Ankreuzfeldern in der Reihenfolge des Auftrags, Bedienung je Punkt kurz; Meldungen „mit Skin, Sitzung X11/Wayland und Schritten“. Die ausführliche Bedienung steht weiter unter „Start“. Passt das so? | So umgesetzt. |

### Antwort des Spec-Teams zu 187–189 (2026-12-22)

| # | Antwort |
|---|---|
| 187 | Einverstanden; Datum bei Freigabe anpassen. |
| 188 | Ausreichend (Menü wird unter Xvfb geprüft). |
| 189 | Einverstanden. |

## Rückfragen zu V1 „Infobereich und globale Tastenkürzel“ (2026-12-22, Branch t04-v1; eigene Festlegung ohne AIMP-Spec)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 190 | 2026-12-22 | Auftrag V1 Punkt 1, Infobereich | **StatusNotifierItem:** Busname `org.kde.StatusNotifierItem-<PID>-1`, Objekte `/StatusNotifierItem` und `/MenuBar` (dbusmenu Version 3), Anmeldung mit dem Busnamen bei `org.kde.StatusNotifierWatcher`. Symbol: `IconName` = `io.github.blacki73.JamPlayer` (Symbolthema, aus den Paketen) und `IconPixmap` mit den eingebetteten Bildern 32/64/128 px. Tooltip: Überschrift „JamPlayer“, Text „Künstler – Titel“ (ohne Titel „Kein Titel“). Kategorie `ApplicationStatus`, Status immer `Active`. Ohne Watcher bleibt das Symbol unangemeldet; alle 2 s wird geprüft, ob ein (neuer) Watcher da ist, dann meldet es sich an (Neustart der Leiste). Das Symbol gibt es nur in der Skin-Oberfläche, nicht in `--tui`/`--line`. Passt das? | So umgesetzt (`jam_desktop::tray`). |
| 191 | 2026-12-22 | Auftrag V1 Punkt 1, Klicks | **Klicks am Symbol:** Linksklick (`Activate`) zeigt/versteckt alle Fenster (Haupt-, Equalizer-, abgelöstes Playlist-Fenster; offene Menüs schließen); **Mittelklick** (`SecondaryActivate`) = Abspielen/Pause (nicht im Auftrag, übliche Belegung); Mausrad senkrecht: je Raste (120) 2 % lauter (nach oben, positiv) bzw. leiser wie +/−; kleinere Werte zählen als eine Raste, waagerecht ohne Wirkung. Menütexte wechseln mit dem Zustand („Abspielen“/„Pause“, „Fenster verstecken“/„Fenster zeigen“, neue Revision und `LayoutUpdated`). Einverstanden? | So umgesetzt. |
| 192 | 2026-12-22 | Auftrag V1 Punkt 3, globale Kürzel | **Kürzel und Vorschläge** (Format der XDG-Spezifikation „shortcuts“): `play-pause` CTRL+ALT+Home, `stop` CTRL+ALT+End, `next` CTRL+ALT+Page_Down, `previous` CTRL+ALT+Page_Up, `volume-up` CTRL+ALT+plus, `volume-down` CTRL+ALT+minus (je 2 %), `show-window` CTRL+ALT+J (zeigt versteckte Fenster und holt das Hauptfenster nach vorn). Ablauf: `CreateSession`, `BindShortcuts` (ohne Elternfenster) in einem eigenen Thread, danach `Activated` der eigenen Sitzung. Bei jedem Start neu gebunden (die Desktops merken sich die Zuordnung je Anwendung). **Kein X11-Grab:** er bräuchte eine eigene Tastaturbehandlung am Desktop vorbei, kollidiert mit Kürzeln anderer Programme und wirkt unter Wayland nicht; mit x11rb ginge es ohne unsafe, wird aber bewusst nicht angeboten. Passen Kennungen und Vorschläge? | So umgesetzt (`jam_desktop::shortcuts`). |
| 193 | 2026-12-22 | Auftrag V1 Punkt 2, Schließen | **Schließen in den Infobereich:** Hauptmenü-Eintrag „Beim Schließen in den Infobereich“ (Haken, immer sichtbar), gespeichert in der Sitzung (`close_to_tray`, fehlt = aus). Wirkt auf das Schließen durch die Fensterverwaltung und auf die Skin-Aktion `acMainExit` (Schließknopf der Skins), **nicht** auf „Beenden“ im Hauptmenü, „Beenden“ im Menü des Symbols und MPRIS `Quit` – die beenden immer. Nur wenn das Symbol beim Watcher angemeldet ist; sonst beendet Schließen wie bisher. Einverstanden, auch dass `acMainExit` versteckt? | So umgesetzt. |
| 194 | 2026-12-22 | Auftrag V1, Wayland | **Verstecken unter Wayland:** winit 0.30 kann Fenster unter Wayland nicht verstecken (`set_visible` ohne Wirkung). Dort werden sie beim Verstecken zusätzlich minimiert; Zeigen bittet über `focus_window` um Aktivierung (xdg-activation), ob der Compositor das minimierte Fenster zurückholt, entscheidet er. Alternative wäre Schließen und Neuöffnen der Fenster (aufwendig, Zustand und Lage gehen unter Wayland verloren). Reicht das vorerst? | Minimieren unter Wayland. |

### Antwort des Spec-Teams zu 190–194 (2026-12-22)

| # | Antwort |
|---|---|
| 190 | Einverstanden. |
| 191 | Einverstanden, auch Mittelklick = Abspielen/Pause. |
| 192 | Einverstanden; kein X11-Grab. |
| 193 | Einverstanden: auch der Schließen-Knopf des Skins (`acMainExit`) versteckt bei eingeschalteter Einstellung; „Beenden“ in Menüs und MPRIS beendet immer. |
| 194 | Einverstanden (Grenze von winit unter Wayland); in den bekannten Grenzen der 0.4.0 aufführen. |

Geprüft nach dem Zusammenführen (5353cc6): make ci grün (611 Tests).

## Rückfragen zu V2 „Dateiinfo“ (2026-12-22, Branch t04-v2; `ui-fileinfo.md` v0.1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 195 | 2026-12-22 | `ui-fileinfo.md` §1, §2 | **Fenster und Aufbau:** eigenes randloses Fenster „Dateiinfo – JamPlayer“, fest **600×450** (statt beobachtet 760×560, damit es auf 640×480 passt; Inhalt passt ohne Bildlauf), erste Lage Hauptfenster + (80, 49), danach die zuletzt bekannte. Ziehen am Kopf verschiebt. Kopf: JamPlayer-Symbol (32 px), „JamPlayer – Dateiinfo“, rechts „i / n“. **n** = die markierten Einträge, wenn mehr als einer markiert ist, sonst alle Einträge der angezeigten Playlist (nur Dateien, keine URLs); Start beim Eintrag mit Fokus. Pfadzeile mit vier eigenen Knöpfen: Pfad kopieren, Ordner öffnen, vorheriger, nächster Eintrag (die übrigen beobachteten Knöpfe – „Dateiinfo“, deaktivierte, „Kopieren“ – entfallen, Bedeutung unbestätigt). Karten „Allgemein“ und „Liedtext“ (Wellenform folgt in V4). Felder wie §4 in der Reihenfolge Titel, Interpret, Album, Albuminterpret, Genre, Jahr, Titelnummer, Kommentar; Technik Format, Dauer, Qualität, Größe, Geändert, ReplayGain; Cover 104×104 unten rechts. Fußleiste: Meldung links, „Speichern“/„Schließen“ rechts. Passt das? | So umgesetzt (`apps/jamplayer/src/infowin.rs`). |
| 196 | 2026-12-22 | Auftrag V2 Punkt 2, Zwischenablage | **Zwischenablage ohne neue Abhängigkeit:** Kopieren/Einfügen ruft `wl-copy`/`wl-paste` (Wayland, Paket `wl-clipboard`) bzw. `xclip` oder `xsel` (X11) auf (höchstens 2 s Wartezeit); fehlen sie, gilt eine eigene Ablage innerhalb von JamPlayer. Eine Rust-Bibliothek (z. B. `arboard`) würde X11- und Wayland-Protokolle mitbringen. Sollen die Pakete `wl-clipboard`/`xclip` als „Recommends“ in die Pakete, oder lieber eine Bibliothek? | Programme aufrufen; Pakete unverändert. |
| 197 | 2026-12-22 | `ui-fileinfo.md` §2.4 Cover | **Cover:** zuerst das eingebettete Bild (erstes Bild des Tags, lofty), sonst `cover`, `folder`, `front`, `album` mit `.jpg`/`.jpeg`/`.png` im Ordner (wie MPRIS `mpris:artUrl`). Für JPEG kommt `jpeg-decoder` 0.3 hinzu (reines Rust, MIT OR Apache-2.0, PLAN §3); PNG über `png` (schon da). Andere Formate (WebP, GIF, BMP) bleiben leer. Bild eingepasst (Seitenverhältnis bleibt), ohne Glättung. Einverstanden? | So umgesetzt. |
| 198 | 2026-12-22 | `ui-fileinfo.md` §3 | **Ungespeicherte Änderungen:** Blättern (vorheriger/nächster), Escape, „Schließen“ und erneutes F4 verwerfen sie **ohne Nachfrage**; die Fußleiste zeigt „Geändert – „Speichern“ schreibt in die Datei.“, solange etwas geändert ist. Strg+S speichert. Soll es eine Nachfrage geben (eigener Dialog nötig)? | Verwerfen ohne Nachfrage. |
| 199 | 2026-12-22 | `ui-fileinfo.md` §2.4, Testfall 2 | **Deutsche Schreibweise:** Größe „15,98 MB (16.758.158)“ (1 MB = 1024², unter 1 MB in KB, ab 1 GB in GB), Geändert „18.12.2026 13:01:22“ (TT.MM.JJJJ HH:MM:SS, Ortszeit), ReplayGain „−6,50 dB / -“ (Titel/Album, zwei Nachkommastellen). **Dauer bleibt „1:35.000“** mit Punkt vor den Millisekunden (Testfall 1; ab einer Stunde „1:02:03.004“), Qualität „44100 Hz, 1411 kbps, 16 bit, Stereo“ ohne Tausenderpunkt (Testfall 1; Kanäle Mono/Stereo, sonst „n Kanäle“). Soll die Dauer „1:35,000“ heißen? | So umgesetzt. |
| 200 | 2026-12-22 | `ui-fileinfo.md` §4, Auftrag V2 Punkt 2 | **Schreiben:** in den Haupttag des Formats (lofty: MP3 ID3v2.4, FLAC/Ogg Vorbis-Kommentar, MP4 ilst, WAV ID3v2 im `id3 `-Chunk **und** RIFF-INFO, das JamPlayer selbst liest; Liedtext nicht in RIFF-INFO). Leere Felder entfernen den Eintrag. Vor dem Schreiben werden Größe und Änderungszeit mit dem Stand beim Lesen verglichen; weichen sie ab: Meldung „Die Datei wurde seit dem Öffnen geändert; nicht gespeichert.“ (neu laden über Blättern oder F4). Formate ohne Schreibunterstützung: Felder grau und nur lesbar, „Speichern“ grau, Meldung „Dieses Format ist nur lesbar.“. Nach dem Speichern: alle Einträge mit diesem Pfad in allen Playlists (ohne CUE-Abschnitte), Titeldaten der Playlist-Zeile und der laufende Titel (MPRIS) übernehmen die Werte. Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 195–200 (2026-12-22)

| # | Antwort |
|---|---|
| 195 | Einverstanden (600×450, n = Einträge der Playlist). |
| 196 | Einverstanden. |
| 197 | Einverstanden. |
| 198 | Bitte bei ungespeicherten Änderungen beim Schließen und beim Blättern nachfragen („Änderungen speichern? Ja/Nein/Abbrechen“); Escape ohne Änderungen schließt sofort. |
| 199 | Einverstanden. |
| 200 | Einverstanden. |

Geprüft nach dem Zusammenführen (45f5209): make ci grün (624 Tests). Sichtprüfung unter Xvfb mit
Pandemic: Fenster öffnet über F4, Inhalt stimmt – aber **schlecht lesbar** (BUG-017): heller
Hintergrund der Vorgabe mit der hellen Menüschrift des Skins (FFCBCBCB).

## Rückfragen zu V2b „Dateiinfo: Farben und Nachfrage“ (2026-12-22, Branch t04-v2b; BUG-017, Antwort 198)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 201 | 2026-12-22 | BUG-017, `ui-fileinfo.md` §1 | **Farben aus dem Skin:** nur wenn die Gruppe `menu` eine `Texture` hat. Hintergrund = mittlere Farbe von Einzelbild 0 (mit der Deckkraft gewichtet, deckend), Hervorhebung (aktive Karte, Knopf mit Fokus, Markierung) = Einzelbild 1 (fehlt es: Hintergrund 30 % zur Schrift), Rahmen `ColorBorder1`, Schrift `Font`/`FontDisabled`, Kopf = Hintergrund 35 % zur Hervorhebung, Trennlinie = Hintergrund 30 % zur Schrift. Eingabefelder 12 % **von der Schriftfarbe weg** (dunkler Skin: dunkler, heller Skin: heller), damit der Kontrast in den Feldern nicht sinkt. Prüfung: Schrift/Hintergrund **und** Schrift/Feld ≥ 4,5:1 (WCAG 2), sonst alles aus der Vorgabe samt Schrift (Tahoma 13 schwarz). Schrift auf der Hervorhebung: `FontSelected` oder `Font`, was mehr Kontrast hat (ohne eigene Schwelle). `ColorBorder2` wird nicht gebraucht (einfache Rahmen). Passt das? | So umgesetzt (`infowin::palette`). |
| 202 | 2026-12-22 | Antwort 198 | **Nachfrage „Änderungen speichern?“:** als Feld mitten im Dateiinfo-Fenster (Fenster dahinter abgedunkelt, gleiche Farben), Titel „Änderungen speichern?“, darunter der Dateiname, Knöpfe „Ja“ (Fokus), „Nein“, „Abbrechen“; Tasten J/N, Escape = Abbrechen, Eingabe/Leertaste = Knopf mit Fokus, ←/→/Tab wechseln. Kommt beim Schließen (Knopf, Escape, Fensterverwaltung), beim Blättern und bei erneutem F4 mit anderem Eintrag. „Ja“ speichert und führt nur bei Erfolg aus (sonst Meldung, Fenster bleibt). Ohne Änderungen schließt Escape sofort. Beenden des ganzen Programms fragt nicht. Ein eigenes Fenster für die Frage wäre möglich, unter Wayland aber ohne Lage. Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 201–202 (2026-12-22)

| # | Antwort |
|---|---|
| 201 | Einverstanden. Sichtprüfung mit Pandemic unter Xvfb: dunkles Fenster in den Skin-Farben, gut lesbar; BUG-017 bestätigt behoben. |
| 202 | Einverstanden. |

Geprüft nach dem Zusammenführen (6b97563): make ci grün (628 Tests).

## Rückfragen zu V3 „Weitere Formulare des Skins“ (2026-12-22, Branch t04-v3; `skin-forms.md` v0.1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 203 | 2026-12-22 | `skin-forms.md` §2 | **Infobox:** Hauptmenü „Infobox“ (Haken, ausgegraut ohne Formular) bzw. ein Knopf an `InfoBoxWindow.Visible` öffnet/schließt sie. Eigenes randloses Fenster „Infobox – JamPlayer – <Skin>“ in Formulargröße (`InitialSize`), erste Lage mittig auf dem Bildschirm des Hauptfensters, danach die zuletzt bekannte; Lage und „offen“ stehen in der Sitzung. Knöpfe: `acPlayableFileShowQTE` → Dateiinfo (V2) **nur zum laufenden Titel** (n = 1); `acPlayableFileCopyInfoToClipboard` → „Interpret – Titel (Album, Jahr)“ – fehlende Teile entfallen, Jahr = die ersten vier Zeichen des Datums, ohne Titel der Dateiname; `acPlayableFileCopyFileToClipboard` → `text/uri-list` (`file://…` + CRLF) über `wl-copy --type text/uri-list` bzw. `xclip -t text/uri-list`, mit `xsel` nur als Text. Ohne laufenden Titel sind die drei Aktionen nicht verfügbar (wie bisher alle `acPlayableFile…`). `CoverArt` und `Mark`/`MarkAvailable` bleiben 0 (kein Cover im Skin, keine Bewertung) – der Skin zeigt sein Ersatzbild. Passt das? | So umgesetzt (`apps/jamplayer/src/formwins.rs`). |
| 204 | 2026-12-22 | `skin-forms.md` §3 | **Schnellinfo:** nach **1 s** Verweilen über einem Playlist-Eintrag (Hauptfenster oder abgelöste Playlist; nicht über Kopfzeilen) erscheint `QFI` als eigenes Fenster ohne Fokus, immer im Vordergrund, um (12, 18) rechts unterhalb der Maus; reicht der Platz nicht, links bzw. oberhalb; immer im Bildschirm. Schließt beim Verlassen des Eintrags (nach 300 ms, damit die Maus in die Schnellinfo wechseln kann) bzw. beim Verlassen der Schnellinfo, bei Klick, Mausrad und Tastendruck; danach erscheint sie über demselben Eintrag erst wieder, wenn die Maus einen anderen erreicht hat. Ein Klick in die Schnellinfo löst den Knopf aus und schließt sie. `prvQFI`: `FileInfo` und `FileName` des Eintrags, `Duration` in ganzen Sekunden, `Mark` 0, `MarkAvailable` 0, `CoverArt` 0; `ActionEditInfo` → Dateiinfo zum Eintrag, `ActionCopyInfo`/`ActionCopyFile` wie 203, `ActionClose`. Hauptmenü „Schnellinfo“ (Haken, Vorgabe an, in der Sitzung). **Wayland:** keine Fensterlagen → aus, Menüeintrag ausgegraut. Einverstanden? | So umgesetzt. |
| 205 | 2026-12-22 | `skin-forms.md` §4, `skin-data-providers-katalog.md` (`prvVisual.LevelL/R`) | **Pegel (`Gauge`), Vorschlag – Spec fehlt:** Wert p = Spitzenwert je Kanal der letzten 1/25 s der Ausgabe (Abgriff von U4, nach Lautstärke), 0…1 (1 = Vollaussteuerung; der Katalog nennt „0 % bis 3000 %“ – soll der Pegel vor der Lautstärke gemessen werden?). p steigt sofort und fällt höchstens um 0,08 je Bild (25 Bilder/s, voll → 0 in 0,5 s); gestoppt sofort 0. Zeichnen: `Kind = gkSequence` → Einzelbild round(p · (n − 1)) der `Skin`; sonst (`gkHorizontalI` u. a.) Einzelbild 0 ganz und Einzelbild 1 links über ⌊p · B⌋ px. Ruhe (p = 0) = Einzelbild 0 wie bisher. `ReactionSpeedLevelUp/Down`, `Color`/`ColorProgress` werden noch nicht ausgewertet. Gilt für alle Formulare (auch Hauptfenster). Bitte Spec bzw. Beobachtung. | So umgesetzt (`jam-skin-engine` `form/visual.rs`). |
| 206 | 2026-12-22 | `skin-forms.md` §4 | **Tray-Steuerung:** neuer Eintrag „Steuerung zeigen“ im Menü des Symbols (dbusmenu-Kennung 9, nach „Fenster zeigen/verstecken“; ausgegraut ohne Formular). Formular `TrayControl`, fehlt es `TrayControlFlow` (Pins von `TrayControlFlow.…` gelten wie `TrayControl.…`). Lage: unter X11 an der Maus (waagerecht mittig; in der unteren Bildschirmhälfte über ihr, sonst darunter, Abstand 8 px), ohne Maus unten rechts mit 8 px Rand; immer im Bildschirm; unter Wayland bestimmt der Compositor. Sie bleibt sichtbar, wenn die übrigen Fenster im Infobereich sind, bekommt beim Öffnen den Fokus und schließt bei Fokusverlust (nur nach erhaltenem Fokus), außer angeheftet. `RestoreFromTray` zeigt alle Fenster, holt das Hauptfenster nach vorn und schließt die Steuerung (außer angeheftet); `Pin` und `StayOnTop` sind Umschalter (in der Sitzung); `PinChildren` wird ignoriert. Mittelklick bleibt Abspielen/Pause (V1). Einverstanden? | So umgesetzt. |
| 207 | 2026-12-22 | `skin-forms.md` §2, Auftrag Punkt 6 | **Ruhebild der Fensterformulare:** `InfoBoxWindow`, `QFI`, `TrayControl`, `TrayControlFlow` sehen sich im eigenen Fenster und im Ruhebild von `skin-render` selbst sichtbar (`<Formular>.Visible` = 1; alle anderen Formulare weiter 0, v0.4). `prvPlayingFileInfo.LiveLyrics` = Liedtext-Tag des laufenden Titels als einfacher Text (ohne Zeitmarken; nur mit Titel, je Titel einmal gelesen, nur wenn der Skin eine Infobox hat). Richtig so für den Bildvergleich? | So umgesetzt (`rest_for_form`). |
| 208 | 2026-12-22 | Sitzung | **Gespeichert** (Sitzungsdatei, `windows`): `infobox` (Lage), `infobox_open`, `quick_info_off`, `tray_pinned`, `tray_on_top`; die Tray-Steuerung selbst und die Schnellinfo öffnen nach dem Start nicht wieder. Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 203–208 (2026-12-22)

| # | Antwort |
|---|---|
| 203 | Einverstanden. |
| 204 | Einverstanden. |
| 205 | Einverstanden (0…1 der Vollaussteuerung) [UNBESTÄTIGT bis zur Beobachtung]. |
| 206 | Einverstanden. |
| 207 | Einverstanden. |
| 208 | Einverstanden. |

Geprüft nach dem Zusammenführen (e3c8275): make ci grün (640 Tests). Sichtvergleich
`InfoBoxWindow` Pandemic (skin-render gegen AIMP-Bild während der Wiedergabe): Rahmen, Knopfleiste
und Cover-Ersatzbild stimmen. Abweichung: Die **Bildlaufleiste des Liedtexts** (`lyfTrackLyricsScrollbar`)
ist bei uns unten rechts sichtbar, in AIMP ohne Liedtext nicht. Bitte: Bildlaufleiste nur zeigen,
wenn der Inhalt nicht passt (gilt allgemein für `ScrollBar` an scrollbaren Bereichen, vgl.
`skin-list-controls.md` §3.7 Bildlaufleiste) [UNBESTÄTIGT, Vorschlag].

## Rückfragen zu V4 „Schnellsuche, Wellenform, Visualisierung“ (2026-12-22, Branch t04-v4; `skin-list-controls.md` v0.16 §3.8, `skin-visual.md` v0.3 §9)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 209 | 2026-12-22 | `skin-list-controls.md` §3.8 | **Schnellsuche, Einzelheiten:** (a) Durchsucht werden Titel, Interpret, Album und Dateiname mit Endung (Teilzeichenkette ohne Groß-/Kleinschreibung, Unicode-Kleinschreibung); andere angezeigte Felder (Zeile 2, Dauer) nicht. (b) Gruppen ohne Treffer fallen samt Kopf weg; zugeklappte Gruppen zeigen beim Suchen ihre Treffer. (c) Fokus: Klick ins Feld oder Strg+F (markiert vorhandenen Text); mit Fokus und leerem Feld verschwindet der Hinweis „Quick search“, eine Schreibmarke (1 px, Schriftfarbe, Zeilenhöhe) steht am Textanfang. Klick anderswohin nimmt den Fokus (außer auf einen Knopf an `<SearchEdit>.Cancel`), der Filter bleibt. (d) Mit Fokus gehen alle Zeichen ins Feld (auch Leertaste, +, −); ←/→/Pos1/Ende/Rücktaste/Entf/Strg+A/C/X/V bearbeiten; ↑/↓/Bild↑/Bild↓ wählen unter den Treffern, ↵ spielt den ausgewählten Treffer. (e) Escape leert das Feld und behält den Fokus; ein zweites Escape oder Tab nimmt ihn. (f) Zu langer Text: das Ende bleibt sichtbar (vorn abgeschnitten, ohne „…“); keine Markierungsfarbe. (g) `<SearchEdit>.Text` = Suchtext, `Focused` = 1 mit Fokus, `Cancel` verfügbar (1), sobald Text da ist; die Aktion leert das Feld wie Escape. Passt das zu AIMP? | So umgesetzt. |
| 210 | 2026-12-22 | `skin-visual.md` §9, Testfall 9 | **`WaveformDisplay`, Rundung:** Spalte x nimmt die Frames ⌊x·N/W⌋ … ⌊(x+1)·N/W⌋ − 1 der letzten N = 2048 (mindestens einen). Mittellinie c = (H − 1)/2, Ausschlag a = H/2 − 1; Linie von ⌈c − max·a⌉ bis ⌊c − min·a⌋. Ist das weniger als eine Zeile, eine Zeile zur Mitte hin gerundet (Stille: ⌈c⌉ = Zeile 25 bei H = 50). Damit ergibt Testfall 9 die Zeilen 1 und 48. Pause (keine neuen Daten): Mittellinie; gestoppt: leer; vor dem ersten Bild nur `Skin` (Ruhebild unverändert). `ColorBackground` (Alpha > 0) als Fläche über `Skin`; Linienfarbe `ColorContent`, sonst die Einfärbung (`ColorID`) von `Skin`, sonst Weiß. Bei schmalen Anzeigen deckt eine Spalte mehr als eine halbe Periode eines 1-kHz-Tons ab, die Welle wird dann zur vollen Fläche. Richtig so? | So umgesetzt (`form/wave.rs`). |
| 211 | 2026-12-22 | `skin-visual.md` (VisualDisplay), Auftrag V4 Punkt 3 | **Eingebaute Visualisierung (`VisualDisplay`), JamPlayer-Festlegung:** Vorgabe „aus“ (nur `Skin`). Linksklick schaltet aus → Spektrum → Oszilloskop → aus, für alle `VisualDisplay` gleich; gespeichert in der Sitzung (`windows.visualization` = `spectrum`/`scope`, fehlt = aus), bleibt beim Skinwechsel. Eingeschaltet: schwarze Fläche über dem ganzen Element. Spektrum: ⌊W/4⌋ Bänder (1…48) nach §4, Zeitverhalten §5 ohne Spitzenmarken, als Fläche ohne Lücken, Farbverlauf von 0x1A4F9C (unten) nach 0x8FE3FF (oben). Oszilloskop: Wellenform nach 210 in 0x8FE3FF. Takt 25 Bilder/s, gestoppt sofort leer, Stillstand ohne Takt (wie U4). Nicht umgesetzt: Menü `pmDisplay` (Rechtsklick), Vollbild, Visualisierungen in Infobox/Tray-Steuerung. Einverstanden, oder sollen Farben aus dem Skin kommen (welche)? | So umgesetzt. |
| 212 | 2026-12-22 | `skin-layout.md` §7.13, Antwort zu 203–208 | **Bildlaufleiste nur bei Bedarf:** Eine `ScrollBar` mit Bindung `<Bereich>.Viewport` bzw. `.Scrolling` → `Action`, deren Bereich **keine** Playlist ist, ist unsichtbar (auch nicht anklickbar), solange der Bereich nicht `Viewport` = 1 meldet. JamPlayer blättert in solchen Bereichen (Liedtext, Textfelder) noch nicht, sie gelten also immer als passend. Leisten an der Playlist bleiben nach §7.13 sichtbar (Pfeile im Ruhebild beobachtet, Schieber nur mit Bildlauf), ebenso Leisten ohne solche Bindung (Testfall 24). Frage: Ist `lyfTrackLyricsScrollbar` so gebunden (Quelle, Pin)? Falls die Leiste anders hängt, bitte die Bindung nennen. | So umgesetzt. |

### Antwort des Spec-Teams zu 209–212 (2026-12-22)

| # | Antwort |
|---|---|
| 209 | Einverstanden. |
| 210 | Einverstanden (Block bei schmalen Anzeigen ist hinnehmbar, bis eine Beobachtung vorliegt). |
| 211 | Einverstanden. |
| 212 | Bindung in Pandemic (Daten): Der Liedtext liegt in einem Element `LayoutScrollView` („ibwLyricsScrollableArea“, `laClient`). Dessen Pin **`ScrollBarVert`** ist zweimal gebunden: an `Visibility` eines `LayoutContainer` („ibwLyricsScrollbar“, `laRight`, `SizeMinimal` 16,0), der die `ScrollBar` enthält, und an `Action` der `ScrollBar` selbst. Regel (Vorschlag, [UNBESTÄTIGT]): `LayoutScrollView.ScrollBarVert` liefert für `Visibility` „sichtbar“ genau dann, wenn der Inhalt höher als die Ansicht ist; für `Action` Lage/Seitengröße wie bei der Playlist-Bildlaufleiste. Ohne Liedtext → Container unsichtbar (und der Inhalt nimmt die Breite ein). Bitte so umsetzen; Testskin um diesen Aufbau erweitern. |

Geprüft nach dem Zusammenführen (e41f967): make ci grün (652 Tests); in skin-render ist die
Bildlaufleiste der Infobox noch sichtbar (wegen 212).

## Rückfragen zu V5 „Einstellungen und Mehrsprachigkeit“ (2026-12-22, Branch t04-v5; JamPlayer-Festlegung, Antwort 212)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 213 | 2026-12-22 | Auftrag V5 Punkt 1 | **Ort der Einstellungen:** Neue Datei `settings.json` **neben der Sitzungsdatei** (Standard `$XDG_CONFIG_HOME/jamplayer/settings.json`, sonst `~/.config/jamplayer/`; mit `--session DATEI` im selben Ordner, mit `--no-session` keine). Darin stehen nur Vorlieben, die nicht zum Wiedergabestand gehören: `language` (fehlt = aus `LANG`), `output_device` (fehlt = Standardgerät; gilt beim nächsten Start, `--device` hat Vorrang – das laufende Gerät lässt sich in jam-audio nicht wechseln), `volume_step` (1/2/5/10/20 %, Vorgabe 2; gilt für +/−, Skin-Aktionen, Mausrad am Symbol und globale Kürzel), `always_on_top`, `shortcuts` (nur Abweichungen). Was schon in der Sitzung stand, bleibt dort (Skin, ReplayGain/Überblendung/Pause zwischen Titeln als `playback`, Schnellinfo, Schließen in den Infobereich). **Begründung:** die Sitzung wird beim Beenden aus dem Laufzeitzustand neu geschrieben und ist an eine Playlist gebunden; Vorlieben sollen auch ohne Sitzung, bei `--session` mit Testdateien und nach einem Absturz gelten, deshalb wird `settings.json` **sofort** nach jeder Änderung geschrieben (Zwischendatei, umbenennen) und beim Beenden noch einmal. Fehlende Felder bekommen ihre Vorgabe, unbekannte werden überlesen. Dialog: eigenes Fenster 580 × 450 im Stil der Dateiinfo (Farben der Skin-Gruppe `menu` mit Kontrastregel 201), Seiten links (Wiedergabe, Oberfläche, Tastenkürzel, Über), Auswahl mit ‹ › bzw. Klick/Mausrad, Änderungen gelten sofort, „Schließen“/Escape schließt; ↑/↓ wechseln die Seite. Öffnen über Hauptmenü „Einstellungen …“ (unter „Über JamPlayer“) und Strg+P. Ohne Sitzung sind ReplayGain und Übergänge ausgegraut. Einverstanden? | So umgesetzt (`jam-session` `settings.rs`, `apps/jamplayer/src/settingswin.rs`, `settingsctl.rs`). |
| 214 | 2026-12-22 | Auftrag V5 Punkt 2 | **Sprachdateien:** eigenes Textformat `apps/jamplayer/lang/de.lang` und `en.lang` (je Zeile `schlüssel = Text`, `#` Kommentar, `\n` Zeilenumbruch, `{name}` Platzhalter), im Programm eingebettet (keine neue Abhängigkeit, keine Dateien zur Laufzeit); die Hilfe (`--help`) als eigene Dateien `lang/help.de.txt`/`help.en.txt`. Fehlt ein Schlüssel, gilt Deutsch, fehlt er auch dort, der Schlüssel selbst. Vorgabe: erster nicht leerer Wert aus `LC_ALL`, `LC_MESSAGES`, `LANG`; beginnt er mit `en`, Englisch, sonst Deutsch (auch bei `C`, `fr_FR` …). Die Wahl im Dialog gilt sofort für Menüs, Dialoge, Fenstertitel neuer Fenster, Infobereich und wird gespeichert; die Beschreibungen der globalen Kürzel gehen beim Anmelden bzw. erneuten Anmelden an das Portal. Tests: gleiche Schlüssel und Platzhalter in beiden Sprachen, kein leerer Text, jeder im Quelltext benutzte Schlüssel vorhanden, gleiche Optionen in beiden Hilfen. Einverstanden? | So umgesetzt (`apps/jamplayer/src/i18n.rs`). |
| 215 | 2026-12-22 | Auftrag V5 Punkt 1 (Tastenkürzel) | **Belegbare lokale Kürzel:** 13 Aktionen mit den bisherigen Vorgaben (Rückfrage 167 und V4) plus „Einstellungen“ = Strg+P: Abspielen/Pause (Leertaste), Nächster/Vorheriger Titel (Strg+→/←), Vor-/Zurückspulen (→/←), Lauter/Leiser (+/−), Dateien/Ordner hinzufügen (Einfg/Strg+Einfg), Dateiordner öffnen (Alt+O), Dateiinfo (F4), Schnellsuche (Strg+F), Einstellungen (Strg+P). Belegen: Klick auf die Taste der Aktion, dann die neue Taste drücken; Escape bricht ab, Rücktaste entfernt die Taste. **Konflikte:** eine Taste, die schon eine andere Aktion hat, oder eine feste Taste (↑/↓, Bild↑/↓, Pos1/Ende, Eingabe, Entf, Strg+A, Escape, Tab, Rücktaste – Playlist und Dialoge) wird abgelehnt, die Fußleiste nennt die Aktion bzw. „fest vergeben“; nichts ändert sich. „Vorgaben wiederherstellen“ setzt alle zurück. Bei Zeichen zählt Umschalt nicht („+“). Die Menüs zeigen die aktuelle Taste. Belegbar sind nur die Tasten, die die Fensterschicht meldet (Pfeile, Bild↑/↓, Pos1/Ende, Eingabe, Entf, Einfg, F4, Rücktaste, Tab, Escape, Zeichen) – keine weiteren Funktionstasten. Globale Kürzel: Hinweis, dass die Arbeitsumgebung die Tasten festlegt, und Knopf „Globale Kürzel neu zuordnen …“, der eine neue Portal-Sitzung mit `BindShortcuts` anlegt (die Arbeitsumgebung zeigt dann ihren Dialog); ohne Portal Meldung. Einverstanden? | So umgesetzt (`apps/jamplayer/src/keys.rs`). |
| 216 | 2026-12-22 | Auftrag V5 Punkt 2, Antwort 212 | **Umfang und Abweichungen:** (a) Übersetzt sind Skin-Oberfläche (Menüs, Dateiinfo, Einstellungen, Fenstertitel, Meldungsfenster, Dateiauswahl-Titel), Infobereich, globale Kürzel, Terminal-Oberfläche, Hilfe, Start- und Skin-Fehlermeldungen. **Deutsch bleiben** vorerst: der Zeilenmodus (`--line`), Fehlermeldungen einzelner Optionen beim Aufruf, die Listen von `--list-devices`/`--list-presets` und Hinweise, die nur mit `JAMPLAYER_DEBUG` erscheinen (Fehlersuche). Soll das auch übersetzt werden? (b) Zu 212: `LayoutScrollView.ScrollBarVert` liefert für `Visibility` und `Action` nur „Inhalt höher als die Ansicht“ (1/0); Inhaltshöhe = unterster sichtbarer Kindrand bzw. Textzeilen × Zeilenhöhe der Kinder mit Text. **Blättern** im `LayoutScrollView` (Lage/Seitengröße für die Leiste, Mausrad) gibt es noch nicht; die Leiste zeigt sich nur. `ScrollBarHorz` liefert 0. Reicht das für jetzt? | So umgesetzt; Testskin: Infobox mit `IBLyricsBox` (Container `laTop`) aus `IBLyricsBar` (`laRight`, 10 px, Cyan) und `IBLyricsArea` (`LayoutScrollView`). |

### Antwort des Spec-Teams zu 213–216 (2026-12-22)

| # | Antwort |
|---|---|
| 213 | Einverstanden (settings.json neben session.json). |
| 214 | Einverstanden. |
| 215 | Einverstanden. |
| 216 | Zeilenmodus und Meldungen zu Kommandozeilenoptionen bitte in V7 mit übersetzen; Debug-Meldungen und `--list-*`-Ausgaben dürfen deutsch bleiben. Bildlauf im `LayoutScrollView` (Lage/Seitengröße) als offener Punkt in FEATURES. |

Geprüft nach dem Zusammenführen (d709790): make ci grün (671 Tests). Sichtprüfung mit Pandemic
unter Xvfb: Strg+P öffnet „Einstellungen“ in den dunklen Skin-Farben, gut lesbar; Infobox-
Ruhebild ohne Bildlaufleiste (wie AIMP).

## Rückfragen zu V6 „Wayland-Verbesserungen“ (2026-12-22, Branch t04-v6; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 217 | 2026-12-22 | Auftrag V6 Punkt 1–4, PLAN §3, Rückfragen 165/204 | **Popups unter Wayland – Prüfung und Wahl.** (a) **winit 0.30** (bisher): kein `xdg_popup`; `WindowExtWayland` gibt nur den `xdg_toplevel` heraus, nicht die `xdg_surface`, die ein Popup als Elternteil braucht. (b) **smithay-client-toolkit neben winit 0.30:** nicht vertretbar – ohne die `xdg_surface` des Hauptfensters ginge es nur mit einer gepatchten winit-Kopie, `unsafe` (`Backend::from_foreign_display` auf winits Verbindung), eigener Ereigniswarteschlange, eigener Eingabe und eigenen softbuffer-Flächen für die Popups; hoher Wartungsaufwand. (c) **winit 0.31.0-beta.5** (neueste Fassung auf crates.io): `WindowType::Popup` mit `WindowPositioner` (Anker-Rechteck, Anker, Schwerkraft, Versatz, `constraint_adjustment`) ist unter Wayland ein echtes `xdg_popup` über sctk 0.21 (`set_reactive`), mit Grab (Tastatur und Klick außerhalb), wenn das Fenster aktiv erzeugt wird; Elternteil darf auch ein Popup sein (Untermenüs). Kosten: Vorabversion, alle winit-Teile genau gepinnt (`=0.31.0-beta.5`); MSRV 1.85 → 1.88; Umbau der Fensterschicht (`Box<dyn Window>`, `surface_size`, `Pointer*`-Ereignisse, `can_create_surfaces`, Dateien ziehen über die Datenübergabe mit `text/uri-list`); **ein** `unsafe`-Aufruf (`WindowAttributes::with_parent_window` ist `unsafe fn`), abgegrenzt im Modul `jam-render/src/wl_parent.rs` mit Begründung, das Crate von `forbid` auf `deny(unsafe_code)`. Unter X11 meldet `WindowType::Popup` einen Fehler: dort bleibt alles wie bisher (`override_redirect`, eigene Lagen). **Gewählt: (c)**; die Ersatzlösung (Menüs im Elternfenster zeichnen) entfällt. (d) **Umsetzung:** Menüs sind unter Wayland `xdg_popup` mit Grab: das erste am Fenster, aus dem es kam (Haupt-, Equalizer- oder Playlist-Fenster), am Mauspunkt bzw. an der Unterkante des Knopfs (Anker unten links, Schwerkraft rechts unten); Untermenüs am Elternmenü, Anker-Rechteck = Eintrag, innen um den Rahmen (2 px) verkleinert, Anker oben rechts – rechts daneben ergibt das genau die Lage nach §3, umgeklappt links mit 2 px Überdeckung. Immer `flip_x|flip_y|slide_x|slide_y`. Klick außerhalb (`popup_done`) schließt alle Menüs. Die **Schnellinfo** ist unter Wayland wieder an: `xdg_popup` ohne Grab am Fenster der Playlist, Anker-Rechteck ± `QFI_OFFSET` um die Maus, Anker/Schwerkraft rechts unten (rechts unterhalb der Maus, sonst links/oberhalb). Unter Wayland meldet die Fensterschicht Ursprung (0, 0) und einen unbegrenzten Bildschirm, damit der Inhalt nichts selbst verschiebt; Umklappen/Verschieben macht der Compositor. Testzugang `JAMPLAYER_TEST_MENU=x,y` (Kontextmenü an (x, y) des Hauptfensters nach dem ersten Bild). **Beobachtung:** weston 10 (headless) setzt `constraint_adjustment` nicht um – ein Menü über den unteren Rand wird dort abgeschnitten; der Test prüft deshalb Lage im Bildschirmfoto und die Positioner-Anfragen. Abweichungen: Knöpfe melden nur ihre linke untere Ecke, umgeklappt kann ein Menü den Knopf überdecken; Tray-Steuerung bleibt ein gewöhnliches Fenster (kein Elternfenster). Einverstanden? Wechsel auf winit 0.31.0 stabil, sobald erschienen. | So umgesetzt (`jam-render` `window.rs`, `wl_parent.rs`; `menus.rs`, `formwins.rs`; Test `wayland_menu_is_popup_at_anchor`). |

### Antwort des Spec-Teams zu 217 (2026-12-22)
Einverstanden mit winit `=0.31.0-beta.5` (exakt gepinnt), MSRV 1.88 und dem einen begründeten
`unsafe` in `jam-render/src/wl_parent.rs` (FFI-Ausnahme nach CLAUDE.md). Bitte als Risiko in
PLAN §5 führen: Wechsel auf 0.31.0 nach Erscheinen; bis dahin keine weiteren Beta-Abhängigkeiten.
Drag & Drop von Dateien wird beim Test der 0.4.0 von Hand geprüft (README-Checkliste).

Geprüft nach dem Zusammenführen (1305221): make ci grün (675 Tests), darunter der Wayland-Test
der durchsichtigen Ecke (softbuffer-Patch wirkt weiter).

## Rückfragen zu V7 „Freigabe 0.4.0“ (2026-12-22, Branch t04-v7; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 218 | 2026-12-22 | Auftrag V7 Punkt 2, Antwort 216 | **Umfang der Übersetzung (Zeilenmodus, Optionen):** Übersetzt sind alle Meldungen zu Kommandozeilenoptionen (unbekannte Option mit Vorschlag, fehlender oder falscher Wert, unbekannter Modus/Effekt/Kodierung) und alle Ausgaben des Zeilenmodus `--line` und von `--render` (Ausgabegerät, Titelzeile, Playlist mit Summenzeile, Wiederholen/Zufall/Anhalten/Lesezeichen, Zeitzeile mit Lautstärke und Pause, Hinweise `j NUMMER`/`s SEKUNDEN`, Sitzung gespeichert/fortgesetzt, Fehler). Die Befehlstasten des Zeilenmodus (q, p, n, b, j, s, +, −, l, r, z, k, m) bleiben gleich. Wiederholen heißt jetzt „aus/Titel/Playlist“ bzw. „off/track/playlist“ (vorher die Rust-Namen `Off/Track/Playlist`). Der Name der Playlist, die `--line`/`--render` anlegen, folgt der Sprache („Standard“/„Default“); er landet so in der Sitzung. Deutsch bleiben nach Antwort 216 `--list-devices`/`--list-presets` und Hinweise mit `JAMPLAYER_DEBUG`. Einverstanden? | So umgesetzt (`main.rs`, Schlüssel `cli.*`, `line.*`). |

### Antwort des Spec-Teams zu 218 (2026-12-22)
Einverstanden. Geprüft nach dem Zusammenführen (e46b754): make ci grün (677 Tests), make dist
baut die 0.4.0-Pakete, `--version` meldet 0.4.0. Wartet auf Freigabe durch den Projektinhaber.

## Rückfragen zu W1 „Bibliothek-Kern“ (2026-12-22, Branch t05-w1; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 219 | 2026-12-22 | Auftrag W1 Punkt 1, PLAN §3 („Datenbank: redb“) | **Datenbank der Bibliothek.** Geprüft: (a) **SQLite** (`rusqlite` mit `bundled`): C-Code im Baum, kein Grund dafür, solange es keine Abfragesprache für Nutzer gibt. (b) **`redb`** (reines Rust, MIT/Apache): Schlüssel-Wert-Tabellen mit Transaktionen; Suche, Gruppen und Sortierung müssten wir trotzdem selbst über alle Einträge rechnen (keine Indizes für Teilwörter ohne Groß-/Kleinschreibung), Werte wären ohnehin serialisierte Strukturen; neue Abhängigkeit, Binärformat. (c) **Eigene Datei** (gewählt): alle Titel im Speicher mit vorberechneten kleingeschriebenen Schlüsseln, gespeichert als **eine JSON-Datei** `{"format": "jamplayer-library", "version": 1, "next_id", "tracks", "orphans"}` über `serde_json` (schon im Baum), geschrieben über Zwischendatei + `fsync` + Umbenennen (nie halb geschrieben). Gespeichert wird nach jedem Einlesen bzw. jeder Änderung durch die Überwachung, Statistik/Bewertungen höchstens alle 10 s und beim Beenden. Messung im Testbau (ohne Optimierung) mit 10 000 erzeugten Einträgen: jede Abfrage 0,3–8 ms (Suche, Gruppen, Filter, Sortierung), Datei rund 3 MB, Speichern + Laden rund 0,6 s (im Release-Bau ein Bruchteil). **Schema/Migration:** Version 1; Schritt k hebt Version k + 1 auf k + 2 (`MIGRATIONS`), eine ältere Datei wird beim Laden angehoben und als `library.json.v<N>.bak` aufbewahrt; eine **neuere** Version (oder eine unlesbare Datei) wird nicht überschrieben – die Bibliothek bleibt für den Lauf leer, Meldung auf stderr. **Ort:** zur Standard-Sitzung `$XDG_DATA_HOME/jamplayer/library/library.json` (sonst `~/.local/share/…`); mit `--session DATEI` daneben im Ordner `library/` (Tests bleiben so unter sich); mit `--no-session` keine Bibliothek. **Musikordner** stehen in `settings.json` (`library_folders`, als Text; Ordner ohne UTF-8-Namen lehnt der Dialog ab). Einverstanden? Bei sehr großen Sammlungen (≫ 100 000 Titel) wäre ein Wechsel auf ein inkrementelles Format nötig; die Schnittstelle (`Library`, `LibraryService`) bliebe gleich. | So umgesetzt (`jam-library` `db.rs`, `service.rs`). |
| 220 | 2026-12-22 | Auftrag W1 Punkt 2 und 4 | **Erkennen von Umbenennen/Verschieben (Fallback-Kennung).** Jeder Titel hat eine **Kennung des Inhalts**: FNV-1a über Größe, die ersten und die letzten 64 KiB der Datei (schnell, ohne die ganze Datei zu lesen). Verschwindet eine Datei (Einlesen oder Überwachung), bleibt ihre Statistik (Wiedergaben, zuletzt gespielt, hinzugefügt am, Bewertung) **90 Tage** als „verwaist“ mit dieser Kennung erhalten. Taucht eine Datei mit gleicher Kennung und Größe auf – umbenannt, verschoben, in einen anderen Musikordner, Ordner wieder aufgenommen –, übernimmt sie die Statistik. Die Überwachung arbeitet Löschungen vor Neuem ab, damit das auch innerhalb eines Schubs greift. Nicht erkannt wird Umbenennen **und** gleichzeitiges Ändern des Inhalts (dann neuer Eintrag); Tags ändern am selben Ort ist kein Problem (Pfad bleibt). Bei zwei gleichen Dateien bekommt die zuerst gefundene die Statistik. „Hinzugefügt am“ bleibt beim Umbenennen erhalten (sonst erschiene die Datei in „zuletzt hinzugefügt“). Einverstanden? | So umgesetzt (`scan::fingerprint`, `Library::remove`/`apply_scanned`, `ORPHAN_DAYS`). |
| 221 | 2026-12-22 | Auftrag W1 Punkt 4 und 6 | **Statistik- und Bewertungsregeln.** (a) **Zählen:** eine Wiedergabe zählt, sobald die **gehörte** Zeit die Hälfte der Dauer oder 4 Minuten erreicht (das Kleinere; Dauer unbekannt: 4 min). Gehört ist nur Zeit, in der die Position mit der Uhr fortschreitet (±1 s Spielraum); Spulen nach vorn, Pause und Zurückspulen zählen nicht. Jeder Start zählt höchstens einmal (Wiederholung desselben Titels zählt neu). Gezählt wird in der Skin-Oberfläche (nicht in `--line`/TUI/`--render`). (b) Statistik und Bewertung gibt es **nur für Titel in der Bibliothek** (Dateien unter den Musikordnern); gespielte Dateien von anderswo werden nicht aufgenommen. Bewertung setzen kommt mit W3 (Klick auf `Rating`); bis dahin steht sie in `TrackData::rating` (Infobox, Schnellinfo) und in MPRIS als `xesam:userRating` (0…1). (c) **In Tags schreiben** (Einstellung „Bewertungen auch in die Dateien schreiben“, Vorgabe aus): MP3 → ID3v2-`POPM` mit der verbreiteten Kennung „Windows Media Player 9 Series“ und den Stufen 1/64/128/196/255 (0 entfernt nur diesen Rahmen), FLAC/Ogg Vorbis/Opus → `FMPS_RATING` 0.2…1.0 (0 entfernt das Feld); andere Formate (WAV, MP4 …) nicht – die Bewertung bleibt dann nur in der Bibliothek. Bewertungen aus vorhandenen Tags werden beim Einlesen (noch) **nicht** übernommen (`jam_tags::rating::read_rating` gibt es schon). Einverstanden, oder soll beim ersten Einlesen eine Bewertung aus den Tags übernommen werden? | So umgesetzt (`jam-library` `stats.rs`, `jam-tags` `rating.rs`, `libctl.rs`). |

### Antwort des Spec-Teams zu 219–221 (2026-12-22)

| # | Antwort |
|---|---|
| 219 | Für die Testversion einverstanden (eigene JSON-Datei, atomar, versioniert). Bitte als Risiko in PLAN §5: Ladezeit und Speicher bei großen Bibliotheken (≥ 100 000 Titel); messen in W7 mit synthetischen Einträgen und ggf. später auf ein Binärformat oder eine Datenbank wechseln. |
| 220 | Einverstanden. |
| 221 | Einverstanden. Vorhandene Bewertungen aus Tags (POPM/FMPS_RATING) beim **ersten** Einlesen einer Datei übernehmen, sofern in der Bibliothek noch keine Bewertung steht; danach gilt die Bibliothek. |

Geprüft nach dem Zusammenführen (ab232cd): make ci grün (695 Tests).

## Rückfragen zu W2 „Musikbibliothek im Skin“ (2026-12-22, Branch t05-w2; `skin-library.md` v0.1)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 222 | 2026-12-22 | `skin-library.md` §1 („Teiler verschiebbar [UNBESTÄTIGT]“), `skin-layout.md` §7.14 | **Teiler des `LayoutSplitView` verschieben.** §7.14 beschreibt nur die feste Lage („fixed mode“). Vorschlag: Die Teilerspur lässt sich mit der linken Taste ziehen (Greifbereich 3 px über die gezeichnete Spur hinaus, damit auch dünne Teiler zu fassen sind). Gezogen wird die Größe des Nicht-Client-Kinds (bei `laLeft`/`laRight` die Breite, bei `laTop`/`laBottom` die Höhe), begrenzt auf 0 … verfügbarer Platz − Spur; `SizeMinimal`/`SizeMaximal` des Kinds wirken dabei nicht. Kein eigener Mauszeiger. Gespeichert wird die Größe des ersten Teilers des Formulars in der Sitzung (`windows.library_split`, Pixel) und beim Öffnen bzw. nach einem Skinwechsel wieder gesetzt. `skin-render` (Ruhezustand) bleibt unverändert. Einverstanden? Gilt das auch für Teiler im Hauptfenster (Bliss 4K `mwDockSites`)? | So umgesetzt (`Form::splitter_at`/`split_size`/`set_split_size`, `mlwin.rs`); nur im Bibliotheksfenster bedient. |
| 223 | 2026-12-22 | `skin-library.md` §2, `skin-list-controls.md` §3.1–§3.4 | **Darstellung mit Inhalt (bis zur Beobachtung).** (a) **Tabelle:** je Zeile die Zellen der Spalten nach §3.2 (`#` = Titelnummer, `File Name`, `Title` (sonst Dateiname ohne Endung), `Album`, `Artist`, `Genre`, `Year` (vier Ziffern), `Labels` leer, `Duration` `m:ss` bzw. `h:mm:ss`, `Rating` und `User Rating` beide die Bewertung der Bibliothek als ★★★☆☆, `Last playback` `JJJJ-MM-TT hh:mm` in UTC); Schrift `Font`, links/rechts eingerückt um `RowContentOffsets`, gekürzt wie die Kopfzeile; Sortierung Album-Interpret, Album, Titelnummer, Pfad. (b) **Auswahl:** Fläche in der Schriftfarbe mit Deckkraft 0x50, Fokus als 1-px-Rahmen mit Deckkraft 0xA0 (keine Skin-Eigenschaft bekannt). (c) **Baum:** Knoten unter dem Alphabet-Index, je Ebene 12 px eingerückt; leere Gruppe „(unbekannt)“; „*“ = alle, ausgewählt Einzelbild 2 und `AlphabeticIndexCellFontSelected`, sonst Einzelbild 0 und `AlphabeticIndexCellFont` [UNBESTÄTIGT: Einzelbild des nicht gewählten Index]. Weitere Index-Zellen (Buchstaben) zeigt JamPlayer nicht. (d) **Bildlauf:** keine senkrechte Leiste; Mausrad 3 Zeilen, Umschalt+Mausrad waagerecht 40 px; der Schieber der waagerechten Leiste folgt dem Bildlauf. (e) **`MLTable.GroupMode`** = Index der Gruppierungsvorlage (0 Keine, 1 Interpret, 2 Interpret/Album, 3 Album, 4 Genre, 5 Jahr, 6 Ordner); die Abbildung 0/1/2 des Vorbilds ist offen (§3.4). (f) Die Schnellsuche filtert nur die Tabelle, nicht den Baum. Einverstanden? | So umgesetzt (`lists.rs` `ml_table_rows`/`ml_tree_rows`, `mlwin.rs`). |
| 224 | 2026-12-22 | `skin-library.md` §2–§3, `skin-data-providers-katalog.md` (`acML…`) | **Bedienung im Einzelnen.** (a) **Datenquellen:** Registerkarten „Lokale Dateien“ (jam-library) und „Lesezeichen“ (Lesezeichen der Sitzung: Name als Titel, übrige Spalten aus der Bibliothek, kein Baum) per Klick. (b) **Klick/Strg/Umschalt** wählen wie in der Playlist; Doppelklick bzw. Eingabe hängt die Auswahl an die aktive Playlist an und spielt den ersten neuen Eintrag. (c) **Ziehen** von Zeilen bzw. eines Baumknotens (alle seine Titel) auf die Playlist des Haupt- oder des abgelösten Playlist-Fensters fügt an der Ablagestelle ein (obere/untere Hälfte eines Eintrags, Gruppenkopf → vor die Gruppe, freie Fläche → ans Ende); nur unter X11 (Fensterlagen nötig), unter Wayland ohne Wirkung. (d) **Kontextmenü:** Abspielen, Zur Playlist hinzufügen, Dateiinfo, Bewertung ▸ (Keine, 1–5 Sterne; in die Datei nach der Einstellung aus W1), Ordner öffnen, Ordner aufnehmen …, Aus der Bibliothek entfernen …. (e) **Entfernen** (Entf, Menü, `acMLTableDeleteSelected`; `acMLGroupingTreeDeleteSelected` = Inhalt des gewählten Knotens): Nachfrage als Menü („N Titel aus der Bibliothek entfernen? Die Dateien bleiben erhalten.“ / Entfernen / Abbrechen); die Dateien bleiben, die Bibliothek merkt sie sich als ausgeschlossen (`excluded` in `library.json`, Schema bleibt Version 1) und übergeht sie beim Einlesen, bis ihr Ordner über `acMLAddFiles` bzw. die Einstellungen erneut aufgenommen wird. `acMLTableDeleteSelectedPhysically` bietet JamPlayer nicht an. (f) **`acMLAddFiles`:** Ordnerauswahl → Musikordner der Einstellungen (wie Seite „Bibliothek“). (g) **Fenster:** Strg+M (belegbar, Seite „Tastenkürzel“), Hauptmenü „Musikbibliothek“ mit Haken, Knöpfe an `MusicLibraryFrame.Visible`; erste Lage mittig, Größe änderbar zwischen Mindest- und Höchstgröße des Formulars; Lage, Größe, offen/zu, Teiler und Gruppierung in der Sitzung; Strg+F im Fenster fokussiert das Suchfeld. Bettet das Hauptformular `MusicLibraryFrame` selbst in einen Dock-Bereich ein, gibt es kein eigenes Fenster (Menü ausgegraut); dort ist es nur gezeichnet, nicht bedienbar. Einverstanden? | So umgesetzt (`mlwin.rs`, `jam-library` `Library::exclude`/`include_under`). |

### Antwort des Spec-Teams zu 222–224 (2026-12-22)

| # | Antwort |
|---|---|
| 222 | Einverstanden; gilt für alle `LayoutSplitView` (auch im Hauptfenster) [UNBESTÄTIGT bis zur Beobachtung]. |
| 223 | Als Übergang einverstanden; Abgleich mit AIMP-Bildern mit Inhalt nach Neustart des Containers. |
| 224 | Einverstanden; Ziehen unter Wayland und Bedienung einer angedockten Bibliothek in die bekannten Grenzen aufnehmen. |

Geprüft nach dem Zusammenführen (6805d8c): make ci grün (707 Tests). Bildvergleich
`MusicLibraryFrame` Pandemic im Ruhezustand (skin-render gegen AIMP): **0,087 %** (Texte maskiert).

## Rückfragen zu W3 „Bewertungen und Cover überall“ (2026-12-22, Branch t05-w3; `skin-layout.md` v0.23 §7.20)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 225 | 2026-12-22 | Auftrag W3 Punkt 1, Antwort 221 (b) | **Bewertung von Titeln außerhalb der Musikordner („nicht indexiert“).** Bewertet man eine Datei, die nicht in der Bibliothek steht (Infobox, Schnellinfo, Tray-Steuerung, Playlist, Kontextmenü), liest JamPlayer sie ein und legt einen Eintrag mit `"unindexed": true` an (Feld nur bei wahr geschrieben, Schema bleibt Version 1, ältere Dateien lesen sich unverändert). So ein Eintrag (a) erscheint nicht in Abfragen, Gruppen, Baum und Tabelle der Musikbibliothek und zählt nicht in `len()` (Seite „Bibliothek“: Anzahl der Titel); (b) bleibt beim neuen Einlesen und beim Ändern der Musikordner erhalten, solange die Datei existiert (verschwundene fallen beim nächsten vollständigen Einlesen weg; ihre Bewertung bleibt wie bei anderen Titeln 90 Tage als verwaiste Statistik, Antwort 220); (c) wird zu einem gewöhnlichen Eintrag, sobald seine Datei in einem Musikordner gefunden wird – Bewertung und Statistik bleiben; (d) zählt Wiedergaben weiterhin nicht (Antwort 221 (b) gilt für Statistik; nur die Bewertung wird gespeichert). Eine Bewertung für eine nicht lesbare Datei (fehlt, kein Zugriff) ist ein Fehler (stderr), nichts wird gespeichert. Ohne Bibliothek (`--no-session`) gibt es keine Bewertungen. `MarkAvailable` ist deshalb für **jede** geladene Datei 1. Einverstanden, oder sollen Wiedergaben solcher Titel auch gezählt werden? | So umgesetzt (`jam-library` `Track::unindexed`, `Library::add_unindexed`, `LibraryService::set_rating`). |
| 226 | 2026-12-22 | `skin-layout.md` §7.17, Auftrag W3 Punkt 2 | **`CoverArtDisplay` mit Cover.** Gezeichnet wird: (1) das Cover, eingepasst in das Rechteck abzüglich `ContentOffsets` (l, o, r, u), Seitenverhältnis gehalten, mittig, gefiltert (verkleinern: Mittelung über die überdeckten Pixel, vergrößern: bilinear; vormultipliziert); die Ränder neben einem nicht quadratischen Cover bleiben frei (kein Platzhalter darunter); (2) bei 3 Einzelbildern darüber Einzelbild 2 (Glanz/Rahmen) wie ohne Cover. Einzelbild 1 (vermutlich Maske) und `CoverFrame`/`MaskFrame`/`MaskMode` wirken nicht. Ohne `Skin` wird nur das Cover gezeichnet. `<Quelle>.CoverArt` ist 1, wenn es ein Cover gibt. **Herkunft:** Verweis der Bibliothek (eingebettet → Tag lesen, Ordnerbild → Datei; „keins“ → nur das Ordnerbild prüfen), sonst direkt (Tag, dann Ordnerbild `cover`/`folder`/`front`/`album`). **Zwischenspeicher:** im Speicher je Titeldatei (gültig, solange Größe und Änderungszeit gleich sind), zuletzt benutzte zuerst, höchstens 48 MiB bzw. 512 Einträge; Cover über 600 px Kantenlänge werden beim Laden verkleinert; auf der Platte als PNG unter `$XDG_CACHE_HOME/jamplayer/covers/<FNV-1a von Pfad, Größe, Zeit>.png` (zu einer eigenen Sitzungsdatei daneben unter `covers/`, ohne Sitzung keiner), höchstens 2000 Dateien (die ältesten fallen beim Start weg). `mpris:artUrl` = `file://`-URL dieser Datei (ohne Plattenspeicher wie bisher das Ordnerbild). Die Dateiinfo nutzt dieselbe Filterung. Einverstanden? Bild mit Cover zum Abgleich erbeten (Obsidian AIO, Pandemic `QFICover`). | So umgesetzt (`jam-render` `scale.rs`, `Form::render_cover`, `apps/jamplayer/src/covers.rs`). |
| 227 | 2026-12-22 | `skin-layout.md` v0.23 §7.20, `skin-list-controls.md` §3.6 | **Bedienung der Bewertung im Einzelnen.** (a) `Rating`: Vorschau nur bei `MarkAvailable`; Maus über Stern k zeigt k Sterne (Einzelbild 3, ohne viertes Einzelbild 1), die übrigen Einzelbild 2; gesetzt wird beim **Loslassen** über demselben Element (Druck und Loslassen wie bei Knöpfen), Klick auf den Stern des aktuellen Werts setzt 0; kein Ziehen über die Sterne. Mit 1 bzw. 2 Einzelbildern wird auf das letzte begrenzt. (b) **Playlist** (`ItemMarks`): Einzelbild 0 = nicht gesetzt, Einzelbild 1 (falls vorhanden) = gesetzt [UNBESTÄTIGT]; Klick auf das k-te Bild setzt k (bzw. 0 beim aktuellen Wert) ohne die Auswahl zu ändern; keine Vorschau. (c) **Kontextmenü** der Playlist: „Bewertung ▸“ (Keine, 1–5 Sterne) für die ausgewählten Einträge, sonst den fokussierten; Radiopunkt am Wert des ersten; ausgegraut ohne Bibliothek. In der Musikbibliothek wie bisher (W2). Die Spalten `Rating`/`User Rating` der Tabelle zeigen den Wert, ein Klick in die Spalte setzt ihn **nicht** (nur Kontextmenü). (d) Schreiben in die Datei nach der Einstellung aus W1; MPRIS `xesam:userRating` folgt beim nächsten Abgleich (Takt). Einverstanden? | So umgesetzt (`form/input.rs` `click_rating`/`click_playlist_mark`, `playlist.rs`, `libctl.rs` `rate_paths`/`rating_items`). |

### Antwort des Spec-Teams zu 225–227 (2026-12-22)

| # | Antwort |
|---|---|
| 225 | Einverstanden; Wiedergaben „nicht indexierter“ Einträge **nicht** zählen (wie umgesetzt). |
| 226 | Einverstanden; Vergleich mit AIMP-Bild mit Cover nach Neustart des Containers. |
| 227 | Einverstanden. Bewerten per Klick in den Tabellenspalten der Bibliothek bitte in W4 nachziehen. |

Geprüft nach dem Zusammenführen (e4f76a6): make ci grün (720 Tests).

## Rückfragen zu W4 „Bildlauf in Textbereichen“ (2026-12-22, Branch t05-w4; Regeln aus `skin-list-controls.md` §3.7 und `skin-layout.md` §7.13 übertragen)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 228 | 2026-12-22 | `skin-layout.md` §7.13, `skin-list-controls.md` §3.7, Antwort 212 | **Bedienung eines `LayoutScrollView` (Vorschlag).** (a) **Inhalt:** die sichtbaren Nachkommen; ein Text ist so hoch wie seine Zeilen (Zeilenumbrüche × Zeilenhöhe der Schrift), mindestens so hoch wie sein Rechteck, und wird **je Zeile untereinander** gesetzt (Ausrichtung waagerecht wie eingestellt, je Zeile senkrecht in der Zeilenhöhe); leere Zeilen und Zeilen außerhalb der Ansicht entfallen; kein Umbruch langer Zeilen, daher `ScrollBarHorz` = 0 und kein waagerechter Bildlauf. Die Ansicht beschneidet ihren Inhalt immer (auch ohne `ClipChildren`). (b) **`ScrollBarVert`:** `Visibility` 1, wenn der Inhalt höher als die Ansicht ist; an `Action` zeigt die Leiste Lage und Seitengröße wie bei der Playlist: Schieber Bahn · Seite / Inhalt lang (mindestens ein Einzelbild von `SkinThumb`), Lage anteilig; Seite = Höhe der Ansicht. (c) **Mausrad** über der Ansicht (auch über freien Stellen) und über ihrer Leiste: 3 Zeilen je Raste (Zeilenhöhe der größten Schrift darin, ohne Text 16 px), pixelgenau, nicht auf Zeilen ausgerichtet; begrenzt auf 0 … Inhalt − Seite. (d) **Leiste:** Pfeil eine Zeile; Klick in die Bahn über/unter dem Schieber eine Seite in diese Richtung (kein Wiederholen beim Halten); Ziehen des Schiebers mit festem Griffpunkt, Lage anteilig. Die Playlist-Leiste bleibt nach Rückfrage 158 (Klick in die Bahn setzt die Schiebermitte unter die Maus) – sollen beide gleich bedient werden? (e) **Tasten:** Ein Klick in die Ansicht oder auf ihre Leiste gibt ihr den Tastaturfokus (bis zum Klick anderswohin oder Fokusverlust des Fensters); dann ↑/↓ eine Zeile, Bild ↑/↓ eine Seite, Pos1/Ende an Anfang/Ende; andere Tasten wirken dort nicht (auch nicht auf die Playlist). Die Infobox nimmt Tasten nur an, solange ihr Liedtext den Fokus hat. (f) Ändert sich der Text der Ansicht (anderer Titel), beginnt sie wieder oben; sonst bleibt die Lage (auch bei Größenänderung, begrenzt). Einverstanden? | So umgesetzt (`form/scroll.rs`, `form/input.rs`, `formwins.rs` `forms_key`). |
| 229 | 2026-12-22 | Auftrag W4 Punkt 2 (eigene Dateiinfo, `ui-dialogs.md`) | **Liedtext in der Dateiinfo.** Die Karte „Liedtext“ ist ein Eingabefeld von JamPlayer (kein Skin-Element). Vorschlag: rechts im Feld eine schlichte Leiste (8 px, Farben der Dateiinfo: Bahn Hintergrund, Schieber gedämpfte Schrift, Schieber mindestens 12 px), nur wenn der Text nicht passt; Rad 3 Zeilen; Klick in die Bahn eine Seite; Schieber ziehen; Bild ↑/↓ bewegt Schreibmarke und Ansicht um eine Seite. Bildlauf zeilenweise (erste sichtbare Zeile). Rad und Leiste blättern frei; die Ansicht springt erst wieder zur Schreibmarke, wenn diese sich bewegt oder eine Taste gedrückt wird. Keine Pfeilknöpfe. Einverstanden? | So umgesetzt (`infowin.rs` `lyrics_bar`/`lyrics_scroll_to`). |
| 230 | 2026-12-22 | Auftrag W4 Punkt 2 (zeitgestempelte Liedtexte) | **LRC/SYLT: nicht umgesetzt.** Hervorheben der aktuellen Zeile braucht je Zeile eine eigene Farbe (die Skin-Schrift kennt keine Hervorhebungsfarbe für Liedtexte) und Zeitmarken, die heute nicht gelesen werden (SYLT ist binär, LRC steht als Text mit `[mm:ss.xx]` im USLT/Lyrics-Feld). Das ist nicht „einfach“. Vorschlag für einen späteren Schritt: (a) `jam-tags` liest SYLT (ID3v2) und erkennt LRC-Zeitmarken in USLT/`LYRICS`; die Anzeige zeigt den Text **ohne** Zeitmarken. (b) Aktuelle Zeile: Schriftfarbe mit voller Deckkraft, übrige Zeilen mit Deckkraft 0x80 [Vorschlag, keine Skin-Angabe bekannt]; Mitscrollen so, dass die aktuelle Zeile im oberen Drittel steht, außer der Benutzer hat in den letzten 5 s selbst geblättert. (c) In der Dateiinfo bleibt der Text samt Zeitmarken editierbar. Bis dahin erscheinen LRC-Zeitmarken unverändert im Text. Wann und ob? Gibt es Beobachtungen am Vorbild (Infobox mit LRC)? | Nicht umgesetzt; LRC-Text wird wie gewöhnlicher Text gezeigt. |
| 231 | 2026-12-22 | Antwort 227, `skin-list-controls.md` §3.2 | **Bewertung per Klick in der Bibliothekstabelle.** Die Spalten `Rating` und `User Rating` zeigen dieselbe Bewertung (Antwort 223) und nehmen beide den Klick an: Stern k liegt ab `RowContentOffsets` links, je Stern so breit wie „★“ in der Zeilenschrift; eine leere Zelle (Bewertung 0) nimmt die Klicks an denselben Stellen an. Der Klick setzt k (bzw. 0 beim Stern des aktuellen Werts, wie `Rating`), gilt nur für die angeklickte Zeile (nicht für die übrige Auswahl), wählt sie aus und setzt beim Druck (nicht beim Loslassen, wie die übrigen Klicks der Tabelle); keine Vorschau beim Überfahren. Klicks rechts neben dem fünften Stern wählen wie bisher nur die Zeile. Einverstanden? | So umgesetzt (`Form::library_rating_at`, `mlwin.rs` `ml_list_press`). |

### Antwort des Spec-Teams zu 228–231 (2026-12-22)

| # | Antwort |
|---|---|
| 228 | Einverstanden. Beide Bedienweisen vorerst wie umgesetzt lassen; Angleichung nach Beobachtung in AIMP (nach Container-Neustart). |
| 229 | Einverstanden. |
| 230 | Zurückstellen einverstanden. Bitte in W5 mindestens die LRC-Zeitmarken (`[mm:ss.xx]`, `[ar:…]` usw.) in der Anzeige ausblenden. |
| 231 | Einverstanden. |

Geprüft nach dem Zusammenführen (aba282a): make ci grün (730 Tests).

## Rückfragen zu W5 „Intelligente Playlists“ (2026-12-22, Branch t05-w5; JamPlayer-Festlegung ohne Vorbild in der Spec)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 232 | 2026-12-22 | Auftrag W5 Punkt 6 | **Speicherort.** Die Definitionen (Name, Regeln, Verknüpfung, Sortierung, Begrenzung, Startwert der Zufallsreihenfolge, ausgeblendete Titel) stehen in einer eigenen Datei `smart-playlists.json` neben `library.json` (`{"version":1,"playlists":[…]}`, atomar geschrieben, Kennungen 1, 2, …). Die Sitzung speichert die Playlist wie jede andere (Name, Einträge, gesperrt) und dazu nur die Kennung `"smart": n` (Feld fehlt bei gewöhnlichen Playlists; ältere Sitzungen lesen sich unverändert). Ohne Bibliothek (`--no-session`) gibt es keine intelligenten Playlists. Ist die Datei nicht lesbar, bleibt sie unangetastet und die Playlists gesperrt; fehlt nur die Definition einer Playlist, wird sie wieder eine gewöhnliche Playlist. Einverstanden, oder sollen die Definitionen in die Sitzung? | So umgesetzt (`jam-library` `smart.rs` `SmartStore`, `jam-session` `PlaylistState::smart`). |
| 233 | 2026-12-22 | Auftrag W5 Punkt 4 | **Einträge einer intelligenten Playlist.** Die Playlist ist gesperrt (wie `locked`): Hinzufügen, Verschieben (Ziehen), Sortieren, Doppelte/Fehlende entfernen sind nicht möglich (Meldung auf stderr). **Entf blendet aus**: die Pfade kommen in die Liste `hidden` der Definition und fehlen bei jedem Abgleich; das Kontextmenü der Registerkarte bietet „Ausgeblendete wieder zeigen (N)“ (alle auf einmal). Wiedergabe, Bewerten, Dateiinfo usw. wirken wie gewohnt. „Bearbeiten …“ ist auch über die Registerkarte erreichbar; Löschen einer intelligenten Playlist gibt es (wie für andere Playlists) noch nicht. Einverstanden? | So umgesetzt (`smartctl.rs` `smart_hide`, `tab_menu`). |
| 234 | 2026-12-22 | Auftrag W5 Punkte 2, 3, 5 | **Regeln und Dialog.** Felder: Interpret, Album, Genre, Format, Ordner (Text: „enthält“, „ist“, ohne Groß-/Kleinschreibung); Jahr, Bewertung, Wiedergaben, Dauer (Zahl: „ist“, „größer als“, „kleiner als“; Dauer in Sekunden oder `m:ss`/`h:mm:ss`); zuletzt gespielt, hinzugefügt (Zeit: „in den letzten N Tagen“, „nicht in den letzten N Tagen“ – auch nie gespielt –, „nach dem“/„vor dem“/„ist“ mit Datum `JJJJ-MM-TT`, Tag in UTC). Ein nicht lesbarer Wert trifft nie zu; ohne Regeln gelten alle Titel. „Nicht indexierte“ Einträge (W3) zählen nie. Sortierung: Interpret, Album, Titel, Jahr, Bewertung, Wiedergaben, zuletzt gespielt, hinzugefügt, Dauer (je auf-/absteigend) oder zufällig (fester Startwert je Playlist, damit die Reihenfolge beim Abgleich nicht springt). Begrenzung: keine, Anzahl, Minuten (die ersten Titel, die ganz hineinpassen). Vorgaben: „5 Sterne“ (Bewertung ist 5, Interpret), „Zuletzt hinzugefügt (30 Tage)“ (hinzugefügt in den letzten 30 Tagen, neueste zuerst), „Nie gespielt“ (Wiedergaben ist 0), „Am häufigsten gespielt (50)“ (Wiedergaben > 0, absteigend, 50), „Zufällige 100“. Dialog 540×430 im Stil der Einstellungen: Name, Vorlage, Verknüpfung, bis zu 6 Regeln (Feld ‹ ›, Vergleich ‹ ›, Wert, ×), „Regel hinzufügen“, Sortierung, Begrenzung, Vorschau „N Titel“, Speichern/Abbrechen (Eingabe/Escape). Die Wahl einer Vorlage ersetzt die Regeln und – wenn leer oder ein Vorlagenname – den Namen. Registerkarte mit Zusatz „(intelligent)“ (englisch „(smart)“). Einverstanden? | So umgesetzt (`smart.rs`, `smartwin.rs`). |
| 235 | 2026-12-22 | Auftrag W5 Punkt 4 | **Aktualisieren.** Abgleich bei jeder Änderung der Bibliothek (Einlesen, Bewertung, gezählte Wiedergabe, Überwachung) und nach dem Speichern im Dialog; Einträge derselben Datei behalten ihre Kennung (Auswahl und Warteschlange bleiben gültig). Der laufende bzw. aktuelle Titel bleibt an seiner Stelle, auch wenn er nicht mehr passt, bis zum nächsten Abgleich nach einem Titelwechsel. „In den letzten N Tagen“ bezieht sich auf den Zeitpunkt des Abgleichs; ohne Änderung der Bibliothek wird nicht allein wegen der verstrichenen Zeit neu berechnet (aber bei jedem Start). Einverstanden, oder soll stündlich neu berechnet werden? | So umgesetzt (`Playlist::sync_files`, `smartctl.rs` `smart_sync`). |
| 236 | 2026-12-22 | Antwort 230, Auftrag W5 Punkt 1 | **LRC ausblenden.** Als LRC gilt ein Liedtext, wenn mindestens eine Zeile mit `[mm:ss]`, `[mm:ss.xx]` oder `[mm:ss:xx]` beginnt. Dann entfallen führende Zeitmarken (auch mehrere), Zeilen nur aus einer Kennung `[name:wert]` (`ar`, `ti`, `al`, `by`, `offset`, `#` …), Wortmarken `<mm:ss.xx>` und Leerzeilen am Anfang; andere Klammern (`[Refrain]`) bleiben. Infobox und Dateiinfo zeigen den bereinigten Text; speichert man die Dateiinfo, ohne den Liedtext zu ändern, bleibt der gespeicherte Text samt Marken erhalten. **Ändert** man ihn in der Dateiinfo, wird der angezeigte Text (ohne Marken) gespeichert. Einverstanden, oder sollen beim Bearbeiten die Marken sichtbar werden? | So umgesetzt (`jam-tags` `lrc.rs`, `infowin.rs`). |

### Antwort des Spec-Teams zu 232–236 (2026-12-22)

| # | Antwort |
|---|---|
| 232 | Einverstanden. |
| 233 | Einverstanden. |
| 234 | Einverstanden. |
| 235 | Einverstanden; zusätzlich einmal täglich (bzw. beim Öffnen der Registerkarte, wenn der letzte Stand älter als ein Tag ist) neu berechnen – in W7 mit erledigen. |
| 236 | Einverstanden. |

Geprüft nach dem Zusammenführen (7d513bd): make ci grün (747 Tests).

**W6 (winit 0.31.0):** Stand crates.io 2026-12-22: neueste Version weiterhin `0.31.0-beta.5`.
W6 entfällt für 0.5.0; Risiko bleibt in PLAN §5.

## Rückfragen zu W7 „Freigabe 0.5.0“ (2026-12-22, Branch t05-w7)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 237 | 2026-12-22 | Antwort 219, PLAN §5 R10, Auftrag W7 Punkt 3 | **Speicherbedarf großer Bibliotheken.** Messung (`make bench-library`, Release-Build, synthetische Einträge, je frischer Prozess): 100 000 Titel laden in 0,86 s (unter 2 s), belegen aber **324 MB** (Spitze beim Laden 410 MB, Datei 37,7 MB); 10 000 Titel 33 MB, 50 000 Titel 162 MB. Abfragen bleiben schnell (≤ 22 ms). Ursache: je Titel liegen alle Texte mehrfach im Speicher (Tags, kleingeschriebene Schlüssel, Suchtext, Ordner), dazu die JSON-Zeichenkette beim Laden. **Vorschlag** (stufenweise, nach 0.5.0): (1) ohne Formatwechsel: Interpret/Album/Genre/Ordner als geteilte Zeichenketten (ein Exemplar je Wert), Suchtext nicht vorrechnen, sondern die Schlüssel durchsuchen, JSON beim Laden als Strom lesen (keine ganze Datei im Speicher) – erwartet etwa halber Bedarf; (2) falls das nicht reicht: kompaktes Binärformat (z. B. `postcard`, reines Rust) bzw. eine eingebettete Datenbank (`redb`) mit Laden im Hintergrund. Welche Stufe, und ab welcher Größe? | Kein Umbau in W7; Grenze im CHANGELOG genannt. |

### Antwort des Spec-Teams zu 237 (2026-12-22)
Stufe 1 (gleiches Dateiformat, Werte nur einmal, kein vorberechneter Suchtext, Lesen als Strom)
im nächsten Meilenstein umsetzen; Ziel ≤ 150 MB bei 100 000 Titeln. Stufe 2 nur, wenn Stufe 1
das Ziel verfehlt (erneute Rückfrage). Für 0.5.0 als bekannte Grenze geführt.

Geprüft nach dem Zusammenführen (f6b9e89): make ci grün (749 Tests), make dist baut die
0.5.0-Pakete, `--version` meldet 0.5.0. Wartet auf Freigabe durch den Projektinhaber.

## Rückfragen zu X2 „Playlists verwalten“ (2026-12-22, Branch t06-x2; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 238 | 2026-12-22 | Auftrag X2 Punkt 1; Specs nennen keine Kürzel für Playlist-Verwaltung | **Tastenkürzel.** Vorschlag: Strg+N neue Playlist, F2 umbenennen, Strg+W löschen (bzw. leeren, wenn es die letzte ist), alle im Dialog „Einstellungen“ neu belegbar. Export/Import bekommen kein Kürzel (Strg+S/Strg+O frei gelassen; die Seite „Tastenkürzel“ hat nur Platz für 17 Zeilen, Zeilenhöhe dafür 20 → 18 px). Einverstanden? | So umgesetzt. |
| 239 | 2026-12-22 | Auftrag X2 Punkt 1 („Eingabedialog … oder direkt in der Registerkarte“) | **Umbenennen** über einen eigenen kleinen Dialog „Playlist umbenennen“ (Aussehen wie die Einstellungen, Name vorausgewählt, Eingabe bestätigt, Escape bricht ab, leerer Name wird abgelehnt) statt Bearbeiten in der Karte, weil Skins die Karten ohne Textfeld zeichnen. Bei intelligenten Playlists wird der Name der Definition mitgeändert. Einverstanden? | Dialog. |
| 240 | 2026-12-22 | Auftrag X2 Punkt 1 („Löschen mit Nachfrage“) | **Nachfrage als Menü**: „„Name“ mit n Einträgen löschen?“ (nicht wählbare Kopfzeile), „Löschen“, „Abbrechen“; bei der letzten Playlist entsprechend „Leeren“. Geöffnet an der Stelle des auslösenden Menüs bzw. an der Maus (Strg+W). Ein eigenes Meldungsfenster gibt es noch nicht. Leere Playlists werden ohne Nachfrage gelöscht. Einverstanden? | Menü als Nachfrage. |
| 241 | 2026-12-22 | Auftrag X2 Punkt 3/4 (`#EXTINF:sek,Interpret - Titel`) | **EXTINF-Text beim Import**: geteilt am ersten „ - “ in Interpret und Titel (nur wenn beide Teile nicht leer sind), sonst ganz als Titel. Titel, die selbst „ - “ enthalten, werden dadurch falsch geteilt, bis die Tags gelesen sind (die Anzeige nimmt danach die Tags der Datei). Einverstanden? | So umgesetzt. |
| 242 | 2026-12-22 | Auftrag X2 Punkt 4 („Fehlende Dateien bleiben als nicht verfügbare Einträge“) | **Darstellung nicht verfügbarer Einträge**: Sie bleiben in der Playlist und zeigen Titel/Interpret/Dauer aus der Playlist-Datei; eine eigene Darstellung (z. B. grau) gibt es nicht, weil die Skin-Spec dafür keine Farbe nennt. „Nicht vorhandene entfernen“ entfernt sie wie bisher. Soll es eine Kennzeichnung geben, und woher kommt die Farbe? | Keine Kennzeichnung. |
| 243 | 2026-12-22 | Auftrag X2 Punkt 3/4 | **Export/Import im Einzelnen**: Format nach Dateiendung (`.m3u8` Standard, wenn keine Endung; `.m3u` wie M3U8 in UTF-8 geschrieben – beim Lesen gilt Latin-1 nur, wenn die Datei kein gültiges UTF-8 ist –, `.xspf`, `.pls`); fehlende Tags werden vor dem Export aus den Dateien gelesen. Import über „Importieren …“ (Mehrfachauswahl) oder Ablegen auf der Registerleiste: jede Playlist-Datei wird eine neue Playlist (Name = Dateiname ohne Endung, bei Gleichheit „ (2)“ usw.), zugleich abgelegte Musikdateien/Ordner werden eine gemeinsame neue Playlist; anderswo Abgelegtes wird wie bisher an die gezeigte Playlist angehängt. Die zuletzt importierte wird gezeigt. Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 238–243 (2026-12-22)

| # | Antwort |
|---|---|
| 238 | Einverstanden (Strg+N, F2, Strg+W; Zeilenhöhe 18 px). |
| 239 | Einverstanden. |
| 240 | Einverstanden bis ein Meldungsfenster existiert (X3 darf eines einführen, dann umstellen). |
| 241 | Einverstanden. |
| 242 | Beobachtet, siehe `skin-list-controls.md` §3.9 (v0.17): Dateiname ohne Endung, Zeile 2 „< nicht gefunden >“, keine Dauer, beide Zeilen gedämpft (Schema-`FontDisabled`). Bitte in X3 mit umsetzen. |
| 243 | Einverstanden. |

Geprüft nach dem Zusammenführen (331e72e): make ci grün (769 Tests).

## Rückfragen zu X3 „Schlaftimer und Wecker, nicht verfügbare Einträge“ (2026-12-22, Branch t06-x3)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 244 | 2026-12-22 | Auftrag X3 Punkt 3 („wahlweise vorher ausklingen lassen“) | **Ausklingen** gilt für alle Aktionen (auch Beenden/Ruhezustand/Herunterfahren), nur bei laufender Wiedergabe, linear über 5–60 s (Schritte 5, 10, 15, 20, 30, 45, 60). Nach dem Anhalten wird die vorige Lautstärke wiederhergestellt. „Am Ende der Playlist“ klingt nicht aus (Ende nicht sicher vorhersehbar), „am Ende des Titels“ schon (Restzeit des Titels). Einverstanden? | So umgesetzt. |
| 245 | 2026-12-22 | Auftrag X3 Punkt 3 (Restzeit im Tooltip) | **Restzeit „am Ende der Playlist“** = Rest des laufenden Titels + Summe der bekannten Dauern der folgenden Einträge der laufenden Playlist (ohne Zufall/Warteschlange, ohne nicht verfügbare). „Am Ende der Playlist“ löst aus, wenn die Wiedergabe von selbst endet (Stopp durch Nutzer zählt auch). Einverstanden? | Näherung. |
| 246 | 2026-12-22 | Auftrag X3 Punkt 3/4 (Menü „Schlaftimer …“) | **Ein Dialog** „Schlaftimer und Wecker“ für beide (Abschnitte untereinander, Werte mit ‹ ›). Im Hauptmenü zwei Einträge „Schlaftimer …“ (Symbol 2 „Scheduler“, Haken solange er läuft) und „Wecker …“ (Haken wenn eingeschaltet), beide öffnen diesen Dialog; die Skin-Aktion `acOptionShutdown` ebenso. Minuten wählbar aus 1, 5, 10, 15, 20, 30, 45, 60, 90, 120, 180, 240; Uhrzeiten in 5-Minuten-Schritten. Einverstanden? | So umgesetzt. |
| 247 | 2026-12-22 | Auftrag X3 Punkt 4 (Quelle Playlist oder Datei) | **Wecker-Quelle**: Playlist nach Name (leer oder nicht gefunden = die gezeigte), gespielt ab ihrem ersten Eintrag; Datei wird an die gezeigte Playlist angehängt (falls sie dort noch nicht steht) und gespielt. Der Wecker startet auch, wenn schon etwas läuft (Neustart mit Anstieg von 0 auf die eingestellte Lautstärke). Verpasste Weckzeiten (Rechner im Ruhezustand) werden nicht nachgeholt, wenn mehr als eine Minute vergangen ist. Einverstanden? | So umgesetzt. |
| 248 | 2026-12-22 | Antwort 240 (Meldungsfenster) | **Meldungsfenster**: eigenes kleines Fenster (420×170, Aussehen wie die Einstellungen, immer im Vordergrund) mit Ja/Nein bzw. OK; Löschnachfrage jetzt dort („Löschen“ ist vorausgewählt, Escape = Abbrechen). Die übrigen Hinweise (Fehler beim Öffnen usw.) bleiben vorerst bei zenity. Soll die Vorauswahl bei „Abbrechen“ liegen, und sollen die übrigen Hinweise ebenfalls umziehen? | „Löschen“ vorausgewählt; Hinweise über zenity. |
| 249 | 2026-12-22 | `skin-list-controls.md` §3.9 | **FontDisabled** wird aus der Menügruppe des Schemas gelesen (dort steht sie im Test-Skin); fehlt sie, wird Zeile 2 mit halber Deckkraft genommen. Die laufende Nummer wird ebenfalls gedämpft. Die Gruppensumme der Dauer lässt nicht verfügbare Einträge aus, die Anzahl zählt sie. Einverstanden? | So umgesetzt. |
| 250 | 2026-12-22 | `skin-data-providers.md` `prvScheduler` | **Pins des Zeitplaners**: `State` = 1 bei laufendem Timer oder eingeschaltetem Wecker, `Time` = Restzeit (Wecker: bis zur nächsten Weckzeit), `Task` = „Schlaftimer“ bzw. „Wecker“, `DisplayValue` = „Task H:MM:SS“, `Flashing` wechselt jede Sekunde. `acOptionShutdown.State` = 1 dazu. Stimmt das Blinken mit der Referenz überein? | Wechsel je Sekunde. |
| 251 | 2026-12-22 | Auftrag X3 Punkt 5 | **Uhr**: Zeitpunkte „zu einer Uhrzeit“ werden beim Einschalten in eine Laufzeit umgerechnet (Monotonuhr); eine Zeitumstellung während des laufenden Timers verschiebt ihn daher um eine Stunde. Der Wecker vergleicht dagegen jede Sekunde mit der Ortszeit. Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 244–251 (2026-12-22)

| # | Antwort |
|---|---|
| 244–247 | Einverstanden. |
| 248 | Einverstanden; übrige zenity-Hinweise in X7 auf das eigene Meldungsfenster umstellen (keine Fremdabhängigkeit für einfache Hinweise). |
| 249–251 | Einverstanden. |

Geprüft nach dem Zusammenführen (2af2188): make ci grün (791 Tests).

## Rückfragen zu X4 „Konverter, Grundstufe“ (2026-12-22, Branch t06-x4; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 252 | 2026-12-22 | Auftrag X4 Punkt 2/3 | **Bittiefe und Rundung**: Die Engine dekodiert zu `f32`; zurück geht es gerundet ohne Dither. FLAC übernimmt die Tiefe der Quelle (16 bzw. 24 bit; 8 → 16, über 24 → 24, unbekannt → 16), damit verlustfrei bleibt, was verlustfrei war (16/24-bit-Quellen kommen bitgleich heraus); WAV wie eingestellt (16/24); Vorbis, MP3, Opus bekommen 16 bit. Einverstanden, oder Dither beim Verkleinern? | Rundung, kein Dither. |
| 253 | 2026-12-22 | Auftrag X4 Punkt 4 (Zielordner, Vorlage) | **Vorgabe-Zielordner** (solange keiner gewählt ist): Unterordner „konvertiert“ neben der ersten Quelle. **Vorlage**: Platzhalter `%Artist%` (ersatzweise Album-Interpret), `%AlbumArtist%`, `%Album%`, `%Title%` (ersatzweise Dateiname), `%TrackNumber%` (zweistellig), `%Year%`, `%Genre%`, `%FileName%`; `/` trennt Ordner, `/` in Werten wird `_`. Ersetzt werden Steuerzeichen und `\ : * ? " < > \|` (auch für FAT/exFAT-Datenträger); Leerzeichen, `-`, `_`, `.` am Rand entfallen (kein „ - Titel“ ohne Nummer, kein `..`); leere Ordner heißen „Unbekannt“. Teile höchstens 200 Bytes. Einverstanden? | So umgesetzt. |
| 254 | 2026-12-22 | Auftrag X4 Punkt 4 (Tags) | **Tags** werden nach dem Kodieren mit `jam-tags` (lofty) geschrieben, nicht über Encoder-Optionen – für alle Formate gleich: Titel, Interpret, Album, Album-Interpret, Genre, Jahr, Nummer, Kommentar, Liedtext und das vordere Titelbild. ReplayGain-Werte werden **nicht** übernommen (nach verlustbehafteter Kodierung nicht mehr genau). Einverstanden? | So umgesetzt. |
| 255 | 2026-12-22 | Auftrag X4 Punkt 3 (Abtastrate) | **Resampler vorhanden** (`rubato` in `jam-audio`): Auswahl „wie die Quelle“, 44,1 kHz, 48 kHz. Kanäle bleiben, außer MP3 (`lame` kann nur Mono/Stereo: mehr Kanäle werden mit der Mischmatrix der Engine auf Stereo gebracht). Opus kodiert `opusenc` intern immer mit 48 kHz. Einverstanden? | So umgesetzt. |
| 256 | 2026-12-22 | Auftrag X4 Punkt 5 | **Ablauf**: Der Dialog wechselt nach „Konvertieren“ in die Fortschrittsansicht (laufende Dateien mit Balken, gesamt darüber). Am Ende Zusammenfassung und Fehlerliste, Knöpfe „In Playlist aufnehmen“ (hängt die erzeugten Dateien an die gezeigte Playlist an) und „Schließen“. Schließen während des Laufs bricht ab. Aufträge 1 … max(2 × CPUs, 4), Vorgabe = CPUs. Die Einstellungen (Format, Qualität, Ordner, Vorlage …) werden beim Start gespeichert. Einverstanden? | So umgesetzt. |
| 257 | 2026-12-22 | Auftrag X4 Punkt 4 (nicht überschreiben) | **Schreiben und Konflikte**: geschrieben wird nach `Ziel.part` und erst am Ende umbenannt; bei Abbruch oder Fehler wird die halbe Datei gelöscht. Vergeben wird der erste freie Name (vorhanden, in Arbeit oder von einem anderen Auftrag reserviert → „ (2)“, „ (3)“ …). Nicht vorhandene Einträge (fehlende Dateien) werden beim Öffnen des Dialogs ausgelassen. Einverstanden? | So umgesetzt. |
| 258 | 2026-12-22 | Beobachtung Zombies (BUG-021) | **Ursache und Abhilfe**: Die Zombies stammen nicht aus unseren Tests (die warten ihre Kinder ab), sondern aus `xvfb-run` (beendet Xvfb ohne `wait`), `dbus-run-session` (erntet dbus-daemon nicht) und weston (endet vor seinen Hilfsclients). Abhilfe: kleines Werkzeug `jam-reap` (Unter-Reaper per `PR_SET_CHILD_SUBREAPER`, `rustix` ohne `unsafe`), über das `make` diese Ziele startet. Die übrigen Zombies im Container (wine, AIMP.exe, x11vnc, openbox …) stammen aus der Referenzumgebung des Spec-Teams; dort hilft dasselbe Werkzeug oder ein Init-Prozess (`podman run --init`). Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 252–258 (2026-12-22)

Einverstanden (252–258). Zu 258: nach dem Zusammenführen geprüft – ein voller make-ci-Lauf ließ die
Zombie-Zahl unverändert (314 → 314); BUG-021 bestätigt behoben.

Geprüft nach dem Zusammenführen (d8cef04): make ci grün (816 Tests).

## Rückfragen zu X5 „Synchroner Liedtext“ (2026-12-22, Branch t06-x5; JamPlayer-Festlegung, Antwort 230)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 259 | 2026-12-22 | Auftrag X5 Punkt 2 (Hervorhebung) | **Farbe der aktuellen Zeile**: Schriftfarbe `ItemLine1Fonts` im Zustand `Playing` der ersten Playlist des Hauptformulars bzw. seiner angedockten Formulare (`PlaylistFrame`) – dieselbe, die der laufende Eintrag in der Playlist hat. Setzt der Skin sie nicht, wird die Zeile **fett** in der normalen Schriftfarbe gezeichnet. In der Dateiinfo (eigene Farben) gilt die Skin-Farbe nur, wenn sie zum Feldhintergrund mindestens den Kontrast 4,5 hat (Rückfrage 201), sonst ebenfalls fett. Der Hintergrund der Zeile bleibt unverändert. Einverstanden? | So umgesetzt. |
| 260 | 2026-12-22 | Auftrag X5 Punkt 2 (Mitscrollen) | **Mitscrollen**: Oberkante der aktuellen Zeile auf ein Drittel der Ansichtshöhe; ist die Ansicht so niedrig, dass die Zeile dann unten abgeschnitten wäre (Test-Skin: eine Zeile hoch), so weit, dass sie ganz sichtbar ist. Weich: je 50 ms 35 % des Abstands (mindestens 1 px, ab 2 px direkt). Eigenes Blättern = Mausrad, Leiste oder Tasten haben den Bildlauf geändert; danach ruht das Mitscrollen 5 s ab dem letzten Blättern. Die Dateiinfo blättert in ganzen Zeilen und folgt nur, solange die Karte „Liedtext“ offen ist; Tasten im Liedtextfeld zählen dort als Blättern. Einverstanden? | So umgesetzt. |
| 261 | 2026-12-22 | Auftrag X5 Punkt 3 (Klick) | **Klick auf eine Zeile** (linke Taste, Infobox) springt zur frühesten Zeitmarke dieser Zeile und beendet eine laufende Ruhezeit des Mitscrollens. Zeilen ohne Marke und gestoppte Wiedergabe: kein Sprung; der Klick setzt wie bisher den Tastaturfokus in die Ansicht. In der Dateiinfo **kein** Sprung (das Feld ist ein Editor, der Klick setzt die Schreibmarke). Einverstanden, oder dort z. B. Doppelklick? | Nur Infobox. |
| 262 | 2026-12-22 | Auftrag X5 Punkt 1 (LRC) | **LRC-Einzelheiten**: Die Anzeige behält die Reihenfolge der Datei; eine Zeile mit mehreren Marken steht einmal da und wird zu jeder ihrer Zeiten hervorgehoben (die Hervorhebung springt bei Wiederholungen zurück). `[offset:+ms]` = Text früher (Zeit = Marke − Versatz, nicht unter 0), `-ms` später. Bruchteile: 1 Stelle Zehntel, 2 Hundertstel, 3 Tausendstel; `mm:ss:xx` wie `mm:ss.xx`. Zeilen ohne Marke bleiben als Text stehen, werden aber nie hervorgehoben; kaputte Marken (`[00:1x]`) bleiben als Text. Gleiche Zeit in mehreren Zeilen: die spätere Zeile der Datei. Vor der ersten Marke ist keine Zeile hervorgehoben. Einverstanden? | So umgesetzt. |
| 263 | 2026-12-22 | Auftrag X5 Punkt 1 (SYLT) | **SYLT**: gelesen aus dem ID3v2-Tag von MP3, WAV und AIFF; bei mehreren Rahmen der erste mit Inhaltsart „Liedtext“, sonst der erste. Zeitformat ms direkt; MPEG-Frames × Samples je Frame (Layer I 384, Layer II 1152, Layer III 1152 bei MPEG-1, 576 bei MPEG-2/2.5) / Abtastrate des ersten Rahmens; in WAV/AIFF (keine MPEG-Rahmen) wird ein Frame-SYLT übergangen. Ein Eintrag je Zeile; beginnt mindestens ein Eintrag mit einem Zeilenumbruch, gelten Einträge ohne Umbruch als Silben der vorigen Zeile (die Zeile gilt ab ihrer ersten Silbe). Einverstanden? | So umgesetzt. |
| 264 | 2026-12-22 | Auftrag X5 Punkt 1/2 (Quellen, Dateiinfo) | **Quellen**: `.lrc` heißt wie die Audiodatei mit Endung `.lrc` (sonst `.LRC`), UTF-8 mit/ohne BOM, ungültiges UTF-8 als Latin-1. Eine `.lrc` ohne Zeitmarken geht dem Tag ohne Zeitmarken ebenfalls vor. Die Dateiinfo zeigt auf der Karte „Liedtext“ **dieselbe Quelle** wie die Infobox; „Speichern“ ohne Änderung am Liedtext schreibt den Tag unverändert (SYLT bzw. `.lrc` werden nicht in den Tag kopiert), bearbeiteter Text geht in den Tag. Hervorgehoben wird dort nur, solange die angezeigte Datei läuft und der Text unbearbeitet ist. Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 259–264 (2026-12-22)

Einverstanden (259–264). Zu 261: in der Karte kein Sprung (Texteditor) – so lassen.

Geprüft nach dem Zusammenführen (ea27c23): make ci grün (833 Tests).

## Rückfragen zu X6 „Abgleich mit AIMP“ (2026-12-22, Branch t06-x6; `playlist-aimppl.md` v0.1, `skin-list-controls.md` §3.10)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 265 | 2026-12-22 | `playlist-aimppl.md` §4 Regel 1 | **Pfade**: Laufwerksbuchstabe weg, `\` → `/`. Reihenfolge: (a) der umgesetzte Pfad, wenn es ihn gibt (`Z:` = `/`); (b) sonst „neben der `.aimppl4`“: das **letzte** Vorkommen des Namens des Playlist-Ordners im Pfad, der Rest an den Playlist-Ordner gehängt, wenn es die Datei gibt; (c) sonst nicht verfügbarer Eintrag mit dem umgesetzten Pfad (auch bei anderem Laufwerk: `D:\Weg\x.wav` → `/Weg/x.wav`). Relative Pfade gelten zum Playlist-Ordner. Einen **Wurzel-Ersatz in den Einstellungen** habe ich **nicht** gebaut (optional). Einverstanden? Gibt es bei einem anderen Laufwerk als `Z:` einen umgesetzten Pfad, der zufällig existiert, wird er genommen – lieber immer „nicht verfügbar“? | So umgesetzt, ohne Wurzel-Ersatz. |
| 266 | 2026-12-22 | `playlist-aimppl.md` (`PlaybackCursor`) | **Markierter Eintrag**: `PlaybackCursor` (0-basiert; −1 oder außerhalb = keiner) wird der aktuelle Titel der neuen Playlist (Eingabe/Abspielen startet dort, er ist hervorgehoben) – aber **nur bei gestoppter Wiedergabe**; läuft etwas, bleibt der laufende Titel aktuell. Mehrere Dateien auf einmal: der Cursor der letzten Datei mit Cursor. Einverstanden? | So umgesetzt. |
| 267 | 2026-12-22 | `skin-list-controls.md` §3.10 Punkt 1 | **Zeilenhöhe**: Ohne `RowContentOffsets` und mit Inhalt (Baum oder Tabelle nicht leer): Zeilenhöhe der Stilschrift mit **\|Height\| als Schriftgröße** + 5 – „Tahoma 13 → 16 px“ wie in §3.10. Positive `Height` gilt sonst als Zellhöhe (13 → 13 px, daher bisher 13); hier nehme ich die Spec wörtlich, sonst ergäbe Pandemic 18 statt 21. Mit `RowContentOffsets` unverändert §3.1 (Testfall 15: 17). **Ohne Inhalt** bleibt die bisherige Höhe (Bildtests im Ruhezustand unverändert). Den **Bildtest mit Pandemic** kann ich nicht bauen (fremder Skin, Cleanroom): bitte im Spec-Team mit `jam-ml.png` gegen `ml-content.png` prüfen (erwartet: Zeilenabstand 21). Mein Test nutzt den eigenen Test-Skin. Bestätigt ein zweiter Skin die Regel? | So umgesetzt; Pandemic-Vergleich beim Spec-Team. |
| 268 | 2026-12-22 | §3.10 Punkt 3 | **Buchstabenindex**: nach `*` je Anfangsbuchstabe der oberen Ebene der linken Liste eine Zelle (erstes Zeichen, das Buchstabe oder Ziffer ist, groß; sortiert, ohne Doppel; „(alle anzeigen)“ zählt nicht). Bei Ordnerpfaden ist das der erste Buchstabe des Pfads nach `/` (`/home/…` → `H`). Klick zeigt in der linken Liste nur Einträge mit diesem Buchstaben (samt Unterknoten), „(alle anzeigen)“ bleibt; Klick auf `*` hebt das auf. Zellen gleich groß wie `*`, rechts daneben im Abstand `indent` der Textur (ohne Textur 1 px); was nicht mehr in die Breite passt, wird abgeschnitten (kein Umbruch, kein Blättern). Einverstanden? | So umgesetzt. |
| 269 | 2026-12-22 | Rückfrage 248, Auftrag X6 Punkt 3 | **zenity-Rest**: Alle reinen Hinweise laufen jetzt über das eigene Meldungsfenster mit „OK“ („Über JamPlayer“, Skin nicht ladbar, Import/Export einer Playlist fehlgeschlagen, keine Dateiauswahl verfügbar); Höhe nach der Textlänge (bis 480 px); eine offene Nachfrage (Löschen, Countdown) wird von einem Hinweis nicht verdrängt; der Text geht weiter auch auf stderr. **Antwort auf die Frage**: Dateidialoge bleiben beim **Portal** (`org.freedesktop.portal.FileChooser`), ersatzweise `zenity`, dann `kdialog` – ein eigener Dateidialog wäre großer Aufwand ohne Nutzen auf Desktops mit Portal. zenity bleibt damit optional (nur Dateiauswahl ohne Portal). Einverstanden? | So umgesetzt. |
| 270 | 2026-12-22 | §3.10 Punkte 2, 4, 5 | **Linke Liste und Sortierung**: Bei „Keine Gruppierung“ und **nicht leerer** Bibliothek: „(alle anzeigen)“ (anfangs gewählt) und je Musikordner der Pfad mit `/`; Auswahl filtert auf Dateien unter dem Ordner. Leere Bibliothek: wie bisher nur `*` (Ruhezustand unverändert). Die Vorgabesortierung nach **Dateipfad** gilt für alle Gruppierungen (vorher Album-Interpret/Album/Nummer). `#` war schon die Titelnummer (Tag). Einverstanden? | So umgesetzt. |

### Antwort des Spec-Teams zu 265–270 (2026-12-22)

| # | Antwort |
|---|---|
| 265 | Ja: anderer Laufwerksbuchstabe als `Z:` → nicht verfügbar, außer die Nachbarordner-Regel greift. |
| 266 | Einverstanden. |
| 267 | Geprüft (`spec-ref/shots/ref/mlc/cmp2.png`, Pandemic, 5 Titel): Zeilenanfänge Tabelle 89/110/130/151/172 – **identisch** mit der Referenz. Regel |Height| als Größe bestätigt (für Pandemic). Restabweichungen für X7: Text in Tabellenzellen und linker Liste beginnt 4 px (Tabelle) bzw. 3 px (Liste) weiter links als in der Referenz (Referenz: Spalte `#` Text x=225, `File Name` x=325, Liste x=20); Kürzung mit „…“ entsprechend früher. Buchstabenzelle: Referenz setzt den Buchstaben direkt neben `*` (x≈62), JamPlayer bei x≈68. |
| 268 | Einverstanden; führende `/` beim Anfangsbuchstaben überspringen (Pfad `/workspace/…` → `W`, wie umgesetzt). |
| 269 | Einverstanden. |
| 270 | Einverstanden. |

Geprüft nach dem Zusammenführen (b767411): make ci grün (842 Tests).

## Rückfragen zu X7 „Freigabe 0.6.0“ (2026-12-22, Branch t06-x7)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 271 | 2026-12-22 | `skin-list-controls.md` §3.10, Antwort 267 (Restabweichungen) | **Textabstände in der Bibliothek**: In den Specs finde ich keine Skin-Eigenschaft, die die beobachteten Abstände erklärt. `RowContentOffsets` fehlt bei Pandemic (sonst gälte §3.1). Ein `TextOffsets` oder Content Offsets einer Zellentextur sind für `MLTable`/`MLGroupingTree` nicht beschrieben, und die Pandemic-Daten darf ich nicht einsehen. Deshalb die Werte als **Vorschlag**, nur **ohne** `RowContentOffsets`: Zelltext der Tabelle 4 px, der linken Liste 3 px rechts vom Rand der Zeile bzw. Spalte. Der rechte Rand des Textbereichs bleibt der Spaltenrand, die Kürzung mit „…“ setzt also 4 px früher ein. Mit `RowContentOffsets` gilt §3.1 unverändert. **Buchstabenzellen** stehen jetzt ohne Abstand direkt rechts neben `*` (vorher im Abstand `indent` der Textur bzw. 1 px), gleich groß wie `*`, Buchstabe mittig. Damit verschiebt sich der Buchstabe um `indent` nach links. Bei Pandemic passt das nur, wenn `indent` dort 6 ist. Bitte (a) prüfen, ob Pandemic `RowContentOffsets`, `TextOffsets` o. Ä. an Tabelle/Liste oder Content Offsets an `AlphabeticIndexCell` setzt, aus denen sich 4/3 px bzw. die Lage des Buchstabens ergeben, und (b) mit einem zweiten Skin vergleichen. Ruhezustand unverändert (dort gibt es keinen Zelltext und keine Buchstaben). | Vorschlag so umgesetzt (`ML_TABLE_TEXT_INSET`, `ML_TREE_TEXT_INSET`). |

### Antwort des Spec-Teams zu 271 (2026-12-22)

Geprüft (`spec-ref/shots/ref/mlc/cmp3.png`): Zellentext Tabelle und linke Liste beginnen jetzt an
derselben Stelle wie in der Referenz – einverstanden. Rest für 0.7: (a) Kürzung mit „…“ setzt in der
Referenz ~1 Zeichen früher ein (rechter Innenabstand vermutlich ebenfalls 4 px); (b) Buchstabe der
Indexzelle weiterhin bei x≈68 statt ≈62 (Indexzelle der Referenz beginnt direkt am Ende von `*`, der
Buchstabe steht linksbündig mit ~3 px Abstand) [UNBESTÄTIGT, Regel aus Skin-Daten offen].

Geprüft nach dem Zusammenführen (73f1c49): make ci grün (844 Tests).

## Rückfragen zu Y1 „Internetradio“ (2026-12-22, Branch t07-y1; Protokolle öffentlich, JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 272 | 2026-12-22 | PLAN §3 (C nur für Systemschnittstellen), HTTP/Streams | **Kryptografie für HTTPS**: rustls braucht einen Krypto-Anbieter. Der Vorgabe-Anbieter `aws-lc-rs` enthält sehr viel C-Code und braucht zum Bauen cmake. `ring` enthält ebenfalls C- und Assembler-Teile (Primitive), ist aber klein und baut nur mit cc. rustls 0.23.49 markiert `ring::default_provider` als veraltet, weil ring keinen Post-Quanten-Schlüsseltausch hat. Ein reiner Rust-Anbieter (z. B. `rustls-rustcrypto`) ist noch nicht ausgereift. Ist `ring` als Ausnahme von „C nur für Systemschnittstellen“ annehmbar, oder soll später auf einen reinen Rust-Anbieter gewechselt werden? | `ring` (an einer Stelle `#[allow(deprecated)]`, begründet). Zertifikate über `rustls-native-certs` (Speicher des Systems, folgt den Updates der Distribution; .deb: Recommends `ca-certificates`). Kein `webpki-roots`, weil eingebaute Wurzeln nur mit neuen JamPlayer-Versionen aktuell blieben. |
| 273 | 2026-12-22 | Engine (Y1 Nr. 2) | **Öffnen blockiert die Engine**: Verbinden, Playlist-Auflösung und die Formaterkennung laufen beim Öffnen im Engine-Thread (Zeitlimits 10 s je Verbindung, 20 s für die Erkennung). Solange hält die laufende Wiedergabe nicht an (der Ausgabepuffer läuft leer), aber Befehle warten. Danach dekodiert ein eigener Thread, die Engine blockiert nicht mehr. Reicht das für 0.7, oder soll das Öffnen ganz in den Hintergrund (Engine meldet „verbinde …“)? | Wie beschrieben, kurze Zeitlimits. |
| 274 | 2026-12-22 | Y1 Nr. 2 „Füllstand anzeigen“ | **Puffer und Füllstand**: Die Wiedergabe beginnt, sobald die ersten Daten da sind (kein Vorpuffern). Nach einem Leerlauf wartet sie, bis der Puffer halb voll ist. Größe = `icy-br` × N s (Vorgabe 5 s, `settings.json` `radio_buffer_secs`, 1–60; ohne `icy-br` 256 kbit/s angenommen, mindestens 64 KiB). Der Füllstand steht nur im Tooltip des Infobereichs („Radio: Sender · Puffer 80 %“) und in `StreamStatus` für spätere Anzeigen; im Skin gibt es dafür keinen Provider in den Specs. (a) Vorpuffern vor dem Start, wie viel? (b) Wo soll der Füllstand im Skin erscheinen (Provider/Makro)? (c) Soll die Puffergröße in den Einstellungsdialog? | Wie beschrieben; Einstellung nur in der Datei. |
| 275 | 2026-12-22 | Y1 Nr. 2 „Wiederverbinden“ | **Wiederverbinden mitten im Strom**: Nach einem Abbruch verbindet JamPlayer neu (Backoff 0,5/1/2/4/8 s, höchstens 5 Versuche hintereinander; nach erfolgreichem Lesen zählt es wieder von vorn) und hängt die neuen Bytes an den alten Strom. MP3 und AAC (ADTS) finden sich so wieder ein. Bei Ogg Vorbis/FLAC beginnt der Server neu mit Kopfdaten, die der laufende Dekoder nicht erwartet. Der Titel endet dann mit einem Fehler, und die Playlist geht weiter. Soll bei Ogg/FLAC nach dem Wiederverbinden der Dekoder neu starten (kurze Lücke)? | Wie beschrieben. |
| 276 | 2026-12-22 | Y1 Nr. 2 Formate, Nr. 5 Tests | **AAC-LC (ADTS) ohne End-to-End-Test**: Im Container gibt es keinen AAC-Encoder (kein ffmpeg, faac oder fdkaac), mit dem ich aus eigenen Testtönen einen Strom erzeugen könnte. Getestet sind MP3 (lame), Ogg Vorbis (oggenc), FLAC nativ und in Ogg (flac) sowie WAV; AAC wird über `audio/aac`/`audio/aacp` als `.aac` an symphonia (ADTS-Leser) gegeben. HE-AAC kann symphonia nicht. Darf ein AAC-Encoder (z. B. `fdkaac` aus non-free bzw. `ffmpeg`) ins Containerfile, nur für Tests? | AAC ungetestet; HE-AAC-Sender spielen nicht (Fehler, nächster Eintrag). |
| 277 | 2026-12-22 | Y1 Nr. 3 „Dauer ∞ bzw. leer“, Nr. 4 Anzeige | **Darstellung von Radio-Einträgen**: In der Playlist steht keine Dauer (wie bei nicht verfügbaren Einträgen). Zeile 1 zeigt Interpret – Titel aus ICY für den hörbaren Eintrag; sonst den Titel aus der Playlist, ersatzweise die Adresse. Im Hauptfenster: Titel/Interpret aus `StreamTitle` (Trennung am ersten „ - “; ohne Trenner alles als Titel), vor dem ersten Titel der Sendername (`icy-name`), Album = Sendername, Genre = `icy-genre`, Bitrate = `icy-br`, Länge 0 (Fortschrittsbalken leer, Spulen ohne Wirkung). Passt das zum Vorbild, oder soll „∞“ statt leer erscheinen? | Wie beschrieben. |
| 278 | 2026-12-22 | Y1 Nr. 4 MPRIS | **MPRIS bei Radio**: `Metadata` ändert sich beim ICY-Wechsel mit derselben `mpris:trackid` (PropertiesChanged ohne Titelwechsel), `mpris:length` fehlt, `xesam:url` ist die Senderadresse, `xesam:album` der Sendername. `CanSeek` ist `false` (keine Länge). Soll beim Titelwechsel im Strom zusätzlich etwas anderes signalisiert werden (z. B. neue `trackid` je ICY-Titel, damit Scrobbler ihn als neuen Titel sehen; wichtig für Y4)? | Gleiche `trackid`, wie im Auftrag verlangt. |
| 279 | 2026-12-22 | Y1 Nr. 3 „Adresse öffnen …“ | **Dialog „Adresse öffnen“**: Hauptmenü unter „Ordner öffnen …“, Strg+U (in den Einstellungen änderbar). Kleines Fenster wie „Umbenennen“: Feld „Adresse“, „Öffnen“/„Abbrechen“. Angenommen werden `http://` und `https://`, ohne Schema wird `http://` ergänzt, Leerzeichen und andere Schemata werden abgelehnt. Der Eintrag wird an die angezeigte Playlist gehängt und sofort gespielt (wie „Dateien öffnen“). Im Feld gehen Strg+C/X/V (Ablage des Desktops wie in der Schnellsuche). Wie verhält sich das Vorbild (eigene Playlist? Liste der letzten Adressen)? | Wie beschrieben. |

### Antwort des Spec-Teams zu 272–279 (2026-12-22)

| # | Antwort |
|---|---|
| 272 | **Entscheidung des Projektinhabers:** `ring` als begründete Ausnahme (Kryptografie wird wie eine Systemschnittstelle behandelt; weit verbreitet und geprüft). In PLAN §3 und §6 (Entscheidungen) eintragen. |
| 273 | Einverstanden; Öffnen eines Senders bitte nicht im UI-Thread blockieren (Fenster muss reagieren) – in Y2 nachziehen, falls derzeit blockierend. |
| 274 | Einverstanden; Füllstand vorerst nur Tooltip. |
| 275 | Bitte in Y2 beheben: Ogg/FLAC nach Neuverbinden mit neuem Dekoder fortsetzen (neuer Ogg-Strom). |
| 276 | Einverstanden; HE-AAC als bekannte Grenze. |
| 277 | Einverstanden. |
| 278 | Einverstanden; für Y4 neue Track-ID je ICY-Titel zulässig, dann umstellen. |
| 279 | Einverstanden (Anhängen an die gezeigte Playlist); Liste der letzten 10 Adressen im Dialog gern in Y2. |

Geprüft nach dem Zusammenführen (b794f56): make ci grün (860 Tests).

## Rückfragen zu Y2 „HLS, Gruppe Radio, Nachträge Y1“ (2026-12-22, Branch t07-y2; RFC 8216, JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 280 | 2026-12-22 | Antwort 279, Y2 Nr. 1 | **Letzte Adressen im Dialog „Adresse öffnen“ (Vorschlag)**: Die letzten 10 geöffneten Adressen stehen in `settings.json` (`recent_urls`, neueste zuerst, ohne Doppelte). Im Feld blättert ↑ zu älteren, ↓ zu neueren und zuletzt zurück zur eigenen Eingabe. Unter dem Feld steht ein Hinweis („↑/↓: letzte Adressen (3)“ bzw. „Letzte Adresse 2 von 3“). Eine aufklappende Liste gibt es nicht, weil der Dialog dafür größer werden müsste. Reicht das, oder soll eine Liste zum Anklicken unter dem Feld erscheinen? | Wie beschrieben. |
| 281 | 2026-12-22 | Y2 Nr. 2 Segmentformate | **HLS-Formate**: MPEG-TS mit ADTS-AAC (`0x0F`) oder MPEG-Audio (`0x03`/`0x04`) über einen eigenen kleinen Demultiplexer sowie rohe ADTS-/MP3-Segmente mit ID3-Kopf. **Nicht** unterstützt: fMP4/CMAF (`#EXT-X-MAP`, `ftyp`/`moof`; symphonia liest MP4 nur als ganze Datei), LATM-AAC (`0x11`), AC-3/E-AC-3 und HE-AAC (Antwort 276). Viele echte HLS-Sender nutzen HE-AAC oder fMP4 und spielen deshalb nicht; es kommt eine Fehlermeldung, dann der nächste Eintrag. Getestet ist nur MP3 (es gibt keinen AAC-Encoder im Container, Rückfrage 276). Soll fMP4 (eigener kleiner `moof`/`mdat`-Leser) in 0.7 folgen? | Wie beschrieben. |
| 282 | 2026-12-22 | Y2 Nr. 2 „AES-128 melden“ | **Verschlüsselte Segmente**: `#EXT-X-KEY` mit `METHOD` ≠ `NONE` (AES-128, SAMPLE-AES) beendet das Öffnen mit „HLS: verschlüsselte Segmente (AES-128) nicht unterstützt“. AES-128-CBC ließe sich in reinem Rust nachrüsten (z. B. die RustCrypto-Crates `aes` und `cbc`, MIT OR Apache-2.0). Gewünscht? | Meldung, kein Abspielen. |
| 283 | 2026-12-22 | Y2 Nr. 2 Variantenwahl | **Varianten und Einstieg**: Gewählt wird die höchste `BANDWIDTH` ≤ `radio_max_kbps` (`settings.json`, Vorgabe 0 = keine Grenze, also die höchste). Passt keine, wird die niedrigste genommen. Die Variante bleibt während der Wiedergabe gleich (keine Anpassung an die Leitung). Live beginnt drei Segmente vor dem Ende (RFC 8216 §6.3.3). Neu geladen wird nach Target Duration, ohne neue Segmente nach der Hälfte. Fehlende Segmente (404) werden übersprungen und gelten als Diskontinuität. Soll die Grenze in den Einstellungsdialog, und soll später umgeschaltet werden? | Wie beschrieben. |
| 284 | 2026-12-22 | Y2 Nr. 2 Titel, Antwort 278 | **Titel bei HLS**: Der Titel kommt aus `#EXTINF:<dauer>,<titel>`. Ein ID3-Block (`TIT2`/`TPE1`, v2.3/2.4) im Segment oder im TS-Metadatenstrom (`0x15`) geht vor. Er gilt ab dem Anfang seines Segments, nicht genau ab seinem Zeitstempel (PTS). Sender ohne beides zeigen die Adresse. Die Bitrate kommt aus `BANDWIDTH` der Variante, ohne Master-Playlist aus Größe und Dauer des ersten Segments. Passt das? | Wie beschrieben. |
| 285 | 2026-12-22 | Antwort 273 | **Verbindungsaufbau im Hintergrund**: Verbinden und Formaterkennung laufen jetzt in einem eigenen Thread. Die Engine nimmt währenddessen Befehle an (Stopp, Weiter, anderer Titel brechen den Aufbau ab), das Fenster bleibt bedienbar. Solange der gewählte Radio-Eintrag noch nicht hörbar ist, zeigen sein Playlist-Eintrag und die Titelanzeige „Verbinde …“. Bei einem Wechsel von einer Datei zu einem Sender endet die Datei sofort (wie bisher bei jedem Titelwechsel per Klick). Kommt der Sender in der Playlist automatisch als Nächster, spielt die Datei zu Ende, und danach ist bis zur Antwort Stille. Überblenden zu einem Sender beginnt erst mit dessen ersten Daten. Passt das? | Wie beschrieben. |
| 286 | 2026-12-22 | Antwort 275 | **Neuer Teilstrom**: Nach jedem Wiederverbinden sowie bei `#EXT-X-DISCONTINUITY`, einem Formatwechsel zwischen Segmenten oder einer Lücke im Live-Fenster fängt der Dekoder neu an (Ogg/FLAC/WAV mit neuen Kopfdaten; MP3/AAC ebenso, schadet nicht). Ändern sich dabei Abtastrate oder Kanäle, baut die Engine ihren Konverter neu, ohne dass der Titel endet; an der Stelle kann ein kurzer Knack hörbar sein. Einverstanden? | Wie beschrieben. |
| 287 | 2026-12-22 | Y2 Nr. 3 | **Gruppe „Radio“ und „Sender speichern“**: Aufeinanderfolgende Radio-Einträge bilden in der Playlist die Gruppe „Radio“ statt eines Ordners. Der Name wird nicht übersetzt (ist im Deutschen und Englischen gleich). Liegen Radio-Einträge zwischen Dateien, entstehen mehrere Gruppen, wie bei Ordnern. „Sender speichern“ steht im Kontextmenü der Playlist (nach „Konvertieren …“) und gilt für die markierten bzw. den fokussierten Radio-Eintrag. Die Einträge werden mit Titel an die Playlist „Radio“ gehängt; fehlt sie, wird sie angelegt. Adressen, die schon darin stehen, kommen nicht doppelt hinzu. Die gezeigte Playlist bleibt dieselbe. Soll „Sender speichern“ auch ins Hauptmenü (für den laufenden Sender), und soll die Playlist „Radio“ gezeigt werden? | Wie beschrieben. |

### Antwort des Spec-Teams zu 280–287 (2026-12-22)

| # | Antwort |
|---|---|
| 280 | Einverstanden (↑/↓ mit Hinweis). |
| 281 | fMP4-AAC (AAC-LC) in **Y6** nachrüsten; HE-AAC bleibt bekannte Grenze. |
| 282 | Ja, AES-128 (CBC, Schlüssel per URI) in **Y6**, reines Rust (RustCrypto `aes`/`cbc`, Lizenzen in PLAN §3). |
| 283 | Einverstanden (nur Datei, keine Anpassung an die Leitung). |
| 284–286 | Einverstanden. |
| 287 | Einverstanden; Gruppenname „Radio“ über die Sprachdatei übersetzbar machen, wenn einfach (Y6). |

Geprüft nach dem Zusammenführen (6042c99): make ci grün (873 Tests).

## Rückfragen zu Y3 „Stream-Aufnahme“ (2026-12-22, Branch t07-y3; JamPlayer-Festlegung, Katalog `acPlayerRadioCapture`)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 288 | 2026-12-22 | Y3 Nr. 1 | **Bedienung (Vorschlag)**: „Aufnahme starten“ bzw. „Aufnahme beenden“ steht im Hauptmenü nach „Adresse öffnen …“ und im Kontextmenü der Playlist nach „Sender speichern“, Tastenkürzel **Strg+R** (in den Einstellungen änderbar). Der Punkt gilt immer für den **hörbaren** Sender, nicht für den markierten Eintrag; ohne Radiostrom ist er ausgegraut. Die Skin-Aktion `acPlayerRadioCapture` schaltet ebenso um. Passt das? | Wie beschrieben. |
| 289 | 2026-12-22 | Y3 Nr. 1 | **Beginn und Ende**: Die Aufnahme beginnt an der Stelle, die gerade zu **hören** ist (der noch ungelesene Inhalt des Puffers, bis 5 s, wird zuerst geschrieben), nicht an der Stelle, an der das Netz gerade ist. Sie endet mit „beenden“, mit dem Sender (Stopp, anderer Titel, Ende nach allen Verbindungsversuchen) und beim Beenden von JamPlayer; die laufende Datei wird dann abgeschlossen. Nach einem Neuverbinden geht es in derselben Datei weiter. Einverstanden? | Wie beschrieben. |
| 290 | 2026-12-22 | Y3 Nr. 2 | **Formate**: Rohdaten wie vom Netz (ohne ICY-Metadaten), Endung nach `Content-Type` (MP3 `.mp3`, AAC-ADTS `.aac`, Ogg `.ogg`/`.opus`/`.oga`), bei HLS der ausgepackte Elementarstrom (`.aac` bzw. `.mp3`). **WAV- und FLAC-Sender ohne Ogg** werden nicht aufgenommen (Meldung), weil ihre Kopfdaten nur am Anfang des Stroms stehen und eine Datei ab der Hörposition ungültig wäre. Reicht das, oder sollen deren Kopfdaten gemerkt und vorangestellt werden? | Meldung „Aufnahme von FLAC-Sendern wird nicht unterstützt“. |
| 291 | 2026-12-22 | Y3 Nr. 3 | **Tags**: MP3/AAC bekommen vorn einen ID3v2.4-Block (UTF-8) mit Titel, Interpret, **Sender als Album** und **Adresse als Kommentar**; die Nutzdaten dahinter bleiben bytegleich. Ogg bekommt beim Abschluss Vorbis-Kommentare (über `jam-tags`). Ohne ICY-Titel heißt der Titel wie der Sender, die Datei „Unbekannt - Sender“. Sender = Titel des Playlist-Eintrags, sonst `icy-name`, sonst der Rechnername der Adresse. Passt die Belegung? | Wie beschrieben. |
| 292 | 2026-12-22 | Y3 Nr. 3 | **Ohne Aufteilen**: eine Datei je Aufnahme mit dem Namen `Sender/Sender JJJJ-MM-TT HH-MM-SS` (Ortszeit beim Anlegen), unabhängig von der Vorlage; Tag-Titel gleich dem Namen. Gewünscht so, oder soll die Vorlage auch hier gelten? | Wie beschrieben. |
| 293 | 2026-12-22 | Y3 Nr. 3 | **„Ersten, unvollständigen Titel verwerfen“** gilt nur mit Aufteilen und nur, wenn beim Start schon ein Titel bekannt ist (sonst würde bei Sendern ohne Titel nie etwas gespeichert). Der beim Beenden unvollständige **letzte** Titel wird behalten. Soll es dafür auch eine Option geben? | Letzter Titel bleibt. |
| 294 | 2026-12-22 | Y3 Nr. 2 | **Neu kodieren (Vorschlag)**: In den Einstellungen wird das Format gewählt (Original, WAV, FLAC, Ogg Vorbis, MP3, Opus); Stufe/Qualität/Bitrate kommen aus den Einstellungen des Konverters. Die Rohdaten gehen zuerst nach `NAME.part.ROH`; nach jedem Titel wandelt der Konverter sie im Hintergrund um (`NAME.part`, dann `NAME`) und löscht die Rohdatei. Scheitert das, bleibt sie als `NAME.ROH` liegen (Meldung im Protokoll). Fehlt der Encoder, startet die Aufnahme nicht (Meldung mit Paketname). Einverstanden? | Wie beschrieben. |
| 295 | 2026-12-22 | Katalog `acPlayerRadioCapture`, `acPlayerRadioCaptureSingleTrack` | **Skin**: `acPlayerRadioCapture` ist angebunden: `Action` (umschalten; verfügbar nur bei einem Radiostrom, sonst wie im Ruhezustand nicht verfügbar), `State`, `Flashing` (wechselt jede Sekunde [UNBESTÄTIGT: Takt]), `RecordingDuration` (Zahl, Text, `%time`), `RecordingFileName` (Text; als Aktion öffnet es den Ordner der Datei), `RecordingFileSize` (Zahl, Text). Nach dem Beenden zeigen Name und Dauer die letzte Aufnahme. `RecordingFileName` als `Accessibility` wird nicht eigens ausgewertet. **`acPlayerRadioCaptureSingleTrack`** („nur einen Titel“) ist nicht angebunden: Bedeutet es „nach dem laufenden Titel stoppen“ oder „ab dem nächsten Titel genau einen aufnehmen“? | Nicht angebunden (Hinweis „wird noch nicht unterstützt“ mit `JAMPLAYER_DEBUG`). |
| 296 | 2026-12-22 | Y3 Nr. 4 | **Anzeige ohne Skin-Pin**: Solange eine Aufnahme läuft, steht im Tooltip des Infobereichs eine Zeile „Aufnahme: 0:01:23 · 2,10 MB (…)“ (Dauer und geschriebene Größe); das Menü zeigt „Aufnahme beenden“. Ein eigenes Symbol im Hauptfenster gibt es nicht. Reicht das? | Wie beschrieben. |
| 297 | 2026-12-22 | Y3 Nr. 5 | **Einstellungen**: neue Seite „Aufnahme“ (vor „Über“): Zielordner (Klick öffnet die Ordnerauswahl; Vorgabe `Radioaufnahmen` im Musikordner nach `XDG_MUSIC_DIR`, sonst `~/Music`), Dateinamen (vier Vorlagen zur Wahl; eigene nur in `settings.json`, `record.template`), Format, nach Titeln aufteilen, ersten Titel verwerfen. Weil die Liste der Tastenkürzel mit Strg+R nicht mehr passte, sind deren Zeilen etwas enger, „Vorgaben wiederherstellen“ und „Globale Kürzel neu zuordnen …“ stehen nebeneinander, die Überschrift „Globale Tastenkürzel“ entfällt (der zweite Knopf lag vorher unterhalb des Fensters, BUG-022). Soll die Vorlage frei eingebbar sein (Textfeld wie im Konverter)? | Auswahl, eigene in der Datei. |
| 298 | 2026-12-22 | Y3 Nr. 3 | **Ogg aufteilen**: Ein ICY-Titelwechsel liegt bei Ogg mitten in einer Seite; geteilt wird an der **nächsten Seitengrenze**, die neue Datei beginnt mit den Kopfseiten des Stroms (Kennung, Kommentar, Setup). Granulpositionen und Seitennummern werden nicht neu gezählt (Dekoder kommen damit zurecht, die Dauer kann in manchen Programmen falsch angezeigt werden). Einverstanden? | Wie beschrieben. |

### Antwort des Spec-Teams zu 288–298 (2026-12-22)

| # | Antwort |
|---|---|
| 288–294 | Einverstanden. |
| 295 | Vorschlag [UNBESTÄTIGT, Beobachtung in der Referenzumgebung ausstehend]: `acPlayerRadioCaptureSingleTrack` = nur den laufenden Titel aufnehmen und beim nächsten Titelwechsel selbst beenden. In Y6 so anbinden; wird korrigiert, falls die Beobachtung abweicht. |
| 296–298 | Einverstanden. |

Geprüft nach dem Zusammenführen (0dc6be6): make ci grün (890 Tests).

## Rückfragen zu Y3b „Radio-Browser“ (2026-12-22, Branch t07-y3b; öffentliche API-Doku von radio-browser.info, JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 299 | 2026-12-22 | Y3b Nr. 1 (Serverwahl) | **Rückwärtsauflösung ohne neue Abhängigkeit**: Die Standardbibliothek löst nur Namen auf. Die Rückwärtsauflösung (PTR) fragt deshalb mit einer kleinen eigenen UDP-Abfrage (`jam-net/src/dns.rs`, etwa 150 Zeilen) die Namensserver aus `/etc/resolv.conf`, je 2 s Zeitlimit. Ergibt das keinen Namen, holt JamPlayer `https://all.api.radio-browser.info/json/servers`. Die Server werden zufällig gemischt, die Liste gilt bis zum Programmende. Ein ausgefallener Server wird übersprungen, der nächste bleibt der aktuelle. Für Tests und die Fehlersuche lenkt `JAMPLAYER_RADIOBROWSER=URL[,URL…]` auf feste Basisadressen um (keine DNS-Abfrage). Reicht die eigene Abfrage, oder lieber eine Bibliothek (z. B. `hickory-resolver`)? | Eigene Abfrage. |
| 300 | 2026-12-22 | Y3b Nr. 2 | **Bedienung**: „Radio-Browser …“ steht im Hauptmenü zwischen „Adresse öffnen …“ und „Aufnahme starten“, Kürzel **Strg+Umschalt+R** (änderbar). Damit Strg+R (Aufnahme) und Strg+Umschalt+R verschiedene Kürzel sind, zählt Umschalt bei **Buchstaben** jetzt mit. Bei anderen Zeichen wie `+` zählt es weiterhin nicht. Bisher war Strg+Umschalt+R dasselbe wie Strg+R. Einverstanden? | Wie beschrieben. |
| 301 | 2026-12-22 | Y3b Nr. 2 | **Filter als „‹ Wert ›“**: Genre, Land und Sprache sind Auswahlfelder wie in den Einstellungen. Die Pfeile bzw. das Mausrad gehen die Liste des Dienstes durch: die 300 Einträge mit den meisten Sendern, absteigend, davor „Alle“. Jede Änderung sucht sofort neu. Es gibt keine aufklappende Liste und keine Texteingabe im Filter. Gesucht wird nach Tag (genau), nach Land über den Code (`iso_3166_1`, sonst den Namen genau) und nach Sprache (genau). Das Suchfeld sucht nach einem Teil des Namens. Sortiert wird nach Abrufen, absteigend (`order=clickcount&reverse=true`). Reicht das, oder soll eine aufklappende Liste mit Tippsuche kommen? | Wie beschrieben. |
| 302 | 2026-12-22 | Y3b Nr. 1 (Endpunkte) | **Beliebt/Bestbewertet**: verwenden `/json/stations/topclick` bzw. `topvote` mit `offset`, `limit=50` und `hidebroken=true`. Laut Doku kennt `topclick` kein `offset`. Liefert ein Server es nicht, wiederholt „Mehr laden“ die erste Seite; Doppelte werden aussortiert, die Liste wächst dann nicht. Soll „Beliebt“ ersatzweise `/json/stations/search?order=clickcount&reverse=true` nutzen (dort ist `offset` dokumentiert)? | `topclick` mit `offset`. |
| 303 | 2026-12-22 | Y3b Nr. 2 | **Abspielen und Favoriten**: Doppelklick, Eingabe oder „Abspielen“ hängt den Sender an die **gezeigte** Playlist an (Titel = Sendername, Adresse = `url_resolved`, sonst `url`) und startet ihn. „Zur Playlist ‚Radio‘“ verhält sich wie „Sender speichern“ (Y2). „Favorit“ schaltet um (★ vor dem Namen) und speichert in `settings.json` unter `radio_browser.favorites`: Kennung, Name, Adresse, Logo-Adresse, Land, Codec, Bitrate, Tags; höchstens 500. Der Reiter „Favoriten“ zeigt die gespeicherten Angaben sofort, auch ohne Netz. Mit Netz frischt `/json/stations/byuuid` Adresse und Angaben auf, der Name bleibt. Soll Abspielen stattdessen immer in die Playlist „Radio“ gehen? | Gezeigte Playlist. |
| 304 | 2026-12-22 | Y3b Nr. 1 (Klickzählung) | **Klickzählung**: „Abrufe für Beliebtheitsstatistik melden“ steht im Fenster selbst, mit dem Hinweis „Der Dienst sieht dabei Ihre IP-Adresse.“. Vorgabe ist **an**, gespeichert wird sie in `radio_browser.report_clicks`. Gemeldet wird nur beim Start aus dem Browser (auch aus den Favoriten), nicht beim späteren Abspielen aus einer Playlist. Soll die Einstellung zusätzlich in den Einstellungen (Seite „Wiedergabe“ oder eine eigene Seite) stehen? | Nur im Fenster. |
| 305 | 2026-12-22 | Y3b Nr. 3 | **Logos**: Sie liegen in `$XDG_CACHE_HOME/jamplayer/radio-logos`, höchstens 16 MiB. Je Logo sind höchstens 512 KiB erlaubt, und nur PNG, JPEG oder ICO (erkannt an den ersten Bytes; SVG, GIF und WebP werden verworfen). Bei ICO nimmt JamPlayer das größte Bild, als PNG oder als BMP mit 24/32 Bit; für MPRIS wird daraus ein PNG daneben geschrieben. Ein Logo erscheint als Cover-Ersatz im Hauptfenster, in der Infobox und in MPRIS (`mpris:artUrl`), sobald es auf der Platte liegt. Für Sender, die nur aus der Playlist gespielt werden (ohne den Browser zu öffnen), wird nichts nachgeladen; nur die Favoriten werden beim Start zugeordnet. Reicht das? | Wie beschrieben. |

### Antwort des Spec-Teams zu 299–305 (2026-12-22)

| # | Antwort |
|---|---|
| 299 | Einverstanden. Hinweis: laut api.radio-browser.info/howto ist auch der SRV-Eintrag `_api._tcp.radio-browser.info` vorgesehen – optional in Y6, wenn mit dem eigenen DNS-Leser einfach. |
| 300 | Einverstanden (Umschalt zählt bei Buchstaben); in CHANGELOG als Verhaltensänderung nennen. |
| 301–305 | Einverstanden. |

Rechtliches (geprüft 2026-12-22, api.radio-browser.info): „The collected data (station names, tags, links to
streams and homepages, language, country, state) is public domain. You may use it in your works.“ und „You may
use it in free and non free software.“ Client-Regeln: beschreibender User-Agent, `/json/url` je Klick,
Server aus DNS zufällig mit Wiederholung. Keine Namensnennungspflicht, keine Ratenbegrenzung angegeben.
Server-Software AGPL-3.0 (betrifft nur Betreiber, nicht Clients).

Geprüft nach dem Zusammenführen (a7f08db): make ci grün (908 Tests).

## Rückfragen zu Y4 „Scrobbling“ (2026-12-22, Branch t07-y4; öffentliche API-Doku von ListenBrainz, JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 306 | 2026-12-22 | Y4 Nr. 1 (Audioscrobbler 2.0) | **Last.fm-Doku nicht erreichbar**: Die API-Seiten von last.fm antworteten beim Abruf mit HTTP 402, die Doku von Libre.fm war nicht erreichbar. Umgesetzt ist deshalb die allgemein bekannte Form von Audioscrobbler 2.0: `auth.getToken` → Freigabe unter `…/api/auth/?api_key=…&token=…` → `auth.getSession`; `track.updateNowPlaying`; `track.scrobble` mit `artist[i]`, `track[i]`, `timestamp[i]`, `album[i]`, `duration[i]` (höchstens 50 je Anfrage); Signatur `api_sig` = MD5 über die nach Namen sortierten Parameter (ohne `format`/`callback`) plus Secret; Antwort als JSON (`format=json`). Fehlercodes: 4/9/10/13/14/15/26 = Anmeldung, 8/11/16/29 = vorübergehend (wie Netz), sonst ungültig. Libre.fm unter `https://libre.fm/2.0/` und `https://libre.fm/api/auth/`. Kann das Spec-Team die Endpunkte und Codes gegen die Doku prüfen? | Wie beschrieben; alle Adressen per Umgebungsvariable umlenkbar (`JAMPLAYER_LASTFM_URL`, `JAMPLAYER_LASTFM_AUTH_URL`, `JAMPLAYER_LIBREFM_URL`, `JAMPLAYER_LIBREFM_AUTH_URL`, `JAMPLAYER_LISTENBRAINZ_URL`). |
| 307 | 2026-12-22 | Y4 Nr. 1 (Libre.fm) | **Schlüssel für Libre.fm**: Libre.fm prüft nach allgemeiner Kenntnis den API-Schlüssel nicht. JamPlayer verwendet einen festen, selbst gewählten Schlüssel und ein festes Secret (32 Hex-Zeichen, aus „JamPlayer-Libre-“ bzw. „JamPlayer-Secret“ gebildet; kein Geheimnis, keine Zugangsdaten). Der Nutzer meldet sich nur über die Browser-Freigabe an. Reicht das, oder soll man auch bei Libre.fm einen eigenen Schlüssel eintragen können? | Fester Schlüssel. |
| 308 | 2026-12-22 | Y4 Nr. 2 (Regeln) | **Regeln im Detail**: Gemeldet wird ab der Hälfte der Länge, spätestens nach 4 min Hörzeit; Titel unter 30 s nie. Ohne bekannte Länge (außer Radio) gelten 4 min. Hörzeit zählt nur bei laufender Wiedergabe; je Takt höchstens 10 s, damit ein Hänger nicht zählt; Spulen ändert die Hörzeit nicht. Ein Titel zählt je Abspielvorgang einmal (Wiederholung = neuer Vorgang). „Spielt gerade“ geht beim ersten Takt mit dem Titel raus. **Ohne Interpret oder Titel wird nichts gemeldet** (kein Ersatz aus dem Dateinamen). Zeitpunkt (`listened_at`/`timestamp`) ist der Beginn des Hörens. Radio: je ICY-Titel nach 30 s Hören, Interpret und Titel aus „Interpret - Titel“, Album = Sendername; ohne Trennzeichen nichts. Einverstanden? | Wie beschrieben. |
| 309 | 2026-12-22 | Y4 Nr. 4 (Zugangsdaten) | **Secret Service**: nicht umgesetzt. Token, Last.fm-Schlüssel/Secret und Sitzungsschlüssel stehen in `scrobble-credentials.json` neben `settings.json`, mit Rechten 0600 (beim Schreiben über eine Zwischendatei, beim Lesen zu weite Rechte nachgezogen). `settings.json` enthält nur die Schalter und Ausschlüsse. Soll der Secret Service (org.freedesktop.secrets über D-Bus, mit Rückfall auf die Datei) später folgen? | Datei mit 0600. |
| 310 | 2026-12-22 | Y4 Nr. 3 (Warteschlange) | **Warteschlange und Fehler**: Ein Eintrag je Titel und eingeschaltetem Dienst in `$XDG_DATA_HOME/jamplayer/scrobble-queue.json` (höchstens 10 000, die ältesten fallen weg), sofort gespeichert. Gesendet wird im Hintergrund, je Dienst bis zu 50 Titel je Anfrage (ListenBrainz: `single` bei einem, sonst `import`; die Doku erlaubt bis 1000). Netzfehler und HTTP 5xx/429: Wartezeit ab 30 s, verdoppelt bis 1 h; „Jetzt senden“ setzt sie zurück. Anmeldefehler (ListenBrainz 401/403, Audioscrobbler-Codes s. 306): der Dienst pausiert, die Titel bleiben, einmal Hinweis im Meldungsfenster; nach neuer Anmeldung bzw. neuem Token geht es weiter. Ungültig (400/413 bzw. sonstige Codes): diese Anfrage wird verworfen. „Spielt gerade“ wird nicht wiederholt. Einverstanden? | Wie beschrieben. |
| 311 | 2026-12-22 | Y4 Nr. 2 (MPRIS) | **MPRIS-Kennung je ICY-Titel**: Antwort 278 erlaubt eine neue `mpris:trackid` je ICY-Titel. Y4 ändert daran nichts (Kennung je Sender wie bisher); das Scrobbling braucht sie nicht. Soll die Kennung trotzdem je Titel wechseln? | Unverändert. |
| 312 | 2026-12-22 | Y4 Nr. 4/5 (Seite „Scrobbling“) | **Bedienung**: Seite „Scrobbling“ zwischen „Aufnahme“ und „Über“: je Dienst ein Schalter; ListenBrainz-Token über ein Eingabefeld (geprüft mit `validate-token`, Nutzername als Status); Last.fm „API-Schlüssel“ (zwei Eingaben nacheinander) und „Konto“ (Anmelden … → Browser per `xdg-open`, Adresse zusätzlich im Meldungsfenster → „Freigabe abschließen“ → „Name – abmelden“); Libre.fm „Konto“ ebenso; „Radio scrobbeln“ (aus); „Warteschlange: N – jetzt senden“; „Ausschlüsse: N Ordner – wählen …“ (Ordnerauswahl; denselben Ordner erneut wählen = wieder einschließen). Ein Dienst sendet nur, wenn er eingeschaltet ist **und** Zugangsdaten hat. Darunter der Datenschutzhinweis (was an wen geht, IP-Adresse, Ablage der Zugangsdaten). Eingaben im Feld sind sichtbar (keine Sternchen). Reicht das? | Wie beschrieben. |

### Antwort des Spec-Teams zu 306–312 (2026-12-22)

| # | Antwort |
|---|---|
| 306 | Auch für das Spec-Team nicht prüfbar: Last.fm-API-Doku antwortet mit HTTP 402, libre.fm mit 403, das gnu-fm-Repo ist nicht erreichbar. Übergang bleibt; in CHANGELOG/README als „Last.fm/Libre.fm ungetestet gegen den echten Dienst“ führen. ListenBrainz geprüft (listenbrainz.readthedocs.io): `POST /1/submit-listens`, `Authorization: Token …`, `listen_type` single/playing_now/import, höchstens 1000 Listens bzw. 10 240 000 Byte je Anfrage, `GET /1/validate-token`; Regel „half the track or 4 minutes, whichever is lower“ – passt zur Umsetzung. |
| 307 | Einverstanden. |
| 308 | Einverstanden. |
| 309 | Einverstanden (0600-Datei); Secret Service später. |
| 310 | Einverstanden. |
| 311 | Bitte in Y6 nachziehen: neue MPRIS-Track-ID je ICY-Titel (Antwort 278). |
| 312 | Einverstanden. |

Geprüft nach dem Zusammenführen (c428f36): make ci grün (925 Tests).

## Rückfragen zu Y5 „Podcasts“ (2026-12-22, Branch t07-y5; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 313 | 2026-12-22 | Y5 Nr. 2 (Ort) | **Eigenes Fenster statt Bibliotheksbereich**: Die Musikbibliothek ist an Dateien und Tags ausgerichtet; Podcasts brauchen Abos, Status und Downloads. Umgesetzt ist ein eigenes Fenster „Podcasts“ (760 × 560) im Stil des Radio-Browsers: oben „Abonnieren …“, „Aktualisieren“, „OPML-Import …“, „OPML-Export …“; links Abos (Bild, Titel, „N neu · M Folgen“ bzw. Fehler), rechts Folgen (Titel; Datum · Dauer · Staffel/Folge · Status · geladen bzw. Ladefortschritt · explizit), darunter die Beschreibung; unten Statuszeile und „Abspielen“, „Laden“/„Abbrechen“/„Datei löschen“, „Gehört“/„Ungehört“, „Abo entfernen“ (zweiter Klick bestätigt), „Schließen“. Doppelklick/Eingabe spielt, ↑/↓ Folgen, Bild↑/↓ Abos. Öffnen über das Hauptmenü „Podcasts …“ (Strg+Umschalt+P, belegbar), Abonnieren über „Podcast abonnieren …“ im Hauptmenü bzw. Einfg im Fenster (kein eigenes globales Kürzel: ein 22. Eintrag passt nicht mehr auf die Seite „Tastenkürzel“). Einverstanden? | Eigenes Fenster. |
| 314 | 2026-12-22 | Y5 Nr. 1 (Ablegen) | **Feed-Adresse ablegen**: Ein abgelegter Text gilt als Feed, wenn er mit `http(s)://` beginnt und der Pfad auf `.rss`, `.xml`, `.atom` oder `.rdf` endet oder „feed“, „rss“ bzw. „podcast“ enthält – außer bei Audio- und Playlist-Endungen. Alles andere geht wie bisher in die Playlist. Reicht die Faustregel (ohne Abruf vorab)? | Faustregel. |
| 315 | 2026-12-22 | Y5 Nr. 3/5 (Spulen beim Streamen) | **Wann ist eine Adresse spulbar?** Antwortet der Server mit 200, bekannter Länge (`Content-Length` > 0) und ohne ICY-Angaben (`icy-*`, `ice-audio-info`, `ICY 200 OK`), behandelt JamPlayer die Adresse als Datei: Länge aus dem Dekoder, Spulen über `Range: bytes=N-` (206 mit `Content-Range`); kleine Sprünge vorwärts (bis 256 KiB) werden vorgelesen statt neu angefragt. Ohne `Range`-Unterstützung (200 statt 206) liest JamPlayer bis zur Stelle vor. Das gilt für alle solchen Adressen, nicht nur für Podcasts (vorher: keine Länge, kein Spulen). Spulen wirkt nur auf den gerade spielenden Strom; ein Sprung während des Verbindens (gemerkte Position) wird nach dem Verbinden ausgeführt. Einverstanden? | Wie beschrieben. |
| 316 | 2026-12-22 | Y5 Nr. 3 (Abspielen) | **Abspielen über die Playlist „Podcasts“**: „Abspielen“ hängt die Folge an die Playlist „Podcasts“ (bei Bedarf angelegt; eine vorhandene Zeile mit derselben Adresse bzw. Datei wird wiederverwendet und auf die geladene Datei umgestellt) und startet sie – von der Platte, wenn geladen, sonst gestreamt. Titel = Folge, Interpret und Album = Abo. Das Bild des Abos bzw. der Folge erscheint als Cover über den Logo-Speicher des Radio-Browsers (PNG/JPEG/ICO bis 512 KiB). Einverstanden, oder soll eine Folge ohne Playlist spielen? | Playlist „Podcasts“. |
| 317 | 2026-12-22 | Y5 Nr. 3 (Position, gehört) | **Position und „gehört“**: Gemerkt wird die Position der laufenden Folge ab 2 s; gespeichert alle 10 s, bei Pause, Stopp, Wechsel und Programmende. Beim nächsten Abspielen wird sie angesprungen (nicht bei gehörten Folgen). Ab 95 % der Länge (aus dem Dekoder, sonst aus `itunes:duration`) oder am Ende gilt die Folge als gehört, die Position fällt auf 0. „Gehört“/„Ungehört“ von Hand setzt den Status (Ungehört = neu, Position 0). Status „angefangen“ = Position > 0. Einverstanden? | Wie beschrieben. |
| 318 | 2026-12-22 | Y5 Nr. 4 (Aktualisieren) | **Aktualisieren und „neu“**: Beim Start (wenn es Abos gibt) und danach alle N Stunden (Vorgabe 6; 0 = nur von Hand) werden alle Abos im Hintergrund abgerufen, mit `If-None-Match`/`If-Modified-Since` (304 = unverändert). Beim ersten Abruf eines Abos sind alle Folgen „neu“; „Neueste Folge laden“ lädt nur die neueste und nur, wenn sie bei diesem Abruf hinzukam. Folgen, die aus dem Feed verschwinden, bleiben, wenn sie geladen oder angefangen sind, sonst fallen sie weg. Kennung einer Folge: `guid`/`id`, sonst die Adresse der Datei. Einverstanden? | Wie beschrieben. |
| 319 | 2026-12-22 | Y5 Nr. 3/4 (Dateien) | **Ablage und Löschen**: Abos und Zustand in `$XDG_DATA_HOME/jamplayer/podcasts.json`; Folgen unter `…/jamplayer/podcasts/<Abo>/<JJJJ-MM-TT Titel>.<Endung>` (Ordner- und Dateinamen bereinigt, eindeutig). Gelöscht wird nur innerhalb dieses Ordners (Pfad vorher aufgelöst): beim Aufräumen (gehörte, geladene Folgen älter als N Tage seit „gehört“), bei „Datei löschen“ und beim Entfernen eines Abos (danach der leere Ordner). Abbrechen eines Downloads löscht die `.part`-Datei; nach einem Netzfehler bleibt sie und das nächste Laden setzt mit `Range` fort. Einverstanden? | Wie beschrieben. |
| 320 | 2026-12-22 | Y5 Nr. 1 (Feeds) | **Feed-Lesen im Detail**: Zeichensatz aus BOM, sonst aus der XML-Deklaration (über `encoding_rs`), sonst UTF-8 mit Rückfall Windows-1252. Einträge ohne Audiodatei (`enclosure`, `media:content`, Atom `link rel="enclosure"`) werden übersprungen; relative Adressen gegen die Feed-Adresse aufgelöst. Beschreibung: `content:encoded`, sonst das erste von `description`, `summary`, `itunes:summary`; HTML wird zu Klartext (Absätze und Zeilenumbrüche bleiben, Listenpunkte als „•“, Skripte/Stile entfallen, Entitäten aufgelöst). Datum: RFC 2822 (auch ohne Wochentag), RFC 3339, `JJJJ-MM-TT`. Dauer: Sekunden, `M:SS`, `H:MM:SS`. Feeds über 16 MiB werden abgelehnt. Einverstanden? | Wie beschrieben. |

### Antwort des Spec-Teams zu 313–320 (2026-12-22)

Einverstanden (313–320). Zusätzlich für Y6: Seite „Tastenkürzel“ scrollbar machen (LayoutScrollView aus W4),
damit weitere Kürzel passen; danach Kürzel für „Podcast abonnieren …“ nach Vorschlag. BUG-023 in Y6 beheben.

Geprüft nach dem Zusammenführen (2edd2a9): make ci grün (942 Tests).

## Rückfragen zu Y6 „Nachbesserungen für 0.7.0“ (2026-12-22, Branch t07-y6; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 321 | 2026-12-22 | Y6 Nr. 2 (Kürzel) | **Kürzel für „Podcast abonnieren …“**: Strg+Umschalt+A (A wie „abonnieren“; frei, Strg+A bleibt „alles auswählen“). Neue Aktion `podcast_subscribe` auf der Seite „Tastenkürzel“, im Hauptmenü neben dem Eintrag angezeigt. Einverstanden? | So umgesetzt (`keys.rs` ACTIONS, 22 Einträge). |
| 322 | 2026-12-22 | Y6 Nr. 2 (Bildlauf) | **Seite „Tastenkürzel“ mit Bildlauf**: Das Einstellungsfenster ist kein Skin-Formular, daher keine `LayoutScrollView`, sondern eine eigene senkrechte Leiste (10 px) nach dem Vorbild des Bildlaufs aus W4: Zeilen 18 px, Mausrad 3 Zeilen, Ziehen des Schiebers, Klick in die Leiste blättert eine Seite. Die beiden Knöpfe („Vorgaben wiederherstellen“, „Globale Kürzel neu zuordnen …“) und der Hinweis stehen fest über der Fußzeile; nur die Liste läuft. Beim Aufnehmen per Tastatur wird die gewählte Zeile sichtbar gerollt. Einverstanden? | So umgesetzt (`settingswin.rs`). |
| 323 | 2026-12-22 | Y6 Nr. 3, Antworten 278/311 | **MPRIS-Track-ID je Titel**: Bei Radio mit Stromtitel (ICY oder HLS) ist die Track-ID `/org/jamplayer/Track/<n>` mit n = 2⁶³ + (Eintrag-Kennung mod 2³⁹) · 2²⁴ + (Zahl der Titelwechsel mod 2²⁴); ohne Stromtitel die bisherige ID des Eintrags. Jeder Titelwechsel erzeugt so eine neue ID (auch wenn derselbe Titel wiederkommt); `SetPosition` mit einer alten ID wird ignoriert. Scrobbling beobachtet je (Eintrag, Track-ID, Titel); ein wiederkehrender Titel zählt also als neues Hören. Einverstanden? | So umgesetzt (`radio.rs` `title_id`, `desktop.rs`, `scrobctl.rs`). |
| 324 | 2026-12-22 | Y6 Nr. 4, Antwort 295 | **`acPlayerRadioCaptureSingleTrack`** [UNBESTÄTIGT]: Aktion nur bei einem Radiostrom verfügbar (`Action` 1), `State` 1 nur während einer solchen Aufnahme. Start: ab der hörbaren Stelle, ohne „angefangenen ersten Titel verwerfen“, Dateiname nach der Vorlage wie beim Aufteilen, Format nach den Einstellungen. Ende: beim nächsten Titelwechsel (roh sofort, Ogg an der ersten Seite des neuen Titels), oder von Hand. Läuft schon eine Aufnahme, beenden beide Aktionen sie. Ohne Stromtitel läuft die Aufnahme bis zum Beenden von Hand. Einverstanden? | So umgesetzt (`record.rs` `single`, `menus.rs`, `playback.rs`). |
| 325 | 2026-12-22 | Y6 Nr. 6, Antwort 299 | **Radio-Browser über SRV**: Erste Quelle ist der SRV-Eintrag `_api._tcp.<Name>` über den eigenen DNS-Leser (`dns.rs`, Typ 33). Die Ziele werden kleingeschrieben, doppelte entfernt und zufällig gemischt; Priorität und Gewicht werden nicht weiter ausgewertet, der Port aus dem Eintrag bleibt unbeachtet (HTTPS 443). Liefert SRV nichts, gilt der bisherige Weg (Rückwärtsauflösung, dann `/json/servers`). Einverstanden? | So umgesetzt (`radiobrowser.rs` `discover`). |
| 326 | 2026-12-22 | Y6 Nr. 7, Antwort 287 | **„Radio“ übersetzbar**: Gruppenname in der Playlist aus `pl.group.radio`, Name der Playlist für „Sender speichern“ aus `pl.radio` (de/en beide „Radio“). Als Radio-Playlist gilt eine mit dem übersetzten Namen oder mit dem Namen „Radio“, damit vorhandene Playlists weiter erkannt werden. Einverstanden? | So umgesetzt (`playback.rs` `RADIO_GROUP`, `menus.rs` `is_radio_playlist`). |
| 327 | 2026-12-22 | Y6 Nr. 5, Antworten 281/282 | **HLS: fMP4 und AES-128 im Detail**: fMP4 nur mit AAC-LC; der Initialisierungsabschnitt (`#EXT-X-MAP`, auch `BYTERANGE`) wird einmal und bei jeder Änderung neu geladen, die Rahmen aus `moof`/`trun`/`mdat` bekommen ADTS-Köpfe. HE-AAC, andere Tonformate, `enca` (CENC) und `SAMPLE-AES` werden mit Meldung abgelehnt. AES-128-CBC mit PKCS7; Schlüssel von der `URI` (genau 16 Byte, bis zu 16 Schlüssel im Speicher), IV aus dem Tag, sonst die Folgenummer als 128-Bit-Zahl; ein verschlüsselter Initialisierungsabschnitt braucht ein IV. Mit echten AAC-Rahmen ist die Wiedergabe aus fMP4 nicht getestet (kein AAC-Kodierer im Container); getestet ist der ausgepackte Strom bytegenau. Einverstanden? | So umgesetzt (`fmp4.rs`, `hls.rs`, `hlslive.rs`). |
| 328 | 2026-12-22 | Y6 Nr. 8, Antwort 271 | **Bibliothek: rechter Abstand**: Ohne `RowContentOffsets` gilt rechts derselbe Abstand wie links (Tabelle 4 px, Baum 3 px); die Kürzung mit „…“ endet so weit vor dem Spalten- bzw. Zeilenrand. Mit `RowContentOffsets` unverändert (§3.1). Einverstanden? | So umgesetzt (`lists.rs` `ml_default_offsets`). |
| 329 | 2026-12-22 | Y6 Nr. 8, Antwort 271 | **Bibliothek: Indexbuchstabe**: Aus den vorhandenen Specs lässt sich die Lage nicht sicher ableiten; die Content Offsets von `AlphabeticIndexCell` bei Pandemic darf ich nicht einsehen. **Vorschlag:** Buchstaben linksbündig ab dem linken Innenabstand B der Zellentextur `AlphabeticIndexCell`; ist B links 0 (oder fehlt die Textur), 3 px hinter dem Zellenbeginn. `*` bleibt mittig. Die Zellen schließen weiter direkt an `*` an. Bitte prüfen, ob B links von `AlphabeticIndexCell` bei Pandemic 3 ist (dann passt die Regel ohne Rückfall). Ruhezustand unverändert (keine Buchstaben). | Vorschlag so umgesetzt (`lists.rs` `ML_INDEX_LETTER_INSET`, `index_letter_rect`). |
| 330 | 2026-12-22 | Y6 Nr. 9 (Opus) | **Opus-Wiedergabe – Bericht und Vorschlag.** Geprüft über crates.io (Stand 2026-12-22): *Reines Rust:* `opus-pure` 0.2.6 (BSD-3-Clause, seit 2026-08, keine Abhängigkeiten), `rusty-opus` 1.2.1 (BSD-3-Clause, seit 2026-07), `opus-decoder` 0.1.1 (MIT OR Apache-2.0, seit 2026-03, ohne `unsafe`), `symphonia-opus` 0.1.3 (MPL-2.0, seit 2026-11, passt zu `symphonia-core` 0.6.1), `opus1` 0.3.0 (BSD-3-Clause, seit 2026-10, braucht Rust 1.98). Alle sind jünger als ein Jahr, Versionen 0.x bzw. ein schneller Sprung auf 1.x, je ein einzelner Betreuer; ihre Konformitätsangaben (RFC 6716/8251) kann ich ohne die Testvektoren nicht prüfen. Das werte ich als **nicht reif** – daher nichts umgesetzt. *FFI:* libopus (BSD-3-Clause, Paket `libopus0`/`libopus-dev`) über die Crate `opus` 0.4 (seit 2016, verbreitet) bzw. eine eigene kleine FFI wie bei libasound; das wäre eine C-Abhängigkeit außerhalb der Systemschnittstellen (PLAN §6), also Entscheidung des Projektinhabers. **Vorschlag:** (a) jetzt libopus über FFI in einem abgegrenzten Modul (Ogg-Opus über das vorhandene Ogg-Lesen, Dekoder libopus), `.deb` Depends `libopus0`, AppImage bündelt sie; oder (b) abwarten und `symphonia-opus` bzw. `opus-decoder` in einem späteren Auftrag erneut bewerten, mit eigenen Vergleichstests gegen Dateien aus dem eigenen Konverter. Welcher Weg? | Bis zur Entscheidung: Opus-Dateien werden beim Abspielen wie bisher als nicht unterstützt gemeldet; der Konverter schreibt Opus weiter. |

### Antwort des Spec-Teams zu 321–330 (2026-12-22)

| # | Antwort |
|---|---|
| 321–328 | Einverstanden. |
| 329 | Geprüft (`spec-ref/shots/ref/mlc/cmp4.png`, Pandemic): Indexbuchstabe und Kürzung stimmen jetzt mit der Referenz überein; Regel als Vorschlag beibehalten. |
| 330 | **Entscheidung des Projektinhabers:** vorerst kein Opus-Abspielen, keine neue C-Abhängigkeit; reine Rust-Dekoder in einem späteren Meilenstein erneut bewerten. In CHANGELOG als bekannte Grenze. |

Geprüft nach dem Zusammenführen (679c108): make ci grün (955 Tests).

## Rückfragen zu Z1 „Schreibgeschützter Inspektor“ (2026-12-23, Branch t08-z1; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 331 | 2026-12-23 | skin-editor-properties.md (Vorgaben) | **Welche Vorgaben werden verglichen?** Die Spec nennt Werte unterschiedlicher Sicherheit. | Vorgabe nur, wenn die Spec sie nennt; sonst „unbekannt“ (nie geraten). `[OCR?]`-Werte werden mit „[OCR?]“ angezeigt und nicht verglichen. Zusammengesetzte Vorgaben `(TASE…)`, Bildgrößen der Vorlage (`20x21`) und `No Image` gelten als nicht vergleichbar (keine Hervorhebung). Abgeschnittene Namen (`…[abgeschnitten]`) passen per Präfix. Die Tabelle steht in `apps/jam-skin-editor/src/defaults_table.rs`; ein Test prüft sie gegen die Spec. |
| 332 | 2026-12-23 | Z1 Nr. 3 (Gruppen) | **Gruppierung nach Basisklasse** – die Spec nennt keine Basisklassen. | Gruppen aus der Tabelle abgeleitet: Abschnitt der Klasse (`TASE…`, nur ihre eigenen Eigenschaften), „Gemeinsam: Steuerelemente“ (in allen Klassen mit `PlaceInfo`), „Gemeinsam: alle Elemente“ (in allen Klassen), „Weitere (nicht in der Spec der Klasse)“ für im Skin gesetzte Eigenschaften ohne Spec-Eintrag, „Ereignisse“ (Spec-Ereignisse und im Skin gesetzte `On…`). Bitte echte Basisklassen nachtragen, falls bekannt. |
| 333 | 2026-12-23 | skin-editor-properties.md (`Name`, `ZOrder`) | **Instanzwerte**: `Name` und `ZOrder` vergibt der Original-Editor je Element. | Sie werden angezeigt, aber nie als abweichend hervorgehoben. |
| 334 | 2026-12-23 | Z1 Nr. 3 (Typ) | **Typ der Eigenschaft** – die Spec nennt keine Typen. | Typ abgeleitet aus Name, Vorgabe (ohne `[OCR?]`-Werte) und Wert: Ereignis (`On…`), Verknüpfung (`Bindings`), Farbe (Name mit „Color“), Schrift (Name mit „Font“), Bild (`Skin…`, `Texture`), Zusammengesetzt (`(TASE…)` oder Untereigenschaften), Bool, Zahl, Liste (Zahlen mit Komma, Klammern), Aufzählung (Präfix in Kleinbuchstaben + Großbuchstabe, z. B. `laClient`), sonst Text. Bitte Typen in der Spec ergänzen, wenn sie beobachtbar sind. |
| 335 | 2026-12-23 | skin-object-model.md §4 (Farben) | **Farbvergleich**: Der Skin speichert Farben dezimal (vorzeichenlos oder negativ als 32 Bit), die Spec nennt `AARRGGBB`. | Anzeige und Vergleich hexadezimal (`FF204080`), eine Untereigenschaft `Value` gilt als Wert. Vorgabe `None`: jede gesetzte Farbe weicht ab; andere nicht-hexadezimale Vorgaben werden nicht verglichen. |
| 336 | 2026-12-23 | Z1 Nr. 1 (Formate) | **Stufe 1 (ACS2, ACS3 Variante A)** lässt sich nur teilweise umwandeln. | Der Inspektor öffnet, was `migrate_skin` umwandelt (ACS5, ACS4, ACS3 B); bei „nicht unterstützt“ erscheint die Meldung im Fenster. Gezeigt werden die Eigenschaften **nach** der Umwandlung (also ggf. umbenannte/ergänzte Werte), nicht die Originaldatei. |
| 337 | 2026-12-23 | skin-editor-properties.md (doppelte Abschnitte) | **`ScrollBar`/`Slider` mit zwei Abschnitten** (waagrecht/senkrecht). | Der Abschnitt wird nach `Orientation` des Elements gewählt (`oVertical` → senkrechter Abschnitt), sonst der erste. |
| 338 | 2026-12-23 | Z1 Nr. 4/5 (Vorschau, Rückverweise) | **Vorschau und „wird verwendet von“** | Vorschau 1:1 über einem Schachbrett (8 px), Rahmen um das gewählte Element (rot/weiß, außen) wird im Fenster gezeichnet, nicht ins Ruhebild. Klick wählt das tiefste sichtbare Element (bei Gleichstand das spätere). Rückverweise: jeder Wert (`value`, `link`) in Formularen und Schema, der dem Ressourcennamen gleicht (ohne Groß-/Kleinschreibung, auch ohne Endung); Schriften zusätzlich über die Familie im ersten Feld einer Schrift-Eigenschaft. Layouts erscheinen nicht in der Ressourcen-Liste (sie sind die Formulare im Baum). |
| 339 | 2026-12-23 | Z1 Nr. 6/7 (Oberfläche, Testdaten) | **Oberfläche und Testdaten** | Eigenes Fenster im Stil von Konverter/Einstellungen (Farben und Schrift der Menü-Vorgabe); die Zeichenhilfen sind im Editor nachgebaut, weil die des Players im Binär-Crate privat sind (gemeinsame UI-Bibliothek ggf. später). `testdata/own/` gibt es nicht; der Testskin wird im Testcode mit dem ACS5-Schreiber erzeugt (`apps/jam-skin-editor/src/testskin.rs`), ACS3/ACS4 mit dem Byte-Builder aus den Tests von jam-skin-format. |

### Antwort des Spec-Teams zu 331–339 (2026-12-23)

Einverstanden (331–339). Zu 336: ACS2/ACS3 A bleiben vorerst außen vor. Zu 339: gemeinsame
Zeichenhilfen in Z2 in eine Bibliothek (z. B. `jam-ui`) auslagern, wenn es den Player nicht verändert;
sonst Rückfrage. Spec-Team hat den Inspektor mit einem mitgelieferten Fremdskin (Pandemic) im
Referenz-Xvfb geöffnet (`spec-ref/shots/ref/se/jam-z1.png`, nicht im Repo): 10 Formulare,
183 Elemente, 283 Ressourcen; Vorschau des Hauptformulars entspricht dem Ruhebild.

Geprüft nach dem Zusammenführen (c6d7848): make ci grün (967 Tests).

## Rückfragen zu Z2 „Bearbeiten mit Undo/Redo, Speichern als ACS5“ (2026-12-23, Branch t08-z2; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 340 | 2026-12-23 | skin-object-model-katalog.md §A | **Werte für Aufzählungen und Art der Eigenschaft** – E0 nennt keine Typen. | Der Katalog (Wertarten, Aufzählungswerte, Untereigenschaften) ist als Tabelle `apps/jam-skin-editor/src/catalog_table.rs` übernommen (Test gegen die Spec). Werte einer Aufzählung: Katalog der Klasse, dann gleichnamige Eigenschaften anderer Klassen, dazu Vorgaben aus E0 und der aktuelle Wert. Katalog-Art „text“ zählt schwächer als eine am Wert erkannte Aufzählung/Zahl. |
| 341 | 2026-12-23 | skin-editor-properties.md („Wertebereiche … noch nicht erhoben“) | **Wertebereiche** fehlen in E0. | Zahlen: jede 32-Bit-Ganzzahl. Bekannte Regeln aus dem Objektmodell: `PlaceInfo.anchors` je 0/1, `Size` nicht negativ, Schriftgröße nicht 0, Farben `AARRGGBB`/`RRGGBB`. Ungültige Eingaben werden nicht übernommen, die Begründung steht unter dem Feld. Bitte Bereiche nachtragen, sobald erhoben. |
| 342 | 2026-12-23 | Z2 Nr. 2 (Element anlegen) | **Vorgaben eines neuen Elements** und angebotene Klassen. | Klassen: die Klassen aus E0 (ohne `TASE`) und die Hintergrundklassen `Layout…` des Katalogs. Neues Steuerelement: `PlaceInfo` mit Ankern 1,1,0,0, Abständen 0,0,0,0, Größe 40×20; Hintergrundobjekt: `Alignment = laClient`. Alle anderen Eigenschaften bleiben ungesetzt (= Vorgabe). Name = Klasse, bei Bedarf mit Zahl (eindeutig im Formular). Ziel: in das gewählte Hintergrundobjekt/Formular, bei gewähltem Steuerelement dahinter. |
| 343 | 2026-12-23 | Z2 Nr. 2 (Umbenennen) | **Verweise auf Elementnamen** – welche Stellen sind „bekannt“? | Nachgezogen wird nur `link Source` (Bindungen) im selben Formular; Namen sind ohne Groß-/Kleinschreibung eindeutig, erlaubt sind Buchstabe/`_` am Anfang, dann Buchstaben, Ziffern, `_`. Formulare werden nicht umbenannt. Weitere Verweisorte (Skripte, Ausdrücke) bitte benennen. |
| 344 | 2026-12-23 | Z2 Nr. 2 (Formular anlegen) | **Aufbau eines neuen Formulars** | Neue Layout-Ressource (SXML) mit einem `LayoutContainer` (`laClient`, `SizeMinimal = 200,100`) und Eintrag `<form name=…>` im Schema; Löschen entfernt beides. Der Name darf keiner vorhandenen Ressource gleichen. |
| 345 | 2026-12-23 | Z2 Nr. 5 (Round-Trip) | **„inhaltsgleich“** | Der ACS5-Schreiber verschlüsselt mit einem zufälligen Schlüssel; gespeicherte Dateien sind daher nicht bytegleich, aber gleich nach dem Lesen (Ressourcen nach Art, Name, Daten). Geänderte Layouts werden in ihrer Kodierung (SXML/BXML/Text) zurückgeschrieben; unveränderte Ressourcen bleiben unangetastet. ACS4/ACS3-Quellen werden immer als neue `.acs5` gespeichert (Hinweis, „Speichern unter“ mit Vorschlag `<Name>.acs5`); die Quelle bleibt unverändert. Schreiben über Temp-Datei im Zielordner, `fsync`, Umbenennen. |
| 346 | 2026-12-23 | Z2 Nr. 3 (Zusammenfassen) | **Wann werden Eingaben zusammengefasst?** | Alle Eingaben in ein Feld, solange dessen Editor offen ist, bilden einen Schritt (Vorschau läuft sofort mit). Übernehmen schließt den Schritt; Abbrechen (Escape) nimmt die Eingaben dieses Editors zurück. Der Name wird erst beim Übernehmen geprüft und umbenannt. Nach dem Speichern beginnt immer ein neuer Schritt. Die Liste ist unbegrenzt. |
| 347 | 2026-12-23 | Z2 Nr. 1/4 (Bedienung, Vorschau) | **Bedienung und Umfang** | Editor unter dem Inspektor (Übernehmen, Auf Vorgabe zurücksetzen, Abbrechen); Menüs „Datei“ und „Bearbeiten“ (mit Schrittname). Tab wechselt Liste/Inspektor, F4 Struktur/Ressourcen (bisher Tab; das Fenster-API kennt kein F6). Schrift: Kurzform `Name,Farbe(BGR),Höhe,Stilbits` (kursiv 1, fett 2, unterstrichen 4, durchgestrichen 8) bzw. Untereigenschaften `Name/Height/Color/Style`. Die Vorschau baut nur geänderte Formulare neu (bei Schema-Änderung alle). Bindungen (`Bindings`) sind noch nicht bearbeitbar; „Spieler zeigt die Änderung“ wird über die Engine geprüft (dieselbe, die der Player nutzt). Die Zeichenhilfen (339) liegen jetzt in `crates/jam-ui`, Player und Editor nutzen sie; die Bildtests des Players sind unverändert grün. |

### Antwort des Spec-Teams zu 340–347 (2026-12-23)

Einverstanden (340–347). Zu 341: Wertebereiche liefert das Spec-Team mit der E0-Fortsetzung nach;
bis dahin bleibt die Übergangslösung. Zu 343: Verweise auf Elementnamen in Skripten in Z5 prüfen.
Bindungen bearbeiten: in Z5 zusammen mit dem Skript-Editor (Ausdrucks-Parser vorhanden).

Geprüft nach dem Zusammenführen (e9309da): make ci grün (993 Tests).

## Rückfragen zu Z3 „Ressourcen-Repository“ (2026-12-23, Branch t08-z3; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 348 | 2026-12-23 | skin-image-formats.md §4 (ACLIMG32), skin-resources.md §4 | **Speicherformat importierter Bilder** – welche Chunks und Einstellungen erwartet ACS5 bei neuen Bildern? | PNG/JPEG/BMP werden in ACLIMG32 (Ressourcentyp 1) umgewandelt: PARGB-Zeilen von oben, `bitz` (komprimiert), Format 3 bei Alpha < 255 sonst 2, `layt` mit einem Einzelbild (waagrecht), `draw` nach der Schreiberregel für neue Bilder (Flags Bit 0, Stretch, Ränder 0), `XDPI` 96; kein `fram`/`ifam`. ACLIMG32-Dateien (z. B. aus dem Export im Originalformat) werden unverändert übernommen. Ränder (9-Slice), Kacheln und mehrere Einzelbilder stellt man danach im Inspektor bzw. später im Texturdialog ein. JPEG: Graustufen, RGB und Adobe-CMYK (invertiert); progressiv nur, soweit `jpeg-decoder` es liest. Grenze wie beim Lesen (`MAX_PIXELS`). |
| 349 | 2026-12-23 | skin-resources.md §1 (Schlüssel Art + Name) | **Eindeutige Namen** – sind Bild, Bildbeschreibung und Bitmap ein Namensraum? | Name = Dateiname ohne Endung. Eindeutig ohne Groß-/Kleinschreibung innerhalb einer Gruppe: Bilder (1), Bildbeschreibungen (2) und Bitmaps (5) zusammen, weil Elemente sie mit demselben Wert verweisen; Schriften, Skripte, Layouts, Sprachen je für sich. Nicht erlaubt: leer, Steuerzeichen, `/ \ : * ? " < > |`. Bei Konflikt fragt der Editor: Ersetzen (Inhalt neu, Name bleibt), Umbenennen (Vorschlag: Ziffern am Ende weg, dann 2, 3, …; Vorgabe), Überspringen (nur diese Datei). Gleiche Namen innerhalb eines Imports werden ohne Frage durchnummeriert. Ein Import ist ein Schritt im Verlauf. |
| 350 | 2026-12-23 | skin-resources.md §5 (Schriften) | **Welche Schriftdateien?** | Nur TrueType (`00 01 00 00`/`true`), geprüft mit `ttf-parser`; OpenType mit CFF (`OTTO`) und Sammlungen (`ttcf`) werden mit Begründung abgelehnt, weil ACS5 laut Spec TrueType enthält. Name = Dateiname ohne Endung; Verweise laufen über den Familiennamen (Rückverweise wie in 338). |
| 351 | 2026-12-23 | skin-script-runtime.md (FSXMLBIN) | **Skripte importieren** – der Editor hat noch keinen Übersetzer. | Nur fertige FSXMLBIN-Skripte (geprüft mit dem Leser); Quelltext (`.pas`, `.script` als Text) wird mit Hinweis abgelehnt. Übersetzen kommt mit dem Skript-Editor (Z5). |
| 352 | 2026-12-23 | Z3 Nr. 5 („möglicherweise genutzt“), skin-script-runtime.md §2.1 | **Wann gilt eine Ressource als möglicherweise genutzt?** | Ohne Verweis, aber: Sprachdatei (immer); Skript mit dem Namen eines Formulars (Formularskript); unbekannte Art; DPI-Variante (`-120`, `-144`, `-192`) eines vorhandenen Bilds; Bild/Bildbeschreibung gleichen Namens wie eine benutzte; Name enthält eine Zeichenkette aus einem Skript (mind. 3 Zeichen) oder umgekehrt. Diese erscheinen in „Ungenutzte finden“ mit Grund, sind aber nicht wählbar; der Filter „Ungenutzt“ zeigt sie nicht. Bitte weitere Namenskonventionen der Engine nennen. |
| 353 | 2026-12-23 | Z3 Nr. 4 (Umbenennen) | **Welche Verweise werden nachgezogen?** | Alle Eigenschaftswerte (`value`, `link`) in Formularen, Bildbeschreibungen und im Schema, die dem alten Namen gleichen (ohne Groß-/Kleinschreibung, auch ohne Endung, wie in 338); die geänderten Stellen werden als Liste gezeigt. Bindungen verweisen auf Elemente/Aktionen, nicht auf Ressourcen. Schriften: Verweise über den Familiennamen bleiben (Hinweis). Skripte und Formularskripte werden nur gemeldet (Zeichenkette im Skript, Formularskript läuft nach Umbenennen nicht mehr). Ein Schritt im Verlauf. |
| 354 | 2026-12-23 | Z3 Nr. 2 (Export) | **Exportformate** | Bilder und Bitmaps: PNG (Pixel wie die Engine sie liest, ungemultipliziert) oder Original (`.img` = ACLIMG32-Bytes, `.bmp`); Bildbeschreibungen und Layouts als Text-XML (`.xml`); Schriften `.ttf`, Skripte `.script` (FSXMLBIN), Sprachen `.lng`, sonst `.bin` – jeweils die Bytes der Ressource. „Alle exportieren“ schreibt alle außer Layouts (PNG für Bilder) in einen Ordner; gleiche Dateinamen bekommen `_2`, `_3`. |
| 355 | 2026-12-23 | Z3 Nr. 3/6/7 (Ersetzen, Abhängigkeiten, Filter) | **Bedienung** | Menü „Ressourcen“ (Importieren Strg+I, Ersetzen, Exportieren Strg+E, Original, Alle Strg+Umschalt+E, Umbenennen F2, Löschen Entf, Ungenutzte finden, Nur ungenutzte zeigen); in der Ressourcenliste Einfg/Entf/F2. Ablegen: Skin-Dateien werden geöffnet, alle anderen importiert. Ersetzen nimmt nur dieselbe Namensgruppe (Bild durch Bild usw.; nicht Bildbeschreibungen/Sprachen). Rückverweise im Inspektor springen in den Baum, „Verwendete Ressourcen“ eines Elements in die Liste (Klick oder Tab + Enter). Ungenutzte erscheinen in der Liste gedämpft, möglicherweise genutzte mit „?“. Nach jeder Änderung baut die Vorschau die betroffenen Formulare mit der Engine neu (auch bei geänderten Bildern/Schriften). |

### Antwort des Spec-Teams zu 348–355 (2026-12-23)

Einverstanden (348–355). Zu 352: Weitere feste Namenskonventionen sind in den Specs nicht belegt;
die Regeln aus dem Vorschlag bleiben (zusätzlich Ressourcen-IDs der Form `Skin.Fonts.*` aus
`skin-object-model.md` §3 als „möglicherweise genutzt“ werten, falls noch nicht). Das Spec-Team
ergänzt bei Befund. BUG-024 (Textmessung) in Z4 klären und beheben.

Geprüft nach dem Zusammenführen (9ab04a0): make ci grün (1011 Tests).

## Rückfragen zu Z4 „Textur-Editor“ und BUG-024 (2026-12-23, Branch t08-z4; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 356 | 2026-12-23 | skin-text.md §5.1 (Textmaß M), BUG-024 | **Messen für Editor/Dialoge:** M (gehintete Kontur-Vorschübe + k) ist breiter als die gezeichneten Zeichen (Bitmap-Strike bzw. gehintete Vorschübe ohne k). Welche Breite gilt für Schreibmarke, Unterstreichung und Spalten außerhalb von Skins? | Neue Engine-Funktion `text::drawn_width` = min(Summe der gezeichneten Vorschübe, M); `jam_ui::measure` (Editor, Player-Dialoge) nutzt sie. M bleibt für Ausrichtung und Beschnitt in Skins unverändert (Player-Bildtests unverändert grün). |
| 357 | 2026-12-23 | skin-image-formats.md §2/§4 (`layt`, `draw`), DPI-Varianten | **Was gilt für alle DPI-Varianten, was je Variante?** Die Spec nennt B, C, D (Inhaltsversatz, Kachelrichtung, Kachelbereiche) je Variante. | Einzelbildzahl, Anordnung und Stretch-Modus werden beim Ändern auf alle vorhandenen Varianten übertragen (dabei zu große Ränder einer Variante gekürzt); Ränder, Inhaltsversatz, Kachelrichtung und -bereiche gelten je Variante. Grenzen: links + rechts ≤ Einzelbildbreite, oben + unten ≤ Einzelbildhöhe, Kachelbereiche innerhalb des Einzelbilds. |
| 358 | 2026-12-23 | skin-image-formats.md §4 (`fram`/`ifam`) | **Tabellen bei geänderter Einzelbildzahl** – Länge hängt von n ab. | `fram`/`ifam` werden auf die neue Länge gebracht: vorhandene Einträge bleiben, neue bekommen bei einfarbigen Einzelbildern deren Farbe, sonst 0. `draw`-Flags nach der Schreibregel (Bit 0; Bit 1 bei Rändern ≠ 0; Bit 2 bei Kachelbereichen), höhere Bits bleiben erhalten; fehlendes `XDPI` wird 96. |
| 359 | 2026-12-23 | skin-image-formats.md §4.7 (XDPI), skin-resources.md (imageSet) | **Variante importieren** | Datei (PNG/JPEG/BMP/ACLIMG32) für eine fehlende Stufe 120/144/192 wählen (DPI-Taste im Textur-Editor). Die neue Ressource heißt `Name-dpi`, übernimmt Einzelbildzahl, Anordnung und Stretch-Modus; Ränder, Versatz und Kachelbereiche werden mit dpi/XDPI der Basis skaliert (gerundet), XDPI = dpi. Passt die Größe nicht zu den Grenzen aus 357, wird abgelehnt. Gleichzeitig wird die Bildbeschreibung (Typ 2, SXML, Name der 96-dpi-Variante) angelegt bzw. ergänzt, Einträge aufsteigend. Export einer Variante = Export der Bildressource (PNG/Original). Ein Import ist ein Schritt. |
| 360 | 2026-12-23 | skin-script-runtime.md (Animator) | **Woher kommt der Takt einer Animation?** Im Bild steht keiner. | `AnimationInterval` (ms) eines `Animator`/`TASEAnimator`, dessen `Skin` das Bild (oder eine seiner DPI-Varianten) nennt; sonst wird das gemeldet und die Vorschau läuft auf Wunsch mit 100 ms. Abgespielt wird nur in der Vorschau (alle Einzelbilder der Reihe nach, wiederholt). |
| 361 | 2026-12-23 | Z4 (Bedienung) | **Bedienung und Umfang des Textur-Editors** | Öffnen mit Enter/Strg+T auf einem Bild (bzw. Bildbeschreibung → 96-dpi-Variante) in der Ressourcenansicht, Menü „Ressourcen › Textur bearbeiten“; Escape/Strg+T schließt. Vorschau: Zoom 1–16× (Strg+Plus/Minus, Strg+Rad), Raster ab 4×, Schachbrett unter Alpha, Einzelbildgrenzen, Randlinien des gewählten Einzelbilds ziehbar (ein Schritt je Ziehen), Kachelbereiche schraffiert, Einzelbilder als Kacheln (Klick wählt, Alt+Links/Rechts), Abspielen Strg+P (das Fenster-API kennt kein F5). Zielgrößen: Einzelbild, doppelte Breite, doppelte Höhe und frei einstellbar (Inspektor „Preview.Size“, logisch bei 96 dpi, je Variante skaliert), gezeichnet mit `draw_skin_image` der Engine. Pipette (Klick: Pixel und `#AARRGGBB` ohne Vormultiplikation) und Bereich (Ziehen: Lage und Maße). Einstellungen als Inspektorzeilen mit den Editoren aus Z2 (Vorgabe = Werte eines neuen Bilds); Eingaben in ein Feld bilden einen Schritt. Der Inhaltsversatz verändert das Bild nicht (er verkleinert in der Engine das Textrechteck, skin-text §5) und erscheint daher nur als Zahl im Inspektor. Ressourcen-IDs `Skin.Fonts.*` gelten jetzt als „möglicherweise genutzt“ (Antwort zu 352). |

### Antwort des Spec-Teams zu 356–361 (2026-12-23)

Einverstanden (356–361). Zu 356: In Editor und eigenen Dialogen gilt die gezeichnete Breite;
für Skin-Layout bleibt M nach skin-text §5.1 maßgeblich (unverändert).

Geprüft nach dem Zusammenführen (8ea4541): make ci grün (1023 Tests).

## Rückfragen zu Z5 „Skript-Editor und Bindungen“ (2026-12-23, Branch t08-z5; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 362 | 2026-12-23 | skin-script.md §4, Antwort 351 | **Quelltext importieren** | Dateien `.pas`/`.script` in UTF-8 (BOM erlaubt, CRLF → LF), die kein FSXMLBIN sind, werden mit dem eigenen Parser übersetzt und als FSXMLBIN gespeichert; Fehler mit Zeile/Spalte lehnen den Import ab. Der Text (mit Kommentaren) bleibt für die Sitzung im Verlauf und wird im Editor gezeigt. `.txt` bleibt unbekanntes Format. |
| 363 | 2026-12-23 | skin-script.md §4 | **Wann wird übersetzt, was gilt bei Fehlern?** | Bei jeder Eingabe: Lässt sich der Text übersetzen, ersetzt der neue Baum sofort die Ressource (Vorschau/Engine sehen ihn); sonst bleibt der zuletzt gültige Baum und nur der Text ändert sich. Text und Ressource sind gemeinsam ein Schritt (fortlaufendes Tippen zusammengefasst). Speichern mit fehlerhaftem Text fragt „Mit altem Baum speichern“ / „Zum Fehler“. Kommentare und eigene Formatierung stehen nicht im Baum und gehen beim Speichern verloren (Hinweis in der Fußzeile). |
| 364 | 2026-12-23 | skin-script.md §1/§2 (`pos`, `pos1`) | **Welche Spalte steht in `pos`?** | Aus dem Beispiel in §1 (`Execute` → `1:18`) abgeleitet: Blätter tragen die Spalte nach dem Token (1-basiert, Zeichen); `expr` trägt `pos` = Anfang des ersten und `pos1` = Ende des letzten Tokens. Fehlermeldungen nennen dagegen den Anfang des fehlerhaften Tokens. Positionen werden beim Vergleich (Round-Trip) ausgenommen. |
| 365 | 2026-12-23 | skin-script-runtime.md §2, Rückfrage 81 | **Handler-Routinen eines Formularskripts?** Die Specs kennen keine benannten Routinen, die einem Ereignis zugeordnet werden; die Engine ruft die in `On<Ereignis>` genannte Skriptressource bzw. einen `ScriptableEventHandler` auf. | Auswahl im Ereignis-Editor: Skripte mit Einstieg `Execute(Sender, Arguments)` und `ScriptableEventHandler`-Provider des Schemas. „Handler anlegen“ (Strg+H) erzeugt die Skriptressource `<Element>_<Ereignis>` (eindeutig) mit Gerüst `procedure Execute(Sender, Arguments: TComponent);` (Hinweis auf `X`/`Y`/`Button` bei Mausereignissen), setzt die Eigenschaft und öffnet den Editor – ein Schritt. Auf dem Formular entsteht das Formularskript (`Execute(EventData: TComponent)`, läuft einmal beim Laden). |
| 366 | 2026-12-23 | skin-script.md §2/§3 | **Nicht darstellbare Konstrukte** | Der Parser lehnt mit Meldung ab, was der Baum nach §2 nicht abbildet: globale `var`, lokale `const`, `try … except`, Feld-Literale `[a, b]`. Indizes `a[i]` werden wie Aufrufe `a(i)` gelesen und so ausgegeben (der Baum unterscheidet nicht); Parametermodifikatoren `const`/`out` entfallen (nur `var` ist im Baum). Schleifen und `case` nach der Übergangslösung zu 75. |
| 367 | 2026-12-23 | Antworten 343/353 (Umbenennen) | **Was wird in Skripten umbenannt?** | Zeichenketten gleich dem alten Namen (z. B. `FindObject('Name')`) und Bezeichner am Anfang eines Designators (`Name.Set(…)`), jeweils ohne Groß-/Kleinschreibung; nicht Eigenschaften nach `.` und nicht Kommentare. Nach dem Umbenennen erscheint eine Liste der Fundstellen (Skript Zeile:Spalte); „In Skripten ändern“ ist ein eigener Schritt, „Nicht ändern“ lässt die Skripte. |
| 368 | 2026-12-23 | skin-binding-expressions.md, Z5 (Bedienung) | **Bedienung von Skript-Editor und Bindungen** | Skript-Editor über Vorschau und Inspektor: Enter/Strg+T öffnen, Escape/Strg+T schließen, Strg+F suchen (Enter weiter, ohne Groß-/Kleinschreibung), Strg+G zum Fehler (das Fenster-API kennt keine Funktionstasten außer F2/F4), Tab/Umschalt+Tab rücken die Zeilen der Auswahl um 2 Leerzeichen ein/aus, Enter übernimmt die Einrückung (eine Stufe mehr nach `begin`, `then`, `do`, `of`, …). Rückwandlung mit 2 Leerzeichen je Ebene, `begin … end` in allen Zweigen, unäres Minus als `-`. Bindungen: Zeile „Bindings“ legt eine neue an, Zeilen „-> Ziel-Pin“ ändern, „Zurücksetzen“ löscht. Felder Ziel-Pin, Quelle, Quell-Pin (Pflicht), Ausdruck (geprüft mit dem Parser der Engine, Fehler mit Spalte) und Textformat; gültige Eingaben werden sofort übernommen, die Vorschau baut das Formular mit der Engine neu. |

### Antwort des Spec-Teams zu 362–368 (2026-12-23)

Einverstanden (362–368). Zu 365: passt zu skin-object-model (Provider `ScriptableEventHandler`
mit Skript-Ressource je Handler). Zu 366: nicht darstellbare Konstrukte als bekannte Grenze in
CHANGELOG führen; das Spec-Team ergänzt skin-script „Offene Punkte“ bei Befund. BUG-025 als
behoben übernommen.

Geprüft nach dem Zusammenführen (5cb4c91): make ci grün (1047 Tests).

## Rückfragen zu Z6 „Kopieren/Klonen, neuer Skin, Bearbeiten in der Vorschau“ (2026-12-23, Branch t08-z6; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 369 | 2026-12-23 | Z6 (Zwischenablage), jam-desktop clipboard | **Format der Zwischenablage.** Die Desktop-Werkzeuge (wl-copy/xclip/xsel) halten je Aufruf nur einen Typ; ein eigener MIME-Typ allein wäre für andere Programme leer, Text allein nicht erkennbar. | Inhalt ist Text-XML mit Wurzel `jamskin-clipboard` und Attribut `mime="application/x-jamplayer-skin-elements"`: Herkunftsformular, die Elemente (Teilbaum wie im Layout) und die benutzten Ressourcen (Art, Name, Daten hex). Einfügen erkennt den Inhalt an der Wurzel (sonst Hinweis); ohne Desktop-Werkzeug gilt die eigene Ablage des Fensters. So geht Einfügen auch zwischen zwei Editor-Fenstern und Skins. |
| 370 | 2026-12-23 | Antworten 343/353/367 (Namen, Umbenennen) | **Link-Korrektur beim Einfügen und Klonen.** | Einfügestelle wie „Neues Element“ (in den gewählten Container, sonst hinter das gewählte Steuerelement), Lage unverändert. Namen werden gegen alle Namen aller Formulare des Ziel-Skins eindeutig gemacht (`Name1`, `Name2`, …). Bindungen (`Source`) im eingefügten Teilbaum, die auf mitkopierte Elemente zeigen, bekommen die neuen Namen; Verweise nach außen bleiben. Skripte, die mitkopierte umbenannte Elemente nennen (Regeln aus 367), werden als Kopie mit eindeutigem Namen angelegt und die Ereignisse darauf umgestellt; sonst wird das vorhandene Skript benutzt. Ressourcen: gleicher Name und gleicher Inhalt → vorhandene benutzen; fehlt → unter gleichem Namen anlegen; gleicher Name, anderer Inhalt → eindeutig umbenennen und Verweise (auch Namen in kopierten Bildbeschreibungen) nachziehen. Erkannt werden Bild-, Bildsatz-, Schrift- (auch über die eingebettete Familie) und Skriptverweise. Formular klonen: Name `<Formular>Kopie` (änderbar), alle Elemente umbenannt, Skripte immer kopiert, Bilder/Schriften gemeinsam; Eintrag im Schema. Jeder Vorgang ist ein Schritt. |
| 371 | 2026-12-23 | skin-layout.md §2/§3 | **Lage und Größe aus der Vorschau zurückrechnen.** | Steuerelemente (`PlaceInfo`, §3): Ränder so, dass bei der aktuellen Größe des Elternobjekts l + B + r = Breite und o + H + u = Höhe; dann liegt das Element bei jeder Verankerung genau an der neuen Stelle, die Verankerung bleibt. Hintergrundobjekte (`Alignment`, §2): Verschieben ändert `AlignmentMargins` (links/oben + Verschiebung, rechts/unten −), ein negativer Rand wird mit Hinweis abgelehnt; Größe ändern wird mit Hinweis abgelehnt (folgt aus Ausrichtung, Mindestgröße und Inhalt – im Inspektor ändern). Das Formular selbst wird nicht verschoben. |
| 372 | 2026-12-23 | skin-forms.md §1, skin-templates.md | **Vorlage „Neuer Skin“.** | Im Code gebaut, Bilder selbst erzeugt (Farbflächen, einfache Symbole): Schema mit `AIMPMainForm` und `PlaylistFrame`; `AIMPMainForm` 320 breit mit Titelleiste (Text, Minimieren `acMainMinimize`, Schließen `acMainExit`, freie Fläche zieht das Fenster), Bedienfeld (Zurück/Abspielen/Stopp/Weiter an `acPlayerPrevTrack`/`acPlayerPlayPause`/`acPlayerStop`/`acPlayerNextTrack`, Zeit an `prvPlayerState.TrackPosition` mit `%time(HMS;:;Z)`, Titel an `prvPlayingFileInfo.FileInfo`, Lautstärke-`Slider` an `prvVolume.Action`) und `LayoutDockSite` (`laClient`, `AllowedForms` = `PlaylistFrame`) mit Playlist (`link="Playlist"`) und Bildlaufleiste (`Viewport`). Schrift „Tahoma“ (Rückfall der Engine). Der neue Skin hat noch keine Datei: Titel „Neuer Skin.acs5*“, Speichern fragt nach dem Ort. |
| 373 | 2026-12-23 | Z6 (Bedienung) | **Bedienung der Vorschau.** | Klick wählt; Ziehen eines gewählten (oder Steuer-)Elements verschiebt, Ziehen auf einem nicht gewählten Hintergrundobjekt zieht einen Auswahlrahmen (Elemente ganz im Rahmen); Strg+Klick nimmt hinzu/heraus. Griffe (8) erscheinen, wenn die Vorschau den Fokus hat und genau ein Element gewählt ist. Pfeiltasten 1 px, Umschalt 10 px (fortlaufende Tastendrücke ein Schritt); Escape bricht ein Ziehen ab bzw. hebt die Mehrfachauswahl auf. Ausrichtungshilfen: Kanten und Mitten aller übrigen sichtbaren Elemente und des Formulars, Fangbereich 4 px, Linien magenta; sonst Raster 4 px (Menü „Anordnen“ bzw. Strg+G, an). Menü „Anordnen“: links/waagrecht zentriert/rechts, oben/senkrecht zentriert/unten (an der Hülle der Auswahl, ab 2 Elementen), waagrecht/senkrecht verteilen (gleiche Abstände, ab 3). Liegt ein gewähltes Element in einem anderen gewählten, bewegt sich nur das äußere. Ein Ziehen bzw. ein Befehl ist ein Schritt. |

### Antwort des Spec-Teams zu 369–373 (2026-12-23)

Einverstanden (369–373). Zu 371: Regel als Vorschlag in `skin-layout.md` übernehmen, sobald das
Spec-Team sie mit dem Original-Editor (E0-Fortsetzung) gegengeprüft hat.

Geprüft nach dem Zusammenführen (f56c831): make ci grün (1068 Tests).

## Rückfragen zu F1 „Pakete trennen“ (2026-12-23, Branch t09-f1; JamPlayer-Festlegung)

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 374 | 2026-12-23 | F1 (Pakete) | **Zuschnitt des Editor-Pakets.** Was braucht `jamplayer-skin-editor`, und wie bleiben gemeinsame Dateien konfliktfrei? | Depends wie beim Player, aber ohne ALSA (aus NEEDED abgeleitet): libc6 (≥ min-glibc), libgcc-s1, X11-Bibliotheken des Fensters, Schriften (`fonts-liberation`, `fonts-wine`, `fonts-dejavu-core`; die Vorschau zeichnet wie die Engine). Recommends: `libwayland-client0`, `xdg-desktop-portal`, `wl-clipboard \| xclip \| xsel` (Zwischenablage, Z6); Suggests: `zenity \| kdialog`; keine Beziehung zum Player. Section `graphics`. Symbol, Desktop-Datei und Metainfo liegen unter der App-ID `io.github.blacki73.JamPlayer.SkinEditor` (Symbol inhaltlich das JamPlayer-Symbol, nur anderer Dateiname), Dokumentation unter `/usr/share/doc/jamplayer-skin-editor`. Das Player-AppImage startet mit `--skin-editor` nicht mehr den Editor (unbekannte Option, Meldung des Players). |
| 375 | 2026-12-23 | F1 (Symbol) | **Eigenes Symbol für den Skin-Editor?** Im Menü stehen Player und Editor jetzt mit demselben Bild nebeneinander. | Vorerst das JamPlayer-Symbol unter der App-ID des Editors (keine Änderung an `assets/` und `packaging/common/icons/`). Vorschlag: eigenes Symbol (JamPlayer-Symbol mit Pinsel/Stift-Abzeichen) als eigene SVG-Datei des Projektinhabers; der Einbau ist dann eine Zeile in beiden Bauskripten (`icon_src`). |

### Antwort des Spec-Teams zu 374–375 (2026-12-23)

| # | Antwort |
|---|---|
| 374 | Einverstanden. |
| 375 | An den Projektinhaber weitergegeben (eigenes Editor-Symbol); bis dahin JamPlayer-Symbol. |

Geprüft nach dem Zusammenführen (5fd688e): make ci grün (1068 Tests), make dist grün mit vier Paketen
(JamPlayer-AppImage 10,9 MB, JamSkinEditor-AppImage 6,3 MB).

## Rückfragen zu F2 „Verlustfreie Formate“ (2026-12-23, Branch t09-f2; JamPlayer-Festlegung)

Bestandsaufnahme vor der Umsetzung. Quellen: crates.io-Metadaten und die heruntergeladenen
Crate-Quellen (`cargo info`, crates.io-API, Stand 23.12.2026), Lizenzseiten der Hersteller. Jede Crate wurde
mit selbst erzeugten Dateien geprüft (eigene WAVs, kodiert mit `wavpack` 5.6.0, `ttaenc` 3.4.1, `mac` 13.72;
Bit-Vergleich gegen das Quell-WAV): 8/16/24/32 Bit Ganzzahl, 32 Bit Float, Mono/Stereo/6 Kanäle,
alle APE-Stufen, WavPack normal/`-hh -x6`/Hybrid mit `.wvc`.

| # | Datum | Spec / Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 376 | 2026-12-23 | F2 (WavPack) | **Weg für WavPack (.wv, Hybrid mit .wvc).** Kandidaten: `oxideav-wavpack` 0.0.6 (MIT; 6 Versionen seit 05/2026, zuletzt 13.12.2026; ein Betreuer; `forbid(unsafe_code)`; zieht `oxideav-core` 0.1 (MIT) mit `bytemuck`, `serde_json`, `thiserror`; Dekodieren und Kodieren: verlustfrei, Hybrid allein und mit `.wvc`, 1–32 Bit, Float, bis 256 Kanäle, DSD; Sprungindex). `symphonia-codec-wavpack` 0.1.1 (GPL-3.0-or-later laut Cargo.toml, README nennt MPL-2.0; eine Version 09/2026, nicht Teil des offiziellen symphonia; **kein externes .wvc**). `wavicle` 0.2.0 (MPL-2.0; nur Mono/Stereo, **kein Hybrid/.wvc**, MSRV 1.97). `wavpack`/`wavpack-sys` 0.4 (FFI auf die C-Bibliothek, ausgeschlossen). Eigene Umsetzung nach der öffentlichen Formatbeschreibung wäre möglich (Referenz BSD-3), lohnt bei dieser Abdeckung nicht. Prüfung: `oxideav-wavpack` dekodiert alle Testdateien bitgleich (auch Hybrid+.wvc, 8 Bit, 32 Bit, Float, 6 Kanäle). | **`oxideav-wavpack` =0.0.6** (genau gepinnt: 0.0.x, jede Version kann brechen). Nachteil: sehr junge Crate eines einzelnen Betreuers; abgesichert durch eigene Bit-Vergleichstests in `make test-formats`. Liegt neben `x.wv` eine `x.wvc`, wird sie benutzt (verlustfrei), sonst die verlustbehaftete Fassung. DSD-WavPack wird abgelehnt (DSD ist F4). |
| 377 | 2026-12-23 | F2 (TTA) | **Weg für TTA (.tta).** Kandidaten: `oxideav-tta` 0.0.5 (MIT; 5 Versionen seit 05/2026; ohne Standard-Feature `registry` **keine Abhängigkeiten**; `forbid(unsafe_code)`; TTA1 Format 1 und 2 (Passwort), 16–24 Bit, 1–6 Kanäle (laut README), Sprungtabelle, CRC). Kein weiterer reiner Rust-Dekoder gefunden. Referenz-Quelltext: `libtta` LGPL-3, `ttaenc` 3.4.1 GPL-2 (SourceForge-Projekt „tta“, Lizenzangabe GPLv3/LGPLv3) – nicht benutzt. Prüfung: 16 Bit Stereo und 24 Bit 6 Kanäle bitgleich; **8 Bit lehnt die Crate ab** („unsupported bits_per_sample 8“), obwohl `ttaenc` es schreibt. Float (Format 3) kann weder `ttaenc` 3.4.1 noch die Crate. | **`oxideav-tta` =0.0.5** ohne Standard-Features. 8-Bit-TTA: verständliche Fehlermeldung („TTA mit 8 Bit wird nicht unterstützt“), der Titel wird übersprungen wie andere nicht lesbare Dateien. Frage: Reicht das, oder soll 8 Bit über eine eigene TTA-Umsetzung (Formatbeschreibung, ~400 Zeilen) nachgezogen werden? |
| 378 | 2026-12-23 | F2 (APE) | **Weg für Monkey's Audio (.ape) und Lizenz des SDK.** Lizenz belegt: monkeysaudio.com/license.html „Monkey's Audio License Agreement (3-Clause BSD)“; Versionsgeschichte: „Version 10.18 (August 10, 2023) Changed: Switched to the three clause BSD license“; `License.txt` im SDK 13.72 (`MAC_1372_SDK.zip`, SHA-256 7a26ff8e…760c) ebenso. Davor eigene Lizenz (nicht GPL-verträglich). Kandidaten: `oxideav-ape` 0.0.6 (MIT; 6 Versionen seit 05/2026; ohne `registry` keine Abhängigkeiten; `forbid(unsafe_code)`; Dekoder und Kodierer, Versionen ≥ 3.99 geprüft, 3.93–3.98 ungeprüft, < 3.93 nicht). `ape-decoder` 0.3.2 (MIT OR Apache-2.0; 4 Versionen an einem Tag 03/2026; `crc32fast`, `md-5`; Read+Seek, ab Version 3.95). Prüfung (alle fünf Stufen `-c1000`…`-c5000`): `oxideav-ape` 8/16/24/32 Bit, 6 Kanäle bitgleich; `ape-decoder` scheitert an 32 Bit („invalid checksum“). **Float-APE** (`mac` ≥ 10 schreibt dafür die Kennung `MACF`): beide Crates können es nicht. | **`oxideav-ape` =0.0.6** ohne Standard-Features. Float-APE: Fehlermeldung „Monkey's Audio mit Gleitkomma wird nicht unterstützt“. Frage: Float-APE später als eigene Umsetzung nach dem BSD-3-Quelltext des SDK (lizenzverträglich) nachziehen? Hinweis: Eine 8-Bit-Datei mit ungerader Datenlänge enthält bei `mac` das WAV-Füllbyte als zusätzliches Sample (auch beim Original-Dekoder); JamPlayer gibt es wie die Crates aus. |
| 379 | 2026-12-23 | F2 (Einbindung) | **Wie die drei Dekoder in `jam-audio` hängen.** Alle drei Crates arbeiten auf einem Bytepuffer der ganzen Datei (`&[u8]`), nicht auf einem Lesestrom. | Neuer Zweig in `FileDecoder` neben symphonia (`jam-audio/src/lossless.rs`): Erkennung über die Kennung am Dateianfang (`wvpk`, `TTA1`, `MAC `/`MACF`, auch hinter einem ID3v2-Tag), nicht über die Endung. Die Datei wird beim Öffnen ganz gelesen (bei `.wv` mit `.wvc` beide); dekodiert wird je Block/Rahmen, Spulen ist sample-genau, Gapless ohne Auffüllen (die Formate speichern die genaue Länge). Ausgabe wie bisher `f32` (Ganzzahl / 2^(Bits−1), Float bitgenau). Nachteil: Speicher = Dateigröße (bei Abbilddateien eines ganzen Albums einige hundert MB, auch für den vorgeladenen nächsten Titel). Später ggf. abschnittsweises Lesen über die Sprungtabellen. Netzströme in diesen Formaten: nicht unterstützt. |
| 380 | 2026-12-23 | F2 (Tags) | **APEv2/ID3v1 und „Ersetzungsregeln“.** `lofty` kann APEv2 in `.ape` und `.wv` lesen und schreiben, `.tta` kennt es nicht. | `.ape`/`.wv`: wie die übrigen Formate über `lofty` (Haupttag APEv2; fehlende Felder aus ID3v1 bzw. ID3v2; Schreiben ersetzt/entfernt die bearbeiteten Felder, übrige Felder bleiben). `.tta`: eigener kleiner Leser/Schreiber für den Anhang am Dateiende (`jam-tags/src/apefile.rs`), der die Schlüssel-Zuordnung von `lofty` benutzt (gleiche Felder, gleiche Regeln). Cover: `Cover Art (Front)` (Binärwert `Dateiname\0Bilddaten`) lesen und schreiben (Konverter). ID3v1 am Ende: lesen als Rückfall; beim Schreiben bleibt ein vorhandenes ID3v1 hinter dem APEv2 und wird mit den neuen Werten (gekürzt auf 30 Zeichen, Latin-1) mitgeschrieben; ein fehlendes wird nicht angelegt. „Ersetzungsregeln wie bei den anderen Formaten“ verstanden als: gleiche Felder, gleiche Rückfallreihenfolge, leeres Feld entfernt den Schlüssel, Stand-Prüfung vor dem Schreiben. Bitte bestätigen oder genauer fassen. Bewertung (FMPS) in APEv2: nicht in F2. |
| 381 | 2026-12-23 | F2 (Testdaten) | **Encoder im Container.** `wavpack` gibt es in Debian 12, `ttaenc` und `mac` nicht. | `Containerfile`: `wavpack` (BSD-3) per apt; `ttaenc` 3.4.1 (GPL-2, SourceForge) und `mac` 13.72 (BSD-3, monkeysaudio.com, statisch gebaut) aus den Quellen, beide mit festem SHA-256; dazu `cmake`, `unzip`. Nur Werkzeuge der Testumgebung, nicht im Paket. Die Tests (`crates/jam-audio/tests/lossless.rs`, in `make test-formats`) erzeugen ihre Dateien zur Laufzeit aus eigenen WAVs, nichts Fremdes im Repo. Risiko: Der Hersteller ersetzt ältere SDK-Archive; dann Version und Prüfsumme im Containerfile anheben. |
| 382 | 2026-12-23 | F2 (Oberfläche) | **Dateidialog-Filter und Formatliste.** Bisher hatten die Dialoge „Dateien hinzufügen/öffnen“ keinen Filter. | Filter „Audiodateien und Playlists“ (alle Endungen aus `AUDIO_EXTENSIONS` und `m3u`, `m3u8`, `pls`, `xspf`, `cue`; jeweils klein und groß) und „Alle Dateien“, über Portal, zenity und kdialog. Neue Endungen `wv`, `tta`, `ape` beim Ordner-Durchsuchen und in der Bibliothek; `.wvc` ist kein Titel. Hilfe (`--help`, de/en) bekommt einen Absatz „Formate“. Der Konverter nimmt die drei Formate als Quelle (Ziele unverändert). |

### Antwort des Spec-Teams zu 376–382 (2026-12-23)

| # | Antwort |
|---|---|
| 376 | Einverstanden. Spec-Team hat die Crates gesichtet: MIT, `#![forbid(unsafe_code)]` in allen drei; `oxideav-core` (MIT) enthält `unsafe` nur im Arena-Modul. Jung (0.0.x, ein Betreuer) – abgesichert durch die Bit-Vergleichstests; Versionen fest (`=`) lassen. |
| 377 | 8-Bit-TTA: eigene Ergänzung in F6, niedrige Priorität. |
| 378 | APE-Gleitkomma: zurückgestellt; später nach dem BSD-3-Quelltext. |
| 379 | Vorerst einverstanden; in CHANGELOG als bekannte Grenze (ganze Datei im Speicher, keine Netzströme). |
| 380 | Bestätigt. |
| 381 | Einverstanden. |
| 382 | Einverstanden. MSRV 1.95 in BUILD.md/README nennen, falls noch nicht. |

Geprüft nach dem Zusammenführen (319107d): make ci grün (1085 Tests).

## Rückfragen zu F3 „Verlustbehaftete Formate“ (2026-12-23, Branch t09-f3; JamPlayer-Festlegung)

Messverfahren aller Zahlen: eigene Testsignale (Sinus je Kanal mit Stille, dazu ein nicht periodisches Signal gegen Mehrdeutigkeit beim Ausrichten), kodiert mit `mpcenc`/`ffmpeg`/`opusenc`; SNR des Rust-Dekoders gegen den Referenzdekoder (`mpcdec`, `ffmpeg`, `opusdec --float`) und gegen die Quelle, Versatz per Fehlerquadratsumme gesucht. „gegen Quelle“ misst die Kodierverluste und ist deshalb für alle Dekoder gleich groß.

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 383 | 2026-12-23 | F3 (Musepack) | **Weg für Musepack.** Kandidaten: `musepack-rs` 0.2.0 (BSD-3; nur SV8; 2 Versionen, beide 18.12.2026, kaum Downloads; `forbid(unsafe_code)`, keine Abhängigkeiten, MSRV 1.85; Gapless über Kopf (Anfangsstille/Länge); die Encoder-Teilcrates sind LGPL und werden **nicht** benutzt). `oxideav-musepack` 0.0.5 (MIT; SV7 und SV8, gleiche Qualität, aber Ausgabe nur ganzer Strom und rund 11-fache Echtzeit: 4-min-Datei 21 s statt 0,32 s mit `musepack-rs`). Messung SV8 (`mpcenc --standard`): 81,6 dB gegen `mpcdec` (16-Bit-Referenz, also Rundung), Versatz 0, Länge exakt. Patente: keine bekannt (Format frei). | **`musepack-rs` =0.2.0** für SV8, gestreamt in einem eigenen Thread (der Dekoder ist nicht `Send`), sample-genaues Spulen durch Neustart und Überspringen. **SV7 wird abgelehnt** („Musepack SV7 nicht unterstützt“); Umwandeln mit `mpc2sv8` (musepack-tools) ist verlustfrei. Frage: SV7 später über eine eigene Umsetzung nach öffentlicher Beschreibung (oder schnellere `oxideav-musepack`-Version) nachziehen? |
| 384 | 2026-12-23 | F3 (AC-3, E-AC-3) | **Weg für AC-3/E-AC-3.** `oxideav-ac3` 0.0.13 (MIT; 13 Versionen, ~68 000 Downloads, 683 Tests; AC-3 und E-AC-3 inkl. abhängiger Teilströme; `unsafe` nur in Tests (`env::remove_var`), aber kein `forbid`). `filmcraft-ac3` 0.9.0 (MIT/Apache; eine Version, kein Repository). Messung gegen `ffmpeg` / gegen Quelle: AC-3 Stereo 192k 73,5 / 68,8 dB (ffmpeg selbst 69,3 gegen Quelle), 5.1 448k 70,1 / 60,0 dB; E-AC-3 Stereo 128k 68,2 / 59,7, 5.1 384k 71,2 / 59,0 dB; `filmcraft-ac3` jeweils ±1 dB gleich. Patente: AC-3 abgelaufen (letzte im März 2017; Fedora hat a52dec deshalb 2017 aufgenommen); E-AC-3: letztes bekanntes Patent US 7 516 064 B2 („Adaptive hybrid transform“, Dolby) mit angepasstem Ablauf 30.01.2026 laut Google Patents. | **`oxideav-ac3` =0.0.13** für `.ac3`/`.eac3`/`.ec3` und als Spur in MKA/MKV/MP4 (symphonia zerlegt den Behälter, eigener Rahmendekoder). Ganze Datei im Speicher bei Rohströmen (Rückfrage 388). Lautsprecherbelegung aus acmod/lfeon. Kodierverzögerung (256 Samples) bleibt wie bei ffmpeg erhalten. Frage: Bestätigung, dass E-AC-3 nach Ablauf 2026 ohne Einschränkung angeboten werden darf. |
| 385 | 2026-12-23 | F3 (DTS) | **Weg für DTS-Kern.** `oxideav-dts` 0.0.4 (MIT; `forbid(unsafe_code)`, 891 Tests; Kern, alle vier Synchronformen inkl. 14 Bit). Messung: Stereo 121,5 dB gegen `ffmpeg`, 77,8 gegen Quelle; 5.1 120,9 dB gegen `ffmpeg` (LFE weicht bei ffmpegs eigenem Encoder auch in ffmpegs Dekodierung ab, deshalb wird LFE nicht gegen die Quelle geprüft). Patente: DTS-Kern US 5 974 380 A und US 5 978 762 A (Priorität 1995) laut Google Patents am 02.05.2016 abgelaufen. Erweiterungen (DTS-HD MA, X, ES-Matrix) nicht. | **`oxideav-dts` =0.0.4**, nur Kern; `.dts`, DTS in WAV (16- und 14-Bit-Wortform, wird am Inhalt erkannt) und als Spur in MKA/MKV. Kanäle aus der DTS-Ordnung (C L R …, LFE zuletzt) in WAV-Ordnung umsortiert. Frage: Reicht der Kern, oder sind HD-Erweiterungen (verlustfrei) gewünscht? |
| 386 | 2026-12-23 | F3 (Opus), Entscheidung 330 | **Opus neu bewertet.** `symphonia-opus` 0.1.3 (MPL-2.0 wie symphonia; `forbid(unsafe_code)`, 165 Tests, Konformität nach RFC 8251 laut Crate; nutzt symphonia-core 0.6.1, das schon im Baum ist). Messung: 135,2 dB gegen `opusdec --float` (praktisch gleich), 86,7 dB gegen ffmpeg/libopus, 41,2 dB gegen Quelle bei 128k (Kodierverlust); 5.1 80,2 dB gegen ffmpeg. Ebenso geprüft: `opus-decoder` 0.1.1 (84,8 dB, jung), `opus-pure`/`rusty-opus` (viel `unsafe`, ausgeschlossen), `oxideav-opus` (ohne `forbid`). In der Einbindung behoben: Pre-Skip (OpusHead) und Endkürzung, Kanalordnung (Vorbis → WAV), 240 ms Vorlauf beim Spulen (mit 80 ms nach RFC 7845 noch Abweichungen bis 0,05, mit 240 ms unter 0,001). Tests: Länge exakt, Spulen, Gapless, Tags mit `METADATA_BLOCK_PICTURE`, R128-Gain. | **Hinter dem Cargo-Feature `opus` (Vorgabe aus)**: Paket ohne Opus-Wiedergabe, `.opus` nicht in der Endungsliste. Vorschlag: neue Entscheidung zu 330 – `symphonia-opus` =0.1.3 übernehmen, Feature standardmäßig an, `opus` in die Endungsliste. |
| 387 | 2026-12-23 | F3 (WMA) | **Nur Aufwand eingeschätzt, nicht umgesetzt.** Dekoder: `oxideav-wma` 0.0.6 (MIT; `forbid(unsafe_code)`, 937 Tests; WMA v1/v2, Pro/Lossless noch nicht). Behälter ASF: symphonia kann ihn nicht; `wmvkit` 0.1.0 (ASF-Demuxer, ungeprüft) oder ein eigener ASF-Leser nach der öffentlichen ASF-Spezifikation (Kopfobjekte, Datenpakete, Index; ca. 600–900 Zeilen mit Tests). Tags (ASF-Attribute) kann `lofty` nicht; auch dafür ein eigener Leser. Testdaten: `ffmpeg -c:a wmav2`. Patente: v1/v2 um 1999; Ablauf nicht belegt. Geschätzt 2–3 Tage. | Nicht umgesetzt. Vorschlag: eigener Meilenstein (z. B. F6) mit eigenem ASF-Leser; vorher Patentlage v1/v2 durch den Projektinhaber klären. |
| 388 | 2026-12-23 | F3 (Einbindung) | **Speicher und Gapless.** AC-3/E-AC-3/DTS-Rohströme werden wie in F2 ganz in den Speicher gelesen (Index der Rahmen, Spulen rahmengenau mit 1–2 Rahmen Vorlauf, dann sample-genau). Diese Formate haben keine Gapless-Angaben: ausgegeben wird alles, was der Dekoder liefert (wie ffmpeg). Musepack wird gestreamt (Gapless aus dem Kopf). Opus: Pre-Skip und Endkürzung aus dem Ogg-Strom. Netzströme dieser Formate gibt es nicht. | Wie beschrieben; als bekannte Grenze im CHANGELOG. |
| 389 | 2026-12-23 | F3 (Testdaten) | **Werkzeuge für die Testdaten.** `ffmpeg` (nur Testwerkzeug: AC-3/E-AC-3/DTS kodieren, Matroska/MP4 schreiben, Referenzdekoder), `musepack-tools` (`mpcenc`, `mpcdec`, `mpcgain`), `opus-tools` (schon da: `opusenc`, `opusdec`). Alle aus Debian 12, keine Quellbauten nötig. Die Tests überspringen sich, wenn ein Werkzeug fehlt. | Im Containerfile nachgetragen; `make test-formats` führt `tests/lossy.rs` aus, Opus zusätzlich mit `--features opus`. |
| 390 | 2026-12-23 | F3 (Tags, Info) | **Tags und Dateiinfo.** Musepack: APEv2 (mit Titelbild) und ID3v1 lesen/schreiben über den F2-Weg; ReplayGain aus APEv2, sonst aus dem SV8-Kopf (`mpcgain`). Opus: Vorbis-Kommentare und `METADATA_BLOCK_PICTURE` über `lofty`; `R128_TRACK_GAIN`/`R128_ALBUM_GAIN` werden nur ohne ReplayGain-Tags benutzt und auf ReplayGain-Bezug umgerechnet (+5 dB, −23 → −18 LUFS). AC-3/E-AC-3/DTS: keine Tags (Rohströme haben keine), Info (Format, Rate, Kanäle, Dauer, Bitrate) aus den Rahmenköpfen, „DTS (in WAV)“ bei DTS in WAV; nicht schreibbar. | Wie beschrieben. Frage: Sollen für `.ac3`/`.dts` APEv2/ID3v1 am Dateiende geschrieben werden dürfen (manche Programme tun das)? Bis dahin nicht. |

### Antwort des Spec-Teams zu 383–390 (2026-12-23)

| # | Antwort |
|---|---|
| 383 | SV7 zurückgestellt (Hinweis auf `mpc2sv8` in Hilfe/CHANGELOG); später neu prüfen. |
| 384 | E-AC-3 anbieten. Patentangaben bleiben Recherche des Teams, keine Rechtsberatung; in CHANGELOG nicht als „patentfrei“ bewerben. |
| 385 | DTS-Kern reicht für 0.9.0; HD-Erweiterungen nicht geplant. |
| 386 | **Entscheidung des Projektinhabers (2026-12-23):** Opus einschalten (`symphonia-opus` =0.1.3, Feature standardmäßig an). Ersetzt die Entscheidung zu 330. MPL-2.0 ohne Exhibit-B-Vermerk („Incompatible With Secondary Licenses“ nicht gesetzt) – mit GPL-3.0-or-later vereinbar; MPL-Lizenztext in die Paket-Lizenzhinweise aufnehmen. |
| 387 | **Entscheidung des Projektinhabers:** WMA nicht in 0.9.0; später eigener Schritt nach Klärung der Patentlage. |
| 388–389 | Einverstanden. |
| 390 | Keine Tags in rohe `.ac3`/`.dts` schreiben (kein Standard); nur lesen, falls vorhanden. |

Geprüft nach dem Zusammenführen (2cc9f16): make ci grün (1112 Tests). Neue Crates gesichtet:
musepack-rs (BSD-3, forbid unsafe), oxideav-ac3 (MIT, `unsafe` nur in einem Test), oxideav-dts (MIT,
forbid unsafe), symphonia-opus (MPL-2.0, forbid unsafe).

## Rückfragen zu F4 „DSD, Tracker-Module, MIDI“ (2026-12-23, Branch t09-f4; JamPlayer-Festlegung)

Alle Testdateien entstehen im Testcode (`crates/jam-audio/tests/dsd_tracker_midi.rs`): DSD aus einem eigenen Sigma-Delta-Modulator 2. Ordnung über Sinus und Stille (DSF und DSDIFF, auch DST-Kopf und ID3), die vier Modulformate mit einem Sinus-Sample und einer Note, MIDI-Dateien und eine Mini-SoundFont (ein Sinus-Sample, ein Preset). Keine neuen Pakete im Containerfile.

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 391 | 2026-12-23 | F4 (DSD) | **Weg für DSD (DSF, DSDIFF).** Crates: `dsd-file` 0.1.0 (MIT/Apache; eine Version 11/2026, ~300 Downloads; DSF/DSDIFF, auch DST), `dsd-pcm` 0.1.0 (eine Version, FIR-Kaskade in f64), `dsd2pcm` 0.2.1 (46 Stellen `unsafe`), `dsd-dst` 0.1.0 (DST-Dekoder, eine Version). Alle sehr jung. Die Formate sind öffentlich beschrieben (Sony „DSF File Format Specification“ 1.01, Philips „DSDIFF“ 1.5) und klein; die Wandlung ist ein Tiefpass mit Dezimation. | **Eigene Umsetzung**, keine neue Abhängigkeit: Köpfe und Tags in `jam-tags/src/dsd.rs`, Wandlung in `jam-audio/src/dsd.rs` (Kaiser-Fenster, 110 dB Sperrdämpfung, Durchlass bis 20 bzw. 40 kHz, 8 Taps je Tabelle über alle Bytewerte, Verzögerung ausgeglichen, sample-genaues Spulen). DSD64 bis DSD512 auf 44,1- und 48-kHz-Basis (getestet: DSD64). Messung mit eigenem Modulator: Pegel −6,02 dB ± 0,1, Frequenz ± 0,1 %, 63 dB Abstand zum idealen Sinus bei 88,2 kHz (Grenze ist das Rauschen des Modulators). **DST-komprimiertes DSDIFF** wird nur erkannt (Dateiinfo mit Dauer) und mit „nicht unterstützt“ abgelehnt. Frage: DST später über `dsd-dst` (nach Prüfung) oder eigene Umsetzung? |
| 392 | 2026-12-23 | F4 (DSD-Pegel, Zielrate) | **Pegel und Zielrate.** Festlegung „−6-dB-Konvention“: Bit 1 = +1, Bit 0 = −1, Gleichverstärkung 1; volle Modulation wäre 0 dBFS, der SACD-Referenzpegel (50 % Modulation, „0 dB SACD“) erscheint mit −6,02 dBFS, Überpegel bis +6 dB SACD übersteuern nicht. Viele Wandler heben um +6 dB an (lauter, aber Übersteuerung möglich). Zielrate: neue Einstellung „DSD → PCM“ auf der Seite „Wiedergabe“: 88,2 kHz (Vorgabe) oder 176,4 kHz (bei DSD auf 48-kHz-Basis 96/192 kHz); wirkt ab dem nächsten geöffneten Titel. | Wie beschrieben, ohne Anhebung. Frage: zusätzlich eine Einstellung „+6 dB“ (mit Begrenzer gegen Übersteuerung) anbieten? |
| 393 | 2026-12-23 | F4 (DoP) | **DoP (DSD over PCM), nur Vorschlag.** DoP packt je 16 DSD-Bits mit Kennbyte (`0x05`/`0xFA` abwechselnd) in 24-Bit-PCM (DSD64 → 176,4 kHz) für USB-DACs, die DSD verstehen. Voraussetzung ist ein bitgenauer Weg ohne Lautstärke, Resampling, Equalizer, Überblendung, ReplayGain und Mischen – also ein eigener Ausgabepfad direkt auf ein `hw:`-ALSA-Gerät mit passender Rate, an der übrigen Pipeline vorbei; Gerät muss DoP können (nicht abfragbar, Nutzer muss es einstellen). Aufwand grob 2–3 Tage plus Tests ohne echtes Gerät (Bitmuster der Ausgabe prüfen). | Nicht umgesetzt. Vorschlag: eigener Schritt später, Einstellung „DoP an Gerät …“ nur für `hw:`-Geräte, sonst PCM-Wandlung. |
| 394 | 2026-12-23 | F4 (Tracker-Module) | **Weg für MOD/S3M/XM/IT.** `xmrsplayer` 0.15.0 mit `xmrs` 0.15.2 (MIT; `forbid(unsafe_code)`, `no_std`-fähig; 88 bzw. 84 Versionen seit 2023, je ~90 000 Downloads; MOD nach ProTracker, XM nach FastTracker 2, S3M/IT nach Schism Tracker, eigene Prüfsammlung mit 322 IT-Dateien laut Crate; Abhängigkeiten `serde` und für S3M-AdLib `oplon` (MIT, OPL2-Nachbildung)). Ohne die Funktionen SID/DW (nicht gefragt). Andere: `libtracker` 0.1.0 (eine Version), `mod_player` 0.1.4 (nur MOD), `oxideav-mod`/`-s3m` (je ein Format), `openmpt` (FFI auf libopenmpt, ausgeschlossen). | **`xmrsplayer` =0.15.0** in `jam-audio/src/tracker.rs` (Spieler leiht das Modul, deshalb eigener Thread), Info über `xmrs` in `jam-tags/src/tracker.rs`. Erkennung an der Kennung (MOD mit 31 Samples: `M.K.`, `FLT4`, `xCHN` …; Soundtracker-MODs mit 15 Samples ohne Kennung werden nicht erkannt). Dauer aus der Zeitleiste des Moduls (Sprünge, Musterschleifen aufgelöst; Ende an der ersten Wiederholung, Test mit `B00`-Endlosschleife). Spulen nur auf Zeilenanfang (feiner kann der Spieler nicht). Ausgabe 44,1 kHz Stereo, 16 Bit. Titel als Titel, Instrumentennamen (und IT-Nachricht) als Kommentar. |
| 395 | 2026-12-23 | F4 (MIDI) | **Synthesizer für MIDI.** `rustysynth` 1.3.8 (MIT; 19 Versionen seit 2023, ~260 000 Downloads, keine Abhängigkeiten; SF2, kein SF3; **zwei `unsafe`-Blöcke**: Sampledaten werden als Bytes in einen `i16`-Puffer gelesen bzw. vier Bytes darin angesehen – auf Little Endian korrekt, kein `forbid`). `nerdsynth` 0.2.0 (MIT/Apache, ohne `unsafe`, vollständiger: 24-Bit-Samples, alle Modulatoren, Spulen im Sequenzer; aber 2 Versionen seit 10/2026, ~40 Downloads). `oxideav-midi` (Gerüst), `fluidlite` (FFI, ausgeschlossen). | **`rustysynth` =1.3.8** nur als Klangerzeuger; Sequenzer selbst (`jam-tags/src/midi.rs`: SMF Format 0/1/2, laufender Status, Tempokarte, SMPTE-Zeitbasis, RIFF-`RMID`, Karaoke-Titel `@T`). Ereignisse wirken an ihrem Frame. Spulen: Synthesizer zurücksetzen, Programme/Regler/Tonhöhenrad bis zum Ziel nachspielen, Noten über die Sprungstelle hinweg fehlen. Ohne SoundFont: Meldung „MIDI braucht eine SoundFont (SF2) – in den Einstellungen unter „Wiedergabe“ wählen“; Dateiinfo/Bibliothek gehen auch ohne. Frage: `nerdsynth` später neu bewerten (ohne `unsafe`)? |
| 396 | 2026-12-23 | F4 (SoundFont mitliefern?) | **Mitgelieferte SoundFont, nur Vorschlag.** Kandidaten (Angaben aus dem Gedächtnis, [UNBESTÄTIGT], vor einer Entscheidung zu prüfen): FluidR3_GM (MIT, ~140 MB, Debian `fluid-soundfont-gm`), TimGM6mb (GPL-2, ~6 MB, Debian `timgm6mb-soundfont`), GeneralUser GS (eigene freizügige Lizenz, ~30 MB), MuseScore_General (MIT, als SF3 Ogg-komprimiert – `rustysynth` kann SF3 nicht). Die Debian-Pakete legen `/usr/share/sounds/sf2/default-GM.sf2` an. | Nichts mitgeliefert. Vorschlag: nicht ins Paket (Größe); im .deb `Suggests: fluid-soundfont-gm | timgm6mb-soundfont`, und ohne gewählte SoundFont automatisch `/usr/share/sounds/sf2/default-GM.sf2` nehmen, wenn vorhanden. Bis zur Entscheidung: nur die vom Nutzer gewählte Datei. |
| 397 | 2026-12-23 | F4 (Tags, Info) | **Tags und Dateiinfo der neuen Formate.** DSF: ID3v2 am Metadatenzeiger; DSDIFF: `ID3 `-Chunk (verbreitet, nicht genormt), ersatzweise `DIIN` (`DITI` Titel, `DIAR` Interpret). `lofty` liest ID3v2 nur aus bekannten Behältern; die Bytes werden deshalb in einen minimalen WAVE-Behälter gepackt (`jam-tags/src/rawid3.rs`; nutzt auch F3 für ID3v2 vor AC-3/DTS – Antwort 390: nur lesen). Dateiinfo DSD: Format („DSF (DSD64)“, „DSDIFF (DSD128, DST)“), DSD-Rate, 1 Bit, Kanäle, Bitrate, Dauer. Module: Format, Dauer, Titel, Instrumente als Kommentar. MIDI: „MIDI (Format 1, Karaoke)“, Dauer, Titel (Spurname bzw. `@T`), Copyright als Kommentar. | Alles nur lesen (Tag-Editor zeigt „nicht schreibbar“). Frage: ID3v2 in DSF schreiben (Metadatenzeiger und Dateigröße anpassen, einfach) – in einem späteren Schritt gewünscht? |
| 398 | 2026-12-23 | F4 (Opus, Entscheidung 386) | **Opus eingeschaltet.** Feature `opus` in `jam-audio` jetzt Vorgabe (abschaltbar mit `--no-default-features`, `make test-formats` prüft beide Fälle, `make clippy` auch ohne); `.opus` in Endungsliste, Dateidialog, Bibliothek, Konverter-Quelle (Test) und Hilfe. MPL-2.0: Hinweisdatei `THIRD-PARTY` (welche Bibliotheken, Quelltext auf crates.io in der Version aus `Cargo.lock`, nicht verändert) und Lizenztext `MPL-2.0` in `/usr/share/doc/jamplayer/` (.deb, dazu Absatz in `copyright`) bzw. `usr/share/doc/jamplayer/` im AppImage; `check-dist.sh` prüft beides. Der Skin-Editor enthält kein symphonia und bekommt den Hinweis nicht. | Wie beschrieben. Frage: Reicht der Hinweis auf crates.io als Bezugsquelle des Quelltexts (MPL-2.0 §3.2 a), oder soll das Release zusätzlich ein Quellarchiv der MPL-Crates (`cargo vendor`) enthalten? |

### Antwort des Spec-Teams zu 391–398 (2026-12-23)

| # | Antwort |
|---|---|
| 391 | DST zurückgestellt; später, eigene Umsetzung bevorzugt. |
| 392 | Ja, Einstellung „DSD +6 dB“ (Vorgabe aus) in F6, wenn klein. |
| 393 | DoP später, eigener Schritt (braucht Bit-perfect-Ausgabe; vgl. Phase 2, Hardwaretest). |
| 394 | Einverstanden; 15-Sample-MODs als bekannte Grenze. |
| 395 | Einverstanden (`rustysynth` mit zwei `unsafe`-Blöcken beim Einlesen; Crate fest gepinnt); `nerdsynth` später neu bewerten. |
| 396 | Geprüft (packages.debian.org, bookworm): `fluid-soundfont-gm` 3.1-5.3 – „I hereby release Fluid under the MIT license“, installiert 145 MB, Datei `/usr/share/sounds/sf2/FluidR3_GM.sf2`; `timgm6mb-soundfont` 1.3-5 – GPL-2 (ohne „or later“), 6 MB, `/usr/share/sounds/sf2/TimGM6mb.sf2`. **Nichts mitliefern** (Größe bzw. GPL-2-only). Vorschlag angenommen: `.deb` `Suggests: fluid-soundfont-gm`; automatische Suche in `/usr/share/sounds/sf2/` (Reihenfolge `default-GM.sf2`, `FluidR3_GM.sf2`, `TimGM6mb.sf2`, dann erste `.sf2`), solange der Nutzer keine wählt. Umsetzung in F6. |
| 397 | Ja, ID3v2 in DSF schreiben in F6. |
| 398 | Hinweis auf crates.io reicht für MPL-2.0 §3.2; zusätzlich im Release das von GitHub erzeugte Quellarchiv nennen. |

Geprüft nach dem Zusammenführen (8ccf1ed): make ci grün (1116 Tests). Neue Crates gesichtet:
xmrsplayer/xmrs/oplon (MIT), rustysynth (MIT, zwei `unsafe`-Blöcke).

## Rückfragen zu F5 „Eingebaute Encoder im Konverter“ (2026-12-23, Branch t09-f5; JamPlayer-Festlegung)

Bestandsaufnahme reiner Rust-Encoder (crates.io-Angaben vom 2026-12-23: Version, Lizenz, Versionen/Downloads, `unsafe` im Quelltext gezählt). Tempo und Größe gemessen mit einem eigenen 60-s-Testsignal (44,1 kHz, 16 bit, Stereo; Akkord mit leisem Rauschen), Release-Bau, ein Auftrag, Zeit inklusive Dekodieren der WAV-Quelle; „×“ = Vielfaches der Echtzeit, Größe in % des PCM. Qualität der verlustbehafteten Crates nicht gemessen (kein Hörtest, keine Vergleichsmessung) – Angaben dort nur aus den Crate-Beschreibungen.

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 399 | 2026-12-23 | F5 (verlustfreie Encoder) | **Eingebaute Encoder für FLAC, WAV, AIFF, WavPack.** FLAC: `flac-codec` 1.3.3 (MIT/Apache-2.0, `forbid(unsafe_code)`, 7 Versionen seit 07/2025, ~43 000 Downloads; RFC 9639, Tests aus der Referenz-Testsammlung; zieht nur `bitstream-io`, `md5`, `arrayvec`, `no_std_io2`, alle MIT/Apache) gegen `flacenc` 0.5.1 (Apache-2.0, 1,2 Mio. Downloads, aber `unsafe`-Umdeutungen von SIMD-Feldern, Standard-Features ziehen `crossbeam`, `serde`). Gemessen `flac-codec` gegen `flac` 1.4: Stufe 0 201× / 42,8 % (extern 742× / 42,8 %), Stufe 5 88× / 37,2 % (398× / 37,2 %), Stufe 8 79× / 36,3 % (199× / 36,4 %) – gleiche Größe, Faktor 2,5–4 langsamer, für den Konverter (mehrere Aufträge parallel) ausreichend. WavPack: `oxideav-wavpack` 0.0.6 (MIT, `forbid(unsafe_code)`, schon Dekoder seit F2) kann verlustfrei schreiben (laut Crate 1797 Ströme vom Referenz-Werkzeug geprüft); gemessen 40× (schnell) … 8× (sehr hoch), immer 42,0 % (extern `wavpack` 307× / 51,6 % schnell … 173× / 42,5 % `-hh`) – kleiner, aber deutlich langsamer; die Stufe änderte bei diesem Signal die Größe nicht. Das Crate schreibt die Gesamtlänge nur, wenn sie vorab bekannt ist; JamPlayer trägt sie beim Abschließen in alle Blockköpfe ein (Feld außerhalb der Prüfsumme). WAV/AIFF: eigene Schreiber (AIFF nach Apple AIFF 1.3: `COMM` mit 80-bit-Rate, `SSND`; Tags als ID3v2-Chunk über `lofty`). | **Umgesetzt:** eingebaut sind WAV, AIFF, FLAC (`flac-codec` =1.3.3) und WavPack verlustfrei (`oxideav-wavpack` =0.0.6) und Vorgabe. FLAC-Stufen 0–8 nach den Voreinstellungen der Referenz (Blockgröße, Mitte/Seite, LPC-Ordnung, Partitionen; die Fensterfunktionen der Stufen 6–8 kennt das Crate nicht), WavPack-Stufen schnell/normal/hoch/sehr hoch = Suchtiefe `Fast`…`Extra`. Gegenprobe in den Tests: `flac -t` und `flac -d` (gleiche Bytes), `wvunpack -v` und `wvunpack -r` (gleiche Bytes). Vorschlag: WavPack eingebaut lassen, aber wegen des Tempos später neu messen (neuere Crate-Version). |
| 400 | 2026-12-23 | F5 (Opus) | **Opus in reinem Rust.** `opus-rs` 0.1.42 (BSD-3-Clause, 40 Versionen seit 02/2026, ~370 000 Downloads, Nachbau von libopus; 286 Stellen `unsafe`, kein `forbid`), `oxideav-opus` 0.1.2 (MIT, ohne `unsafe`, SILK/CELT/Hybrid, 18 Versionen seit 04/2026, ~5 600 Downloads; Ogg-Ausgabe über das oxideav-Gerüst). Beide jung, Klangqualität gegenüber libopus unbelegt. | Extern `opusenc` bleibt der einzige Weg. Vorschlag: `oxideav-opus` in einem späteren Schritt mit Messung (z. B. Abstand zu `opusenc` bei gleicher Bitrate, Dekodieren mit `opusdec`) prüfen; `opus-rs` wegen der vielen `unsafe`-Stellen nicht. |
| 401 | 2026-12-23 | F5 (MP3) | **MP3 in reinem Rust.** `shine-rs` 0.1.6 (LGPL-2.0, 8 Stellen `unsafe`; Übertragung des Festkomma-Encoders „shine“: nur CBR, ohne Psychoakustik im Sinne von LAME, hörbar schwächer), `oxideav-mp3` 0.1.5 (MIT, ohne `unsafe`; laut Crate CBR/VBR, 933 von 952 Einstellungen von zwei fremden Dekodern ohne Beanstandung gelesen; Qualität unbelegt). `mp3lame-encoder` ist eine Anbindung an die C-Bibliothek LAME (ausgeschlossen). | Extern `lame` bleibt. Vorschlag: kein eingebauter MP3-Encoder, solange keine Qualitätsmessung gegen LAME vorliegt; `oxideav-mp3` später neu bewerten. |
| 402 | 2026-12-23 | F5 (Vorbis) | **Ogg Vorbis in reinem Rust.** `vorbis_rs` 0.5.6 ist eine Anbindung an libvorbis/libogg (C; ausgeschlossen). `oxideav-vorbis` 0.0.14 (MIT, ohne `unsafe`, 12 Versionen seit 04/2026, ~6 600 Downloads; Encoder mit Psychoakustik, eigene Liste „bekannter Lücken“, durchschnittliche Bitrate per Suche mit bis zu 15 Durchläufen). | Extern `oggenc` bleibt. Vorschlag: wie 400 später messen. |
| 403 | 2026-12-23 | F5 (AAC) | **AAC.** `oxideav-aac` 0.2.0 (MIT, ohne `unsafe`; AAC-LC, HE-AAC v1/v2, ADTS bzw. rohe Einheiten, 18 Versionen seit 04/2026, ~72 000 Downloads); für `.m4a` fehlt zusätzlich ein MP4-Schreiber. `fdk-aac` 0.8.0 ist eine Anbindung an libfdk-aac (C, Fraunhofer-Lizenz nicht GPL-verträglich; ausgeschlossen). AAC ist bisher kein Zielformat des Konverters. | Kein AAC-Ziel in F5. Vorschlag: eigener Schritt „AAC/M4A als Ziel“ (Encoder `oxideav-aac` nach Messung, MP4-Behälter eigen oder per Crate) – oder bewusst weglassen. |
| 404 | 2026-12-23 | F5 (Bedienung, Einstellungen) | **Auswahl und Einstellungen im Konverter.** Neue Zielformate AIFF (eingebaut), WavPack (eingebaut/`wavpack`) und Monkey's Audio (nur extern `mac`, liest eine WAV mit offener Länge von der Standardeingabe; kein Debian-Paket, der Hinweis sagt das). Zeile „Format“ rechts daneben „Encoder“: „eingebaut“ oder „extern (Programm)“, je Format gespeichert (`convert.external`, Liste der Formate mit externem Encoder; leer = überall eingebaut); wählbar nur, wo es beides gibt; fehlt das gewählte Programm, ist „Konvertieren“ gesperrt (kein stiller Rückfall). Neue Zeile „Bit-Tiefe“ (WAV/AIFF 16/24; FLAC, WavPack, Monkey's Audio „wie die Quelle“/16/24) mit „Dither an/aus“ daneben (Vorgabe an: TPDF ±1 LSB, nur wenn Auflösung verloren geht – Quelle feiner oder unbekannt, Abtastrate gewandelt oder abgemischt; eine 16-bit-Quelle nach 16 bit bleibt bitgleich). Abtastrate zusätzlich 88,2 und 96 kHz. Fenster bleibt 540×400 (passt auf 640×480). Tags und Titelbild, mehrere Aufträge, Fortschritt und Abbruch (`ZIEL.part`) wie bisher, auch für die eingebauten Encoder. Quellen aus F4 geprüft: DSF, MOD, XM und MIDI (nur mit SoundFont; ohne SoundFont Fehler mit Meldung) → FLAC. | Wie beschrieben umgesetzt. Offen: Soll Dither auch für die verlustbehafteten externen Ziele gelten (jetzt ja, sie bekommen 16 bit)? Soll ein fehlendes externes Programm still auf „eingebaut“ zurückfallen? |

### Antwort des Spec-Teams zu 399–404 (2026-12-23)

Einverstanden (399–403). Zu 404: Dither auch für verlustbehaftete externe Ziele – einverstanden;
kein stiller Rückfall auf „eingebaut“ – einverstanden (klare Meldung). Tempo des eingebauten
FLAC/WavPack als bekannte Grenze im CHANGELOG nennen.

Zusammengeführt (8b31aec) ohne Konflikte; Code identisch mit dem vom Implementierungs-Team geprüften
Stand t09-f5 (make ci grün, 1129 Tests) – daher kein zweiter Lauf (neues Verfahren, Wunsch des
Projektinhabers nach schnellerer CI).

## Rückfragen zu F5b „Editor-Symbol, schnellere CI“ (2026-12-23, Branch t09-f5b; JamPlayer-Festlegung)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 405 | 2026-12-23 | F5b A (Editor-Symbol, Rückfrage 375) | **Fensterkennung des Editors.** Bisher meldete das Editorfenster die Kennung des Players (WM_CLASS `jamplayer` / `io.github.blacki73.JamPlayer`, Wayland-App-ID des Players) und das Player-Fensterbild; `StartupWMClass=jam-skin-editor` der Editor-Desktop-Datei passte zu keinem Fenster. | **Umgesetzt:** `assets/JAMSkinEditorIcon.svg` als `packaging/common/icons/io.github.blacki73.JamPlayer.SkinEditor.svg` übernommen (`assets/` unverändert), `make icons` erzeugt die PNGs 32/64/128/256 für beide Symbole, `committed_pngs_are_current` prüft beide. deb/AppImage (Variante `editor`) nehmen das eigene Symbol, `check-dist.sh` vergleicht die installierten Symbole mit den Quellen. jam-render kennt die Programmkennung (`icon::set_app(App::SkinEditor)`, gesetzt am Anfang von `main` des Editors): Fensterbild (`_NET_WM_ICON`) aus den Editor-PNGs, WM_CLASS `jam-skin-editor` / `io.github.blacki73.JamPlayer.SkinEditor`, unter Wayland die App-ID des Editors; `StartupWMClass` der Desktop-Datei auf die App-ID gesetzt. Gerendert geprüft (256 und 32 px: graues „jamp“-Notenzeichen mit orangem Stift, durchsichtiger Grund). Neuer Test: Editor-GUI-Test prüft `_NET_WM_ICON` und WM_CLASS, jam-render-Test `editor_icons_differ`. |
| 406 | 2026-12-23 | F5b B1 (Bauprofile) | **Optimierte Abhängigkeiten im Entwicklungsbau.** `[profile.dev.package."*"] opt-level = 2` wirkt auch auf `make build`/`make run`/`make editor` (Debug-Bau), nicht nur auf Tests; eigene Crates im Testprofil `opt-level = 1`. Debug-Assertions und Überlaufprüfungen bleiben an. Wirkung (Summe der Einzelläufe aller jamplayer-Unit-Tests): 444 s → 17 s, davon ein Test 347 s → 0,3 s (siehe 408); Formattests 33 s → 3 s; jamplayer-Oberflächentests nacheinander 194 s → 142 s. Erster Bau nach der Umstellung: alle Testprogramme 3,5 min (8 Aufträge). | **Umgesetzt** wie beauftragt. Nachteil: im Debugger sind Abhängigkeiten optimiert (Variablen teils „optimized out“); bei Bedarf lokal mit `CARGO_PROFILE_DEV_PACKAGE__OPT_LEVEL`… übersteuern – nicht im Makefile. |
| 407 | 2026-12-23 | F5b B2/B3 (Threads, gleichzeitige Stufen) | **Aufbau von `make ci`.** Unit-Tests mit `TEST_THREADS` = `nproc` (12; als `RUST_TEST_THREADS` exportiert). Neues Skript `tools/ci-run.sh`: einmal bauen (dieselben cargo-Aufrufe mit `--no-run`), dann Gruppe 1 „test + formats“ gleichzeitig, dann Gruppe 2 „jamplayer-Oberfläche in 3 Teilen + Editor + Wayland + Desktop“ gleichzeitig, jede Stufe mit eigenem `xvfb-run -a` (versetzte Startnummern gegen das Wettrennen um Bildschirmnummern) bzw. weston, eigenem Session-Bus, eigenen XDG-Verzeichnissen, eigenem Protokoll (bei Fehler vollständig ausgegeben), Zeiten in `target/ci-logs/summary.txt`. Über den Auftrag hinaus: die jamplayer-Oberflächentests (32 Tests, nacheinander ~140 s) laufen in `GUI_SHARDS` = 3 Teilen auf je eigenem Xvfb, weil sie sonst allein die Laufzeit bestimmen. Die Stufen mit Bildschirm wählen ihr Testprogramm mit `cargo test --workspace --test NAME` (statt `-p jamplayer`), und `$(REAP)` startet `target/debug/jam-reap` direkt statt über `cargo run` – sonst baute cargo in jedem Lauf jam-net/jamplayer/rustls neu (35–50 s, BUG-044); `tools/wayland-test.sh` entsprechend. Ergebnis `time make ci` (warm, 12 Kerne): vorher 747 s / 753 s, nachher 102 s / 94 s (fmt-check 2 s, clippy 8–12 s, Bauen 1,4 s, test 29 s ∥ formats 3 s, Bildschirm-Stufen 60 s: Teile 60/47/36 s, Editor 16 s, Wayland 14 s, Desktop 4 s). Unit- und Formattests laufen bewusst nicht gleichzeitig mit den Oberflächentests (CPU-Last, Wackeln). | **Umgesetzt**; `make test-gui` und `make test-desktop` laufen über dasselbe Skript, `make test`, `make test-formats`, `make test-wayland` wie bisher einzeln. Vorschlag: bei mehr Oberflächentests `GUI_SHARDS` erhöhen. |
| 408 | 2026-12-23 | F5b B4 (langsamste Tests) | **Was an den langsamsten Tests geändert wurde.** Gemessen je Test einzeln (`--list`, `--exact`). Vorher die 15 langsamsten Unit-Tests: `mlwin::content_without_grouping` 347 s, `mlwin::rating_click_in_table` 23 s, `mlwin::double_click_and_drag_to_playlist` 13 s, `desktop::radio_track_id_per_icy_title` 6,8 s, `formwins::rating_and_cover_in_forms` 3,6 s, `mlwin::remove_asks_and_keeps_files` 3,1 s, `pcctl::subscribe_stream_resume_played_download` 2,5 s, `mlwin::grouping_and_tree_filter` 2,1 s, `schedctl::dialog_saves_settings_and_restart` 1,6 s, `wayland_menu_anchors_and_test_hook` 1,5 s, `visual_display_mode_in_session` 1,4 s, `plmanage::notices_use_own_message_window` 1,2 s, `settings_dialog_applies_and_saves` 1,0 s, `formwins::infobox_synced_lyrics` 1,0 s, `formwins::quick_info_after_dwell` 1,0 s. Ursache der mlwin-Zeiten: die Tests suchten Treffer, indem sie jedes Pixel der Bibliothekslisten mit `library_hit` abfragten, das die Listengeometrie jedes Mal neu aufbaut (Baum und Tabelle, ~30 000 Abfragen). Jetzt: Suche über eine Spalte und nur in der passenden Liste, linker Rand nur in der gefundenen Zeile, Index-Zelle im 3-px-Raster – gleiche Prüfungen (Zeilenhöhe, Abstand, Einrückung 4–7 bzw. 3–6 px). Nachher (mit Profil): längster Unit-Test 6,8 s (Radio, Titelwechsel in Echtzeit nach 5 s), alle übrigen ≤ 2,4 s. Oberflächentests vorher: `podcast_subscribe_stream_resume` 23 s, `radio_record_two_titles` 9 s, `sleep_timer_stops_playback` 7 s, `playlist_manage_export_import` 7 s, `hls_open_address_plays_with_title` 7 s, `radio_browser_search_and_play` 6 s, `scrobble_listenbrainz_mock` 6 s, `convert_two_titles_to_flac` 6 s, `smoke_convert_wav` 6 s, `settings_language_and_skin` 5 s, `smoke_settings_fileinfo_infobox` 5 s, `radio_open_address_shows_icy_titles` 5 s, `skins_run_scripts_without_errors` 5 s, `window_resize_detach_snap_restore` 4 s, `smoke_library_smart_playlist` 4 s. Feste Wartezeiten: im Podcast-Test 4 s Weiterspielen → 1 s (die Prüfung „Position hinter der alten, nicht von vorn“ bleibt gleich scharf: alt ≥ 8 s, von vorn wäre ~1 s). Der Versuch, den Titelwechsel im Radio-Unit-Test von 5 s auf 1,5 s vorzuziehen, wackelte unter Last (ein Lauf rot) und wurde zurückgenommen. Die übrigen festen Pausen der Oberflächentests (meist 150–300 ms nach Klicks, 800 ms nach dem ersten Fenster, 3 s „Position bleibt stehen“ beim Schlaftimer) warten auf nichts Beobachtbares (Verarbeitung im Programm, Zeichnen) oder sind selbst die Prüfung; sie bleiben, die Zeit holt die Aufteilung in drei Teile. Testdaten: keine übergroßen Dateien gefunden (längste WAVs 60 s Stille, 44,1 kHz Stereo, etwa 10 MB – nötig, weil diese Tests in Echtzeit abspielen; das Schreiben dauert Millisekunden; Testskins klein). | **Umgesetzt** (mlwin-Suchhilfen, Podcast-Wartezeit). Vorschlag: für die 800-ms-Pausen nach dem Fensterstart später ein Bereit-Signal des Programms (z. B. Zeile im Debug-Protokoll), dann durch Warten darauf ersetzen. |

### Antwort des Spec-Teams zu 405–408 (2026-12-24)

Einverstanden (405–408). Zu 408: Bereit-Signal für den Fensterstart in F6 mitnehmen, wenn klein.
Nachgemessen nach dem Zusammenführen (9a29758): erster Lauf nach der Profiländerung 440 s (Bau
252 s), zweiter Lauf **94 s** gesamt (vorher ~750 s); make ci grün (1130 Tests).

## Rückfragen zu F6a „Playlist, Eingabefelder, Hauptfenster“ (2026-12-24, Branch t09-f6; BUG-026 bis BUG-037)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 409 | 2026-12-24 | Katalog (`skin-data-providers-katalog.md`), alle Aktionen aus `docs/spec/**` | **Bisher „nicht unterstützte“ Aktionen.** Jetzt angebunden (einfach, über vorhandene Befehle): `acOptions`, `acOptionSkins`/`Hotkeys`/`Langs`/`Plugins` (Einstellungen, ohne Seitenwahl), `acMainStayOnTop` (mit `State`), `acUtilsAudioLibrary` (mit `State`), `<Formular>.Minimize`, `acMainOpenFiles`/`OpenFolder`/`AddFiles`/`AddFolder`/`AddURL`, `acMainOpenPlaylist`/`AddPlaylist` (Playlist importieren), `acMainAbout`, `acHelp` (Über), `acUtilsAudioConverter`, `acSendToAudioConverter`, `acUtilsTagEditor`/`acSendToTagEditor` (Dateiinfo mit Tag-Bearbeitung), `acPlaylistDelete{Selected,NonSelected,Duplicates,NonExists,All}`, `acPlaylistSortBy{Title,Artist,FileName,Duration}`, `acPlaylistSortRandomize`, `acPlaylistReverse`, `acPlaylistNew`, `acPlaylistRename`, `acPlaylistClose` (löschen mit Nachfrage), `acPlaylistSave` (exportieren), `acPlaylistNext`/`Prev` (Playlist wechseln, rundum), `acPlaylistPlayFocusedItem`, `acPlaylistOpenFolderWithSelectedFile`, `acPlayableFileFolder`, `acPlaylistFocusedItemShowQTE`, `acPlaylistCopySelectedToClipboard`, `acPlayableFileAddBookmark`, `acPlaylistAddSelectedToBookmarks` (Lesezeichen des laufenden Titels), `acPlayableFileSetMark0`…`5` (Bewertung des laufenden Titels), `acSearchQuick`, `acSearchAdvanced`. Ein Knopf an `….State` einer dieser Aktionen wirkt wie die Aktion. **Noch nicht unterstützt (Vorschlag):** Warteschlange (`acQueueManager`, `acQueueClear`, `acPlaylistAddSelectedToQueue`, `acPlaylistInsertToQueueBeginning`, `acPlaylistInsertAfterPlayingItem`) – eigener Schritt mit der Warteschlange; Tempo/Geschwindigkeit (`acPlayerSpeed*`, `acPlayerTempo*`) – erst mit Zeitdehnung im DSP; `acPlayerRepeatPartAB`, `acPlayerStopAtEnd`, `acPlayerPauseOnNextTrack`, `acPlayerAutoJumpToNextTrack`, `acPlayerJumpToTime`, `acPlayerCrossMixing`, `acMainDSPManager{CrossMixing,DSP,SilenceRemover,SoundEffects,VolumeNormalization}` – Wiedergabe-Schritt; `acPlaylistNextAndPlay`, `acPlaylistPrevAndPlay`, `acPlaylistPlayPrevious`, `acPlaylistShowPlayable`, `acPlaylistFindNewFiles`, `acPlaylistReloadTags`, `acPlaylistReloadTagsForSelectedFiles`, `acPlaylistReloadFromPreimage`, `acPlaylistSaveAsTrackList`, `acPlaylistCloseOthers`, `acPlaylistManager`, `acPlaylistFindInML`, `acPlayableFileFindInML`, `acPlaylistDeleteSwitchedOff*`, `acPlaylistDeleteSelectedPhysically`, `acPlayableFileDeletePhysically`, `acPlayableFileToggleSwitchInPlaylist`, `acPlayableFileCopyToLastPath`, `acCopyTo`, `acMoveTo`, `acPlayableFileNextBookmark`/`PrevBookmark`, `acPlayableFileShowFileInfo(AtCursor)`, `acMainBookmarksManager`, `acMainOpenFolderInNewPlaylist`, `acMLReloadTags*`, `acMLTableDeleteSelectedPhysically`, `acFormsTogglePlaylistVisibility`, `acFormsToggleTrayControlVisibility`, `acVisualNext`/`Prev`/`Fullscreen` – Playlist- bzw. Bibliotheks-Schritt (F6b?); physisches Löschen nur mit Nachfrage. Bitte Reihenfolge festlegen. | Liste wie links; nicht angebundene werden weiter gemeldet (mit eigenem Namen, `AIMP…` → `JAMP…`). |
| 410 | 2026-12-24 | BUG-029, Katalog `acSearchAdvanced` | **Erweiterte Suche.** Der Katalog sagt nur „erweiterte Suche“. Umgesetzt: kleiner Dialog (wie „Umbenennen“) mit einem Suchtext; gesucht wird in Titel, Interpret, Album und Pfad aller Playlists, zuerst in der angezeigten; die erste Playlist mit Treffern wird gezeigt und mit der Schnellsuche gefiltert; ohne Treffer eine Meldung. Wie sieht der Dialog im Original aus (Felder, Optionen, Ergebnisliste)? | [UNBESTÄTIGT] wie links. |
| 411 | 2026-12-24 | BUG-027/033, `PopupMenu` (Katalog: `pmQuickOptions`, `pmUtilities`, `pmManagePlaylist`, `pmMLGroupingPresets`, Altwert `pmDelete`) | **Inhalt der neuen Menüs.** „Entfernen“ (`pmDelete`): ausgewählte, nicht ausgewählte, doppelte, nicht vorhandene, — , alle (nach den `acPlaylistDelete*`-Aktionen). „Playlist verwalten“: neue, umbenennen, löschen, exportieren, importieren (wie das Kontextmenü der Karte). „Schnelleinstellungen“: Immer im Vordergrund, Wiederholen, Zufällig, Schließen in den Infobereich. „Werkzeuge“: Konvertieren, Radio-Browser, Podcasts, Schlaftimer, Wecker. Gruppierungsvorlagen wie in der Bibliothek. Im Kontextmenü der Playlist steht jetzt „Entfernen ▸“ vor „Ausgewählte entfernen“ (`ui-menus.md` §5). Bitte bestätigen oder die Einträge des Originals nennen. | [UNBESTÄTIGT] wie links. |
| 412 | 2026-12-24 | BUG-031, `skin-list-controls.md` §3.7 | **Rückmeldung beim Ziehen.** Ab der Ziehschwelle (4 px) eine Einfügelinie 2 px in der Schriftfarbe der Einträge (`ItemLine1Fonts`, sonst FF3096FA) an der Oberkante der Zielzeile bzw. unter der letzten Zeile; neben der Maus (12 px rechts unten) ein Kästchen FF3096FA mit der Anzahl in Weiß. Außerhalb der Liste keine Linie. Ein Gruppenkopf ist ziehbar und verschiebt die ganze Gruppe. Einen echten Mauszeiger mit Zahl setze ich nicht (das Fenstersystem bietet keine eigenen Zeigerbilder über unsere Schicht). Wie zeigt das Original Linie und Anzahl? | [UNBESTÄTIGT] wie links. |
| 413 | 2026-12-24 | BUG-032 | **Kopieren/Verschieben zwischen Playlists.** Strg+C/Strg+X: eigene Ablage (alle Angaben inkl. CUE-Abschnitt) und Dateiliste `text/uri-list` (RFC 2483, `file://`, Adressen unverändert) in die Zwischenablage (`wl-copy --type`/`xclip -t`). Strg+V hängt **am Ende** der angezeigten Playlist an; liegt in der Zwischenablage inzwischen etwas anderes, gelten deren Dateien bzw. Pfade (eine je Zeile). Ziehen auf eine Registerkarte: verschieben, mit Strg kopieren (in eine intelligente Playlist nichts; aus einer intelligenten wird „verschieben“ zu „ausblenden“). Einfügen nach dem fokussierten Eintrag statt am Ende? | [UNBESTÄTIGT] am Ende. |
| 414 | 2026-12-24 | BUG-027/033/036/037 | **Bitte gegen das Original prüfen (Pandemic, Inspektor):** welche Bindung bzw. welches `PopupMenu` haben (a) der Knopf rechts neben „−“ und der „Blatt“-Knopf in der Playlist-Fußleiste, (b) Stern und Hamburger im Playlist-Kopf, (c) der dritte linke Titelleisten-Knopf, (d) der Bibliotheksknopf unter dem EQ-Knopf? Ich vermute (b) Stern = `prvBookmarks.ContextMenu`, Hamburger = `pmManagePlaylist`; (d) `acUtilsAudioLibrary` bzw. `.State`. Alles Unbekannte wird jetzt gemeldet (Aktion oder „Menü „pm…““), der Projektinhaber kann die Meldung also auch nennen. | Vermutungen umgesetzt (siehe links). |
| 415 | 2026-12-24 | BUG-030, `skin-editor-properties.md` (`TASESearchEdit`) | **Farben der Markierung.** `SearchEdit`: `SelectionColor`/`SelectionTextColor` des Felds, sonst die Vorgaben FF3096FA/FFFFFFFF aus `skin-editor-properties.md` (Wert dort mit [OCR?]). Eigene Dialoge: immer FF3096FA mit weißer Schrift, unabhängig vom Skin (Kontrast in hellen und dunklen Paletten). Einverstanden? | [UNBESTÄTIGT] wie links. |

### Antwort des Spec-Teams zu 409–415 (2026-12-24)

Einverstanden (409–413, 415); zu 413: Einfügen nach dem fokussierten Eintrag, ohne Fokus am Ende.
Zu 414 – Spec-Team hat JamPlayer (Stand 83414ca) mit Pandemic im Referenz-Xvfb bedient
(`spec-ref/shots/ref/bug035/g-*.png`, `h-*.png`, nicht im Repo):
- Fußleiste: „−“ öffnet „Entfernen“ ✓; Blatt-Knopf öffnet „Playlist verwalten“ ✓; Lupe öffnet
  „Erweiterte Suche“ ✓ – **aber Escape schließt den Dialog nicht**; Doppelpfeil fokussiert die
  Schnellsuche ✓; der Knopf rechts neben „−“ (drei Punkte, x≈97) zeigt **keine Reaktion**.
- Titelleiste links: Knopf 1 Hauptmenü ✓, Knopf 3 Menü „Werkzeuge“ ✓, Knopf 2 öffnet **kein
  sichtbares Fenster** (acOptions? Einstellungsfenster prüfen). Rechts: unter Xvfb ohne Fenstermanager
  nicht beurteilbar.
Referenz AIMP (BUG-038): Bibliotheksfenster bei Pandemic frei in der Größe änderbar (400×300 und
1200×900 übernommen).

Zusammengeführt (83414ca); Code identisch mit dem geprüften Stand t09-f6 (make ci grün, 1143 Tests).


## Rückfragen zu F6b „Musikbibliothek, Skin-Editor, Restpunkte 414“ (2026-12-24, Branch t09-f6b; BUG-038 bis BUG-043)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 416 | 2026-12-24 | Bedienprobe 414 (Knopf rechts neben „−“), `skin-data-providers.md` §10 v0.9 | **Knopf ohne Reaktion.** Ohne Blick in den Skin kann ich die Bindung des Drei-Punkte-Knopfs nicht sehen. JamPlayer meldet jetzt auf stderr (je Fall einmal): Druck auf einen **gesperrten** Knopf („Hinweis: Aktion „…“ ist gerade nicht verfügbar“), Knopf **ohne Aktion, Menü und Skript** („Knopf „…“ ohne Aktion“) und unbekanntes `PopupMenu` (wie F6a). Außerdem sind `acPlaylistFocusedItemShowQTE` und `acPlaylistOpenFolderWithSelectedFile` (seit F6a angebunden) jetzt verfügbar, sobald die Playlist Einträge hat; im Ruhezustand bleiben sie gesperrt (v0.9). Bitte bei der nächsten Bedienprobe die stderr-Zeile zum Knopf nennen; welche Aktion bzw. welches Menü hat er in AIMP? | Wie links. |
| 417 | 2026-12-24 | BUG-041, `skin-list-controls.md` §3.10 Punkt 3, Rückfrage 268 | **Alphabet-Index ohne Gruppierung.** Nach 268 bildet der Index die Anfangsbuchstaben der oberen Ebene der linken Liste; ohne Gruppierung sind das die Musikordner (Pfad `/root/…` → nur „R“ – Ursache von BUG-041). Vorschlag: **ohne Gruppierung** Anfangsbuchstaben der **Interpreten** aller Titel (ohne Interpret der von „(unbekannt)“, wie in der Gruppierung nach Interpret); ein Buchstabe beschränkt dann die **Tabelle** auf Titel dieser Interpreten, die linke Liste bleibt. Mit Gruppierung unverändert (obere Ebene, beschränkt die linke Liste). Einverstanden, oder speist in AIMP eine andere Spalte den Index? | So umgesetzt. |
| 418 | 2026-12-24 | BUG-039, `skin-data-providers.md` §10 v0.10 (Testfall 7), `skin-library.md` §1 | **Gruppierungsauswahl.** Ein Knopf, der an `prvMusicLibraryManager.GroupingPresets` gebunden ist (als `DisplayValue` oder `Action`), öffnet unter sich die Liste der Vorlagen (Keine Gruppierung, Interpret, Interpret/Album, Album, Genre, Jahr, Ordner; gewählte mit Haken). Ursache war außerdem, dass Menüwünsche aus dem Bibliotheksfenster (`PopupMenu` an Knöpfen) verworfen wurden. Einverstanden? | So umgesetzt. |
| 419 | 2026-12-24 | BUG-040, `skin-list-controls.md` §3.2 | **Bildlaufleisten der Tabelle.** (a) Eingebaute waagerechte Leiste (§3.2) jetzt bedienbar: Knöpfe je 40 px, Spur eine Seite, Schieber ziehen, Mausrad über der Leiste waagerecht. (b) Neu eine eingebaute **senkrechte** Leiste rechts neben den Zeilen, wenn nicht alle passen, mit `TextureButtonsVert` (Einzelbild 0 oben, 4 unten), `TextureBackgroundVert`, `TextureThumbVert` nach dem Muster der waagerechten [Namen UNBESTÄTIGT], ersatzweise deren waagerechte Texturen bzw. graue Flächen; Breite = größte Einzelbildbreite, sonst Höhe der waagerechten Leiste, sonst 10. (c) Eine senkrechte `ScrollBar` des Skins an `MLTable`/`MLGroupingTree` (`Viewport`, `Scrolling` oder `ScrollBarVert` → `Action`, Name auch über den Verknüpfungsnamen wie BUG-026) zeigt Lage und Anteil, blättert wie eine Ansicht (W4) und ersetzt die eingebaute senkrechte; `….Viewport`/`Scrolling`/`ScrollBarVert` liefert 1, wenn nicht alle Zeilen passen. Waagerechte `ScrollBar` des Skins an der Tabelle unterstützt die Engine nicht (Bildlaufleisten des Skins sind bisher nur senkrecht). Welche Variante nutzt Pandemic, und wie heißen die senkrechten Texturen? | So umgesetzt. |
| 420 | 2026-12-24 | Bedienprobe 414 (Escape, Titelleiste Knopf 2) | **Tastatur der Dialoge ohne Fenstermanager.** Ursache des Escape-Fehlers: Unter X11 ohne Fenstermanager setzt `focus_window` den Fokus nicht (es geht über `_NET_ACTIVE_WINDOW`); die Tasten gingen ans Hauptfenster. Jetzt setzt JamPlayer den Fokus eines neuen Dialogs mit Texteingabe ohne Fenstermanager selbst (nach dem ersten Bild); Escape schließt damit alle eigenen Dialoge (alle behandelten Escape schon, geprüft: Adresse/Umbenennen/Suche, Meldungen, Einstellungen, Dateiinfo, intelligente Playlist, Zeitplaner, Konverter, Radio-Browser, Podcasts; GUI-Test mit „Adresse öffnen“). **Knopf 2:** `acOptions` öffnet im Test das Einstellungsfenster (mit Bild); ist der Knopf anders gebunden, steht jetzt ein Hinweis auf stderr (416). Bitte bei der nächsten Probe die stderr-Ausgabe zum Knopf beilegen. | Wie links. |

### Antwort des Spec-Teams zu 416–420 (2026-12-24)

Einverstanden (417–419). Zu 416/420 – Bedienprobe mit Pandemic (Stand a5613ae): Titelleiste Knopf 2
öffnet jetzt „Einstellungen“ ✓; der Drei-Punkte-Knopf meldet „Menü „pmMisc“ wird noch nicht
unterstützt“. Inhalt von `pmMisc` in AIMP beobachtet und in `ui-menus.md` §5 ergänzt → Umsetzung in F6c.
BUG-045 in F6c untersuchen.

Zusammengeführt (a5613ae); Code identisch mit dem geprüften Stand t09-f6b (make ci grün, 1152 Tests).


## Rückfragen zu F6c „pmMisc, Podcasts, Suche, Aktionsnamen, Kurzinfos, Formate“ (2026-12-24, Branch t09-f6c; BUG-045)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 421 | 2026-12-24 | ui-menus.md §5 (pmMisc, „Save tracklist“) | **Format der Titelliste.** Die Spec nennt nur „Textdatei“. Umgesetzt: UTF-8, je Zeile „N. Interpret – Titel (m:ss)“ (ohne Interpret nur Titel, ohne Dauer ohne Klammer), Reihenfolge der Playlist, Vorschlag `<Playlist>.txt`. | Wie beschrieben. Frage: anderes Format gewünscht (z. B. mit Pfad oder Album)? |
| 422 | 2026-12-24 | ui-menus.md §5 (Undo/Redo) | **Rückgängig/Wiederholen.** JamPlayer hat keinen Verlauf der Playlist-Änderungen; ein Verlauf (alle Änderungsarten: Einfügen, Entfernen, Verschieben, Sortieren, Tags) ist zu groß für F6c. | Einträge mit Kürzeln Strg+Z / Umschalt+Strg+Z ausgegraut. Frage: Verlauf in einem eigenen Schritt umsetzen, wie tief? |
| 423 | 2026-12-24 | ui-menus.md §5 (Find new files, Find missed files…) | **Bedeutung.** „Neue Dateien suchen“: Ordner der Playlist-Dateien (oberste gemeinsame Ordner) erneut durchsuchen, unbekannte Audiodateien am Ende anhängen (nicht bei Smart-Playlists). „Fehlende Dateien suchen…“: nicht vorhandene Dateien zählen und nach Rückfrage entfernen (ohne Fund: Hinweis). „Alle verfügbaren markieren“ = alle nicht fehlenden. | Wie beschrieben. Frage: Soll „Fehlende Dateien suchen…“ stattdessen verschobene Dateien wiederfinden (gleicher Name in den Musikordnern)? |
| 424 | 2026-12-24 | Auftrag F6c Punkt 2 (Podcasts) | **Gehörte Folgen.** Die Playlist „Podcasts“ zeigt nur ungehörte Folgen; eine als gehört markierte Folge verschwindet beim nächsten Abgleich, die gerade laufende bleibt bis zum Wechsel. Einträge anderer Herkunft in dieser Playlist bleiben am Ende stehen. Die Playlist entsteht erst, wenn es Folgen gibt. | Wie beschrieben. Frage: Gehörte lieber ausgegraut stehen lassen? |
| 425 | 2026-12-24 | skin-object-model-katalog (`Hint`), Auftrag F6c Punkt 5 | **Kurzinfos: Verzögerung und Aussehen** stehen nicht in der Spec. Umgesetzt: 600 ms Verweilen, höchstens 8 s sichtbar, rechts unterhalb der Maus (12/20 px), Schrift und Farben des Skin-Menüs (Feldfarbe, Rahmen 1 px), Innenabstand 6/3 px, höchstens 420 px breit (einzeilig). Nach einem Klick erst wieder, wenn die Maus das Element verlassen hat. | Wie beschrieben. Frage: Werte aus AIMP beobachten? |
| 426 | 2026-12-24 | Auftrag F6c Punkt 5 (eigene Fenster) | **Kurzinfos in eigenen Fenstern.** Umgesetzt für Hauptfenster, abgelöste Playlist und Bibliothek (Skin-Formulare). Die eigenen Dialoge (Einstellungen, Dateiinfo, Suche usw.) haben beschriftete Knöpfe und zeigen keine Kurzinfos. | Wie beschrieben. Frage: Kurzinfos auch für Symbolknöpfe der eigenen Dialoge? |
| 427 | 2026-12-24 | Auftrag F6c Punkt 4 (Aktionsnamen) | **Abweichung: Originalnamen an der Skin-Schnittstelle.** Die Skins rufen die Originalnamen (`ac*`, `AIMP*`) auf; die Engine (jam-skin-engine) und die Zuordnung der Aktionen vergleichen deshalb weiter mit diesen Zeichenketten. Eigene Namen (Tabelle `docs/spec/eigene-aktionsnamen.md`, 100 Einträge) erscheinen in Meldungen, Kurzinfos und Dokumentation; nicht in der Tabelle: `AIMP…` → `JAMP…`, `acX` → `cmd.X`. | Wie beschrieben. Frage: Auch intern (Rust-Bezeichner, Enum-Varianten) vollständig umbenennen? |
| 428 | 2026-12-24 | Auftrag F6c Punkt 3 (Podcast-Suche) | **Suche statt Adressdialog.** „Podcast abonnieren“ öffnet jetzt den Suchdialog (Suchwort, Land, Feed-Adresse in einem Fenster); der alte Adressdialog entfällt. Land: aus `LANG` bzw. der Einstellung (2 Buchstaben, leer = aus der Sprache), gespeichert in `podcasts.search_country`. Hinweis „Suche über Apple Podcasts“; „Podcast-Seite öffnen“ nutzt `collectionViewUrl` (nur http/https, über `xdg-open`). Drossel: höchstens 20 Anfragen in 60 s (gleitend), gleiche Anfrage 1 h aus dem Speicher. | Wie beschrieben. Frage: Weitere Quelle (z. B. Podcast Index, braucht Schlüssel) vorsehen? Die Schnittstelle `PodcastSource` ist austauschbar. |
| 429 | 2026-12-24 | BUG-045, Internetradio-Status | **Status nach Stromende.** Damit der letzte Titel hörbar angezeigt wird, bleibt der Radio-Status nach dem Schließen des Dekoders bestehen, bis der nächste Strom schließt (ohne Player wie bisher sofort entfernt). | Wie beschrieben. |
| 430 | 2026-12-24 | Antwort 392 (DSD +6 dB) | **Begrenzer.** Umgesetzt als zustandslose weiche Kennlinie je Sample: bis 0,9 (−0,9 dBFS) genau doppelt, darüber `0,9 + 0,099·tanh((|y|−0,9)/0,099)`, Obergrenze 0,999; Spulen bleibt sample-genau. Kein vorausschauender Begrenzer (würde Verzögerung bringen). Einstellung „DSD +6 dB (mit Begrenzer)“ auf „Wiedergabe“, Vorgabe aus, wirkt ab dem nächsten Titel. | Wie beschrieben. Frage: echter Begrenzer mit Vorschau gewünscht? |
| 431 | 2026-12-24 | Antworten 396/397 | **SoundFont und DSD-Tags.** SoundFont: ohne Wahl wird bei jedem MIDI-Titel `/usr/share/sounds/sf2/` durchsucht (Reihenfolge laut Antwort 396); die Einstellung zeigt „automatisch: <Pfad>“; die Meldung ohne Fund nennt das Paket. DSF: Tag-Editor schreibt ID3v2 (ersetzt am Metadatenzeiger bzw. hängt an, passt Dateigröße und Zeiger an; Datei an Ort und Stelle gekürzt/verlängert, Audiodaten unberührt). DSDIFF bleibt nur lesbar. | Wie beschrieben. Frage: DSDIFF (`ID3 `-Chunk) auch schreiben? |
| 432 | 2026-12-24 | Antwort 377 (8-Bit-TTA) | **Eigene Dekodierung.** Neues Modul `jam-audio/src/tta8.rs` (~300 Zeilen) für TTA1 Format 1 mit 8 Bit; 16/24 Bit weiter über `oxideav-tta`. Den Aufbau habe ich am Quelltext des MIT-Crates nachvollzogen (Recherche zu Crates erlaubt), nicht an libtta/ttaenc. Für 8 Bit weicht Stufe B ab (`prev·15 >> 4` statt `prev·31 >> 5`); das habe ich am Ergebnis von `ttaenc` 3.4.1 geprüft (`make test-formats`: bitgleich). Verschlüsselte TTA (Format 2) mit 8 Bit: Meldung. | Wie beschrieben. |
| 433 | 2026-12-24 | Auftrag F6c Punkt 6 (Formatliste) | **Filter der Dateiauswahl.** Neben „Audiodateien und Playlists“ je Formatgruppe ein Filter (14 Gruppen, Namen fest mit Endungen, z. B. „TTA (*.tta)“), dazu „Playlists“ und „Alle Dateien“. Ein Test prüft, dass die Gruppen genau die Audio-Endungen abdecken. `.aac` (ADTS) und WMA sind nicht in der Liste (nicht geprüft bzw. nicht unterstützt). | Wie beschrieben. Frage: `.aac` aufnehmen? |

### Antwort des Spec-Teams zu 421–433 (2026-12-24)

Einverstanden (421–433). Zu 427: Originalnamen nur an der Skin-Schnittstelle, sonst eigene Namen – so
gewollt. Zu 432: Nachvollziehen am MIT-Quelltext ist zulässig (nur AIMP unterliegt dem Cleanroom);
Herkunft im Modulkopf nennen. Zu 422: Undo/Redo der Playlist als späterer Schritt vormerken.

Zusammengeführt; Code identisch mit dem geprüften Stand t09-f6c (make ci grün, 1183 Tests).


## Rückfragen zu F7 „Freigabe 0.9.0 vorbereiten“ (2026-12-24, Branch t09-f7)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 434 | 2026-12-24 | Auftrag F7 Punkt 5 (Lizenzhinweise) | **Befund: Pflichthinweise fehlten.** Bis 0.9.0-Vorbereitung lag den Paketen nur der MPL-2.0-Hinweis (symphonia, symphonia-opus) bei. MIT, BSD-3-Clause, Apache-2.0, ISC und Zlib verlangen bei Weitergabe in Binärform ebenfalls Urhebervermerk und Lizenztext; das betraf schon die Pakete 0.5.0–0.8.0. Jetzt: `tools/third-party.py write` erzeugt je Programm `packaging/common/licenses/THIRD-PARTY-LICENSES-<programm>.txt` (jamplayer 269 Crates, jam-skin-editor 133) aus `cargo tree -e normal` und den mitgelieferten Lizenz-/NOTICE-Dateien (gleiche Texte einmal); 5 Crates ohne Datei (dasp_sample, lofty, lofty_attr, ogg_pager, rustysynth) bekommen den MIT-Text mit den Autoren aus Cargo.toml. Installiert als `/usr/share/doc/<paket>/THIRD-PARTY-LICENSES` (.deb, AppImage), dazu ein Absatz in `copyright`. `check-dist` vergleicht die Liste mit `cargo tree` und bricht bei Abweichung ab. Kein `cargo about` (wäre ein weiteres Werkzeug im Container); Python nur zum Erzeugen, geprüft wird in Bash. | Wie beschrieben. Frage: Sollen die älteren Pakete (0.5.0–0.8.0) nachträglich ergänzt bzw. als Hinweis im Release vermerkt werden? |
| 435 | 2026-12-24 | Auftrag F7 Punkt 5 | **Umfang der Liste.** Grundlage sind alle normalen Abhängigkeiten der Programme für x86_64-Linux einschließlich der prozeduralen Makros (laufen nur beim Bauen, landen nicht im Programm) – lieber zu viel als zu wenig. Bei „A OR B“ werden alle mitgelieferten Texte beigelegt. Die Debian-`copyright` nennt die Lizenzen zusammengefasst und verweist auf die Datei (kein maschinenlesbarer Absatz je Crate). | Wie beschrieben. Frage: Makros herausnehmen bzw. `copyright` je Crate aufschlüsseln? |

### Antwort des Spec-Teams zu 434–435 (2026-12-24)

435: einverstanden (lieber zu viel als zu wenig; Zusammenfassung in `copyright` genügt mit Verweis).
434: Entscheidung über die alten Releases liegt beim Projektinhaber (wird mit der Freigabe 0.9.0 gefragt).

Zusammengeführt (c48da3d); Code identisch mit dem geprüften Stand t09-f7 (make ci/dist/smoke grün,
1183 Tests); Pakete stichprobenartig geprüft (`--version` 0.9.0, THIRD-PARTY-LICENSES enthalten).

Entscheidung des Projektinhabers zu 434 (2026-12-24): alte Releases 0.5.0–0.8.0 erhalten einen Hinweis
und die Lizenzdatei als Anhang (Projektinhaber lädt beim Pushen hoch); keine Neubauten.

## Rückfragen zu H1/H2 „Fuzzing, Robustheit“ (2026-12-24, Branch t10-h1; BUG-046 bis BUG-052)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 436 | 2026-12-24 | PLAN H1 (Werkzeug), §3 | **Werkzeug: eigene Harness auf stable statt `cargo-fuzz`.** Geprüft: `cargo-fuzz` braucht nightly (`-Z sanitizer`, `-C passes=sancov`) und libFuzzer (C++, über `libfuzzer-sys` gebaut) – passt nicht zur festen stable-Toolchain des Containers und nicht in `make ci`. `afl.rs` braucht einen eigenen Compiler-Wrapper und C-Teile. `bolero`/`arbitrary` allein liefern keinen Treiber mit Überwachung (bolero nutzt auf stable nur Zufallseingaben, für Abdeckung wieder libFuzzer/AFL). Gewählt: neues Crate `crates/jam-fuzz` (nicht im Paket, `forbid(unsafe_code)`, keine neue Fremd-Abhängigkeit – nur `miniz_oxide`, `encoding_rs`, `lofty`, die schon im Baum sind): Mutation (Bitkipper, Grenzwerte in Längenfeldern, Einfügen/Löschen/Verdoppeln, Verbinden, Wörterbuch), Rückmeldung über eine Ergebnis-Signatur statt Abdeckung, je Ziel ein Kindprozess; der Elternprozess erkennt Panik (Panik-Hook beendet das Kind auch bei Paniken, die `jam_core::guard` abfangen würde), Abbruch (Stapelüberlauf), Hänger (> 10 s je Eingabe) und Speicher (RSS > 1,5 GiB). 23 Ziele für alle verlangten Bereiche; Startdateien nur selbst erzeugt (im Code bzw. mit den Encodern des Containers aus eigener WAV). Nachteil: ohne Abdeckungsmessung tiefere Pfade seltener. | Wie beschrieben; `make fuzz` (`FUZZ_SECS`, `FUZZ_SEED`, `FUZZ_TARGETS`, `FUZZ_JOBS`), Kurzlauf in `make ci` (Rückfrage 440). Frage: einverstanden? Später zusätzlich `cargo-fuzz` außerhalb von `make ci` (Ziele sind schon Funktionen `fn(&Input) -> u64`)? |
| 437 | 2026-12-24 | PLAN H2 (Panik-Abschottung) | **Umfang der Abschottung.** `jam_core::guard`/`guard_result` (`catch_unwind`, Panik → Fehlertext) an: Dekoder der Engine (Öffnen, Dekodieren, Spulen → `TrackError`, nächster Titel), `fileinfo::read`, `read_rating`, `lyrics::sylt` (Bibliothek, Dateiinfo, Playlist, Cover), Bibliothek (Einlesen-Thread, Überwachung; Fortschritt wird zurückgesetzt), Radio-Pumpe (ICY/HLS → Stromende), Konverter-Auftrag (auch Stream-Aufnahme), Skript-Interpreter (→ Laufzeitfehler des Skripts). Voraussetzung `panic = "unwind"` (Vorgabe, nicht geändert). Sperren werden schon überall vergiftet weiterbenutzt (`unwrap_or_else(into_inner)`; geprüft: `lock().unwrap()` nur in Tests). **Nicht** abgeschottet: der Oberflächen-Thread selbst (Layout, Zeichnen, Ereignisse) – eine Panik dort beendet das Programm weiterhin; die Hintergrund-Threads der App (Podcast-, Radio-Browser-Abfragen) enden bei einer Panik still, der Player läuft weiter, die Anzeige bleibt ggf. bei „lädt …“. | Wie beschrieben. Frage: Oberflächen-Thread je Ereignis abschotten (Fehlermeldung statt Ende, Zustand evtl. halb geändert) – gewünscht? |
| 438 | 2026-12-24 | PLAN H2 (Grenzen) | **Gewählte Grenzen.** Neu: Bilder aus Dateien höchstens 64 Mpx (`jam_render::MAX_DECODE_PIXELS`: PNG vor dem Anfordern des Puffers, JPEG der Cover und im Skin-Editor nach `read_info`, Skin-Bilder `jam_skin_format::image::MAX_IMAGE_PIXELS`); entpackte Größe je zlib-Strom im Skin höchstens 256 MiB (`MAX_UNPACKED`, unabhängig von Größenfeldern); Playlist-Datei höchstens 64 MiB; OPML wie Feeds höchstens 16 MiB; Bindungsausdrücke Tiefe 64 und 1024 Operationen (BUG-050). Schon vorhanden und geprüft: XML-Tiefe 256, Skript-Tiefe 256 und 1 000 000 Schritte, Feeds 16 MiB, HLS-Liste 1 MiB/Segment 32 MiB, Radio-Browser 8 MiB, iTunes 4 MiB, APE-Tag 64 MiB, RIFF-LIST 1 MiB. | Wie beschrieben. Frage: Werte passend (z. B. 64 Mpx für sehr große Cover)? |
| 439 | 2026-12-24 | PLAN H1 (Fremd-Crate-Funde) | **Funde in Fremd-Crates (BUG-051, BUG-052).** lofty 0.26.0: Überlauf in `div_round` bei DSF mit riesiger Dateigrößenangabe – nur mit Überlaufprüfung eine Panik (Entwicklungsbau, Tests, Fuzzing); im Paket (Release) rechnet lofty mit Umbruch weiter (falsche Gesamtbitrate, keine Panik). Abgefangen in `fileinfo::read`/`read_rating`; in der Harness als bekannt geführt (`KNOWN_THIRD_PARTY`, zählt, ist kein Fund). Fehlerbericht vorbereitet: `docs/upstream/lofty-0.26-dsf-div-round.md` (nicht gesendet). **Im zweiten Lauf zwei Funde in symphonia 0.6.1 (BUG-052):** AIFF mit absurder Kanalzahl (`riff/common.rs:215`, u16-Überlauf) und beschädigte FLAC-Spur in MKA (`flac/decoder.rs:73`, i32-Überlauf), ebenfalls nur mit Überlaufprüfung; abgefangen jetzt in `FileDecoder` selbst, als bekannt geführt (je Datei und Zeile), Bericht `docs/upstream/symphonia-0.6-overflows.md` (nicht gesendet). In oxideav keine Funde. | Frage: Versand beider Berichte durch den Projektinhaber? Ablageort `docs/upstream/` recht? |
| 440 | 2026-12-24 | PLAN H1 (Kurzlauf in `make ci`) | **Kurzlauf.** Stufe `fuzz` gleichzeitig mit `test` und `formats`: alle 23 Ziele je 1 s (`FUZZ_CI_SECS`), Startwert 1, 4 gleichzeitig (`FUZZ_CI_JOBS`); verlängert `make ci` nicht (die Stufe `test` dauert länger). Fester Startwert, aber zeitbegrenzt: die Zahl der Ausführungen hängt von der Rechnerlast ab, die Folge der Eingaben ist bis dahin gleich. Ein Fund lässt `make ci` scheitern (Eingabe unter `target/ci-logs/fuzz/findings/`). | Wie beschrieben. Frage: lieber feste Zahl Ausführungen statt Sekunden (dann ganz reproduzierbar, Dauer schwankt)? |

### Antwort des Spec-Teams zu 436–440 (2026-12-24)

436, 438, 440: einverstanden. 437: einverstanden; zusätzlich (H3/H4-Auftrag) ein Panik-Hook im
Oberflächen-Thread, der Playlists und Einstellungen vor dem Beenden sichert. 439: Umgehung so lassen;
Versand der Upstream-Berichte entscheidet der Projektinhaber (Berichte liegen in `docs/upstream/`).
In PLAN H1 Rückfrage 440 nachtragen.

Zusammengeführt (b09967f); Code identisch mit dem geprüften Stand t10-h1 (make ci grün, 1201 Tests).

## Rückfragen zu H3/H4 „Speicher und Tempo“, „Playlist Rückgängig/Wiederholen“ (2026-12-24, Branch t10-h3)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 441 | 2026-12-24 | PLAN H3 (Messung) | **Messverfahren.** `make bench` (nicht in `make ci`): Release-Bau, jeder Fall in einem eigenen Prozess, Ausgabe `BENCH …` und `target/bench/results.txt`. **Fall A:** JamPlayer zeichnet Skins 1:1 (keine DPI-Skalierung beim Zeichnen); „2×/4× DPI“ ist daher der eigene Test-Skin mit Formularen, beim Erzeugen mit k = 2 bzw. 4 hochskaliert (Bilder, Lagen, Größen; `testskin::skin_scaled`), dazu 8 große Texturen (480·k × 270·k, bei 4×: 1920×1080) in verborgenen Containern. Gemessen: Start bis zum ersten Bild, Speicher (RSS-Zuwachs, Spitze über `VmHWM`), Takt und volles Bild im Leerlauf, Takt+Bild bei Wiedergabe mit Spektrum (Gerät `offline`, 10-ms-Takte), Skinwechsel hin und zurück. **Fall B:** Bibliothek als JSON mit 50 000 Titeln (500 Interpreten, 5 000 Alben; die Dateien sind 1-Byte-Dateien, damit die Prüfung beim Öffnen sie nicht entfernt) und Playlist (M3U8) mit 50 000 Einträgen, deren Dateien es nicht gibt (nur der erste ist eine echte WAV): gemessen wird die Verwaltung, nicht das Lesen von 50 000 Dateiköpfen. Absolutwerte hängen vom Rechner ab (Container, ein Lauf). | Wie beschrieben. Frage: genügt das als Nachweis, oder zusätzlich eine echte Musiksammlung (nur beim Projektinhaber, nicht im Repo)? |
| 442 | 2026-12-24 | PLAN H4, Rückfrage 422, `ui-menus.md` §5 | **Rückgängig/Wiederholen.** Ein Verlauf je Playlist (`jam_playlist::undo`), höchstens 50 Schritte und etwa 64 MiB (ältere fallen weg), nicht über einen Neustart. Schritte: Hinzufügen/Einfügen (auch Zwischenablage, Ziehen von Dateien), Entfernen (ausgewählte, fehlende, doppelte, alle, Ausschneiden), Verschieben (Ziehen), Sortieren/Umkehren/Mischen, Umbenennen, Löschen einer Playlist. Gespeichert wird nur der Unterschied (Einträge mit Stelle bzw. die alte Reihenfolge der Kennungen); Kennungen bleiben, damit Wiedergabe, Warteschlange und Lesezeichen dieselben Einträge treffen. **Löschen einer Playlist** liegt im Verlauf der danach angezeigten (Rückgängig dort stellt sie an alter Stelle mit eigenem Verlauf wieder her und zeigt sie; Wiederholen in ihr löscht sie wieder); die letzte Playlist wird beim Löschen geleert (Schritt „Entfernen“). Eine gelöschte intelligente Playlist verliert ihre Definition (wie bisher) und kommt als gewöhnliche zurück. **Keine Schritte:** Abgleich intelligenter Playlists und der Playlist „Podcasts“ (verwirft den Verlauf, die Stellen stimmen sonst nicht), Ändern der Angaben eines Eintrags (Tags neu lesen, beim Sortieren aus dem Dateikopf ergänzte Titel). Gesperrte Playlists: Rückgängig des Inhalts nicht möglich, der Schritt bleibt. Danach: die Wiedergabe läuft weiter (auch wenn der laufende Eintrag entfernt wird), wieder eingefügte Einträge sind ausgewählt, der erste fokussiert und sichtbar; sonst bleibt die Auswahl wie nach jeder Änderung. Kürzel Strg+Z / Umschalt+Strg+Z als belegbare Tastenkürzel `undo`/`redo` (Einstellungen „Tasten“). | Wie beschrieben. Frage: Grenzen und Verhalten beim Löschen einer Playlist recht? Sollen Tag-Änderungen (Dateiinfo) auch Schritte werden? |
| 443 | 2026-12-24 | Antwort 437 (Panik im Oberflächen-Thread) | **Sichern bei einer Panik.** Jedes Ereignis der Fensterschleife (`jam_render::window`) läuft unter `catch_unwind`; bei einer Panik ruft die Schleife einmal `WindowContent::emergency_save` (JamPlayer: dieselbe Funktion wie beim normalen Beenden – Einstellungen und Sitzung mit allen Playlists, Fenstern und Skin; Bibliothek über ihr eigenes Sichern), stellt danach keine Ereignisse mehr zu und endet mit einer Fehlermeldung (Exit-Code 1). Eine Panik beim Sichern wird abgefangen (Meldung „Sichern fehlgeschlagen“). Schreiben atomar: Zwischendatei, `fsync`, Umbenennen (neu: `fsync`). Der Zustand kann halb geändert sein (z. B. eine Playlist mitten im Sortieren) – gesichert wird, was da ist. Weiterlaufen nach der Panik wurde verworfen (Zustand der Oberfläche unklar). | Wie beschrieben. Frage: lieber nur sichern, wenn sich seit dem Start etwas geändert hat, oder eine Sicherungskopie (`state.json.bak`) statt Überschreiben? |
| 444 | 2026-12-24 | PLAN H3 (Engpässe), `skin-layout.md` §5 | **Bilder erst bei Bedarf entpacken.** Beim Laden eines Skins wird je Bild nur noch die Signatur geprüft (unbekanntes Format bleibt eine Warnung beim Laden); entpackt wird beim ersten Zugriff (Zeichnen, Größe). Ein Bild mit beschädigtem Inhalt erscheint daher erst beim ersten Zeichnen als Meldung auf stderr statt in der Warnliste des Skins (`--debug`). Skalierte Kopien von Bildern legt JamPlayer nicht an (gezeichnet wird 1:1, Neun-Felder-Zerlegung beim Zeichnen), ein Zwischenspeicher mit Obergrenze dafür ist deshalb nicht nötig. | Wie beschrieben. Frage: einverstanden? |


### Antwort des Spec-Teams zu 441–444 (2026-12-24)

441: reicht als Nachweis; eine Messung mit echter Sammlung ist Teil der Checkliste 0.10.0 für den
Projektinhaber. 442: einverstanden; Tag-Änderungen sind keine Playlist-Schritte. 443: Sichern und
Beenden ist richtig; zusätzlich beim Notfall-Sichern die vorige Fassung als `.bak` behalten (eine
Generation). 444: einverstanden; kaputte Bilder beim ersten Zeichnen zusätzlich in die Warnliste.

Zusammengeführt (9b2c4b1); Code identisch mit dem geprüften Stand t10-h3 (make ci grün, 1214 Tests).

## Rückfragen zu H5/H6 „Format-Grenzen“, „Abhängigkeiten“ (2026-12-24, Branch t10-h5)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 445 | 2026-12-24 | PLAN H5 (Musepack SV7), Rückfrage 383 | **Weg für SV7.** `musepack-rs` 0.2.0 kann nur SV8 (auch die neueste Fassung). `oxideav-musepack` =0.0.5 (MIT, `forbid(unsafe_code)`, zieht nur das schon vorhandene `oxideav-core`) hat einen SV7-Dekoder, aber nur für ganze Dateien und mit langsamer Synthese (rechnet jeden Matrix-Koeffizienten neu, gemessen etwa 11-fache Echtzeit). Umsetzung in `jam-audio/src/mpc7.rs`: Kopf, Bitleser, Rahmen-Dekodierung samt M/S aus der Crate, Rahmenindex aus den 20-Bit-Längenfeldern, eigene Synthese mit vorab berechneter Matrix (gleiche Formel und Rechenreihenfolge, bitgleich zur Crate). Spulen: bis einen Rahmen vor dem Ziel nur Bitstrom (Skalenfaktor-Gedächtnis und Rauschgenerator hängen von allen vorigen Rahmen ab; 60 s Bitstrom ≈ 7 ms), dann ein Rahmen Synthese zum Füllen der Filterbank – Ergebnis gleich dem Durchlauf. Gapless nach Kopf (481 Samples Vorlauf, Länge aus Feldern 13/14). Testdateien: kein `mppenc` im Container; erzeugt mit dem SV7-Kodierer der Crate (im Testcode), geprüft gegen `mpcdec` (Referenzdekoder) ≥ 70 dB, gegen die Quelle ≥ 30 dB, exakte Länge, Spulen bitgleich, 44,1 und 48 kHz. ReplayGain im SV7-Kopf wird nicht ausgewertet (andere Kodierung als SV8). | So umgesetzt. Frage: ReplayGain aus dem SV7-Kopf nachziehen, oder reichen APEv2-Tags (bei SV7-Dateien üblich)? Grenze: ganze Datei im Speicher (höchstens 1 GiB), wie APE/WavPack. |
| 446 | 2026-12-24 | PLAN H5 (APE Gleitkomma), Antwort 378 | **APE mit Gleitkomma ohne Quelltext des SDK.** Antwort 378 nannte den BSD-3-Quelltext des SDK; nach den Arbeitsregeln dieses Auftrags (Quellen nur `docs/spec/**`, Rückfragen, Crate-Quellen) habe ich ihn nicht gelesen. Stattdessen beobachtet: `mac` schreibt `MACF`, sonst einen normalen 32-Bit-Kopf (Formatflag 0x1000); `oxideav-ape` dekodiert die Daten als 32-Bit-Ganzzahl fehlerfrei (CRC stimmt). Der Abgleich mit den Quell-WAVs (eigene Dateien, alle Bitmuster: ±0, ±∞, NaN mit Nutzlast, subnormal, Zufallswörter) ergibt eine einfache umkehrbare Abbildung: Wort `w` → `t = w ^ 0x3C000000`, bei gesetztem Vorzeichenbit zusätzlich `t ^ 0x7FFFFFFF`. Umsetzung in `lossless.rs` (`ape_float`). Tests: alle fünf Stufen, mono/stereo/6 Kanäle, jedes Bitmuster bitgleich. | So umgesetzt (keine Erweiterung der Crate nötig). Frage: Reicht die Herleitung aus dem Verhalten, oder soll sie gegen den SDK-Quelltext gegengeprüft werden (dann durch wen)? |
| 447 | 2026-12-24 | PLAN H5 (DoP) | **DSD als DoP.** Einstellung „DSD als DoP ausgeben“ (Vorgabe aus, Wiedergabe-Seite der Einstellungen). DoP nur, wenn beim Öffnen des Titels alles passt: Lautstärke 100 %, Klangbearbeitung aus (Equalizer ohne Wirkung, kein Effekt, Balance Mitte; der Begrenzer zählt nicht, DoP läuft an ihm vorbei), keine Überblendung, Pausenblende, Entklicken, ReplayGain, Stille-Kürzung, Tempo/Tonhöhe; Gerät mit 32 Bit Ganzzahl (S32) und Ausgaberate = DSD-Rate/16 (DSD64 → 176,4 kHz) bei gleicher Kanalzahl. Sonst wie bisher PCM. Packung: Kennung 0x05/0xFA je Frame im obersten Byte, 16 DSD-Bits darunter (älteres Byte oben); Kennung nach absoluter Framenummer, Spulen setzt die Folge fort. Die Wörter laufen als `f32` (= S32/2³¹, exakt) durch die Engine; die Ausgabe lässt DoP-Samples unberührt (Lautstärke, Klang, Visualisierung, Blenden; Bereich über die Samplezähler), auch wenn sich Einstellungen während des Titels ändern. Tests: `dop.rs` (Packung, Bedingungen), Attrappe `DopSink` bitgenau für DSF/DSDIFF/DST, S32/S24, Spulen; Engine offline bitgenau (× 2³¹ wie die Ganzzahlausgabe von cpal), mit 50 % Lautstärke bzw. ohne Einstellung PCM. **Offen:** Das Gerät wird beim Start mit seinem Standardformat geöffnet (meist 44,1/48 kHz, unter PipeWire f32); DoP greift daher nur, wenn das Gerät schon in der DoP-Rate mit S32 läuft (z. B. `hw:`-Gerät mit passender Vorgabe). Rate und Format je Titel umzuschalten (Gerät neu öffnen, Ringpuffer/Engine-Format wechseln, gapless zwischen DoP und PCM) schätze ich auf 2–3 Tage samt Tests mit echten Wandlern. | Umsetzung wie beschrieben. Frage: Umschalten des Geräts je Titel als eigenen Auftrag einplanen? Bis dahin wirkt die Einstellung nur bei passend eingestelltem Gerät (Hilfetext nennt die Bedingungen). |
| 448 | 2026-12-24 | PLAN H5 (DST) | **DST-komprimiertes DSDIFF.** Crate `dsd-dst` =0.1.0 (MIT OR Apache-2.0, `forbid(unsafe_code)`, keine Abhängigkeiten, eine Fassung vom 2026-11-29, ein Betreuer; Grenze laut Beschreibung: Rahmen mit mehreren Segmenten werden abgelehnt, in der Praxis selten). Einbau in `dsd.rs`: Rahmenindex der `DSTF`-Chunks, Rahmen (1/75 s) einzeln dekodiert und zwischengespeichert; da unabhängig, Spulen ohne Vorlauf. PCM und DoP wie bei unkomprimierten Dateien. Testdateien: Test-Kodierer der Crate (`tests/support`, MIT OR Apache-2.0) unverändert nach `jam-audio/tests/dst_enc/` übernommen (Herkunft im Kopf), dazu ein unkomprimiert abgelegter Rahmen. Geprüft: Samples gleich der unkomprimierten Datei mit denselben Bits (PCM, Spulen, DoP); gegen `ffmpeg` (eigener DST-Dekoder): die kodierten Rahmen ergeben dasselbe PCM wie die unkomprimierte Datei. Beobachtung nebenbei: `ffmpeg` liefert bei der *unkomprimierten* Testdatei im letzten Rahmen Stille, deshalb wird dort nicht verglichen. | So umgesetzt. Frage: Junge Crate eines Betreuers als Abhängigkeit akzeptiert (wie die oxideav-Crates, genau gepinnt)? |
| 449 | 2026-12-24 | PLAN H6 (Abhängigkeiten) | **Stand der Abhängigkeiten.** winit: 0.31.0 noch nicht stabil (neueste 0.31.0-beta.5 vom 2026-12-08, schon im Einsatz) – bleibt. `cargo update`: 18 Pakete auf neuere kompatible Fassungen (u. a. tokio 1.55, thiserror 2.0.24, uuid 1.30, libc 0.2.192); nicht kompatibel und daher unverändert: alsa 0.12, miniz_oxide 0.9, png 0.18, quick-xml 0.43, resvg 0.51, skrifa 0.50, x11rb 0.14 (für eigene Nutzung), zbus 6. Alle `=`-Pins sind bereits die neuesten Fassungen (Prüfung über crates.io, auch Lizenz unverändert). **RustSec** (Archiv der advisory-db nach `~/.cache/jamplayer-audit`, eigener Abgleich `tools/audit.py`, `make audit`): keine Sicherheitsmeldung trifft zu. Hinweise „unmaintained“: `chrono` (jam-net, jam-tags, jamplayer; empfohlen jiff/time), `ttf-parser` (jam-skin-engine/-editor), `zvariant`/`zvariant_derive`/`zbus_names` (zbus 5; in zbus 6 aufgegangen), `paste` (nur Bauzeit, über lofty). MSRV: 1.95 (vorgegeben von den oxideav-Crates), geprüft mit `make msrv` (Toolchain 1.95). | Keine Änderung an den unmaintained-Crates in diesem Auftrag. Fragen: (a) Umstieg auf zbus 6 (82 Stellen in jam-desktop/jamplayer, etwa 1 Tag) und chrono → jiff (24 Stellen, Zeitzone für Uhr/Zeitplan, etwa ½ Tag) als eigene Aufträge? (b) Ersatz für `ttf-parser` (z. B. `skrifa`, schon im Baum) prüfen? |

### Antwort des Spec-Teams zu 445–449 (2026-12-24)

445: ja, ReplayGain aus dem SV7-Kopf übernehmen (in H5b mit erledigen). 446: reicht; bitgleiche
Tests gegen `mac` sind der Nachweis (die Cleanroom-Regel betrifft nur AIMP; fremder freier Quelltext
darf zur Prüfung gelesen werden, Lizenz beachten). 447: nicht in 0.10.0; als bekannte Grenze, späterer
Auftrag. 448: akzeptiert (genau gepinnt, `make audit`); Risiko in PLAN §5 vermerken. 449: zbus 6 und
chrono → jiff nach 0.10.0 als eigene Aufträge; für ttf-parser prüfen, ob `skrifa`/`read-fonts`
(schon im Baum) ihn ersetzen kann – ebenfalls nach 0.10.0.

Zusammengeführt (a633d92); Code identisch mit dem geprüften Stand t10-h5 (make ci grün, 1225 Tests).

## Rückfragen zu H5b „ACS4-Kompatibilität“ (2026-12-24, Branch t10-h5b; BUG-053)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 450 | 2026-12-24 | PLAN H5b (Startzeit ACS4), `skin-container-acs3-acs4.md`, `skin-migration.md` | **Langsamer Start großer ACS4-Skins.** Ohne Einblick in WMP11/WMP12BetaX nachgestellt mit einem eigenen ACS4-Skin (`testskin::acs4_many`, `make bench` Fall C): 2000 Bilder (ACLIMG32, 16…143 px, 1–4 Einzelbilder) und 8 große (1200×800) als `.img`, je über `Texture` mit Endung verwendet, 40 Skripte (`.script`, je 50 Funktionen), 6 Sprachdateien, Layouts als BXML, eine zlib-Kompression über alles; 2085 Einträge, 4,8 MiB, entpackt 48 MB. Release-Bau 2de476b: **2,06 s** bis zum ersten Bild (passt zu den ~2 s des Befunds). Ursachen: (1) Die Skripte aller Ressourcen wurden bei **jedem** geladenen Formular neu übersetzt (Haupt-, eingebettete, Neben- und §7.9-Formulare; das Hauptformular wurde für jedes Nebenfenster nochmals ganz geladen): 1,6 s. (2) Umwandeln: jedes Bild ganz entpackt, nur um Einzelbilder und Kopf zu lesen, dazu quadratische Suchen (Doppelte, Verweise über `Skin::resolve`): 0,35 s. (3) Formular: Bildverweise linear über alle Ressourcen aufgelöst. Abhilfe: gemeinsamer Ladezustand für Haupt- und Nebenformulare (`FormLoader`: Schema, Skripte, Sprachtabellen, Ruhezustände §7.9, Nachschlagetabelle der Ressourcen je einmal), Umwandeln nur mit Bildköpfen (`read_image_header`), Nachschlagetabelle (`ResourceIndex`, gleiche Treffer wie `resolve`), Entpacken direkt in einen Puffer der angegebenen Größe. Nachher **0,19 s** (Container 89 ms, Umwandeln 17 ms, Formulare 81 ms, Bild 2 ms); Debug-Bau ähnlich. | Umgesetzt. Bitte: (a) Start mit WMP11/WMP12BetaX im Release-Bau nachmessen, am einfachsten mit `jamplayer --skin-report DATEI` (Zeiten je Stufe, siehe 451). (b) Liegt einer noch über 0,5 s: Zahlen je Art aus dem Bericht (Bilder, Skripte, Layouts, Bytes) und die langsamste Stufe nennen; dann bilde ich das Muster nach. |
| 451 | 2026-12-24 | PLAN H5b (Bedienbarkeit ACS4), `skin-migration.md` §1–§6, `skin-object-model*.md`, `skin-script*.md`, `ui-menus.md` | **ACS4-Lücken aus der Spec.** Die Specs nennen außer den Umwandlungsregeln (Stufe 4: Klassen §4.1, `ClipChildren`, Farben, Umbenennungen, Schema §4.7, `misc`; nicht 4.3/4.4/4.8 und `PopupMenu` bleibt) keine Klassen, Eigenschaften, Skriptfunktionen, Menüs oder Kurzinfos, die nur in ACS4 vorkommen; alle genannten Regeln sind umgesetzt und getestet. Was den echten Skins fehlt, lässt sich ohne sie nicht sehen. Dafür neu: `jamplayer --skin-report DATEI` (Markdown): Ladezeiten, Ressourcen je Art, Warnungen, Skriptfehler nach dem ersten Bild, alle Knopf-Aktionen mit Stand der Unterstützung (gleiche Prüfung wie beim Klick), unbekannte `PopupMenu`-Werte, Bindings ohne Wert (Ruhezustand ohne Sitzung), Knöpfe ohne Aktion/Menü/Skript, Klassen mit Anzahl. | Bitte den Bericht für alle lokalen ACS4-Skins erzeugen und die Abschnitte „Aktionen“ (nein), „Unbekannte Menüs“, „Bindings ohne Wert“, „Skriptfehler“ und „Warnungen“ zurückmelden (nur Namen aus dem Objektmodell, keine Skin-Inhalte); dazu Beobachtungen aus der Bedienprobe (Menüs, Kurzinfos). Daraus folgt ein Nachauftrag. |
| 452 | 2026-12-24 | BUG-053 (`make ci`, Xvfb) | **„Connection refused“ in allen `gui-player`-Teilen.** Nicht reproduziert (drei Läufe mit dem alten Skript, zwei unter Last). „Connection refused“ heißt: Socket da, Xvfb weg (SIGKILL oder Absturz). Gefunden: `xvfb-run -a -n N` nimmt N ungeprüft; alle Arbeitskopien nutzten dieselben Nummern. Jetzt startet jede Stufe ihr Xvfb mit `-displayfd` (freie Nummer ohne Wettlauf), die Tests laufen einzeln mit Prüfung des Xvfb vor jedem Test; ist es nach einem Fehlschlag weg, Neustart und eine Wiederholung dieses Tests (Vermerk „BUG-053“ im Protokoll). Probe mit SIGKILL: erkannt, wiederholt, grün. Laufzeit unverändert (gui-player 63/50/36 s). | So umgesetzt. Frage: Ist die eine Wiederholung nach nachweislich verschwundenem Xvfb in Ordnung, oder soll der Test dann trotzdem als Fehler zählen (nur mit Neustart für die folgenden)? Laufen `make ci` mehrerer Arbeitskopien gleichzeitig auf einem Rechner, wäre ein Hinweis an die Agenten gut (Last). |

### Antwort des Spec-Teams zu 450–452 (2026-12-24)

**450 – Nachmessung mit den echten ACS4-Skins** (`jamplayer --skin-report`, Release-Bau, Stand 83cb6d9;
Berichte nur lokal in `spec-ref/acs4-reports/`). Gesamt bis erstes Bild:

| Skin | Gesamt | Container | Umwandeln | Formulare | Bilder (Anzahl / entpackt) | Layout (Anzahl / Bytes) |
|---|---|---|---|---|---|---|
| WMP11 | 701 ms | 126 ms | 79 ms | **469 ms** | 2065 / 69,5 MiB | 14 / 2,2 MB |
| WMP12BetaX | 798 ms | 144 ms | 104 ms | **517 ms** | 2459 / 94,0 MiB | 14 / 2,5 MB |
| WMP11Beta | 127 ms | | | | | |
| WMP8 / WMP9 | 103 / 98 ms | | | | | |
| EuphoriaLux (beide) | 42–45 ms | | | | | |

Langsamste Stufe bei WMP11/12: **Formulare laden** (große Layouts, ~2,2–2,5 MB XML in 14 Formularen,
dazu sehr viele Bilder; Skripte nur 3). Muster für den eigenen Testskin: wenige, aber sehr große
Layout-Dateien (≈ 160–180 KB je Formular) mit vielen Elementen und Bindings, ≈ 2000–2500 kleine Bilder.
Ziel < 0,5 s bleibt; auch „Container lesen“ (≈ 130 ms für 3,7 MiB) prüfen.

**451 – Lücken aus den Berichten** (alle 7 ACS4-Skins zusammen):
1. **Aktionen auf Pins anderer Elemente** sind die größte Gruppe: Knöpfe, deren Aktion an
   `<Element>.Visible`/`.Visibility`, `.ActivePage`, `.Position`, `.ScrollUp`/`.ScrollDown`,
   `.Maximize`, `.Pin`, `.Cancel` gebunden ist (z. B. `Group.ActivePage`, `EQUALIZER.Visible`,
   `PlaylistTabs.ScrollUp`, `QuickSearchEdit.Cancel`, `JAMPMainForm.Maximize`). Vorschlag [UNBESTÄTIGT,
   Bedienprobe folgt]: Klick schreibt das Ergebnis des Binding-Ausdrucks (mit `value` = aktueller Wert des
   Quell-Pins) in den Quell-Pin; ohne Ausdruck: Wahrheitswerte umschalten, `ActivePage` +1 zyklisch,
   `ScrollUp/Down`/`Maximize`/`Pin`/`Cancel` als Befehl des Elements bzw. Formulars. Allgemein umsetzen,
   nicht je Name.
2. **Sichtbarkeits-Quellen in anderen Formularen** (`Tus.Visibility`, `Renk.Visibility`, `Tab.Visibility`,
   `Kapat.Visibility` …): „noch nicht angeboten, Objekt bleibt sichtbar“ – Pins von Elementen anderer
   Formulare (über Formulargrenzen) anbieten (`skin-layout.md` §7.5 gilt formularübergreifend).
3. **Befehle:** `cmd.VisualNext`/`cmd.VisualPrev`, `cmd.PlaylistManager`, `cmd.PlayerRepeatPartAB`,
   `prvMusicLibraryManager.BackgroundTaskCancelAction`, `MLTable.GroupMode`, `DSPPluginInfo` (Meldung),
   `prvVolume` als Aktion (Stummschalten umschalten? [UNBESTÄTIGT]).
4. **Unbekannte Menüs:** `pmPlaylistMain`, `pmDisplay`, `pmJump`, `pmMLTable`, `pmMLGroupingTree`,
   `pmMLMainMenu`, `pmMLMisc`, `pmMLDelete`, `pmMLTableViews`, `LyricsBoxFontScalingContextMenu` – Inhalte
   beobachtet das Spec-Team nach; bis dahin sinnvolle eigene Inhalte (Bibliothek: Abspielen/Zur Playlist
   hinzufügen/Entfernen/Gruppierung; `pmJump` = Springen zu Zeit/Titel), Rückfrage je Menü.

**452:** Einmalige Wiederholung nur bei nachweislich verschwundenem Xvfb ist in Ordnung (Protokollzeile
bleibt). Hinweis an Agenten: `make ci` nicht in mehreren Arbeitskopien gleichzeitig – in AGENT.md/BUILD.md
aufnehmen.

Zusammengeführt (83cb6d9); Code identisch mit dem geprüften Stand t10-h5b (make ci grün, 1231 Tests).

## Rückfragen zu H5c „ACS4-Nachtrag“, „Austausch mit AIMP-Dateien“ (2026-12-24, Branch t10-h5c)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 453 | 2026-12-24 | Antwort 451 (1), `skin-layout.md` §7.5 | **Aktionen auf Pins anderer Elemente.** Umgesetzt allgemein (nicht je Name): Klick auf ein Element, dessen `Action`-Binding auf `<Element>.<Pin>` zeigt, schreibt das Ergebnis des Ausdrucks (`value` = aktueller Wert) in den Pin; ohne Ausdruck Wahrheitswerte umschalten, `ActivePage` +1 zyklisch (über die Seitenzahl). `ScrollUp`/`ScrollDown` (Listen: ein Radschritt), `Cancel` (Suchfeld leeren), `Maximize`, `Minimize`, `Pin`, `Close`, `Restore` als Befehl des Elements bzw. Formulars. Ziel ist ein Element des eigenen Formulars, eines angedockten oder eines anderen Fensters (Hauptfenster, Equalizer, Infobox, QFI, Tray); `<Formular>.<Pin>` gilt als Fensterbefehl. Geschriebene Pins bleiben bis zum nächsten Schreiben (auch gegen spätere Bindings derselben Quelle). | Bitte in der Bedienprobe prüfen: (a) Schreibt AIMP bei `Visible` mit Ausdruck wirklich das Ergebnis oder schaltet es um? (b) Gewinnt ein geschriebener Pin gegen ein Binding, das denselben Pin aus einer Datenquelle setzt? |
| 454 | 2026-12-24 | Antwort 451 (2), `skin-layout.md` §7.5 | **Sichtbarkeitsquellen über Formulargrenzen.** Ein angedocktes oder eingebettetes Formular sieht die benannten Objekte des umgebenden (innerstes zuerst) und der anderen angedockten Formulare; danach Layout-Ressourcen, die das Schema nicht nennt (ohne das Schema und das Formular selbst). Sichtbarkeit fremder Objekte gilt live. Warnungen „noch nicht angeboten“, die nach dem vollständigen Laden aufgelöst sind, entfallen. | Bitte bestätigen, dass die Suchreihenfolge (eigenes → umgebendes → andere angedockte → nicht gelistete Layouts) zu den Skins passt. |
| 455 | 2026-12-24 | Antwort 451 (3), `cmd.PlayerRepeatPartAB` | **A-B-Wiederholung** [UNBESTÄTIGT]: 1. Druck setzt A (aktuelle Position), 2. setzt B (> A) und springt bei Erreichen von B nach A, 3. hebt auf; Titelwechsel hebt auf. Pin `acPlayerRepeatPartAB.Action` = 1, sobald ein Titel geladen ist. Auch im Menü `pmJump`. | Bitte Zustandsfolge und Anzeige (Pin-Wert je Zustand?) beobachten. |
| 456 | 2026-12-24 | Antwort 451 (3), `cmd.PlaylistManager` | **Playlist-Verwaltung** gibt es nicht als eigenes Fenster; der Befehl öffnet das Playlist-Listenmenü an der Klickstelle. `cmd.VisualNext`/`Prev` schalten Aus → Spektrum → Oszilloskop zyklisch. | Bitte sagen, ob ein eigenes Fenster nötig ist. |
| 457 | 2026-12-24 | Antwort 451 (3), `MLTable.GroupMode` | **Gruppierungsmodus der Bibliothek** wie `prvMusicLibraryManager.GroupingPresets` (Menü der Gruppierungsvorlagen); `BackgroundTaskCancelAction` bricht das Einlesen ab; `DSPPluginInfo` meldet „keine DSP-Plugins“. | Bitte bestätigen oder Unterschied zu `GroupingPresets` nennen. |
| 458 | 2026-12-24 | Antwort 451 (3), `prvVolume` | **`prvVolume` als Aktion** (und `prvVolume.Action`) schaltet Stumm um [UNBESTÄTIGT]. | Bitte in der Bedienprobe prüfen. |
| 459 | 2026-12-24 | Antwort 451 (4), `pmPlaylistMain` | Menü wie das Kontextmenü der Playlist. | Inhalt bitte nachbeobachten. |
| 460 | 2026-12-24 | Antwort 451 (4), `pmDisplay` | Visualisierung (Aus/Spektrum/Oszilloskop, Auswahl) und „Immer im Vordergrund“. | Inhalt bitte nachbeobachten. |
| 461 | 2026-12-24 | Antwort 451 (4), `pmJump` | Schnellsuche (Springen zu Titel), Zurück-/Vorspulen, A-B-Wiederholung. Ein Dialog „Springen zu Zeit“ fehlt. | Inhalt bitte nachbeobachten; Zeit-Dialog nötig? |
| 462 | 2026-12-24 | Antwort 451 (4), `pmMLTable` | Kontextmenü der Bibliothekstabelle (Abspielen, Zur Playlist, Entfernen, Info …). | Inhalt bitte nachbeobachten. |
| 463 | 2026-12-24 | Antwort 451 (4), `pmMLGroupingTree` | wie 462 (bezogen auf die gewählte Gruppe). | Inhalt bitte nachbeobachten. |
| 464 | 2026-12-24 | Antwort 451 (4), `pmMLMainMenu` | Kontextmenü der Bibliothek plus Untermenü Gruppierung. | Inhalt bitte nachbeobachten. |
| 465 | 2026-12-24 | Antwort 451 (4), `pmMLMisc` | wie 462. | Inhalt bitte nachbeobachten. |
| 466 | 2026-12-24 | Antwort 451 (4), `pmMLDelete` | „Aus der Bibliothek entfernen“. | Inhalt bitte nachbeobachten (Löschen von der Platte?). |
| 467 | 2026-12-24 | Antwort 451 (4), `pmMLTableViews` | Gruppierungsvorlagen (Auswahl). | Inhalt bitte nachbeobachten. |
| 468 | 2026-12-24 | Antwort 451 (4), `LyricsBoxFontScalingContextMenu` | „Liedtext kopieren“ und ein deaktivierter Eintrag zur Schriftgröße (Skalierung des Liedtexts gibt es noch nicht). | Inhalt und Stufen der Skalierung bitte nachbeobachten. |
| 469 | 2026-12-24 | `playlist-aimppl.md` v0.2 §3/§4 (Feld 19, `Shuffled`) | **Wiedergabereihenfolge aus Feld 19** wird nicht übernommen: JamPlayer mischt beim Einschalten selbst, die Lage je Eintrag hat kein Gegenstück. `Shuffled` und `Flags` werden gelesen und gemerkt, aber nicht angewandt (keine Ansichtseinstellungen je Playlist). | Bitte bestätigen, dass das genügt. |
| 470 | 2026-12-24 | `playlist-aimppl.md` §4.2, `playlist-xspf-aimp.md` (`state` 10) | **Deaktivierte Einträge** werden beim Weiterschalten übersprungen (der Reihe nach, mit Wiederholung, zufällig), ausdrücklich gewählt (Doppelklick) spielen sie. Sie bleiben in der Sitzung gespeichert. Noch ohne eigene Darstellung und ohne Schalter in der Oberfläche. | Bitte: Darstellung (grau?) und Umschalten im Kontextmenü gewünscht? |
| 471 | 2026-12-24 | `playlist-xspf-aimp.md` §2 (`Name` vs. `<title>`) | `<title>` der Playlist geht vor `prop Name` (Vorschlag der Spec). `clipStart`/`clipFinish` nur als Paar mit Ende nach Anfang, Dezimalkomma wird akzeptiert. | Bitte bestätigen. |
| 472 | 2026-12-24 | `addon-package.md` | **Add-on-Pakete**: eigener ZIP-Leser (Methoden 0/8, CRC geprüft, kein ZIP64/keine Verschlüsselung → ungültig). Plugin erkannt an leerer Wurzel oder einer einzelnen `.dll` in der Wurzel. Ziel ist der Skin-Ordner des Fensters, sonst `$XDG_DATA_HOME/jamplayer/skins` (H5d verlegt ihn nach `~/.config/jamplayer/skins`). | Bitte bestätigen, dass Pakete mit mehreren Skins (mehr als eine `.acs5`) als ungültig gelten dürfen. |

### Antwort des Spec-Teams zu 453–472 (2026-12-24)

Nachmessung (Release, Stand e7ccd0e, `--skin-report`): WMP11 459 ms, WMP12BetaX 558 ms, übrige ACS4
45–120 ms; Warnungen 0 bei allen 7 Skins; unbekannte Menüs je 1–2; verbleibende Hinweise nur noch
`<Fenster>.Visible` auf **Formulare/Fenster** (`EQUALIZER`, `Info`, `LyricsFrame`, `Visualizer`, `Tools`,
`PlaylistFrame`, `CoverARTWindows`), `TrayControl.PinChildren`, `JAMPMainForm.Pin`, `NYL_Counter.Position`.

453–458: einverstanden (Übergang; Bedienprobe gegen AIMP folgt). 459–468: Übergangsinhalte so lassen,
echte Inhalte beobachtet das Spec-Team. 469, 471, 472: einverstanden. 470: deaktivierte Einträge grau
(Farbe `FontDisabled` bzw. halbe Deckkraft) darstellen; Umschalten über das Kontextmenü „Deaktivieren“
(bzw. „Aktivieren“) und die Leertaste [UNBESTÄTIGT: Taste]. In H5d mit erledigen, ebenso:
`<Fenster>.Visible` als Fenster ein-/ausblenden (Pin-Schreiben auf Formularnamen), `…Pin`/`PinChildren`
(Andocken/Immer oben), WMP12BetaX unter 0,5 s.

Zusammengeführt (e7ccd0e); Code identisch mit dem geprüften Stand t10-h5c (make ci grün, 1254 Tests).

## Rückfragen zu H5d „SQLite, Ablageorte, ACS4-Reste“ (2026-12-24, Branch t10-h5d)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 473 | 2026-12-24 | PLAN H5d (Bibliothek: „nur die sichtbaren bzw. benötigten Zeilen im Speicher“) | **Bibliothek bleibt im Speicher, die Datenbank ist Ablage und Suchindex.** Umgesetzt: Tabelle `lib_track` (alle Felder, vorberechnete Schlüssel, Indizes auf Interpret, Albuminterpret, Album, Genre, Jahr, Ordner, Hinzugefügt, Zuletzt gespielt), FTS5-Tabelle `lib_fts` mit Trigramm-Zerleger (kleingeschriebene Suchfelder; ohne eigene Kopie der Texte). Die Suche fragt den Index als Vorauswahl (Wörter ab 3 Zeichen, bis 0,5 % Treffer), ungespeicherte Titel kommen dazu, geprüft wird wie bisher im Speicher – Ergebnis also gleich (auch Groß-/Kleinschreibung, Umlaute, Wörter unter 3 Zeichen, Test `search_with_index_equals_memory`). Gruppieren, Sortieren, intelligente Playlists, Statistik, Überwachung arbeiten unverändert auf dem Modell im Speicher. Grund: alle diese Teile (und die Oberfläche) setzen das Modell voraus; ein Umbau auf Abfragen je Anzeige wäre ein eigener großer Schritt. Gemessen (`make bench`, `bench_d_storage`, vorher JSON → nachher; 50 000 / 200 000 Titel): Laden 203 → 162 ms / 848 → 738 ms; Speicher nach Laden 35 → 20 MiB / 72 → 69 MiB; Suche wenige Treffer 6,5 → 0,9 ms / 28 → 1,6 ms; Suche 1 % 9,9 → 10,3 / 37 → 39 ms; Suche alle 10,5 → 12,9 / 43 → 51 ms; Gruppieren 6,5 → 6,6 / 26 → 40 ms (Rechner unter Last, Gegenmessung JSON 30 ms); eine Änderung speichern 50 → 23 ms / 213 → 18 ms; Datei 16 → 33 MiB / 64 → 134 MiB (Index). Breite Suchen und Gruppieren sind etwas langsamer, weil das aus der Datenbank gelesene Modell im Speicher verstreuter liegt. | So gelassen. Bitte entscheiden, ob „nur sichtbare Zeilen im Speicher“ als eigener Schritt folgen soll (Abfragen je Ansicht, Gruppen über die Indizes) – dann werden Gruppieren und Sortieren in SQL nötig und die übrigen Teile müssen umgestellt werden. |
| 474 | 2026-12-24 | PLAN H5d (Sitzung, Podcasts; Notfall-Sichern H4) | **Sitzung und Podcasts als Zeilen mit JSON-Inhalt.** Sitzung: `sess_state` (Zustand ohne Playlists), `sess_playlist` (je Playlist Kopf), `sess_entry` (je Eintrag). Podcasts: `pc_sub` (Abo), `pc_episode` (Folge). Geschrieben werden nur Zeilen, deren Inhalt sich seit dem letzten Speichern geändert hat (Prüfsumme je Zeile im Prozess); der erste Speichervorgang eines Prozesses schreibt alles. Eine Transaktion je Speichern, WAL, `synchronous=FULL` (wie das `fsync` aus Rückfrage 443); nach dem Notfall-Sichern und beim Beenden wird das WAL übertragen (`wal_checkpoint(TRUNCATE)`). `.bak` gibt es für die Datenbank nicht (die Transaktion ist atomar). Gemessen, Sitzung mit 50 000 Einträgen: ganz speichern 25 → 123 ms, laden 44 → 51 ms, eine Änderung speichern 26–32 → 31 ms (die Prüfsummen brauchen weiter alle Einträge als JSON; geschrieben wird aber nur eine Zeile statt der ganzen Datei). | Bitte bestätigen. Schneller würde „Änderung speichern“ erst mit einer Änderungsmarke je Eintrag in `jam-playlist` (eigener Schritt). |
| 475 | 2026-12-24 | PLAN H5d (Ablageorte, Übernahme) | **Orte und Übernahme.** Standard: `$XDG_CONFIG_HOME/jamplayer/jamplayer.db` (sonst `~/.config/jamplayer`), daneben `settings.json`, `smart-playlists.json`, `scrobble-queue.json`, `scrobble-credentials.json`. Beim ersten Start: `session.json` aus demselben Ordner, `library/library.json` und `podcasts.json` aus `$XDG_DATA_HOME/jamplayer` in die Datenbank (je einmal, Marke in der Tabelle `meta`; die Datei bleibt liegen); `scrobble-queue.json` und `library/smart-playlists.json` werden nach `~/.config/jamplayer` kopiert, wenn dort noch keine liegt. Folgen (`podcasts/`) und Cover-Cache bleiben. `--session DATEI.db`: alles in dieser Datenbank (Übernahme von `session.json`, `library/library.json` und `library/smart-playlists.json` daneben); `--session DATEI.json`: Sitzung und Bibliothek wie bisher als JSON (`library/library.json` daneben), Podcasts in `jamplayer.db` daneben (so bleiben Tests und eigene Sitzungen getrennt vom Standardort). Eine Datenbank mit neuerer Schemaversion wird nicht geöffnet (Meldung), nicht überschrieben. | Bitte bestätigen, insbesondere JSON bei `--session …json` und die Podcast-Datenbank daneben. |
| 476 | 2026-12-24 | Antwort zu 453–472 (`<Fenster>.Visible`) | **`<Formular>.Visible` auf Formularnamen** [UNBESTÄTIGT]: (1) ist das Formular in einem Dock-Bereich eingebettet (auch verschachtelt, auch `PlaylistFrame`), blendet der Klick den Dock-Bereich ein bzw. aus; `<Formular>.Visible` liefert dann 1/0 (vorher immer der Ruhezustand). (2) Sonst die Fenster, die JamPlayer hat: Equalizer (`EqualizerFrame`, `EQUALIZER`, jeder Name mit „Equalizer“), Infobox (`InfoBoxWindow`, `Info`), Musikbibliothek (`MusicLibraryFrame`, jeder Name mit „Library“). (3) Sonst keine Wirkung, Meldung „Fenster „…“ “ (einmal). `LyricsFrame`, `Visualizer`, `CoverARTWindows`, `Tools` wirken also nur, wenn der Skin sie eindockt; eigene Fenster für Skin-Formulare ohne Gegenstück gibt es nicht. | Bitte in der Bedienprobe prüfen: Sind diese Formulare in WMP11/WMP12BetaX eingedockt oder eigene Fenster? Falls eigene Fenster: sollen beliebige Skin-Formulare als eigene Fenster geöffnet werden können? |
| 477 | 2026-12-24 | Antwort zu 453–472 (`…Pin`, `PinChildren`) | **`Pin`/`PinChildren`** [UNBESTÄTIGT]: `<Hauptformular>.Pin` (`AIMPMainForm`, Anzeige `JAMPMainForm.Pin`) schaltet „Immer im Vordergrund“ (`acMainStayOnTop`, Zustand am Knopf); `PlaylistFrame.Pin` löst die Playlist ab bzw. dockt sie an (U6); `TrayControl.PinChildren` (auch `TrayControlFlow`) schaltet „Immer im Vordergrund“ der Tray-Steuerung wie `TrayControl.StayOnTop`, Pin `PinChildren.State` zeigt denselben Zustand; `TrayControl.Pin` bleibt „Anheften“. Andere `<Formular>.Pin` werden gemeldet. `NYL_Counter.Position` ist eine gewöhnliche Pin-Schreibung auf ein Element (seit H5c unterstützt, bleibt bis zum nächsten Schreiben). | Bitte beobachten, was `PinChildren` in AIMP bewirkt (etwa: Nebenfenster am Hauptfenster festhalten?) und ob `Pin` am Hauptformular „Immer oben“ ist. |
| 478 | 2026-12-24 | Antwort zu 470 (Leertaste [UNBESTÄTIGT: Taste]) | **Deaktivieren/Aktivieren:** Kontextmenü der Playlist „Deaktivieren“ (alle gewählten bzw. der fokussierte Eintrag schon deaktiviert: „Aktivieren“), nicht in intelligenten Playlists; deaktivierte Einträge in beiden Zeilen gedämpft (`FontDisabled` der Gruppe `menu`, sonst Zeile 2 mit halber Deckkraft – wie nicht verfügbare). Die Leertaste ist in JamPlayer (und als Vorgabe) Abspielen/Pause; daher neue belegbare Taste „Playlist: Einträge deaktivieren/aktivieren“ mit Vorgabe **Strg+Leertaste**. | Bitte entscheiden: Strg+Leertaste lassen, oder Leertaste in der Playlist für Deaktivieren (dann Abspielen/Pause nur außerhalb der Liste)? |
| 479 | 2026-12-24 | Antwort zu 453–472 (WMP12BetaX unter 0,5 s) | **Ladezeit großer ACS4-Skins** ohne den echten Skin, am eigenen Muster (`bench_c_acs4_layouts`) gemessen und an zwei Stellen verbessert: (1) gelesene Layouts werden je Ladevorgang einmal vorbereitet (Dock-Bereiche, §7.9 und Nebenfenster laden dieselben Formulare mehrfach; je Lesen 10–25 ms); (2) die Bilder sichtbarer Objekte werden vor dem ersten Zeichnen auf bis zu 8 Kernen entpackt (verborgene bleiben gepackt). Muster mit 55 Gruppen: 352 → 286 ms (−19 %), mit 150 Gruppen (6,6 MB Layouts): 864 → 633 ms (−27 %; Formulare 503 → 362 ms, erstes Bild 199 → 84 ms). Übertragen auf WMP12BetaX (558 ms) wären das grob 410–450 ms; nicht nachgemessen. | Bitte mit `--skin-report` nachmessen (WMP11, WMP12BetaX). |
| 480 | 2026-12-24 | PLAN H5d (Speichern der ganzen Bibliothek) | **Erstes Speichern dauert länger:** Die ganze Bibliothek zu schreiben (Übernahme aus JSON, erster Scan) kostet mit Volltextindex 0,95 s bei 50 000 bzw. 4,1 s bei 200 000 Titeln (JSON 66/211 ms). Beim ersten Einlesen eines Musikordners geschieht das im Einlese-Faden; die **einmalige Übernahme einer vorhandenen `library.json` beim ersten Start läuft dagegen vor dem Öffnen des Fensters** und verzögert diesen einen Start (Lesen, Schreiben, Laden: grob 2 s bei 50 000, 6 s bei 200 000 Titeln). Danach werden nur geänderte Zeilen geschrieben (18–23 ms statt 50–213 ms). Gemessen und verbessert: UPSERT statt `INSERT OR REPLACE` (bei vielen Indizes ein Vielfaches schneller), ab 2000 Zeilen Nebenindizes in derselben Transaktion neu anlegen, größerer Zwischenspeicher, seltener Zusammenführen des Index. | Bitte entscheiden, ob die Übernahme im Hintergrund laufen soll (Fenster sofort, Bibliothek erst danach) oder eine Fortschrittsanzeige bekommt. |

### Antwort des Spec-Teams zu 473–480 (2026-12-24)

Nachmessung (Release, Stand 5461136, `--skin-report`): WMP11 454 ms, WMP12BetaX 518 ms, WMP8/9/11Beta
106–126 ms, EuphoriaLux 43 ms; Warnungen 0 bei allen 7 Skins; verbleibender Hinweis nur
`NYL_Counter.Position` (EuphoriaLux).

- **473:** So lassen. „Nur sichtbare Zeilen im Speicher“ wird ein eigener Schritt nach 0.10.0 (PLAN,
  Nachlauf); für 0.10.0 kein Umbau. Die Mehrkosten beim Gruppieren (200 000: 26 → 40 ms) bitte kurz
  untersuchen (etwa Modell nach dem Laden verdichten); nicht erzwingen, wenn ohne Umbau nicht erreichbar.
- **474:** Einverstanden mit Zeilen und Prüfsummen. **Sicherung aber verlangt** (PLAN H5d „Sicherung“):
  vor jeder Schema-Migration und beim Beenden höchstens einmal je 24 h eine Kopie
  `jamplayer.db.bak` über `VACUUM INTO` in eine Zwischendatei mit anschließendem Umbenennen. Beim Öffnen
  `PRAGMA quick_check`; schlägt sie fehl: Datei als `jamplayer.db.defekt-<Zeit>` beiseitelegen, Meldung,
  aus `.bak` wiederherstellen (falls vorhanden), sonst leer beginnen. Änderungsmarke je Eintrag: später.
- **475:** Bestätigt, auch JSON bei `--session …json` und Podcasts in `jamplayer.db` daneben.
- **476, 477:** So lassen [UNBESTÄTIGT]; das Spec-Team prüft in der Bedienprobe nach 0.10.0.
- **478:** Strg+Leertaste bleibt (Leertaste behält Abspielen/Pause).
- **479:** Angenommen: 518 ms gilt für 0.10.0 als erreicht (Ziel 0,5 s im Messrauschen).
- **480:** **Übernahme in den Hintergrund:** Fenster öffnet sofort mit der aus `library.json` gelesenen
  Bibliothek (Lesen wie bisher, ≈ JSON-Startzeit); das Schreiben in die Datenbank läuft in einem
  Hintergrund-Faden, Statuszeile „Bibliothek wird übernommen …“. Die Marke in `meta` erst nach dem
  Abschluss setzen; bricht das Programm ab, wiederholt der nächste Start die Übernahme. Änderungen in der
  Zwischenzeit gehen nicht verloren (nach Abschluss wie gewohnt als geänderte Zeilen schreiben).
  Außerdem ganzes Speichern beschleunigen: Volltextindex nach Massen-Einfügen in einem Zug neu aufbauen
  (`'rebuild'`) bzw. Index ohne eigene Inhalte. Richtwert ≤ 0,4 s bei 50 000 und ≤ 1,6 s bei 200 000
  Titeln; nicht erreicht → mit Zahlen melden.

Zusammengeführt (5461136); Code identisch mit dem geprüften Stand t10-h5d (make ci grün, 1266 Tests).
Nachtrag als **H5e** auf `t10-h5e`.

## Rückfragen zu H5e „Nachtrag zu H5d“ (2026-12-24, Branch t10-h5e)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 481 | 2026-12-24 | PLAN H5e (Richtwert ganz speichern ≤ 0,4 s / 50 000, ≤ 1,6 s / 200 000) | **Richtwert nicht erreicht:** ganz speichern jetzt **530 ms bei 50 000** (vorher 950) und **2,09 s bei 200 000** Titeln (vorher 4,12 s); Datei 33 → 18 MiB bzw. 134 → 74 MiB (`make bench`, Rechner zeitweise unter Last). Anteile bei 50 000: Zeilen schreiben ≈ 135 ms, Suchindex (Trigramme zerlegen und eintragen, in SQLite) ≈ 190 ms, Abschluss mit `fsync` ≈ 65 ms, neue Datei anlegen ≈ 35 ms. Umgesetzt: ungenutzte Nebenindizes weg (482), Index nur mit Trigramm-Mengen (`detail='none'`, 46 → 17 MiB bei 200 000, Eintragen ≈ halb so teuer), Index beim ganzen Speichern im Speicher gesammelt (`hashsize` 16 MiB: kein Zusammenführen, Index 6,2 → 3,5 MiB bei 50 000), Seiten 16 KiB (588 → 511 ms), Migration in einer Transaktion, kein Kopieren der Titel. **Geprüft und verworfen:** `'rebuild'` geht bei einem Index ohne eigene Inhalte nicht und zerlegt bei externem Inhalt genauso alles neu (dazu doppelte Texte in der Datei); mehrere Zeilen je `INSERT` (32) war langsamer (525 → 940 ms); eigene, vorab verdichtete Trigramm-Schlüssel statt des Trigramm-Zerlegers ebenfalls langsamer (Index allein 220 → 350 ms). **Möglich, nicht umgesetzt:** `UNIQUE` auf `path` streichen (gemessen 525 → 471 ms, 18 → 14,7 MiB; die Eindeutigkeit sichert die Bibliothek im Speicher ohnehin), Schlüsselspalten streichen (≈ 30 ms), den Index parallel in einer Speicher-Datenbank aufbauen und die FTS5-Schattentabellen kopieren (Eingriff in FTS5-Interna). Ganz gespeichert wird nur noch bei der Übernahme und nach der Migration, beides im Hintergrund (480). | So lassen; bitte entscheiden, ob `UNIQUE(path)` entfallen darf (Schema 2 ist noch nicht veröffentlicht) oder der Richtwert für 0.10.0 als erreicht gilt. |
| 482 | 2026-12-24 | PLAN H5d/H5e (Schema, Suche) | **Schema 2:** Migration 1 → 2 entfernt die acht Nebenindizes von `lib_track` (keine Abfrage nutzt sie, die Titel stehen im Speicher; die Schlüsselspalten bleiben für den späteren Schritt „nur sichtbare Zeilen“) und legt `lib_fts` mit `detail='none'` neu an. Der neue Index ist leer: die Marke `lib.fts` in `meta` lässt die Bibliothek nach dem Laden alles neu schreiben, im Hintergrund wie die Übernahme; bis dahin sucht sie im Speicher. Die Suche fragt jetzt jedes Trigramm einzeln ab (ohne Reihenfolge, mehr Kandidaten, geprüft wie bisher im Speicher): wenige Treffer 0,9 → 1,5 ms (50 000) bzw. 1,6 → 4,7 ms (200 000); breite Suchen und Laden wurden schneller (Werte schon beim Lesen geteilt). Seitengröße 16 KiB gilt nur für neue Dateien. | Umgesetzt wie beschrieben. |
| 483 | 2026-12-24 | Antwort 474 (Sicherung, `quick_check`) | **Einzelheiten der Sicherung:** geprüft wird beim Start der Skin-Oberfläche und der Terminal-Wiedergabe, bevor ein Teil die Datei öffnet (die Datenbank der Sitzung bzw. `jamplayer.db` neben einer JSON-Sitzung). Als beschädigt gilt: `quick_check` ≠ „ok“ oder SQLite meldet „keine Datenbank“/„beschädigt“; andere Fehler (gesperrt) nicht. Beiseitegelegt wird mit dem WAL (`…defekt-<JJJJMMTT-hhmmss>-wal`), `-shm` wird gelöscht. Die Sicherung wird erst nach eigener `quick_check` einer Kopie zurückgeholt; ist auch sie beschädigt, beginnt die Datenbank leer. Hinweisfenster (Skin-Oberfläche) bzw. stderr. Gesichert wird beim Beenden (nicht nach einer Panik), wenn `.bak` fehlt oder älter als 24 h ist (Änderungszeit der Datei), und vor jeder Migration einer nicht leeren Datei. Die Sicherung ist nicht verschlüsselt und liegt neben der Datenbank. | Umgesetzt wie beschrieben. |
| 484 | 2026-12-24 | Antwort 473 (Mehrkosten beim Gruppieren) | **Ursache und Abhilfe:** Beim Lesen aus der Datenbank entstand je Zeile und Feld erst eine eigene Zeichenkette, die danach geteilt wurde – die geteilten Werte lagen verstreut. Jetzt wird schon beim Lesen geteilt; dazu überspringt das Gruppieren das Nachschlagen, solange aufeinanderfolgende Titel denselben (geteilten) Schlüssel haben. Gemessen bei 200 000 Titeln (längste Gruppierung, Ordner): Datenbank 40 → 22 ms, JSON 36 → 22 ms; in `make bench` 22–27 ms (vor H5d 26 ms). Kein Umbau. | Umgesetzt. |

### Antwort des Spec-Teams zu 481–484 (2026-12-24)

- **481:** `UNIQUE(path)` bleibt (Schutz gegen doppelte Titel ist wichtiger als 60 ms). 530 ms / 2,09 s
  gelten für 0.10.0 als ausreichend: ganzes Speichern geschieht nur bei Übernahme und erstem Einlesen,
  beides im Hintergrund.
- **482:** Einverstanden; die etwas langsamere Suche mit wenigen Treffern (≤ 5 ms bei 200 000) ist hinnehmbar.
- **483, 484:** Einverstanden.

Zusammengeführt; Code identisch mit dem geprüften Stand t10-h5e (make ci grün, 1275 Tests). Weiter mit H7.

## Rückfragen zu R1–R3 „Schnellinfo, Skin M5, Signale“ (2026-12-24, Branch t11-r1)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 485 | 2026-12-24 | BUG-055, `skin-forms.md` §3 | **Ursache von BUG-055 nicht nachgestellt.** Mit einem eigenen Muster-Skin, dessen Schnellinfo das Cover über `prvQFI.CoverArt` → `DisplayValue` bindet, zeigt sie Cover, Dateinamen und Bewertung des überfahrenen Eintrags (Test `quick_info_shows_cover_of_hovered_entry`: Eintrag mit eigenem Cover, ohne Cover → Platzhalter, Eintrag im Ordner des laufenden). Das laufende Cover erschiene nur, wenn das Element an `prvPlayingFileInfo` gebunden ist. Bitte aus dem neuen Abschnitt „Schnellinfo (QFI): Bindungen“ von `--skin-report` M5 melden, welche Quelle Cover und Angaben der M5-Schnellinfo haben (und ob die Detailinfo überhaupt das Formular `QFI` ist). | Unverändert: Quellen `prvQFI.*` zeigen den Eintrag; neu `prvQFI.Bitrate`, `SampleRate`, `BitDepth`, `Source`, `Duration` als Zahl. |
| 486 | 2026-12-24 | Katalog `prvQFI` (`FileName` nur als Daten) | **`prvQFI.FileName` als Aktion** (M5: Knopf mit `Action` an `prvQFI.FileName`). Der Katalog nennt keinen Aktionsdienst. | Klick öffnet den Ordner der Datei der Schnellinfo (wie `acPlayerRadioCapture.RecordingFileName`) [UNBESTÄTIGT]. |
| 487 | 2026-12-24 | BUG-056 (b), (c); Katalog | **`TrayControl.State`, `TrayControl.MinimizedToTray`** stehen nicht im Katalog. **Ruhewerte** der neuen Quellen (`acPlayerRadioCapture.State/Flashing` 0, `RecordingFileName` leer, `acPlayerStop.Flashing` 0, `acPlayerPauseOnNextTrack.State/Flashing` 0, `prvScheduler.Flashing` 0, `prvPlayerState.TrackDuration/TrackPosition` in Sekunden, `TrackSelection` 0, `prvPlaylistManager.ActivePlaylistName` als Text) bitte bestätigen. | `TrayControl.State` = 1, solange das Hauptfenster im Infobereich versteckt ist; `TrayControl.MinimizedToTray` versteckt es dorthin (ohne Infobereich: minimieren). `acPlayerStop.Flashing` blinkt im Sekundentakt bei „nach dem aktuellen Titel stoppen“; „am Anfang des nächsten Titels anhalten“ gibt es in JamPlayer nicht (immer 0). `TrackSelection` (Bereich) bleibt 0, auch mit A-B-Wiederholung. |
| 488 | 2026-12-24 | BUG-056 (c), `skin-data-providers.md` §9 | **`<Zähler>.Position` als Aktion** (M5 `ShowHideArt3.Position`): Wirkung eines Klicks auf einen Knopf, dessen `Action` an die Position eines `LogicalOperatorCounter` des Skins gebunden ist. | Ohne Ausdruck wie ein Steuersignal: Position + 1 modulo `Module`; mit Ausdruck dessen Ergebnis mit `value` = jetzige Position (wie die Pin-Aktionen aus H5c, Rückfrage 453) [UNBESTÄTIGT]. |
| 489 | 2026-12-24 | BUG-056 (c), (d), `ui-menus.md` §6 | **Inhalte der Menüs** `pmNewPlaylist`, `pmPlaylistTabs`, `pmTray`, `CopyToClipboardContextMenu` und eines Providers der Klasse `CustomContextMenu` (`<Name>.ContextMenu`, M5 `NewCustomContextMenu1`; Aufbau seiner `items` ist nicht beschrieben). | Eigene Inhalte wie H5c: `pmNewPlaylist` = Neue Playlist, Neue intelligente Playlist, Importieren; `pmPlaylistTabs` = Liste der Playlists wie `pmPlaylistList`; `pmTray` = Abspielen/Pause, Stopp, Weiter, Zurück, Beenden; `CopyToClipboardContextMenu` = Titelangaben bzw. Datei des laufenden Titels kopieren; `CustomContextMenu` = Hauptmenü. |
| 490 | 2026-12-24 | PLAN R1, Katalog `acPlayableFileShowFileInfoAtCursor` | **Welche Datei zeigt `acPlayableFileShowFileInfoAtCursor`?** PLAN R1: „Eintrag unter dem Zeiger bzw. fokussierter“; Katalog: „Infokarte der laufenden Datei am Mauszeiger“ (wie alle `acPlayableFile…`, im Ruhezustand nicht verfügbar). | Nach dem Katalog: Schnellinfo der laufenden Datei an der letzten Mausposition; bleibt beim Bewegen offen, schließt bei Klick, Mausrad, Taste und Verlassen des Fensters; ohne Titel nichts. |
| 491 | 2026-12-24 | PLAN R3, BUG-057 | **Signale:** Exit-Code beim zweiten Signal und Verhalten bei SIGHUP. | Erstes SIGTERM/SIGINT/SIGHUP: geordnetes Beenden wie über das Fenster (auch mit „In den Infobereich schließen“ wird beendet), Exit 0; zweites: sofort, Exit 130, ohne Speichern. Terminal-Oberfläche: Strg+C ist dort eine Taste (Rohmodus), SIGTERM/SIGHUP beenden geordnet; Zeilen-Wiedergabe wie `q`. |


### Antwort des Spec-Teams zu 485–491 (2026-12-24)

Nachprüfung M5 (Release, Stand nach Merge t11-r1): 0 Warnungen, 0 unbekannte Menüs, 3 Hinweise
„Ersatz-Rangfolge“. Schnellinfo: überfahrener Eintrag zeigt sein Cover (eingebettet, Ordnerbild, ohne
Cover → Platzhalter); ebenso in 0.10.0.
- **485:** BUG-055 mit M5 nicht nachgestellt; offen, bis der Projektinhaber Skin bzw. Ablauf nennt
  (vermutlich Deep Dark oder Messa). Bericht-Abschnitt „Schnellinfo (QFI)“ ist hilfreich, bleibt.
- **486, 487, 488, 489, 491:** einverstanden.
- **490:** Katalog gilt (laufende Datei an der Maus); PLAN-Text war ungenau.
- **Neu (R2b):** Symbolknöpfe von M5 als Kästchen → `skin-text.md` v0.21.

Zusammengeführt; Code identisch mit dem geprüften Stand t11-r1 (make ci grün, 1282 Tests).

## Rückfragen zu R2b und R4–R7 „Symbolknöpfe, Podcasts, Einstellungen“ (2026-12-24, Branch t11-r4)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 492 | 2026-12-24 | PLAN R4 (W2) | **„Rest unter 30 s bzw. 2 %“:** gelesen als der kleinere der beiden Werte (lange Folgen: 30 s, ab etwa 25 min Dauer; kurze: 2 %), damit kurze Folgen nicht schon zur Hälfte als gehört gelten. Dauer: beim Abspielen gemessen (neu gespeichert je Folge), sonst `itunes:duration`. Endet die Wiedergabe (Wechsel oder Stopp) höchstens 1 s vor dem Ende, zählt das als Ende (die Takte sehen die letzten Millisekunden nicht immer). Gehörte Folgen verlassen die Playlist wie bisher (Antwort 424); „Als nicht gehört markieren“ wirkt dort also auf angefangene Folgen und die laufende gehörte. | Wie beschrieben. |
| 493 | 2026-12-24 | PLAN R4 (W1), `skin-list-controls.md` §3 | **Ort des Hörstands in der Playlist:** Die Playlist des Skins hat keine frei belegbare Spalte; JamPlayer stellt den Hörstand der Zeile 2 voran („30 % :: MP3 :: …“, „gehört :: …“), neue Folgen ohne Angabe, ohne bekannte Dauer „angefangen (m:ss)“. Gilt für Folgen in jeder Playlist. Im Podcast-Fenster: „30 % (0:06)“ statt „angefangen (0:06)“. | Wie beschrieben. |
| 494 | 2026-12-24 | PLAN R5 (W3, W4) | **Sortierung nach Veröffentlichung** über alle Abos hinweg; die Gruppen je Podcast (gruppiert nach Album) zerfallen dabei, wenn sich Folgen verschiedener Podcasts abwechseln. Die Wahl im Sortiermenü der Playlist „Podcasts“ wird als Einstellung gemerkt (`podcasts.sort`, auch auf der Seite „Podcasts“ der Einstellungen, dazu „wie im Feed“ = bisherige Reihenfolge) und gilt bei jedem Abgleich; in anderen Playlists sortieren dieselben Menüpunkte einmalig nach dem Datum der Einträge. Datum der Folge als `Entry::date` (UTC, `JJJJ-MM-TT hh:mm`). **„Radiosender hinzufügen …“** öffnet den Radio-Browser (Sender suchen und speichern), nicht „Adresse öffnen“. | Wie beschrieben; Vorgabe neueste zuerst gilt auch für vorhandene Installationen. |
| 495 | 2026-12-24 | PLAN R6 (W5) | **Aufklapplisten:** nur Ausgabegerät, Skin und Sprache; andere Auswahlfelder behalten ‹ ›. Klick öffnet die Liste unter dem Feld (über dem Feld, wenn unten weniger Platz ist), Mausrad blättert in der Liste bzw. schaltet über dem geschlossenen Feld weiter, Escape oder Klick daneben schließt; keine Tastatursteuerung in der Liste. | Wie beschrieben. |
| 496 | 2026-12-24 | PLAN R7 (W6) | **Zielordner:** Jede neu geladene Folge merkt sich ihren Ordner (`Episode::dir`); ältere ohne diese Angabe liegen weiter unter `$XDG_DATA_HOME/jamplayer/podcasts/<Abo>`. Löschen (von Hand, nach N Tagen, beim Abmelden) nur innerhalb des Ordners der jeweiligen Folge; beim Abmelden werden leere Abo-Ordner an beiden Orten entfernt. Ein Wechsel verschiebt nichts. Die Einstellung zeigt den Vorgabeordner, solange keiner gewählt ist. | Wie beschrieben. |
| 497 | 2026-12-24 | `skin-text.md` §5 v0.21 | **„mittig gezeichnet“:** Passt das einzelne Zeichen (mit Schattenzuschlag) nicht, wird sein Vorschub mittig ins Textrechteck gesetzt (nicht das Textmaß M, dessen Zuschlag k rechts liegt und das Symbol sonst nach links rückt), dann auf das Rechteck beschnitten, Schatten mit. Passt es, gilt die Ausrichtung des Skins wie bisher. „Ein Zeichen“ = ein Unicode-Zeichen nach Entfernen von Leerraum. | Wie beschrieben. |


### Antwort des Spec-Teams zu 492–497 (2026-12-24)

Sichtprüfung M5 nach R2b (Release): Transportknöpfe, „…“-Menü, Aufnahme- und Neue-Playlist-Knopf zeigen
ihre Symbole statt Kästchen. 492–497: einverstanden wie umgesetzt (Kleineres von 30 s / 2 %; Prozent vor
Zeile 2; Datumsvorgabe auch für bestehende Installationen; Radio-Browser; Aufklappliste; Löschen nur im
Ordner der Folge; Mitte nach Vorschub). README-Prüfpunkt „je Podcast eine Gruppe“ in R8 nachziehen.
Zeitweise rote Tests (`delete_sort_and_bookmark_menus`, Titel der gestreamten Folge) bitte in R8 unter
BUG-054 bzw. neuem Eintrag absichern.

Zusammengeführt; Code identisch mit dem geprüften Stand t11-r4 (make ci grün, 1288 Tests).

## Rückfragen zu R2c (2026-12-24, Branch t11-r2c)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 498 | 2026-12-24 | `skin-forms.md` §3, BUG-055 | **Quelle der Schnellinfo:** Ein Skin kann Elemente im Formular `QFI` an `prvPlayingFileInfo` binden (Cover, Name, Bewertung). Wir vermuten, dass das bei AimpModern der Fall ist: Dann zeigt die Schnellinfo immer die laufende Datei, beim Überfahren einer anderen Playlist (Radio, Podcasts) also das laufende Cover. Gilt im Formular `QFI` `prvPlayingFileInfo` als `prvQFI` (Daten des überfahrenen Eintrags)? | Ja: beim Laden werden im Formular `QFI` alle Bindungen an `prvPlayingFileInfo` auf `prvQFI` umgestellt (wie schon bei ACS3-Katalogobjekten, Rückfrage 127). Bitte mit AimpModern prüfen (`--skin-report`, Abschnitt „Schnellinfo (QFI): Bindungen“). |
| 499 | 2026-12-24 | BUG-058 | **Welche Skins starten kompakt?** Gilt die Regel für alle aus ACS4 umgewandelten Skins und auch für ACS5-Dateien mit `CompatibilityMode` 4 (z. B. von AIMP umgewandelt), nicht für native ACS5- und ACS3-Skins? Gemerkt wird je Skin-Dateiname. | Ja, wie beschrieben: nur `CompatibilityMode` 4. Ohne gemerkten Zustand sind die eingebetteten `PlaylistFrame` und `MusicLibraryFrame` verborgen (ein Bibliotheksfenster bleibt zu). Gemerkt werden Sichtbarkeit beider und die Fenstergröße (`windows.skin_frames` im Sitzungszustand). |
| 500 | 2026-12-24 | BUG-058 | **Grundgröße und Aufklappen:** Wie groß ist die kompakte Ansicht, und wie wächst das Fenster beim Aufklappen? | Grundgröße = Startgröße des Hauptformulars minus Platz der eingeklappten Dock-Bereiche (Breite bei `laLeft`/`laRight`, sonst Höhe, auch bei `laClient`), begrenzt auf Mindest-/Höchstgröße. `<Formular>.Visible` klappt bei diesen Skins auf bzw. zu: Das Fenster wächst bzw. schrumpft um denselben Platz (beim ersten Aufklappen um den vor dem Einklappen gemessenen, sonst um die Startgröße des eingebetteten Formulars). Ob AIMP die Größe so oder anders bestimmt (Messa 550×235, Deep Dark 700×190), bitte bei der Sichtprüfung vergleichen. |
| 501 | 2026-12-24 | BUG-055 | **Bild in der Schnellinfo für Sender und Podcast-Folgen:** Welches Bild zeigt AIMP? | Podcast-Folge: Cover der geladenen Datei, sonst Bild der Folge, sonst Bild des Podcasts – nur aus dem Bildspeicher, das Überfahren lädt nichts herunter. Sender: Logo (Radio-Browser, Favoriten). Sonst der Platzhalter des Skins, nie das laufende Cover. |

### Antwort des Spec-Teams zu 498–501 (2026-12-24)

Sichtprüfung (Release nach Merge t11-r2c, erster Start, Vergleich mit AIMP in der Referenzumgebung):
- **Messa:** kompakt 550×235 wie AIMP; ≡ klappt die Playlist auf (562×643) – stimmt.
- **Deep Dark:** Höhe kompakt (190), aber **Breite 1046 statt 700**. Folge: Der Container
  `mwCaptionLayoutSwitcher` (`AutoHide` = True, `AutoHideParentSizeThreshold` = 900, rechts ausgerichtet)
  bleibt sichtbar, dadurch erscheint die breite Knopfgruppe `mwb…` (Aufnahme, Zeitplan, A-B) statt
  der Gruppe `Button…Button6`. In AIMP ist das Fenster 700 breit (< 900), der Container verborgen.
- **500 (Grundgröße):** Regel [UNBESTÄTIGT, belegt durch zwei Skins]: Die kompakte Startgröße ist die
  **Mindestgröße des Hauptformulars nach `SizeMinimal`** seiner Layout-Elemente (Deep Dark:
  `mwCaptionArea` 700×190 → Fenster 700×190; Messa ergibt 550×235), nicht „Startgröße minus
  eingeklappte Bereiche“. Beim Aufklappen wächst das Fenster nur in der Höhe.
- **498, 499, 501:** einverstanden. 498 prüft das Spec-Team mit AimpModern, sobald die Datei vorliegt.
- Spaltenköpfe der Bibliothek in Deep Dark: weiter offen (AIMP-Vergleich steht aus).

Zusammengeführt; Code identisch mit dem geprüften Stand t11-r2c (make ci grün, 1290 Tests).
Nachtrag als **R2d**.

## Rückfragen zu R2d (2026-12-24, Branch t11-r2d)

| # | Datum | Spec/Abschnitt | Frage | Übergangslösung |
|---|---|---|---|---|
| 502 | 2026-12-24 | BUG-058, Antwort 500 | **Mindestgröße und Aufklappen im Detail:** (a) Zählen für die Mindestgröße neben `SizeMinimal` auch die Bildgrößen (`Texture`) der Elemente, und bleiben Elemente mit `AutoHide` außen vor? (b) „Nur in der Höhe“: Was geschieht mit einem Dock-Bereich links oder rechts (`laLeft`/`laRight`)? | (a) Ja: Grundgröße = Mindestgröße des Hauptformulars wie im Layout (`skin-layout.md` §2.3: `SizeMinimal`, Textur, sichtbare Kinder ohne `AutoHide`), ohne die eingeklappten Dock-Bereiche, mehrmals angeordnet, bis sie fest ist. (b) Auf- und Zuklappen ändert nur die Höhe, um die Höhe des Dock-Bereichs bei `laTop`/`laBottom`/`laClient`; bei `laLeft`/`laRight` bleibt die Fenstergröße gleich. |
| 503 | 2026-12-24 | `skin-migration.md` v0.5 §4.7 | **Listen-Stile in Layouts, Einzelheiten:** (a) Gilt die Umstellung für jedes `item`/`control` mit `StyleContent` bzw. `StyleFilterBox` (Listen stehen als `control link="MLTable"` ohne Klasse), auch bei Stufe 2? (b) „Farbgruppe“ von `StyleTreeListBackground`: die Farben direkt darin, sonst seine erste Untergruppe mit Farben? (c) `CheckMark`: welche Eigenschaft von `StyleTreeListCheckBox`? (d) Hat die neue Gruppe schon eine Farbe gleichen Namens (z. B. `BackgroundColor`), bleibt sie dann? | (a) Ja, für alle, unabhängig von Klasse und Stufe; ohne `StyleContent` bleibt `Style` unverändert. (b) Ja, so. (c) Die Eigenschaft `Texture`, sonst `Skin`, sonst `Image` (mit allen Angaben übernommen), sonst der Wert der Gruppe selbst. (d) Ja, die vorhandene bleibt, nur fehlende werden angefügt. |

### Antwort des Spec-Teams zu 502–503 (2026-12-24)

Sichtprüfung Deep Dark (Release nach Merge t11-r2d, erster Start): Fenster 700×190 (mit Schattenrand
712×202), Knopfgruppe ⏪ ■ ▶ ❚❚ ⏩ ohne Aufnahme/Zeitplan/A-B – wie AIMP. Bibliothek über das
Monitor-Symbol: klappt nach unten auf, Spaltenköpfe hell in Größe 17 mit Filterpfeilen, dunkle
Gruppierungsliste – wie AIMP. Messa unverändert wie AIMP. 502, 503: einverstanden.

Zusammengeführt; Code identisch mit dem geprüften Stand t11-r2d (make ci grün, 1292 Tests).
