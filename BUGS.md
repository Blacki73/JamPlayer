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
