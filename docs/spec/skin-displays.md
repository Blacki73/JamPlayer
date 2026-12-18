# Spec: Zeit-, Ziffern- und Laufschriftanzeigen

**Zweck:** Wie `TimeDisplay`, `DigitsDisplay` und `RunningLine` ihren Wert zeichnen. Grundlage für
Schritt T2b der Testversion (`docs/PLAN.md`). Ergänzt `skin-text.md` §1.2, das diese Klassen bisher
offen ließ.

**Stand:** 2026-12-18 · Spec-Team · Version 0.1 (Entwurf)

## Quellen
- Öffentliche Hilfe zum Skin-Editor: `controls_time`, `controls_digits`, `controls_runningline`,
  `bindings_digits_example1–5`, `macro_time`.
- Skin-Dateien als Daten: Pandemic (`Time.Skin` 9×182, 13 Einzelbilder untereinander;
  `PlayerMode.Skin` 21×24, 3 nebeneinander; `Infobar.Skin` 340×28, 2 untereinander), Fantasy
  (`Time_Counter.Skin` 91×11, 13 nebeneinander), K-2.
- Beobachtung in der Referenzumgebung, 2026-12-18 (Bilder nur lokal):
  - `PL-`/`PS-` Pandemic und Fantasy;
  - Testskin `JAMTEST-RL` (selbst gebaut) mit 18 Zeitanzeigen (Pins `TrackPosition`,
    `TrackPositionRemaining`, `TrackDuration`, je `Digits` 4–9), 7 Ziffernanzeigen, zwei
    Zeitanzeigen mit `IndentBetweenDigits` ±2 und drei Laufschriften (970, 120, 300 px breit);
    Zustände gestoppt (`PL-RL`) und pausiert bei 0:05 (`PS-RL`);
  - Zeitreihe der Laufschrift beim Abspielen (`RLS`, 220 Bilder in 16 s) und im Pausenzustand (`RLP`).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Ziffernbilder (gemeinsam für `TimeDisplay` und `DigitsDisplay`)
- `Skin` hat 13 Einzelbilder in dieser Reihenfolge (Hilfe): `0 1 2 3 4 5 6 7 8 9 : – Leerzeichen`.
  Index 10 = `:`, 11 = `–`, 12 = Leerzeichen.
- Das Leerzeichen ist ein normales Bild und wird gezeichnet (Pandemic und Fantasy: gedimmte „8“).
- **Zellen:** Die Anzeige hat `Digits` Zellen. Zelle i (ab 0) liegt bei
  x = X + i · (Bildbreite + `IndentBetweenDigits`), y = Y. Vorgabe für `IndentBetweenDigits` ist 0.
  Die Zellen werden von links nach rechts gezeichnet; bei negativem Abstand liegt die rechte Zelle
  über der linken (beobachtet, Abstand −2: 0 Abweichung, umgekehrte Reihenfolge 8,5).
- Ein Bild wird ohne Streckung in Originalgröße gezeichnet, Alpha gemischt wie jede Textur
  (`skin-layout.md` §4.2). Größe und Lage des Elements schneiden nur ab.
- **Text in Zellen:** Der Anzeigetext (§2, §3) wird **rechtsbündig** in die Zellen gesetzt; links
  freie Zellen zeigen das Leerzeichen-Bild (12).
- **Überlauf:** Ist der Text länger als `Digits`, zeigen die Zellen die ersten `Digits − 1`
  Zeichen, die letzte Zelle zeigt `–` (11). Beispiele: `1411` mit 2 Zellen → `1–`; `00:05` mit 4
  Zellen → `00:–`.
- Ein Zeichen, für das kein Einzelbild existiert (Textur mit weniger als 13 Bildern), zeichnet
  nichts [UNBESTÄTIGT].

## 2. `TimeDisplay`
Der Wert ist eine Zeit in Sekunden (Pins aus `skin-data-providers.md` §11); gezeigt werden ganze
Sekunden (abgeschnitten). Formen, mit h = Stunden, m = Minuten, s = Sekunden, je zweistellig:

| Form | Text |
|---|---|
| lang | `hh:mm:ss`, bei negativem Wert `-hh:mm:ss` |
| kurz | `mm:ss` mit m = Gesamtminuten (mindestens zwei Stellen), bei negativem Wert `-mm:ss` |
| kurz ohne Vorzeichen | `mm:ss` |

Gewählt wird die **erste Form, die in `Digits` Zellen passt**; passt keine, gilt die Überlaufregel
(§1) für die kurze Form mit Vorzeichen.

Beobachtet (Pandemic-Ziffern, `_` = Leerzeichen-Bild):

| Wert | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|
| Position 0:05 | `00:–` | `00:05` | `_00:05` | `__00:05` | `00:00:05` | `_00:00:05` |
| Restzeit −1:30 | `-01–` | `01:30` | `-01:30` | `_-01:30` | `__-01:30` | `-00:01:30` |
| Dauer 1:35 | `01:–` | `01:35` | `_01:35` | `__01:35` | `00:01:35` | `_00:01:35` |
| gestoppt (0) | `00:–` | `00:00` | `_00:00` | `__00:00` | `00:00:00` | `_00:00:00` |

- Die Restzeit hat bei 0 kein Vorzeichen (`skin-data-providers.md` §11).
- Minuten ab 100 in der kurzen Form (`100:00`, Hilfe: 6 Zellen „000:00“) [UNBESTÄTIGT, nicht
  beobachtet].
- `Flashing` (Blinken, z. B. Schlaftimer): offen.

## 3. `DigitsDisplay`
- Der Wert wird als **ganze Zahl** gezeigt (Hilfe: „ohne Formatierung“): Zahlen werden
  abgeschnitten, Wahrheitswerte als 1/0, Prozentwerte als Zahl ohne `%`. Beobachtet: `BitRate` →
  `1411`; `SampleRate` mit 3 Zellen → `_44` (nicht der Pin-Text `044`); `prvVolume.Progress`
  (80,00 %) mit 3 Zellen → `_80`; `State` 2 mit 3 Zellen → `__2`.
- Gestoppt: `BitRate` und `SampleRate` sind 0 → `___0`.
- **Zustandsbilder:** Mit `Digits = 1` ist das gezeigte Einzelbild gleich dem Wert (0–9). So
  zeigen Skins Zustände mit Texturen aus wenigen Bildern: Pandemic `PlayerMode` (3 Bilder, `State`
  0/1/2; beobachtet Bild 0 gestoppt, Bild 2 pausiert), Fantasy-Anzeigen für Zufall, Wiederholung,
  Stumm (2–3 Bilder), K-2 Animationen (`value mod 5`). Ohne Bindung ist der Wert 0 → Bild 0.

## 4. `RunningLine` (Laufschrift)
### 4.1 Inhalt
- Die Laufschrift zeigt den **Laufschrifttext des Players**, nicht einen gebundenen Wert:
  `Bindings` und eine Eigenschaft `Template` werden nicht verwendet (beobachtet: `Template="T=%T"`
  mit Bindung an `prvPlayingFileInfo.FileInfo` zeigt denselben Text wie die Laufschrift ohne
  Bindung). Die Hilfe nennt für die Klasse nur `Font` und `Skin`.
- Vorgabevorlage (beobachtet, frisches Profil, im Profil nicht gespeichert):
  `.:: %Duration :: %IF(%Artist,%Artist - %Title,%Title) :: %FileFormat :: %SampleRate, %BitRate, %FileSize ::.`
  → `.:: 1:35 :: Jam Test Band - Morning Light :: WAV :: 44 kHz, 1411 kbps, 15.98 MB ::.`
  Der Teil `%IF(…)` ist für Dateien ohne Interpret [UNBESTÄTIGT]; Werteformate nach
  `skin-templates.md` §3.
- Gestoppt: leer, auch mit geladener Playlist; nur `Skin` wird gezeichnet.
- Schrift: `Font` wie bei `TextDisplay` (`skin-text.md`); senkrecht mittig [UNBESTÄTIGT].

### 4.2 Zeichnen
- `Skin`: Einzelbild 0 unter dem Text. Mit `CoverFrame="1"` wird Einzelbild 1 **über** den Text
  gezeichnet (Pandemic: Ausblendverlauf am rechten Rand), sonst nur Bild 0.
- Text auf die Fläche des Elements beschnitten.

### 4.3 Bewegung (beobachtet, Zeitreihe)
Zeiten ab Beginn der Wiedergabe; x relativ zur linken Kante des Elements; tw = Breite des Texts.
1. **Hereingleiten:** Beim Start eines Titels steht der Text links außerhalb und gleitet nach
   **rechts** in die Fläche, mit etwa 100 px/s (2 px je 20 ms [UNBESTÄTIGT: Takt]), bis der
   Textanfang an der Ruhelage liegt. Ruhelage: erstes gezeichnetes Pixel bei x ≈ 7 (Ursache, etwa ein
   führender Abstand, [UNBESTÄTIGT]). Dauer für tw ≈ 400: etwa 4 s.
2. **Halt:** etwa 1 s in der Ruhelage [UNBESTÄTIGT: genaue Dauer 1,0–1,4 s].
3. **Lauf:** danach Endlosband nach **links** mit etwa 50 px/s (1 px je 20 ms [UNBESTÄTIGT]).
   Der Text wiederholt sich mit dem Abstand P:
   - P = tw + 64 px, wenn das Element schmaler als der Text ist (beobachtet bei 120 und 300 px
     Breite: P = 462 bei tw = 398);
   - bei breiten Elementen (970 px) kommt die nächste Kopie erst am rechten Rand herein, P ≈ Breite
     + 26 [UNBESTÄTIGT als Regel; Vorschlag P = max(tw + 64, Breite + 26)].
- Alle Laufschriften eines Formulars laufen im Gleichtakt (gleiche Phase bei 120 und 300 px).
- **Pause:** Die Laufschrift läuft weiter (beobachtet, `RLP`).
- Beim Titelwechsel beginnt die Bewegung neu mit Schritt 1 [UNBESTÄTIGT].

## 5. Bildvergleich
- `TimeDisplay` und `DigitsDisplay` werden nach Umsetzung nicht mehr maskiert (`PS-`, `PL-`,
  `JAMTEST-RL`).
- `RunningLine` bleibt wegen der Bewegung maskiert; geprüft werden Inhalt (Textvergleich) und ein
  Einzelbild mit fest vorgegebener Phase in Tests.

## 6. Testfälle (synthetisch)
1. Zeitanzeige mit 13 Einzelbildern verschiedener Farbe, `Digits` 4–9, Werte 5, −90, 95 und 0:
   Zellenfolge wie Tabelle §2.
2. Ziffernanzeige: 1411 mit 2, 4, 6 Zellen → `1–`, `1411`, `__1411`; Abtastrate 44 mit 3 → `_44`.
3. `IndentBetweenDigits` 2 und −2: Lage der Zellen, Überdeckung von links nach rechts.
4. `Digits = 1`, Textur mit 3 Bildern, Wert 0/1/2 → Bild 0/1/2.
5. Laufschrift: Text der Vorgabevorlage bei Pause bei 0:05; gestoppt leer; Lage nach Zeit t im
   Modell §4.3 (Hereingleiten, Halt, Lauf, Wiederholabstand).
