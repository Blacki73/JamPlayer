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

## BUG-003: ACS2-Skins mit 8-Bit-BMP werden als fehlerhaft gemeldet
- Status: in Arbeit (behoben im Implementierungs-Team, Verifikation mit `make skin-compat` durch das
  Spec-Team steht aus)
- Komponente(n): crates/jam-skin-format/src/image/bmp.rs (`decode_bmp`),
  crates/jam-skin-format/examples/skin-dump.rs
- Symptom: `make skin-compat` meldet 2 von 28 Proben fehlerhaft („Black Reflection Style v1.04“,
  „Breeze v1.2.1“, beide ACS2): „nicht unterstützt: BMP mit 8 Bit/Kompression 0“.
- Ursache: BMP war bis Spec v1.1 nicht spezifiziert; der Leser kennt nur 24/32 Bit. 95 BMPs der
  Stichprobe haben 8 Bit mit Farbtabelle. Zudem bricht eine nicht unterstützte Ressource die
  Prüfung des ganzen Skins ab statt nur dieser Ressource.
- Lösung: `skin-image-formats.md` v1.2 §7 umgesetzt (2026-12-12): `decode_bmp` liest 1/4/8 Bit mit
  Farbtabelle, 24 und 32 Bit (Kompression 0, bei 32 Bit auch 3 mit Standardmasken), beide
  Zeilenrichtungen, aufgefüllte Zeilen; Ausgabe vormultipliziert, Alpha-Regel aus §7. RLE und
  andere Varianten liefern `Error::Unsupported`; `skin-dump --verify` meldet das als Warnung für
  diese Ressource (Art „BMP (nicht unterstützt)“), nicht als Fehler. Die Prüfung der übrigen
  Ressourcen lief schon vorher weiter; nur der Exit-Code war wegen der einen Ressource ≠ 0.
- Tests: `bmp_8bit_palette_bottom_up`, `bmp_1_and_4_bit`, `bmp_24bit_padding_width_3`,
  `bmp_32bit_alpha_rules_and_top_down`, `bmp_rle_is_unsupported_but_skin_stays_readable`,
  `bmp_errors_and_fuzz` (tests/image.rs), `mixed_skin_for_dump` (tests/full_skin.rs);
  ausstehend: `make skin-compat` 28/28 (Spec-Team).

## BUG-004: Skript mit `try … finally` wird als fehlerhaft gemeldet
- Status: in Arbeit (behoben im Implementierungs-Team, Verifikation am Editor-Skin durch das
  Spec-Team steht aus)
- Komponente(n): crates/jam-skin-format/src/script/ast.rs (`Statement::from_node`); `read_fsxml`
  selbst war nicht betroffen (generischer Knotenbaum)
- Symptom: Der vom Skin Editor 5.40 erzeugte Standard-Skin meldet für das Skript
  „ThemeAppearanceSwitcher“ den unbekannten Knotentyp „trystmt“.
- Ursache: `trystmt`/`finallystmt` kamen in der Katalog-Stichprobe nicht vor, fehlten in der Spec.
- Lösung: `skin-script.md` v1.2 umgesetzt (2026-12-12): neue Anweisung
  `Statement::TryFinally { body, finally }` aus `trystmt` (flache Anweisungen, letztes Kind
  `finallystmt`). Fehlendes oder nicht letztes `finallystmt` und unbekannte Anweisungsknoten
  (z. B. `exceptstmt`) sind ein Fehler nur dieses Skripts.
- Tests: `try_finally_structure_and_byte_identity`, `try_errors_only_affect_this_script`
  (tests/script.rs); ausstehend: skin-dump `--verify` auf dem Editor-Skin (Spec-Team).
