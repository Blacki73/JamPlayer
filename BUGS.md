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

## BUG-004: WMP8 zeigt neben dem Menüknopf ein zweites, abgeschnittenes Symbol
- Status: behoben (verifiziert am 2026-12-16: WMP8 Grafik 0,489 % → 0,086 %, Symbol weg; WMP9 1,70 % → 1,31 %)
- Komponente(n): crates/jam-skin-engine (Textur zeichnen, Size Mode), sichtbar seit Phase 5 Schritt 3
- Symptom: WMP8, bei x 117…130, y 15…37 erscheint ein abgeschnittenes Stück eines blauen Symbols
  rechts neben `MenuBtn` (96,15,21,22). In AIMP ist dort nur die Leiste zu sehen. Im Hauptvergleich
  war es verdeckt, weil die Textmaske von `TextDisplay27` die Stelle abdeckt; erst die Textprüfung
  (Hintergrund aus `--no-text`) zeigte es.
- Erste Vermutung (falsch): leere Textur `TextDisplay27.Skin` (0×0, `fram` = 2). Der Agent hat
  gezeigt, dass eine leere Textur nichts zeichnet (Regressionstest
  `bug004_empty_two_frame_texture_draws_nothing`).
- Ursache (Spec-Team, Ausschlussversuche an einer Kopie des Skins): Das Symbol gehört zur
  Hintergrundtextur `MainClient.Texture` (670×38). Ohne `Animator27` und ohne `MenuBtn` bleibt
  es, vollständig, bei x 110…130. Die Engine streckt das Bild auf 753 Pixel, weil `draw` Bit 2
  fehlt. AIMP kachelt dagegen die Bereiche D und lässt das Symbol bei Bildspalte 98…116 unter dem
  Knopf. Das war eine Lücke der Spec, kein Fehler der Umsetzung.
- Lösung: skin-image-formats.md v1.6 §4.2 (D gilt auch ohne Bit 2, wenn alle Ränder A 0 sind).
  Betrifft auch WMP9 (`MainClient`, `LayoutContainer4`, `LayoutContainer6`, `SeekBar` …).
- Umsetzung (Schritt 3d): `SkinImage::uses_tile_areas` (jam-skin-format) liefert auch ohne
  `draw` Bit 2 `true`, wenn alle Ränder A 0 sind und ein Bereich in D eine Länge > 0 hat.
  `draw_skin_image` zeichnet solche Bilder mit `draw_tile_areas`. Aufteilung des Zuwachses auf
  die Bereiche unverändert (hälftig, bestätigt mit Antwort 63 a).
- Tests: `case11_tile_areas_without_bit2`, `case11_margins_win_over_tile_areas`,
  `empty_tile_areas_stretch` (jam-skin-engine/tests/image_v16.rs); der Regressionstest
  `bug004_empty_two_frame_texture_draws_nothing` bleibt.

## BUG-005: Gilly (ACS3) zeigt `prvSleepTime.Time` nicht
- Status: behoben (Schritt 3k), verifiziert 2026-12-17 (Gilly 0,380 → 0,000 %)
- Komponente(n): crates/jam-skin-format (Umwandlung `migrate_skin`), crates/jam-skin-engine
  (Ruhezustand `RestState`)
- Symptom: `MAIN_TextDisplay_SleepTime_OFF` in Gilly bleibt leer; AIMP zeigt `00:00:00`
  (`skin-text.md` §1.2 v0.8: ACS3 → `00:00:00`).
- Ursache (zwei Teile):
  1. `migrate_skin` liefert einen ACS5-Skin (`format = Acs5`); `RestState::for_format` sah
     damit nicht mehr, dass der Skin aus ACS3 stammt.
  2. Die Umwandlung benennt die Binding-Quelle `prvSleepTime` in `prvScheduler` um
     (`skin-migration.md` §4.6). Der Ruhewert war nur für `prvSleepTime.Time` eingetragen.
- Lösung: neues Feld `Skin::source_format` (Ursprungsformat vor der Umwandlung, von
  `migrate_skin` gesetzt, nicht in Dateien geschrieben); `RestState::for_skin` nutzt es,
  `Form::load` ruft `for_skin`. Bei ACS3-Ursprung zeigen `prvSleepTime.Time` und
  `prvScheduler.Time` als Textwert `00:00:00`.
- Nachtrag (Schritt 3l, skin-text v0.10, Antwort 73 d): Die Formatabhängigkeit entfällt.
  `prvScheduler.Time` zeigt immer `00:00:00`, `prvSleepTime.Time` bleibt leer; Gilly ist
  abgedeckt, weil die Umwandlung die Quelle umbenennt. `RestState::for_skin`/`for_format`
  entfernt, `Form::load` nutzt wieder `RestState::default()`; `Skin::source_format` bleibt.
- Test: `bug005_sleep_time_after_migration` (jam-skin-engine/tests/text.rs): synthetischer
  ACS3-B-Skin durch `migrate_skin` → `00:00:00` (über `prvScheduler.Time`); nativer
  ACS5-Skin mit `prvSleepTime.Time` → leer.

## BUG-006: WMP-Skins zeigen am Button `PlaylistBox` keinen Playlistnamen
- Status (Fund): gefunden 2026-12-17, Spec-Team, Bildvergleich ohne Maske
- Komponente(n): crates/jam-skin-engine (Button-Beschriftung aus `DisplayValue`, Ruhezustand)
- Symptom: WMP8, WMP9 und WMP11Beta haben einen Button `PlaylistBox` mit Binding
  `prvPlaylistManager.ActivePlaylistName` → `DisplayValue`. AIMP zeigt darauf `Default`,
  JamPlayer zeigt keinen Text.
- Erwartet: `skin-data-providers.md` §10: Ein Button zeigt einen gebundenen `DisplayValue` als
  Beschriftung. `skin-text.md` §1.2: `ActivePlaylistName` ruht bei `Default`.
- Ursache: `Form::bound_display_value` (Button-Beschriftung) fragte nur `source_value`, also
  Builtin-Pins und Provider-Ausgänge. Ruhetexte nach `skin-text.md` §1.2 (z. B.
  `ActivePlaylistName` = `Default`) stehen in der Anzeigetabelle `PinSource::display_value` und
  waren nur für Textanzeigen (`TextDisplay`) erreichbar.
- Lösung (Schritt 3p): `bound_display_value` fällt auf `display_value` (Quelle, Objektklasse,
  Pin) zurück; derselbe Text wie bei einer Textanzeige.
- Status: behoben (Schritt 3p, 2026-12-17), Bildvergleich WMP8/9/11Beta steht aus.
- Test: `bug006_button_shows_active_playlist_name` (jam-skin-engine/tests/list_controls.rs).


## BUG-007: SeekBar ohne Schieber zeigt eine Spalte Fortschritt zu viel
- Status (Fund): gefunden 2026-12-18, Spec-Team, Bildvergleich Pandemic pausiert (Antwort 131)
- Komponente(n): crates/jam-skin-engine (`render_slider_or_cover`, Fortschritt ohne `SkinThumb`)
- Symptom: Pandemic pausiert bei p ≈ 0,058, W 339: JamPlayer zeichnet 20 px Fortschritt,
  AIMP 19 px.
- Erwartet: `skin-layout.md` v0.19 §7.16: ohne `SkinThumb` Breite ⌊p · W⌋ (abgeschnitten).
- Ursache: Das Ende des Fortschritts wurde gerundet (`round`).
- Lösung (T4): `floor` statt `round` für waagerechte Regler ohne Schieber.
- Status: behoben (T4, 2026-12-18).
- Test: `seekbar_progress_truncated` (jam-skin-engine/tests/playlist_t4.rs).

## BUG-008: MS Sans Serif wurde mit der Bitmap-Ersatzschrift gezeichnet
- Status (Fund): gefunden 2026-12-18, Spec-Team, Testskin JAMTEST-FS (Antwort 134 e 1)
- Komponente(n): crates/jam-skin-engine (`text::wine_substitute`)
- Symptom: WMP8-Playlist (Kopf und Zeilen) in anderer Schrift; Kopfangabe `5 / 8:38` gekürzt.
- Erwartet: `skin-text.md` v0.20 §3: `MS Sans Serif`/`Microsoft Sans Serif` → Liberation Sans.
- Ursache: Ersatztabelle nach skin-text v0.19 (`ms_sans_serif.ttf`).
- Lösung (T6): Eintrag entfernt; beide Namen fallen auf Liberation Sans zurück.
- Status: behoben (T6, 2026-12-21); Bildvergleich WMP8 steht aus.
- Test: `ms_sans_serif_is_liberation_sans` (jam-skin-engine/tests/playlist_t4.rs).

## BUG-009: Skin-Oberfläche bricht ohne Audiogerät ab
- Status (Fund): gefunden 2026-12-21, Spec-Team/Koordination, Container ohne Audio (Auftrag T7)
- Komponente(n): apps/jamplayer (`run_skin`), crates/jam-audio (`Player`)
- Symptom: `jamplayer --skin S <Dateien>` endet mit Exit 1 („The requested audio device is not
  available“), kein Fenster; Smoke-Tests unter Xvfb mit Dateien unmöglich.
- Ursache: Der Fehler von `Player::open_device` wurde an `run_skin` durchgereicht.
- Lösung (T7): stummer Ausgabeweg `Player::open_silent` (Echtzeittakt, Ausgabe verworfen),
  Meldung einmal auf stderr (Rückfrage 138).
- Status: behoben (T7, 2026-12-21).
- Test: `silent_output_plays_in_real_time` (jam-audio/tests/engine.rs),
  `smoke_play_pause_stop_next` (jamplayer/tests/gui.rs, `make smoke`/`make test-gui`).

## BUG-010: Fenster öffnet unter Wayland nicht (Protokollfehler bei einseitiger Höchstgröße)
- Status (Fund): gemeldet 2026-12-21, Projektinhaber, AppImage 0.2.0 unter Wayland mit Fantasy
  (erster Start aus dem Skin-Ordner)
- Komponente(n): crates/jam-render (`window.rs`, `App::open`)
- Symptom: `xdg_toplevel#33: error 2: width and height must be positive or zero`, Programm endet
  mit „Fehler: Fenster: … Protocol error 2“.
- Ursache: Ist nur eine Richtung begrenzt (Fantasy: `AllowResizeByWidth=False` am
  Wurzelcontainer → Breite fest, Höhe frei; ebenso `SizeMaximal` mit einer 0), ging für die
  freie Richtung `u32::MAX` als `max_inner_size` an winit; im Wayland-Protokoll (`i32`) wird
  daraus −1 (Mitschnitt: `set_max_size(400, -1)`). Weston 10 lehnt das nicht ab, andere
  Compositoren schon.
- Lösung (fix1): reine Funktion `window_limits`: alle Größen an winit in 1 ..= 16384
  (`MAX_WINDOW_SIDE`, steht für „unbegrenzt“), Mindest- ≤ Höchstgröße, Anfangsgröße dazwischen.
  Nach dem Öffnen setzt JamPlayer keine Grenzen neu (kein Fall nach Andocken/Formularwechsel).
- Status: behoben (fix1, 2026-12-21); Lauf unter weston headless ohne negative Größen.
- Tests: `limits_*` (jam-render window.rs), `one_sided_max_gives_valid_window_limits`
  (jamplayer skinwin), `wayland_window_opens_without_protocol_error` (`make test-wayland`,
  prüft den Protokollmitschnitt).

## BUG-011: `--skin NAME` findet Skins im Skin-Ordner nicht
- Status (Fund): gemeldet 2026-12-21, Projektinhaber
- Komponente(n): apps/jamplayer (`start::choose_skin`)
- Symptom: `jamplayer --skin Fantasy.acs5` aus einem anderen Verzeichnis: „No such file or
  directory“, obwohl die Datei im Skin-Ordner liegt.
- Ursache: `--skin` wurde nur als Pfad gelesen.
- Lösung (fix1): `resolve_skin_arg`: vorhandener Pfad direkt; sonst ohne Pfadtrenner Suche im
  Skin-Ordner (Dateiname, dann ohne Endung, ohne Groß-/Kleinschreibung, .acs5 vor .acs4 vor
  .acs3); sonst Meldung mit Ordner und vorhandenen Skins (Rückfrage 144).
- Status: behoben (fix1, 2026-12-21).
- Test: `skin_arg_searches_skin_dir` (jamplayer start.rs).

## BUG-012: Tippfehler `-skin` wird als Eingabe behandelt, anderer Skin startet
- Status (Fund): gemeldet 2026-12-21, Projektinhaber
  (`jamplayer -skin Galantis.acs3 ~/Musik/`)
- Komponente(n): apps/jamplayer (`parse_args`, `skinwin::run`)
- Symptom: „✗ -skin: nicht gefunden“, „✗ Galantis.acs3: nicht gefunden“, danach startet der
  zuletzt benutzte Skin (Fantasy) mit den übrigen Eingaben.
- Ursache: Nur Argumente mit `--` galten als Optionen; `-skin` und `Galantis.acs3` wurden
  Eingaben, die Skinwahl fiel ohne `--skin` auf den letzten Skin zurück.
- Lösung (fix2): Jedes Argument mit `-` am Anfang (außer `-` allein und nach `--`) muss eine
  bekannte Option sein, sonst „Unbekannte Option „-skin“ – meinten Sie „--skin“?“, Exit 2,
  nichts startet (Rückfrage 145). Skin-Dateien öffnet `skinwin::open_skin` mit Meldungen
  „Skin „Datei“ nicht lesbar/nicht ladbar/Hauptformular nicht ladbar: Grund“, ohne Rückfall.
  Fehlende Eingaben neben gültigen: unverändert Meldung und Start.
- Status: behoben (fix2, 2026-12-21).
- Tests: `arg_tests::*` (jamplayer main.rs), `acs3_skins_open_via_skin_arg` (skinwin).

## BUG-013: Fantasy unter Wayland: schwarzer Hintergrund an den Rändern
- Status (Fund): gemeldet 2026-12-21, Projektinhaber (Testversion 0.2.0, AppImage, Wayland)
- Komponente(n): crates/jam-render (window, softbuffer), Wayland
- Symptom: An den Rändern des Fantasy-Fensters erscheint Schwarz, wo der Skin vermutlich
  durchsichtig ist.
- Ursache: softbuffer 0.4.8 (neueste Version) legt unter Wayland `wl_shm`-Puffer immer im
  Format `Xrgb8888` an; Alpha wird ignoriert, durchsichtige Pixel werden schwarz (Mitschnitt:
  `create_buffer(…, 1)`, Bildschirmfoto unter weston: Ecke schwarz).
- Lösung (fix3): angepasste Kopie `vendor/softbuffer` (0.4.8, eine Änderung: `Argb8888`),
  eingebunden über `[patch.crates-io]`; JamPlayer liefert bereits vormultiplizierte Pixel
  (Rückfrage 147).
- Status: behoben (fix3, 2026-12-21); unter weston headless: Puffer `argb8888`, durchsichtige
  Ecke zeigt den Hintergrund (Gegenprobe mit Xrgb8888: schwarz).
- Test: `wayland_window_opens_without_protocol_error` (`make test-wayland`: Pufferformat im
  Mitschnitt, Bildschirmfoto über weston-screenshooter).

## BUG-014: Fantasy: Grafikfehler am Lautstärkeregler bei maximaler Lautstärke
- Status (Fund): gemeldet 2026-12-21, Projektinhaber (Testversion 0.2.0)
- Komponente(n): crates/jam-skin-engine (Slider/SliderMasked, `skin-layout.md` §7.16)
- Symptom: Bei Lautstärke 100 % sieht der Regler fehlerhaft aus (Einzelheiten fehlen noch:
  Bildschirmfoto erbeten).
- Ursache (beobachtet 2026-12-21): Fantasy `Volume` ist `SliderMasked` mit 102 Einzelbildern; das
  letzte (101) ist eine Graustufen-Wertekarte. Die Regel ⌊p·(n−1)⌋ aus `skin-layout.md` v0.19 wählt
  bei p = 1 genau dieses Bild; AIMP zeigt Bild 100. Bildvergleich bei 100 %: 2,97 % statt 0,04 %.
- Spec: `skin-layout.md` v0.20 §7.16 (Index min(⌊p·(n−1)⌋, n−2), letztes Bild nie gezeichnet),
  `ui-behaviour.md` v0.3 §2.3 (Klick setzt p = Grauwert/255 der Karte).
- Lösung (fix3): `slider_masked_frame` = min(⌊p·(n−1)⌋, n−2); Klick und Ziehen setzen
  p = g/255 aus der Wertekarte (`Form::slider_masked_value_at`), Alpha 0 → Wert bleibt.
- Status: behoben (fix3, 2026-12-21).
- Tests: jam-skin-engine/tests/slider_masked.rs (Testfall 4, Belegwerte der Tabelle, Ziehen,
  Einzelbild-Index).

## BUG-015: ALSA-Fehlermeldungen auf stderr beim Start ohne Audiogerät
- Status (Fund): Spec-Team 2026-12-21 (Start unter Xvfb ohne Soundkarte)
- Komponente(n): jam-audio (ALSA-Ausgabe über cpal/alsa)
- Symptom: Vor der eigenen Meldung „Kein Audiogerät verfügbar … Wiedergabe ohne Ton.“ stehen
  acht Zeilen `ALSA lib …` der ALSA-Bibliothek auf stderr.
- Ursache: ALSA-Bibliothek meldet Konfigurationsfehler selbst auf stderr (Standard-Fehler-Handler
  von libasound beim Öffnen von `default` ohne Karte).
- Lösung (U4): `jam-audio` setzt beim Auflisten, Öffnen und Starten der Geräte den thread-lokalen
  Fehler-Handler der `alsa`-Bindung (`Output::local_error_handler`, sicheres API, kein eigenes
  `unsafe`); die Meldungen sammelt `jam_audio::take_alsa_messages`, JamPlayer gibt sie nur mit
  `JAMPLAYER_DEBUG=1` aus. Rückfrage 174.
- Status: behoben (U4, 2026-12-21).
- Tests: apps/jamplayer/tests/gui.rs `spectrum_shows_test_tone` (unter Xvfb ohne Soundkarte kein
  `ALSA lib` auf stderr); `make ci`-Protokoll ohne `ALSA lib`-Zeilen.

## BUG-016: Erstes Zeichen nach dem Öffnen eines Fensters doppelt (X11)
- Status: behoben (verifiziert am 2026-12-22; vorher etwa jeder vierte Lauf mit „nneu“, danach
  12 Läufe ohne Fehler)
- Komponente(n): crates/jam-render/src/window.rs (Tastaturereignisse), gefunden mit V2
- Symptom: Im Dateiinfo-Fenster stand nach dem Tippen von „neu“ gelegentlich „nneu“ im Feld.
- Ursache: winit meldet beim Fokuswechsel unter X11 gerade gedrückte Tasten noch einmal als
  `KeyboardInput` mit `is_synthetic = true` (beide Ereignisse mit `repeat = false`). Wechselt
  der Fokus, während die erste Taste gedrückt ist, kam sie doppelt an. Betraf auch Tastenkürzel
  des Hauptfensters (z. B. Entf zweimal).
- Lösung: nachgereichte Ereignisse (`is_synthetic`) werden in allen Fenstern übergangen.
- Tests: apps/jamplayer/tests/gui.rs `fileinfo_f4_edit_save`.

## BUG-017: Dateiinfo mit dunklem Skin kaum lesbar
- Status (Fund): Spec-Team 2026-12-22 (Sichtprüfung V2 unter Xvfb, Skin Pandemic)
- Komponente(n): apps/jamplayer infowin (Farben aus Skin-Gruppe `menu`)
- Symptom: Hintergrund hell (Vorgabe), Beschriftungen und Werte in der hellen Menüschrift des
  Skins (FFCBCBCB) → kaum Kontrast; aktive Registerkarte hellblau.
- Erwartung: Hintergrund und Rahmen aus dem Skin (Farbe aus `Texture` Einzelbild 0 bzw.
  `ColorBorder1/2`) **zusammen** mit der Skin-Schrift, oder beides aus der Vorgabe; nie gemischt.
  Mindestkontrast prüfen (Vorschlag WCAG 4,5:1), sonst Vorgabe.
- Ursache: Hintergrund, Felder und Hervorhebung kamen aus den Ersatzfarben von `MenuLook`
  (die nur ohne `Texture` gelten), die Schrift dagegen aus dem Skin.
- Lösung (V2b, Branch t04-v2b): `infowin::palette` – mit `Texture` alles aus dem Skin
  (Hintergrund = mittlere Farbe von Einzelbild 0, Hervorhebung = Einzelbild 1, Rahmen
  `ColorBorder1`, Schrift `Font`/`FontDisabled`, Felder 12 % von der Schriftfarbe weg
  abgesetzt); ohne `Texture` oder bei Kontrast Schrift/Hintergrund bzw. Schrift/Feld unter
  4,5:1 alles aus der Vorgabe einschließlich Schrift. Schrift auf der Hervorhebung: `FontSelected`
  oder `Font`, je nachdem, was mehr Kontrast hat. Rückfrage 201.
- Tests: apps/jamplayer/src/infowin.rs `dark_skin_colors_together`,
  `light_skin_colors_together`, `low_contrast_uses_default_everywhere` (Testskin dunkel wie
  bisher, hell über `testskin::skin_menu`).
- Status: behoben (2026-12-22, V2b); Sichtprüfung mit Pandemic durch das Spec-Team offen.

## BUG-018: Testhilfen lassen in Fehlerpfaden Kindprozesse ungeerntet
- Status: behoben (2026-12-22, V7)
- Komponente(n): apps/jamplayer/tests/desktop.rs (`second_call`),
  crates/jam-desktop/tests/tray_portal.rs (`Bus::start`)
- Symptom: Im Container (PID-Limit 2048) sammelten sich Zombie-Prozesse; `make ci` brach mit
  „Resource temporarily unavailable“ ab (rustc konnte keine Threads mehr starten). Hauptursache
  ist der Startprozess des Containers, der verwaiste Prozesse nicht erntet (außerhalb des Repos).
- Ursache (eigener Anteil): `second_call` beendete den hängenden jamplayer bei Zeitüberschreitung
  mit `kill()`, aber ohne `wait()`; `Bus::start` ließ dbus-daemon bei leerer Adresse ohne
  `wait()` und bei Lesefehlern ganz ohne Beenden zurück.
- Lösung: `kill()` + `wait()` in `second_call`; dbus-daemon wird sofort in `Bus` gelegt, dessen
  `Drop` beendet und erntet. Geprüft: alle übrigen `spawn()` in Tests liegen in `Kill`/`Bus`
  (Drop mit `kill` + `wait`) oder warten über `status()`/`output()`/`wait_with_output()`;
  `tools/wayland-test.sh` erntet weston per `wait` im `trap`; Xvfb und Sitzungsbus laufen unter
  `xvfb-run`/`dbus-run-session`. Im Programm werden `xdg-open` (Thread mit `wait`), zenity/
  kdialog (`status()`/`output()`) und Zwischenablage-Programme (`wait`) ebenfalls geerntet.
- Tests: make ci / make test-desktop (keine neuen; Fehlerpfade).

## BUG-019: Mehrzeiliger Liedtext in der Infobox als eine Zeile; Mausrad im Dateiinfo-Liedtext wirkungslos
- Status: behoben (verifiziert am 2026-12-22)
- Komponente(n): crates/jam-skin-engine/src/form.rs (Textsatz in `LayoutScrollView`, seit V5),
  apps/jamplayer/src/infowin.rs (Karte „Liedtext“)
- Symptom: (1) Der Liedtext in der Infobox (Text in einem `LayoutScrollView`) wurde als eine
  einzige lange Zeile gesetzt, senkrecht in der Mitte eines nur eine Zeile hohen Rechtecks; die
  Zeilenumbrüche fehlten, obwohl die Leiste (Antwort 212) mehrere Zeilen meldete. (2) In der
  Dateiinfo, Karte „Liedtext“, sprang die Ansicht nach jedem Mausrad beim nächsten Zeichnen
  zurück zur Schreibmarke; das Rad wirkte also nicht.
- Ursache: (1) Der Textsatz kennt nur einzeilige Texte; V5 zählte die Zeilen nur für die
  Inhaltshöhe. (2) Das Zeichnen hielt die Schreibmarke bei jedem Aufruf sichtbar.
- Lösung: (1) Texte in einer Ansicht werden je Zeile untereinander gesetzt (Zeilenabstand der
  Schrift), das Element auf seine Zeilen gestreckt (W4, `Form::text_layouts`). (2) Die Ansicht
  folgt der Schreibmarke nur, wenn diese sich bewegt hat oder eine Taste gedrückt wurde.
- Tests: jam-skin-engine tests/scrollview_w4.rs (`position_and_page_size`,
  `wheel_scrolls_three_lines`); jamplayer formwins `infobox_lyrics_scroll`, infowin
  `lyrics_scroll_and_bar`; GUI `infobox_lyrics_wheel_scrolls`.

## BUG-020: Tippen im Dialog „Intelligente Playlist“ wirkungslos
- Status: behoben (verifiziert am 2026-12-22)
- Komponente(n): apps/jamplayer/src/smartwin.rs (W5), gefunden mit apps/jamplayer/src/namewin.rs (X2)
- Symptom: In einem echten Fenster erschienen getippte Buchstaben, Ziffern und Leerzeichen nicht
  in den Textfeldern des Dialogs; nur Rücktaste, Pfeile usw. wirkten.
- Ursache: Das Fenster meldet Zeichentasten mit Taste (`Key::Char`/`Key::Space`) und Text. Der
  Dialog wertete den Text nur ohne Taste aus; die Komponententests riefen ihn nur so auf.
- Lösung: Eingegebener Text (ohne Strg/Alt, ohne Steuerzeichen) wird zuerst eingefügt, wie in
  der Dateiinfo; der neue Umbenennen-Dialog macht es ebenso.
- Tests: jamplayer smartwin `char_key_with_text_types`, namewin
  `typing_replaces_and_enter_renames`; GUI `playlist_manage_export_import` (tippt „rock“).

## BUG-021: Zombies nach CI-Läufen (Xvfb, dbus-daemon, weston-Hilfsprogramme)
- Status: behoben (verifiziert am 2026-12-22)
- Komponente(n): Makefile (test-gui, test-desktop, test-wayland, smoke, test-skin-scripts);
  neu apps/jam-reap
- Symptom: Nach drei `make ci` standen über 300 Zombies im Container, darunter Xvfb (je
  `xvfb-run` einer), dbus-daemon (je `dbus-run-session` einer), weston-keyboard und
  weston-desktop-shell (je weston-Lauf einer).
- Ursache: Nicht unsere Tests selbst (die GUI-Tests und `tray_portal` warten ihre Kinder mit
  `Child::wait` ab, `tools/wayland-test.sh` wartet auf weston), sondern die Hilfsprogramme:
  `xvfb-run` beendet Xvfb mit `kill` ohne `wait` und endet selbst; `dbus-run-session` erntet
  seinen dbus-daemon nicht; weston endet vor seinen Hilfsclients. Die Waisen landen bei PID 1,
  und PID 1 des Containers erntet nicht.
- Lösung: Werkzeug `jam-reap` (nur für make, nicht ausgeliefert): setzt
  `PR_SET_CHILD_SUBREAPER`, startet den Befehl, erntet alle zu ihm umgehängten Waisen, beendet
  nach dem Befehl übrige Kinder (SIGTERM, nach 5 s SIGKILL) und gibt den Exit-Code des Befehls
  zurück. Die betroffenen make-Ziele laufen über `$(REAP)`. Ein PID-Namensraum (`unshare`)
  wurde verworfen: Xvfb als Init des Namensraums ließ sich nicht mehr beenden.
- Tests: jam-reap `parent_from_stat`; von Hand: Zombie-Zählung vor/nach `jam-reap xvfb-run -a
  true`, `jam-reap dbus-run-session -- …` und `tools/wayland-test.sh` unverändert (ohne
  jam-reap je +1). Exit-Code wird durchgereicht (`dbus-run-session -- sh -c "exit 3"` → 3).

## BUG-022: Knopf „Globale Kürzel neu zuordnen …“ außerhalb des Einstellungsfensters
- Status: behoben (verifiziert am 2026-12-22, Unit-Test `settingswin::tests::record_page`)
- Komponente(n): apps/jamplayer/src/settingswin.rs (`shortcut_buttons`), seit Y1 (18. Kürzel)
- Symptom: Auf der Seite „Tastenkürzel“ lag der Knopf „Globale Kürzel neu zuordnen …“ bei
  y = 452, das Fenster ist 450 Pixel hoch; der Knopf war nicht zu sehen und nicht zu treffen
  (der Unit-Test klickte ihn trotzdem an, weil er die Lage nicht gegen die Fenstergröße
  prüfte).
- Ursache: Der Knopf stand fest 74 Pixel unter „Vorgaben wiederherstellen“, dessen Lage mit
  jeder Zeile der Kürzelliste (18 Pixel) nach unten wanderte.
- Lösung (Y3, mit dem 19. Kürzel Strg+R): Zeilen 16 statt 18 Pixel, beide Knöpfe
  nebeneinander direkt unter der Liste, der Hinweis darunter; die Überschrift „Globale
  Tastenkürzel“ entfällt (Rückfrage 297).
- Tests: `record_page` prüft, dass beide Knöpfe und die letzte Kürzelzeile über der
  Fußleiste liegen.

## BUG-023: `plmanage::tests::rename_and_delete` schlägt unter Last sporadisch fehl
- Status: behoben (Y6, t07-y6; beobachtet am 2026-12-22 in einem `make ci`-Lauf auf t07-y5)
- Komponente(n): apps/jamplayer/src/plmanage.rs (Löschen der laufenden Playlist), jam-session
  (Navigation)
- Symptom: Nach dem Löschen der laufenden Playlist ist der Player gestoppt, aber
  `nav.current()` zeigt noch auf einen Eintrag der gelöschten Playlist
  (`ItemRef { playlist: PlaylistId(1), entry: EntryId(3) }`); erwartet `None`.
- Ursache: Die Engine öffnet den nächsten Titel vorab (lückenlos). Ein `TrackOpened`-Ereignis
  für einen vorab geöffneten Eintrag der Playlist, das erst nach `stop()` und
  `nav.forget_playlist` verarbeitet wurde, lief über `committed()` → `nav.resync(item)` und
  setzte die Navigation wieder auf die gelöschte Playlist. Unter Last (Titel schon
  weitergeschaltet) häufiger; mit 8 kurzen Titeln 10 von 10 Mal nachgestellt.
- Lösung: `Session::forget_playlist(id)` vergisst neben der Navigation auch alle Einträge der
  Playlist in den Ereignis-Zuordnungen (`tags`), die vorgemerkte Warteschlange und den
  laufenden Eintrag; späte Ereignisse finden damit keinen Eintrag mehr und werden verworfen.
  `plmanage` ruft beim Löschen diese Methode. Regressionstest
  `stale_events_after_forgetting_playlist_are_ignored` (jam-session); `rename_and_delete`
  20 von 20 Mal grün, der neue Test ebenso.

## BUG-024: Textbreite (`jam_ui::measure`) etwas größer als der gezeichnete Text
- Status: behoben (Z4, 2026-12-23)
- Komponente(n): crates/jam-ui (`measure`), crates/jam-skin-engine (`text::drawn_width`),
  Nutzer: Skin-Editor (Schreibmarke im Filter- und Eingabefeld, Spaltenbreiten, Verweise),
  Player-Dialoge
- Symptom: Eine Unterstreichung mit der Breite aus `measure` ragte bei allen Zeilen etwa
  10–12 px über den mit demselben Stil gezeichneten Text hinaus; die Schreibmarke im Filterfeld
  steht entsprechend etwas rechts vom Text.
- Ursache: `measure` lieferte das Textmaß M aus skin-text §5.1 (Summe der gehinteten
  Kontur-Vorschübe + k = (ppem±1)/3). Gezeichnet wird aber mit den Vorschüben der eingebetteten
  Bitmaps (Tahoma 9–16 ppem) bzw. den gehinteten Vorschüben ohne k; zudem wird die Zeichnung
  bei [Stift, Stift + M) beschnitten. Beispiel 13 px: M = 143, gezeichnet 130.
- Lösung: neue Engine-Funktion `text::drawn_width` = min(Summe der Zeichen-Vorschübe, M);
  `jam_ui::measure` nutzt sie. M selbst (Ausrichtung im Skin, Player) bleibt unverändert.
  Der Skin-Editor unterstreicht Verweise im Inspektor wieder.
- Tests: `jam-ui` `tests::measure_equals_drawn_width` (Größen 9, 11, 13, 16, 20, 28, normal und
  fett, sieben Zeichenketten: keine Pixel rechts vom Maß, Abstand höchstens der Seitenabstand
  der letzten Glyphe; `a` und `b` bei `measure(a)` decken dieselben Pixel wie `a+b`). Der Test
  schlägt mit dem alten `measure` fehl.

## BUG-025: `desktop::tests::radio_track_id_per_icy_title` schlägt unter Last sporadisch fehl
- Status: behoben (Z5, t08-z5; beobachtet am 2026-12-23 in einem `make ci`-Lauf)
- Komponente(n): apps/jamplayer/src/desktop.rs (`snapshot`), apps/jamplayer/src/radio.rs
- Symptom: „Eins“ und „Zwei“ bekamen dieselbe `mpris:trackid`
  (`assert_ne!(seen[0].1, seen[1].1)` schlug fehl); einzeln laufend grün.
- Ursache: `snapshot` las den Stromzustand zweimal – einmal für die Kennung (`title_id`, Zahl
  der Titelwechsel), einmal für Titel/Interpret. Wechselte der ICY-Titel dazwischen, paarte
  der Schnappschuss den neuen Titel mit der alten Kennung. Unter Last häufiger.
- Lösung: Kennung und Titel stammen aus derselben Ablesung (`radio::title_id_with`).
- Tests: `radio_track_id_per_icy_title` (unverändert) deckt den Fall ab.

## BUG-026: Playlist: keine Bildlaufleiste rechts
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Playlist im Hauptfenster (Skin-Liste, `skin-list-controls`)
- Symptom: In der Playlist wird rechts keine Bildlaufleiste angezeigt.
- Ursache: Bildlaufleisten nennen die Liste in ihren Bindings oft beim `link`-Namen (`Playlist`, kein Skin-Objekt; Katalog Abschnitt B), dazu mit dem alten Pin `Scrolling` (`skin-migration.md` §4.6). Die Engine suchte nur Objekte dieses Namens: kein Ziel, `Playlist.Viewport` lieferte den Ruhewert 0, die Leiste war verborgen.
- Lösung: `Form::local_index` findet eine Liste auch über ihren `link`; `Scrolling` gilt wie `Viewport` (Bindung an `Action` und an `Visibility`).
- Tests: `scrollbar_bound_by_link_name` (playlist_t4; beide Pins: sichtbar, Schieber gezeichnet, Mausrad blättert).

## BUG-027: Playlist-Fußleiste: Knöpfe „−“, der Knopf rechts daneben und „Blatt“ ohne Funktion
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Playlist-Fußleiste (Skin-Knöpfe, Aktionszuordnung)
- Symptom: Der Knopf „−“ (Entfernen-Menü), der Knopf rechts daneben und der Knopf ganz rechts (Blatt-Symbol) tun beim Klick nichts; keine Meldung.
- Ursache: Die Engine kannte nur die `PopupMenu`-Werte `pmMainMenu`, `pmPlaylistList`, `pmAdd`, `pmSorting`, `pmEqualizer`/`pmEQPresets`; andere (`pmDelete`, `pmManagePlaylist`, `pmQuickOptions`, `pmUtilities`, `pmMLGroupingPresets`) wurden still übergangen. Aktionen wie `acPlaylistDelete*` waren nicht angebunden.
- Lösung: Menüs „Entfernen“ (ausgewählte, nicht ausgewählte, doppelte, nicht vorhandene, alle), „Playlist verwalten“, „Schnelleinstellungen“ [UNBESTÄTIGT], „Werkzeuge“ [UNBESTÄTIGT] und Gruppierungsvorlagen. Ein unbekanntes `PopupMenu` wird jetzt gemeldet („Menü „pm…“ wird noch nicht unterstützt“). Die Aktionen `acPlaylistDelete{Selected,NonSelected,Duplicates,NonExists,All}` sind angebunden. Welche Werte die drei Pandemic-Knöpfe tragen, kann ich nicht prüfen (Rückfrage 414); hat einer davon eine andere Aktion, nennt die Meldung sie jetzt.
- Tests: `more_popup_menus_and_bookmarks` (ui_menus), `delete_sort_and_bookmark_menus`, `catalog_actions_run_menu_commands`, `playlist_context_menu` (angepasst: Untermenü „Entfernen“).

## BUG-028: Sortiermenü der Playlist ohne „nach Album“ und „nach Ordner“
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Playlist-Sortierung (Menü des Sortierknopfs)
- Symptom: Das Menü des Sortierknopfs bietet kein Sortieren nach Album oder nach Ordner an.
- Ursache: Das Sortiermenü bot nur Titel, Interpret, Dateiname, Dauer, Umkehren und Zufall an, obwohl `jam_playlist::SortKey` Album und Pfad kennt.
- Lösung: „nach Album“ (darin Titelnummer; fehlende Angaben aus dem Dateikopf) und „nach Ordner“ (vollständiger Pfad, natürliche Sortierung); `acPlaylistSortBy*`, `acPlaylistSortRandomize`, `acPlaylistReverse` angebunden.
- Tests: `delete_sort_and_bookmark_menus`, `catalog_actions_run_menu_commands`.

## BUG-029: Aktionen `acSearchAdvanced` und `acSearchQuick` nicht unterstützt
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Aktionszuordnung (Lupe und Doppelpfeil neben dem Suchfeld der Playlist-Fußleiste)
- Symptom: Lupe: Hinweis „Aktion "acSearchAdvanced" wird noch nicht unterstützt (ignoriert)“. Doppelpfeil neben dem Suchfeld: Hinweis „Aktion "acSearchQuick" wird noch nicht unterstützt (ignoriert)“.
- Ursache: nicht angebunden.
- Lösung: `acSearchQuick` (Katalog): Fokus in die Schnellsuche, ist er schon dort, zum nächsten Treffer. `acSearchAdvanced`: Dialog „Erweiterte Suche“ (Suchtext in Titel, Interpret, Album, Pfad aller Playlists; die erste Playlist mit Treffern wird gezeigt und gefiltert) [UNBESTÄTIGT, Rückfrage 410].
- Tests: `search_actions_and_selection`.

## BUG-030: Textmarkierung im Suchfeld unsichtbar, allgemein kontrastarm
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Eingabefelder im Skin (Suchfeld der Playlist) und eigene Dialoge
- Symptom: Im Suchfeld der Playlist ist markierter Text nicht hervorgehoben. Auch sonst ist die Markierung sehr kontrastarm (grau auf grau).
- Ursache: Das `SearchEdit` zeichnete keine Markierung (der Player gab sie nicht an die Engine); die eigenen Dialoge malten die Markierung in der Hervorhebungsfarbe des Skin-Menüs (oft grau) unter unveränderter Schrift.
- Lösung: Suchfeld: Markierung in `SelectionColor`, Schrift darin in `SelectionTextColor` des Felds, sonst die Vorgaben FF3096FA/FFFFFFFF (`skin-editor-properties.md`). Eigene Dialoge (Umbenennen/Adresse, Dateiinfo samt Liedtext, intelligente Playlist, Radio-Browser, Konverter): feste, kontrastreiche Markierung (FF3096FA, Schrift weiß) über `jam_ui::draw_edit_text`.
- Tests: `search_actions_and_selection` (Markierung sichtbar), `selection_and_caret_use_drawn_width` (namewin).

## BUG-031: Ziehen in der Playlist ohne Rückmeldung; Alben nicht verschiebbar
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Playlist (Ziehen und Ablegen)
- Symptom: Titel lassen sich umsortieren, aber beim Ziehen gibt es keine Anzeige, was gezogen wird und wo es landen wird. Alben (Gruppen) lassen sich nicht per Ziehen umsortieren.
- Ursache: Die Engine wertete das Ziehen erst beim Loslassen aus; ein Druck auf einen Gruppenkopf startete kein Ziehen.
- Lösung: Ab der Ziehschwelle zeigt die Playlist eine Einfügelinie (2 px, Schriftfarbe der Einträge) an der Zielstelle und neben der Maus die Anzahl der gezogenen Einträge; außerhalb der Liste nur die Anzahl [UNBESTÄTIGT, Rückfrage 412]. Ein Gruppenkopf lässt sich ziehen und verschiebt die ganze Gruppe. Einen eigenen Mauszeiger mit Zahl gibt es nicht (die Anzahl steht neben dem Zeiger).
- Tests: `drag_feedback_line_and_count`, `drag_group_header_moves_album` (playlist_u2).

## BUG-032: Titel lassen sich nicht in eine andere Playlist kopieren oder verschieben
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Playlist (Zwischenablage, Ziehen auf Playlist-Reiter)
- Symptom: Weder Strg+C → Strg+V noch Strg+A → Strg+C → Strg+V noch Ziehen auf die andere Playlist überträgt Titel.
- Ursache: Strg+C/X/V waren in der Playlist nicht belegt, Ablegen auf einer Registerkarte nicht vorgesehen.
- Lösung: Strg+C/Strg+X legen die gewählten Einträge in eine eigene Ablage (alle Angaben) und als `text/uri-list` in die Zwischenablage; Strg+V hängt sie an die angezeigte Playlist an (liegt in der Zwischenablage inzwischen anderes, gelten deren Dateien) [UNBESTÄTIGT, Rückfrage 413]. Ziehen auf eine Registerkarte (`prvPlaylistManager`) verschiebt, mit Strg kopiert. `acPlaylistCopySelectedToClipboard` angebunden.
- Tests: `copy_cut_paste_and_drop_between_playlists`, `uri_lists` (plclip), `drag_entries_onto_playlist_tab` (playlist_u2).

## BUG-033: Playlist-Kopf: Stern- und Menü-Symbol ohne Funktion
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Playlist-Kopf (drei Symbole rechts unter dem Playlist-Namen)
- Symptom: Das erste Symbol öffnet die Playlist-Verwaltung (funktioniert). Das zweite (Stern) und das dritte (Hamburger-Menü) tun nichts.
- Ursache: [UNBESTÄTIGT] wie BUG-027: Der Katalog nennt als einzigen Provider mit Pin `ContextMenu` `prvBookmarks` – ein Knopf daran öffnete nichts; ein `PopupMenu` wie `pmManagePlaylist` wurde übergangen.
- Lösung: Knopf an `prvBookmarks.ContextMenu`: Menü der Lesezeichen (abspielen an der gemerkten Stelle, „Lesezeichen hinzufügen“). `pmManagePlaylist` öffnet die Playlist-Verwaltung. Die tatsächliche Bindung der beiden Pandemic-Symbole prüfe ich nicht (Rückfrage 414); andernfalls nennt die Meldung jetzt Aktion bzw. Menü.
- Tests: `more_popup_menus_and_bookmarks` (ui_menus), `delete_sort_and_bookmark_menus`.

## BUG-034: Schreibmarke in Eingabefeldern versetzt; Löschen trifft falsche Zeichen
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Eingabefelder (Umbenennen der Playlist, auch andere Felder)
- Symptom: Beim Umbenennen einer Playlist steht die Schreibmarke optisch zwei Zeichen zu weit rechts; Markieren markiert zwei Leerzeichen; Entf bzw. Löschen der Markierung löscht die letzten Zeichen des sichtbaren Titels. Mit weniger Zeichen ist der Versatz kleiner. Auch in anderen Eingabefeldern beobachtet.
- Ursache: [UNBESTÄTIGT] Gleiche Ursache wie BUG-024: Position der Schreibmarke wird mit dem Textmaß M (skin-text §5.1) statt mit der gezeichneten Breite berechnet; die Behebung in Z4 galt nur für `jam_ui` (Editor/Dialoge), nicht für Eingabefelder im Skin.
- Lösung: Bestätigt: Umbenennen/Adresse (`namewin`), Dateiinfo samt Liedtext (`infowin`) und intelligente Playlist (`smartwin`) maßen mit `text::measure` (Textmaß M). Sie nehmen jetzt `text::drawn_width` wie BUG-024; Radio-Browser und Konverter nutzten schon `jam_ui::measure`. Das Suchfeld im Skin rechnete schon mit den Vorschüben.
- Tests: `selection_and_caret_use_drawn_width` (fünf Texte verschiedener Länge: Markierung genau bis zur gezeichneten Breite, Schreibmarke dort, Umschalt+Pos1 und Rücktaste löschen alles).

## BUG-035: Hauptfenster (Pandemic) nur in der Höhe änderbar, nicht in der Breite
- Status: kein Fehler (geprüft vom Spec-Team am 2026-12-24 in der Referenzumgebung: AIMP hält das Pandemic-Hauptfenster bei 369 px Breite – Größenwünsche 50×50 → 369×476, 3000×3000 → 369×1012, 600×700 → 369×700; Breite ist Skin-Vorgabe)
- Komponente(n): Hauptfenster, Größenänderung an den Rändern
- Symptom: Am unteren Rand der Playlist lässt sich die Höhe ändern, links und rechts nicht die Breite. Mit AimpModern geht es.
- Ursache: [UNBESTÄTIGT] Mindest- und Höchstbreite gleich (Inspektor zeigt für AIMPMainForm 369 × 476 bis 369 × frei) – dann wäre es Skin-Absicht; mit der Referenzumgebung prüfen.
- Lösung: –
- Tests: –

## BUG-036: Titelleisten-Knöpfe: Optionen, Minimieren, „Immer im Vordergrund“ ohne Funktion
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Titelleiste des Hauptfensters (Aktionszuordnung)
- Symptom: Links: Knopf 1 öffnet das Menü (geht); Knopf 2 meldet „Aktion „acOptions“ wird noch nicht unterstützt (ignoriert)“; Knopf 3 ohne Funktion. Rechts: Knopf 1 meldet „Aktion „AIMPMainForm.Minimize“ wird noch nicht unterstützt (ignoriert)“; Knopf 2 meldet „Aktion „acMainStayOnTop“ wird noch nicht unterstützt (ignoriert)“.
- Ursache: Wunsch des Projektinhabers dazu (siehe PLAN): Aktionsnamen der Skins intern auf eigene Namen abbilden (z. B. `AIMPMainForm.Minimize` → `JAMPMainForm.Minimize`); Meldungen zeigen den eigenen Namen.
- Lösung: `acOptions` → Einstellungen; `<Formular>.Minimize` → minimieren; `acMainStayOnTop` schaltet um, `acMainStayOnTop.State` folgt dem Zustand (Knopf zeigt ihn, als Aktion immer verfügbar). Meldungen nennen eigene Namen (`AIMPMainForm.X` → `JAMPMainForm.X`). Knopf 3 links: Bindung unbekannt; trägt er ein unbekanntes `PopupMenu`, wird das jetzt gemeldet (Rückfrage 414).
- Tests: `catalog_actions_run_menu_commands`, `library_action_and_state`.

## BUG-037: Knopf für die Musikbibliothek (unter dem Equalizer-Knopf) ohne Wirkung
- Status: behoben (F6a, t09-f6; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic)
- Komponente(n): Hauptfenster, Knopf unter dem EQ-Knopf rechts
- Symptom: Der Knopf öffnet die Musikbibliothek nicht. Strg+M und das Menü in der Titelleiste funktionieren.
- Ursache: [UNBESTÄTIGT] Der Katalog nennt für das Bibliotheksfenster `acUtilsAudioLibrary` (mit `State`); nicht angebunden. Dass keine Meldung kam, spricht für einen Knopf ohne eigene Aktion (Menü bzw. Zustandspin) – Rückfrage 414.
- Lösung: `acUtilsAudioLibrary` und `acUtilsAudioLibrary.State` schalten das Bibliotheksfenster wie Strg+M; `State` folgt dem Fenster.
- Tests: `library_action_and_state`.

## BUG-038: Musikbibliothek: Fenster nicht in der Größe änderbar
- Status: behoben (F6b, t09-f6b; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic, vermutlich auch andere Skins)
- Komponente(n): Fenster Musikbibliothek
- Symptom: Das Fenster lässt sich weder vergrößern noch verkleinern (Pandemic und AimpModern).
- Ursache: Ränder zum Ändern der Größe (`edge_hit_at`) kannten nur Hauptfenster, abgelöste Playlist und Equalizer; jeder andere Fensterschlüssel fiel in den Zweig des Equalizers (feste Größe bzw. bei geschlossenem Equalizer gar keine Ränder).
- Lösung: Eigener Zweig für das Bibliotheksfenster (Grenzen aus dem Formular, Größe zuletzt gezeichnet); andere weitere Fenster bekommen keine Ränder des Equalizers mehr. Größe und Lage gehen wie bisher in die Sitzung.
- Tests: `mlwin::library_window_resizable` (Ränder, 400×300 und 1200×900, Lage).

## BUG-039: Musikbibliothek: Gruppierungsauswahl ohne Funktion
- Status: behoben (F6b, t09-f6b; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic, vermutlich auch andere Skins)
- Komponente(n): Musikbibliothek, Auswahlfeld „Keine Gruppierung“
- Symptom: Das Auswahlfeld reagiert nicht.
- Ursache: Menüwünsche aus dem Bibliotheksfenster (`PopupMenu` an Knöpfen) wurden verworfen (`ml_pointer` ignorierte `resp.menu`); ein Knopf, der nur über `DisplayValue` an `prvMusicLibraryManager.GroupingPresets` gebunden ist, hatte gar keine Wirkung.
- Lösung: Menüwünsche des Bibliotheksfensters öffnen das Menü unter dem Knopf (Gruppierungsvorlagen als Bibliotheksmenü); ein an `GroupingPresets` gebundener Knopf öffnet die Liste der Vorlagen [Vorschlag, Rückfrage 418]. Baum und Index folgen der gewählten Gruppierung (wie bisher).
- Tests: ui_menus `grouping_button_opens_presets`; mlwin `grouping_and_tree_filter`.

## BUG-040: Musikbibliothek: Bildlaufleisten fehlen bzw. funktionieren nicht
- Status: behoben (F6b, t09-f6b; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic, vermutlich auch andere Skins)
- Komponente(n): Musikbibliothek, Titelliste
- Symptom: Die waagerechte Bildlaufleiste unter den Titeln funktioniert nicht (Umschalt+Mausrad scrollt waagerecht). Rechts neben den Titeln ist keine senkrechte Bildlaufleiste (Mausrad scrollt senkrecht).
- Ursache: Die eingebaute waagerechte Leiste der Tabelle wurde nur gezeichnet (keine Bedienung); eine senkrechte gab es nicht; eine `ScrollBar` des Skins an `MLTable` war nicht angebunden (nur Playlist und `LayoutScrollView`), `MLTable.Viewport` lieferte keinen Wert, die Leiste blieb also verborgen.
- Lösung: Waagerechte Leiste bedienbar (Knöpfe, Spur, Schieber, Mausrad über der Leiste); neue senkrechte Leiste rechts neben den Zeilen; `ScrollBar` des Skins an `MLTable`/`MLGroupingTree` über `Viewport`/`Scrolling`/`ScrollBarVert` (auch Verknüpfungsname) mit Lage, Pfeilen, Seite und Ziehen; Rückfrage 419.
- Tests: lists_v03 `mltable_builtin_bars`, `mltable_bound_scrollbar`; mlwin `table_scrollbars_click_drag_wheel`.

## BUG-041: Musikbibliothek: Alphabet-Index zeigt nur „*“ und „R“
- Status: behoben (F6b, t09-f6b; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic, vermutlich auch andere Skins)
- Komponente(n): Musikbibliothek, Index unter dem Gruppierungsfeld
- Symptom: Bei etwa 500 indizierten Titeln verschiedener Interpreten, Genres und Alben zeigt der Index nur „*“ und „R“.
- Ursache: Bestätigt: Ohne Gruppierung kommen die Buchstaben aus der linken Liste, also aus den Musikordnern (Pfad `/root/…` → „R“), Regel nach Rückfrage 268.
- Lösung: Ohne Gruppierung bilden die Interpreten aller Titel den Index; ein Buchstabe beschränkt die Tabelle (Vorschlag, Rückfrage 417). Mit Gruppierung unverändert.
- Tests: mlwin `content_without_grouping` (angepasst: Index A/B/M/Z statt Ordnerbuchstabe), `library_not_rebuilt_without_change` (500 Titel, 26 Buchstaben).

## BUG-042: Musikbibliothek träge; Visualisierung ruckelt, solange sie offen ist
- Status: behoben (F6b, t09-f6b; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic, vermutlich auch andere Skins)
- Komponente(n): Musikbibliothek (Zeichnen/Aktualisieren), Hauptfenster-Visualisierung
- Symptom: Die Bibliothek reagiert insgesamt träge; die Visualisierung im Player ruckelt, solange die Bibliothek geöffnet ist. Nach dem Schließen läuft sie wieder normal.
- Ursache: Bestätigt und gemessen: Jede Zustandsänderung (beim Abspielen jeder Takt, neue Position) kopierte und verglich den ganzen Inhalt der Tabelle (alle Zeilen, je 12 Texte) zweimal und zeichnete das Bibliotheksfenster neu; dazu baute der Abgleich nach dem ersten Aufbau einmal unnötig neu auf (Schlüssel vor statt nach dem Setzen des Knotens). Release, 10 000 Titel: `update` 4,8 ms, Takt mit neuer Position 10,6 ms, Bibliothek in 49 von 50 Takten neu gezeichnet (je 4,6 ms).
- Lösung: Zeilen geteilt (`Arc`, Vergleich über den Zeiger); Bibliotheksfenster nur neu zeichnen, wenn sich mehr als die Position innerhalb einer Sekunde ändert; Schlüssel nach dem Aufbau. Nachher: `update` 4 µs, Takt 0,14 ms, Bibliothek in 1 von 50 Takten neu gezeichnet.
- Tests: mlwin `library_not_rebuilt_without_change`; Messung `library_frame_times` (ignoriert, von Hand).

## BUG-043: Skin-Editor: Bedienung reagiert schlecht
- Status: behoben (F6b, t09-f6b; gemeldet vom Projektinhaber am 2026-12-23, Testversion 0.8.0, Skin Pandemic, vermutlich auch andere Skins)
- Komponente(n): apps/jam-skin-editor
- Symptom: Reagiert in vielen Bereichen schlecht; Mouseover-Rückmeldung fehlt; Doppelklick auf ein Skript öffnet den Skript-Editor nicht (nur Enter/Strg+T).
- Ursache: Es gab keine Rückmeldung unter der Maus; Doppelklick in der Ressourcenliste war nicht belegt. Das Neuzeichnen ist nicht die Ursache: Mausbewegungen zeichneten nichts neu, kein Takt ohne Animation; ein Bild kostet 6 ms (Release, Testskin).
- Lösung: Rückmeldung unter der Maus (Zeilen in Baum, Ressourcen, Inspektor und Menüs, Knöpfe und Karten im Kopf, Rahmen um das Element der Vorschau); gezeichnet nur bei Wechsel. Doppelklick auf ein Bild öffnet den Textur-, auf ein Skript den Skript-Editor.
- Tests: jam-skin-editor `tests_f6b` (Rückmeldung, Doppelklick; Messung `editor_frame_times` ignoriert).

## BUG-044: `make ci` baute in jedem Lauf jam-net, jamplayer und Teile von rustls neu
- Status: behoben (verifiziert am 2026-12-24; zwei `make ci` hintereinander, im zweiten kein „Compiling“ im Bauschritt)
- Komponente(n): Makefile, tools/ci-run.sh, tools/wayland-test.sh
- Symptom: Jeder `make ci`-Lauf übersetzte ring, rustls, rustls-webpki, rcgen, jam-net und jamplayer neu (35–50 s), obwohl sich nichts geändert hatte.
- Ursache: zwei Dinge. (1) `$(REAP)` war `cargo run -q -p jam-reap --`; `cargo run` gibt dem gestarteten Programm `CARGO_PKG_NAME`, `CARGO_MANIFEST_DIR` usw. von jam-reap mit, und darunter gestartete cargo-Aufrufe galten damit als geändert gegenüber `clippy` (ohne jam-reap) – einzeln nachgestellt: `CARGO_PKG_NAME=jam-reap cargo test --workspace --no-run` baut dieselben sechs Crates neu. (2) Die Stufen mit Bildschirm riefen `cargo test -p jamplayer --test …` auf, die Unit-Tests `cargo test --workspace`; beim Wechsel wurden jam-net und jamplayer neu gebaut (das Programm `jamplayer` trägt keinen Hash im Namen).
- Lösung: `REAP` baut jam-reap und startet `target/debug/jam-reap` direkt (Umgebungen wie `CARGO=…` jetzt hinter `env` nach jam-reap); die Stufen mit Bildschirm nutzen `cargo test --workspace --test NAME` (auch `tools/wayland-test.sh`).
- Tests: Messung, `target/ci-logs/build.log` des zweiten Laufs ohne „Compiling“.

## BUG-045: Test `raw_mp3_segments_with_id3` (jam-net, HLS) schlägt zeitweise fehl
- Status: behoben (2026-12-24, F6c, Branch t09-f6c)
- Komponente(n): crates/jam-net (HLS, ID3-Titel je Abschnitt), crates/jam-audio (stream.rs, player.rs), Test crates/jam-net/tests/hls.rs
- Symptom: `titles.first()` ist „Ton - Stück 1“ statt „Ton - Stück 0“.
- Ursache: Echter Fehler – der Titel folgte dem *gelesenen*, nicht dem hörbaren Abschnitt. `apply_titles` wertete die vom Dekoder verbrauchten Bytes aus; symphonia liest bis zu 32 KiB voraus, dazu kamen bis zu 16 dekodierte Blöcke und der Ausgabepuffer. Bei kurzen Abschnitten (Test: 1 s, 8 kbit/s) war der Titel so um einen ganzen Abschnitt zu früh. Ein zweiter Fehler zeigte sich beim Beheben: Beim Schließen des Dekoders (Stromende) wurde der Status entfernt, bevor der letzte Abschnitt hörbar war.
- Lösung: Byte-Marken bis zur Ausgabe: `SharedReader` liest höchstens 4 KiB je Aufruf und zählt; jeder dekodierte Block trägt den Bytestand (`Block::Samples(_, mark)`), der Player legt ihn mit der Ausgabe-Position ab (`byte_marks`) und meldet ihn über `OpenedStream.played`, sobald das Sample hörbar ist (`update_audible`). jam-net wendet Titel nach dem gemeldeten Stand an (ohne Player wie bisher nach dem gelesenen). Der Status bleibt nach dem Schließen bestehen, bis der nächste Strom schließt (Rückfrage 429).
- Tests: hls.rs `raw_mp3_segments_with_id3` verschärft statt aufgeweicht: Wiedergabe annähernd in Echtzeit (10 ms je Block), jeder Titel muss in seinem Abschnitt ±0,35 s hörbar sein (vorher nur „erster Titel = Stück 0“); 25 von 25 Läufen grün, die HLS-Datei 5 von 5.

## BUG-046: Radio/HLS: ID3-Block mit ungültigem erweitertem Kopf lässt den Titel-Leser abstürzen
- Status: behoben (verifiziert am 2026-12-24, H1, Branch t10-h1)
- Komponente(n): crates/jam-net/src/id3.rs (`artist_title`, `display`)
- Symptom: H1-Fund (Ziel `tags-id3`): Panik „attempt to add with overflow“; im Release-Bau Index-Panik. Betroffen: ID3-Blöcke in HLS-Segmenten (Titelanzeige des Senders) – der Radio-Thread endete.
- Ursache: Ein erweiterter v2.4-Kopf mit ungültiger Länge (Bit 7 gesetzt) setzt die Leseposition auf `usize::MAX` (sättigend); die Schleifenbedingung `i + 10 <= end` lief über.
- Lösung: Bedingung ohne Addition (`end.checked_sub(i)` ≥ 10).
- Tests: `id3::tests::huge_extended_header_does_not_panic` (v2.4 und v2.3).

## BUG-047: M3U/PLS: Dauer „inf“ oder riesige Zahl bringt das Laden der Playlist zum Absturz
- Status: behoben (verifiziert am 2026-12-24, H1, Branch t10-h1)
- Komponente(n): crates/jam-playlist/src/formats/m3u.rs, pls.rs
- Symptom: H1-Fund (Ziel `playlist`, M3U im ersten, PLS im zweiten Lauf): Panik „cannot convert float seconds to Duration“ beim Öffnen einer M3U mit `#EXTINF:inf,…` bzw. einer PLS mit `LengthN=inf` oder einer riesigen Zahl (auch Radio-Listen aus dem Netz).
- Ursache: `Duration::from_secs_f64` gerät bei unendlichen oder zu großen Werten in Panik.
- Lösung: `Duration::try_from_secs_f64`; ungültige Dauer = keine Angabe.
- Tests: `m3u::tests::huge_durations_are_ignored`, `pls::tests::huge_lengths_are_ignored`. Bei der Durchsicht ebenso abgesichert: MIDI-Dauer, Spulbefehl der Terminal-Oberfläche.

## BUG-048: CUE: riesige Minutenzahl in `INDEX` lässt das Lesen abstürzen
- Status: behoben (verifiziert am 2026-12-24, H1, Branch t10-h1)
- Komponente(n): crates/jam-playlist/src/formats/cue.rs (`parse_time`)
- Symptom: H1-Fund (Ziel `playlist`): Panik „attempt to multiply with overflow“ (Release: falsche Zeit durch Umbruch).
- Ursache: `(m * 60 + sec) * 75 + f` und `frames * 1e9` ohne Überlaufprüfung.
- Lösung: geprüfte Rechnung; Überlauf = keine Zeit.
- Tests: `cue::tests::time_format` (erweitert).

## BUG-049: DSDIFF mit riesiger Chunk-Länge: Absturz beim Lesen (Tags, Dekoder)
- Status: behoben (verifiziert am 2026-12-24, H1, Branch t10-h1)
- Komponente(n): crates/jam-tags/src/dsd.rs (`dff_chunks`, `parse_dff`)
- Symptom: H1-Fund (Ziele `tags-file`, `decoder`): Panik „attempt to add with overflow“; im Release-Bau Umbruch der Leseposition (erneutes Lesen am Dateianfang, im ungünstigen Fall lange Schleife).
- Ursache: Nach einer Chunk-Länge nahe 2⁶⁴ ist die Position `u64::MAX` (sättigend); `pos + 12 <= end` lief über. Ebenso `12 + Formlänge`.
- Lösung: Bedingung ohne Addition, Formlänge sättigend.
- Tests: `dsd::tests::dff_huge_lengths_do_not_panic`.

## BUG-050: Bindungsausdruck mit tausenden Klammern: Stapelüberlauf beendet das Programm
- Status: behoben (verifiziert am 2026-12-24, H1, Branch t10-h1)
- Komponente(n): crates/jam-skin-engine/src/expr.rs (`Expression::parse`)
- Symptom: H1-Fund (Ziel `skin-expr`): „thread has overflowed its stack“, Abbruch des Prozesses (nicht abfangbar) beim Laden eines Skins mit einem solchen Ausdruck.
- Ursache: rekursiver Abstiegsparser ohne Tiefengrenze; Auswertung und Abbau des Baums sind ebenfalls rekursiv.
- Lösung: Tiefe höchstens 64 (`MAX_DEPTH`: Klammern, `not`, Vorzeichen, Funktionsaufrufe), höchstens 1024 zweistellige Operationen (`MAX_NODES`); darüber Fehler „zu tief geschachtelt“ bzw. „zu lang“ (der Skin meldet den Ausdruck wie andere fehlerhafte).
- Tests: `expressions.rs` `deep_and_long_expressions_are_errors`.

## BUG-051: lofty 0.26.0: Überlauf bei DSF mit riesiger Dateigrößenangabe (Fremd-Crate)
- Status: umgangen (2026-12-24, H1/H2, Branch t10-h1); Fehlerbericht vorbereitet, nicht gesendet
- Komponente(n): lofty 0.26.0 `dsf/properties.rs:191` → `util/math.rs` `div_round`; Aufrufer crates/jam-tags/src/fileinfo.rs, rating.rs
- Symptom: H1-Fund (Ziel `tags-file`): Panik „attempt to add with overflow“ im Entwicklungsbau (Tests, Fuzzing). Im Release-Bau keine Panik, nur eine falsche Gesamtbitrate.
- Ursache: `total_file_size.saturating_mul(8)` ergibt `u64::MAX`, `div_round` addiert dann `rhs / 2`.
- Lösung: Aufrufstelle abgeschottet (`jam_core::guard` in `fileinfo::read`, `read_rating`, `lyrics::sylt`): Panik → Fehler bzw. keine Angabe. In der Harness als bekannt geführt (`jam_fuzz::KNOWN_THIRD_PARTY`). Bericht für den Autor: `docs/upstream/lofty-0.26-dsf-div-round.md` (Rückfrage 439).
- Tests: `dsd::tests::dsf_huge_size_field_is_caught`.

## BUG-052: symphonia 0.6.1: Überläufe bei AIFF (Kanalzahl) und FLAC (Mitte/Seite) (Fremd-Crate)
- Status: umgangen (2026-12-24, H1/H2, Branch t10-h1); Fehlerbericht vorbereitet, nicht gesendet
- Komponente(n): symphonia-format-riff 0.6.1 `common.rs:215` (`FormatPcm::make_packet_info`), symphonia-bundle-flac 0.6.1 `decoder.rs:73` (`decorrelate_mid_side`); Aufrufer crates/jam-audio/src/decoder.rs
- Symptom: H1-Funde (Ziel `decoder`, zweiter Lauf): Panik „attempt to multiply/add with overflow“ im Entwicklungsbau beim Erkennen einer AIFF mit absurder Kanalzahl bzw. beim Dekodieren einer beschädigten FLAC-Spur in MKA. Im Release-Bau Umbruch (falsche Paketgröße bzw. Samples), keine Panik. Engine und Konverter waren über ihre Abschottung schon geschützt, die übrigen Nutzer von `FileDecoder` (z. B. Analyse) nicht.
- Ursache: `(bits / 8) * Kanäle` als u16; `mid + side` als i32.
- Lösung: `FileDecoder::open`, `from_source`, `decode_next`, `seek_frame`, `seek` selbst abgeschottet (`jam_core::guard_result` → `AudioError::Decode`), gilt damit für alle Nutzer. In der Harness als bekannt geführt (`KNOWN_THIRD_PARTY`, jetzt je Datei und Zeile). Bericht: `docs/upstream/symphonia-0.6-overflows.md` (Rückfrage 439).
- Tests: engine.rs `aiff_with_absurd_channel_count_is_an_error`; Regressionskorpus `testdata/own/fuzz/` mit allen Funden (jam-fuzz `findings_do_not_panic`).

## BUG-053: `make ci`: alle drei `gui-player`-Teile scheitern mit „Connection refused“ zum Xvfb
- Status: abgesichert (2026-12-24, H5b, Branch t10-h5b); Ursache nicht reproduzierbar
- Komponente(n): tools/ci-run.sh (Stufen `gui-player-*`, `gui-editor`, `desktop`)
- Symptom: Erster `make ci` beim Abschluss von H5/H6: In allen drei Teilen der jamplayer-Oberflächentests scheiterten die späteren Tests mit „Connection refused“ (`RustConnection::connect(None)` in gui.rs), die früheren liefen. `make test-gui` allein und ein zweiter `make ci` waren grün. Die Protokolle des Laufs sind vom grünen Lauf überschrieben.
- Ursache: Nicht reproduziert: drei Läufe der drei Teile mit dem alten Skript, zwei davon während eines Release-Baus des ganzen Arbeitsbereichs (Last), alle grün. „Connection refused“ statt „No such file“ heißt: Der Socket `/tmp/.X11-unix/X<n>` lag noch, der Server dahinter war weg (Xvfb mit SIGKILL beendet oder abgestürzt, bei einem regulären Ende räumt Xvfb den Socket ab). Dass alle drei Teile zugleich betroffen waren, spricht für eine gemeinsame äußere Ursache (Last nach 200 s Bauen, Speicher, ein gleichzeitiger Lauf in einer anderen Arbeitskopie). Gefunden dabei: `xvfb-run -a -n N` wertet `-a` vor `-n` aus und nimmt N ungeprüft; jede Arbeitskopie benutzte dieselben Nummern (90 + 10·Stufe), freie Nummern wurden nur gesucht, wenn Xvfb gar nicht startete.
- Lösung: Jede Stufe mit Bildschirm startet ihr Xvfb selbst mit `-displayfd` (Xvfb wählt eine freie Nummer, kein Wettlauf). Die Oberflächentests laufen einzeln (Testprogramm direkt, im Paketverzeichnis wie bei cargo); vor jedem Test wird geprüft, ob Xvfb lebt und sein Socket da ist, sonst Neustart. Scheitert ein Test und ist Xvfb danach weg, wird er nach dem Neustart einmal wiederholt (Vermerk „BUG-053“ im Protokoll der Stufe); scheitert er bei laufendem Xvfb, ist es ein Fehler wie bisher. Kein Test wurde geändert oder gelockert.
- Tests: Probe mit SIGKILL an das Xvfb eines Teils mitten im Lauf (Socket bleibt liegen wie im Fehlerfall): Neustart erkannt, der betroffene Test (`podcast_subscribe_stream_resume`) wiederholt und grün, die übrigen laufen auf dem neuen Xvfb; `make test-gui` und `make ci` grün, gleiche Zahl Tests je Teil (11/10/11, Editor 6).

## BUG-054: Oberflächen-Unit-Tests prüfen den Wiedergabezustand zu früh (zeitweise rot in `make ci`)
- Status: behoben (verifiziert am 2026-12-24, H5e/H7, Branches t10-h5e und t10-h7)
- Komponente(n): Tests in apps/jamplayer/src/skinwin.rs (`delete_sort_and_bookmark_menus`), apps/jamplayer/src/plmisc.rs (`undo_redo_menu_and_keys`)
- Symptom: In `make ci` (`LANG=C.UTF-8`, alle Kerne belegt) gelegentlich rot: „aktueller Titel“ noch Titel 1 statt des neuen (auch auf dem Stand vor H5e, 1 von 6 Läufen), bzw. „Wiedergabe nicht unterbrochen“ mit Zustand ≠ `Playing`.
- Ursache: Kein Fehler im Programm. Titelwechsel und Zustand meldet der Wiedergabe-Faden asynchron; die Tests prüften sofort nach dem Befehl, unter Last stand die Meldung noch aus.
- Lösung: Die Tests warten bis zu 5 s auf die Meldung (mit `update()`), prüfen danach unverändert streng; ein echter Halt oder falscher Titel bleibt rot. Programmcode unverändert.
- Tests: jamplayer-Unit-Tests 8-mal hintereinander grün (196 Tests), `make ci` grün.
- Nachtrag R8 (Antwort 492–497, Branch t11-r8): `delete_sort_and_bookmark_menus` war in R4 unter Last erneut zeitweise rot (allein grün). Ursache wie oben: außer der schon abgesicherten Stelle prüfte der Test den aktuellen Titel auch direkt nach `PlayEntry(0)` und nach dem Lesezeichen auf eine neue Datei sofort. Lösung: alle drei Prüfungen über eine Hilfsfunktion, die bis zu 5 s auf die Meldung wartet; danach unverändert streng. Programmcode unverändert. Tests: jamplayer-Unit-Tests 3-mal hintereinander grün (205 Tests), `make ci` grün.
- Nachtrag N4 (0.14.1, Branch t141-n4): `delete_sort_and_bookmark_menus` war in `make ci` erneut rot. Diesmal stand nach dem Lesezeichen auch nach 5 s Warten noch Titel 0 da, vorher einmal Titel 3 statt 2. Dazu kam `playback_shortcuts` („Strg+→: nächster Titel“: vorher und nachher Eintrag 2). Unter Last reproduziert: Skript mit 16 Rechenprozessen, die zwei Tests 40-mal, 8 Läufe rot. Ursache, wieder kein Fehler im Programm, sondern im Testaufbau `playlist_window`:
  (1) Die Ausgabe des Offline-Players wurde nie gelesen (`mem::forget`). Nach dem ersten vollen Puffer (1 s, zwei Titel) erreichte deshalb kein neuer Titel mehr die Ausgabe, und es kam kein `TrackStarted`. Kam der Sprung zum Lesezeichen, bevor die Engine etwas geschrieben hatte, lag die Marke des neuen Titels bei 0 und wurde gemeldet; sonst nie. Das Ergebnis hing also davon ab, wie weit der Engine-Faden war.
  (2) Das Lesezeichen lag bei 2 s in einem 0,5 s langen Titel. Spulen hinter das Ende geht wie vorgesehen zum nächsten Titel weiter (daher Titel 3).
  (3) `playback_shortcuts` prüfte die Navigation, die dem vorauslesenden Decoder folgt, statt des hörbaren Titels.
  Den Verdacht auf `Session::set_mode` (BUG-092) und auf N2/N3 habe ich geprüft: nicht beteiligt. `PlayEntry(0)` ist vor dem Laden des Lesezeichens abgeschlossen, und späte Meldungen zu alten Kennungen verwirft `Session` (`tags.retain`).
  Lösung: `playlist_window` bekommt eine Testausgabe `idle_output`. Sie spielt nichts ab, verwirft aber wie ein Gerät die nach Laden, Spulen oder Weiter veralteten Samples. Sie endet mit dem Fenster. Das Lesezeichen liegt in der Titelmitte (0,25 s). Beide Tests prüfen den hörbaren Titel über die gemeinsame Wartehilfe `current_becomes`. Dieselbe Wettlaufart trat in der Schleife auch bei `repeat_and_shuffle_apply_at_once` auf (BUG-092; der Decoder war zwischen zwei Lesungen einen Titel weiter). Der Test vergleicht jetzt je mit dem Stand nach der Aktion: eingereiht = aktuell bei Titelwiederholung, sonst gleich dem Plan. Programmcode unverändert.
  Tests: dieselbe Lastschleife 0 von 80 rot; alle jamplayer-Unit-Tests 15-mal unter Last; `make ci` dreimal hintereinander grün.

## BUG-055: Playlist-Detailinfo beim Überfahren zeigt das Cover des laufenden Titels statt des überfahrenen
- Status: behoben (verifiziert am 2026-12-24, R2c; vom Projektinhaber mit AimpModern in 0.11.0 bestätigt: „Schnellinfo sieht im Moment ok aus“)
- Komponente(n): Playlist-Fenster, Hinweis/Detailinfo beim Überfahren mit der Maus [UNBESTÄTIGT: genaue Stelle]
- Symptom: Fährt man im Playlist-Editor mit der Maus über einen Eintrag, erscheint die Detailinfo. Das Bild darin ist immer das Cover des gerade spielenden Titels, nicht das des Eintrags unter dem Mauszeiger.
- Erwartet: Bild (und Angaben) des überfahrenen Eintrags; ohne eigenes Cover ein Platzhalter bzw. kein Bild, nicht das laufende Cover.
- Ursache: offen; vermutlich ist die Cover-Quelle der Detailinfo an die Wiedergabe gebunden statt an den Eintrag [UNBESTÄTIGT].
- Nachtrag Projektinhaber (2026-12-24): Skin **AimpModern.acs4**; ein Titel aus der Playlist „Default“ läuft; die falsche Schnellinfo erscheint beim Überfahren von Einträgen der Playlists **„Radio“** und **„Podcasts“** (Einträge ohne Bezug zum laufenden Titel).
- Spec-Team (2026-12-24): mit M5, Messa und Deep Dark nicht nachgestellt – in einer Playlist mit Dateien (eingebettetes Cover, Ordnerbild, ohne Cover) und mit einem Sender-Eintrag (URL) zeigt die Schnellinfo jeweils den überfahrenen Eintrag bzw. den Platzhalter, auch in 0.10.0. Nicht geprüft: überfahrene Playlist ≠ spielende Playlist (Radio-/Podcast-Playlist sichtbar, Titel aus „Default“ läuft), Podcast-Folgen, und AimpModern (Datei liegt dem Spec-Team nicht vor). Vermutung [UNBESTÄTIGT]: Zuordnung von Eintragsindex/Playlist beim Überfahren einer nicht spielenden Playlist, oder Cover-/Logo-Rückfall für Sender und Folgen auf das laufende Cover.
- Befund R1: Bindet die Schnellinfo (Formular `QFI`) Cover, Name und Bewertung an `prvQFI.*`, zeigt JamPlayer die Angaben des überfahrenen Eintrags (ohne eigenes Cover den Platzhalter); der Fehler tritt also nur bei einer anderen Bindung bzw. einem anderen Fenster auf. `--skin-report` listet jetzt die Bindungen der Schnellinfo („Schnellinfo (QFI): Bindungen“), damit das Spec-Team die Quellen in M5 nennen kann.
- Lösung (soweit R1): `acPlayableFileShowFileInfoAtCursor` (Schnellinfo der laufenden Datei an der Maus, Rückfrage 490), Aktion `prvQFI.FileName` (Ordner öffnen, Rückfrage 486), weitere Pins `prvQFI.Bitrate/SampleRate/BitDepth/Source/Duration`.
- Tests: formwins.rs `quick_info_shows_cover_of_hovered_entry`, `quick_info_of_playing_file_and_r2_menus`; skinreport.rs `report_on_m5_pattern`.
- Befund R2c: Index-Zuordnung (`hover.shown` → `st.playlist`, die angezeigte Playlist; `playlist_current` dort `None`) und `hover.playing` (nur bei `acPlayableFileShowFileInfoAtCursor`) sind richtig. Nachgestellt wurde der Fehler mit einer Schnellinfo, deren Cover/Name an `prvPlayingFileInfo` gebunden ist: dann erscheint beim Überfahren jedes Eintrags das laufende Cover. Außerdem nahm das Cover der Schnellinfo für Sender und Podcast-Folgen nur den Dateiweg (für URLs ohne Bild, also Platzhalter), Logos und Podcast-Bilder fehlten.
- Lösung (R2c): (a) Im Formular `QFI` werden Bindungen an `prvPlayingFileInfo` beim Laden auf `prvQFI` umgestellt (`Form::rebind_source`, Rückfrage 498); (b) Cover der Schnellinfo über `entry_cover`: Podcast-Folge → Cover der geladenen Datei, Bild der Folge, Bild des Podcasts; Sender → `rbrowser::stream_logo`; Datei → eingebettet/Ordnerbild; sonst Platzhalter, nie das laufende Cover (Rückfrage 501).
- Tests (R2c): formwins.rs `quick_info_in_other_playlist_never_shows_playing_cover` (Titel aus „Default“ mit rotem Cover spielt; Playlist „Radio“ mit Sender, Podcast-Folge eines Abos und Datei ohne Cover; je Eintrag Platzhalter und nicht der laufende Name; mit `prvQFI`- und mit `prvPlayingFileInfo`-gebundener Schnellinfo – Letztere war ohne die Umstellung rot).

## BUG-056: Skins M5, Deep Dark und Messa: Darstellungs-/Bedienprobleme
- Status: behoben (verifiziert vom Spec-Team am 2026-12-24: M5 Symbolknöpfe/Bericht nach R2/R2b; Messa und Deep Dark nach R2c/R2d, Sichtprüfung gegen AIMP)
- Komponente(n): Skin-Engine (ACS5) [UNBESTÄTIGT]
- Symptom: Beim Testen der Skins „M5“, „Deep Dark“ und „Messa“ bestehen laut Projektinhaber „noch einige Probleme“. Was genau falsch ist, steht noch aus.
- Erste Befunde (Spec-Team, `--skin-report`, Stand 0.10.0): 11 Warnungen – Ausdrücke mit Vergleichen innerhalb von `AND` werden abgelehnt (`Value > 0 AND Value < 39` in „SizeAnimTimer1/2“, `Value1 = 0 AND Value2 = 2 AND Value3 = 0` im Provider „VisWaveSeekBar“, je in Hauptformular, `ml`, `playlistframe`), dadurch Animationen und Wellenform-Suchleiste ohne Wirkung; Sichtbarkeit nach `acPlayerRadioCapture.State` und `TrayControl.State` nicht angeboten; nicht unterstützte Aktionen `TrayControl.MinimizedToTray`, `ShowHideArt3.Position`, `NewCustomContextMenu1.ContextMenu`, `acPlayableFileShowFileInfoAtCursor`, `prvQFI.FileName`; unbekannte Menüs `pmNewPlaylist`, `pmPlaylistTabs`, `pmTray`, `CopyToClipboardContextMenu`. Die Schnellinfo (Formular `QFI`, `prvQFI.*`) hängt mit BUG-055 zusammen. Umsetzung: PLAN R1/R2.
- Lösung (R2): (a) Ausdrücke nach `skin-binding-expressions.md` v0.2: scheitert die Pascal-Rangfolge, ein zweiter Versuch mit Vergleichen vor `AND`/`OR`/`XOR` (keine Warnung, Hinweis im `--skin-report`); (b) Quellen `acPlayerRadioCapture.State/Flashing/RecordingFileName`, `acPlayerStop.Flashing`, `acPlayerPauseOnNextTrack.State/Flashing`, `prvScheduler.Flashing`, `TrayControl.State`, `prvPlayerState.TrackDuration/TrackPosition/TrackSelection` (Zahl), `prvPlaylistManager.ActivePlaylistName` (Text) mit Ruhe- und Live-Werten, damit auch `Notificator.Result`/`RadioCaptureStatusHelper.Result` (Concatenator) einen Wert haben (Rückfrage 487); (c) `TrayControl.MinimizedToTray`, `<Zähler>.Position` als Pin-Schreiben (Rückfrage 488), `<CustomContextMenu>.ContextMenu` als Menü; (d) Menüs `pmNewPlaylist`, `pmPlaylistTabs`, `pmTray`, `CopyToClipboardContextMenu` mit eigenen Inhalten (Rückfrage 489).
- Tests: expressions.rs `relaxed_precedence` (Testfall 5), pins_h5c.rs `counter_position_and_custom_menu`, skinreport.rs `report_on_m5_pattern` (Muster-Skin `testskin::skin_r2`: 0 Warnungen, keine nicht unterstützte Aktion außer dem absichtlich fehlenden `acQueueManager` des Grund-Testskins, keine unbekannten Menüs, keine Quelle ohne Wert), formwins.rs `quick_info_of_playing_file_and_r2_menus`.
- Zweiter Befund (Spec-Team, Sichtprüfung 2026-12-24): Die Transport- und weitere Symbolknöpfe von M5 erscheinen als **Kästchen** statt als Symbole. Ursache: Regel `skin-text.md` §5 (Kürzung zu „…“ bei Schatten), die das Verhalten von AIMP **unter Wine** nachbildet; die Symbole sind in der eingebetteten Schrift `Segoe Fluent Icons` vorhanden (z. B. U+F5B0, U+F8AD). Abhilfe: Spec v0.21 (Ein-Zeichen-Beschriftungen nie kürzen), PLAN R2b.
- Die Schnellinfo von M5 zeigt im heutigen Stand (und schon in 0.10.0) das Cover des überfahrenen Eintrags (geprüft mit eingebetteten Covern, Ordnerbildern und ohne Cover); BUG-055 ist mit M5 nicht nachgestellt – vermutlich betrifft er Deep Dark oder Messa.
- Lösung (R2b, Branch t11-r4, `skin-text.md` v0.21): Button-Beschriftungen aus einem Zeichen werden nie gekürzt; passt das Zeichen nicht, wird es mittig gezeichnet und auf das Textrechteck beschnitten, mit Schatten (Rückfrage 497). Test: text.rs `case21_button_single_char_symbol_font` (eigene Symbolschrift, Knopf 26 px, Schatten Blur 8). Sichtprüfung an M5 durch das Spec-Team ausstehend.
- Hinweise: M5 liegt in der Referenzumgebung (`testdata/thirdparty/skins/unz/1246/M5.acs5`); „Deep Dark“ und „Messa“ liegen dort nicht vor. Das Spec-Team vergleicht M5 mit AIMP (`--skin-report`, Bildschirmfotos) und trägt die Einzelfehler hier nach.

## BUG-057: SIGTERM/SIGINT beenden den Player ohne Speichern
- Status: behoben (verifiziert am 2026-12-24, R3, Branch t11-r1)
- Komponente(n): apps/jamplayer (Programmende)
- Symptom: Strg+C im Terminal oder `kill` (SIGTERM, etwa beim Abmelden/Herunterfahren) beenden den Prozess sofort mit der Standardwirkung des Signals. Sitzung und Bibliothek werden nicht gespeichert; Änderungen seit dem letzten Speichern gehen verloren. Die Datenbank bleibt dank Transaktionen heil, Nebendateien (`-journal`, `-wal`, `-shm`) bleiben liegen.
- Erwartet: Wie Schließen über das Fenster: Sitzung speichern, WAL übertragen, sauber beenden; ein zweites Signal beendet sofort.
- Ursache: Keine Signalbehandlung (unser Code ist `forbid(unsafe_code)`; braucht eine sichere Kapselung, etwa ein Crate mit Signal-Pipe).
- Lösung: `apps/jamplayer/src/signals.rs` über `signal-hook` 0.3 (`flag::register_conditional_shutdown` vor `flag::register`, PLAN §3): erstes SIGTERM/SIGINT/SIGHUP setzt eine Marke; die Skin-Oberfläche beendet im nächsten Takt wie über das Fenster (auch mit „In den Infobereich schließen“), danach Speichern und Abschluss der Datenbank wie bisher; Terminal-Oberfläche und Zeilen-Wiedergabe ebenso, die Terminal-Wiedergabe überträgt jetzt auch das WAL (`state::finish`). Zweites Signal: sofort, Exit 130 (Rückfrage 491).
- Tests: gui.rs `sigterm_saves_and_exits` (Xvfb: Start mit Titel, SIGTERM → Exit 0, Titel in der Datenbank, keine `-wal`/`-journal`-Reste); signals.rs `signal_list`.

## BUG-058: ACS4 Messa/Deep Dark: Startansicht weicht von AIMP ab (Playlist und Bibliothek sofort offen, breite Knopfleiste)
- Status: behoben (verifiziert vom Spec-Team am 2026-12-24 nach R2d: Deep Dark 700×190 mit kompakter Knopfgruppe, Spaltenköpfe wie AIMP; Messa wie AIMP)
- Komponente(n): ACS4-Formulare `PlaylistFrame`, `MusicLibraryFrame` (Andock-/Sichtbarkeitszustand beim ersten Start), Fenstergröße
- Beobachtet in AIMP (erster Start mit dem Skin, kein gespeicherter Zustand): **kompakte Ansicht** – Messa ca. 550×235, Deep Dark ca. 700×190; Playlist zugeklappt (erst der Knopf ≡ mit `PlaylistFrame.Visible` → `Action` klappt sie auf), Bibliothek verborgen (Knopf mit `MusicLibraryFrame.Visible` → `Action`); Deep Dark zeigt die Knopfgruppe `Button`…`Button6` (⏪ ■ ▶ ❚❚ ⏩, ohne Aufnahme-, Zeitplan- und A-B-Knopf).
- JamPlayer: Playlist (Messa) bzw. Bibliothek und Playlist (Deep Dark, Fenster 1046×602) sind sofort offen; Deep Dark zeigt die zweite Knopfgruppe `mwb…` (|◀ ■ ▶ ❚❚ ▶|, dazu `mwbRadioCap`, `mwbScheduler`, `mwbRepeatTrackPart` „A-B“).
- Hinweis: AIMP wandelt ACS4-Skins beim ersten Laden in ACS5 um (`Profile/Skins/<Name>.acs5`); unser `migrate` ergibt für Deep Dark dieselben Ressourcen und ein inhaltsgleiches `AIMPMainForm` – die Abweichung liegt also im Laufzeitzustand, nicht in der Umwandlung.
- Erwartet [UNBESTÄTIGT: Regel aus zwei Skins]: Beim ersten Start eines ACS4-Skins (kein gespeicherter Zustand) sind `PlaylistFrame` und `MusicLibraryFrame` nicht sichtbar, das Hauptformular hat seine Grundgröße; der Zustand wird danach je Skin gemerkt.
- Weitere Auffälligkeit Deep Dark: Spaltenköpfe der Bibliothek (`#`, `File Name`, `Title`, `Album`) klein und schwarz auf dunklem Grund, Gruppierungsliste mit hellem Balken. AIMP (verglichen 2026-12-24): helle Köpfe, Größe 17, dunkle Gruppierungsliste. Ursache: Umwandlung ACS4 → ACS5 stellt die Stilgruppen der Listen-Elemente in Layout-Dokumenten nicht um (Vergleich mit der von AIMP umgewandelten Datei) → `skin-migration.md` v0.5 §4.7, PLAN R2d.
- Lösung (R2d, zweiter Teil, `skin-migration.md` v0.5 §4.7, Rückfrage 503): `migrate` stellt an jedem `item`/`control` der Layout-Dokumente mit `StyleContent` die Gruppen um – alte `Style` → `_`, `StyleContent` → `Style` mit `BorderColor`, `BackgroundColor`, `BackgroundColorDisabled`, `RowColorText`, `RowColorDisabledText` am Ende; in `StyleFilterBox` `StyleButton/TextColor*` → `ColorText*`, `StyleTreeListBackground`/`StyleTreeListCheckBox` → `_`, `StyleTreeListContent` → `StyleTreeList` mit Farben und `CheckMark`. Tabelle und Baum lesen Schrift und Farben damit aus der neuen `Style`.
- Tests (R2d, zweiter Teil): jam-skin-format migrate.rs `list_styles_in_layouts` (eigenes ACS4-Muster, Struktur nach Umwandlung und nach Schreiben/Wiederlesen als ACS5, `ID` statt Wert); jam-skin-engine list_controls.rs `ml_table_uses_migrated_style_group` (Hintergrund aus der alten `ColorContent`, Kopfzeile mit Schrift 40 px – ohne Umwandlung beides nicht).
- Lösung (R2c, Rückfragen 499, 500): Skins mit `CompatibilityMode` 4 starten ohne gemerkten Zustand mit verborgenen eingebetteten `PlaylistFrame`/`MusicLibraryFrame` (Bibliotheksfenster zu) und in der Grundgröße (Startgröße minus Platz der eingeklappten Dock-Bereiche). `<Formular>.Visible` klappt auf bzw. zu, das Fenster wächst bzw. schrumpft entsprechend (eingebettete Bibliothek: `MusicLibraryFrame.Visible` geht an den Dock-Bereich statt an das Bibliotheksfenster). Sichtbarkeit und Fenstergröße werden je Skin-Dateiname gemerkt (`WindowLayout::skin_frames`), auch beim Skinwechsel. Native ACS5-Skins unverändert.
- Ob die zweite Knopfgruppe von Deep Dark (`mwb…`) mit eingeklappter Playlist verschwindet, hängt an den Bindungen des Skins; bitte bei der Sichtprüfung nachsehen.
- Sichtprüfung R2c (Spec-Team): Messa 550×235 wie AIMP; Deep Dark 190 hoch, aber 1046 statt 700 breit – dadurch bleibt `mwCaptionLayoutSwitcher` (`AutoHide`, Schwelle 900) sichtbar und die breite Knopfgruppe `mwb…` erscheint.
- Lösung (R2d, Antwort 500, Rückfrage 502): Grundgröße = Mindestgröße des Hauptformulars nach `SizeMinimal` (und Texturen) der sichtbaren Elemente ohne `AutoHide`, ohne die eingeklappten Dock-Bereiche – nicht mehr „Startgröße minus Dock-Bereiche“. Auf- und Zuklappen ändert nur die Höhe.
- Tests (R2d): winvis.rs `acs4_frames_start_compact_and_unfold` erweitert – Muster mit `InitialSize` 400 breit, Kopf `SizeMinimal` 200,40 und Container `Wide` (`AutoHide`, Schwelle 300): Start 200×40, `Wide` verborgen, Aufklappen nur in der Höhe; bei 400 Breite erscheint `Wide` (Gegenprobe).
- Tests: winvis.rs `acs4_frames_start_compact_and_unfold` (Muster `testskin::acs4_frames`: Kopf 200×40, Playlist 120 hoch in `laClient`, Bibliothek 80 hoch in `laBottom`, `ControlName`-Dock-Bereiche, Knöpfe `…Visible` → `Action`; Start 200×40, Aufklappen 200×160 und 200×240, Zuklappen, gemerkter Zustand beim nächsten Start, anderer Skin wieder kompakt, ACS5 unverändert); jam-session state.rs `window_layout_roundtrip` (mit `skin_frames`).

## BUG-059: Podcast-Test fand die Zeile der gestreamten Folge zeitweise nicht über den Titel
- Status: behoben (verifiziert am 2026-12-24, R4/R8, Branches t11-r4 und t11-r8)
- Komponente(n): Test apps/jamplayer/src/pcctl.rs (`progress_resume_sort_and_menus`)
- Symptom: In der vollen Testsuite (parallel, `make ci`) hatte die Playlist-Zeile der eben gestreamten Folge nach dem Stopp zeitweise nicht den Titel „Neue Folge“; der Test suchte die Zeile über den Titel und brach ab. Allein lief er grün.
- Ursache: Kein Fehler im Programm [Ursache aus dem Code erschlossen, nicht im Lauf gemessen]. Solange die Sitzung die gestreamte Folge als hörbar führt, setzt die Oberfläche deren Zeile mit den Angaben aus dem Strom auf (Titel, Sender; wie bei Internetradio, Y1). `stop()` wirkt asynchron: bis der Wiedergabe-Faden den Halt meldet, kann `update()` noch die aufgesetzte Zeile liefern; unter Last geschah das.
- Lösung: Der Test findet die Zeile über ihre Adresse (die Adresse der Folge), nicht über den angezeigten Titel; die Prüfung des Fortschritts („30 %“) bleibt unverändert streng (R4). In R8 nachgetragen und mit dem Nachtrag zu BUG-054 abgesichert.
- Tests: pcctl.rs `progress_resume_sort_and_menus`; jamplayer-Unit-Tests 3-mal hintereinander grün, `make ci` grün.

## BUG-060: AppImage: `kill <PID des AppImage>` beendet ohne Speichern (Signal wird nicht weitergereicht)
- Status: behoben in 0.12.0 (S5, 2026-12-24)
- Komponente(n): AppImage-Laufzeit (Elternprozess, startet `jamplayer` als Kind)
- Symptom: SIGTERM an die PID des AppImage-Prozesses beendet diesen; das Kind `jamplayer` speichert nicht (Exit 143, `-wal`/`-shm` bleiben, keine `settings.json`). Strg+C im Terminal (Signal an die ganze Prozessgruppe), Abmelden/Herunterfahren (Signal an alle Prozesse der Sitzung), `kill` an die PID von `jamplayer` und das .deb-Paket sind nicht betroffen: Dort wird geordnet beendet und gespeichert (geprüft).
- Ursache: Die AppImage-Laufzeit reicht Signale nicht an das Kind weiter [UNBESTÄTIGT: Verhalten der Laufzeit nicht im Einzelnen untersucht].
- Mögliche Abhilfe: `AppRun` als kleines Skript mit `exec`, oder das Kind beendet sich, wenn der Elternprozess verschwindet (Elternwechsel erkennen) – Entscheidung offen.
- Ursache (nachgestellt): `AppRun` führt bereits `exec` aus; der Elternprozess ist die AppImage-Laufzeit (Type 2), die `AppRun` als Kind startet und SIGTERM nicht weiterreicht. Eigenes Test-AppImage im Extrahier-Modus: die Laufzeit endet mit 143, das Kind läuft verwaist weiter (im FUSE-Modus verliert es zusätzlich das eingehängte Abbild).
- Lösung: Mit `APPIMAGE` beobachtet der Player seinen Elternprozess (alle 200 ms) und beendet sich bei einem Wechsel geordnet wie bei SIGTERM; die Programmdatei wird beim Start einmal ganz gelesen (Seiten-Cache), damit sie nach dem Aushängen lesbar bleibt (Rückfrage 507).
- Tests: signals.rs `parent_change_requests_exit`; gui.rs `appimage_parent_term_saves` (Elternprozess `sh` mit `APPIMAGE`, `kill` an ihn → Exit des Players, Sitzung gespeichert, keine `-wal`-Reste).

## BUG-061: Messa: Ausblenden der Playlist (`PlaylistFrame.Visible`) verkleinert das Hauptfenster nicht
- Status: behoben in 0.12.0 (S2, 2026-12-24)
- Komponente(n): ACS4-Dock-Bereiche, Fenstergröße (R2c/R2d)
- Symptom: Bei eingedockter Playlist blendet der Knopf mit `PlaylistFrame.Visible` → `Action` die Playlist aus, das Fenster bleibt aber so groß wie mit Playlist. Ebenso beim **Abdocken** der Playlist: Das Hauptfenster behält die Größe.
- Erwartet: Wie beim ersten Start (R2c/R2d): Ausblenden bzw. Abdocken verkleinert das Fenster um den Bereich der Playlist (nur in der Höhe), Einblenden bzw. Andocken vergrößert es wieder. [UNBESTÄTIGT: AIMP-Verhalten beim Abdocken; Spec-Team prüft]
- Ursache: Abdocken und Andocken setzten das Hauptfenster auf `InitialSize` statt um den Dock-Bereich zu verkleinern bzw. zu vergrößern. Das Ausblenden im eingedockten Zustand verkleinerte im eigenen Muster schon (R2c); ein Unterschied zu Messa ließ sich ohne den Skin nicht feststellen – abgesichert mit gemerktem Zustand (Neustart mit sichtbarer Playlist) [UNBESTÄTIGT: Sichtprüfung Messa].
- Lösung: ACS4: Abdocken verkleinert die Höhe um den Dock-Bereich (gemessen vor dem Abdocken), Andocken zeigt den Bereich und vergrößert um diese Höhe.
- Tests: winvis.rs `acs4_playlist_hide_detach_and_close`.

## BUG-062: Abgedockte Playlist: `PlaylistFrame.Visible` meldet „Fenster … wird noch nicht unterstützt“
- Status: behoben in 0.12.0 (S2, 2026-12-24)
- Komponente(n): `<Formular>.Visible` (H5d, Antwort 476), abgedockte Playlist (U6)
- Symptom: Ist die Playlist abgedockt, erscheinen beim Knopf ≡ im Player und beim Schließen-Knopf der abgedockten Playlist die Meldung „Hinweis: Fenster „PlaylistFrame.Visible“ wird noch nicht unterstützt (ignoriert)“; nichts passiert.
- Erwartet: `PlaylistFrame.Visible` blendet die abgedockte Playlist als eigenes Fenster aus bzw. ein (Zustand am Knopf); der Schließen-Knopf der abgedockten Playlist verbirgt sie.
- Ursache: `<Formular>.Visible` kennt nur eingedockte Bereiche und die festen Fenster (Equalizer, Infobox, Bibliothek), nicht die abgedockte Playlist.
- Lösung: Abgedockte Playlist mit Zustand „verborgen“: `PlaylistFrame.Visible` (Knopf im Player wie Schließen-Knopf der abgedockten Playlist) blendet ihr Fenster aus und ein; `PlaylistFrame.Visible` meldet dann 0 bzw. 1 (Zustand am Knopf). Andocken zeigt sie wieder.
- Tests: winvis.rs `acs4_playlist_hide_detach_and_close` (keine Meldung „nicht unterstützt“).

## BUG-063: Terminal-Oberfläche: bei Radiosendern fehlt der laufende Titel
- Status: behoben in 0.12.0 (S3, 2026-12-24)
- Komponente(n): apps/jamplayer/src/tui.rs
- Symptom: In der Terminal-Oberfläche wird bei einem Sender aus einer Playlist nur der Sender angezeigt, nicht der laufende Titel (Strom-Metadaten); die Skin-Oberfläche zeigt ihn.
- Erwartet: Titelzeile wie in der Skin-Oberfläche („Interpret – Titel“ aus dem Strom, darunter bzw. daneben der Sender).
- Ursache: Die Statuszeile nutzte nur den Namen des Eintrags.
- Lösung: Bei Sendern „Interpret – Titel“ aus `StreamTitle`, daneben der Sender (`icy-name`); ohne Titel im Strom der Sender.
- Tests: tui.rs `stream_title_and_station_in_status` (eigener ICY-Server auf 127.0.0.1 mit Titelwechsel); Strom-Tests über das gemeinsame Radio laufen nacheinander (Sperre `TEST_RADIO_LOCK`: Kennungen der Quellen zählen je Player von vorn und trafen sich bei gleichzeitigen Tests).

## BUG-064: „Als gehört markieren“ im Kontextmenü stellt die Sortierung der Playlist „Podcasts“ um
- Status: behoben in 0.12.0 (S7, 2026-12-24)
- Komponente(n): pcctl (Abgleich der Playlist „Podcasts“, R4/R5)
- Symptom: Nach „Als gehört markieren“ über das Kontextmenü ist die eingestellte Sortierung (z. B. nach Datum) nicht mehr wirksam.
- Erwartet: Die gewählte Sortierung (Einstellung aus R5) bleibt nach jedem Abgleich und jeder Markierung erhalten.
- Ursache: Mit der Datumssortierung (Einstellung R5) im Test nicht nachstellbar. Angenommen: eine andere Sortierung über das Menü wirkte nur einmal und fiel beim Abgleich nach dem Markieren auf die Datumsreihenfolge zurück [UNBESTÄTIGT, Rückfrage 508].
- Lösung: Zuletzt gewählte Sortierung der Playlist „Podcasts“ wird gemerkt und nach jedem Abgleich angewandt; „Umkehren“ dreht sie bzw. die Datumsreihenfolge; „nach Datum“ hebt sie auf.
- Tests: pcctl.rs `podcast_sort_kept_after_marking`.

## BUG-065: Musikbibliothek: Schriftfarben stimmen in mehreren Skins nicht
- Status: behoben in 0.12.0 (S10, 2026-12-24); fette Anfangsbuchstaben nicht nachgestellt (Rückfrage 509)
- Komponente(n): Bibliothekslisten (MLTable, MLGroupingTree), Stilgruppen (skin-migration v0.5 §4.7, skin-list-controls)
- Symptom: Die Schriftfarben der Bibliothek weichen in verschiedenen Skins ab. Welche Skins und welche Texte (Zeilen, Gruppen, Köpfe, ausgewählt) – Vergleich mit AIMP durch das Spec-Team.
- Befund Spec-Team (2026-12-24, Messa, Bibliothek mit 5 eigenen Titeln, AIMP vs. JamPlayer 0.11-Stand, Pixelwerte):
  - Tabellenzeilen: AIMP Text 0x808080 = `RowColorText` der `Style`-Gruppe des `MLTable` (4286611584); JamPlayer **schwarz** (≤ 0x19), kaum lesbar.
  - Gruppierungsbaum: Ordnerzeile AIMP 0x707070 = `RowColorText` des `MLGroupingTree` (4285558896); fokussierter Eintrag „(alle anzeigen)“ AIMP 0xD6D6D6 = `RowColorFocusedText`/`RowColorSelectedTextInactive` (4292269782); JamPlayer beides schwarz.
  - Zusätzlich zeichnet JamPlayer in den Spalten Interpret/Genre die **Anfangsbuchstaben der Wörter fett** („**J**am **T**est **B**…“); AIMP nicht. Vermutlich wird die Hervorhebung der Schnellsuche (`IncSearchColor*`) oder des Alphabet-Index ohne aktive Suche gezeichnet [UNBESTÄTIGT].
  - Umwandlung ist inhaltsgleich mit AIMP (`--write-acs5` vs. `Profile/Skins/Messa.acs5`, nach R2d): Die Abweichung liegt beim Zeichnen – die Listen nutzen die `RowColor*`-Eigenschaften der (umgewandelten) `Style`-Gruppe nicht bzw. fallen auf Schwarz zurück.
  - Bilder: `spec-ref/shots/ref-messa-lib.png` (AIMP), `spec-ref/shots/jam-messa-lib.png` (JamPlayer).
- Ursache: Baum und Tabelle zeichneten den Text in der Farbe der Schrift `Font`; die `RowColor*Text` der (umgewandelten) Stilgruppen wurden nicht gelesen.
- Lösung: Zeilentext `RowColorText`, fokussiert `RowColorFocusedText`, ausgewählt `RowColorSelectedText`/`…Inactive`, unter der Maus `RowColorHoveredText` (Wert oder `ID`; beim Baum auch `StyleTreeList`, auch unter `StyleFilterBox`); ohne sie wie bisher die Farbe der `Font`.
- Tests: list_controls.rs `library_rows_use_row_text_colors` (umgewandeltes ACS4-Muster).

## BUG-066: Deep Dark: Musikbibliothek und Equalizer lassen sich nicht öffnen (im Hauptmenü ausgegraut); Messa: Equalizer ebenso
- Status: behoben in 0.12.0 (S8, 2026-12-24)
- Komponente(n): Hauptmenü (Einträge Musikbibliothek/Equalizer), ACS4-Formulare
- Befund Spec-Team: Deep Dark und Messa enthalten **kein** Equalizer-Formular; die Bibliothek ist in Deep Dark als eingebetteter Bereich `MusicLibraryFrame` vorhanden (kein eigenes Fenster), in Messa offenbar als eigenes Fenster.
- Erwartet: (1) Menüeintrag „Musikbibliothek“ schaltet bei eingebetteter Bibliothek den Bereich `MusicLibraryFrame` (wie der Knopf mit `MusicLibraryFrame.Visible`). (2) Ohne Equalizer-Formular im Skin öffnet „Equalizer“ ein JamPlayer-eigenes Equalizer-Fenster (wie die übrigen eigenen Dialoge gezeichnet) statt ausgegraut zu sein [UNBESTÄTIGT: AIMP zeigt dann seinen eingebauten Equalizer; Spec-Team prüft].
- Lösung: Hauptmenü „Musikbibliothek“ schaltet bei eingebettetem `MusicLibraryFrame` den Bereich (wie der Knopf); ohne `EqualizerFrame` öffnet „Equalizer“ ein eigenes Equalizer-Fenster (owneq.rs, Rückfrage 506); beide Einträge nie ausgegraut.
- Tests: winvis.rs `acs4_menu_library_frame_and_own_equalizer`, owneq.rs `hit_areas`; angepasst eqwin.rs `restored_values_show_in_window`.

## BUG-067: Deaktivierte Einträge werden beim Zurückspringen nicht übersprungen
- Status: behoben in 0.12.0 (S9, 2026-12-24)
- Komponente(n): Wiedergabereihenfolge (vorheriger Titel), H5d/470
- Symptom: Beim Weiterschalten werden deaktivierte Einträge übersprungen, bei „Vorheriger Titel“ nicht.
- Erwartet: Auch „Vorheriger Titel“ (und Zurück im Zufallsverlauf, soweit nicht gerade gespielt) überspringt deaktivierte Einträge; nur ausdrückliches Starten (Doppelklick) spielt einen deaktivierten Eintrag.
- Lösung: `Navigator::previous` sucht rückwärts den nächsten nicht deaktivierten Eintrag (mit „Playlist wiederholen“ ringsum); im Zufallsverlauf werden deaktivierte übersprungen.
- Tests: order.rs `previous_skips_disabled_entries`.

## BUG-068: PipeWire zeigt die Wiedergabe als „PipeWire ALSA [jamplayer]“
- Status: behoben in 0.12.0 (S11, 2026-12-24; Rückfrage 510, Bestätigung am System mit PipeWire offen)
- Komponente(n): jam-audio (Ausgabe über ALSA → pipewire-alsa)
- Symptom: In PipeWire-Werkzeugen (Lautstärkeregelung, Patchbay) heißt der Strom „PipeWire ALSA [jamplayer]“.
- Erwartet: Anzeigename **„JAM|Player“** (Wunsch des Projektinhabers), passendes Symbol (`application.icon-name` = App-ID), Medienrolle Musik.
- Hinweise [UNBESTÄTIGT, vom Agenten zu prüfen]: pipewire-alsa übernimmt Knoteneigenschaften aus Umgebungsvariablen (`PIPEWIRE_ALSA` bzw. `PIPEWIRE_PROPS`, z. B. `application.name`, `node.description`, `media.role`); ein Setzen im eigenen Prozess ist in Rust 2024 `unsafe` (`set_var`) – daher vor dem Start setzen (Startskript/`AppRun`, .desktop-`Exec` oder Neustart des Prozesses mit gesetzter Umgebung) oder eine Schnittstelle mit Eigenschaften nutzen. Bei PulseAudio/ALSA ohne PipeWire darf nichts brechen.
- Ursache: Ohne eigene Eigenschaften benennt das ALSA-Modul von PipeWire den Strom nach dem Programmnamen.
- Lösung: `pwprops.rs` – beim Programmstart einmaliger Neustart (`exec`, gleiche PID) mit `PIPEWIRE_ALSA` (`application.name`/`node.description`/`media.name` = „JAM|Player“, `application.icon-name` = App-ID, `media.role` = Music), nur wenn die Variable fehlt; ohne `unsafe`.
- Tests: pwprops.rs `properties_and_restart_rule`.

## BUG-069: Anwendungsleiste zeigt unter Wayland das allgemeine Wayland-Symbol statt des JamPlayer-Symbols
- Status: behoben in 0.12.0 (S12, 2026-12-24; Rückfrage 511, Sichtprüfung offen)
- Komponente(n): jam-render/icon.rs (`app_id` = `io.github.blacki73.JamPlayer`), Pakete (.desktop, Symbole)
- Symptom: In der Anwendungsleiste erscheint ein Wayland-Symbol. Beobachtet mit dem **AppImage** (Rückmeldung des Projektinhabers); .deb nicht geprüft.
- Hinweise: Unter Wayland findet die Leiste das Symbol über die Desktop-Datei mit dem Namen der `app_id`. Zu prüfen [UNBESTÄTIGT]: (1) wird `xdg_toplevel.set_app_id` für alle Fenster tatsächlich gesendet (auch Nebenfenster, abgedockte Playlist)? (2) beim AppImage gibt es keine installierte Desktop-Datei – dann Symbol über das Protokoll `xdg-toplevel-icon-v1` (falls vom Compositor angeboten) oder einmalige, abschaltbare Desktop-Integration nach `~/.local/share/applications` und `~/.local/share/icons`; (3) .deb: Desktop-Datei und Symbole an den richtigen Orten.
- Ursache: Das AppImage bringt seine Desktop-Datei nur im eigenen Abbild mit; ohne installierte Datei findet die Leiste kein Symbol zur `app_id`. `app_id` war für alle Fenster gesetzt; das .deb installiert Desktop-Datei und Symbole richtig.
- Lösung: Fensterbild über `xdg-toplevel-icon-v1` (winit `with_window_icon`, nur Wayland); `deskint.rs` legt im AppImage ohne vorhandene Desktop-Datei eine eigene samt Symbolen unter `~/.local/share` an (abschaltbar, `appimage_desktop_integration`).
- Tests: deskint.rs `appimage_desktop_integration`, `places_from_env`; icon.rs `embedded_icons` (PNG-Dateien, Fensterbild).

## BUG-070: Geräteauswahl zeigt alle ALSA-Namen (rund 80 Einträge, viele doppelt oder unbrauchbar)
- Status: behoben in 0.12.0 (S13, 2026-12-24; Rückfrage 512) – gemeldet vom Projektinhaber am 2026-12-24, Stand 0.11.0; System mit PipeWire, pipewire-alsa/-pulse/-jack
- Komponente(n): jam-audio (Geräteliste), Einstellungen „Ausgabegerät“ (Aufklappliste, R6), `--list-devices`
- Symptom: Die Liste enthält ALSA-Erweiterungen (null, lavrate, samplerate, speexrate, speex, upmix, vdownmix, jack, oss), je Karte hw/plughw/hdmi/dmix/front/sysdefault/surround21…71/iec958/usbstream, und alle hw/plughw nochmals mit Kartennummer statt Kartenname (`CARD=0`, `CARD=2` …).
- Erwartet (Spec-Team):
  1. **Standardliste:** „Systemstandard“ (`default`), bei vorhandenem Soundserver „PipeWire“ bzw. „PulseAudio“ (`pipewire`/`pulse`, nur wenn vorhanden), dann **je Ausgang einer Karte genau ein Eintrag** mit lesbarem Namen „<Karte> – <Ausgang>“ (z. B. „Arctis Nova 7 – USB Audio“, „HD-Audio Generic – ALC1220 Analog“), intern `plughw:CARD=<Name>,DEV=<n>`.
  2. **Erweitert** (Schalter „Alle ALSA-Geräte anzeigen“ in den Einstellungen bzw. `--list-devices --all`): zusätzlich je Ausgang „direkt, bit-genau“ (`hw:`) mit Hinweis, dass der Ausgang dann für andere Programme gesperrt ist und am Soundserver vorbei läuft; danach alle übrigen ALSA-Namen wie bisher.
  3. Immer ausgeblendet: Einträge mit Kartennummer, wenn derselbe Ausgang mit Kartennamen vorhanden ist; `usbstream`; reine Eingabe-/Umwandlungs-Erweiterungen (`null`, `*rate`, `speex`, `upmix`, `vdownmix`) außer unter „Alle“.
  4. Ein gespeichertes Gerät, das nicht in der kurzen Liste steht, bleibt gültig und wird als eigener Eintrag gezeigt.
- [UNBESTÄTIGT] Eine echte PipeWire-Geräteliste (Senken mit ihren Beschreibungen) bräuchte eine eigene PipeWire-/Pulse-Ausgabe; vorgemerkt für später, nicht Teil dieses Fehlers.
- Lösung: `jam-audio/devices.rs` ordnet die Namen (Systemstandard, Soundserver, `plughw` je Kartenausgang, `hw`, Rest), blendet Kartennummern mit benanntem Gegenstück und `usbstream` aus; `short_list` für die kurze Liste mit gespeichertem Gerät; Schalter „Alle ALSA-Geräte anzeigen“, `--list-devices --all`.
- Tests: devices.rs `short_list_one_entry_per_output`, `all_list_direct_then_rest_without_duplicates`, `saved_device_outside_short_list_stays`; settingsctl.rs `device_options_short_all_and_saved`; settingswin.rs `device_all_toggle_and_direct_note`.

## BUG-071: Eigenes Equalizer-Fenster: Beschriftungen überlappen
- Status: behoben in 0.12.0 (S6, 2026-12-24)
- Komponente(n): apps/jamplayer/src/owneq.rs (eigenes Equalizer-Fenster, S8)
- Symptom: „Vorverst.“ ist abgeschnitten, „11.2k“ und „16k“ laufen ineinander (Sichtprüfung des Spec-Teams mit Messa).
- Ursache: Jede Frequenz hatte nur die Spaltenbreite des Schiebers (27 px), die Vorverstärkung 50 px; mit der Schrift des Skins reicht das nicht.
- Lösung: Frequenzen abwechselnd in zwei Zeilen, je zwei Spalten breit um den Schieber zentriert; Vorverstärkung mit eigener Fläche (88 px); Fenster 690×356 statt 640×340.
- Tests: owneq.rs `labels_do_not_overlap` (keine Überlappung, gemessene Textbreite passt, de/en), `hit_areas`.

## BUG-061 Nachtrag (2026-12-24, Prüfliste 0.12.0)
- Status: **wieder offen, teilweise**: Ausblenden über `PlaylistFrame.Visible` verkleinert das Fenster (verifiziert), **Abdocken** der Playlist verkleinert das Hauptfenster beim Projektinhaber aber weiterhin nicht (Messa).
- Behoben in 0.13.0 (D0a, 2026-12-25; Rückfrage 513): Ursache vermutlich die Mindestgröße des leeren Dock-Bereichs (im eigenen Muster nachgestellt); der leere Bereich wird verborgen. Abdocken durch Ziehen der Reiterleiste bzw. einer freien Fläche aus dem Hauptfenster.
- Tests: winvis.rs `acs4_drag_playlist_head_detaches_and_shrinks`, `acs4_playlist_hide_detach_and_close`.

## BUG-072: Abgedockte Playlist: Knopf „Vollbild/Maximieren“ vergrößert das Hauptfenster statt der Playlist
- Status: behoben in 0.13.0 (D0b, 2026-12-25; Rückfrage 514) – gemeldet vom Projektinhaber am 2026-12-24, Stand 0.12.0; Messa und Deep Dark
- Lösung: Die Fensterschicht wendet Minimieren/Maximieren aus der Antwort eines weiteren Fensters auf dieses an (`split_window_ops`).
- Tests: window.rs `extra_window_ops_stay_in_their_window`.
- Komponente(n): Fensteraktionen in abgedockten Formularen (U6), Aktion des Knopfs (vermutlich `Maximize`/`FullScreen` ohne Zielfenster)
- Symptom: Der Maximieren-/Vollbild-Knopf im Kopf der abgedockten Playlist wirkt auf das Hauptfenster.
- Erwartet: Fensteraktionen (Schließen, Minimieren, Maximieren/Vollbild, Verschieben, Größe ändern) wirken auf das Fenster, in dem der Knopf liegt; im eingedockten Zustand auf das Hauptfenster.

## BUG-073: Eigene Dialoge ohne Hover- und Klick-Rückmeldung
- Status: behoben in 0.13.0 (D0c, 2026-12-25; Rückfrage 515) – gemeldet vom Projektinhaber am 2026-12-24, Stand 0.12.0
- Lösung: `jam_ui::Interact` (Mauszustand je Fenster, Zustand je Rechteck, Neuzeichnen nur bei Wechsel) und `CtrlState`/`state_box`/`ui_button`/`input_box` mit Farben aus der Palette; in allen eigenen Dialogen des Players eingesetzt.
- Tests: interact.rs `states_follow_pointer`, `state_colors_and_ring`; settingswin.rs `hover_press_and_focus_feedback`.
- Komponente(n): eigene Oberflächen (Einstellungen, Equalizer-Fenster, Dialoge, Aufklapplisten und ihre Optionen, Reiter)
- Symptom: Knöpfe, Reiter, Aufklapplisten und deren Einträge zeigen weder beim Überfahren noch beim Drücken eine Veränderung – gilt für alle eigenen Dialoge.
- Erwartet: Zustände normal / Hover / gedrückt / deaktiviert / Tastaturfokus für alle Bedienelemente, Hover-Hervorhebung der Einträge in geöffneten Aufklapplisten, Farben aus dem Farbschema der eigenen Oberfläche (heller/dunkler als Grundfarbe, Akzent für gedrückt und Fokus).

## BUG-074: M5: Playlist lässt sich nicht abdocken
- Status: behoben in 0.13.0 (D0d, 2026-12-25; Rückfrage 513) – als Fehler bestätigt (Frage des Projektinhabers am 2026-12-24, Stand 0.12.0)
- Lösung: Abdocken durch Ziehen (wie D0a); mit Nachbarbereich neben der Playlist behält das Hauptfenster seine Größe, der leere Bereich wird verborgen, der Nachbar nimmt den Platz ein.
- Tests: winvis.rs `acs4_side_playlist_detach_keeps_size`.
- Befund Spec-Team (Skin-Daten): M5 nutzt wie Messa den Zustand `playlistframe.Docked` (Elemente nur im abgedockten Zustand sichtbar), die Playlist liegt in einer `LayoutDockSite` neben der Bibliothek. Ein Knopf mit Abdock-Aktion fehlt in beiden Skins. Ob und wie AIMP bei M5 das Abdocken anbietet, prüft das Spec-Team in der Referenzumgebung.

## BUG-075: Desktop-Test `mpris_single_instance_and_icon` scheitert gelegentlich an `_NET_WM_ICON`
- Status: behoben in 0.13.0 (2026-12-25) – beobachtet in `make ci` (Stufe desktop), Wiederholung grün
- Ursache: Der Test las das Fensterbild sofort, nachdem das Fenster sichtbar war; der Player setzt es kurz danach (Wettlauf im Test, kein Fehler des Players).
- Lösung: Der Test wartet bis zur Zeitgrenze auf die Eigenschaft.
- Tests: desktop.rs `mpris_single_instance_and_icon`.
- Komponente(n): Tests (tests/desktop.rs)

## BUG-076: Spaltenköpfe der Bibliothek und Suchhinweis auch bei deutscher Oberfläche englisch
- Status: behoben in 0.13.0 (2026-12-25; Rückfrage 524) – gemeldet vom Spec-Team (Sichtprüfung JAM Dark, auch Messa)
- Ursache: Die Vorgabe-Spalten der Tabelle (`ML_COLUMNS`) und der Hinweis des leeren Suchfelds sind Texte der Engine, nicht des Skins; sie waren fest englisch.
- Lösung: `jam_skin_engine::uitext` (Texte für alle Formulare, Vorgabe englisch); der Player setzt sie mit der Sprache (`i18n::set_lang`).
- Tests: i18n.rs `engine_texts_per_language`; uitext.rs `defaults_are_english`.
- Komponente(n): Skin-Engine (Bibliothekstabelle, `SearchEdit`), Player (Sprache)

## BUG-079: Schrift wirkt in vielen Skalierungsstufen pixelig (auch im Skin-Editor)
- Status: behoben auf t13-fix (2026-12-25) – gemeldet vom Projektinhaber (Prüfliste 0.13.0)
- Ursache: (a) Die Glättung richtete sich nach `gasp` bei der logischen Pixelgröße; kleine Schriften, die bei 100 % einfarbig gezeichnet werden (z. B. 11–13 ppem), blieben auch bei 130/150 % einfarbig – treppig. (b) Schriften mit eingebetteten Bitmaps hatten keinen Glyphenlauf und wurden aus dem 100-%-Bild hochgerechnet (Klötzchen). (c) Die Stiftlagen waren auf ganze logische Pixel gerundete gehintete Vorschübe, skaliert ergab das ungleiche Abstände.
- Lösung: Beim Zeichnen in skalierte Puffer gilt `gasp` bei der entstehenden Pixelgröße; der Glyphenlauf entsteht für jede Schrift mit Konturen (auch mit Bitmaps), die Stiftlagen ungerundet aus `hmtx`. Bei 100 % bleibt alles wie bisher.
- Tests: bestehende Text- und Skalierungstests (scaling_d6.rs, text.rs) unverändert grün; Sichtprüfung 100/130/150 %.
- Komponente(n): Skin-Engine (`text.rs`, `draw_mask`/`raster_device`)

## BUG-080: Seite „Über“ ohne Grafik
- Status: behoben auf t13-fix (2026-12-25) – Wunsch des Projektinhabers (Prüfliste 0.13.0)
- Lösung: Logo aus `assets/JAMPlayer-Logo.svg` ganz oben (40 px hoch); `make icons` rastert es als `packaging/common/icons/jamplayer-logo.png` (192 px hoch, scharf bis 480 %), der Player bindet es ein. `assets/JAMPlayerIcon.svg` bleibt unberührt.
- Tests: settingswin.rs `about_shows_logo`; jam-icons `committed_logo_is_current`.
- Komponente(n): Einstellungen (Seite „Über“), jam-icons

## BUG-081: Skin-Editor: keine Bildlaufleiste links, rechte Spalte fest, keine Schreibmarke im leeren Filter
- Status: behoben auf t13-fix (2026-12-25) – gemeldet vom Projektinhaber (Prüfliste 0.13.0)
- Lösung: Struktur- und Ressourcenliste mit Bildlaufleiste (Schieber ziehen, Klick daneben blättert seitenweise, Rad wie bisher); die Trennlinie zwischen Vorschau und rechter Spalte lässt sich ziehen (280 px bis Vorschau 160 px); das Filterfeld zeigt die Schreibmarke auch leer, sobald die Liste den Fokus hat. Die Breite wird nicht gespeichert (der Editor hat keine eigenen Einstellungen).
- Tests: tests.rs `filter_caret_when_empty`, `list_scrollbar_and_splitter`.
- Komponente(n): Skin-Editor (`app.rs`, `app/draw.rs`)

## BUG-082: M5: Abdocken hinterlässt eine durchsichtige Fläche im Hauptfenster; Bibliothek reagiert kaum
- Status: **teilweise behoben** auf t13-fix (2026-12-25) – gemeldet vom Projektinhaber (Prüfliste 0.13.0)
- Ursache (nachgestellt im eigenen Muster, ohne M5): Liegt der Dock-Bereich der Playlist als `laClient` in einem eigenen Behälter ohne Textur und die Bibliothek daneben als Randkind (`laRight`/`laLeft`), blieb nach dem Abdocken der leere Behälter stehen bzw. der Client-Platz leer – dort wurde nichts gezeichnet.
- Lösung: Beim Abdocken werden Elternbereiche, die dadurch leer sind und weder Textur noch Bedienelemente haben, mit verborgen (Andocken zeigt sie wieder). War das verborgene Objekt das Client-Kind und bleibt keines übrig, nimmt das innerste Randkind den frei gewordenen Platz ein (Befund Spec-Team: „die Bibliothek nimmt die frei gewordene Breite ein“).
- Offen: „Die Bibliothek reagiert größtenteils nicht“ ließ sich ohne den Skin nicht nachstellen; ob das nur die Fläche betraf, in die geklickt wurde (vorher leer), oder die Bibliothek allgemein, klärt Rückfrage 531.
- Tests: winvis.rs `acs4_nested_side_playlist_detach_fills` (Muster `FramesVariant::SideNested`).
- Befund Spec-Team (2026-12-25, Rückfrage 531): (1) eingebettete Bibliothek bleibt leer, obwohl Bibliotheksordner gesetzt sind (Messa mit eigenem Fenster zeigt die Titel); (2) Gruppierungswahl führt Beschriftung nicht nach („No grouping“ bleibt, englisch); (3) Escape schließt das Gruppierungsmenü nicht.
- Nachtrag Projektinhaber (2026-12-25): In der M5-Bibliothek reagieren **nicht**: die Reiter „Local files“, „Bookmarks“, „My Clouds“, „Podcasts“ und die **Spaltenköpfe** der Tabelle (Sortieren, Filterknopf). Es reagieren nur: Aufklappliste „No grouping“, der Menüknopf links daneben, das Suchfeld unten links und der Knopf „+“. Vermutung Spec-Team [UNBESTÄTIGT]: Treffer-/Eingabeprüfung erreicht Elemente in diesem verschachtelten Layout nicht (z. B. verdeckt durch einen darüberliegenden, durchsichtigen Bereich, oder Reiterleiste/Tabelle gelten als nicht aktiv, solange die Bibliothek leer ist).
- Ursache (N0, t14-n): Die gesamte Bedienung der Bibliothek (Laden der Ansicht, Reiter, Baum- und Tabellenklicks, Teiler, Bildlaufleisten, Gruppierungsmenü) hing am **eigenen Bibliotheksfenster**. Eingebettet in einen Dock-Bereich des Hauptfensters wurde keine Ansicht aufgebaut (Liste leer, Gruppierung ohne Wirkung, Beschriftung blieb die englische Vorgabe), und Klicks gingen nur an die allgemeine Formularbehandlung – deshalb reagierten nur Knöpfe mit eigener Aktion bzw. eigenem Menü (Gruppierung, Menüknopf, Suchfeld, „+“). Escape wurde bei offenem Popup-Menü nicht weitergegeben.
- Lösung (N0): Die Bibliothek arbeitet auf dem Formular, in dem sie gerade liegt (eigenes Fenster oder eingebettet, `ml_host`); eingebettet wird die Ansicht beim Start geladen und abgeglichen, Zeigerereignisse im Rechteck der eingebetteten Bibliothek gehen an die Bibliothekslogik (Reiter, Baum, Tabelle, Teiler, Bildlauf, Rad), Menüs öffnen am Hauptfenster. Escape schließt offene Popup-Menüs.
- Status N0: behoben auf t14-n (2026-12-25) für Leere, Gruppierung, Escape und Reiter. **Spaltenköpfe:** Sortieren bzw. Filtern über die Spaltenköpfe gibt es in JamPlayer bisher auch im eigenen Fenster nicht (die Spec beschreibt nur den Ruhezustand); Rückfrage 533.
- Spaltenköpfe (N6, t14-n6, nach `skin-library.md` v0.2 §3a / Antwort 533): Klick auf einen Kopf sortiert aufsteigend → absteigend → unsortiert (eine Sortierspalte, andere Spalte beginnt aufsteigend; Pfeil aus `ColumnHeaderSortingArrow`, sonst ein gezeichnetes Dreieck). Der Filterknopf (nur Spalten mit Filterknopf, §3.2) öffnet ein Menü mit „alle“, je Wert einem Kästchen (alphabetisch) sowie OK und Abbrechen; Kästchen schalten, ohne das Menü zu schließen. OK filtert, der Zähler folgt, das Symbol nimmt Einzelbild 1 (Akzentfarbe); Abbrechen, Escape und Klick daneben ändern nichts; „alle“ + OK hebt auf; der Filterknopf sortiert nicht. Zustand je Ansicht (Quelle, Gruppierung), in der Sitzung (`library_columns`). Eigenes Fenster und eingebettet. Offene Details (Bildfolge des Pfeils, Akzentdarstellung): Rückfrage 534.
- Tests (N6): mlwin.rs `column_headers_sort_and_filter`, `column_headers_embedded`; menu.rs `toggle_items_stay_open`; jam-session tests/state.rs `window_layout_roundtrip` (um `library_columns` erweitert).
- Bekannte Grenze: Tastatur und Schnellsuche-Tasten der Bibliothek wirken eingebettet noch nicht (nur im eigenen Fenster).
- Tests (N0): mlwin.rs `embedded_library_loads_groups_and_escape` (Muster `testskin::acs5_forms_embedded_ml`: Bibliothek mit Reiterleiste über Baum und Tabelle, unten im Hauptfenster eingebettet, Playlist daneben im selben Formular, kein eigenes Fenster) – Zeilen ohne Fenster, Gruppierungsmenü am Hauptfenster, Escape/Abbruch schließen es, Gruppierung „Interpret“ führt Beschriftung und Baum nach, Baumklick filtert, Reiterklick wählt die Quelle, Rad über der Tabelle geht an die Bibliothek.
- Komponente(n): Skin-Engine (Layout, `undock_hiding_site`, `docked_form_named`), Player (Abdocken, `mlwin.rs`, `skinwin.rs`)

- **Prüfung Spec-Team nach N0/N6 (2026-12-25, testversion-0.14 70f99cc, echtes M5):** unverändert – Bibliothek leer („0 / 00:00:00:00 / 0 B“), Klick auf Spaltenkopf „Titel“ ohne Wirkung, Reiter „Bookmarks“ ohne Wirkung, „No grouping“ bleibt. Ursache laut Skin-Daten: In M5 heißt das Bibliotheksformular **nicht** `MusicLibraryFrame`, sondern **`ml`** (`<form name="ml" master="AIMPMainForm">` in Schema.xml), eingedockt über eine `LayoutDockSite` des Hauptfensters (wie `playlistframe`). Darin: `control link="MLTable"` (in `mlTablePaneClient`), `control link="MLGroupingTree"` (in `mlTreePaneClient`), `LayoutSplitView` `mlClientArea`, `TabControl` `clfTabControl`, drei `SearchEdit`. Die Bibliothek muss also am Vorhandensein der Steuerelemente `MLTable`/`MLGroupingTree` (bzw. der Bibliotheks-Datenquellen) erkannt werden, **nicht am Formularnamen**; dasselbe gilt für eingedockte Formulare mit beliebigem Namen.
- Ursache (N7, t14-n7): Die Player-Seite suchte die eingebettete Bibliothek über den Formularnamen `MusicLibraryFrame` (`docked_shown`/`docked_form_named`). In M5 heißt das Formular `ml`; damit galt die Bibliothek als nicht eingebettet – keine Ansicht, Klicks gingen an die allgemeine Formularbehandlung. Das eigene Muster aus N0 hieß `MusicLibraryFrame` und traf den Fehler nicht.
- Lösung (N7): Die Engine erkennt das eingebettete Bibliotheksformular an seinen Steuerelementen (`link` `MLTable` bzw. `MLGroupingTree`, `Form::docked_library_form`, auch tiefer eingebettet); der Player nimmt diesen Namen für Erkennung, Treffer, Menüs (Hauptmenü „Musikbibliothek“, `MusicLibraryFrame.Visible`) und Ein-/Ausklappen. `docked_form_named`/`docked_form_rect` suchen auch in tiefer eingebetteten Formularen. Ohne solches Formular gilt wie bisher `MusicLibraryFrame`.
- Tests (N7): mlwin.rs `embedded_library_found_by_controls` (Muster `testskin::acs5_forms_embedded_ml_as("ml")`: Formular `ml` mit `master="AIMPMainForm"` über `LayoutDockSite` eingedockt, kein `MusicLibraryFrame`) – geladen, Spaltenkopf sortiert, Gruppierungsmenü und Gruppierung, Baumklick, Reiter, Suche, Hauptmenü klappt den Bereich.
- Bekannte Grenze (N7): Ein **eigenes** (nicht eingedocktes) Bibliotheksfenster unter anderem Namen als `MusicLibraryFrame` wird weiterhin nicht erkannt.

## BUG-083: Andocken: Zurückziehen dockt nicht wieder an; nach Skinwechsel nicht mehr abdockbar
- Status: behoben auf t13-fix (2026-12-25) – gemeldet vom Projektinhaber (Prüfliste 0.13.0: JAM Dark, Messa, „Dockverhalten allgemein problematisch“)
- Ursache: (a) Wieder andocken ging nur über das Hauptmenü (Rückfrage 183: eingerastet bleibt die Playlist ein eigenes Fenster). (b) Der Skinwechsel übernahm Formular, Equalizer und weitere Fenster des neuen Skins, behielt aber den Ablösezustand des bisherigen; war die Playlist dort abgelöst, galt sie im neuen Skin als abgelöst und ließ sich nicht abdocken.
- Lösung: (a) Rastet das abgelöste Fenster bündig an der Seite ein, an der es angedockt war (unten, rechts oder links; Abstand ≤ 8, quer mindestens zur Hälfte überdeckt), dockt es wieder an – sofern es beim letzten Druck in das Fenster bzw. am Ende des Ablöse-Ziehens nicht dort lag (Rückfrage 530). Dazu übernimmt das Hauptfenster beim Ab- und Andocken die neue Größe sofort, nicht erst mit dem nächsten Bild. Die Andockseite wird auch beim Wiederherstellen einer abgelösten Playlist (vor dem ersten Bild) richtig bestimmt. (b) Der Skinwechsel übernimmt das ablösbare Formular des neuen Skins; er beginnt angedockt.
- Tests: winlayout.rs `drag_back_redocks`, `dock_side_and_flush`, `switch_skin_resets_detachable`, `detach_dock_and_restore` (erweitert); gui.rs `window_resize_detach_snap_restore` (Einrasten jetzt rechts, unten dockt an).
- Komponente(n): Player (`winlayout.rs`, `menus.rs` Skinwechsel, Takt `external`)

## BUG-084: Tastenkürzel teilweise nur als Kästchen
- Status: behoben auf t13-fix (2026-12-25) – gemeldet vom Projektinhaber (Prüfliste 0.13.0)
- Ursache: Die Tastennamen ↑ ↓ ← → (und Bild↑/Bild↓) stehen in der Schrift der eigenen Dialoge nicht; ebenso → in „DSD → PCM“, ↑/↓ im Hinweis des Adressverlaufs und ◀ im Skin-Editor.
- Lösung: Wörter statt Pfeilzeichen („Pfeil hoch“, „Bild runter“, „Up“, „PgDn“ …).
- Tests: Sichtprüfung; bestehende Sprachtests (gleiche Schlüssel de/en).
- Komponente(n): Sprachdateien Player und Skin-Editor

## Befund Spec-Team zu BUG-061/072/074 (2026-12-24, AIMP 5.40 Referenzumgebung)
- **Abdocken geschieht durch Ziehen** des Playlist-Kopfs (Reiterleiste „Default“) aus dem Hauptfenster heraus; ein Knopf ist nicht nötig. Messa: Hauptfenster 562×647 → **562×247** (verkleinert um den Playlist-Bereich), abgedockte Playlist als eigenes Fenster „Playlist“ 562×412 mit Kopf „PLAYLIST“, Maximieren- und Schließen-Knopf (`spec-ref/shots/u-b.png`, `u-c.png`).
- **Maximieren** in der abgedockten Playlist wirkt auf das Playlist-Fenster (es rückt auf −3,−3 und schaltet in den maximierten Zustand, Kopf ändert sich), nicht auf das Hauptfenster (`u-d.png`; Xvfb ohne Fensterverwaltung ändert die Größe nicht).
- **M5:** Ziehen des Playlist-Reiterkopfs dockt die Playlist ebenso ab (Fenster „Playlist“ 290×345, Kopf mit Maximieren/Schließen); das Hauptfenster behält 752×511, die Bibliothek nimmt die frei gewordene Breite ein (`m5-c.png`). BUG-074 ist also ein Fehler von JamPlayer.

## BUG-077: JAM Dark als ACS5 in AIMP: Bibliothekslisten hell, Nebenfenster beim Start offen
- Status: **behoben** auf t14-n6 (2026-12-25, N6; Farben schon N2 auf t14-n) – gefunden vom Spec-Team am 2026-12-25
- Komponente(n): themes/jamdark (Skin-Daten), ACS5-Export (`strip_for_acs5`)
- Befund: Die ACS5-Fassung von JAM Dark (Export mit `jam-skin-format`, `jam.LevelMeter` entfernt) lädt in AIMP 5.40 ohne Fehlermeldung (Kompatibilität grundsätzlich gegeben, `spec-ref/shots/jd-aimp-a.png`). Abweichungen:
  1. Gruppierungsbaum und Tabelle der Bibliothek haben in AIMP einen **weißen** Grund mit hellen Streifen; JamPlayer zeichnet sie dunkel. Der Skin verlässt sich auf Vorgaben von JamPlayer statt die Farben (`Style`/`StyleTreeList`: BackgroundColor, RowColor1/2 …) selbst zu setzen.
  2. Equalizer, Musikbibliothek und Infobox sind in AIMP beim ersten Laden **sichtbar**; in JamPlayer nicht.
- Erwartet: Alle Farben und Startzustände ausdrücklich im Skin; die ACS5-Fassung sieht in AIMP wie in JamPlayer aus (bis auf die Pegelanzeige).
- Lösung (1): JAM Dark legt alle Angaben von `MLTable` und `MLGroupingTree` (Rahmen, Hintergrund, Zeilenfarben, Textfarben, Gitter, Schriften, Texturen) unter `Style` ab (`skin-list-controls.md` §3.1), beim Baum die Farben zusätzlich unter `StyleTreeList` (Rückfrage 509); bisher standen sie auf Elementebene, die nur JamPlayer liest. Sichtprüfung in der Referenzumgebung steht aus.
- Offen (2): Die Spec nennt keinen Weg, mit dem ein Skin eigene Fenster (Equalizer, Bibliothek, Infobox) beim ersten Laden verborgen festlegt; JamPlayer hält sie nach `skin-data-providers.md` §10 verborgen. Rückfrage 532.
- Lösung (2) (N6, Antwort 532): Der Startzustand steht im Schema als Formular-Eigenschaft. `Schema.xml` von JAM Dark (erzeugt von `gen/layouts.py`) gibt EqualizerFrame, MusicLibraryFrame und InfoBoxWindow `master="AIMPMainForm"` und unter `properties` `InitialVisible=False`, `RegisterInMenu=True` und `DisplayName` („Equalizer“, „Music Library“, „Information Box“). JamPlayer hielt diese Fenster schon verborgen; die Engine stellt die Formular-Eigenschaften des Schemas jetzt über `Form::form_property` bereit. Sichtprüfung in der Referenzumgebung steht aus.
- Tests: winvis.rs `jamdark_library_colors_explicit`, `jamdark_side_windows_hidden_initially`.

- Prüfung Spec-Team (2026-12-25, dist/JAMDark-0.14.0.jamps → ACS5, AIMP 5.40): beim ersten Laden nur das Hauptfenster sichtbar; Bibliothek mit dunklen Listen, Kopfzeile und Zeilen lesbar (`spec-ref/shots/jd14-lib.png`). Rest: waagerechte Bildlaufleiste der Tabelle hell [Kleinigkeit, für später].
## BUG-078: Anzeigename uneinheitlich („JamPlayer“, „JAMPlayer“, „JAM|Player“)
- Status: behoben auf t14-n (2026-12-25, N1) – Entscheidung des Projektinhabers am 2026-12-25
- Lösung: Anzeigename „JAM|Player“ in Fenstertiteln, Menüs, Dialogen, Hilfe, `--version` („JAM|Player 0.13.0“, Skin-Editor „JAM|Player Skin Editor 0.13.0“), Info-Dialog, Desktop-Dateien, metainfo, MIME-Kommentar, Paketbeschreibung, Tray-Titel, MPRIS-`Identity`, ListenBrainz-Client, OPML-Titel, Skin-Info von JAM Dark, README und Planüberschrift. Technische Namen bleiben (`jamplayer`, App-ID, Pfade, Crates, Paketdateien, Tray-`Id`, HTTP-User-Agent `JamPlayer/<v>`, WM_CLASS). Alte Versionshinweise (CHANGELOG, metainfo `<releases>`) bleiben unverändert. `docs/spec/eigene-aktionsnamen.md` ist mit `jamplayer --action-names` neu erzeugt (Bezeichnung „Über JAM|Player“).
- Tests: angepasst gui.rs/desktop.rs (Fenstersuche am Titel), Skin-Editor gui.rs, tray_portal.rs, listenbrainz.rs; check-dist.sh prüft die neue `--version`-Ausgabe.
- Erwartet: Anzeigename **überall „JAM|Player“** wie beim PipeWire-Knoten: Fenstertitel, Menüs, Dialoge, Hilfe/`--help`/`--version`-Text, Info-Dialog, Desktop-Dateien (`Name=`; Skin-Editor „JAM|Player Skin Editor“), metainfo, Tray/MPRIS-Identität, Benachrichtigungen, README/CHANGELOG/Doku-Überschriften.
- Unverändert bleiben technische Namen (Projektentscheidung Spec-Team, Begründung: bestehende Installationen und Einstellungen): Befehl `jamplayer`, Paketnamen, App-ID `io.github.blacki73.JamPlayer`, Konfigurations- und Datenpfade, Crate-Namen. Dateinamen der Pakete ohne „|“ (z. B. `JamPlayer-<v>-x86_64.AppImage` bleibt).

## BUG-085: Musikbibliothek sehr träge, Player friert fast ein
- Status: behoben auf t14-n (2026-12-25, N5) – gemeldet vom Projektinhaber am 2026-12-25, Stand 0.13.0
- Komponente(n): Bibliotheksfenster und eingebettete Bibliothek (MLTable, MLGroupingTree), Ereignisschleife des Players
- Symptom: Auch im eigenen Bibliotheksfenster reagiert die Bibliothek sehr träge, „quasi nicht zu bedienen“; der Player friert dabei fast ein.
- Vermutung Spec-Team [UNBESTÄTIGT]: Arbeit, die von der Größe der Bibliothek abhängt (Abfragen, Sortieren, Gruppieren, Textmessung aller Zeilen, Neuaufbau des Layouts), läuft in der Ereignisschleife bei jedem Bild oder jeder Mausbewegung, statt einmal bei Änderungen und nur für die sichtbaren Zeilen. Der lange zurückgestellte Punkt „nur sichtbare Zeilen im Speicher“ gehört dazu.
- Erwartet: Bei 50 000 Titeln: Bild nach einer Eingabe (Klick, Scrollen, Hover) in höchstens 16 ms, Wechsel von Gruppierung oder Sortierung höchstens 300 ms, ohne die Wiedergabe oder die übrigen Fenster zu blockieren. Lange Arbeiten laufen im Hintergrund, mit Fortschrittsanzeige.
- **Nachtrag Projektinhaber (2026-12-25):** Bibliothek mit nur **521 Titeln (3,78 GB)**, Skin JAM Dark. Die Trägheit hängt also nicht an einer großen Bibliothek: Bei 521 Einträgen deutet sie auf teure Arbeit **je Zeile und je Bild** hin, vermutlich Ein-/Ausgabe (Datei-/Tag-/Cover-Lesen, Datenbankabfrage je Zeile, Dateisystem-Abfragen) oder vollständigen Neuaufbau bei jeder Mausbewegung [UNBESTÄTIGT].
- Messung: zuerst mit ~500 echten Dateien auf der Platte (nicht nur erzeugten JSON-Einträgen) und mit Profil (z. B. Zeitstempel je Phase); dann `make bench-library` (10 000/50 000/100 000 erzeugte Einträge) und ein neuer GUI-Zeitmesstest mit eingebetteter und eigener Bibliothek.
- Nachgestellt (N5): `bench_f_library_files` – 521 echte WAV-Dateien mit ID3-Tags und eingebettetem Cover (zusammen 1,2 GB), über den Musikordner eingelesen, JAM Dark, Bibliothek im eigenen Fenster, ein Titel spielt; Zeit je Eingabe aufgeteilt in Eingabe, Takt, Hauptfenster, Bibliotheksfenster. Vorher: Bild im Leerlauf 74 ms (davon Bibliothek 62 ms), Überfahren 118 ms, Rad 216 ms, Klick auf Zeile 256 ms.
- Ursache: Nicht die Größe der Bibliothek, sondern Arbeit **je Text und je Pixel**, bei jedem Bild und jeder Mausbewegung: (1) jedes Textmaß legte für die Schrift eine neue `HintingInstance` an (bei Schriften wie Noto Sans mit Analyse durch den Autohinter, Millisekunden je Aufruf); (2) das Kürzen der Zellen auf Spaltenbreite („…“) maß Zeichen für Zeichen, bei langen Pfaden Dutzende Male je Zelle; (3) Trefferprüfung und Maße der Listen (`library_hit`, `library_metrics`, mehrmals je Eingabe) setzten alle sichtbaren Texte neu; (4) Flächen und Bilder wurden Pixel für Pixel mit Prüfungen gemischt (große Fenster: mehrere Millisekunden).
- Lösung: Gehintete Vorschübe und Konturen je Schrift, Größe und Glyphe zwischengespeichert (`hint.rs`); gekürzte Zelltexte je Liste zwischengespeichert, Kürzen per Halbierungssuche; Trefferprüfung und Maße bauen nur die Lage auf (ohne Texte); Flächen, Bilder und Geräte-Blits zeilenweise, deckend ohne Mischung (pixelgleich). Gezeichnet und gemessen werden weiterhin nur die sichtbaren Zeilen.
- Nachher (521 Dateien): Leerlauf 7,8 ms (Bibliothek 5,0), Überfahren 7,2 ms, Rad 7,6 ms, Klick Zeile 7,6 ms, Klick Baum 8,2 ms, Gruppierungswechsel längstens 22 ms (jeweils beide Fenster neu gezeichnet). Synthetisch (`bench_e_library_input`, Testskin): bei 50 000 Einträgen Bild nach Eingabe 1,0–1,8 ms (vorher 11–15 ms), Gruppierung längstens 21 ms; bei 100 000: 1,0–1,8 ms bzw. 45 ms.
- Grenze: Der erste Aufbau der Ansicht läuft weiter in der Ereignisschleife (50 000: 150 ms, 100 000: 300 ms); die Wiedergabe läuft in eigenem Faden und stockt dabei nicht.
- Tests: jam-render `fast_paths_match_per_pixel_blend`, hint.rs `caches_match_uncached`, tabs.rs `ellipsis_bisection_matches_linear`; Messungen `bench_e_library_input`, `bench_f_library_files` (`make bench-library`).

## BUG-086 – M5: „Playlist abdocken“ dockt die Musikbibliothek ab
- Status: behoben auf t14-n9 (2026-12-25, N9) – gemeldet Prüfliste 0.14.0, Projektinhaber, 2026-12-25
- Befund: Mit M5 dockt der Befehl/Knopf „Playlist abdocken“ die eingebettete Bibliothek (`ml`) ab, „andocken“ dockt sie wieder an. Die Playlist (`playlistframe`) lässt sich gar nicht mehr abdocken.
- Vermutung [UNBESTÄTIGT]: Seit N7 (Bibliothek an `MLTable`/`MLGroupingTree` erkannt, verschachtelte Suche in `docked_form_named*`) findet die Suche nach dem abzudockenden Formular das falsche eingedockte Formular, z. B. das erste statt `playlistframe`.
- Erwartet: Abdocken/Andocken wirkt auf das im Befehl genannte Formular; die Bibliothek nur über ihren eigenen Befehl.
- Ursache: Nicht die verschachtelte Suche aus N7, sondern die Wahl des ablösbaren Formulars beim Laden (`winlayout::pane_of`): Es war schlicht das erste eingebettete Formular des Hauptformulars. In M5 steht der Dock-Bereich der Bibliothek (`ml`) vor dem der Playlist, also hingen „Playlist abdocken/andocken“ an `ml`, und für die Playlist gab es keinen Befehl mehr.
- Lösung: `Form::detachable_playlist_form`: das eingebettete Formular mit einer Playlist (`link="Playlist"`, auch tiefer eingebettet), das nicht selbst die Bibliothek ist; sonst das erste, das nicht die Bibliothek ist. Die Bibliothek (`has_library_lists`) wird nie als Playlist abgelöst.
- Tests: winlayout.rs `detach_playlist_not_library` (Muster `testskin::acs5_ml_before_playlist`: `ml` vor `PlaylistFrame`, zweimal ab- und andocken; schlägt mit der alten Wahl fehl).

## BUG-087 – Bibliothek: Bildlaufleisten fehlen
- Status: behoben auf t14-n9 (2026-12-25, N9) – gemeldet Prüfliste 0.14.0
- Befund: In der Bibliothek fehlt in beiden Listenbereichen (Gruppierungsbaum und Tabelle) eine Bildlaufleiste. Der Projektinhaber testet vor allem mit JAM Dark; in M5 bitte ebenfalls prüfen.
- Erwartet: senkrechte (und bei Bedarf waagerechte) Bildlaufleiste nach dem Skin (`ScrollBar`-Stil des Skins bzw. Rückfall), mit Ziehen, Klick in die Bahn und Mausrad.
- Ursache: Die Tabelle hatte seit F6b (BUG-040) eingebaute Leisten (senkrecht, waagerecht mit den Texturen des Skins), der Gruppierungsbaum gar keine.
- Lösung: Auch der Baum bekommt eine eingebaute senkrechte Leiste, wenn nicht alle Knoten passen und keine `ScrollBar` des Skins an ihn gebunden ist – Breite und Texturen wie an der Tabelle (`TextureBackgroundVert`/`TextureThumbVert`, JAM Dark: dunkle Spur `Surface`, Schieber `Line`), sonst graue Flächen. `LibraryMetrics::tree_vbar`; Klick in die Spur blättert eine Seite, Knöpfe/Spurenden eine Zeile, Schieber ziehen, Mausrad – im eigenen Fenster und eingebettet. [Nicht geprüft: M5, Rückfall der Tabellenleiste auf die waagerechten Texturen.]
- Tests: mlwin.rs `tree_scrollbar_own_window_and_embedded` (60 Interpreten, eigenes Fenster und eingebettet als `ml`).

## BUG-088 – Skin-Editor: Schrift klein und unsauber
- Status: behoben auf t14-n9 (2026-12-25, N9) – gemeldet Prüfliste 0.14.0; Desktop 4K, Skalierung 130 %
- Befund: Die Schrift der Oberfläche des Skin-Editors sieht „komisch“ aus und ist sehr klein.
- Vermutung [UNBESTÄTIGT]: Der Editor übernimmt den Skalierungsfaktor nicht (`ui-scaling.md`: ein Faktor, auch für den Editor) und/oder zeichnet seine Oberflächenschrift ohne Hinting/Glättung.
- Ursache (beides bestätigt): (1) Der Editor kannte weder `--scale` noch die Einstellung `ui_scale` des Players und lief mit dem Faktor des Systems (unter X11 meist 1,0); (2) seine Oberflächenschrift folgte wie Skin-Texte der `gasp`-Tabelle – die Vorgabeschrift (Liberation Sans) ist bei 9…17 ppem einfarbig, also ungeglättet.
- Lösung: `jam-skin-editor --scale auto|PROZENT`; ohne Angabe gilt `ui_scale` aus den Einstellungen des Players (`~/.config/jamplayer/settings.json`), sonst automatisch. Neues Stilmerkmal `TextStyle::smooth` (immer geglättet, nur für die eigene Oberfläche, nie für Skin-Texte); der Editor setzt es und verzichtet auf eingebettete Bitmaps.
- Tests: scale.rs `scale_from_cli_or_player_settings`, ui.rs `ui_text_smoothed_at_scale` (130 %: Gerätepixel, Zwischentöne vorhanden; vorher 0).

## BUG-089 – Wiederandocken durch Ziehen wirkt nicht
- Status: behoben auf t14-n9 (2026-12-25, N9) – gemeldet Prüfliste 0.14.0, Punkt „Wiederandocken durch Ziehen“
- Befund: Ein abgedocktes Fenster lässt sich nicht durch Ziehen auf seinen Andockbereich wieder andocken (vgl. BUG-074/084).
- Nachgestellt: GUI-Test mit echtem Ziehen (XTEST-Bewegungen) nach dem Neustart mit abgelöster Playlist, gezogen am oberen Rand des Fensters – bleibt abgelöst.
- Ursache: Wiederandocken setzt seit BUG-083 eine Nutzeraktion am abgelösten Fenster voraus („bereit“, damit Lagen beim Öffnen nicht zählen). Bereit wurde es nur durch einen Druck, der beim Inhalt ankam. Ein Druck in die Griffzone am Fensterrand verschiebt aber in der Fensterschicht und erreicht den Inhalt nie – nach Neustart oder Abdocken über das Menü wurde das Fenster so nie bereit.
- Lösung: Jede Mausbewegung im abgelösten Fenster abseits der Andockstelle macht es bereit (`arm_redock_away`, hebt nie auf); ein Druck wie bisher.
- Grenze: Hat ein Nachbarbereich den Platz übernommen (M5), liegt die Andockstelle außen an der Kante, an der die Playlist lag (Rückfrage 536). Unter Wayland gibt es keine Fensterlagen, dort nur über das Menü.
- Tests: gui.rs `redock_by_edge_drag_after_restore` (schlägt ohne die Änderung fehl).
- Nachtrag N10 (t14-n10, Antwort 536): Wiederandocken ist Abdocken rückwärts – über das Menü und durch Ziehen. Geprüft mit dem M5-Muster `testskin::acs5_ml_beside_playlist` (`playlistframe` links neben `ml` in einem SplitView): Mit `CompatibilityMode` 4 (wie M5) behält das Hauptfenster seine Größe, `ml` gibt den Platz zurück, die Playlist liegt wieder an alter Stelle in alter Breite – auch nach einem Neustart mit abgelöster Playlist; das galt schon, jetzt durch Tests abgesichert. Behoben: Bei nativen ACS5-Skins nahm das Hauptfenster beim Andocken die Startgröße des Skins an, eine vorher vom Nutzer gewählte Größe ging verloren. Jetzt merkt sich das Abdocken die Größenänderung (`PlPane::detach_delta`), das Andocken nimmt sie zurück (abgedockt vergrößert: der abgegebene Platz kommt dazu); nach einem Neustart wie bisher die Startgröße.
- Grenze (N10): Bei nativen ACS5-Skins übernimmt der Nachbar den Platz beim Abdocken weiterhin nicht (der leere Dock-Bereich bleibt, wie BUG-083). Den Teiler im Hauptfenster kann man nicht ziehen; seine Lage wird nicht gemerkt.
- Tests (N10): winlayout.rs `redock_restores_split_beside_library` (M5: Menü, Ziehen, Neustart), `redock_restores_size_acs5` (schlägt ohne die Änderung fehl: 420 × 250 statt 500 × 300).

## BUG-090 – Bibliothek: Spaltenbreiten nicht veränderbar
- Status: behoben auf t14-n9 (2026-12-25, N9) – gemeldet Projektinhaber, 2026-12-25
- Erwartet: Ziehen an der Trennlinie zwischen zwei Spaltenköpfen ändert die Breite (Mauszeiger ↔, Mindestbreite); Breiten bleiben je Ansicht in der Sitzung erhalten (wie `library_columns`).
- Lösung: Engine: `LibraryView::widths`, `column_width` (Vorgabe aus `ML_COLUMNS`), Treffer `LibraryHit::HeaderDivider` (±3 px um die rechte Kante eines Kopfs, vor Filterknopf und Kopf); Fensterschicht: neuer Inhaltswunsch `WindowContent::cursor_hint` (↔ `ColResize`). Player: Ziehen setzt die Breite (mindestens `ML_COLUMN_MIN_WIDTH` = 24 px, ohne Neuaufbau der Zeilen), je Ansicht (Quelle, Gruppierung) gemerkt und in der Sitzung unter `library_columns[…].widths`; Wiederherstellen beim Start.
- Tests: mlwin.rs `column_width_by_dragging_divider`; jam-session tests/state.rs (Rundreise mit `widths`).

## BUG-091 – „Über“-Dialog friert Player und Dialog ein
- Status: behoben auf t14-n11 (2026-12-25, N11) – gemeldet Projektinhaber, 2026-12-25 (N9 nicht nachstellbar, Rückfrage 535 beantwortet)
- Befund: Nach dem Öffnen von „Über“ reagieren weder der Dialog noch der Player.
- Vermutung [UNBESTÄTIGT]: seit dem Logo im Über-Dialog (BUG-080) – z. B. Endlosschleife beim Skalieren/Zeichnen des Logos oder modale Schleife ohne Ereignisverarbeitung.
- Nachstellversuche (N9): Xvfb (X11, ohne Fensterverwaltung) bei 100 % und 130 %, JAM Dark und eigener Testskin; weston headless bei Ausgabefaktor 1 und 2, jeweils `--scale 130`. Beide Wege – Hauptmenü › „Über JAM|Player“ (Meldungsfenster) und Einstellungen › Seite „Über“ (Logo) – reagieren: „OK“ schließt, Seitenwechsel, Escape, Beenden auf SIGTERM. Das Logo (857 × 192, einmal entschlüsselt) kostet je Bild unter 1 ms; Umbruch und Größenberechnung des Meldungsfensters enden immer. Keine modale Schleife im Code.
- Ohne nachgestellte Ursache kein Eingriff; Rückfrage 535 bittet um Weg, Sitzungsart, Skin, CPU-Last und stderr.
- Tests (Regression): gui.rs `about_dialog_stays_responsive` (JAM Dark, 130 %, beide Wege), wayland.rs `wayland_about_stays_responsive` (Testzugang `JAMPLAYER_TEST_COMMAND=about` bzw. `settings.about`).


**Nachtrag 2026-12-25 (Projektinhaber):** Hauptmenü › „Über“, Wayland, alle Skins; kein völliges Einfrieren, sondern Player und Dialog reagieren träge, CPU des Prozesses 2,9 % → 8–9 %. stderr nur der Hinweistext. Verdacht [UNBESTÄTIGT]: Meldungsfenster unter Wayland wird dauernd neu gezeichnet oder blockiert die Ereignisschleife (z. B. Frame-Callback/Configure-Schleife, Größenaushandlung des höheren „Über“-Fensters). Auftrag N11.
- Messung (N11): weston headless, `WAYLAND_DEBUG=1`, JAM Dark, 8 s nach dem Start. Ohne Dialog 1,0 % CPU, mit „Über“ 46,9 % (Debug-Bau) – bei nahezu keinem Wayland-Verkehr im Leerlauf (keine `commit`, keine Frame-Callbacks, kein Configure). Also keine Neuzeichnungs- oder Configure-Schleife, sondern Rechenarbeit in der Ereignisschleife. `generation` und Größe des Fensters bleiben gleich; kein `request_redraw` ohne Ende.
- Ursache: Ein offenes Meldungsfenster hält den Takt an (`sched_active`, alle 100 ms). Bei jedem Takt baut die Fensterschicht die Liste der weiteren Fenster (`extra_windows`), und deren Eintrag für das Meldungsfenster fragte `MsgPane::size()` dreimal ab (Größe, Mindest-, Höchstgröße). Jede Abfrage brach den ganzen Text neu um, und der Umbruch misst jede Zeile mit jedem weiteren Wort von vorn (quadratisch in der Wortzahl). Beim langen „Über“-Text (Version, Lizenz, Hinweise) kostete das je Takt viele Millisekunden; die Ereignisse warteten so lange (träge). Die kurzen Nachfragen (Löschen, Countdown) nutzen dasselbe Fenster, kosteten aber wegen des kurzen Texts kaum etwas.
- Lösung: `MsgPane::size()` speichert die Größe zwischen, bis sich Text (`set_text`, z. B. Countdown einmal je Sekunde), Aussehen (`set_look`) oder der Faktor ändern. Gilt für alle Meldungsfenster. Nachher mit „Über“ 1,6 % (Debug-Bau, wie ohne Dialog); bei Ausgabefaktor 2 und `--scale 130` „Über“ wie Leerlauf.
- Tests: msgwin.rs `size_cached_until_text_changes`; wayland.rs `wayland_about_stays_responsive` prüft jetzt den Leerlauf mit offenem Dialog: höchstens 0,08 s Rechenzeit und 10 `commit` in 2 s (ohne die Änderung 0,18 s mit dem Testskin, nachher 0–0,01 s).
## BUG-092 – Wiederholen und Zufall wirken erst beim nächsten Titel
- Status: behoben auf t14-n9 (2026-12-25, N9) – gemeldet Projektinhaber, 2026-12-25
- Befund: Nach Klick auf Wiederholen/Zufall ändert sich das Verhalten (bzw. die Anzeige) erst, wenn der nächste Titel beginnt.
- Erwartet: Knopfzustand sofort; die neue Einstellung gilt sofort für die Wahl des nächsten Titels (auch bei „Weiter“ von Hand) und für das Ende des laufenden Titels. [UNBESTÄTIGT, ob die Anzeige oder die Wirkung verzögert ist – bitte beides prüfen.]
- Ursache: Die Wirkung. Die Knöpfe des Skins (`acPlayerShuffle`, `acPlayerRepeat`) setzten nur den Modus der Navigation; der für den lückenlosen Übergang schon in der Engine eingereihte nächste Titel blieb (die Textoberfläche rief `refresh` auf, die Skin-Oberfläche nicht). „Weiter“ von Hand und der Knopfzustand galten schon sofort.
- Lösung: `Session::set_mode` (Modus setzen und den eingereihten Titel neu bestimmen); Skin-Oberfläche und Zeilenmodus nutzen es. Grenze: Hat die Engine den nächsten Titel in der letzten Pufferlänge schon geöffnet, bleibt er (wie bei jeder Änderung der Playlist).
- Tests: skinwin.rs `repeat_and_shuffle_apply_at_once` (schlägt ohne die Änderung fehl).

## BUG-093 – Equalizer: Auswahlliste zeigt immer „User defined preset“
- Status: behoben auf t14-n9 (2026-12-25, N9) – gemeldet Projektinhaber, 2026-12-25
- Erwartet: Die Auswahl zeigt den Namen der gewählten Vorgabe; erst wenn ein Regler danach von Hand verändert wird, „benutzerdefiniert“.
- Ursache: `prvEqualizer.Preset` hatte nur den Ruhewert „User defined preset“ (`skin-text.md` §1.2), der Player setzte ihn nie.
- Lösung: `EqualizerValues::preset` = Name der Voreinstellung, deren Werte gerade gelten (`eqwin::preset_of`, auch nach Neustart); von Hand verändert „User defined preset“ (`EQ_CUSTOM_PRESET`). Das eigene Equalizer-Fenster zeigt ebenso den Namen bzw. „benutzerdefiniert“ (vorher blieb dort der zuletzt gewählte Name stehen).
- Tests: eqwin.rs `preset_name_until_slider_moved`, playback.rs `eq_preset_display`.

## BUG-094 – JAM Dark: mehrspurige Pegelanzeige gewünscht
- Status: umgesetzt auf t14-n9 (2026-12-25, N9) – Wunsch Projektinhaber, 2026-12-25
- Wunsch: rechts nicht nur die Links/Rechts-Pegelanzeige, sondern eine mehrspurige (Frequenzband-)Anzeige.
- Entscheidung Spec-Team: ACS5 hat dafür `SpectrumDisplay`; JAM Dark bekommt rechts neben dem Info-Block eine Spektrumanzeige (z. B. 24–32 Bänder, Farben des Themes) und behält die schmale L/R-Anzeige `jam.LevelMeter` daneben. Vorteil: Die Spektrumanzeige ist ACS5 und wirkt auch in der exportierten Fassung.
- Umsetzung: `theme-jamdark.md` v0.3 §5.1; `mfSpectrum` (`SpectrumDisplay`, `ssCommon`, 24 Bänder je 2 px + 1 px Abstand, 71 × 110, Säulen Akzent 2, Spitzen Akzent 1) links neben `mfLevel`, die Textzeilen enden davor; `make themes-gen`.
- Tests: winvis.rs `jamdark_spectrum_beside_level_meter`.

## BUG-095 – M5: Bibliothek übernimmt nach „Playlist abdocken“ den frei gewordenen Platz nicht

**Gemeldet:** Prüfliste 0.14.0 Nachtrag (Projektinhaber, Wayland). Die Playlist löst sich richtig, Andocken über das Menü holt sie zurück. Der Bereich der Playlist bleibt nach dem Abdocken aber leer, `ml` wird nicht breiter.
**Erwartet:** Der Nachbar (`ml`) füllt den Platz, beim Wiederandocken gibt er ihn wieder ab (Antwort 536). N10 hatte das für den M5-Modus als „schon so“ gemeldet, beim echten M5 trifft es nicht zu. Verdacht [UNBESTÄTIGT]: Das Testmuster gleicht dem echten M5 nicht (Splitter/Container mit festen Größen, AutoHide-Bindung statt Sichtbarkeit).
**Ursache:** Beim Abdocken wurde nur der Dock-Bereich verborgen und Elternbereiche nur, wenn sie danach leer waren und nichts zeigten (BUG-082). Liegt der Bereich in einer Spalte mit Bild, Knöpfen, fester Größe, als Seite einer `LayoutTabbedGroup` oder mit per Binding gesteuerter Sichtbarkeit, blieb diese Spalte stehen und hielt den Platz. Zusätzlich füllte das innerste Randkind den frei gewordenen Platz nur, wenn das verborgene Objekt `laClient` war; bei Playlist `laLeft` und Bibliothek mit fester Breite blieb die Fläche leer.
**Lösung:** `Form::undock_hiding_site` bestimmt vor dem Abdocken die Spalte neben dem Nachbarn (`beside_slot`: der Vorfahr, dessen Geschwister links oder rechts daneben liegt) und verbirgt den Dock-Bereich samt allen Behältern bis einschließlich dieser Spalte – unabhängig von Bild, Steuerelementen, Seiten und Bindings (Vorrang vor Bindings wie bisher). Die Füllregel greift nun für jedes beim Abdocken verborgene Kind, wenn kein `laClient`-Kind bleibt. Andocken gibt alles zurück (Antwort 536). Welcher Aufbau M5 genau ist, bleibt offen (Rückfrage 539); abgedeckt sind acht Aufbauten.
**Tests:** `winlayout.rs` `m5_library_takes_space_in_all_layouts` (Muster `testskin::M5Variant`: Teiler, Spalte fester Breite mit Bild und Knopf, Bibliothek fester Breite, kein `laClient`, Binding, `LayoutTabbedGroup`, Ränder, Teiler mit Spalte; je: Größe bleibt, `ml` deckt Spalte und alten Bereich, Spalte verborgen, Andocken stellt die Rechtecke genau her). Ohne die Spalten-Regel scheitert er (Spalte fester Breite bleibt stehen).
**Nachtrag 0.14.1/N2 (echtes M5, Antwort 539):** Mit dem echten M5 blieb nach dem Abdocken rechts von `ml` ein durchsichtiger Streifen in Playlist-Breite. Aufbau dort: ein `LayoutSplitView` (laClient) mit genau zwei Dock-Bereichen, beide `laClient` (`ml` mit `SizeMinimal` 461,319, dann `playlistframe` mit `SizeMinimal` 264,319 und `AlignmentLevel` 1, beide `ContentExtends` 13), keine Behälter dazwischen – und M5 ist natives ACS5 (kein `CompatibilityMode` 4). Ursache: Ohne Modus 4 dockte `detach_playlist` nur ab (`Form::undock`); der leere Dock-Bereich blieb sichtbar, behielt seinen Anteil an der Breite und nahm nun sein `SizeMinimal` mit (das Fenster wurde sogar größer bzw. auf die Startgröße gesetzt). N1 hatte nur den Weg mit Modus 4 abgedeckt; die acht Muster wurden alle mit Modus 4 geprüft.
**Warum durchsichtig:** Kein Element malt dort. Der leere Dock-Bereich und der SplitView haben kein eigenes Bild (nur `TextureSplitter`), den Hintergrund liefert in M5 das angedockte Formular mit seinen `ContentExtends`. Das Fensterbild startet durchsichtig (ARGB, Skins mit Form und Schatten); Flächen ohne Element bleiben deshalb durchsichtig. Das ist gewollt und wird nicht übermalt – nach der Behebung bleibt keine solche Fläche.
**Lösung N2:** `skin-layout.md` §7.14 v0.6 in der Skin-Engine: Hat ein `LayoutSplitView` zwei sichtbare Kinder und ist eines ein leerer `LayoutDockSite` (kein Formular angedockt), zählt dieses weder im Layout noch in der Mindestgröße; das andere bekommt den ganzen Inhalt, keine Teilerspur (`Form::layout_items`). `detach_playlist` behält ohne Modus 4 die Fenstergröße, wenn ein Nachbar daneben liegt (wie mit Modus 4, Antwort 536); Andocken stellt die Aufteilung wieder her.
**Tests N2:** Neunte Variante `M5Variant::Float` (Aufbau wie oben) in `m5_library_takes_space_in_all_layouts`; neu `winlayout.rs` `m5_native_split_library_takes_space` (Float und Split ohne Modus 4: Größe bleibt, `ml` füllt den SplitView, keine Teilerspur, Andocken wie vorher; vorher rot: Fenster 368×224 → 538×369, mit der SplitView-Regel allein → 274×224). Angepasst: `redock_restores_size_acs5` (Abdocken behält jetzt die Größe statt der Startgröße).
**Nachtrag 0.14.1/N3 (echtes M5, Xvfb ohne Compositor):** Nach „Playlist abdocken“ über das Hauptmenü war das Layout richtig (Tabelle, Fußzeile und Zähler von `ml` reichen nach rechts), sichtbar aber nur bis zur alten rechten Kante von `LayoutDockSite1` (x≈473); rechts davon, unterhalb des Kopfbereichs bis zur Fensterkante, alles schwarz. Befund: Weder Engine noch Fensterschicht beschneiden dort (Zeichnen auf das aktuelle Rechteck des Dock-Bereichs, kein Bild- oder Formpuffer mit alten Grenzen; das Hauptfenster-Bild ist mit dem nachgebauten M5-Aufbau dort gemalt). Ursache [UNBESTÄTIGT am echten Skin, Rückfrage 540]: Das abgelöste Playlist-Fenster öffnet nach Antwort 183 „an derselben Stelle“ – seit N2 behält das Hauptfenster aber seine Größe, die Stelle gehört jetzt `ml`. Das Fenster (264 px breit, ab der Oberkante des SplitView, bündig mit der rechten Fensterkante: genau der schwarze Bereich) liegt also über dem Hauptfenster; das abgelöste M5-Playlist-Formular malt offenbar kaum selbst (Hintergrund kam vom Hauptfenster), ohne Compositor erscheint es schwarz und verdeckt `ml`.
**Lösung N3:** Übernimmt ein Nachbar den Platz (Hauptfenster behält seine Größe; Modus 4 wie nativ), öffnet das über das Menü abgedockte Playlist-Fenster außen an der Andockseite, 16 px (2 × Einrastabstand) neben der sichtbaren Kante des Hauptfensters, oben bündig mit dem früheren Dock-Bereich (unten: links bündig). So rastet es nicht sofort wieder ein. Beim Ablöse-Ziehen folgt es weiter der Maus. Gespeicherte Lagen (Neustart) bleiben, wie sie sind.
**Tests N3:** `winlayout.rs` `m5_native_library_painted_beyond_old_edge` (Float nativ: Bild des Hauptfensters rechts der alten Grenze gemalt, auch nach Neustart und Wiederandocken; abgelöstes Fenster gemalt und nicht über dem Hauptfenster – vorher rot: Fenster (374,150) 120×200 über dem Hauptfenster (100,100) 368×224); `gui.rs` `m5_detached_playlist_beside_main_window` (Xvfb: über das Menü abgedockt liegt das Playlist-Fenster neben dem Hauptfenster, das seine Größe behält; nach Neustart ebenso).
**Status:** behoben (0.14.1, t141-n1, Nachträge t141-n2 und t141-n3; Bestätigung am echten M5 offen, Rückfrage 540).

## BUG-096 – Wiederandocken durch Ziehen unter Wayland wirkungslos

**Gemeldet:** Prüfliste 0.14.0 Nachtrag; nur über das Hauptmenü möglich. Der Projektinhaber nutzt Wayland.
**Ursache:** Unter Wayland (xdg-shell) kennt die Anwendung keine Fensterpositionen; das Verschieben macht der Compositor. Die Erkennung „Fenster liegt an der Andockstelle“ (BUG-089) greift deshalb nur unter X11. Bekannte Grenze laut N9-Bericht, nicht in der Prüfliste vermerkt.
**Entscheidung (Projektinhaber, 2026-12-25):** Unter Wayland dockt Strg+Ziehen an der Titelzeile/am Griff der abgedockten Playlist an: Das startet ein internes Drag & Drop (eigener MIME-Typ), Loslassen über dem Hauptfenster dockt an. Ziehen ohne Strg verschiebt das Fenster weiter. Unter X11 bleibt das bisherige Verhalten; Strg+Ziehen darf dort ebenfalls wirken.
**Lösung:** Fensterschicht (`jam-render`): Beginnt mit gedrückter Strg-Taste ein Verschieben des andockbaren weiteren Fensters (`WindowContent::dock_drag_source`, beim Player die abgelöste Playlist) – an der Griffzone des Rands oder an einer Fläche, die das Fenster verschiebt –, startet unter Wayland statt `xdg_toplevel.move` ein internes Ziehen und Ablegen (`ActiveEventLoop::start_drag` → `wl_data_device.start_drag`, Aktion „verschieben“, Programmbild 32 px als Ziehbild). Angeboten wird eine Kennmarke `x-jamplayer-dock:<pid>:<Fenster>:<Zähler>:<Zeit>` als `text/plain`: Ein eigener MIME-Typ wie `application/x-jamplayer-dock` lässt sich mit winit 0.31 nicht anbieten (nur die festen Typen von `TypeHint`), Abweichung Rückfrage 538. Wird über dem Hauptfenster losgelassen, liest es die Kennmarke; nur die eigene, laufende dockt an (`dock_dropped` → `dock_playlist`, Aufteilung nach Antwort 536). Fremde Ablagen werden wie bisher als Dateien behandelt, fremde Texte übergangen; abgebrochenes oder anderswo abgelegtes Ziehen hinterlässt nichts. X11: Strg+Ziehen verschiebt das Fenster wie gewohnt (mit Einrasten), liegt der Zeiger beim Loslassen über dem Hauptfenster, dockt es an. Ziehen ohne Strg wie bisher.
**Tests:** `wayland.rs` `wayland_ctrl_drag_docks_playlist` (weston mit X11-Backend in eigenem Xvfb, da weston headless kein Eingabegerät hat; Eingaben per XTEST, JAM Dark: ohne Strg `xdg_toplevel.move` und kein Ziehen und Ablegen; mit Strg genau ein `start_drag`, `wl_data_offer.receive("text/plain…")`, Playlist-Fenster zerstört, kein `move`), `pointer_and_toplevel_parser`; `gui.rs` `ctrl_drag_onto_main_window_docks_x11` (Xvfb: Ziehen in die Mitte des Hauptfensters ohne Strg bleibt abgelöst, mit Strg angedockt, Hauptfenster wieder in voller Höhe).
**Vermerk (Antwort 538):** Die Kennmarke als `text/plain` ist akzeptiert, die Nebenwirkung beim Ablegen in fremde Programme wird hingenommen. Sobald winit eigene MIME-Typen anbieten kann, auf `application/x-jamplayer-dock` umstellen (`crates/jam-render/src/window.rs`, `start_dock_dnd`).
**Status:** behoben (0.14.1, t141-n1).

## BUG-097 – JAM Dark: Bibliothek ohne Bildlaufleiste

**Gemeldet:** Prüfliste 0.14.0 Nachtrag. In JAM Dark zeigen die Listen der Bibliothek keine Bildlaufleiste (mit M5 vorhanden). Verdacht [UNBESTÄTIGT]: Das Bibliotheksformular von JAM Dark (`theme-jamdark.md`) hat keine ScrollBar-Objekte oder Texturen dafür, oder sie sind auf 0 px Breite gesetzt.
**Ursache:** Zwei Gründe. (1) Fehler der Skin-Engine für alle Skins: Die senkrechten Bildlaufleisten-Bilder (`TextureButtonsVert`, `TextureBackgroundVert`, `TextureThumbVert`) und `ColumnHeaderSortingArrow` fehlten in der Dekodierliste der Listen (`form/lists.rs` `list_textures`, seit dem verzögerten Laden H3). Nicht dekodierte Bilder liefert `image_named` nicht – die Leiste wurde nicht gezeichnet. (2) JAM Dark: Daumen in `Line` auf `Surface` hob sich kaum ab.
**Lösung:** Die Bilder stehen in der Dekodierliste. JAM Dark (theme-jamdark.md v0.4 §5 Nr. 7): Spur in `Window` (#1B1B1E), Daumen in `Text2` (#8E8E94), 8 px, für Playlist, Tabelle (senkrecht und waagerecht) und Baum; `make themes-gen`.
**Tests:** `mlwin.rs` `jamdark_library_scrollbars_visible` (JAM Dark gebaut, 80 Titel: Daumen hebt sich in Tabelle und Baum um ≥ 60 Helligkeitsstufen von Spur und Liste ab; vorher 35/35/35, nur mit Dekodier-Behebung 50/35/35).
**Status:** behoben (0.14.1, t141-n1).

## BUG-098 – Skin Messa: Bewertung der Titel zeigt nur Kästchen

**Gemeldet:** Prüfliste 0.14.0 Nachtrag, Bibliothek mit Skin Messa (ACS4). Statt Sternen erscheinen Kästchen (fehlende Glyphen). Verdacht [UNBESTÄTIGT]: Die Bewertung wird als Text (★/☆) in der Skin-Schrift gezeichnet, die diese Zeichen nicht hat; eine Ersatzschrift für fehlende Glyphen fehlt, oder die Bewertung sollte als Grafik gezeichnet werden.
**Ursache:** Text wird in genau einer Schrift gesetzt; fehlende Zeichen werden laut skin-text.md §3 v0.18 als Ersatzkästchen (notdef) gezeichnet, ohne Rückgriff auf andere Schriften. Die Bewertung ist Text (★/☆), Messas Schrift hat diese Zeichen nicht.
**Lösung:** Allgemeine Ersatzschrift (nicht nur für die Bewertung). N1 setzte bei fehlenden Zeichen den ganzen Text in einer Systemschrift; seit N2 nach `skin-text.md` §3 v0.24 (Antwort 537) **je Zeichen**: Nur Zeichenfolgen ohne Glyphe gehen in eine Ersatzschrift (bevorzugt DejaVu Sans, Liberation Sans, Noto Sans, Noto Sans Symbols/Symbols2/CJK, dann die übrigen, keine Symbolschriften; je Zeichen und Schnitt gemerkt), der Rest bleibt in der Skin-Schrift. Größe (em, ppem), Zeilenbox und Grundlinie kommen von der Skin-Schrift; die Abschnitte folgen einander mit ihren Vorschüben, das Textmaß ist ihre Summe plus k der Skin-Schrift (`layout_mixed`, `layout_with`). Für skaliertes Zeichnen (D3) trägt die Maske die Glyphen aller Abschnitte. Symbolschriften (Symbol-Zeichensatz oder keine Glyphen für `A`–`Z`) bekommen keine Ersatzschrift, dort bleibt das Ersatzkästchen. Hat keine Schrift das Zeichen, ebenfalls das Ersatzkästchen.
**Tests:** `jam-skin-engine/tests/text.rs`: `stars_fall_back_to_system_font` (Testschrift ohne ★: Sterne aus DejaVu Sans, Breite und Tinte wie Sterne); `fallback_per_character` (in „H★“ bleibt `H` in der Testschrift auf derselben Grundlinie, der Stern folgt; k einmal; U+10FFFD weiter Ersatzkästchen); `fallback_per_character_scaled` (200 %: `H` und Stern gezeichnet); `case22_missing_char_draws_notdef` wieder wie Testfall 22 v0.18, jetzt mit einer Symbolschrift (nur U+E700/U+E701): `B` als Ersatzkästchen, keine Ersatzschrift.
**Status:** behoben (0.14.1, t141-n1, je Zeichen t141-n2).

## BUG-099 – JAM Dark: Abdocken der Playlist vergrößert das Hauptfenster

**Gemeldet:** Prüfliste 0.14.1 (Projektinhaber, Wayland). Erwartet: Bei JAM Dark (natives ACS5, kein Nachbar übernimmt den Platz) wird das Hauptfenster beim Abdocken um den Playlist-Bereich kleiner (Verhalten seit BUG-083/N10). Beobachtet: es wird größer. Verdacht [UNBESTÄTIGT]: Die N2-Regel „Abdocken behält die Größe, wenn ein Nachbar daneben liegt“ greift fälschlich, oder der leere Dock-Bereich zählt nach N2 in der Mindestgröße nicht mehr, während die Fenstergröße um `detach_delta` falsch herum angepasst wird.
**Untersuchung:** Mit dem gebauten JAM Dark (auch unter dem Namen `JAMDark-0.14.1.jamps`) nicht nachvollziehbar: Abdocken verkleinert das Hauptfenster in allen geprüften Fällen (Standardgröße, vergrößert auf 700 × 600, mit Bibliothek, durch Ziehen, nach wiederhergestellter Lage, wiederholt, mit verborgener Playlist); die Nachbar-Regel (N2) greift bei JAM Dark nicht. Fensterschicht unter Wayland (Größenwunsch an den Compositor) und Skalierung nicht im Unit-Test abbildbar.
**Lösung (Absicherung):** `winlayout.rs` `detach_playlist`: Ohne Nachbarn, der den Platz übernimmt, wird das Hauptfenster beim Abdocken nie größer als vorher (Breite und Höhe je höchstens wie vorher). Schritte zum Nachstellen erbeten (Rückfrage 541).
**Tests:** `winvis.rs` `jamdark_detach_never_enlarges` (JAM Dark unter beiden Dateinamen, 700 × 600: Abdocken → 700 × 230, Andocken → 700 × 600, wiederholt und durch Ziehen; ACS5-Ausfuhr in kleinerer Größe wird nicht größer). M5-Tests unverändert grün.
**Status N1:** abgesichert, nicht nachgestellt (0.14.2, t142-n1; Rückfrage 541).
**Präzisierung (Antwort 541):** Das Hauptfenster ist nach dem Abdocken größer als die reine Player-Größe; Wayland, 4K, 130 %. Unter X11 (Xvfb, 100/130 %) vom Spec-Team nicht nachstellbar.
**Nachgestellt N2:** weston headless mit Ausgabefaktor 2 (`--scale=2`), JAM Dark, Playlist einblenden und über das Menü abdocken (Testzugang `JAMPLAYER_TEST_COMMAND` mit Befehlsfolge, `click:x,y`): logische Größe eingeblendet 1120 × 900 statt 560 × 450, nach dem Abdocken 1120 × 230 bzw. 1120 × 231 (erzwungene 130 %) statt 560 × 230, nach Neustart mit abgedockter Playlist 2240 × 460. Mit Ausgabefaktor 1 (auch 130 %) richtig.
**Ursache:** Fensterschicht (`jam-render` `window.rs`): Betritt ein Fenster eine Ausgabe mit anderem Faktor, behält winit die Größe des Compositors und meldet die Gerätegröße · neuem Faktor (`ScaleFactorChanged`). `check_scale` rechnete die logische Größe aus dieser schon umgerechneten Gerätegröße mit der alten eigenen Skalierung (automatisch: 100 % statt 200 %) bzw. tat bei erzwungener Skalierung (Prozentwert unverändert) gar nichts – die logische Größe verdoppelte sich. Die Skin-Engine bekam 1120 Breite; Abdocken zieht bei `.jamps` nur die Höhe des Dock-Bereichs ab, die Breite blieb. Die gespeicherte Lage trug die verdoppelte Größe in den nächsten Start. Weitere Fenster (abgelöste Playlist) behandelten den Faktorwechsel gar nicht. Weder `detach_delta` noch Mindest-/Höchstgröße waren die Ursache.
**Lösung N2:** Beim Faktorwechsel wird die logische Größe von vorher bestimmt (vorgeschlagene Größe · alter/neuer Faktor, geteilt durch die eigene Skalierung, `logical_from`) und das Fenster auf diese Größe · Skalierung gebracht, Mindest- und Höchstgröße neu gesetzt – beim Hauptfenster auch bei unverändertem Prozentwert, bei weiteren Fenstern je Fenster mit dessen zuletzt gesehenem Faktor. Die Absicherung aus N1 bleibt.
**Tests N2:** `wayland.rs` `wayland_scale2_detach_keeps_player_size` (eigener weston headless: Faktor 2 mit 130 % und automatisch, Faktor 1 mit 130 %; eingeblendet 560 × 450, abgedockt 560 × 230, nach Neustart 560 × 230, je ±1 px – vorher rot, siehe oben), `command_size_parser`; `jam-render` `logical_size_before_scale_change`.
**Geprüft, ohne Befund bzw. nicht nachstellbar:** Ausgabefaktor 1 mit 130 % und automatisch; Neustart mit abgedockter Playlist (nach der Behebung richtig). Strg+Ziehen und Abdocken durch Ziehen sowie selbst geänderte Fenstergröße unter weston headless nicht nachstellbar (kein Eingabegerät); Strg+Ziehen deckt `wayland_ctrl_drag_docks_playlist` (Faktor 1) ab, geänderte Größen die Unit-Tests aus N1. Gebrochene Faktoren über `wp_fractional_scale` (GNOME/KDE mit 130 %) kann weston 10 nicht; dort meldet winit 1,3 und der automatische Wert ist 130 % – die Rechnung ist dieselbe (Unit-Test), am echten System zu bestätigen (Rückfrage 544).
**Grenze:** Erzwungene Skalierung, die nicht zum Ausgabefaktor passt (130 % auf Faktor 2), rundet über die Größe des Compositors: ±1–4 px (z. B. 560 × 231), ungerade Puffergrößen bei Puffer-Faktor 2 (Rückfrage 544).
**Status:** behoben (0.14.2, t142-n2; Bestätigung am echten System offen, Rückfrage 544).


**Nachtrag Prüfliste 0.14.2 (Projektinhaber, Wayland 130 %):** noch nicht ok; Behebung für Ausgabefaktor 2 (N2) reicht am echten System nicht. Vom Projektinhaber zurückgestellt („kümmern wir uns später drum“). Offen: Skalierungseinstellung (Automatisch/fest) und gebrochener Faktor des Compositors (Rückfrage 544).
## BUG-100 – Lesezeichen von Radiosendern: kryptischer Name, nicht in der Bibliothek

**Gemeldet:** Prüfliste 0.14.1. Ein aus der Radio-Playlist hinzugefügtes Lesezeichen erscheint im Lesezeichen-Menü des Hauptfensters mit einem Namen wie `regc-90s90srnb9791660-mp3-192-2459421` (letzter Teil der Stream-Adresse) und fehlt im Reiter „Lesezeichen“ der Musikbibliothek.
**Erwartet:** Name = Sendername (Titel des Playlist-Eintrags bzw. ICY-Name), Eintrag auch in der Bibliothek.
**Ursache:** Der Name kam aus `TrackInfo::display_name` (bei Adressen der letzte Pfadteil); der Reiter „Lesezeichen“ übernahm nur Lesezeichen mit Dateipfad (`as_path`), Adressen fielen heraus.
**Lösung:** Lesezeichen merken ihren Typ (`BookmarkKind`: Datei, Podcast, Radio; Sitzung `bookmarks[].kind`, bei Dateien weggelassen). Name eines Adress-Eintrags = Titel des Playlist-Eintrags (Sendername). Der Reiter „Lesezeichen“ zeigt alle Lesezeichen, Adressen mit der Adresse als Pfad. Beim Laden der Sitzung bzw. der Podcast-Bibliothek werden Lesezeichen, die noch die Adresse (oder deren letzten Teil) als Namen tragen, mit Sendername bzw. Folgentitel ergänzt (`bmctl.rs` `improve_bookmarks`).
**Tests:** `bmctl.rs` `address_names_and_episode_names`, `loading_improves_address_named_bookmarks`; `mlwin.rs` `bookmarks_tab_lists_urls_and_removes_bookmarks`; `jam-session/tests/state.rs` (Typ gespeichert und geladen).
**Status:** behoben (0.14.2, t142-n1).

## BUG-101 – Lesezeichen von Podcast-Folgen fehlen in der Bibliothek

**Gemeldet:** Prüfliste 0.14.1. Aus der Podcast-Playlist hinzugefügte Lesezeichen erscheinen nicht im Reiter „Lesezeichen“ der Musikbibliothek. Name soll Folgentitel (Podcastname) sein.
**Ursache:** wie BUG-100 (nur Dateipfade im Reiter; Name aus der Datei bzw. Adresse).
**Lösung:** Lesezeichen einer Folge (Datei oder Adresse aus der Podcast-Bibliothek bzw. Eintrag der Playlist „Podcasts“) heißen „Folgentitel – Podcast“ und haben den Typ Podcast; sie erscheinen im Reiter „Lesezeichen“. Vorhandene Lesezeichen werden beim Laden verbessert (siehe BUG-100).
**Tests:** wie BUG-100.
**Status:** behoben (0.14.2, t142-n1).

## BUG-102 – Lesezeichen lassen sich nicht mehr entfernen

**Gemeldet:** Prüfliste 0.14.1. Regression [UNBESTÄTIGT, seit wann]. Weder im Hauptfenster-Menü noch in der Bibliothek lässt sich ein Lesezeichen löschen.
**Ursache:** Keine Regression: `Bookmarks::remove` gibt es seit Phase 3 (41e1c90), eine Bedienung dafür gab es laut Git-Verlauf nie (weder Menü noch Bibliothek). Zusätzlich gefunden: Im Reiter „Lesezeichen“ der Bibliothek schlossen Entf bzw. „Ausgewählte entfernen“ die *Dateien* der markierten Zeilen aus der Bibliothek aus, statt die Lesezeichen zu entfernen.
**Lösung:** Lesezeichen-Menü des Hauptfensters: Untermenü „Lesezeichen entfernen“ mit allen Lesezeichen (gesperrt ohne Lesezeichen). Bibliothek, Reiter „Lesezeichen“: Entf, Kontextmenü „Lesezeichen entfernen …“ und die Aktion „Ausgewählte entfernen“ fragen nach und entfernen die markierten Lesezeichen; Doppelklick bzw. Eingabe spielt das Lesezeichen, „An Playlist senden“ hängt die Lesezeichen an.
**Tests:** `skinwin.rs` `delete_sort_and_bookmark_menus` (erweitert: Untermenü, Entfernen bis leer), `mlwin.rs` `bookmarks_tab_lists_urls_and_removes_bookmarks`.
**Status:** behoben (0.14.2, t142-n1).

## BUG-103 – Podcast: Player zeigt nur den Podcastnamen, nicht die laufende Folge

**Gemeldet:** Prüfliste 0.14.1. Bei Wiedergabe einer Folge steht oben im Player nur der Titel des Podcasts. Erwartet: Titel der Folge als Titel, Podcastname als Interpret/Album.
**Ursache:** Die Anzeige nahm die Tags der Datei bzw. des Streams; viele Folgen tragen dort nur den Podcastnamen.
**Lösung:** Läuft ein Eintrag der Playlist „Podcasts“, gelten Titel, Interpret und Album des Eintrags (aus dem Feed: Folgentitel, Autor, Podcastname) für die Anzeige des Players, soweit nicht leer.
**Tests:** `skinwin.rs` `podcast_episode_shows_episode_title`.
**Status:** behoben (0.14.2, t142-n1).

## BUG-104 – Podcast-Playlist: Sortierung nach Datum falsch

**Gemeldet:** Prüfliste 0.14.1. Sortieren nach Datum ergibt nicht die Reihenfolge der Erscheinungsdaten. Verdacht [UNBESTÄTIGT]: Es wird nach Dateidatum/Text statt nach Erscheinungsdatum (`pubDate`) sortiert, oder das Datum wird als Text (RFC 2822) verglichen.
**Ursache:** Beides teilweise: Die Playlist „Podcasts“ wurde nach dem Datumstext der Einträge sortiert; Sortieren nach Datum verglich in allen Playlists Text. `pubDate` mit ausgeschriebenem Wochentag/Monat oder Zonennamen wie CET/CEST wurde nicht erkannt.
**Lösung:** Neues Modul `jam-playlist` `date` (`date_key`: ISO, RFC 2822 mit Zonen ±HHMM und Namen, TT.MM.JJJJ → Zeitpunkt; `date_cmp`: erkannte Daten nach Zeitpunkt, erkannte vor unerkannten, sonst natürlicher Textvergleich). Playlist „Podcasts“ nach `published` (Zeitpunkt aus dem Feed) sortiert; „Sortieren nach Datum“ vergleicht Zeitpunkte; Feed-Leser nutzt dieselbe Erkennung.
**Tests:** `jam-playlist` `date::dates_compare_as_points_in_time`; `pcctl.rs` `podcast_playlist_sorted_by_publication_time`; `jam-net` Feed-Tests (CET/CEST).
**Status:** behoben (0.14.2, t142-n1).

## BUG-105 – Skin-Editor: `.jamps` erscheinen nicht im Datei-Öffnen-Dialog

**Gemeldet:** Prüfliste 0.14.1. Der Dateibrowser des Skin-Editors zeigt `.jamps`-Dateien nicht an; damit lässt sich z. B. `JAMDark-0.14.1.jamps` nicht öffnen.
**Ursache:** Die Dateiauswahl lief ohne Filter (das Portal zeigt dann je nach Umgebung nur bekannte Typen); das Ablegen erkannte nur `.acs5/.acs4/.acs3/.acs` als Skin – eine abgelegte `.jamps` wurde als Ressource importiert.
**Lösung:** Dateiauswahl „Skin öffnen“ mit Filter „Skins (.jamps, .acs5, .acs4, .acs3)“ (voreingestellt, groß und klein) und „Alle Dateien“; Ablegen erkennt `.jamps` als Skin (`SKIN_EXTENSIONS`, `is_skin_file`).
**Tests:** `jam-skin-editor` `jamps_in_open_dialog_and_drop`.
**Status:** behoben (0.14.2, t142-n1).

## Wünsche aus der Prüfliste 0.14.1 (0.14.2)

- **W-1 Lautstärkeverlauf einstellbar:** Einstellungen › Wiedergabe: Auswahl „Lautstärkeregler: logarithmisch (Standard) / linear / gehörrichtig (Loudness)“ – die Kennlinien gibt es schon (`VolumeCurve`, bisher nur `--curve`). Sofort wirksam, in der Sitzung gespeichert.
- **W-2 Podcast-Einträge in der Playlist:** zweite Zeile zeigt bei Podcast-Folgen das Erscheinungsdatum (und Dauer) statt Herkunft/Qualität/Größe; Datum auch als Spalte bzw. Sortierschlüssel sichtbar.
- **W-3 Lesezeichen mit Typ:** Lesezeichen zeigen ihren Typ (Datei, Podcast, Radio) – Symbol bzw. Kennzeichen im Menü und in der Bibliothek.
- **W-4 JAM Dark:** Spaltenköpfe der Bibliothek etwas höher.

**Umsetzung (0.14.2, t142-n1):**
- W-1: Einstellungen › Wiedergabe › „Lautstärkeregler“ (logarithmisch (Standard) / linear / gehörrichtig); wirkt sofort, gespeichert mit den Klangeinstellungen der Sitzung (`dsp.volume_curve`). Test: `skinwin.rs` Einstellungen-Test (Lautstärkeregler durchschalten, Sitzung enthält `Loudness`).
- W-2: Zeile 2 einer Podcast-Folge in der Playlist: Datum `:: Dauer` (was bekannt ist; Datum nach Antwort 543 in Ortszeit, Deutsch `TT.MM.JJJJ`, Englisch `JJJJ-MM-TT`, auch im Podcast-Fenster; t142-n2, Test `date_format_per_language`), statt Format/Abtastrate/Größe (`TrackData::second_line`). Datum als Sortierschlüssel gibt es schon (Sortieren › Datum, vergleicht jetzt Zeitpunkte, BUG-104). Test: `pcctl.rs` `podcast_playlist_sorted_by_publication_time`.
- W-3: Lesezeichen-Menü zeigt rechts den Typ (Datei/Podcast/Radio), die Bibliothek in der Spalte „Labels“ des Reiters „Lesezeichen“. Tests: `skinwin.rs` `delete_sort_and_bookmark_menus`, `mlwin.rs` `bookmarks_tab_lists_urls_and_removes_bookmarks`.
- W-4: Spaltenköpfe 5 px höher (`theme-jamdark.md` v0.5; Theme-Baukette kennt dafür `content="l,t,r,b"`). Tests: `winvis.rs` `jamdark_library_header_taller`, `jam-tools` `theme`-Test.

- **W-5 JAM Dark:** Spaltenköpfe der Bibliothek noch etwas mehr Innenabstand (Prüfliste 0.14.2; nach W-4 +5 px „ok, aber gerne noch etwas mehr padding“).
  **Umsetzung (0.14.2, t142-n3):** 10 px höher als in 0.14.1 (Inhaltsabstand oben und unten je 5 px), Text 8 px vom linken und rechten Rand (`content="8,5,8,5"`, `theme-jamdark.md` v0.6, `make themes-gen`). Test: `winvis.rs` `jamdark_library_header_taller` (angepasst: +10 px, Abstände je dpi-Variante).

## BUG-106 – Playlist: „Sortieren nach Album“ zeigt in den Gruppenüberschriften den Ordnernamen

**Gemeldet:** nach 0.14.2 (Projektinhaber). Erwartet: Nach dem Sortieren nach Album tragen die Gruppenüberschriften den Albumnamen (aus den Tags), nicht den Ordnernamen.
**Status:** behoben in 0.14.3 (t143-n1).
**Ursache:** Die Gruppen bildeten sich immer aus dem Ordner (`%FileDir`); nach Album gruppierte nur die Playlist „Podcasts“.
**Lösung:** „Sortieren nach Album“ setzt an der Playlist `group_by_album` (Gruppen nach Album aus den Tags, Einträge ohne Album weiter nach Ordner); eine andere Sortierung oder Mischen kehrt zu den Ordnern zurück, Umkehren behält die Art. Die Einstellung wird mit der Sitzung gespeichert (`group_by_album`, ältere Versionen übergehen das Feld).
**Tests:** `skinwin.rs` `sort_by_album_groups_by_album`; `jam-session` `state.rs` (Rundweg mit `group_by_album`).

## BUG-107 – M5: Hervorhebung beim Überfahren in der Musikbibliothek weiß auf weiß

**Gemeldet:** nach 0.14.2. Beim Überfahren einer Zeile in der Bibliothek (Tabelle/Baum) sind Hintergrund und Text weiß; der Text ist unlesbar. Verdacht [UNBESTÄTIGT]: Hot-Zustand nimmt Textfarbe bzw. Hintergrund aus falscher Quelle (z. B. Auswahlfarbe statt Hot-Farbe der Liste, oder Schrift „Hot“ fehlt → weiß).
**Status:** behoben in 0.14.3 (t143-n1, nach Antwort 545 überarbeitet in t143-n2).
**Ursache:** JamPlayer zeichnet für die Zeile unter der Maus keinen eigenen Hintergrund (keine Spec beschreibt einen), nahm aber seit S10 (BUG-065) die Textfarbe `RowColorHoveredText` der Stilgruppe. Diese Farbe ist für den Hot-Hintergrund des Skins gedacht; auf dem normalen Listenhintergrund ist sie in M5 weiß auf weiß, in Messa dunkelgrau auf dunkelgrau.
**Lösung (t143-n1, Übergang):** normale Zeilenfarbe und eine eigene Fläche mit Deckkraft 0x28.
**Lösung (t143-n2, Antwort 545):** Ursache laut Spec-Team: M5 und Messa verweisen bei `RowColorHovered` und `RowColorHoveredText` auf `Skin.Color.None` (Value 0, durchsichtig); die durchsichtige Farbe wurde als echte Textfarbe genommen. Jetzt: `RowColorHovered` wird nach Zeilen-/Wechselfarbe und vor Auswahl/Fokus gezeichnet, `RowColorHoveredText` gilt als Textfarbe – beide nur mit Alpha > 0, sonst normale Textfarbe ohne Fläche. Die eigene Fläche 0x28 entfällt. Regel in `skin-list-controls.md` §3.1 nachgetragen. Die Playlist hat keine `RowColor*`-Eigenschaften und keinen Hover-Zustand; sie braucht die Regel nicht (Rückfrage 547).
**Tests:** `list_controls.rs` `library_rows_use_row_text_colors` (angepasst: Farben gesetzt → Hintergrund und Text unter der Maus), neu `library_hover_with_transparent_colors_draws_nothing`.

## BUG-108 – Messa: Hervorhebung beim Überfahren in der Musikbibliothek dunkelgrau auf dunkelgrau

**Gemeldet:** nach 0.14.2. Wie BUG-107, dunkle Farben. Vermutlich dieselbe Ursache.
**Status:** behoben in 0.14.3 (t143-n1), gemeinsam mit BUG-107 (dieselbe Ursache).

## BUG-109 – Eingabefeld mit Dateidialog: Fenster ändert Größe, Fensterknöpfe tot

**Gemeldet:** nach 0.14.2. Klick auf ein Eingabefeld, das einen Ordner-/Dateidialog öffnet (z. B. Einstellungen › Zielordner für Radioaufnahmen): Das Fenster ändert seine Größe, die Fensterknöpfe (Schließen usw.) reagieren danach nicht mehr; schließen nur noch mit Esc. Projektinhaber: Wayland, 4K/130 %.
**Status:** abgesichert in 0.14.3 (t143-n1), nicht nachgestellt; Bestätigung am echten System offen (Rückfrage 546).
**Befund:** Unter weston (X11-Backend in Xvfb, Eingaben per XTEST) mit Ausgabefaktor 2 (Skalierung automatisch und 130 %) und Faktor 1 mit 130 %: Einstellungen › Aufnahme › Zielordner öffnet die Auswahl (im Container ohne Portal und zenity die Meldung „Keine Dateiauswahl“), der Dialog behält seine Puffergröße, „Schließen“ wirkt. Ein Mechanismus passt zum Bild: Dialoge fester Größe (Einstellungen, Konverter, Radio, Planer, Podcasts, intelligente Playlist, Info) werten die Maus nach ihrer festen Größe aus, gezeichnet wurde aber in der Größe, die der Compositor vorgab. Setzt der Compositor die Größe beim Öffnen bzw. Schließen des (modalen) Portal-Dialogs um, liegen die gezeichneten Knöpfe woanders als ihre Klickflächen; Esc wirkt weiter.
**Lösung:** Die Fensterschicht zeichnet weitere Fenster in den Grenzen ihrer Mindest-/Höchstgröße (wie das Hauptfenster) und erbittet bei einem Fenster fester Größe die eigene Größe erneut, wenn der Compositor eine andere setzt (`fixed_size_mismatch`).
**Tests:** `jam-render` `fixed_dialogs_keep_their_size`; `wayland.rs` `wayland_settings_folder_field_keeps_dialog_usable` (weston, Faktor 2 automatisch/130 %, Faktor 1/130 %).

## BUG-110 – Skin-Editor: Klickbereiche der Vorschau passen nach Zoomwechsel nicht mehr

**Gemeldet:** nach 0.14.2. Seit der Skalierung (BUG-088): Beim ersten Start steht die Vorschau auf 130 %, Rahmen passen und sind bearbeitbar. Nach einem Wechsel der Zoomstufe kommt man nicht mehr auf 130 % zurück, und bei keiner Zoomstufe passen Rahmen bzw. Klickbereiche noch zu den Elementen; Elemente lassen sich nicht mehr auswählen/verändern. Verdacht [UNBESTÄTIGT]: Oberflächen-Skalierung (`--scale`/`ui_scale`) und Vorschau-Zoom werden bei der Umrechnung Maus ↔ Skin-Koordinaten doppelt oder gar nicht berücksichtigt; die Zoomliste kennt 130 % nicht.
**Status:** behoben in 0.14.3 (t143-n1).
**Ursache:** Die Stufen waren fest 100/125/150/175/200 %; die Startstufe (Faktor des Editorfensters, z. B. 130 %) fehlte. Bei jeder anderen Stufe als der des Fensters zeigte die Vorschau das skalierte Ruhebild, Maus und Rahmen rechneten aber weiter 1:1 in Skin-Pixeln (D5: „nur zum Ansehen“) – Rahmen passten nicht, Klicks gingen ins Leere.
**Lösung:** Stufenliste = feste Stufen plus die des Fensters, aufsteigend, ringsum. Umrechnung an einer Stelle (`Editor::to_skin`/`to_view`): Skin = logisch · Fensterfaktor / Zoom (Fensterfaktor und Zoom je genau einmal); Klick, Griffe, Ziehen (Schwelle in Fensterpixeln), Auswahlrahmen, Hilfslinien und Gummiband nutzen sie. Die skalierte Vorschau ist damit auch bearbeitbar.
**Tests:** `tests_z6.rs` `preview_hits_at_every_zoom_and_window_scale` (alle Stufen, Fenster 100 % und 130 %, Klick und Ziehen).

## BUG-111 – Skin-Editor: „Verwendete Ressourcen“ folgt Verweisen über das Ressourcenverzeichnis nicht

**Gemeldet:** nach 0.14.2, Beispiel Messa `mwbMenu`. Beobachtet (Spec-Team, Skin-Daten): `mwbMenu.Skin` → `link="Skin.TextureEx.Button.Menu"`; im Ressourcenverzeichnis (Schema) ist das ein Eintrag `ResourceClassName` `TASETexture` mit `Resource` = `Skin.TextureEx.Button.MenuResource` (`Scalable="1"`); dazu gibt es den Bildsatz `Skin.TextureEx.Button.MenuResource.imgset` mit `dpi` 96/120/144/192 → `…MenuResource`, `…-120`, `…-144`, `…-192`. Der Editor zeigt beim Button unter „verwendete Ressourcen“ nichts.
**Erwartet:** Die Kette Element → Verzeichniseintrag → Ressource → Bildsatz → DPI-Varianten wird angezeigt (und ist anklickbar).
**Status:** behoben in 0.14.3 (t143-n1).
**Ursache:** „Verwendete Ressourcen“ suchte nur Eigenschaftswerte, die einen Ressourcennamen nennen; ein `link` ist die ID eines Verzeichniseintrags (`skin-resources.md` §4.1) und wurde nicht aufgelöst.
**Lösung:** Das Modell liest das Verzeichnis des Schemas (`Resources::from_schema`) und verfolgt Bildeigenschaften mit `link` über die Einträge (`TASETexture`/`TACLResourceTexture`, Verweisketten, Zyklen enden wie in der Engine) zur Bildressource, ihrem Bildsatz (`.imgset`) und dessen DPI-Varianten. Der Inspektor zeigt jedes Glied als Zeile (Eintrag mit Klasse und Zusatzattributen wie `Scalable=1`; fehlende Varianten als „fehlt“); Klick springt zur Ressource (Eintrag: zur Bildressource). Umgekehrt nennen Bild, Bildsatz und Varianten das Element („Skin → ID“).
**Tests:** `tests_res.rs` `used_resources_follow_directory_chain` (eigenes Muster: zwei Einträge in Kette, Bildsatz 96/120/144/192, 192 fehlt).

- **W-6 Playlist:** Kontextmenü „Alle Gruppen einklappen“ / „Alle Gruppen ausklappen“.
  **Umsetzung (0.14.3, t143-n1):** zwei Einträge am Ende des Kontextmenüs (nach „Sortieren“), jeweils nur verfügbar, wenn es etwas zu tun gibt; ein Fokus auf einem verborgenen Eintrag geht an den Kopf seiner Gruppe, der Bildlauf bleibt in den Grenzen. Tests: `skinwin.rs` `playlist_menu_collapses_and_expands_all_groups`, `playlist_context_menu` und `gui.rs` `context_menu_items` (angepasst: drei Zeilen mehr).

## Rückmeldungen Prüfliste 0.14.3 (für 0.14.4)

- **BUG-112 – Farbschemata der Skins (M5, Messa):** Die Skins bieten Hell/Dunkel/Auto (Skript `ThemeSwitcher`, Menü `ThemeSwitcherMenu`, `AIMPMainForm.NightMode`); JamPlayer zeigt nicht die vorgesehenen Farben, u. a. die Hervorhebung beim Überfahren (`Skin.Color.Item.Hovered`). Prüfen: Umschalten über den Skin-Knopf, NightMode aus dem Desktop, Neuauflösen der Farben nach `EndUpdateResources`, Zuordnung der Listenfarben je Liste. Spec: skin-library.md §3d.
- **BUG-106 Nachtrag:** Gruppenüberschrift nach „Sortieren nach Album“: „Interpret – Album“ (Interpret weiter davor); ohne Album: Ordnername in Klammern, z. B. „Interpret – (Ordner)“ [Vorschlag: ohne Interpret nur „(Ordner)“].
- **W-7 Bibliotheksfilter je Spaltenart:** Textfilter mit Ergänzung (Album, Interpret, Titel) mit „(leer)“ und „alle“; Bereichsfilter von–bis für Jahr und Zuletzt gespielt (mit kleinem Kalender); Auswahlliste nur noch für Genre/Bewertung/Format; kein Filter bei #, Dateiname usw. Spec: skin-library.md §3c.

## BUG-112 – Farbschemata der Skins (M5, Messa): Hell/Dunkel/Auto wirken nicht

**Gemeldet:** Prüfliste 0.14.3. Die Skins schalten Hell, Dunkel und Auto per Skript (`ThemeSwitcher`, `FindResource(Name).Set('ID', Name + '.Light'/'.Dark')` zwischen `BeginUpdateResources`/`EndUpdateResources`), ausgelöst über `ThemeController` (`LogicalOperatorCounter`, `Module` 3) und `AIMPMainForm.NightMode` (`skin-library.md` v0.3 §3d). JamPlayer zeigte nicht die vorgesehenen Farben, u. a. bei der Hervorhebung beim Überfahren.
**Status:** behoben in 0.14.3 (t143-n3); Skin-Menü `ThemeSwitcherMenu` nach Antwort 548 in t143-n4.
**Befund (eigener Muster-Skin mit der beschriebenen Kette):** `Set('ID', …)` wirkt auf Verzeichniseinträge, nach `EndUpdateResources` werden die Farben neu aufgelöst und gezeichnet, auch die Listenfarben (`RowColorHovered` über einen Verzeichniseintrag) – innerhalb eines Formulars. Lücken: (1) Jedes Formular (Hauptfenster, eingebettete und eigene Fenster wie Bibliothek, Equalizer, Infobox) hat eigene Provider und ein eigenes Verzeichnis; die Änderung des Skripts blieb in dem Formular, in dem es lief, und die Wahl am Zähler ebenso. (2) Die Position von `ThemeController` wurde nicht gespeichert. (3) `NightMode` war fest 0. (4) Ein Zähler ließ sich nur per Klick, nicht über `Form::write_pin` (Menüeintrag eines anderen Fensters) setzen.
**Lösung:** Engine: Formulare melden von der Bedienung gesetzte Zählerpositionen und von Skripten geänderte Verzeichniseinträge (`Form::take_shared_changes`), der Player wendet sie auf alle Formulare des Skins an (`apply_shared_changes`, auch eingebettete; danach laufen dort die Zählerskripte) und zeichnet neu (`themectl.rs`). Positionen der Zähler ohne gebundene Quelle werden je Skin im Fensterzustand gespeichert (`WindowLayout::skin_counters`, Schlüssel Dateiname klein) und beim Start bzw. Skinwechsel vor dem Zeichnen gesetzt. `write_pin` setzt die Position eines Zählers. `NightMode` = 1, wenn das XDG-Portal `org.freedesktop.portal.Settings` `org.freedesktop.appearance` `color-scheme` = 1 meldet (`ReadOne`, ältere Portale `Read`; Änderungen über `SettingChanged` zur Laufzeit; ohne Portal 0; `jam-desktop` `appearance.rs`, `PlaybackState::night_mode`). Hervorhebung je Liste: die Listen lesen ihre eigenen `RowColor*`-Eigenschaften und lösen Verweise beim Zeichnen auf; mit Antwort 545 (nur Alpha > 0) gilt die Regel je Liste, auch nach dem Wechsel.
**Nachtrag t143-n4 (Antwort 548):** Provider `CustomContextMenu` lesen ihre Einträge `<items><item>` (`Caption` mit `@Lng:N;`, `RadioItem`, `RadioGroupIndex`, `Glyph`, Bindungen `Action`/`State`/`Accessibility`; `ProviderItem`). Ein Knopf an `<Menü>.ContextMenu` öffnet das Menü beim Rechtsklick (auch mit eigener `Action`), der Linksklick behält seine `Action`; ohne `Action` öffnet auch der Linksklick das Menü. Einträge: Radio-Punkt bzw. Haken, solange `State` wahr ist, gesperrt bei `Accessibility` = 0; die Wahl schreibt den Wert des `Action`-Ausdrucks in den Quell-Pin (Zähler `ThemeController.Position`, Pin eines Elements, sonst Aktion) – über die geteilten Änderungen in allen Formularen und je Skin gespeichert (`Form::custom_menu_entries`/`custom_menu_choose`, `extractl.rs`, Befehle `custom:<Nr>`). `State`/`Accessibility`/`Action` mit Ausdruck wirken an Knöpfen wie bisher (Einzelbild, Verfügbarkeit, Pin schreiben). Ohne Einträge zeigt das Menü weiter das Hauptmenü (Antwort 489). `Glyph` wird gelesen, aber nicht gezeichnet (Radio-Punkt hat Vorrang; Bilder anderer Ressourcen kennt das Menü nicht).
**Nachtrag t143-n4 (Hover-Farben, §3d):** Tabelle und Baum bleiben bei der Regel aus Antwort 545 (M5/Messa: keine Hervorhebung, wie die Referenz). Der Filterdialog (W-7) übernimmt die Farben aus `MLTable` › `StyleFilterBox` › `StyleTreeList` (`Form::filter_box_colors`): `BackgroundColor` (Grund, Felder), `RowColor1`/`RowColor2` (Zeilen der Listen), `RowColorHovered`/`RowColorHoveredText` (Zeile unter der Maus), `RowColorText` (Schrift), `RowColorSelectedText`, `BorderColor`; Auswahl wie in der Tabelle als Schriftfarbe mit Deckkraft 0x50 [Festlegung W2]. Werte mit Alpha 0 gelten als nicht gesetzt; ohne Werte die bisherigen Farben. Nach einem Farbschema-Wechsel werden sie neu gelesen.
**Tests:** `jam-skin-engine` `theme_b112.rs` (`theme_switcher_chain_recolors`, `theme_choice_reaches_other_forms`, `hover_color_follows_theme`, `night_mode_from_playback_state`); `jam-desktop` `appearance_portal.rs` (Test-Portal auf privatem Bus: Startwert, Wechsel, älteres Portal, kein Portal), `appearance.rs` (Varianten); `themectl.rs` `theme_position_saved_per_skin`; t143-n4: `pins_h5c.rs` `custom_context_menu_items`, `themectl.rs` `theme_menu_from_button_context`, `theme_b112.rs` `filter_box_colors_follow_theme`, `filterwin.rs` `skin_filter_box_colors`.

**BUG-106 Nachtrag (0.14.3, t143-n3):** Nach „Sortieren nach Album“ heißen die Gruppen „Interpret – Album“ (Albuminterpret, sonst Interpret), ohne Album „Interpret – (Ordner)“, ohne Interpret „(Ordner)“ bzw. nur das Album (`artist_album_name`, `PlaylistData::album_with_artist`; die Playlist „Podcasts“ bleibt bei den Podcastnamen). Tests: `playlist.rs` `album_groups_with_artist` (neu), `skinwin.rs` `sort_by_album_groups_by_album` (angepasst: „Band – Alpha“).

**W-7 Umsetzung (0.14.3, t143-n3, `skin-library.md` v0.3 §3c):**
- Filterknopf je Spaltenart: Titel, Album, Interpret → Textfilter im eigenen Dialog (Eingabezeile, bis zu zehn Vorschläge „enthält“ ohne Groß-/Kleinschreibung, Eingabe/Klick nimmt den Vorschlag, Eingabe ohne Wahl den Text als „enthält“-Eintrag, ✕ je Eintrag, feste Einträge „alle“ und „(leer)“, OK/Abbrechen). Jahr → Bereich von–bis (nur Jahreszahlen, ↑/↓ und Mausrad ±1), Zuletzt gespielt → Bereich mit Datum nach Sprache (`TT.MM.JJJJ` bzw. `JJJJ-MM-TT`, beide angenommen) und kleinem Kalender (Monat blättern, Tag anklicken); jeweils „(leer)“ und „alle“. ODER innerhalb einer Spalte, UND zwischen Spalten.
- Auswahlliste (Menü wie N6) bleibt für Genre, Labels (Format/Typ) und die Bewertungen; „#“, Dateiname und Dauer haben keinen Filterknopf mehr. Spalten wie Albuminterpret, Komponist, Pfad, Größe, Bitrate, Abtastrate, Spielzähler, Hinzugefügt hat die Tabelle nicht (Rückfrage 549).
- Aktiver Filter: Symbol in Akzentfarbe, Zähler folgt; Zustand je Ansicht in der Sitzung (`LibraryColumns::text`, `ranges`).
- Leistung: 10 000 Titel, Vorschläge und Neuzeichnen je Taste im Debug-Build unter 150 ms (Messung im Test).
- Ortszeit (Antwort 549, t143-n4): Spalte „Zuletzt gespielt“ und ihr Bereichsfilter rechnen in Ortszeit (Sommerzeit je Zeitpunkt, `mlwin::date_text`/`local_offset`, `filterwin::today`); gespeichert bleibt UTC. Test: `mlwin.rs` `texts` (angepasst: `date_text_at` mit festem Abstand, Bereichswert über Mitternacht).
- Tests: `filterwin.rs` (`text_filter_completion_and_entries`, `at_most_ten_suggestions`, `completion_fast_with_10000_titles`, `year_range`, `date_range_with_calendar`), `mlwin.rs` `text_and_range_filters`, `text_filter_fluid_with_10000_titles` (neu), `column_headers_sort_and_filter` und `column_headers_embedded` (angepasst: Auswahlliste an „Genre“ statt „#“, Spalten schmal gezogen), `lists_v03.rs` `case15_mltable` und `case16_mltable_borders_empty` (angepasst: kein Filterknopf bei „#“, Lage am Knopf von „Title“ geprüft), `mlwin.rs` `rows_show_cells` (angepasst: Genre „G1“ der Testbibliothek).

## Rückmeldungen Prüfliste 0.14.3, zweite Runde

- **BUG-113 – Bibliotheksfilter als Dialogfenster:** Die neuen Filter (W-7) öffnen ein eigenes Fenster, das offen bleibt, wenn man ins Fenster dahinter klickt. Gewünscht: Aufklappfeld direkt am Spaltenkopf wie vorher, schließt bei erneutem Klick auf den Filterknopf oder Klick woanders. Spec: skin-library.md §3c v0.4.
- **BUG-114 – Farbschema-Menü M5 unlesbar:** Rechtsklick auf das Paletten-Symbol zeigt 5 Einträge, weiße Schrift auf weißem Grund. Ursache vermutlich: Menüstil des Skins (`<menu>`, `ColorID` der Schrift) nicht verwendet oder nach dem Farbschema nicht neu aufgelöst [UNBESTÄTIGT]; Trennlinie (`-`) und Häkchen-Eintrag prüfen. Spec: skin-library.md §3d.
- **BUG-115 – Eigene Fenster des Skins fehlen (M5 „Skin Settings“ u. a.):** Linksklick auf das Paletten-Symbol meldet „Fenster „opt.Visible“ wird noch nicht unterstützt (ignoriert)“. Betrifft alle eigenen Formulare mit `master` (M5: opt, EQ1, Lyrics, LyricsTRY, info, VisualizationFrame, QFI, DropWheel). Spec: skin-data-providers.md „Eigene Formulare des Skins als Fenster“.

## BUG-113 – Bibliotheksfilter als Dialogfenster

**Gemeldet:** Prüfliste 0.14.3, zweite Runde. Die Filter aus W-7 öffneten ein eigenes Fenster mit Titelleiste, das offen blieb, wenn man ins Fenster dahinter klickte.
**Status:** behoben in 0.14.3 (t143-n5).
**Befund:** Der Filter war ein weiteres Fenster (`ExtraSpec`, Schlüssel `FILTER_KEY`) mit eigener Titelleiste und Lage; Klicks in andere Fenster erreichten ihn nicht.
**Lösung:** Text-, Jahres- und Datumsfilter sind jetzt ein Aufklappfeld wie die Menüs (`PopupSpec`, X11 Fenster ohne Verwaltung, Wayland `xdg_popup`) ohne Rahmen und Titel, links am Spaltenkopf, Oberkante = Unterkante der Kopfzeile, angebunden an das Fenster der Bibliothek (eingebettet: Hauptfenster). Es schließt ohne Übernahme bei erneutem Klick auf den Filterknopf, bei jedem Klick in dasselbe oder ein anderes Fenster (der Klick wirkt sonst nicht), bei Esc, wenn der Compositor die Popups schließt (Wayland: Klick außerhalb, Fokusverlust), beim Verschieben und bei Größenänderung des Fensters. Tasten aus jedem Fenster gehen in das Feld, Vorschlagsliste und Kalender liegen darin. Die Auswahlliste (Genre, Labels, Bewertungen) öffnet ihr Menü ebenfalls links am Spaltenkopf (`filterctl.rs`, `filterwin.rs`, `mlwin.rs` `ml_header_anchor`). Testzugang `JAMPLAYER_TEST_COMMAND=ml.filter:<Spalte>|any`, dazu `sleep:<ms>`.
**Tests:** `mlwin.rs` `filter_dropdowns_close_like_menus` (neu), `text_and_range_filters` und `column_headers_sort_and_filter` (angepasst: Aufklappfeld statt Fenster, Menü an der linken Kante des Kopfs); `gui.rs` `library_filter_is_dropdown_x11` (neu: Fenster ohne Verwaltung unter dem Kopf, Esc und Klick in die Tabelle schließen); `wayland.rs` `wayland_filter_dropdown_and_skin_window` (neu: ein `xdg_popup` mit Anker unter dem Kopf, Klick ins Hauptfenster zerstört es).

## BUG-114 – Farbschema-Menü M5 unlesbar (weiß auf weiß)

**Gemeldet:** Prüfliste 0.14.3, zweite Runde.
**Status:** behoben in 0.14.3 (t143-n5).
**Befund (eigener Muster-Skin in M5-Bauart):** Der Menüstil `<menu>` wurde schon verwendet und bei jedem Öffnen neu aufgelöst, `ColorID` der Schrift hatte schon Vorrang. Den Grund setzt M5 aber über `ColorItem` (`Skin.Color.Menu.Item`, je Farbschema), das JamPlayer nicht kannte – der Grund blieb hell (F0F0F0), im dunklen Schema stand helle Schrift (EBEBEB) darauf. Trennlinie „-“ wurde als Eintrag gezeigt.
**Lösung:** `menu_look` liest `ColorItem` (Grund), `ColorItemSelected` (Eintrag unter der Maus) und `CornerRadius` (runde Ecken, außerhalb durchsichtig) [UNBESTÄTIGT, Rückfrage 550]. Einträge eines `CustomContextMenu`: Beschriftung „-“ ist eine Trennlinie (nicht wählbar), ohne `RadioItem` mit `State`-Bindung ein Häkchen-Eintrag, `Action` mit Ausdruck `(Value + 1) mod 2` schaltet um. Gilt für alle Menüs, auch das Hauptmenü (gleicher Stil).
**Tests:** `themectl.rs` `theme_menu_drawn_with_skin_menu_style` (neu: Muster-Skin mit Schrift-ID + `ColorID`, hell/dunkel; Pixel von Schrift und Grund in beiden Schemata, runde Ecke, Hauptmenü, Häkchen-Eintrag), `theme_menu_from_button_context` (angepasst: fünf Einträge mit Trennlinie und Häkchen-Eintrag).

## BUG-115 – Eigene Fenster des Skins fehlen (M5 „Skin Settings“ u. a.)

**Gemeldet:** Prüfliste 0.14.3, zweite Runde.
**Status:** behoben in 0.14.3 (t143-n5).
**Befund:** Formulare mit `master` und eigener Layoutdatei kannte der Player nur, wenn er sie selbst als Fenster vorsah (Infobox, Schnellinfo, Tray-Steuerung, Bibliothek, Equalizer, Playlist); `<Formular>.Visible` anderer Formulare wurde gemeldet und ignoriert, `.Visible` las 0.
**Lösung:** Alle übrigen Formulare aus `<forms>` mit `master` und eigener Layoutdatei, die kein Dock-Bereich zeigt, werden als eigene Fenster geladen (`jam_skin_engine::skin_window_forms`, `skinforms.rs`, Schlüssel ab 100). `<Formular>.Visible` als `Action` schaltet sie um (vor der Meldung), `.Visible` und `.Active` lesen 1, solange sie sichtbar sind [UNBESTÄTIGT, Rückfrage 551]. Geöffnet ohne Systemrahmen in der Größe des Formulars, beim ersten Mal mittig über dem Hauptfenster (X11; Wayland nach Compositor), verschoben über freie Flächen wie die übrigen Fenster. `RegisterInMenu` = True: Eintrag mit `DisplayName` im Hauptmenü (Haken = sichtbar). Sichtbarkeit und Lage je Skin im Fensterzustand (`WindowLayout::skin_windows`), beim ersten Start verborgen. Provider, Verzeichnis und Farbschema teilen sie mit den übrigen Fenstern (geteilte Änderungen aus BUG-112), auch `CustomContextMenu` aus ihnen. `CaptionAreaHeight`/`MagnetRectOffsets` werden wie bei den übrigen Fenstern nicht ausgewertet (Rückfrage 551).
**Tests:** `themectl.rs` `skin_owned_form_as_window` (neu: Knopf `opt.Visible` öffnet mittig, Schließen-Knopf, gleiche Lage, `opt.Active` blendet eine Fläche, Farbschema im Zusatzfenster, Menüeintrag, je Skin gespeichert), `skinforms.rs` `acs5_sample_has_skin_window` (neu); `gui.rs` `skin_owned_window_x11` (neu: Fenster „Skin Settings“, Größe, Farbe, mittig, Schließen-Knopf per XTEST, gleiche Lage); `wayland.rs` `wayland_filter_dropdown_and_skin_window` (neu: zweites `xdg_toplevel`, schließen, wieder öffnen); `jam-session` `state.rs` (angepasst: Feld `skin_windows` im Rundlauf).
- **BUG-116 – M5 „Skin Settings“ zu hoch und außerhalb des Bildschirms:** Fenster öffnet mit 314×1211 bei y = −350 statt 314×526 (Referenz). Ursache: Inhalt des `LayoutScrollView` zählt zur Anfangsgröße. Spec: skin-data-providers.md v0.8.
- **BUG-117 – Große schwarze Symbole über Beschriftungen (M5 „Skin Settings“):** `TextDisplay` mit Symbolschrift (`FluentSystemIcons-Filled`, Zeichen im privaten Unicode-Bereich) und `BlendingModeOpacity` = 10 wird mit Ersatzschrift und voller Deckkraft gezeichnet. Spec: skin-text.md v0.25.

## BUG-116 – M5 „Skin Settings“ zu hoch und außerhalb des Bildschirms

**Gemeldet:** Prüfung mit echtem M5 nach 0.14.3/N5. Das Fenster öffnete mit 314×1211 bei y = −350 (Referenz: 314×526, mittig über dem Hauptfenster, beim ersten Start sichtbar).
**Status:** behoben in 0.14.3 (t143-n6).
**Befund (Muster-Skin in M5-Bauart):** Die Mindestgröße zählte den Inhalt des `LayoutScrollView` (399 + 414 + 287) mit; die erste Lage wurde nicht auf den Bildschirm begrenzt; `InitialVisible` wurde nicht gelesen (erster Start verborgen); unter Wayland ohne Elternfenster.
**Lösung:** Ein `LayoutScrollView` trägt seinen Inhalt nicht zur Mindest- bzw. Anfangsgröße bei (`Form::children_size`); sein Inhalt wird in der eigenen Höhe angeordnet (mindestens die der Ansicht) und gerollt, Hintergrundobjekte im Inhalt zählen zur Inhaltshöhe (`content_height_at`). Erste Lage eines eigenen Fensters: mittig über dem Hauptfenster (Lage gemeldet oder aus der Fensterschicht), ganz im Bildschirm (`skin_window_first_pos`). `InitialVisible` (fehlt = sichtbar, `False` = verborgen) gilt ohne gemerkten Stand. Unter Wayland ist das Hauptfenster Elternfenster (`ExtraSpec::transient`, `xdg_toplevel.set_parent`, Antwort 551).
**Tests:** `jam-skin-engine` `skinwin_b116.rs` `scroll_view_content_not_in_initial_size` (neu: M5-Struktur → 314×526, Inhalt 399/414/287 rollbar); `skinforms.rs` `acs5_sample_has_skin_window` (angepasst: ohne `InitialVisible` beim Start sichtbar, mittig, Größe aus der Textur trotz höherem Inhalt der Ansicht (seit BUG-118 drei Blöcke, 180 Pixel), `transient`), `first_position_inside_screen` (neu); `themectl.rs` `skin_owned_form_as_window` (angepasst: `InitialVisible` = False); `gui.rs` `skin_owned_window_x11` (angepasst: beim Start sichtbar, im Bildschirm); `wayland.rs` `wayland_filter_dropdown_and_skin_window` (angepasst: beim Start offen, `set_parent`, Filter mit eigenem Skin).

## BUG-117 – Große schwarze Symbole über Beschriftungen (M5 „Skin Settings“)

**Gemeldet:** Prüfung mit echtem M5 nach 0.14.3/N5.
**Status:** behoben in 0.14.3 (t143-n6).
**Befund:** `TextDisplay` mit `FluentSystemIcons-Filled` bzw. `Segoe Fluent Icons` (nicht installiert) und Zeichen des privaten Unicode-Bereichs: die Rückfallschrift bzw. eine Ersatzschrift zeichnete das Zeichen (bzw. eine Ersatzglyphe); `BlendingModeOpacity` = 10 wurde nicht ausgewertet.
**Lösung:** Zeichen des privaten Bereichs (U+E000–U+F8FF, U+F0000–U+10FFFF) werden nur in der Schrift des Elements selbst gezeichnet (eingebettet, installiert oder Ersatztabelle, mit Glyphe); sonst entfallen sie ohne Vorschub, ein Text nur aus ihnen zeichnet nichts (`text::layout_text_in`, `FontDb::has_family`). `BlendingModeOpacity` (0–255, Vorgabe 255) ist die Deckkraft des Elements selbst (Farbe, Bild, Text; `Surface::with_opacity`) [UNBESTÄTIGT: Kinder, Rückfrage 552].
**Nachtrag (Antwort 550):** `ColorItem` und `ColorItemSelected` liegen über `Texture` (`MenuLook::item_color`, `item_color_selected`); die runden Ecken (`CornerRadius`) sind an der Kante geglättet.
**Tests:** `jam-skin-engine` `text.rs` `private_use_without_font_draws_nothing`, `private_use_in_own_font_drawn`, `blending_mode_opacity` (neu), `fallback_per_character` (angepasst: Ersatzglyphe an einem Zeichen außerhalb des privaten Bereichs); `ui_menus.rs` `item_colors_over_texture_and_smooth_corners` (neu); `skinforms.rs` `acs5_sample_has_skin_window` (Symbol ohne Schrift: keine Pixel; Deckkraft 10: 96 % des Grunds).
- **BUG-118 – Knöpfe in M5 „Skin Settings“ reagieren nicht (gefunden vom Spec-Team mit echtem M5, 2026-12-31):** Klicks auf die Radioknöpfe (Layout, Theme „Dark“, Playback „Simplified“) ändern nichts; der Schließen-Knopf oben (außerhalb des ScrollViews) wirkt. Die Knöpfe liegen in `Panel` › `LayoutContainer` › `LayoutScrollView` › `LayoutContainer31` (Knopf: `Button`, Skin `Skin.TextureEx.Skinopt`, `PlaceInfo anchors="0,0,1,1" margins="185,36,7,7" Size="26,26"`, Bindungen `Accessibility` `Value <> 2`, `Action` `2`, `State` `Value = 2` an `ThemeController.Position`; daneben die Beschriftung als eigener `Button` nur mit `Accessibility`). Außerdem änderte ein Klick auf „Dark“ im Farbschema-Menü (Rechtsklick Palette) unter Xvfb `ThemeController` nicht (gespeichert blieb 0) [UNBESTÄTIGT, ob nur die Testumgebung].

## BUG-118 – Knöpfe in M5 „Skin Settings“ reagieren nicht

**Gemeldet:** Spec-Team mit echtem M5, 2026-12-31: Die Radioknöpfe im ScrollView von „Skin Settings“ ändern nichts, der Schließen-Knopf wirkt; „Dark“ im Farbschema-Menü ließ `ThemeController` (auch in `skin_counters`) unter Xvfb bei 0.
**Status:** behoben in 0.14.3 (t143-n8; t143-n7 behob nur gebundene Zähler, Antwort 553: M5 bindet keine).
**Befund (eigener Muster-Skin mit der beschriebenen Struktur: Zusatzfenster › `LayoutContainer31` › `LayoutScrollView` › Block › `Panel` › Radioknopf `anchors` 0,0,1,1 mit `Accessibility`/`Action`/`State` an `ThemeController.Position`, Beschriftung als eigener `Button`, Leiste an `ScrollBarVert`):** Mit einem `LogicalOperatorCounter` als `ThemeController` wirken Klicks im ScrollView des Zusatzfensters, auch nach dem Rollen an der verschobenen Stelle (Trefferprüfung, Beschnitt und Zeichnen nutzen dieselben Rechtecke; die Beschriftung und die Container überdecken den Knopf nicht; `Accessibility` = 1). Auch der Klick auf einen Eintrag des Farbschema-Menüs per XTEST unter Xvfb ohne Fensterverwaltung wirkt und wird gespeichert – die Testumgebung ist nicht die Ursache. Beide Fehlerbilder entstehen dagegen, wenn der Zähler ein `ScriptableOperatorCounter` mit Binding auf `Position` ist (wie `ThemeSettingLayout` in M5, §9.1 v0.12): Schreiben in dessen `Position` wurde übergangen (`is_counter_position` schloss gebundene Zähler aus, der Ausgang war immer der Wert der Quelle); der Klick lief als unbekannte Aktion ins Leere, der Menüeintrag ebenso.
**Lösung:** Auch gebundene Zähler nehmen geschriebene Positionen an (Knopf mit `Action`, `write_pin` aus Menüs, geteilte Änderungen aus anderen Fenstern): Der Zähler merkt sich den Wert der Quelle beim Schreiben (`ProviderState::Counter::held`); solange die Quelle ihn behält, gilt die geschriebene Position, ändert sie sich, wieder die Quelle (`release_held_counters` in `refresh_bindings`) [UNBESTÄTIGT, Rückfrage 553]. Geschriebene Positionen gebundener Zähler werden wie die übrigen je Skin gespeichert; Zählerskripte laufen danach wie gewohnt.
**Tests:** `jam-skin-engine` `counter_b118.rs` `bound_counter_takes_writes_until_source_changes` (neu: Knopf, `write_pin`, Speichern, Quelle ändert sich); `skinforms.rs` `radio_buttons_in_scroll_view_react` (neu: Muster-Skin `acs5_skin_window` mit drei Blöcken, gebundener `ThemeController`, Klick, Mausrad bis ans Ende, Klick an der verschobenen Stelle, alte Stelle trifft nicht mehr); `themectl.rs` `radio_buttons_in_skin_window_scroll_view` (neu: ungebundener Zähler, Rollen per `set_scroll_view_offset`); `gui.rs` `skin_window_radio_buttons_x11` (neu: XTEST-Klicks im ScrollView, Mausrad, Farbschema-Menü per Rechtsklick und Klick im Popup, `skin_counters` nach dem Beenden).
- **BUG-118 Nachtrag (Spec-Team, echtes M5):** Nach N7 reagieren die Knöpfe weiter nicht. Ursache laut Skin-Daten: Über jedem Block liegt ein Rahmen-`Panel` „…line“ (späteres Geschwister, gleiche Größe) mit `HitTestMode="2"` – es fängt die Klicks ab. Regel: skin-resources.md Nachtrag (`HitTestMode` 2 = nur deckende Pixel). Farbschema-Menü wirkt mit echtem M5 (Dunkel in allen Fenstern).

**Nachtrag t143-n8 (Ursache mit echtem M5, `skin-resources.md` Nachtrag 2026-12-31):** Über jedem Block liegt als späteres Geschwister ein gleich großes Rahmen-`Panel` „…line“, dessen `Skin` `HitTestMode="2" HitTestMask="0"` trägt; JamPlayer wertete `HitTestMode` nicht aus, das Rahmen-Panel war das oberste Element unter der Maus und fing die Klicks. **Lösung:** Die Trefferprüfung (`Form::hit_test`, damit auch Hover, Mausrad und Kontextmenü) liest `HitTestMode` an der Ressourcen-Referenz bzw. am Verzeichniseintrag (aufgelöste Textur): 1 = das Element lässt die Maus immer durch, 2 = nur wo sein gezeichnetes Bild (Einzelbild wie beim Zeichnen) nicht durchsichtig ist (Alpha > 0; `HitTestMask` 0 = Alphakanal des Bildes, andere Masken wie 0 [UNBESTÄTIGT, Rückfrage 554]), 0/fehlend wie bisher. Die Änderung aus t143-n7 (gebundene Zähler) bleibt. **Tests:** `jam-skin-engine` `hittest_b118.rs` (neu: Block mit Radioknopf, darüber Rahmen-Panel mit innen durchsichtigem Rahmenbild im ScrollView; `HitTestMode` 2, 1, 0/fehlend, Angabe am Verzeichniseintrag); Muster-Skin `acs5_skin_window` mit Rahmen „…line“ (`HitTestMode` 2) über jedem Block; `skinforms.rs` `radio_buttons_in_scroll_view_react` und `gui.rs` `skin_window_radio_buttons_x11` (erweitert: Klick auf den deckenden Rahmen über dem Knopf wirkt nicht, Klick ins Innere wirkt, per XTEST).

## Rückmeldungen Prüfliste 0.14.3, dritte Runde

- **BUG-119 – Schnellsuchen nicht getrennt (M5):** Die Suchfelder unter Baum, Tabelle und Playlist sollen nur ihre jeweilige Liste filtern (Bindung an `MLGroupingTree`/`MLTable`/`Playlist.QuickSearch`). In der Referenz bestätigt. Spec: skin-library.md §3e.
- **BUG-120 – Segoe UI wird durch Liberation Sans ersetzt, Beschriftungen abgeschnitten:** Neuer Ersatz Selawik (OFL, `assets/fonts/selawik/`). Spec: skin-text.md v0.26.
- **M5 allgemein:** Projektinhaber meldet „da stimmt einiges noch nicht“ – Einzelheiten stehen aus. Bekannt offen: Layout-Umschaltung Modern/Classic (Skript `ThemeSettingLayout`).
- **BUG-121 – M5: „Equalizer“ zweimal im Hauptmenü, einer öffnet das falsche Layout:** Das eigene Formular `EQ1` (`RegisterInMenu` True, `DisplayName` `@Lng:16;`) kommt zusätzlich zum festen Equalizer-Eintrag. Regel: skin-data-providers.md v0.9 (Formular ersetzt den festen Eintrag; ebenso `info` → Infobox).
- **BUG-122 – M5: unabhängiges rechteckiges Fenster:** Vermutlich `DropWheel` (oder `LyricsTRY`), das fälschlich als eigenes Skin-Fenster geöffnet wird (Fehler in der Spec v0.7, Spec-Team). Berichtigung skin-data-providers.md v0.10. **Nachtrag:** Laut Projektinhaber ist es das Visualisierungsfenster (`VisualizationFrame`, master `AIMPMainForm`, `InitialVisible` = False, `RegisterInMenu` = False). Es ist zu Recht ein eigenes Skin-Fenster, darf aber beim Start nicht offen sein (InitialVisible False), außer der gespeicherte Zustand sagt offen. Prüfen, wodurch es aufgeht (Startzustand, alter Fensterzustand, Knopf mit `VisualizationFrame.Visible`), und ob „zu tief“ (BUG-124) dieses Fenster meint.
- **BUG-123 – M5: Fortschrittsleiste im Hauptfenster verschwunden (Rückschritt durch BUG-117):** `SeekBar` mit `BlendingModeOpacity` 0/10 ohne `BlendingMode` wird seit N6 durchsichtig gezeichnet. Berichtigung skin-text.md v0.27: Deckkraft nur bei `BlendingMode` ≠ `bmNormal`.
- **BUG-124 – M5: Visualisierung im Hauptfenster zu tief:** Meldung Projektinhaber. Verdacht: Rückschritt durch BUG-116 (ScrollView zählt nicht mehr zur Mindestgröße) oder BUG-123-Ursache [UNBESTÄTIGT]; mit Stand vor N6 vergleichen.
  **Nachtrag 2 (Spec-Team, Referenz):** Im Original öffnet ein **Rechtsklick auf das Cover/die runde bzw. eckige Fläche im M5-Hauptfenster** das Visualisierungsfenster: Bindung `<link Source="VisualizationFrame" SourcePin="Visible" TargetPin="ContextMenu"/>` an `CoverArtDisplay` und den Panels `ROUNDED`/`CIRCLE`. Referenzfoto: Quadrat 286×286 mit Logo (keine Wiedergabe), mittig über dem Hauptfenster. Regel: `<Formular>.Visible` → `ContextMenu` = Rechtsklick schaltet das Fenster um (statt eines Menüs). In JamPlayer bewirkt der Rechtsklick aufs Cover nichts; dafür war das Fenster beim Projektinhaber offen. Das Fenster selbst ist also gewollt, nur Öffnen/Startzustand prüfen.

## BUG-119 – Schnellsuchen nicht getrennt (M5)

**Gemeldet:** Prüfliste 0.14.3, dritte Runde. **Status:** behoben in 0.14.3 (t143-n9).
**Befund (Stand vor t143-n9):** Jedes Formular hatte genau einen Suchzustand, der an alle eingebetteten und abgedockten Formulare weitergegeben wurde. Im Hauptfenster zeigten darum alle `SearchEdit` (auch die der eingebetteten Bibliothek) denselben Text, und er filterte die Playlist; die Bibliothek führte daneben einen eigenen Text für die Tabelle, der über denselben Zustand mit dem der Playlist vermischt wurde (eingebettet: Eingaben in ein Feld unter der Tabelle landeten in der Playlist-Suche). Der Gruppierungsbaum wurde nie gefiltert. Die Bindung `<Liste>.QuickSearch` wurde nicht ausgewertet (nur `MLTable.QuickSearch` als Aktion, die den Fokus setzte).
**Lösung:** Suchzustand je Liste (`SearchTarget`: Playlist, `MLTable`, `MLGroupingTree`; aus der Bindung `<Liste>.QuickSearch` → `Action` des Felds, nach Name, `link` oder Klasse; ohne Bindung die Tabelle im Formular der Bibliothek ohne Playlist, sonst die Playlist). Mehrere Felder derselben Liste teilen den Text. Klick ins Feld setzt den Fokus auf seine Liste, Tasten gehen an deren Editor (Hauptfenster, eingebettete Bibliothek, Bibliotheksfenster); Esc und `<Edit>.Cancel` leeren nur das eigene Feld; `<Edit>.Text`/`Cancel` folgen dem eigenen Feld. Baum: Einträge, deren Beschriftung den Text enthält, mit ihren Unterknoten bzw. ihrem oberen Eintrag; „(alle anzeigen)“ bleibt. Tabelle wie bisher (Statuszeile folgt). Playlist: ohne Treffer mittig oben „No results matching search query“ (übersetzt, `skin.no_results`) [Vorschläge, Rückfrage 555].
**Tests:** `mlwin.rs` `three_quick_searches_are_separate` (neu: Muster-Skin `acs5_three_searches` mit drei Feldern und ✕), `quick_search_filters` und `embedded_library_found_by_controls` (angepasst: Zustand der Tabelle statt der Playlist).

## BUG-120 – Segoe UI wird durch Liberation Sans ersetzt

**Gemeldet:** Prüfliste 0.14.3, dritte Runde. **Status:** behoben in 0.14.3 (t143-n9).
**Lösung (skin-text.md v0.26):** Selawik (Light, Semilight, Regular, Semibold, Bold) ist ins Programm gebunden und ersetzt `Segoe UI`, `… Light`, `… Semilight`, `… Semibold`, `… Bold` (fett → Bold, kursiv künstlich) nach eingebetteten und installierten Schriften und der Ersatztabelle für Tahoma, vor Liberation Sans. .deb und AppImage beider Programme liefern den Lizenztext (`OFL-1.1-Selawik`, Eintrag in `copyright` bzw. `THIRD-PARTY`), `check-dist` prüft ihn. Messung „SKIN SETTINGS“ in Segoe UI Semibold, Height 13: Selawik Semibold Textmaß 79 (gezeichnet 76) Pixel, vorher Liberation Sans 93 (90).
**Tests:** `text.rs` `case5_font_lookup` und `search_edit_ignores_embedded_fonts` (angepasst: Selawik je Gewicht statt Liberation Sans; Kürzung relativ zur eigenen Breite statt fester Breiten).

## BUG-121 – „Equalizer“ zweimal im Hauptmenü (M5)

**Status:** behoben in 0.14.3 (t143-n9).
**Lösung (skin-data-providers.md v0.9):** Ein eigenes Fenster mit `RegisterInMenu` True und `DisplayName` `@Lng:16;` (Equalizer), `@Lng:2;` (Musikbibliothek) bzw. „Information Box“ ersetzt den festen Eintrag des Hauptmenüs (gleicher Text und Platz, Haken = Fenster sichtbar, Befehl schaltet das Skin-Formular) und erscheint nicht zusätzlich. `@Lng:3;`, `@Lng:8;`, `@Lng:43;` haben im Hauptmenü keinen festen Fenstereintrag und bleiben eigene Einträge. `pmEqualizer` und „Equalizer-Einstellungen ▸“ bleiben.
**Tests:** `skinforms.rs` `skin_equalizer_replaces_fixed_menu_entry` (neu).

## BUG-122 – Unabhängiges rechteckiges Fenster (M5)

**Status:** behoben in 0.14.3 (t143-n9).
**Befund:** Seit t143-n6 waren eigene Fenster ohne `InitialVisible` beim ersten Start sichtbar; `InitialVisible` wurde nur aus dem Schema gelesen. Steht es (wie möglicherweise bei M5 `VisualizationFrame`) im Layout-Dokument, galt das Fenster als sichtbar – und dieser Zustand wurde beim Beenden je Skin gespeichert, sodass es danach auch ohne den Fehler offen blieb (gespeicherter Zustand hat Vorrang). `DropWheel`, `LyricsTRY` (`master="TrayControl"`) wurden wie Fenster des Hauptfensters behandelt; ein Rechtsklick auf das Cover (`VisualizationFrame.Visible` → `ContextMenu`) tat nichts.
**Lösung (skin-data-providers.md v0.10):** Feste Formulare (`DropWheel`, `QFI`, `TrayControl(Flow)`, `InfoBoxWindow`, `EqualizerFrame`, `MusicLibraryFrame`, `PlaylistFrame`) und Formulare ohne `master` sind keine eigenen Fenster. Formulare, deren `master` nicht das Hauptfenster ist, sind beim Start zu und nur sichtbar, solange ihr Master sichtbar ist (Equalizer, Bibliothek, Infobox, Tray-Steuerung, ein anderes eigenes Fenster). `InitialVisible`, `RegisterInMenu`, `DisplayName` auch aus dem Layout-Dokument, wenn das Schema sie nicht nennt. `<Formular>.Visible` als `ContextMenu` eines Elements: Rechtsklick schaltet das Fenster um, kein Menü. Ein früher gespeichertes „offen“ gilt weiter; einmal schließen genügt.
**Tests:** `skinforms.rs` `only_proper_skin_windows_at_start`, `right_click_on_cover_toggles_visualization_frame` (neu: Muster-Skin `acs5_skin_forms_more`; Größe 286 × 286, Inhalt bei 13/13); `wayland.rs` `wayland_start_opens_only_proper_skin_windows` (neu: beim Start nur Hauptfenster und „Skin Settings“).

## BUG-123 – Fortschrittsleiste im M5-Hauptfenster verschwunden

**Status:** behoben in 0.14.3 (t143-n9).
**Lösung (skin-text.md v0.27):** `BlendingModeOpacity` wirkt nur mit einem `BlendingMode` ≠ `bmNormal` (vorerst als Deckkraft bei normaler Mischung); ohne Modus bzw. mit `bmNormal` wird sie ignoriert.
**Tests:** `text.rs` `blending_mode_opacity` (angepasst: Deckkraft nur mit `bmScreen`, ohne Modus und mit `bmNormal` voll deckend); Muster-Skin `acs5_skin_window` (Fläche mit Deckkraft 10 jetzt mit `bmScreen`).

## BUG-124 – Visualisierung im M5-Hauptfenster zu tief

**Status:** Rückschritt-Quelle beseitigt in 0.14.3 (t143-n9) [UNBESTÄTIGT mit echtem M5, Rückfrage 557].
**Befund:** Die Regel aus BUG-116 (Inhalt eines `LayoutScrollView` zählt nicht zur Mindestgröße, Inhalt in eigener Höhe angeordnet) galt seit t143-n6 für alle Formulare, also auch für das Hauptfenster und seine eingebetteten Formulare: Enthält ein Hauptfenster-Layout einen `LayoutScrollView`, sanken seine Mindestgröße und die Höhe der umgebenden Container, und Elemente darunter rückten an andere Stellen (Muster-Skin: `skinwin_b116.rs`, ohne die Regel 1100 statt 394 Pixel Inhalt in der Mindestgröße). Ob das M5-Hauptfenster einen `LayoutScrollView` enthält, ist hier nicht zu sehen. Eine zweite mögliche Lesart ist der Inhalt von `VisualizationFrame` (BUG-122): Dessen Anfangsgröße ist die Mindestgröße (13 + 260 + 13), der Inhalt liegt bei (13, 13) – geprüft im Muster-Skin.
**Lösung:** Die Regel gilt nur noch für eigene Fenster des Skins (`Form::set_scroll_content_free`, gesetzt beim Laden der eigenen Fenster); Hauptfenster und übrige Formulare ordnen wieder wie vor t143-n6 an.
**Tests:** `skinwin_b116.rs` `scroll_view_content_not_in_initial_size` (angepasst: ohne Einschalten zählt der Inhalt wie vor BUG-116, eingeschaltet 314 × 526); `skinforms.rs` `right_click_on_cover_toggles_visualization_frame` (Lage des Inhalts).

## Kompatibilitätsprüfung Runde 1 (Standard-Skins der Editoren V3/V4/V5, 2026-12-31)
Spec: `docs/spec/skin-kompatibilitaet.md`.
- **BUG-125 – Bliss-Skins starten kompakt ohne eingebettete Playlist/Bibliothek** (ACS4 und ACS5; schon in 0.14.2). K2.
- **BUG-126 – Charm: Navigationsknöpfe oberhalb des Hauptfensters.** K3.
- **BUG-127 – BB-Codes/Verweise in `TextDisplayEx` als Rohtext** (`[url=]…[/url]`, `OnHyperlinkClick`, `FontColorForHyperlinks`, MultiLine). K4.
- **BUG-128 – Skript: `FindObject('Theme:ContextMenu')` liefert nil.** K5.
- **Formatgrenzen prüfen:** formatabhängige Verzweigungen außerhalb der Umwandlung auflisten und begründen oder verlegen (§1).
- **BUG-123 Nachtrag (Spec-Team, 2026-12-31):** Die Berichtigung v0.27 war falsch und ist mit skin-text.md v0.28 zurückgenommen (Deckkraft gilt immer; mit v0.27 kamen die schwarzen Symbole in „Skin Settings“ zurück). Die Fortschrittsleiste im Modus „Slider“ ist `SeekBar3`: Kette `TOP1` (Visibility `ThemeSettingLayout.Position <> 1`) › `LayoutSplitView3` (laBottom, SizeMinimal 0,36, AlignmentLevel 1) › `LayoutTabbedGroup7` (Seiten: `sliderseek` = Seite 0, Visibility `seek.Position = 0`; weitere Seiten für Wellenform) › Panel `normalslider` (Visibility `NOT acPlayerRadioCapture.Action`) › `SeekBar3` (Visibility `acPlayerStopAtEnd.Action`, PlaceInfo `1,0,1,1` `63,19,63,10` 100×14). Referenz beim Abspielen: Cover, Titel, Interpret, Format und die Leiste mit 0:04 / 1:35 sichtbar (`spec-ref/shots/m5-play.png`), aktive Seite `sliderseek`. In JamPlayer bleibt der Bereich beim Abspielen leer (auch schon 0.14.2 unter Xvfb). Prüfen: `acPlayerStopAtEnd.Action` = 1, sobald ein Titel geladen ist; gespeicherte/Vorgabe-Seite der `LayoutTabbedGroup`; Wellenform-Seiten: `mwSeekBarWaveform…` zeichnen (Visibility über `SeekBarWaveformDisplayHelper`, `WaveformEnabled` = 1).

## BUG-123 Nachtrag – Fortschrittsleiste (t143-n10)

**Status:** behoben in 0.14.3 (t143-n10) [UNBESTÄTIGT mit echtem M5].
**Deckkraft:** Stand vor t143-n9 wiederhergestellt (skin-text.md v0.28: `BlendingModeOpacity` gilt immer).
**Befund der Kette:** `acPlayerStopAtEnd.Action` blieb beim Abspielen 0 (Ruhewert „nicht verfügbar“ aus v0.9), damit war `SeekBar3` (Visibility `acPlayerStopAtEnd.Action`) immer verborgen. Die `LayoutTabbedGroup` zeigt die erste sichtbare Seite (Vorgabe Seite 0, kein gespeicherter Stand); mit `seek.Position` = 0 ist das `sliderseek`. `TOP1` (`ThemeSettingLayout.Position <> 1`) und `normalslider` (`NOT acPlayerRadioCapture.Action`) sind ohne Radioaufnahme sichtbar. Wellenform-Seiten: `WaveformEnabled` = 1 gilt; ihre Zeichnung habe ich nicht weiter geprüft.
**Lösung:** Mit geladenem Titel ist `acPlayerStopAtEnd.Action` = 1. Warum Cover und Titel im Infobereich des M5-Hauptfensters fehlen, ist damit nicht geklärt (Rückfrage 561).
**Tests:** `seek_b123.rs` `m5_seekbar_visible_and_moving_while_playing` (neu: Kette wie M5; gestoppt verborgen, beim Abspielen sichtbar an 63/100×14, Position folgt); `text.rs` `blending_mode_opacity` (angepasst: Deckkraft wieder immer).

## BUG-127 – BB-Codes und Verweise in `TextDisplayEx`

**Status:** behoben in 0.14.3 (t143-n10).
**Lösung:** Textanzeigen verstehen BB-Codes (`skin-templates.md` §5, K4): `[b]`, `[i]`, `[u]`, `[s]`, `[color=RRGGBB]` (mit/ohne `#`, auch AARRGGBB), `[backcolor=…]` (gelesen, nicht gezeichnet), `[url=…]…[/url]`, ohne Beachtung der Groß-/Kleinschreibung, verschachtelt, offen bis zum Ende; unbekannte Codes bleiben wörtlich. Verweise in `FontColorForHyperlinks` und unterstrichen. `Layout` MultiLine bricht an Wortgrenzen um, Ausrichtung je Zeile; `AutoSize` csHeight passt die Höhe an (`form/richtext.rs`). Klick auf einen Verweis: `OnHyperlinkClick` (Argument `URL`), sonst `http(s)`-Adressen über den Player öffnen; `[url=]` ohne Adresse ruft nur den Handler. `HitTestByText` wird als gesetzt angenommen [Rückfrage 558].
**Tests:** `richtext.rs` `bb_codes_case_insensitive_nested_unclosed` (neu), `runtime_t6.rs` `hyperlink_in_text_display_ex` (neu: Charm-Text, zwei Zeilen rechtsbündig, Höhe folgt, Verweisfarbe, Klick ruft den Handler).

## BUG-128 – `FindObject('Theme:ContextMenu')` liefert nil

**Status:** behoben in 0.14.3 (t143-n10).
**Lösung:** `FindObject('Theme:<Gruppe>')` liefert ein Objekt für eine Eigenschaftsgruppe des Schemas; `ContextMenu`/`Menu` ist der Abschnitt `menu`. `Set`/`Get` mit Pfaden: `Name` bzw. `Name.Value` = Wert, `Name.All` = `Left`/`Top`/`Right`/`Bottom` (und Wert), sonst Untereigenschaft. Änderungen am Menüstil wirken beim nächsten Öffnen (`CornerRadius`); `Borders` wertet das Menü noch nicht aus. Andere Gruppen: Aufruf protokolliert und ignoriert [Rückfrage 558].
**Tests:** `script_b128.rs` `theme_context_menu_object_sets_menu_style` (neu).

## Formatgrenzen (`skin-kompatibilitaet.md` §1), Stand t143-n10
Nach Containerformat bzw. Dialekt verzweigen außerhalb der Umwandlung (`jam-skin-format`): (1) `skinwin.rs` `fold_docks` – Skins aus ACS4 (`compatibility_mode` 4) und `.jamps` starten mit eingeklappten Dock-Bereichen (R2c/BUG-058, Rückfragen 499–501, `jamps-format.md` §6); Kommentar mit Spec-Verweis ergänzt, aber Widerspruch zu K2 (Rückfrage 560); daran hängen `winvis.rs` (Auf-/Zuklappen, gemerkter Zustand) und `winlayout.rs` (Ablösen ändert die Fenstergröße). (2) `addonctl.rs` – nur der Hinweis „eingeschränkt“ beim Installieren von ACS2/ACS3. Die Engine verzweigt nicht nach Format. Offen in dieser Runde: Vergleichstests ACS3/ACS4/ACS5, BUG-125, BUG-126.
- **BUG-129 – Charm: `FindObject` findet Elemente anderer Formulare nicht** (K7).
- **BUG-130 – Charm: weiße Rechtecke statt Symbolen in der unteren Leiste** (K8).
- **BUG-131 – M5: Titelzeilen im Infobereich fehlen** (Antwort 561: `TextFormat` an Bindungen, `StringOperatorConcatenatorNotificator`, `%UserTemplate4/5`).

## BUG-125 – Bliss-Skins starten kompakt ohne eingebettete Playlist

**Status:** behoben in 0.14.3 (t143-n11) [UNBESTÄTIGT mit echtem BlissLite].
**Befund:** (1) Skins aus ACS4 (und `.jamps`) klappten beim ersten Start alle Dock-Bereiche ein – formatabhängig (R2c/BUG-058). (2) Für einen Dock-Bereich mit eingebettetem Formular zählte nur dessen Mindestgröße, nicht `SizeMinimal` des Bereichs (§7.12 v0.12/v0.13): BlissLite 450×207 statt 450×607.
**Lösung (Antworten 559/560, `skin-kompatibilitaet.md` v0.2):** Startsichtbarkeit eingebetteter Formulare nach `InitialVisible` (fehlt = sichtbar), unabhängig vom Format (`docked_initially_hidden`); kompakt starten Skins, die es an `PlaylistFrame`/`MusicLibraryFrame` auf False setzen (Messa, Deep Dark). Die Bibliothek ohne Dock-Bereich öffnet beim ersten Start als eigenes Fenster, außer ihr `InitialVisible` ist False. Das `SizeMinimal` des Dock-Bereichs zählt zur Mindestgröße (das Größere aus ihm und der Mindestgröße des Formulars); beim Anordnen bleibt es keine Untergrenze. Dass das Hauptfenster beim Ein-/Ausblenden den Dock-Bereichen folgt, bleibt an `CompatibilityMode` 4 bzw. `.jamps` gebunden (BUG-061, `jamps-format.md` §6; Rückfrage 562). JAM Dark setzt jetzt `InitialVisible` = False an der Playlist (Grundzustand kompakt, `theme-jamdark.md` §5).
**Tests:** `winvis.rs` `bliss_structure_same_in_acs4_and_acs5` (neu: Nachbau BlissLite als ACS4 und ACS5 → 450×607, Playlist eingebettet, Bibliothek als Fenster, gleiches Bild), `acs4_frames_start_compact_and_unfold` (Muster jetzt mit `InitialVisible` = False wie Messa/Deep Dark), `jamdark_playlist_hide_and_detach` (angepasst: die ACS5-Fassung startet ebenfalls kompakt); `layout_v13.rs` `case27_dock_without_lower_bound` (angepasst: Mindestgröße mit `SizeMinimal`); Testskins: Dock-Bereich des Grund-Testskins `SizeMinimal` 120,8 (vorher 120,40, zählte nicht), Bibliotheksfenster des Formular-Testskins mit `InitialVisible` = False.

## BUG-129 – Charm: `FindObject` findet Elemente anderer Formulare nicht

**Status:** behoben in 0.14.3 (t143-n11).
**Lösung (K7):** `FindObject` sucht im eigenen Formular, dann in eingebetteten/abgelösten Formularen, dann in den übrigen Formularen des Skins (Namen setzt der Player in jedes Formular, `set_foreign_elements`). Eingebettete Elemente werden direkt gelesen und gesetzt; `Set` an Elementen anderer Fenster geht über die geteilten Änderungen (`SharedChanges::elements`) an das Formular, das sie hat; `Get` dort liefert nil (außer `Name`) [Rückfrage 563].
**Tests:** `themectl.rs` `find_object_reaches_other_forms` (neu).

## BUG-131 – M5: Titelzeilen im Infobereich fehlen

**Status:** behoben in 0.14.3 (t143-n11) [UNBESTÄTIGT mit echtem M5].
**Lösung (Antwort 561):** Attribut `TextFormat` an Links: Vorlage auf den Anzeigewert der Quelle (Eingänge von Providern, `DisplayValue` von Textanzeigen und Knöpfen). `StringOperatorConcatenatorNotificator` gab es schon (wie `StringOperatorConcatenator`, ohne Benachrichtigung). `%UserTemplate4` = `%IF(%Artist,%Artist,) - %Album`, `%UserTemplate5` = `%FileFormat, %SampleRate, %BitRate, %BitDepth, %Channels` [UNBESTÄTIGT]. `Layout` Marquee: Textanzeigen, deren Text breiter ist als das Element, laufen wie die Laufschrift mit ihrem eigenen Text [UNBESTÄTIGT: Takt].
**Tests:** `title_b131.rs` `m5_title_lines` (neu).

## BUG-126, BUG-130 – offen
Ohne Skin-Daten nicht nachstellbar; Struktur erfragt (Rückfragen 564, 565).

## BUG-126 – Charm: Navigationsknöpfe über dem Fenster (Stand t143-n12)

**Status:** offen – mit der Struktur aus Anhang A nicht nachgestellt (Rückfrage 566).
**Befund:** Nachbau von `skin-kompatibilitaet.md` Anhang A (`charm_b126.rs`): Bei 920×640 ist `mwControls` 117 hoch, `mwNavigation` 310×117 (`SizeMaximal`/`SizeMinimal` 310,0 – die 0 gilt bereits als „keine Grenze“, `place_clients`), `mwbPlay` bei y = (117 − 60)/2 = 28 über der Oberkante der Zeile, alle Navigationsknöpfe innerhalb der Zeile. Das Selbstausblenden wirkt: unter 720 Pixeln verschwindet `mwNavigation`, `mwCompactNavigationHost` und `mwControlPanelCompact` erscheinen, `mwControlPanel` verschwindet. Die Ursache liegt also außerhalb der gelieferten Struktur (Texturen/Content Offsets von `mwFrame`/`mwContent`, Bilder der Knöpfe, tatsächliche Fenstergröße o. Ä.).
**Tests:** `charm_b126.rs` `charm_navigation_inside_controls_row` (neu, hält die Anordnung fest).

## BUG-130 – Charm: weiße Rechtecke statt Symbolen

**Status:** behoben in 0.14.3 (t143-n12).
**Lösung (`skin-image-formats.md` v1.11):** Die Regel „lauter gleiche Zeilen (Spalten) füllen die Höhe (Breite)“ gilt nur mit Rändern A ≠ 0 oder ohne Streckmodus Center; Center ohne Ränder zeichnet das Einzelbild unverändert mittig.
**Tests:** `image_v16.rs` `center_without_margins_keeps_equal_rows_small` (neu: 13×3 in 34×34 → Strich in der Mitte; mit A = 0,2,0,2 wie WMP11Beta weiter gefüllt), `equal_rows_other_direction_keeps_mode` (angepasst: jetzt mit Rändern A 0,2,0,2, ohne Ränder füllt Center nicht mehr).

## Nachträge zu BUG-119/127 (Antworten 555, 558), t143-n12
- Im Suchfeld des Baums bewegen ↑/↓ (Bild ↑/↓: zehn) die Baumauswahl, nicht die Tabelle. Test: `mlwin.rs` `tree_search_arrows_move_tree_selection` (neu).
- `OnHyperlinkClick`: `Arguments` ist veränderbar (`Arguments.Set(…)`); `Handled` = True unterdrückt das Öffnen der Adresse, sonst wird sie nach dem Handler geöffnet. `HitTestByText` = False: das ganze Rechteck nimmt den Klick für den ersten Verweis an. `[backcolor=…]` wird als Fläche hinter dem Abschnitt gezeichnet. Test: `runtime_t6.rs` `hyperlink_handled_hit_area_and_backcolor` (neu).

## Formatgrenzen – Vergleichstest ACS3 (t143-n12)
Der BlissLite-Nachbau (`testskin::bliss_like`) gibt es jetzt auch als ACS3 Variante B (BXML-Layouts, Bilder ASEIMG32, Dock-Bereich mit `ControlName`, `skin-migration.md` §1/§4.6). Nach der Umwandlung ergibt er denselben Objektbaum: gleiche Anfangsgröße 450×607, eingebettete Playlist, Bibliothek als Fenster, pixelgleiches Bild wie ACS4 und ACS5. Test: `winvis.rs` `bliss_structure_same_in_acs4_and_acs5` (erweitert um ACS3).

## Hinweis – instabile Tests in `make ci` (t143-n12)
Ohne Codebezug zu N12 je zeitweise rot, im nächsten Lauf grün: `wayland.rs` `wayland_settings_folder_field_keeps_dialog_usable` (3 von 6 Läufen; mal Sitzung s2-auto, mal s2-130 – Klick trifft vor dem Umskalieren des Dialogs, Zeitverhalten unter weston) und `jam-session` `state.rs` `resume_continues_at_saved_position` (1 von 6; Position 0 statt 5024). Noch nicht behoben.
- **BUG-130 Nachtrag (Spec-Team, echtes Charm nach N12):** „···“ und „+“ erscheinen jetzt, der Knopf „Entfernen“ (`pwbRemove`/`mlbDelete`, `Skin.Button.Delete`) zeigt weiter ein weißes Rechteck (34 breit). Vermutung: das Bild hat im ACS5-Binärformat doch Ränder A/D oder einen anderen Streckmodus als im Editor-Export angegeben [UNBESTÄTIGT]; Ist-Werte mit dem Diagnosewerkzeug (N13) ermitteln.

## Diagnosewerkzeug für BUG-126/130 (t143-n13)
`jam-theme layout <skin> <formular> [B H] [--scale=…]` und `jam-theme res <skin> <ID> [B H]` (BUILD.md, „Skin-Werkzeug“) liefern die Ist-Werte aus dem echten Skin: für BUG-126 Rechteck, Sichtbarkeit mit Grund und errechnete Mindestgröße von `mwControls`/`mwNavigation` und ihren Eltern; für BUG-130 die Kette von `Skin.Button.Delete` bis zum Bild, Ränder A/D, Streckmodus, Flags, „Zeilen/Spalten gleich“ und die greifende Zeichenregel (dieselbe Entscheidung wie beim Zeichnen, `jam_skin_engine::draw_rule`). Der Skin wird wie im Player gelesen und umgewandelt; ohne Größenangabe gilt `InitialSize` – weicht die Fenstergröße im Player ab, die tatsächliche Größe angeben. Nachtrag: `res` zeigt je Bild den Kopf von `fram`/`ifam` und je Einzelbild deren Werte (X, Y als Code oder Farbe) – für BUG-130 (meldet „Farbfläche (einfarbig)“ für `Skin.Button.Delete`; vorläufige Regel zu `ifam` erst nach Zustimmung des Spec-Teams).
**Tests:** `crates/jam-tools/tests/diag_golden.rs` (neu: `layout_golden`, `res_golden`, `layout_unknown_form_is_an_error`, `cli_layout_and_res_match_library`) mit dem Muster `testdata/own/diagmuster`.

## BUG-126 – Charm: Navigationsknöpfe über dem Fenster – behoben (t143-n13)

**Status:** behoben in 0.14.3 (t143-n13).
**Ursache (mit `jam-theme layout` am echten Charm):** `mwNavigation | 305,8,310,0 | … SizeMinimal 310,0 SizeMaximal 310,0 AutoHide 720 fest BH`. „fest BH“ kommt aus `AllowResizeByWidth`/`AllowResizeByHeight` = False am Element (in Anhang A nicht aufgeführt), nicht aus der Gleichheit von `SizeMinimal` und `SizeMaximal`: Die Engine hielt damit die Wunschgröße, in der Höhe also 0; `mwbPlay` lag bei y −22. Der Nachbau ohne diese Eigenschaften zeigte den Fehler deshalb nicht.
**Lösung:** Eine 0 in `SizeMaximal` heißt in dieser Richtung immer „keine Grenze“, auch bei `AllowResizeBy…` = False und gleichem `SizeMinimal`; eine 0 in `SizeMinimal` „keine Untergrenze“ (`BackgroundProps::grows_width`/`grows_height`, Verweis auf `skin-layout.md` §2.2). Ohne `SizeMaximal` hält `AllowResizeBy…` = False weiter die Wunschgröße (§7.11, Pandemic). `mwNavigation` ist damit 310 breit fest und 117 hoch, `mwbPlay` 28 unter der Oberkante von `mwControls` (y 36 im Fenster). Regel als [UNBESTÄTIGT] in Rückfrage 567.
**Tests:** `charm_b126.rs` `charm_fixed_navigation_height_is_free` (neu; ohne die Änderung: 305,8,310,0 wie im echten Charm).

## Hinweis – bekannter Hänger in `make ci` (t143-n13)
`jam-desktop` `tests/tray_portal.rs` `logind_suspend_and_power_off` hängt gelegentlich (über 60 s, Stufe test rot, Prozess muss beendet werden); in t143-n13 zweimal hintereinander, vorher selten. Ohne Codebezug zu N13 (jam-desktop unverändert). Noch nicht behoben, Ursache offen (Aufruf an den Test-Bus ohne Antwort?).
- **BUG-132 – Charm: Titel/Interpret/Album fehlen** (`%UserTemplate1–3`, K9).
- **BUG-133 – Charm: Wellenform-Fortschrittsleiste fehlt** (K10).
- **BUG-129 Rest:** `FindObject` auf Layout-Elemente anderer Formulare (K11).

## BUG-130 – Charm: Knopf „Entfernen“ weiß – behoben (t143-n14)

**Status:** behoben in 0.14.3 (t143-n14).
**Ursache (mit `jam-theme res`):** `Skin.Button.Delete.AccentResource` hat einfarbige Einzelbilder (13×3, Center); die Regel §4.5 v1.5 machte daraus eine Fläche über den ganzen Knopf. Das Bild hat `ifam` mit X ≠ Y.
**Lösung (`skin-image-formats.md` §4.5 v1.12):** Farbfläche nur, wenn `ifam` für das Einzelbild X = Y nennt; sonst nach Streckmodus (Center ohne Ränder: kleiner Strich mittig). Umgewandelte ACS3/ACS4-Skins (Stufe gesetzt) ohne `ifam` bekommen es beim Entpacken wie von der Umwandlung (`legacy_ifam`: X = Y = Farbe bei einfarbigen Einzelbildern) – dort bleibt die Pixelprüfung. `draw_skin_image`, Varianten (dpi) und `draw_rule`/`jam-theme res` entscheiden gleich; `res` zeigt „einfarbig ja/nein“ und die Zeile „Umwandlung“.
**Tests:** `layout_v12.rs` `uniform_frame_fills_target` (angepasst: ACS5 ohne `ifam` bzw. mit X ≠ Y mittig, mit X = Y Fläche, ACS4/ACS3 ohne `ifam` Fläche), `legacy_ifam_marks_uniform_frames` (neu); `diag_golden.rs` `res_golden` (erweitert: einfarbiges Bild wie Charm, ACS5 ohne `ifam`, ACS4).

## BUG-132 – Charm: Titel/Interpret/Album fehlen – behoben (t143-n14)

**Status:** behoben in 0.14.3 (t143-n14).
**Lösung:** `%UserTemplate1` = `%IF(%Title,%Title,%FileName)`, `%UserTemplate2` = `%Artist`, `%UserTemplate3` = `%Album` (skin-templates.md, Nachtrag 2026-12-31) [UNBESTÄTIGT], wie 4 und 5 auch in `TextFormat` von Bindungen.
**Tests:** `title_b131.rs` `charm_user_templates_1_to_3` (neu: Notificator mit `TextFormat="%UserTemplate1"`, Zeilen mit `%UserTemplate2/3`).

## BUG-133 – Charm: Wellenform-Fortschrittsleiste fehlt – Übergang (t143-n14)

**Status:** teilweise – Fläche mit Fortschritt, ohne Wellenform; Ist-Werte erfragt (Rückfrage 568).
**Befund:** `SeekBar` zeichnete nur sein `Skin` (dünne Linie); `Waveform.Color`/`Waveform.ColorProgress` wurden nie gelesen, `prvPlayingFileInfo.Waveform` gibt es nicht.
**Übergang [UNBESTÄTIGT]:** Ein `SeekBar` mit Binding auf den Eingang `Waveform` zeichnet bei geladenem Titel (`prvPlayerState.State` ≠ 0) die Fläche in `Waveform.Color` und den Fortschritt ⌊p · W⌋ in `Waveform.ColorProgress` (innerhalb `Waveform.Offsets`), darüber wie bisher `Skin`/`SkinThumb`. Gestoppt bleibt es beim bisherigen Bild. Ob `mwSeekBarWaveform` bei uns sichtbar ist und was `SeekBarWaveformDisplayHelper` liefert, zeigt jetzt `jam-theme layout … --playing` (Bindungen und Provider mit Werten).
**Tests:** `waveform_b133.rs` `waveform_seekbar_area_with_progress` (neu; Farben als Gruppe und flach).

## BUG-129 Rest – `FindObject` auf Layout-Elemente anderer Formulare – behoben (t143-n14)

**Status:** behoben in 0.14.3 (t143-n14).
**Ursache:** Die Namen für `FindObject` über Fenstergrenzen kamen nur aus geladenen Formularen; `Set('Color.ID', …)` schrieb nur eine flache Eigenschaft, die Farbe des Elements blieb.
**Lösung:** `skin_element_names` sammelt die Namen aller `item`/`control` aus allen Layout-Dokumenten des Skins (auch nicht geladene Formulare); `Set('Color'|'Color.Value'|'Color.ID', …)` ändert die Farbe des Elements (Verweis bzw. eigener Wert), auch über die geteilten Änderungen in anderen Fenstern.
**Tests:** `themectl.rs` `find_object_sets_color_of_layout_elements_elsewhere` (neu; ohne die Änderung „Zugriff auf nil“).

## BUG-129 Rest 2 – „Zugriff auf nil (Set)“ beim Start (t143-n15)

**Status:** behoben in 0.14.3 (t143-n15).
**Ursache:** Die Elementnamen aller Formulare bekam jedes Formular erst nach dem Laden vom Player (`with_shared_element_names`). Läuft ein Formularskript schon beim ersten Layout davor (eingebettete Formulare, Zusatzfenster wie „Skin Settings“), fand `FindObject` Elemente anderer Formulare nicht – je Ziel genau einmal (Charm `ThemeAppearanceSwitcher` 32:34, 34:30, 36:33: `mlTableToolbar`, `pwToolbar`, `mlbSeparator`).
**Lösung:** Der Lader (`FormLoader`, auch `Form::load`) gibt jedem Formular – auch eingebetteten – die Namen aller `item`/`control` aller Layout-Dokumente des Skins schon beim Laden mit (`skin_element_names`, einmal je Ladevorgang).
**Tests:** `findobject_b129.rs` `find_object_in_every_form_context`, `single_form_load_knows_other_documents` (neu: Schema-Skript, Zusatzfenster, eingebettete Bibliothek, nie geladenes Formular; ohne die Änderung genau „Zugriff auf nil („Set“)“).

## BUG-133 Nachtrag – `Waveform.Offsets` (t143-n15)
Antwort 568 bestätigt den Übergang (Farben `Waveform.*`, Fläche innerhalb `Waveform.Offsets`; gestoppt verborgen über den Helper). Die Ränder wirkten schon (in der Gruppe bzw. flach), jetzt mit Test und ohne Unterscheidung der Groß-/Kleinschreibung. **Tests:** `waveform_b133.rs` `waveform_offsets_inset_area_and_progress` (neu: 1,4,1,4 → 198×27).

## BUG-130 Nachtrag – `ifam` aus der Umwandlung (Antwort 569, t143-n15)
Die Umwandlung ACS3/ACS4 → ACS5 schreibt `ifam` wie die Referenz (`SkinImage::reference_ifam`: einfarbig X = Y = Farbe, sonst X = Y = Code der Deckkraft 0/1/2 [Code UNBESTÄTIGT]) für ASEIMG32 und für ACLIMG32 ohne `ifam`; `fram` bleibt. Ein vorhandenes `ifam` bleibt bytegleich. Die Ergänzung beim Entpacken in der Engine (`legacy_ifam`, N14) entfällt – Formatwissen nur in der Umwandlung (`skin-kompatibilitaet.md` §1). **Tests:** `migrate.rs` `conversion_writes_reference_ifam` (neu), `scrollbar_orientation_and_offsets` (angepasst: ACLIMG32 mit gesetztem B unverändert bis auf das ergänzte `ifam`); `layout_v12.rs` `uniform_frame_fills_target` (angepasst: Fall „umgewandelt“ über `reference_ifam` statt Stufe ohne `ifam`; `legacy_ifam_marks_uniform_frames` entfällt); `diag_golden.rs` `res_golden` (Fall ACS4 über `reference_ifam`).

## Hinweis – instabile Tests, Stand t143-n15
Bei hoher Last (Load 11–13) scheiterte `wayland_settings_folder_field_keeps_dialog_usable` in N14/N15 in 6 von 12 Läufen (je eine Sitzung, s2-auto oder s2-130: Klick auf den Dialog ohne Wirkung) und `resume_continues_at_saved_position` in 2 von 12; einmal `jam-skin-editor` `import_assign_save_reopen` („X-Server: Connection reset“). Ohne Codebezug, noch nicht behoben.
- **BUG-129 Abschluss (Spec-Team, echtes Charm nach N15):** Es bleibt eine Meldung bei `ThemeAppearanceSwitcher` 36:33: `FindObject('pwbSeparator')` – dieses Element gibt es in Charm **nicht** (in keinem Layout-Dokument). `nil` ist hier also richtig; ob die Referenz bei `Set` an `nil` abbricht oder es übergeht, ist offen [UNBESTÄTIGT]. Kein sichtbarer Unterschied, weil die folgenden Zeilen nur Vorgaben setzen, die schon gelten.

## Rückmeldungen Prüfliste 0.14.3, vierte Runde
- Ok: Suchfelder, M5-Hauptmenü, M5-Visualisierung bei normalen Titeln. Schrift: Prüfung später. M5 beim Abspielen: „passt noch nicht“ (Einzelheiten folgen, evtl. mit weiteren Skin-Funktionen).
- **BUG-134 – M5: Rechtsklick aufs Cover öffnet die Visualisierung nicht bei Radio/Podcast:** Ohne Cover sind `CoverArtDisplay`/`Panel107` verborgen (`prvPlayingFileInfo.CoverArt` → `Visibility`); die Bindung `VisualizationFrame.Visible` → `ContextMenu` steht aber auch an den sichtbaren Panels `ROUNDED`/`CIRCLE` (80×80, Visibility nach `ShowHideArt7`). Rechtsklick dort muss ebenfalls umschalten [aus den Skin-Daten].
- **BUG-135 – Link-Text (Charm „old skin“) wirkt beim Projektinhaber nicht:** Handler `ThemeBackToOldSkinHelper` ruft `ApplySkin('Bliss 4K')`. Prüfen: Klick erreicht den Handler? `ApplySkin` mit Skinnamen (Suche in den Skin-Ordnern, mit/ohne Endung, Leerzeichen im Namen); ist der Skin nicht installiert, Hinweis statt nichts.
- **BUG-136 – Fehlende Bildlaufleisten:** Podcast-Dialog (Ergebnisliste und Liste der abonnierten Kanäle), Dialog „Podcast suchen und abonnieren“ (Ergebnisliste), Radio-Browser (Ergebnisliste). Listen mit mehr Einträgen als Platz brauchen eine senkrechte Bildlaufleiste wie die übrigen eigenen Listen (Mausrad, Ziehen, Klick in die Bahn).
- **W-8 – JAM Dark: blinkendes „recording“ bei laufender Aufnahme.** Spec: theme-jamdark.md v0.7.

## BUG-134 – M5: Rechtsklick aufs Cover ohne Cover – behoben (t143-n16)

**Status:** behoben in 0.14.3 (t143-n16).
**Ursache:** Der Rechtsklick wertete `VisualizationFrame.Visible` → `ContextMenu` nur am getroffenen Element aus. An `ROUNDED`/`CIRCLE` liegt ein sichtbares Kind darüber (ohne eigene Aktion), das den Klick bekam; die Bindung des Panels wurde nicht gefunden.
**Lösung:** Fehlt die Bindung am getroffenen Element, gilt die des nächsten Elternteils (nicht, wenn das getroffene Element ein Knopf mit eigenem Menü ist).
**Tests:** `cover_b134.rs` `right_click_on_panel_without_cover_toggles_visualization` (neu: Muster ohne Cover, Klick aufs Kind, aufs Panel und auf `CIRCLE`; ohne die Änderung nichts beim Kind).

## BUG-135 – Verweis „old skin“ (Charm) – behoben (t143-n16)

**Status:** behoben in 0.14.3 (t143-n16).
**Ursache:** Der Klick erreichte den Handler `ThemeBackToOldSkinHelper`, aber `ApplySkin` war nicht umgesetzt (nur Protokoll „nicht ausgeführt“).
**Lösung:** `ApplySkin(Name)` geht über `ActionHandler::apply_skin` an den Player; nach dem Skript sucht er den Skin in allen Skin-Ordnern (`start::find_skin_by_name`: ohne Groß-/Kleinschreibung, genauer Dateiname, Name ohne Endung, zuletzt ohne Leerzeichen/`_`/`-`; `''` = Standard-Skin) [Vorschlag] und wechselt; ist er nicht installiert, erscheint der Hinweis „Skin nicht installiert“, der Skin bleibt.
**Tests:** `skinforms.rs` `old_skin_link_applies_skin_by_name` (neu: echte Kette Klick → Handler → `ApplySkin('bliss 4k')` → Wechsel auf „Bliss 4K.acs5“; ohne installierten Skin Hinweis), `find_skin_by_name_rules` (neu).

## BUG-136 – Fehlende Bildlaufleisten – behoben (t143-n16)

**Status:** behoben in 0.14.3 (t143-n16).
**Lösung:** Gemeinsame Bildlaufleiste der eigenen Listen `jam_ui::listbar` (wie die Kürzelliste der Einstellungen: Mausrad 3 Zeilen, Schieber ziehen, Klick in die Bahn seitenweise; nur bei Überlauf, Zeilen werden schmaler). Eingebaut in: Podcast-Fenster (Abos und Folgen), „Podcast suchen und abonnieren“ (Treffer), Radio-Browser (Ergebnisse); bei der Durchsicht der übrigen eigenen Dialoge zusätzlich die Filterliste der Bibliothek (Text-Filter) und die Aufklapplisten der Einstellungen. Ohne überlaufende Listen: Konverter, Zeitplaner, intelligente Playlist, Namen, Meldungen; Dateiinfo (Liedtext) und Kürzel hatten schon eine Leiste.
**Tests:** `jam-ui` `listbar::tests` (neu), `rbwin.rs` `result_list_has_scrollbar`, `pcwin.rs` `both_lists_have_scrollbars`, `pcsearch.rs` `hit_list_has_scrollbar`, `filterwin.rs` `filter_list_has_scrollbar` (neu, gemeinsame Prüfung `listbar_check.rs`).

## W-8 – JAM Dark: blinkendes „recording“ – umgesetzt (t143-n16)
Nach `theme-jamdark.md` v0.7 §5 Nr. 1: `TextDisplay` `mfRecording` (13, 42, 80 × 14 in `mfBottom`, 11 px, Farbe `Rec` `#E04040`), sichtbar über `acPlayerRadioCapture.State` und `RecBlink.Position = 0`; Zeitgeber `RecBlinkTimer` (`LogicalOperatorTimer`, 1000 ms, `Accessibility` = Aufnahme) schaltet den Zähler `RecBlink` (`Module` 2) – nur Skin-Mittel, im ACS5-Export gleich. Generator `themes/jamdark/gen/layouts.py`, Quellen neu erzeugt. **Tests:** `winvis.rs` `jamdark_recording_indicator_blinks` (neu: `.jamps` und ACS5-Export; Lage, Blinken 1 s, ohne Aufnahme verborgen).
- **BUG-137 – Layout-Wahl per Skript (M5, Charm: Standard/Modern/Classic) wirkt nicht aufs Hauptfenster.** Spec: skin-kompatibilitaet.md §3 (Formular-Objekte mit `Dock`/`Undock`, `Visible`, `RegisterInMenu`; Dock-Bereich `Restriction`; `Width`/`Height` = 1 → Mindestgröße; Zähler-Skript `Execute(var ALayout)`; `Sender.Get('Tag')`).

## BUG-137 – Layout-Wahl per Skript (Charm, M5) – Teil 1 (t143-n17)

**Status:** teilweise behoben (Teil 1); Teil 2 offen: eigenes Fenster für ein per Skript abgedocktes Formular außer der Playlist (Charm Classic: Bibliothek 496×542, Rückfrage 570).
**Ursache:** Mehrere fehlende Teile der Skriptschnittstelle (`skin-kompatibilitaet.md` §3): `Sender.Get('Tag')` lieferte ohne Eigenschaft nil; das Skript eines `ScriptableOperatorCounter` ohne Binding auf `Position` (Charm `ThemeSettingLayout`) lief nie; eine per Skript gesetzte Position erreichte die übrigen Formulare nicht; Formular-Objekte nahmen `Visible`/`RegisterInMenu`/`Width`/`Height` nicht an; `Dock`/`Undock` wirkten nur im eigenen Formular; `Restriction` und `WindowState` fehlten.
**Lösung (Teil 1):**
- `Get('Tag')` (Vorgabe 0); Zählerskript ohne Binding: einmal beim Laden mit der (gespeicherten) Position [UNBESTÄTIGT, Vorschlag], dann bei jeder Änderung; `Set('Position')` aus einem Skript gilt in allen Formularen und wird je Skin gemerkt.
- Formular-Objekt: `Get('WindowState')` (`wsNormal`/`wsMaximized`, vom Fenster gemeldet); `Set('Width'/'Height', 1)` = Mindestgröße des neuen Layouts (auch aus einem anderen Fenster, Charm „Skin Settings“); `Set('Visible')` zeigt einen Dock-Bereich bzw. öffnet das eigene Fenster; `Set('RegisterInMenu')` für alle Kopien des Formulars; `Dock`/`Undock` führt der Player aus – die Playlist über die Mechanik des Ab-/Andockens per Maus, andere eingebettete Formulare im Hauptformular (ohne eigenes Fenster, Teil 2).
- Dock-Bereich `Set('Restriction', 'NoUndocking')`: kein Abdocken per Ziehen.
- `jam-theme layout --counter Name=Wert` für die Ist-Werte je Layout.
**Tests:** `skinforms.rs` `layout_switch_by_script` (neu: Muster `testskin::acs5_layout_switch` – Klick im Fenster „Skin Settings“, Wechsel der sichtbaren Teile, Modern ohne Abdocken, Classic ab-, Standard angedockt, Mindestgröße je Layout, gespeicherter Zustand nach Neustart, maximiert kein Verkleinern), `diag_golden.rs` `layout_with_counter_position` (neu), `providers_v12.rs` `script_calls_are_logged` (angepasst: Zähler ohne Binding läuft einmal beim Laden).

## BUG-137 – Teil 2: eigenes Fenster für per Skript abgedockte Formulare – behoben (t143-n18)

**Status:** behoben in 0.14.3 (t143-n18); BUG-137 damit vollständig.
**Lösung (Antwort 570):** Ein per Skript (`Undock`) abgedocktes Formular außer der ablösbaren Playlist bekommt ein eigenes Fenster (`undockwin.rs`, gleiche Mechanik wie das abgelöste Playlist-Fenster: das Formular bleibt Teil des Hauptformulars).
- Größe: Dock-Bereich + `ContentExtends` aus dem letzten fertigen Layout (`Form::undocked_window_size`; das Skript dockt während des Layouts nach dem Wechsel ab, die Referenz nimmt den Dock-Bereich des vorigen Layouts: Charm Modern 478×524 → 496×542), mindestens die Mindestgröße des Formulars.
- Lage: mittig über dem Hauptfenster, ganz im Arbeitsbereich; gemerkte Lage und Größe haben Vorrang [Vorschlag].
- Schließen (Fensterverwaltung, `<Formular>.Visible`) blendet nur aus, das Formular bleibt abgedockt; mit `RegisterInMenu` = True steht es im Hauptmenü. `Dock` schließt das Fenster und merkt Lage und Größe. Gemerkt je Skin (`skin_windows`, neu mit Größe).
- `jam-theme layout`: abgedockte Formulare in der Größe ihres Fensters, Kopfzeile `# Fenster …`.
**Tests:** `skinforms.rs` `classic_library_gets_own_window` (neu: Muster mit Dock-Bereich `ContentExtends` 9 und 9-px-Rahmen; Classic → Fenster 318×218 mittig, Schließen/Menü, Neustart mit gemerkter Lage/Größe, Standard → angedockt, Fenster weg, erneut Classic an gemerkter Lage), `diag_golden.rs` `layout_lists_undocked_window_size` (neu); `layout_switch_by_script` (Muster erweitert, unverändert grün).
- **BUG-137 Nachtrag (Spec-Team, echtes Charm nach N18, `spec-ref/shots/compat/j-charm-classic.png`):** Modern 1018×626 = Referenz; Classic: Bibliotheksfenster 496×542 = Referenz. Abweichungen: (a) Hauptfenster in Classic **416×458** statt 416×506 (Referenz und `jam-theme layout --counter ThemeSettingLayout=2` ergeben 506); (b) die per Skript abgedockte Bibliothek ist **leer** (Baum ohne Einträge, Tabelle „0 / 00:00:00:00 / 0 B“), obwohl die Bibliothek 5 Titel hat.

## BUG-137 Nachtrag (a)/(b) – behoben (t143-n19)

**(a) Hauptfenster in Classic 416×458 statt 416×506.** Ursache: `Width`/`Height` = 1 berechnete die Mindestgröße bei der bisherigen Fenstergröße (Modern, 1018 breit). Dort ist Charm `mwNavigation` (`AutoHide`, Schwelle 720) noch sichtbar und `mwCompactNavigationHost` (48 hoch) verborgen; erst bei 416 Breite blendet sich die Navigation aus und die Ersatzzeile erscheint. `jam-theme layout 1 1` rechnet bei der kleinsten Größe und ergab 506. Lösung: Mindestgröße bei der Zielgröße neu berechnen, bis sie sich nicht mehr ändert (`take_script_resize`, höchstens 6 Runden) – beide Wege ergeben dieselbe Größe.
**(b) Abgedockte Bibliothek leer.** Ursache: Der Listen-Controller kannte nur das Bibliotheksfenster und die eingebettete Bibliothek; die Daten der Bibliothek werden nur bei sichtbarer Bibliothek aufgebaut (`ml_visible`), das per Skript abgedockte Formular galt nicht als solche. Lösung: dritter Ort der Bibliothek – das abgedockte Formular mit `MLTable`/`MLGroupingTree` im offenen eigenen Fenster (`ml_undocked_name`, `ml_window_key`): Daten, Maus (über `ml_pointer`), Tasten, Menüs und Filter gehören zu diesem Fenster.
**Tests:** `skinforms.rs` `layout_switch_by_script` (angepasst: Muster mit `Nav`/`CompactHost` wie Charm, Mindestgrößen 300×278 / 450×230 / 200×118, Classic = `jam_tools::diag::settled_form_with(…, (1, 1), ThemeSettingLayout=2)`; mit nur einer Runde 200×70), `classic_library_gets_own_window` (unverändert grün), `mlwin.rs` `script_undocked_library_shows_titles` (neu: fünf Titel, Classic per Klick – Inhalt „5 …“, Zeile per Klick gewählt; ohne die Änderung leer).
- **BUG-138 – M5: Layout-Schalter (`Switch` mit `OnClick`) lösen den Handler nicht aus** (skin-kompatibilitaet.md §4).
- **BUG-139 – Skriptmeldungen bei Aufrufen an nicht vorhandene Elemente** (Charm, M5): Aufrufe an `nil` still übergehen, Skript läuft weiter (§4, [UNBESTÄTIGT]).

## BUG-138 – M5: Layout-Wahl per `Switch` wirkt nicht – mit dem Muster nicht nachgestellt (t143-n20)

**Status:** offen (Rückfrage 571).
**Befund:** Ein `Switch` mit `Tag`, `OnClick` = `ThemeClickHandler` und Bindungen nur für `Accessibility` (`Value <> N`) und `State` (`Value = N`) an `ThemeSettingLayout.Position` ruft beim Klick den Handler mit `Sender` = Schalter auf – Muster `testskin::acs5_layout_switch_m5`: Modern und Classic wechseln, die Position wird gemerkt. `OnClick` läuft für `Switch` über denselben Weg wie für `Button` (`press_action`). Die Ursache in M5 liegt also woanders (Treffer auf ein anderes Element, nicht verfügbar, Name doppelt o. Ä.); `jam-theme layout` zeigt jetzt dafür je Element `Ereignisse OnClick=… Tag=…`.
**Tests:** `skinforms.rs` `m5_switches_run_on_click_handler` (neu, grün; hält das Verhalten fest).

## BUG-139 – Aufrufe an nil – behoben (t143-n20)

**Status:** behoben in 0.14.3 (t143-n20).
**Lösung (`skin-kompatibilitaet.md` §4 [UNBESTÄTIGT], ersetzt für diesen Fall „Laufzeitfehler“ in `skin-script-runtime.md`):** `Set`, Methodenaufrufe (`Execute` …) und Zuweisungen an nil tun nichts, `Get` an nil liefert nil; die Argumente werden ausgewertet, das Skript läuft weiter. Vermerkt nur im Skriptprotokoll, auf stderr mit `JAMPLAYER_DEBUG`. Betrifft Charm `pwbSeparator`, M5 `coverart`/`coverart2`/`ContainerS1/2`/`pwTabsArea1`.
**Tests:** `script_interp.rs` `testfall2_findobject_nil` (angepasst: `nil.Set`, `nil.Get`, `nil.Execute`, danach laufen die folgenden Anweisungen), `exit_and_finally` (angepasst: Laufzeitfehler jetzt Division durch 0), `script_form.rs` `runtime_error_is_logged_and_skin_continues` und `runtime_t6.rs` `runtime_error_reported_once` (angepasst: echter Laufzeitfehler – unbekannte Methode – statt nil-Zugriff).
- **BUG-138 erledigt (kein Fehler):** Testablauf des Spec-Teams (xdotool `click`); mit `mousedown`/`mouseup` wechselt M5 auf Modern (1001×606). Offen [UNBESTÄTIGT]: erster Klick ins nicht aktive Fenster „Skin Settings“ ohne Wirkung.
- **BUG-140 – M5 Modern: Playlist ohne Einträge.** Nach dem Wechsel auf Modern zeigt die Playlist rechts „Default“, aber keine Einträge und „0 / 00:00:00:00 / 0 B“ (`spec-ref/shots/compat/j20-m5-modern.png`); die M5-Layout-Skripte docken `playlistframe` per `Dock` (Skript `ThemeSettingLayout`, Dock-Bereiche `LayoutDockSite`/`LayoutDockSite1`). Vermutlich wie BUG-137 (b): das umgedockte Formular hängt nicht an den Playlist-Daten.
- **BUG-141 – Bei Skalierung ≠ 100 % fehlen Steuerelemente im LayoutScrollView (M5 „Skin Settings“):** Projektinhaber (Wayland, 130 %) sieht unter „Layout“, „Theme“, „Playback buttons“ nur graue Flächen. Nachgestellt mit `--scale 130` unter X11 (`spec-ref/shots/compat/j-m5-130.png`): Die Panels werden gezeichnet, ihre Kinder (Schalter, Beschriftungen, Symbole) nicht. `jam-theme layout … --scale=130` rechnet die Rechtecke richtig (z. B. `chModernLayout` Gerät 315,173,34,34) → Fehler beim Zeichnen/Beschneiden im ScrollView mit Skalierung. Bei 100 % korrekt.

## BUG-141 – Skalierung ≠ 100 %: Steuerelemente im LayoutScrollView fehlen – nicht nachgestellt (t143-n21)

**Status:** offen (Rückfrage 572).
**Befund:** Mit synthetischen Mustern zeichnet die Engine die Kinder eines `Panel` im `LayoutScrollView` bei 100, 130 und 200 % an der skalierten Stelle: Farbflächen, ein `Button` mit Bildsatz (96/192 dpi, Variantenweg), mit und ohne `set_scroll_content_free` (wie die eigenen Fenster des Skins) und gescrollt; die Trefferprüfung bei 130 % (logische Koordinaten) trifft das Kind. Das eigene Fenster „Skin Settings“ zeichnet genauso (`layout`, `Surface::for_ui`, `render`). Die Ursache liegt also in den M5-Daten (z. B. Bilder, Sichtbarkeit, Schriften) – Ist-Werte erfragt.
**Tests:** `scale_b141.rs` `scroll_view_children_drawn_at_every_scale`, `scroll_view_hit_test_at_130_percent`, `scrolled_scroll_view_moves_panel_children`, `image_set_button_in_scroll_view_at_scale` (neu, grün; Absicherung).

## BUG-140 – M5 Modern: Playlist ohne Einträge – nicht nachgestellt (t143-n21)

**Status:** offen (Rückfrage 573).
**Befund:** Muster wie M5 (`testskin::acs5_m5_dock_switch`: `LayoutDockSite1` mit `ml`, `LayoutDockSite` mit `playlistframe`; Standard dockt die Playlist ab, Modern per Klick auf einen `Switch` in „Skin Settings“ wieder an, mit `Restriction`): Nach dem Wechsel zeigt die angedockte Playlist die 5 Einträge der aktiven Playlist, `Playlist.ContentInfo` zählt sie. Die Daten kommen für alle Formulare aus derselben Quelle (`PlaybackState`, auch eingebettet/abgedockt); der Zwischenspeicher der Zeilen erneuert sich bei geänderten Daten. Die Ursache liegt in der M5-Struktur.
**Tests:** `skinwin.rs` `m5_redocked_playlist_shows_entries` (neu, grün; Absicherung).

## Hinweis – erster Klick in „Skin Settings“ (t143-n21, [UNBESTÄTIGT])
Im Inhalt wirkt schon der erste Klick, auch ohne vorherige Mausbewegung und mit dem Fokus erst danach (`skinforms.rs` `first_click_in_settings_window_acts`, neu); die Fensterschicht (`jam-render`) verschluckt keinen Druck in weiteren Fenstern. Bleibt es beim Projektinhaber, liegt es an der Fensterverwaltung bzw. am Testablauf (`xdotool click`, vgl. Antwort 571).

## BUG-141 Nachtrag (Antwort 572) – t143-n22

**Status:** offen (Rückfrage 574).
**Befund:** Muster wie M5 – Block (grau) mit Kind, darüber das gleich große Geschwister-Panel „…line“ mit 9-Slice-Rahmen 30×30, A 8, durchsichtiger Mitte, `ifam` Code 1/0, Bildsatz 96/120/144/192 dpi (38×38 A 10, 45×45 A 12, 60×60 A 16), `HitTestMode` 2, `ColorMode` 0 mit auflösbarer bzw. nicht auflösbarer `ColorID` (eingefärbt ohne Varianten bzw. mit Variantenweg): Bei 100, 110, 125, 130, 150 und 200 % bleiben Kind und Block sichtbar, der Rahmen wird gezeichnet. Die Vermutung „Rahmen deckt zu“ trifft auf diese Daten nicht zu.
**Werkzeug:** `jam-theme res` gibt je Einzelbild mit Rändern A die Deckkraft der Mitte aus (`Mitte BxH Alpha min..max`); `jam-theme preview … --hide Name` verbirgt Elemente vor dem Zeichnen (z. B. `--hide Panellayout1line`), um den Verursacher einzugrenzen.
**Tests:** `scale_b141.rs` `frame_panel_keeps_children_visible_at_scale` (neu), `diag_golden.rs` `res_golden` (erweitert: Deckkraft der Mitte; Golden-Datei angepasst), `preview_hides_elements` (neu).

## BUG-140 Nachtrag (Antwort 573) – t143-n22

**Status:** offen (Rückfrage 575).
**Befund:** Genau der vermutete Fall – `playlistframe` bleibt in beiden Layouts in `LayoutDockSite`, das Skript ruft `Dock`, `Set('Visible', True)` und `Set('RegisterInMenu', True)` für das schon angedockte Formular (auch `ml`) – zeigt nach jedem Wechsel alle 5 Einträge, die Statuszeile zählt sie, die Playlist bleibt angedockt. `Dock` auf ein angedocktes Formular ändert nichts (`script_dock`), `Visible` zeigt nur den Dock-Bereich. Da die M5-Statuszeile über `FormatterPlaylistInfo` (`Playlist.Count/Duration/Size`) „0 / … / 0 B“ zeigt, hat das sichtbare Formular offenbar leere Quellen – ein Formular, das die Daten nicht bekommt.
**Tests:** `skinwin.rs` `m5_dock_on_docked_playlist_keeps_entries` (neu; Muster `testskin::acs5_m5_dock_on_docked`).

## BUG-141 behoben (Antwort 574) – t143-n23

**Status:** behoben (Bestätigung mit M5: Rückfrage 576).
**Ursache:** Der Zwischenspeicher umgerechneter Bildteile in `jam-render` (`scaled.rs`, nur bei Skalierung ≠ 100 % bzw. Dichte ≠ 1) erkannte ein Bild an der Adresse und Länge seiner Pixel. Eingefärbte Bilder (`ColorMode`/`ColorID`) sind kurzlebige Kopien: Nach dem Zeichnen wird ihr Speicher frei, und die nächste gleich große Kopie bekommt oft dieselbe Adresse. Bei gleichem Ausschnitt und gleicher Zielgröße kamen so die Teile des vorigen Bildes aus dem Zwischenspeicher – in M5 bekam der Rahmen „…line“ die deckende Fläche des Blocks (Kinder zugedeckt) bzw. der Block den Rahmen (Fläche leer). Ob es trifft, hängt von der Speicherverwaltung ab (daher bei 110 % nur „Layout“).
**Behebung:** Jeder Eintrag hält die Quellpixel seines Ausschnitts und gilt nur, wenn sie mit dem gezeichneten Bild übereinstimmen (zeilenweiser Vergleich); der Schlüssel enthält zusätzlich die Bildbreite. Damit sind Bild, Variante, Farbe und Einzelbild (Inhalt bzw. Ausschnitt) und Zielgröße eindeutig. Außerdem wählen eingefärbte Bilder bei Skalierung jetzt erst die passende dpi-Variante des Grundbildes und färben dann diese ein (`draw_skin_image_tinted`; vorher wurde das 96-dpi-Grundbild hochgerechnet). Ausnahme: Elemente, die das eingefärbte Bild weiterreichen (`tinted_image`: Anzeigen, Meter, Visualisierung u. a.), nutzen weiter das Grundbild.
**100 %:** Unskalierter Puffer und Dichte 1 zeichnen direkt ohne Zwischenspeicher; die Engine nutzt Varianten nur bei Skalierung. Bei 100 % nutzt den Zwischenspeicher nur das Logo der Seite „Über“ (festes Bild) – der Fehler konnte dort nicht auftreten.
**Tests:** `jam-render` `scaled.rs` `reused_buffer_is_not_served_from_cache` (neu); `scale_b141.rs` `two_tinted_images_keep_their_own_pixels_at_scale` (neu: zwei Blöcke „Layout“/„Theme“ mit `T.Sett` und Rahmen `T.Line`, beide `ColorMode` 0 mit verschiedener Farbe und Varianten; 100/110/125/130/150/200 %, beide Zeichenreihenfolgen, je zweimal gezeichnet), `hiding_one_block_keeps_the_other_filled_at_scale` (neu: wie `--hide Panellayout1`), `tinted_image_uses_dpi_variant` (neu). Mit dem alten Zwischenspeicher schlagen die beiden Blocktests fehl (Fläche leer, Rahmen deckend).

## BUG-140 Stand – t143-n23

**Status:** offen (Rückfrage 577).
**Befund:** Hängt nicht am Bild-Zwischenspeicher: Einträge und Statuszeile („0 / 00:00:00:00 / 0 B“ aus `FormatterPlaylistInfo`) sind Text aus den Playlist-Daten, keine Bildteile. Andere Zwischenspeicher mit Adressen als Schlüssel geprüft: Schriften (`hint.rs`, mit Inhalts-Prüfsumme), Varianten (`variant_for`, mit schwachem Verweis) – ohne Befund. Erneute Prüfung mit M5 nach BUG-141 erbeten.

- **BUG-141 bestätigt behoben** (Spec-Team, echtes M5, `preview` 110/130/150 %).
- **BUG-140 erledigt (kein Fehler):** Prüflauf des Spec-Teams ohne Dateien.
- **BUG-142 – M5: Nach Layout-Wechsel wird das Hauptfenster nicht angepasst.** Ein Klick auf „Modern“ (einziger Klick nach dem Start, Wiedergabe läuft) schaltet den Inhalt um, das Fenster bleibt aber 751×511 (Inhalt abgeschnitten); in einem früheren Lauf (vorher ein anderer Klick) wurde es 1001×606. Vermutung: `AIMPMainForm.WindowState` ist vor dem ersten Größenereignis leer statt `wsNormal`, daher überspringt `ThemeClickHandler` `Width`/`Height` = 1 [UNBESTÄTIGT]. `WindowState` muss vom Start an gelten.

## BUG-142 – M5: Hauptfenster nach Layout-Wechsel nicht angepasst – t143-n24

**Status:** behoben (Bestätigung mit M5: Rückfrage 578).
**Befund:** `WindowState` gilt schon vom Start an: Jedes Formular beginnt mit `wsNormal`, der Player meldet erst bei einem Größenereignis ggf. `wsMaximized` (X11 und Wayland gleich). Im Muster läuft `Width`/`Height` = 1 des Handlers auch, wenn die Layout-Wahl die allererste Aktion nach dem Start ist (kein Zeichnen, kein Größenereignis vorher); danach hat das Fenster die Mindestgröße. Warum M5 bei 751×511 blieb, ist damit nicht nachgestellt.
**Behebung (`skin-layout.md` §2.2, Mindestgröße als Untergrenze):** Nach jeder Layout-Umschaltung per Skript (geänderter Zähler, `Dock`/`Undock`) prüft der Player beim nächsten Takt, ob das Fenster kleiner als die Mindestgröße des neuen Layouts ist, und vergrößert es dann – auch ohne Größenwunsch des Skripts (angeordnet bei der Zielgröße, bis sie sich nicht mehr ändert; `AutoHide`). Verkleinert wird nur auf Wunsch des Skripts; ein maximiertes Fenster bleibt, wie es ist. Mit `JAMPLAYER_DEBUG` schreibt der Player die Entscheidung („Layout-Größe: Fenster …, Mindestgröße …, neu …, WindowState“).
**Tests:** `skinforms.rs` `layout_switch_as_first_action_sets_min_size` (neu; `Button` und `Switch` wie M5), `layout_switch_grows_window_to_min_without_script_size` (neu; Muster `testskin::acs5_layout_switch_no_resize`).

## BUG-142 Nachtrag (Antwort 578) – t143-n25

**Status:** behoben (Bestätigung mit M5: Rückfrage 579).
**Ursache:** Der Player verglich die gewünschte Größe mit der zuletzt **gezeichneten** Größe. Die Fensterschicht zeichnet aber mindestens in der Mindestgröße des Formulars (`draw`: Fenstergröße auf die Mindestgröße begrenzt, das Bild wird beschnitten). Nach der Layout-Wahl wurde das Hauptfenster neu gezeichnet, bevor der Takt die Größe prüfte – mit der neuen Mindestgröße 1001×606, während das X-Fenster 751×511 blieb. Danach war „Fenster = Ziel“, es ging keine Anforderung an das Fenstersystem (Debug-Zeile „Fenster (1001, 606) … neu Some((1001, 606))“). Die Anforderung ging nicht an das falsche Fenster: Größenwünsche aus „Skin Settings“ laufen über den Player an das Hauptformular und von dort als `Reaction::resize` an das Hauptfenster.
**Behebung:** Die Fensterschicht meldet dem Inhalt die vom Fenstersystem bestätigte Größe (`WindowContent::surface_resized`: beim Öffnen, bei jedem Größenereignis – X11 `ConfigureNotify`, Wayland `configure` – und wenn `request_surface_size` sofort gilt, wie unter Wayland). Der Player vergleicht mit dieser Größe; eine Anforderung gilt erst mit der Bestätigung als erledigt und wird bis dahin alle 10 Takte wiederholt (nach 60 Takten aufgegeben, mit Debug-Zeile). Unter X11 und Wayland gleich. Die gezeichnete Größe bleibt fürs Layout.
**Tests:** `skinforms.rs` `layout_resize_waits_for_window_system` (neu: Zeichnen in der Mindestgröße vor dem Takt, Wiederholung, Bestätigung); `gui.rs` `layout_switch_resizes_real_main_window` (neu, X11 unter Xvfb: Klick in „Skin Settings“, Größe des echten Fensters vom X-Server). Mit dem alten Vergleich schlagen beide fehl (X-Fenster bleibt 320×278).

- **BUG-143 – ACS3 `NewSkin`: Equalizer-Fenster fehlt beim ersten Start** (Referenz zeigt es rechts neben dem Hauptfenster; `Placement` value 2). Spec: skin-kompatibilitaet.md §5 (K12).
- **BUG-144 – M5 „Skin Settings“: Optionsknöpfe zeigen den falschen Zustand** (Playlist tabs, Cover art …): Bild mit 7 Einzelbildern wird in Gruppen zu 3 nach `State` gewählt; Referenz nutzt nur 0–3 (normal/hot/gedrückt/nicht verfügbar), `State` wirkt nicht. Spec: skin-data-providers.md §5 v0.11. Gewählte Einstellung selbst wirkt richtig (Projektinhaber).

## BUG-143 – ACS3: Equalizer-Fenster beim ersten Start nicht offen – t143-n26

**Status:** behoben (Lage [UNBESTÄTIGT], Rückfragen 580, 581).
**Befund (`skin-kompatibilitaet.md` §5, K12):** Das Equalizer-Fenster des Skins (`EqualizerFrame` als eigenes Fenster) war beim ersten Start immer zu und lag unter dem Hauptfenster; `InitialVisible` und `Placement` wurden nicht ausgewertet.
**Behebung:**
- Erster Start (kein gespeicherter Fensterzustand): das Equalizer-Fenster des Skins ist offen, außer `InitialVisible` = False – wie Bibliothek und eigene Fenster (Antwort 560). Später gilt der gespeicherte Zustand; ein Skinwechsel öffnet es nicht.
- `Placement` `value` 2 setzt die erste Lage rechts neben dem Hauptfenster: Oberkante = die des Hauptfensters + `margins` oben, waagerecht anschließend um `margins` links + rechts überlappend (Schatten) [UNBESTÄTIGT]. Andere Werte: wie bisher unter dem Hauptfenster. Eine gespeicherte Lage hat Vorrang. `Placement` gilt auch aus dem Layout-Dokument, wenn das Schema es nicht nennt (wie `InitialVisible`).
- Umwandlung: `Placement` bleibt bei ACS3 → ACS5 unverändert erhalten; `PreventExceedScreenEdges="1"` gehört zu den AIMP-Ergänzungen (`skin-migration.md` Stufe 2, §6) und wird nicht ergänzt.
**Betroffen:** Skins mit `EqualizerFrame` (eigenes Fenster) ohne `InitialVisible` = False zeigen beim ersten Start jetzt den Equalizer – auch alle umgewandelten AIMP2-Skins mit `EqFrame` (die Umwandlung schreibt keine Formular-Eigenschaften). JAM Dark (`InitialVisible` = False) und Skins ohne `EqualizerFrame` (eigener Equalizer, S8) nicht.
**Tests:** `eqwin.rs` `acs3_equalizer_placement_at_first_start` (neu; Muster `testskin::acs3_eq_placement`); Testskin der U5-Tests mit `InitialVisible` = False am `EqualizerFrame` (die Tests öffnen es per Knopf).

## BUG-144 – M5 „Skin Settings“: Optionsknöpfe im falschen Zustand – t143-n26

**Status:** behoben.
**Ursache:** Ohne `FramesPerState` galt bisher Gruppengröße 4 nur bei n durch 4 teilbar, sonst 3. Das M5-Bild mit 7 Einzelbildern wurde so in Gruppen zu 3 nach `State` gewählt (`State` 1 → Bilder 3–5); die Referenz nutzt nur 0–3 (normal, Maus darüber, gedrückt, nicht verfügbar).
**Behebung (`skin-data-providers.md` §5 v0.11):** Gruppengröße 3 nur, wenn n durch 3, aber nicht durch 4 teilbar ist, sonst 4. `State` = k gilt nur bei vollständiger Gruppe ((k + 1) · Gruppengröße ≤ n), sonst Gruppe 0 (vorher: begrenzt auf die letzte Gruppe). Fehlt das Bild „nicht verfügbar“ (n < 4), gilt wie bisher das erste Bild der Gruppe. Die Beschriftungen neben den Kreisen sind unverändert (Entscheidung des Projektinhabers offen).
**Auswirkung auf andere n:** unverändert bei n = 1, 2, 3, 4, 6, 8, 9, 12, 16 … (durch 4 teilbar, oder durch 3 und nicht durch 4) mit `State` im Bereich. Geändert: n = 5, 7, 10, 11, 13, 14 … (weder durch 3 noch durch 4 teilbar) – jetzt eine Gruppe zu 4 bzw. ⌊n/4⌋ Gruppen, „nicht verfügbar“ = Bild 3 der Gruppe statt Bild 0; und bei jedem n ein `State` jenseits der letzten vollständigen Gruppe (jetzt Gruppe 0 statt der letzten). JAM Dark (Bilder mit 1, 2, 3, 6, 57 Einzelbildern) unverändert.
**Tests:** `layout_v08.rs` `case15_button_frames`: neu 7 Bilder (`State` 1 verfügbar → 0, nicht verfügbar → 3), 12 Bilder (`State` 2 → 8), 5 Bilder (nicht verfügbar → 3), 2 Bilder (→ 0); Fall „High“ (8 Bilder, `State` 6) erwartet jetzt Bild 0 statt 4. 6/8-Fälle unverändert.

- **BUG-145 – Rückschritt aus N11 (Antwort 559 war falsch): Dock-Bereich-`SizeMinimal` zählt nicht.** ACS3 `NewSkin`: Referenz 353×475, JamPlayer seit N11 353×501. `PlaylistFrameSite` hat `SizeMinimal` 353,333 (auch in AIMPs eigener Umwandlung), das eingebettete `PlaylistFrame` aber Mindestgröße 353×307 (ohne eigene Titelzeile) → Referenz nimmt **307**, also die Mindestgröße des eingebetteten Formulars, nicht das `SizeMinimal` des Dock-Bereichs (wie skin-layout.md §7.12 v0.13 „Dock ohne Untergrenze“). Gegenprobe BlissLite: eingebettetes Formular 332×412 inkl. `ContentExtends` 6 → Dock 400 → 450×607 wie Referenz; Bliss4k ebenso. Regel aus N11 zurücknehmen.
- **BUG-143 Nachtrag:** gemessen x(EQ) − x(Haupt) = 339 = Breite − `margins` rechts (nicht −28); JamPlayer setzt 325.

## BUG-145 – Dock-`SizeMinimal` zählte zur Mindestgröße (Rückschritt aus N11) – t143-n27

**Status:** behoben.
**Ursache:** Mit BUG-125 (N11, Antwort 559) zählte das `SizeMinimal` eines Dock-Bereichs mit eingebettetem Formular zusätzlich zur Mindestgröße (das Größere aus beiden). Antwort 559 ist berichtigt: maßgeblich ist nur die Mindestgröße des eingebetteten Formulars (minus `ContentExtends`), wie `skin-layout.md` §7.12 v0.13. ACS3 `NewSkin`: `PlaylistFrameSite` `SizeMinimal` 353,333, `PlaylistFrame` 353×307 → Referenz 353×475 (168 + 307), bei uns seit N11 353×501.
**Behebung:** Regel aus N11 zurückgenommen (`Form::preferred_size`).
**Tests:** `layout_v13.rs` `case27_dock_without_lower_bound` wieder 100×150; `eqwin.rs` `acs3_equalizer_placement_at_first_start` mit NewSkin-Struktur (353×475; mit der N11-Regel 353×501); `winvis.rs` `bliss_structure_same_in_acs4_and_acs5` mit BlissLite-Struktur (eingebettetes Formular 332×412 einschließlich `ContentExtends` 6 → Dock 400, 450×607).

## BUG-143 Nachtrag (Antwort 580) – t143-n27

**Status:** behoben. `Placement` value 2: x = x(Haupt) + Breite − `margins` rechts (gemessen + 339 bei 353 Breite), y = y(Haupt) + `margins` oben (+ 11); vorher − (links + rechts) = + 325.

- **BUG-146 – Classic: per Skript abgedocktes Bibliotheksfenster nur im Listenbereich bedienbar** (Prüfliste 0.14.3, 6. Runde, Projektinhaber; M5/Charm): Titelleiste lässt sich nicht anklicken, nicht verschieben, nicht maximieren/vergrößern, nicht schließen; Fußzeile (Schnellsuche, Menüknöpfe) reagiert nicht. Liste/Baum funktionieren (N19). Vermutung: Maus/Tasten des eigenen Fensters gehen nur an den Listen-Controller, nicht an die Steuerelemente des abgedockten Formulars (Knöpfe, SearchEdit, Ziehbereich `CaptionAreaHeight`, Rahmen zum Vergrößern).

## BUG-146 – Abgedockte Bibliothek (Classic) nur in Liste und Baum bedienbar – t143-n28

**Status:** behoben.
**Ursache:** Im Fenster der per Skript abgedockten Bibliothek gingen Maus und Tasten an den Listen-Controller der Bibliothek (`ml_pointer`, seit N19). Alles, was dieser nicht selbst bedient (Knöpfe, `SearchEdit`, freie Flächen zum Ziehen), reichte er an das Formular des **eigenen** Bibliotheksfensters weiter statt an das abgedockte Formular – dort fiel es ins Leere. Ebenso hielt das Formular des eigenen Bibliotheksfensters den Zustand der Schnellsuche.
**Behebung:** Übrige Ereignisse gehen an das Formular, das die Bibliothek zeigt (`ml_host_mut`: eingebettet, abgedockt oder eigenes Fenster): Aktionen, Menüknöpfe, Hover, Ziehen über freie Flächen. Die Schnellsuche gehört dem abgedockten Formular (Klick gibt dem `SearchEdit` den Fokus, Tasten filtern), sein Fenster wird bei Änderungen neu gezeichnet. `MusicLibraryFrame.Visible` (bzw. ein anderer Bibliotheksname) blendet bei abgedockter Bibliothek deren Fenster aus statt das eigene Bibliotheksfenster zu öffnen. Rand (Größe ändern) und Maximieren liefen schon über die Fensterschicht; Schließen blendet weiter nur aus (N18).
**Tests:** `mlwin.rs` `script_undocked_library_controls_work` (neu; mit dem alten Weg: Ziehen am Kopf ohne Wirkung); `gui.rs` `undocked_library_window_controls` (neu, X11: Kopf ziehen, Rand ziehen, Suchfeld, Menüknopf, Schließen; mit dem alten Weg: „Kopf ziehen verschiebt nicht“); `wayland.rs` `wayland_undocked_library_close_and_search` (neu: Suchfeld und Schließen). Muster `testskin::acs5_layout_switch_lib_controls`.
- **BUG-147 – AIMP2-Skins (`.acs2`) öffnen kein Fenster** (K13).
- **BUG-148 – ACS3 (Siveria, A-Graph, Amazonite): Playlist wird nach unserer Umwandlung nicht eingebettet, Hauptfenster zu niedrig** (K14; AIMPs eigene Umwandlung ergibt mit unserer Engine die Referenz).
- **BUG-149 – Gravity (1×1) und Windows 8 Media Player AIO (kein Fenster)** (K15/K16).
- **BUG-150 – zusätzliche 1×1-Fenster bei K-2 (`LidOpen`) und Saturn AIO (`Equalizer`)** (K17).
