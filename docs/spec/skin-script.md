# Spec: Skin-Skripte (FSXMLBIN-Syntaxbaum)

**Zweck:** Format der Skriptressourcen (ACS5 Typ 7, ACS4 `*.script`) und die Bedeutung des darin
gespeicherten Syntaxbaums. Die Skripte sind **nicht** in Bytecode übersetzt. Gespeichert ist der
Syntaxbaum eines Pascal-Dialekts mit Quellpositionen. Ein Interpreter kann ihn direkt ausführen.
Die Laufzeit-API (Objekte und Funktionen der Skin-Engine) ist nur als beobachtete Liste
enthalten (Anhang A). Ihre Semantik braucht eine eigene Spec.

**Stand:** 2026-12-12 · Spec-Team · Version 1.2 (Format und Syntaxbaum; v1.2: `try`/`finally`; Laufzeit-API → `skin-script-runtime.md`)

## Quellen
- Analyse von 85 Skriptressourcen aus 10 Katalog-Skins (ACS4: EuphoriaLux ×2, WMP8, WMP9,
  WMP11, WMP11Beta, WMP12BetaX; ACS5: Fantasy, M5, K-2) als Daten, lokal, nicht eingecheckt, heruntergeladen am 2026-12-11. Erlaubnis:
  `docs/PLAN.md` §6 („Analyse der kompilierten Skripte in ACS5 als Daten“). Geprüft durch
  vollständiges, exaktes Parsen aller 85 Dateien und Auswertung aller Knotenformen.
- Allgemein bekannte Semantik der Sprache Pascal (Operatorvorrang, Anweisungen).

- v1.2: Skripte des Standard-Skins in einer selbst mit dem Skin Editor 5.40 erzeugten ACS5-Datei
  (`Build skin as…`, 2026-12-12), als Daten analysiert. Darin kommt `try … finally` vor, das in
  der Katalog-Stichprobe fehlte.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Serialisierung

```
8 Bytes  "FSXMLBIN"
Knoten   Wurzel (Name "program")
Dateiende (genau, in allen Proben)
```
Knoten:
```
u16 n; 2·n Bytes UTF-16LE     Name des Knotentyps
u16 m; 2·m Bytes UTF-16LE     Attributzeile
u32 c                         Anzahl Kinder
c × Knoten
```
Die **Attributzeile** ist eine Folge `schlüssel="wert"`, getrennt durch je ein Leerzeichen, z. B.
`text="Execute" pos="1:18"`. Die Wurzel hat eine leere Attributzeile.
- Werte sind XML-artig maskiert: beobachtet `&#60;` (`<`) und `&#62;` (`>`). Ein Leser soll
  numerische Zeichenreferenzen `&#N;`/`&#xH;` sowie `&lt; &gt; &amp; &quot; &apos;` auflösen.
  Welche Zeichen der Schreiber maskiert, ist außer `<` und `>` [UNBESTÄTIGT]. Ein Schreiber soll
  `& < > "` als numerische Referenzen maskieren.
- Schlüssel: `text` (Bezeichner, Literal, Operator), `pos` (Position `Zeile:Spalte`), `pos1`
  (nur bei `expr`: Position am Ende des Ausdrucks). Positionen dienen nur Fehlermeldungen.
  Der Bezugspunkt (Anfang oder Ende des Tokens) ist [UNBESTÄTIGT].

## 2. Knotentypen (alle 29 beobachteten)

Notation: `A B+ C?` = Kinderfolge (`+` = ein oder mehr, `?` = optional, `*` = beliebig viele).

### Programmstruktur
| Knoten | Kinder | Bedeutung |
|---|---|---|
| `program` | `const* (procedure \| function)* compoundstmt types` | Skript. `compoundstmt` = Hauptblock (meist leer), `types` immer leer [UNBESTÄTIGT] |
| `const` | `ident expr` | Konstante |
| `procedure` | `name parameters? (var \| function)* compoundstmt` | Prozedur. Lokale Funktionen sind möglich (verschachtelt) |
| `function` | `name parameters type var* compoundstmt` | Funktion. `type` = Ergebnistyp. Ergebnis über die Variable `Result` |
| `name` | – (`text`) | Name der Routine |
| `parameters` | `(varparams? var)+` | Parameterliste. `varparams` vor einer `var`-Gruppe = Übergabe per Referenz (`var`) |
| `varparams` | – | Kennzeichen für Referenzparameter |
| `var` | `ident+ type` | Variablen- bzw. Parametergruppe mit gemeinsamem Typ |
| `ident` | – (`text`) | Bezeichner in einer Deklaration |
| `type` | – (`text`) | Typname (Groß-/Kleinschreibung egal: `string`/`String`) |
| `types` | – | immer leer |

Beobachtete Typen: `Integer`, `String`, `Double`, `Single`, `Variant`, `TComponent`,
`TVisualizationData`.

### Anweisungen
| Knoten | Kinder | Bedeutung |
|---|---|---|
| `compoundstmt` | `Anweisung*` | `begin … end` |
| `assignstmt` | `dsgn expr` | Zuweisung `Ziel := Wert` |
| `callstmt` | `dsgn` | Aufruf als Anweisung |
| `ifstmt` | `expr thenstmt elsestmt?` | `if … then … else …` |
| `thenstmt`, `elsestmt` | `Anweisung` | Zweige (genau ein Kind) |
| `casestmt` | `expr caseselector+` | `case … of` |
| `caseselector` | `set Anweisung` | Zweig. `set` enthält die Auswahlwerte |
| `set` | `expr+` | Werteliste eines Zweigs. Beobachtet nur einzelne Zahlen; Bereiche `a..b` [UNBESTÄTIGT] |
| `forstmt` | `ident expr expr Anweisung` | `for ident := expr to expr do …`. `downto` nicht beobachtet [UNBESTÄTIGT] |
| `with` | `dsgn Anweisung` | `with Objekt do …` |
| `exit` | – | Routine verlassen |
| `trystmt` | `Anweisung* finallystmt` | `try … finally … end` (v1.2). Die Anweisungen des `try`-Teils stehen **flach** als Kinder, nicht in einem `compoundstmt`; das letzte Kind ist `finallystmt` |
| `finallystmt` | `Anweisung*` | `finally`-Teil, wird immer ausgeführt, auch nach `exit` oder Laufzeitfehler im `try`-Teil (Pascal-Semantik) |

`Anweisung` ist einer von: `compoundstmt assignstmt callstmt ifstmt casestmt forstmt with exit trystmt`.
`try … except` wurde nicht beobachtet [UNBESTÄTIGT: Knotenname vermutlich `exceptstmt`]. Ein Leser
meldet unbekannte Anweisungsknoten als Fehler **dieses Skripts**, der Skin bleibt lesbar.
Ein `else`-Zweig in `case` wurde nicht beobachtet.

### Ausdrücke
| Knoten | Kinder | Bedeutung |
|---|---|---|
| `expr` | `Operand (op? Operand)*` bzw. Tokenfolge (s. u.) | Ausdruck in **Infix-Reihenfolge, nicht geklammert aufgelöst** |
| `op` | – (`text`) | Operator oder Klammer |
| `number` | – (`text`) | Zahl: dezimal (`20`, `0.5`) oder hexadezimal mit `$` (`$FF99DDFF`) |
| `string` | – (`text`) | Zeichenkettenliteral **mit** einfachen Anführungszeichen, Pascal-Schreibweise (`''` = `'`) |
| `dsgn` | `node (node \| expr)*` | Bezeichnerkette mit Argumenten (Designator) |
| `node` | – (`text`) | ein Glied der Kette |

**Ausdrucksauswertung:** Die Kinder von `expr` sind eine flache Tokenfolge aus Operanden
(`number`, `string`, `dsgn`) und `op`-Knoten. Klammern stehen als `op` mit Text `(` bzw. `)`.
Der Interpreter muss die Folge nach Pascal-Vorrang auswerten, z. B. per Shunting-Yard:
1. `not`, `unminus` (einstelliges Minus), einstellig, rechtsassoziativ
2. `*` `/` `div` `mod` `and` `shl` `shr`
3. `+` `-` `or` `xor`
4. `=` `<>` `<` `>` `<=` `>=` `in` `is`

Gleiche Stufe linksassoziativ. Beobachtet wurden: `+ - * / div = <> < > not unminus and or ( )`.
Die übrigen Operatoren der Liste sind Standard-Pascal und gelten als [UNBESTÄTIGT].
`/` liefert immer eine Gleitkommazahl, `div` eine Ganzzahl. Ob `and`/`or` kurzgeschlossen
auswerten, ist [UNBESTÄTIGT]; empfohlen ist die Auswertung ohne Kurzschluss wie in Pascal-Grundform.

**Designator (`dsgn`):** Folge von Gliedern. Jedes `node` benennt einen Bezeichner, eine
Eigenschaft oder Methode des vorigen Ergebnisses. Unmittelbar folgende `expr`-Kinder sind die
**Argumente** dieses Glieds. Beispiele:
- `node(FindObject) expr('x') node(Get) expr('Position')` = `FindObject('x').Get('Position')`
- `node(EQ)` allein = Variable oder parameterloser Aufruf
- `node(nil)`, `node(True)`/`true`, `node(False)` sind vordefinierte Konstanten. Bezeichner sind
  **unabhängig von Groß-/Kleinschreibung**.

Ein Glied ohne Argumente kann eine Variable, eine Eigenschaft oder ein Aufruf ohne Klammern sein.
Das wird zur Laufzeit nach Art des Bezeichners entschieden (Pascal-Verhalten).

## 3. Einstiegspunkte
Alle 85 Skripte enthalten eine Prozedur `Execute` auf oberster Ebene. Der Hauptblock ist meist
leer. Beobachtete Signaturen:

| Signatur | Anzahl | Namen der Ressourcen (Beispiele) |
|---|---|---|
| `Execute(var State: Integer)` | 60 | `*_Counter`, `*Helper`, `*Controller`, `NYL_Script*` |
| `Execute(Sender, Arguments: TComponent)` | 12 | `*Handler`, `*_Handler` |
| `Execute(EventData: TComponent)` | 11 | `AIMPMainForm` (10×), `RemoteCounterStateScript` |
| `Execute(var ALayout: Integer)` | 1 | `ThemeSettingLayout` |
| `Execute(Data: TVisualizationData)` | 1 | `*Handler` (Visualisierung) |
 Vermutung: Die Engine ruft `Execute` auf, wenn das an das Skript
gebundene Ereignis eintritt [UNBESTÄTIGT, Bindung → `skin-object-model.md`]. Welche Signatur zu welcher
Verwendung gehört, ist Gegenstand der Laufzeit-Spec.

## 4. Schreiben (Skin-Editor)
Der Editor speichert Skripte als Quelltext und muss für ACS5 einen Syntaxbaum nach dieser Spec
erzeugen (eigener Parser). Positionen `pos`/`pos1` sind zu befüllen, Format `Zeile:Spalte`,
1-basiert. Ob AIMP abweichende Positionen akzeptiert: vermutlich ja, da sie nur für Meldungen
dienen [UNBESTÄTIGT]. Ein Rückwandeln Baum → Quelltext ist für die Anzeige im Editor nötig und
möglich. Kommentare und Formatierung sind im Baum nicht enthalten.

## Anhang A: beobachtete Laufzeit-Bezeichner (Auswahl, nach Häufigkeit)
Methoden/Funktionen: `Set`, `FindObject`, `Get`, `SetupResource`, `FindResource`,
`GetResourceName`, `IntToStr`, `FloatToStr`, `Round`, `CopyToClipboard`,
`BeginUpdateResources`, `EndUpdateResources`, `BindingsGetDataAsText`,
`BindingsGetDataAsInteger`. Eigenschaften: `State`, `Parent`, `ScaleFactor`. Parameternamen in
Handlern: `Sender`, `Arguments`, `AObject`, `ASuffix`, `ALayout`, `AComponent`, `ARoot`.
Semantik: [UNBESTÄTIGT] → Folge-Spec `skin-script-runtime.md`.

## Offene Punkte
1. Laufzeit-API (Anhang A) und Ereignisbindung.
2. `downto`, Bereichs-Auswahlwerte in `case`, `case … else`, `while`/`repeat` (nicht beobachtet,
   evtl. andere Knotennamen).
3. Maskierungsregeln der Attributzeile außer `<`/`>`.
4. Kurzschlussauswertung von `and`/`or`.

## Testfälle (synthetische Dateien in `testdata/own/`)
1. Serialisierung: minimaler Baum `program(compoundstmt, types)` → lesen/schreiben bytegleich.
2. Ausdrücke: `1 + 2 * 3` = 7, `(1 + 2) * 3` = 9, `- 2 * 3` (unminus) = -6, `7 div 2` = 3,
   `7 / 2` = 3.5, `not (1 = 2)` = True, `$FF` = 255, `'It''s'` = `It's`.
3. Anweisungen: if/else, case mit 3 Zweigen, for 1..5 summiert 15, exit beendet die Routine,
   with-Block, verschachtelte Funktion mit `Result`, `var`-Parameter wird verändert.
4. Designator: Kette mit Argumenten an mehreren Gliedern gegen ein Testobjekt.
5. Maskierung: Attributzeile mit `&#60;` → `<`.
6. Fehler: Kinderzahl über das Dateiende, unbekannter Knotentyp, fehlerhafte Attributzeile,
   unausgeglichene Klammern im Ausdruck → Fehler mit Position, keine Panik.
7. (v1.2) `trystmt` mit zwei flachen Anweisungen und `finallystmt` → Baum korrekt, Lesen/Schreiben
   bytegleich. Semantik (mit dem Interpreter): `finally` läuft nach normalem Ende und nach `exit`.
