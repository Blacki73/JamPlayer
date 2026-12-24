# Spec: Ausdrücke in Bindings (`Expression`)

**Zweck:** Sprache des Attributs `Expression` an Binding-Verknüpfungen (`skin-object-model.md` §6,
`skin-script-runtime.md` §3.3). Ein Ausdruck rechnet den Wert eines Provider-Ausgangs um, bevor
er beim Eingang des Elements ankommt.

**Stand:** 2026-12-12 · Spec-Team · Version 0.2

## Quellen
- Hilfe des AIMP Skin Editors 5.40, Seite „Functions“ (`bindings_functions`), gelesen am
  2026-12-12 in der Referenzumgebung (öffentliche Dokumentation, PROCESS.md Regel 4). Inhalt
  sinngemäß wiedergegeben.
- Alle `Expression`-Werte der Stichprobe als Daten: 122 verschiedene, 1107 Vorkommen in 26
  Katalog-Skins (lokal, nicht eingecheckt).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Beobachtete Formen
Häufigste Ausdrücke:
- `(value + 1) MOD n`, n = 2…8: zyklisches Weiterschalten, etwa beim Wiederholmodus
- `NOT Value`
- `Value = 1` und `Value <> 0`
- `Value + 1`
- `If(Value = 100,0,Value)`
- Konstanten wie `0`, `1`, `2`

Häufigkeit der Bestandteile, Groß-/Kleinschreibung zusammengefasst:

| Bestandteil | Vorkommen |
|---|---|
| `value` | 1021 |
| `+` | 372 |
| `(` und `)` | je 362 |
| `mod` | 319 |
| `=` | 284 |
| `not` | 259 |
| `<>` | 43 |
| `,` | 42 |
| `if` | 21 |
| `*` | 19 |
| `/` | 18 |
| `<` | 16 |
| `-` | 15 |
| `scrolldelta` | 9 |
| `round` | 8 |
| `>` | 7 |
| `div` | 4 |
| `currentvalue` | 4 |
| `log10` | 4 |
| `and` | 2 |
| `<=` | 2 |
| `abs` | 1 |

Schlüsselwörter und Bezeichner werden **ohne Beachtung der Groß-/Kleinschreibung** gelesen
(`NOT`/`not`, `Value`/`value`). Leerraum ist bedeutungslos, auch am Anfang (` NOT Value`).

## 2. Grammatik
```
Ausdruck  = Vergleich
Vergleich = Summe [ ("=" | "<>" | "<" | ">" | "<=" | ">=") Summe ]
Summe     = Produkt { ("+" | "-" | "OR" | "XOR") Produkt }
Produkt   = Einstellig { ("*" | "/" | "DIV" | "MOD" | "AND") Einstellig }
Einstellig= ("NOT" | "-") Einstellig | Primär
Primär    = Zahl | Zeichenkette | Variable | Funktion "(" [Ausdruck {"," Ausdruck}] ")" | "(" Ausdruck ")"
```
Rangfolge wie in Pascal (`skin-script.md`). Belegt ist das durch die Klammerung in den Daten:
Vergleiche werden mit `AND` immer geklammert, z. B. `(Value> 1) AND (Value <3)` in der Hilfe.
**Nachtrag v0.2 (2026-12-24, Befund Skin M5):** Es gibt Skins mit ungeklammerten Vergleichen
neben `AND`, z. B. `Value > 0 AND Value < 39` und `Value1 = 0 AND Value2 = 2 AND Value3 = 0`. Nach der
Pascal-Rangfolge oben sind das verkettete Vergleiche und damit Fehler. Regel [UNBESTÄTIGT: Verhalten des
Originals nicht beobachtet; Ziel: die erkennbare Absicht des Skin-Autors]: Lässt sich ein Ausdruck nach der
Grammatik oben **nicht** übersetzen, wird er ein zweites Mal mit einer Ersatz-Rangfolge übersetzt, in der
Vergleiche stärker binden als `AND`, `OR`, `XOR` (von stark nach schwach: Einstellig; `*` `/` `DIV` `MOD`;
`+` `-`; Vergleiche; `AND`; `OR` `XOR`). Gelingt das, gilt der Ausdruck ohne Warnung (Hinweis nur im
`--skin-report`); sonst Fehler wie in §5. Ausdrücke, die sich nach der Pascal-Rangfolge übersetzen lassen,
behalten deren Bedeutung (z. B. `5 AND 3 = 1` bleibt `(5 AND 3) = 1`).
Zeichenkettenliterale in `'…'` sind nicht beobachtet [UNBESTÄTIGT]. Zahlen sind dezimal,
Gleitkommazahlen mit Punkt.

## 3. Variablen
| Name | Bedeutung |
|---|---|
| `Value` | Eingangswert vom Provider |
| `ScrollDelta` | Scrollschritt an Scroll-Diensten (`Value + ScrollDelta`) [UNBESTÄTIGT: Vorzeichen, Einheit] |
| `CurrentValue` | aktueller Wert des Ziels, etwa bei Schiebereglern [UNBESTÄTIGT] |

Weitere Variablen sind nicht beobachtet. Ein unbekannter Bezeichner gilt als Fehler des Ausdrucks
(§5).

## 4. Operatoren und Funktionen (laut Hilfe)
- `MOD`: Rest, definiert als `a − (a DIV b)·b`; Ergebnis ganzzahlig.
- `DIV`: ganzzahlige Division ohne Rundung, also Abschneiden zur 0 hin.
- `AND`, `OR`, `XOR`: logisch für Wahrheitswerte und bitweise für Ganzzahlen. Das Ergebnis richtet
  sich nach den Operanden. Als Wahrheitswert gilt 1 für wahr und 0 für falsch.
- `NOT`: liefert immer 0 oder 1; `NOT 3` = 0, `NOT 0` = 1. Damit ist es **logisch, nicht
  bitweise**, anders als in Pascal.
- Vergleiche liefern 1 oder 0.
- `If(X, A, B)`: A, wenn X ungleich 0 bzw. keine leere Zeichenkette ist, sonst B.
- Aus den Daten: `Round(x)`, `Abs(x)` und `Log10(x)` [UNBESTÄTIGT: weitere Funktionen; vermutlich
  dieselben wie in `skin-script-runtime.md` §4.5].

Ist ein Operand von `/` oder `Log10` eine Gleitkommazahl, ist auch das Ergebnis eine. Wie das
Ergebnis in den Typ des Eingangs gewandelt wird, also Bool, Integer oder Text, regelt
`skin-data-providers.md` [UNBESTÄTIGT: Runden oder Abschneiden].

## 5. Fehler [UNBESTÄTIGT]
Ein Ausdruck, der sich nicht übersetzen lässt, wird beim Laden des Skins gemeldet, als Warnung mit
Element- und Pin-Namen. Die Verknüpfung arbeitet dann ohne Ausdruck. Für Division durch 0 und
`MOD 0` gilt als Vorgabe das Ergebnis 0, bis es am Original beobachtet ist.

## Testfälle
1. Alle 122 Formen aus der Stichprobe als synthetische Ausdrücke. Die Tests prüfen, dass sie sich
   übersetzen lassen, und rechnen sie für `Value` = 0, 1, 2 und 7 aus, z. B.
   `(value + 1) MOD 3` → 1, 2, 0, 2.
2. `NOT 3` = 0; `5 AND 3` = 1 (bitweise); `(1>0) AND (2>1)` = 1; `7 DIV 2` = 3;
   `-7 DIV 2` = −3; `-7 MOD 2` = −1.
3. `If(Value = 100,0,Value)` mit 100 → 0 und mit 50 → 50.
4. Fehler: `Value +`, `Foo + 1`, unausgeglichene Klammern → Warnung, kein Absturz.
5. Ersatz-Rangfolge: `Value > 0 AND Value < 39` mit 0 → 0, 5 → 1, 39 → 0; `Value1 = 0 AND Value2 = 2 AND
   Value3 = 0` (soweit mehrere Werte angeboten) → 1 nur bei 0/2/0; `5 AND 3 = 1` → 1 (Pascal-Bedeutung bleibt).
