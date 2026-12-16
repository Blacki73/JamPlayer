# Bekannte Fehler

Regeln: siehe AGENT.md, Abschnitt „Umgang mit bekannten Fehlern“.
Unbestätigte Vermutungen werden mit **[UNBESTÄTIGT]** markiert.
Ein Eintrag wird erst entfernt, wenn die Behebung überprüft wurde.

Vorlage:

```
## BUG-NNN: Kurztitel
- Status: offen | in Arbeit | behoben (verifiziert am JJJJ-MM-TT)
- Komponente(n):
- Symptom:
- Ursache:
- Lösung:
- Tests:
```

---

## BUG-001: Kanaleinstellungen und Lautsprecherreihenfolge gehen nach einem Sprung verloren
- Status: behoben (verifiziert am 2026-12-11; beide Tests schlagen ohne Korrektur fehl)
- Komponente(n): crates/jam-audio/src/player.rs (`Engine::seek`), seit Commit c93d25f (Phase 2 E)
- Symptom: Nach Sprung (oder nach Änderung von ReplayGain/Tempo/Kanaleinstellungen, die intern
  einen Sprung auslösen) wirken „Mono“ und „L/R tauschen“ nicht mehr; auf 5.1/7.1-Geräten
  stimmt die Kanalreihenfolge nicht (WAVE statt ALSA).
  Außerdem wirkte eine Änderung der Kanaleinstellungen während der Wiedergabe erst nach dem
  bereits gepufferten Audio (bis 1 s), statt sofort.
- Ursache: `seek()` legt den Wandler mit `Converter::new` (Standardbelegung, Standardeinstellungen)
  an statt mit Quell-/Ausgabebelegung und Kanaleinstellungen. Die Ersetzung in Schritt E hatte die
  Stelle wegen anderer Zeilenreihenfolge nicht getroffen (Skript ohne Prüfung).
  Ebenso fehlte der Vergleich der Kanaleinstellungen in `Command::SetPlayback` (gleiche Ursache:
  ungeprüfte Ersetzung nach Umformatierung).
- Lösung: gemeinsamer Konstruktor `converter_for` auch in `seek()`; Kanaleinstellungen lösen wie
  ReplayGain/Tempo eine Neuberechnung ab der hörbaren Position aus. Alle übrigen Ersetzungen aus
  Schritt E wurden einzeln geprüft (vorhanden).
- Tests: `channel_settings_survive_seek`, `channel_change_applies_immediately`
  (jam-audio/tests/engine.rs).

## BUG-002: Nachträglich eingereihter Titel wird nicht gespielt, Wiedergabe hängt
- Status: behoben (verifiziert am 2026-12-11; Test ohne Korrektur rot)
- Komponente(n): crates/jam-audio/src/player.rs (`Command::Enqueue`), seit Phase 1
- Symptom: Wird ein Titel eingereiht, nachdem der Decoder den letzten Titel schon fertig gelesen
  hat (z. B. kurze Titel unter 1 s Puffer), startet er nie; `QueueFinished` kommt nicht, die
  Wiedergabe bleibt stehen.
- Ursache: `fill()` dekodiert nur einen bereits geöffneten Titel; die Warteschlange wird nur beim
  Titelende (`advance`) gelesen. Ist der Decoder schon fertig, fragt niemand mehr nach.
- Lösung: `resume_queue()` nach `Enqueue`/`SetQueue`: aktiv, nicht gestoppt, kein Decoder →
  sofort `advance()` (lückenloser Anschluss an das bereits Gepufferte).
- Tests: `late_enqueue_after_decoder_finished_still_plays` (jam-audio/tests/engine.rs).

## BUG-003: skin-render braucht für manche Skins Minuten
- Status: behoben (verifiziert am 2026-12-12: WMP11, WMP12BetaX, M5 und WMP11Beta je ≤ 1 s statt > 150 s)
- Komponente(n): crates/jam-skin-engine (Formular laden), seit Phase 5 Schritt 2f/2g
- Symptom: `skin-render` für WMP11, WMP12BetaX und M5 bricht nach 400 s nicht ab. WMP11 braucht
  allein über 150 s und läuft dabei voll auf der CPU. WMP11Beta braucht 228 s. Andere Skins
  brauchen unter 30 s. Vor Schritt 2f lag WMP11 im Bereich von Sekunden.
- Ursache (gemessen an einem synthetischen Skin, Schritt 2h): Nicht das wiederholte Laden je
  Binding, sondern die Rekursion. Für §7.9 lädt `Form::load_foreign` jedes andere Formular mit
  `Form::load_with`, und dieses sucht seine eigenen fremden Quellen wieder in allen übrigen
  Formularen. Der Zyklenschutz (`visited`) sperrt nur die Formulare auf dem aktuellen Pfad. Die
  Zahl der Ladevorgänge wächst deshalb etwa wie (n−1)! mit der Zahl n der Formulare, die
  gegenseitig Quellen brauchen. Messung (n Formulare, je 5 Quellen in jedem anderen Formular und
  eine Quelle, die es nirgends gibt; Debug-Build): n = 4: 16 Ladevorgänge, 19 ms; n = 5: 65,
  99 ms; n = 6: 326, 0,64 s. n = 8 lief nach 60 s noch.
- Lösung: Ein Ladekontext (`LoadCtx`) gilt für den ganzen `Form::load`. Er speichert den
  Ruhezustand jedes für §7.9 berechneten Formulars (benannte Objekte, Sichtbarkeit, Warnungen)
  und lädt jedes Formular höchstens einmal; auch nicht ladbare Formulare werden vermerkt.
  `Form::documents_loaded()` zählt die gelesenen Layout-Dokumente. Danach: n = 8 lädt
  8 Dokumente, Test in 0,17 s (Debug). Folge: Rückfrage 57 (d).
- Tests: `bug003_foreign_forms_loaded_once` (jam-skin-engine/tests/layout_v10.rs): 8 Formulare
  mit je 20 Quellen in jedem anderen Formular; erwartet genau 8 geladene Dokumente, alle
  140 fremden Objekte gefunden, Laufzeit unter 5 s.

## BUG-004: Leere Textur mit 2 Einzelbildern zeichnet fremde Pixel
- Status: offen (synthetisch nicht reproduzierbar, Rückfrage 62 b)
- Komponente(n): crates/jam-skin-engine (Textur zeichnen), seit Phase 5 Schritt 3 sichtbar
- Symptom: WMP8, `TextDisplay27` (120,15,120,20). Bei x 117…128 erscheint ein abgeschnittenes
  Stück des Symbols des links daneben liegenden Knopfs `MenuBtn`. In AIMP ist dort nur der
  Hintergrund zu sehen. Das Stück erscheint auch mit `--no-text`. Im Hauptvergleich war es
  verdeckt, weil die Textmaske das Rechteck abdeckt; erst die Textprüfung (Hintergrund aus
  `--no-text`) zeigte es.
- Daten: `TextDisplay27.Skin` ist ein ACLIMG32-Bild 0×0 (Chunk `bits` mit Breite 0, Höhe 0)
  mit `fram` = 2. Nach skin-image-formats.md ist es leer und transparent; es darf nichts zeichnen.
- Vermutung [UNBESTÄTIGT]: Das „Glas“-Bild 2 (skin-text.md §6) wird aus einem leeren Bild mit
  einer Höhe ≤ 0 berechnet, oder ein Zeichenpuffer wird nicht geleert.
- Untersuchung (Phase 5 Schritt 3c, Implementierungs-Team): synthetisch nicht reproduzierbar.
  - Nachbau: ACLIMG32 0×0 (`bits` 0×0, `layt` n = 2, `fram` mit 2 Werten) als `Skin` einer
    `TextDisplay` (120,15,120,20), links daneben ein Knopf `MenuBtn` (100,15,20,20) mit
    Symbol, Formular auf Farbe. Bild mit und ohne `Skin` an der TextDisplay ist pixelgleich;
    keine Warnung. Das Bild wird gelesen (0×0, n = 2), Einzelbild 0 und das Glas-Einzelbild 1
    sind leere Rechtecke, `draw_image`/`draw_nine_slice`/`draw_tile_areas` kehren bei leerer
    Quelle sofort zurück; `uniform_color` liefert bei leerer Quelle keine Farbe. Kein
    Zwischenpuffer: Texturen werden direkt ins Ziel gezeichnet.
  - Jede Textur wird auf das Rechteck ihres Elements beschnitten. Die Pixel bei x 117…119
    liegen links von der TextDisplay (ab x 120) und können daher nicht von ihrer Textur
    stammen. Sie gehören zum Rechteck von `MenuBtn` oder eines anderen Elements. Vermutung:
    Der Knopf ist bei uns breiter oder anders gelegt als in AIMP und überdeckt den Anfang der
    TextDisplay (Anordnung, nicht Zeichnen), oder AIMP füllt das Rechteck der TextDisplay mit
    dem Hintergrund des Elternelements und verdeckt so den überstehenden Knopf.
  - Rückfrage 62 (b) erbittet die `--dump-rects`-Zeilen von `MenuBtn`, `TextDisplay27` und
    ihren Eltern sowie ein Bild mit entferntem `Skin` an `TextDisplay27`.
- Tests: `bug004_empty_two_frame_texture_draws_nothing` (jam-skin-engine/tests/text.rs):
  Nachbau wie oben; erwartet ein pixelgleiches Bild mit und ohne leere Textur.
