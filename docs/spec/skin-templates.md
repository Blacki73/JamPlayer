# Spec: Textvorlagen (`TextFormat`) und Textauszeichnung

**Zweck:** Vorlagen, mit denen Text-Ausgänge formatiert werden: das Attribut `TextFormat` an
Bindings, Vorlagen-Eigenschaften von Elementen und die BB-Codes in Textfeldern.

**Stand:** 2026-12-12 · Spec-Team · Version 0.1

## Quellen
- Hilfe des AIMP Skin Editors 5.40, gelesen am 2026-12-12 in der Referenzumgebung (öffentliche
  Dokumentation, PROCESS.md Regel 4), sinngemäß wiedergegeben. Benutzte Seiten:
  - `bindings_functions` (Abschnitt Makros)
  - `bindings_service_types`
  - `macro_time`
  - `bbcodes`
  - `bindings_text_example3`/`4`
- AIMP-Hilfe, Seite `faq_templates`: Die vollständige Makroliste zeigt das Programm im
  Kontextmenü jedes Vorlagenfelds.
- Alle `TextFormat`-Werte der Stichprobe als Daten: 16 verschiedene.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Grundform
Eine Vorlage ist Text mit Makros. Ein Makro beginnt mit `%`, danach folgt ein Name aus Buchstaben
und Ziffern, optional mit Argumenten in `( … )`, getrennt durch `,`. Argumente sind selbst
Vorlagen, Verschachtelung ist also erlaubt:
`%Replace(%IF(%R,%R,),;,%Char(44) )`. Alles andere ist wörtlicher Text, auch Leerzeichen am Ende.

Beispiele aus der Stichprobe:
- `%IF(%Title,%Title,%FileName)`
- `%IF(%Artist,%Artist,@Lng:41;) - %Title`
- `%time(HMS;:;Z)`
- `%UserTemplate1`
- Reiner Text ohne Makro, z. B. `Close`

Ein Ausgang kann zwei Arten von Text-Dienst haben (laut Hilfe):
- **Text:** Nur `%v` steht für den gelieferten Wert.
- **Text (Formatting supports):** Zusätzlich gibt es die Titelmakros (§3).

Lokalisierte Texte: `@Lng:<Nummer>;` wird durch Eintrag Nummer der aktiven Sprachressource ersetzt
[UNBESTÄTIGT: Ressource und Zählweise, → Spec Sprachdateien].

Zeichen, die sonst Syntax wären, gibt man über `%Char(44)` (Komma) ein. Ein Maskierzeichen ist
nicht beobachtet.

## 2. Funktionsmakros (laut Hilfe)
| Makro | Ergebnis |
|---|---|
| `%Caps(X)` | jedes Wort mit großem Anfangsbuchstaben |
| `%Case(A, B, …)` | erstes nicht leeres Argument |
| `%Char(X)` | Zeichen mit dem Code X |
| `%Format(A, B)` | Zahl B nach Formatbeschreibung A (Delphi `FormatFloat` [UNBESTÄTIGT]) |
| `%IF(X, A, B)` | Ist X Text: A, wenn X nicht leer ist, sonst B. Ist X Zahl: A, wenn X ≠ 0, sonst B |
| `%IFEqual(X1, X2, A, B)` | A bei X1 = X2, sonst B; Text oder Zahl |
| `%IFGreater(X1, X2, A, B)` | A bei X1 > X2 |
| `%IFGreaterOrEqual(X1, X2, A, B)` | A bei X1 ≥ X2 |
| `%Length(X)` | Länge |
| `%Low(X)`, `%Up(X)` | klein- bzw. großgeschrieben |
| `%Replace(X, A, B)` | jedes A in X durch B ersetzen |
| `%StrLeft(A, n)`, `%StrRight(A, n)` | erste bzw. letzte n Zeichen |
| `%StrCopy(A, p, n)` | n Zeichen ab Position p (1-basiert) |
| `%StrPos(A, X)` | Position von A in X, 1-basiert; 0 = nicht enthalten |
| `%StrTrim(A)` | Leerraum vorne und hinten entfernen |
| `%Transliterate(A)`, `%Detransliterate(A)` | Kyrillisch ↔ Lateinisch [UNBESTÄTIGT: Tabelle] |

Ob Zahl oder Text verglichen wird, wenn beide Argumente wie Zahlen aussehen, ist [UNBESTÄTIGT].
Vorschlag: numerisch.

## 3. Titelmakros (Auswahl, aus Daten und Hilfe)
Beobachtet sind `%T` und `%Title`, `%A` und `%Artist`, `%AlbumArtist`, `%R`, `%Y`, `%Comment`,
`%FileName` und `%UserTemplate1`, außerdem `%v` für den Rohwert.

`%A`/`%T` sind offenbar Kurzformen von `%Artist`/`%Title`. `%Y` ist das Jahr, `%R` vermutlich das
Genre. Wie sich die Kurz- und Langformen genau zuordnen, und die vollständige Liste: [UNBESTÄTIGT].
Quelle dafür ist die Makroliste im Kontextmenü eines Vorlagenfelds in AIMP (Referenzumgebung).
Sie wird in `skin-templates-makros.md` nachgetragen.

Werte mit mehreren Einträgen trennt `;`. Dafür steht in den Daten `%Replace(…,;, / )`.

## 4. Zeitmakro `%time(Teile;Trenner;Schalter)`
Gilt nur für zeitbasierte Dienste, etwa Wiedergabeposition und Systemzeit. Ohne Vorlage ist die
Ausgabe `HH:MM:SS`.
- **Teile:** Folge aus `D` (Tage), `H` (Stunden), `M` (Minuten), `S` (Sekunden) und `Z`
  (Millisekunden).
- **Trenner:** beliebiger Text zwischen D, H, M und S. Vor den Millisekunden steht immer `.`.
- **Schalter:** `Z` unterdrückt führende Nullen.

Verhalten nach den Beispielen der Hilfe:
- Die größte angeforderte Einheit läuft nicht über: Mit `MS` werden 1:05:21 zu `65:21`.
- Ohne `Z` haben alle Teile zwei Stellen, Millisekunden drei: `00:00:34`, `00:34.307`.
- Mit `Z` fallen führende Teile weg, die 0 sind, und der erste verbliebene Teil hat keine führende
  Null: 34 s → `0:34`, 20:43 → `20:43`, 1:05:21 → `1:05:21`. Mindestens Minuten und Sekunden
  bleiben stehen [UNBESTÄTIGT: genaue Regel für den kleinsten Fall].

## 5. BB-Codes in Textfeldern
Textfelder (Eigenschaft für Text mit Formatierung [UNBESTÄTIGT: welche Elemente]) verstehen:

| Code | Wirkung |
|---|---|
| `[B]…[/B]` | fett |
| `[I]…[/I]` | kursiv |
| `[U]…[/U]` | unterstrichen |
| `[S]…[/S]` | durchgestrichen |
| `[COLOR=#RRGGBB]…[/COLOR]` | Textfarbe |
| `[BACKCOLOR=#RRGGBB]…[/BACKCOLOR]` | Hintergrundfarbe |
| `[URL=Adresse]…[/URL]` | Verweis, öffnet die Adresse |

Groß-/Kleinschreibung der Codes, Verschachtelung und Verhalten bei fehlendem Schluss-Code:
[UNBESTÄTIGT]. Vorschlag: ohne Beachtung der Groß-/Kleinschreibung, verschachtelbar, ein offener
Code gilt bis zum Textende.

## Testfälle
1. Alle 16 Vorlagen der Stichprobe als synthetische Vorlagen mit einem Test-Titel, darunter
   leere und gefüllte Felder (`%IF` greift in beide Zweige).
2. `%time` mit allen Beispielen aus §4 (34 s, 20:43, 1:05:21, 65:21.851) mit und ohne `Z`.
3. Verschachtelung `%Replace(%Up(%IF(%A,«%A»,)),;,%Char(46) )` ergibt den erwarteten Text.
4. BB-Codes: Verschachtelung `[B][I]x[/I][/B]`, Farbe, fehlender Schluss-Code.
5. Fehler: `%IF(` ohne Schluss → Text wörtlich ausgeben, Warnung.
