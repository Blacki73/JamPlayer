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
- Status: offen
- Komponente(n): crates/jam-skin-engine (Formular laden), seit Phase 5 Schritt 2f/2g
- Symptom: `skin-render` für WMP11, WMP12BetaX und M5 bricht nach 400 s nicht ab. WMP11 braucht
  allein über 150 s und läuft dabei voll auf der CPU. WMP11Beta braucht 228 s. Andere Skins
  brauchen unter 30 s. Vor Schritt 2f lag WMP11 im Bereich von Sekunden.
- Ursache: [UNBESTÄTIGT] Die Quellen aus anderen Formularen (skin-layout.md §7.9) werden
  wiederholt geladen und angeordnet, für jedes Binding neu statt einmal je Formular. Die
  betroffenen Skins binden Hunderte Objekte an Container des Formulars `QFI`.
- Lösung: offen. Vorschlag: Jedes fremde Formular höchstens einmal laden und seinen
  Ruhezustand zwischenspeichern.
- Tests: offen (Laufzeitgrenze für ein synthetisches Formular mit vielen fremden Quellen)
