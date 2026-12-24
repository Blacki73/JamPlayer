#!/bin/sh
# Smoke-Test der Testversion (T7), Aufruf über `make smoke`.
#
# Startet jamplayer unter Xvfb mit dem eigenen Testskin und erzeugten WAV-Dateien, klickt
# Abspielen/Pause/Weiter/Stopp/Beenden per XTEST und prüft Exit-Code 0, keine Skriptfehler und
# die geschriebene Sitzung (Test `smoke_play_pause_stop_next` in apps/jamplayer/tests/gui.rs).
# U7 (0.3.0): dazu `smoke_menu_equalizer_spectrum` (Hauptmenü öffnen, Equalizer-Fenster öffnen,
# Spektrum beim Testton, Beenden ohne Fehler) und, wenn weston vorhanden ist, unter Wayland
# `wayland_smoke_equalizer_spectrum` (apps/jamplayer/tests/wayland.rs; ohne Eingabegerät:
# Equalizer-Fenster aus der Sitzung, Spektrum per Bildschirmfoto, Beenden über MPRIS).
# V7 (0.4.0): dazu `smoke_settings_fileinfo_infobox` (Infobox, Dateiinfo öffnen/schließen,
# Einstellungen mit Sprachwechsel, Beenden ohne Fehler) und unter weston
# `wayland_menu_is_popup_at_anchor` (Menü-Popup über den Testzugang JAMPLAYER_TEST_MENU).
# W7 (0.5.0): dazu `smoke_library_smart_playlist` (Musikordner einlesen, Musikbibliothek mit
# Strg+M öffnen, intelligente Playlist „Nie gespielt“ über die Registerkarte anlegen, Beenden
# ohne Fehler; library.json, smart-playlists.json und Sitzung geprüft).
# X7 (0.6.0): dazu `smoke_import_aimppl4` (eine synthetische .aimppl4 über „Importieren …“
# öffnen, Sitzung mit Name, Pfaden und nicht verfügbarem Eintrag geprüft), `smoke_convert_wav`
# (zwei Titel nach WAV konvertieren, ohne externen Encoder, bitgleich, „In Playlist
# aufnehmen“) und `sleep_timer_stops_playback` (Schlaftimer „nach 1 Minute“ mit 60-fach
# beschleunigter Uhr hält die Wiedergabe an).
# Y7 (0.7.0), nur gegen eigene Server auf 127.0.0.1: `radio_open_address_shows_icy_titles`
# (ICY-Sender über „Adresse öffnen …“, der Titel erscheint), `radio_browser_search_and_play`
# (Radio-Browser-Attrappe durchsuchen und spielen), `podcast_subscribe_stream_resume`
# (Podcast-Feed abonnieren, streamen, fortsetzen) und `scrobble_listenbrainz_mock`
# (ListenBrainz-Attrappe erhält `playing_now`).
# Z7 (0.8.0), Skin-Editor (apps/jam-skin-editor/tests/gui.rs, nur eigener Testskin):
# `edit_undo_save_reopen` (Wert ändern, Strg+Z/Strg+Y, Strg+S, Neustart zeigt die Änderung),
# `script_error_fix_save_engine` (Skriptfehler eintippen und korrigieren, die Engine führt das
# gespeicherte Skript aus) und `new_skin_drag_undo_paste_save_player` (kopieren, Strg+N, ziehen,
# Strg+Z, einfügen, speichern; der eben gebaute jamplayer öffnet den neuen Skin).
# F7 (0.9.0), Formate und Podcast-Suche (ohne Fenster, nur eigene Testdateien bzw. 127.0.0.1):
# je ein Formattest der neuen Gruppen – verlustfrei (F2: WavPack, TTA inkl. 8 Bit, Monkey's
# Audio, mit `wavpack`/`ttaenc`/`mac`), verlustbehaftet (F3: Musepack, AC-3/E-AC-3, DTS, Opus,
# mit `mpcenc`/`ffmpeg`/`opusenc`), DSD/Module/MIDI (F4), eingebauter FLAC-Encoder (F5) – und
# die Podcast-Suche gegen die iTunes-Attrappe (`itunes_search_mock`, Dialog
# `search_dialog_subscribes`). Der GUI-Test `podcast_subscribe_stream_resume` geht seit F6c
# über den Suchdialog.
# Ohne Audiogerät spielt jamplayer über den stummen Ausgabeweg.
#
# Optional: SMOKE_SKINS=/pfad/a.acs5:/pfad/b.acs4 lässt zusätzlich jeden dieser Skins einige
# Sekunden mit Klicks laufen (keine Skriptfehler, wie `make test-skin-scripts`). Fremde Skins
# liegen nicht im Repo und werden nur lokal angegeben.
set -eu

CARGO=${CARGO:-cargo}

# Formate (F7): Encoder aus dem Containerfile; fehlt einer, schlägt der Test fehl
"$CARGO" test -p jam-audio --test lossless -- --ignored \
    wavpack_is_bit_exact tta_is_bit_exact ape_is_bit_exact_at_all_levels
"$CARGO" test -p jam-audio --test lossy -- --ignored \
    musepack_matches_reference_and_source ac3_and_eac3_match_reference_and_source \
    dts_matches_reference_and_source opus_matches_reference_and_source
"$CARGO" test -p jam-audio --test dsd_tracker_midi
"$CARGO" test -p jam-convert --test convert builtin_flac_round_trip_is_bit_exact
# Podcast-Suche gegen die Attrappe (127.0.0.1)
"$CARGO" test -p jam-net --test podcast itunes_search_mock
"$CARGO" test -p jamplayer --bin jamplayer search_dialog_subscribes

if ! command -v xvfb-run > /dev/null 2>&1; then
    echo "smoke: xvfb-run nicht gefunden (Paket xvfb, siehe Containerfile)" >&2
    exit 1
fi

tests="smoke_play_pause_stop_next smoke_menu_equalizer_spectrum smoke_settings_fileinfo_infobox smoke_library_smart_playlist smoke_import_aimppl4 smoke_convert_wav sleep_timer_stops_playback radio_open_address_shows_icy_titles radio_browser_search_and_play podcast_subscribe_stream_resume scrobble_listenbrainz_mock"
if [ -n "${SMOKE_SKINS:-}" ]; then
    tests="$tests skins_run_scripts_without_errors"
fi

# shellcheck disable=SC2086 # Testnamen bewusst getrennt
JAM_SMOKE_SKINS="${SMOKE_SKINS:-}" xvfb-run -a -s "-screen 0 1280x1024x24" \
    "$CARGO" test -p jamplayer --test gui -- --ignored --nocapture --test-threads=1 $tests

# Skin-Editor (braucht den oben gebauten jamplayer für den Z6-Test)
xvfb-run -a -s "-screen 0 1280x1024x24" \
    "$CARGO" test -p jam-skin-editor --test gui -- --ignored --nocapture --test-threads=1 \
    edit_undo_save_reopen script_error_fix_save_engine new_skin_drag_undo_paste_save_player

# Wayland (weston headless), soweit vorhanden
if command -v weston > /dev/null 2>&1; then
    CARGO="$CARGO" "$(dirname "$0")/wayland-test.sh" wayland_smoke wayland_menu_is_popup
else
    echo "smoke: weston nicht gefunden – Wayland übersprungen"
fi

echo "smoke: ok"
