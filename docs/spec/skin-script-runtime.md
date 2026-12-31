# Spec: Laufzeitumgebung der Skin-Skripte

**Zweck:** Was ein Skin-Skript (Format: `skin-script.md`) zur Laufzeit vorfindet: Einstiegspunkte,
globale Funktionen, Objekte und ihre Methoden. Grundlage für den Interpreter in `jam-skin-engine`.

**Stand:** 2026-12-18 · Spec-Team · Version 0.5 (API-Umfang aus der Hilfe; v0.5: §2.2 Aufrufzeitpunkte im Betrieb; v0.4: Namensauflösung; v0.2: §2.1 Aufrufzeitpunkte
beobachtet; v0.3: `State` ohne Rückwirkung; Verhalten sonst [UNBESTÄTIGT])

## Quellen
- Hilfe des AIMP Skin Editors 5.40 (mitgelieferte HTML-Hilfe, öffentliche Dokumentation,
  PROCESS.md Regel 4), gelesen am 2026-12-12 in der Referenzumgebung. Benutzte Seiten:
  - `Scripts`
  - `TComponent`
  - `ScriptableOperatorCounter`, `ScriptableOperatorCounter_GlobalFuncs`
  - `TASEScriptableEventHandler`, `ScriptableVisualizationHandler`
  - `TASEBindings`, `TASEBindingLink`
  - `scripts_funcs_strs`, `_conv`, `_math`, `_date`, `_colors`, `_resources`
  - `script_how_to_*`

  Inhalt sinngemäß wiedergegeben. Funktionsnamen und Signaturen sind als Schnittstellenangaben
  übernommen.
- Signaturen der `Execute`-Routinen aus der Datenanalyse (`skin-script.md`, Tabelle der
  Einstiegspunkte).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Sprache
Laut Hilfe eine Pascal-artige Sprache. Die Syntax ist durch den Syntaxbaum in `skin-script.md`
festgelegt.

Für die Auswertung gilt die Semantik von Object Pascal:
- Zeichenketten sind 1-basiert.
- `div` und `mod` sind ganzzahlig, `/` liefert eine Gleitkommazahl.
- `and`, `or`, `xor` und `not` wirken logisch auf Bool-Werte und bitweise auf Ganzzahlen.
- Groß-/Kleinschreibung von Bezeichnern ist egal.

Werte sind dynamisch typisiert (`Variant`). Mögliche Werte: Ganzzahl (64 Bit), Gleitkommazahl
(Double), Zeichenkette, Bool, `nil` und Objektverweis. `TDateTime` ist eine Gleitkommazahl:
Tage seit dem 30.12.1899, der Bruchteil ist die Uhrzeit (öffentliche Delphi-Konvention).

## 2. Einstiegspunkte
Jedes Skript enthält eine Routine `Execute`. Ihre Signatur hängt davon ab, wer das Skript aufruft:

| Aufrufer | Signatur | Bedeutung |
|---|---|---|
| Provider `ScriptableEventHandler`, Ereignisse von Steuerelementen | `procedure Execute(Sender, Arguments: TComponent)` | `Sender` = auslösendes Objekt oder `nil` (Aufruf aus einem anderen Skript); `Arguments` = Zusatzdaten oder `nil` |
| Provider `ScriptableOperatorCounter` | `procedure Execute(var State: Integer)` | Eigene Logik eines Zählers/Verknüpfers. Ergebnis über `State` [UNBESTÄTIGT: Eingangswert] |
| Provider `ScriptableVisualizationHandler` | `procedure Execute(Data: TVisualizationData)` | Wird mit Visualisierungsdaten von `prvVisual` aufgerufen |
| weitere (Daten) | `Execute(EventData: TComponent)`, `Execute(var ALayout: Integer)` | [UNBESTÄTIGT: Aufrufer] |

`ScriptableOperatorCounter` ist eine Variante des Providers `LogicalOperatorCounter`. Ihr Ergebnis
berechnet nicht eine feste Verknüpfung, sondern das Skript.

### 2.1 Aufrufzeitpunkte im Ruhezustand (v0.2, beobachtet)
Beobachtet mit eigenen Testskins `JAMTEST-SC` und `JAMTEST-SC2` (selbst geschriebene Skripte nach
`skin-script.md`, die bei jedem Aufruf Text an eine Textanzeige anhängen; AIMP 5.40, frisches
Profil, Foto direkt nach dem Start):
- **Formularskript:** Eine Skriptressource mit dem Namen eines Formulars (z. B. `AIMPMainForm`)
  mit `procedure Execute(EventData: TComponent)` wird beim Laden **genau einmal** aufgerufen.
  `EventData` ist das Formular selbst (`EventData.Get('Name')` = `AIMPMainForm`). Beobachtet nur
  für das Hauptformular [UNBESTÄTIGT für andere Formulare und spätere Ereignisse].
- **Hauptblock** (`begin … end` auf Programmebene) wird nie ausgeführt (beobachtet:
  `ScriptableOperatorCounter`).
- **`ScriptableOperatorCounter`:** `Execute(var State)` läuft, wenn sich `Position` ändert, mit
  der neuen Position als `State`. Beim Laden ohne Änderung läuft es nicht, auch nicht mit
  `PositionDefault` ≠ 0.
- **Binding an `Position`:** Beim Start nimmt die Position zuerst 0 an und dann den Wert der
  Quelle. Jeder Wechsel löst einen Aufruf aus, gleiche Werte nicht. Beobachtet:
  - Quelle 1, keine Vorgabe: ein Aufruf mit 1.
  - Quelle 0: kein Aufruf. Das gilt auch für `AIMPMainForm.NightMode`, das im Ruhezustand 0
    ist.
  - `PositionDefault` 3, Quelle 3: zwei Aufrufe, mit 0 und dann mit 3.
- **`ScriptableEventHandler`:** läuft nur bei einem Ereignis bzw. bei `Execute`, nicht beim Laden.
- **`State` im Skript ändern** (`JAMTEST-SC3`, v0.3): `State := 2` im Skript eines über Binding
  auf 1 gesetzten Zählers führt zu keinem weiteren Aufruf. JamPlayer schreibt `State` daher
  **nicht** zurück; die Position bleibt der Quellwert [UNBESTÄTIGT: Wert der Position danach].
- **Namensauflösung (v0.4, beobachtet):** Haben ein Element und ein Provider denselben Namen,
  liefern `FindObject` **und** die Binding-Quelle (`Source=`) das **Element**. Beobachtet in
  `JAMTEST-SC2`: Textanzeige `K1` und Zähler `K1`. `FindObject('K1').Set('Template', …)` ändert
  die Anzeige; eine Anzeige mit `Source="K1" SourcePin="Position"` bleibt leer, weil das
  Element keinen Pin `Position` hat.
- Einzelne Providernamen werden in AIMP nicht aufgelöst: `N1` und `N2` (`JAMTEST-SC7`; `A2`,
  `B2`, `C9`, `D2`, `M2`, `Zz`, `Cx`, `Ca2` funktionieren). Vermutlich sind es interne Namen
  [UNBESTÄTIGT]. JamPlayer bildet das nicht nach.
- Folge für M5 im Ruhezustand: `ThemeSettingLayout`, `ThemeSwitcher` (Quelle 0) und
  `TabPosition` laufen beim Start nicht. `ClassicViewScriptsMLUndockHelper` läuft, falls `ml`
  angedockt ist, mit 1 und hat dann keine Wirkung.

### 2.2 Aufrufzeitpunkte im Betrieb (v0.5; Grundlage Testversion T6)
Quelle: öffentliche Hilfe (`controls_*` Ereignisse, `controls_animator`,
`bindings_animator_example1/2`, `LogicalOperatorTimer`, `LogicalOperatorDelayer`,
`TASEScriptableEventHandler`, `editor_prv_scriptableeventhandler`). Nicht in AIMP beobachtet,
soweit nicht anders vermerkt.
- **Ereignisse der Steuerelemente:** `OnClick`, `OnMouseEnter`, `OnMouseLeave`, `OnMouseDown`,
  `OnMouseMove`, `OnMouseUp`, `OnResize`. Wert ist der Name eines `ScriptableEventHandler`; er
  läuft mit `Sender` = Element.
  - `OnMouseEnter`/`OnMouseLeave` beim Wechsel des getroffenen Elements (`ui-behaviour.md` §2.1),
    ohne `Arguments` [UNBESTÄTIGT].
  - `OnMouseDown`/`OnMouseUp`/`OnMouseMove` mit `X`, `Y` (relativ zum Element) und bei Down/Up
    `Button` (siehe unten). Bei eingefangener Maus erhält das gedrückte Element Move und Up
    [UNBESTÄTIGT].
  - `OnClick` beim Loslassen über dem Element, vor der Aktion (Antwort 130 (i)).
  - `OnResize` nach jeder Größenänderung des Elements, nicht beim ersten Layout [UNBESTÄTIGT].
- **Aufruf aus einem Skript:** `FindObject('Name').Execute` ruft einen Handler mit `Sender` und
  `Arguments` = `nil`.
- **`LogicalOperatorTimer`:** ruft die an `Action` gebundene Aktion alle `Interval` ms, solange
  `Accessibility` ≠ 0 (Vorgabe: an). `Action` als Datenquelle schaltet den Timer um; `Data` =
  läuft. Skripte lesen/setzen `Enabled` und `Interval`. Erster Aufruf nach einem Intervall
  [UNBESTÄTIGT].
- **`LogicalOperatorDelayer`:** `Result` = `Value1`, die Änderungsmeldung kommt `Interval` ms
  später; nur ganze Zahlen und Wahrheitswerte. Ändert sich `Value1` vorher erneut, gilt der
  letzte Wert, gemeldet `Interval` ms nach der letzten Änderung [UNBESTÄTIGT].
- **`Animator`** (beobachtet mit Testskin `JAMTEST-AN`, Zeitreihe `ANS`, 60 Bilder in 2,5 s):
  zeigt die Einzelbilder von `Skin` nacheinander, ein Wechsel je `AnimationInterval` ms, am Ende
  wieder von vorn (Hilfe). Beobachtet:
  - `AnimationInterval` 500: Bildwechsel alle 0,5 s vorwärts; die Animation läuft ab dem Laden.
  - **Ohne `AnimationInterval`:** keine Animation, Bild 0 bleibt stehen.
  - `AnimationReserved` = 1 (Hilfe: umgekehrte Reihenfolge): **keine Wirkung** beobachtet; der
    Animator lief vorwärts im Gleichtakt mit dem ersten. JamPlayer wertet die Eigenschaft nicht
    aus [UNBESTÄTIGT: anderer Wert wie `True` nicht geprüft].
  - `Accessibility` 0 (gebunden an `State = 1`, gestoppt): Bild 0 bleibt stehen. Ob ein
    angehaltener Animator auf seinem Bild stehen bleibt oder auf 0 zurückgeht [UNBESTÄTIGT].
  - Animatoren mit gleichem Intervall laufen im Gleichtakt (gemeinsamer Zeittakt).
  - Pin `AnimationFrameIndex` liefert das aktuelle Bild (K-2 bindet daran `DigitsDisplay`s mit
    `value mod 5`). In Bildvergleichen bleibt `Animator` maskiert.
- **Aktualisierungstakt:** Werte aus Providern werden bei Änderung gemeldet; Bindungen,
  Ausdrücke und Skripte laufen danach in Quellreihenfolge. Timer, Verzögerer, Animator und
  Laufschrift (`skin-displays.md` §4.3) laufen auf einem gemeinsamen Zeittakt der Oberfläche.

**Argumente bei Mausereignissen** (`MouseDown`/`MouseUp`), abzufragen mit `Arguments.Get(…)`:
- `X`, `Y`: Mausposition relativ zum Element
- `Button`: gedrückte Taste, `'mbLeft'` oder `'mbRight'`

## 3. Objekte
### 3.1 `TComponent` (jedes Skin-Element, jeder Provider, jede Ressource)
| Methode | Signatur | Verhalten |
|---|---|---|
| `Get` | `function Get(const PropertyName: string): Variant` | Wert einer Eigenschaft. Zahl oder Text, je nach Typ der Eigenschaft. Punktnamen wie in `skin-object-model.md` §4 [UNBESTÄTIGT] |
| `Set` | `procedure Set(const PropertyName: string; const Value: Variant)` | Eigenschaft setzen |
| `BeginUpdate`/`EndUpdate` | `procedure BeginUpdate; procedure EndUpdate` | Neuberechnung und Benachrichtigungen bis `EndUpdate` aufschieben, verschachtelbar [UNBESTÄTIGT] |
| `Execute` | `procedure Execute` | Nur für Aktionen (`ac…`) und `ScriptableEventHandler`: Aktion ausführen bzw. Handler aufrufen. Im Handler ist dann `Sender = nil` |

Die Eigenschaft `Bindings` liefert ein `TASEBindings` (§3.2). Die Hilfe schreibt dafür die
Typumwandlung `TASEBindings(Obj.Get('Bindings'))`. Ein Interpreter muss die Form
`Typname(Ausdruck)` als Umwandlung ohne Wirkung zulassen.

### 3.2 `TASEBindings`
Verwaltet die Binding-Verknüpfungen eines Objekts (`skin-object-model.md` §6). Methoden, außer denen
von `TComponent`:

| Methode | Signatur |
|---|---|
| `ExecuteAction` | `procedure ExecuteAction(const PinName: string)`: führt die Aktion aus, die mit diesem Eingang verbunden ist |
| `LinkAdd` | `function LinkAdd(const PinName: string): TASEBindingLink`: liefert die Verknüpfung des Eingangs und legt sie bei Bedarf an |
| `LinkFind` | `function LinkFind(const PinName: string): TASEBindingLink`: liefert `nil`, wenn keine existiert |
| `LinkDelete` | `procedure LinkDelete(const PinName: string)` |
| `GetDataAsBoolean`/`…Integer`/`…Text` | `function …(const PinName: string): Variant`: aktueller Wert des Eingangs |
| `Free` | `procedure Free`: gibt ein selbst erzeugtes Objekt frei |

`TASEBindings.Create` erzeugt einen freistehenden Verknüpfungssatz. In den Beispielen der Hilfe hat
`LinkAdd` dort drei Argumente: Quelle, Quell-Pin, Name des Eingangs [UNBESTÄTIGT: zweite Überladung].

### 3.3 `TASEBindingLink`
Eigenschaften, gelesen und gesetzt über `Get`/`Set`, alle Zeichenketten: `Source`, `SourcePin`,
`TargetPin`, `Expression`, `TextFormat`. Die Bedeutung ist die der gleichnamigen Attribute in
`skin-object-model.md` §6.

### 3.4 `TVisualizationData`
- `Spectrum[Kanal, i]`: Kanal 0 = links, 1 = rechts, 2 = beide; i = 0…255 von 20 Hz bis 20 kHz
  (Verteilung [UNBESTÄTIGT], vermutlich logarithmisch); Wert normal 0.0…1.0, darf bei lauten
  Signalen darüber liegen.
- `Waveform[Kanal, i]`: Kanal 0/1, i = 0…511; Wert normal −1.0…1.0, darf darüber hinausgehen.

Der Interpreter muss deshalb indizierte Eigenschaften mit zwei Indizes unterstützen.

## 4. Globale Funktionen
### 4.1 Skin und Objekte
| Name | Signatur | Verhalten |
|---|---|---|
| `FindObject` | `function FindObject(const Name: string): TComponent` | Skin-Element, Provider oder Aktion nach Namen; `nil`, wenn nicht gefunden |
| `Self` | `function Self: TComponent` | Besitzer des Skripts |
| `ApplySkin` | `function ApplySkin(const SkinName: string): Boolean` | Installierten Skin anwenden; `''` = Standard-Skin |
| `OutputDebugString` | `procedure OutputDebugString(const Message: string)` | Debug-Ausgabe; JamPlayer: Protokoll und Debug-Fenster des Skin-Editors |
| `ConfigGet`/`ConfigSet` | `function ConfigGet(Key: string; DefaultValue: Variant): Variant`; `procedure ConfigSet(Key: string; Value: Variant)` | Wert in der eigenen Konfigurationsdatei des Skins dauerhaft speichern |
| `IsFadingEnabled` | `function IsFadingEnabled: Variant` | 0, wenn UI-Animationen in den Einstellungen aus sind |
| `BindingsGetDataAs{Boolean,Integer,Text}` | `(Source, Pin: string): Variant` | Wert eines Provider-Ausgangs ohne eigenes Objekt |
| `…2` | `(Source, Pin, Expression: string): Variant` | dazu `Expression` |
| `…3` | `(Source, Pin, Expression, TextFormat: string): Variant` | dazu `TextFormat` |

Die `BindingsGetDataAs…`-Funktionen wirken laut Hilfe wie diese Folge: freistehenden
Verknüpfungssatz erzeugen, Verknüpfung anlegen, gegebenenfalls Expression und TextFormat setzen,
Wert lesen, Satz freigeben.

### 4.2 Ressourcen
| Name | Signatur | Verhalten |
|---|---|---|
| `FindResource` | `function FindResource(const Name: string): TComponent` | Ressource aus dem Repository (z. B. `Skin.Color.…`, `Skin.Font.…`); `nil`, wenn nicht gefunden. Eigenschaften z. B. `Color` |
| `BeginUpdateResources`/`EndUpdateResources` | `procedure …` | Änderungen an Ressourcen bündeln |
| `ExecuteColorPicker` | `function ExecuteColorPicker(const ColorResource: TComponent): Boolean` | Farbwahldialog für eine Farbressource; True = übernommen |
| `ExecuteFontPicker` | `function ExecuteFontPicker(const FontResource: TComponent): Boolean` | Schriftdialog (Name, Stil, Größe, Farbe) für eine Schriftressource |

### 4.3 Zeichenketten (1-basiert)
`Length(s): Integer` · `SetLength(var S; Count)` · `Copy(s; from, count): String` ·
`Pos(substr, s): Integer` (0 = nicht gefunden) · `Delete(var s; from, count)` ·
`Insert(s; var s2; pos)` · `Uppercase(s)` · `Lowercase(s)` · `CompareText(S1, S2)` (Vergleich
ohne Groß-/Kleinschreibung; die Hilfe nennt `String` als Ergebnistyp, nach Delphi-Konvention
Integer < 0 / 0 / > 0 [UNBESTÄTIGT]) · `Chr(i): Char` · `Ord(ch): Integer` · `Trim(S)`.

### 4.4 Umwandlung und Formatierung
`IntToStr` · `FloatToStr` · `BoolToStr` · `VarToStr` · `StrToInt` · `StrToInt64` · `StrToFloat` ·
`StrToBool` · `ValidInt(s): Boolean` · `ValidFloat(s): Boolean` ·
`Format(Fmt; Args: array of Variant)` · `FormatFloat(Fmt; Value)` · `FormatMaskText(Mask, Value)` ·
`URLEscape(S)` (Prozentkodierung reservierter URL-Zeichen).

Für `Format`, `FormatFloat`, `FormatMaskText` und `FormatDateTime` gelten die öffentlich
dokumentierten Delphi-Formatbeschreiber. Zahlenformat und Datumsformat sind kulturunabhängig
[UNBESTÄTIGT: Dezimaltrennzeichen bei `FloatToStr`]. Array-Literale `[a, b]` muss der Interpreter
für `Format` unterstützen.

### 4.5 Mathematik
`Abs` · `Inc(var I; N = 1)` · `Dec(var I; N = 1)` · `Round` (Delphi: kaufmännisch zur geraden Zahl
bei .5 [UNBESTÄTIGT]) · `Trunc` · `Int` · `Frac` · `Sqr` · `Sqrt` · `Power(Basis, Exponent)` ·
`Min(V1, V2)` · `Max(V1, V2)` · `Sin` · `Cos` · `Tan` · `ArcTan` · `Exp` · `Ln` · `Log10` · `Pi` ·
`Randomize` · `Random` (0 ≤ x < 1).

### 4.6 Datum und Zeit
`Date` · `Time` · `Now` · `DecodeDate(D; var Y, M, T)` · `DecodeTime(D; var H, Min, S, MS)` ·
`EncodeDate(Y, M, T)` · `EncodeTime(H, Min, S, MS)` · `DateTimeToStr` · `DateToStr` · `TimeToStr` ·
`StrToDate` · `StrToDateTime` · `StrToTime` (nach Systemformat) · `FormatDateTime(Fmt, D)` ·
`DayOfWeek(D)` (Delphi: 1 = Sonntag [UNBESTÄTIGT]) · `DaysInMonth(Y, M)` · `IsLeapYear(Y)`.

### 4.7 Farben
Eine Farbe ist ein 32-Bit-Wert `0xAARRGGBB` (`$FFFF0000` = deckendes Rot, wie in den
Hilfebeispielen).
- `ARGBToColor(A, R, G, B)`, `ColorToARGB(C; var A, R, G, B)`
- `ColorToHSL(C; var H, S, L)` und `ColorToHSLA(…; var Alpha)`: H, S, L jeweils 0.0…1.0
- `HSLToColor(H, S, L)`, `HSLToColorA(…, Alpha)`
- `ColorToHSV(C; var H, S, V)` und `ColorToHSVA`: **H 0…359**, S und V 0.0…1.0
- `HSVToColor`, `HSVToColorA`
- `ColorToString(C)` im Format `AARRGGBB` (Hex, 8 Zeichen, Großschreibung [UNBESTÄTIGT])
- `StringToColor(S)`

## 5. Fehlerverhalten [UNBESTÄTIGT]
Vorgabe für JamPlayer, bis es am Original beobachtet ist:
- **Ausnahme (2026-12-31, skin-kompatibilitaet.md §4, [UNBESTÄTIGT]):** Methodenaufrufe an `nil`
  (`Set`, `Execute`, `Dock` …) tun nichts, `Get` an `nil` liefert `nil`; das Skript läuft weiter,
  Meldung nur mit `JAMPLAYER_DEBUG=1`. Grund: mitgelieferte Skins (Charm, M5) rufen `Set` an
  nicht vorhandenen Elementen, die Referenz zeigt keinen Fehler.
- Ein Laufzeitfehler (unbekannter Bezeichner, Methode an `nil`, Typfehler) bricht nur den
  aktuellen Aufruf ab.
- Er wird protokolliert; im Skin-Editor erscheint er im Debug-Fenster.
- Der Skin läuft weiter.
- `finally`-Teile werden dabei ausgeführt.

## Offene Punkte
1. Aufrufzeitpunkte nach Benutzerereignissen (Ereignisliste je Steuerelement); Ruhezustand: §2.1.
2. Eingangswert von `State` bei `ScriptableOperatorCounter`.
3. Aufrufer von `Execute(EventData)` und `Execute(var ALayout)`.
4. Zweite Überladung von `LinkAdd`, Verschachtelung von `BeginUpdate`.
5. Ort und Format der Skin-Konfigurationsdatei für `ConfigGet`/`ConfigSet` (JamPlayer: eigene
   Datei je Skin unter `$XDG_CONFIG_HOME/jamplayer/skins/<Skin>.ini`, Format frei).

## Testfälle
1. Jede Funktion aus §4.3–4.7 mit Grenzfällen, darunter:
   - `Copy('abc', 2, 5)` = `'bc'`
   - `Pos('x', 'abc')` = 0
   - `HSVToColor(0, 1, 1)` = `$FFFF0000`
   - `ColorToString($FF102030)` = `'FF102030'`
2. `FindObject` mit unbekanntem Namen → `nil`; `Obj.Get` an `nil` → Laufzeitfehler, Skin läuft
   weiter.
3. Ereignisskript mit `Arguments.Get('X')` und `Arguments.Get('Button')`.
4. `TVisualizationData` mit synthetischen Daten: Summe über `Spectrum[0, i]`.
5. `BindingsGetDataAsText2` gegen einen Test-Provider mit `Expression`.
