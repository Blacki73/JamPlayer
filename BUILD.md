# Build & Test

Alle Abläufe laufen über das `Makefile`.

| Ziel | Zweck |
|---|---|
| `make build` | Debug-Build des gesamten Workspaces |
| `make release` | Release-Build |
| `make test` | Alle Tests |
| `make lint` | `rustfmt --check` + `clippy -D warnings` |
| `make test-formats` | Formattests mit Dateien, die zur Laufzeit erzeugt werden (`flac`, `oggenc`, `lame`, `wavpack`, `ttaenc`, `mac`, `mpcenc`, `ffmpeg`, `opusenc`); zusätzlich ohne das Feature `opus`. DSD, Tracker-Module und MIDI testet `make test` mit im Test erzeugten Dateien; DST gegen `ffmpeg` (H5) läuft hier mit |
| `make test-gui` | Smoke-Tests des Skin-Fensters (`jamplayer --skin`) unter Xvfb: Bild, Größe, Schließen, Klicks per XTEST (nacheinander, ein Fenster je Test), dazu der Skin-Editor; die jamplayer-Tests in `GUI_SHARDS` Teilen (Vorgabe 3) gleichzeitig, jeder Teil und der Editor mit eigenem Xvfb (`tools/ci-run.sh`; BUG-053: vor jedem Test geprüft, bei Bedarf neu gestartet); ohne `Xvfb` übersprungen |
| `make smoke` | Smoke-Test der Testversion unter Xvfb (`tools/smoke-test.sh`): eigener Testskin, erzeugte WAVs, Abspielen/Pause/Weiter/Stopp/Beenden per XTEST; prüft Exit-Code 0, keine Skriptfehler, Sitzung geschrieben. Ohne Audiogerät stumme Wiedergabe. Optional `SMOKE_SKINS=a.acs5:b.acs4` (lokale Skins, keine Skriptfehler) |
| `make test-skin-scripts` | Nur die Skript-Prüfung mit `SMOKE_SKINS` (ohne: eigener Testskin) |
| `make test-wayland` | Start unter Wayland ohne Bildschirm (`tools/wayland-test.sh`, weston headless): eigener Testskin und Varianten mit einseitiger Höchstgröße, prüft den Protokollmitschnitt auf gültige Größen (BUG-010); ohne `weston` übersprungen |
| `make test-desktop` | Desktop-Einbindung (U1) unter Xvfb mit privatem Session-Bus (`dbus-run-session`): `playerctl` steuert Skin- und Terminal-Oberfläche (MPRIS), zweiter Aufruf übergibt Dateien, `--new-instance`, `_NET_WM_ICON`/WM_CLASS; ohne `Xvfb`, `dbus-run-session` oder `playerctl` übersprungen |
| `make icons` | Programmsymbol-PNGs (hicolor 32–256) aus dem SVG neu erzeugen (`apps/jam-icons`, resvg); eingecheckt, der Test von jam-icons meldet veraltete Dateien |
| `make fuzz` | Fuzzing aller Parser mit der eigenen Harness (`crates/jam-fuzz`, siehe „Fuzzing“): `FUZZ_SECS` je Ziel (Vorgabe 60), `FUZZ_SEED` (1), `FUZZ_TARGETS` (`all` oder Namen aus `target/debug/jam-fuzz list`), `FUZZ_JOBS` (Kerne) |
| `make audit` | Sicherheitsmeldungen (H6): holt die RustSec-Datenbank als Archiv nach `AUDIT_DIR` (Vorgabe `~/.cache/jamplayer-audit`, nicht ins Repo) und gleicht `Cargo.lock` mit `tools/audit.py` ab; Funde → Exit-Code 1, „unmaintained“ nur als Hinweis, bewusst ignorierte Meldungen in `tools/audit-ignore.txt`. Braucht Netz, nicht in `make ci` |
| `make msrv` | Prüfbau mit der kleinsten unterstützten Rust-Version (`rust-version` im Workspace, zurzeit 1.95; H6). Braucht die Toolchain: `rustup toolchain install 1.95 --profile minimal`; nicht in `make ci` |
| `make bench` | Messungen zu Speicher und Tempo (H3, siehe „Messungen“): 4K-Skin (1×/2×/4×), Bibliothek und Playlist mit 50 000 Titeln, großer ACS4-Skin (H5b), Speicherung in der Datenbank (H5d); Release-Bau, nicht in `make ci`; `BENCH_CASES` wählt Fälle |
| `make ci` | lint, dann einmal alle Testprogramme bauen, dann test + test-formats + Fuzz-Kurzlauf gleichzeitig, dann test-gui (in Teilen) + test-wayland + test-desktop gleichzeitig (`tools/ci-run.sh`, siehe „CI-Laufzeit“) |
| `make run` | Player starten |
| `make editor` | Skin-Editor starten |
| `make deb` | Debian-Pakete → `dist/jamplayer_<ver>-1_amd64.deb` (Player), `dist/jamplayer-skin-editor_<ver>-1_amd64.deb` (Skin-Editor) |
| `make appimage` | AppImages → `dist/JamPlayer-<ver>-x86_64.AppImage` (Player), `dist/JamSkinEditor-<ver>-x86_64.AppImage` (Skin-Editor) |
| `make dist` | beide Pakete + `dist/SHA256SUMS` |
| `make container-ci` | `make ci` im Container (`Containerfile`, podman/docker via `CONTAINER=`) |

## CI-Laufzeit (F5b)

`make ci` ist der einzige Einstieg und läuft **nicht in mehreren Arbeitskopien gleichzeitig**
auf einem Rechner (Last, Oberflächentests; Antwort 452). Nach `fmt-check` und `clippy` baut `tools/ci-run.sh --build`
alle Testprogramme einmal mit genau den cargo-Aufrufen der Stufen (`--no-run`); danach halten
die gleichzeitigen Läufe die Sperre des Build-Verzeichnisses nicht mehr. Dann laufen
gleichzeitig:

1. Unit-Tests (`cargo test --workspace`) und Formattests,
2. die Stufen mit Bildschirm: jamplayer-Oberflächentests in `GUI_SHARDS` Teilen (Vorgabe 3,
   je eigenes Xvfb 640×480), Skin-Editor (eigenes Xvfb 1280×1024), Wayland (eigenes weston,
   eigener Session-Bus), Desktop (eigenes Xvfb, eigener Session-Bus).

   BUG-053: Jede Stufe startet ihr Xvfb selbst mit `-displayfd` (Xvfb wählt eine freie
   Nummer, kein Wettlauf mit gleichzeitigen Läufen anderer Arbeitskopien). Die
   Oberflächentests laufen einzeln (Testprogramm direkt, im Paketverzeichnis); vor jedem Test
   wird geprüft, ob Xvfb noch läuft und sein Socket da ist, sonst wird es neu gestartet.
   Scheitert ein Test und ist Xvfb danach weg, wird er nach dem Neustart einmal wiederholt;
   beides steht mit „BUG-053“ im Protokoll der Stufe (`target/ci-logs/<stufe>.log`, Ausgaben
   von Xvfb in `<stufe>.xvfb.log`). Scheitert ein Test bei laufendem Xvfb, ist es ein Fehler
   wie bisher.

Jede Stufe hat eigene XDG-Verzeichnisse (Einstellungen, Bibliothek, Zwischenspeicher unter
`target/ci-logs/<stufe>.home/`) und schreibt nach `target/ci-logs/<stufe>.log`; schlägt eine
Stufe fehl, wird ihr Protokoll vollständig ausgegeben. Die Zeiten je Stufe stehen in
`target/ci-logs/summary.txt`.

Stellschrauben (Makefile-Variablen): `TEST_THREADS` (Threads der Unit-Tests, Vorgabe
`nproc`; als `RUST_TEST_THREADS` exportiert – die Oberflächentests laufen je Teil immer mit
einem Thread), `GUI_SHARDS` (Teile der jamplayer-Oberflächentests, `1` = ein Lauf).

Bauprofile: Abhängigkeiten werden auch im Entwicklungsbau mit `opt-level = 2` übersetzt
(`[profile.dev.package."*"]`), die eigenen Crates im Testprofil mit `opt-level = 1`;
Debug-Assertions und Überlaufprüfungen bleiben an. Der erste Bau nach der Umstellung dauert
dadurch länger (gemessen: alle Testprogramme des Workspaces 3,5 min mit 8 Aufträgen), danach
sind die Abhängigkeiten im Zwischenspeicher.

Gemessen 2026-12-23 auf der Entwicklungsmaschine (12 Kerne), Zwischenstände vorhanden, je
zweimal hintereinander:

| Stufe | vorher (nacheinander, 4 Threads) | nachher |
|---|---|---|
| fmt-check | 2,2 s | 2 s |
| clippy | 10,3 s | 8–12 s |
| Bauen der Testprogramme | (in den Stufen) | 1,4 s (nichts zu tun; BUG-044) |
| test | 421–424 s | 29 s (gleichzeitig mit test-formats, 3 s) |
| test-formats | 33 s | |
| test-gui | 259–262 s | 60 s (gleichzeitig: 3 Teile 60/47/36 s, Editor 15 s, Wayland 14 s, Desktop 4 s) |
| test-wayland | 15 s | |
| test-desktop | 7 s | |
| **gesamt** (`time make ci`) | **747 s / 753 s** | **102 s / 94 s** |

Die Stufenzeiten misst `tools/ci-run.sh` auf etwa 0,5 s genau (Abfrage alle 0,5 s).

Woher der Gewinn kommt: der Unit-Test `mlwin::tests::content_without_grouping` fragte jedes
Pixel der Bibliotheksliste ab (347 s, jetzt 0,3 s); die optimierten Abhängigkeiten
beschleunigen alles, was dekodiert, rendert oder Schriften setzt (jamplayer-Unit-Tests ohne
den einen Test von 97 s auf 17 s in Summe, Formattests von 33 s auf 3 s); die
Oberflächentests laufen in drei Teilen gleichzeitig mit den übrigen Bildschirm-Stufen; und
`make ci` baut nicht mehr in jedem Lauf jam-net/jamplayer neu (BUG-044, vorher 35–50 s).

## Fuzzing (H1)

`make fuzz` baut `jam-fuzz` (Entwicklungsprofil: Überlaufprüfungen und Debug-Assertions an) und
lässt jedes Ziel `FUZZ_SECS` Sekunden in einem eigenen Kindprozess laufen, bis zu `FUZZ_JOBS`
gleichzeitig. Die Harness braucht kein nightly und keine C-Teile (Rückfrage 436): sie mutiert
selbst erzeugte Startdateien (Bitkipper, Grenzwerte in Längenfeldern, Einfügen/Löschen/
Verdoppeln, Wörterbuch für Textformate) und nimmt Eingaben mit neuem Ergebnis (Fehlerart,
Größenklassen) in den Korpus auf. Der Elternprozess meldet als Fund: Panik (auch eine, die das
Programm mit `jam_core::guard` abfangen würde), Abbruch (z. B. Stapelüberlauf), Hänger (eine
Eingabe länger als 10 s) und Speicher über 1,5 GiB. Funde: `target/fuzz/findings/<ziel>-<art>-
<kennung>.case` (Eingabe) und `.txt` (Meldung); Übersicht mit Ausführungen je Ziel in
`target/fuzz/summary.txt`; Exit-Code 1 bei Funden. Erneut ausführen:
`target/debug/jam-fuzz run <ziel> <fund>.case`.

Startdateien entstehen nur im Code (eigene Schreiber für Skins, Bilder, Tags, Playlists,
Feeds, TS/fMP4/Ogg; DSD/Tracker/MIDI aus `jam-audio/tests/synth`) und – falls installiert – mit
den Encodern des Containers aus einer eigenen Sinus-WAV; nichts aus `testdata/thirdparty`.
Bekannte Paniken in Fremd-Crates, die an der Aufrufstelle abgefangen werden, stehen in
`jam_fuzz::KNOWN_THIRD_PARTY` und zählen als „bekannt“, nicht als Fund.

`make ci` enthält einen Kurzlauf (`FUZZ_CI_SECS`, Vorgabe 1 s je Ziel, Startwert 1, 4 Ziele
gleichzeitig) als Stufe `fuzz` neben `test` und `formats`; Protokoll `target/ci-logs/fuzz.log`.

## Messungen (H3)

`make bench` baut die Tests von `jamplayer` im Release-Profil und führt die Messfälle
(`#[ignore]`-Tests `skinwin::bench::bench_*`, Quelltext `apps/jamplayer/src/bench.rs`) je in
einem eigenen Prozess aus, damit Speicherwerte nicht vom vorigen Fall abhängen. Jede Zeile
`BENCH <Fall> <Größe> <Wert> <Einheit>` steht auf stdout und wird an
`target/bench/results.txt` angehängt. Fälle (`BENCH_CASES`, Vorgabe alle):

- `bench_a_skin_1x`, `_2x`, `_4x`: Test-Skin mit Formularen, hochskaliert (k = 1, 2, 4) und mit
  8 großen Texturen in verborgenen Containern – Start bis zum ersten Bild, Speicher (Zuwachs,
  Spitze), Takt und Bild im Leerlauf, Takt+Bild bei Wiedergabe mit Spektrum, Skinwechsel.
- `bench_b_library_50k`: Bibliothek mit 50 000 Titeln öffnen und anzeigen, Suche, Gruppieren.
- `bench_b_playlist_50k`: Playlist mit 50 000 Einträgen laden, Bildlauf, Sortieren, Speichern,
  Rückgängig/Wiederholen, Takt im Leerlauf und bei Wiedergabe.
- `bench_c_acs4_start` (H5b): selbst erzeugter ACS4-Skin mit vielen Bildern
  (`testskin::acs4_many`: 2000 Bilder, 8 große, 40 Skripte, 6 Sprachdateien, etwa 2100
  Einträge, entpackt rund 48 MB) – Zeit je Ladestufe (Container lesen, Umwandeln, Formulare
  samt Nebenfenstern, erstes Bild). Größe über `ACS4_IMAGES`, `ACS4_BIG`.
- `bench_c_acs4_layouts` (H5c): eigener ACS4-Skin nach dem Muster aus Antwort 450 (viele
  Bilder, 55 große Layout-Gruppen mit Ausdrücken, Docking und Nebenformularen; etwa 2,4 MB
  Layouts) – gleiche Stufen; Größe über `ACS4_IMAGES` (2200), `ACS4_GROUPS` (55).
- `bench_d_storage` (H5d): Bibliothek mit `LIB_N` Titeln (Vorgabe 50 000; Auftrag: auch
  200 000) und Sitzung mit einer Playlist von 50 000 Einträgen in der gemeinsamen Datenbank
  `jamplayer.db` – ganz speichern, Dateigröße, Laden (Start), Speicher, Suche (wenige
  Treffer, 1 %, alle), Gruppieren, eine Änderung speichern; Sitzung ganz speichern, laden,
  eine Änderung speichern; seit H5e auch die Übernahme einer `library.json` (Bibliothek
  bereit bzw. im Hintergrund fertig geschrieben). Die Konstanten `STORE_LIBRARY`/`STORE_SESSION`
  in `bench.rs` auf `library.json`/`session.json` gesetzt messen den Stand vor H5d (JSON).

Für fremde Skins (nur lokal, Dateien nicht im Repo): `jamplayer --skin-report DATEI` gibt
Ladezeiten je Stufe, Ressourcen, Warnungen, Skriptfehler, verwendete Aktionen mit Stand der
Unterstützung, unbekannte Menüs, Bindings ohne Wert, Knöpfe ohne Wirkung und Klassen als
Markdown aus (H5b).

Alle Daten entstehen im Test (Temp-Ordner); kein Netz, keine fremden Dateien (Rückfrage 441).

## Voraussetzungen

- Rust stable (siehe `rust-toolchain.toml`), mindestens **Rust 1.95** (MSRV, `rust-version` in
  `Cargo.toml`; seit 0.9.0 wegen der Dekoder-Crates `oxideav-*`, zuletzt geprüft mit
  `make msrv` am 2026-12-24)
- Cargo-Feature `opus` (`jam-audio`): Opus-Wiedergabe, Vorgabe an (Entscheidung 386);
  ohne Opus bauen mit `--no-default-features`
- Systempakete: siehe `Containerfile` (einzige gepflegte Liste)

Das Makefile ergänzt `~/.cargo/bin` im `PATH`, falls rustup dort installiert ist.

## Release-Pakete

Die Pakete entstehen aus dem Cargo-Profil `dist` (Release, gestrippt). Die Skripte liegen in `packaging/`:

| Datei | Zweck |
|---|---|
| `packaging/common/` | `.desktop`-Dateien, Icon (SVG), AppStream-Metainfo, Hilfsskripte |
| `packaging/deb/build-deb.sh player\|editor` | baut ein `.deb` mit `dpkg-deb` (ohne root). `Depends: libc6 (>= X)` wird aus dem Binary ermittelt |
| `packaging/appimage/build-appimage.sh player\|editor` | baut ein AppImage (`AppRun` bzw. `AppRun.skin-editor`). `appimagetool` und der Runtime sind in `tools.lock` fest versioniert und per SHA-256 geprüft, Ablage in `build/tools/`. Braucht kein FUSE |

**Zielsysteme:** glibc ≥ 2.34 (Wert steht in der Ausgabe des Bauskripts), also Debian 12+,
Ubuntu 22.04+, Linux Mint 21+ (.deb). Das AppImage läuft zusätzlich auf anderen Distributionen mit
glibc ≥ 2.34. Derzeit nur x86_64/amd64.

`make dist` baut alle vier Pakete, prüft sie mit `packaging/check-dist.sh` (Versionen, kein
Editor im Player-AppImage und umgekehrt, Schriften mit Lizenzen, Inhalt beider .deb ohne
gemeinsame Dateien, beide zusammen per `dpkg --root` installierbar, min-glibc je Paket,
Lizenzhinweise) und schreibt `SHA256SUMS`. **Lizenzhinweise (F7):** Jedes Paket enthält
`THIRD-PARTY-LICENSES` mit Urhebervermerk und Lizenztext aller hineingebundenen Crates
(`packaging/common/licenses/THIRD-PARTY-LICENSES-<programm>.txt`, eingecheckt). Ändern sich
die Abhängigkeiten (`Cargo.lock`), bricht `make dist` ab, bis die Dateien mit
`python3 tools/third-party.py write` neu erzeugt sind (braucht die Quellen im Cargo-Register,
also einen Bau vorher). Ohne FUSE (z. B. in
Containern) startet man es mit `APPIMAGE_EXTRACT_AND_RUN=1`.

**Release erstellen:** Version in `Cargo.toml` (`[workspace.package]`) und in
`packaging/common/io.github.blacki73.JamPlayer.metainfo.xml` sowie
`packaging/common/io.github.blacki73.JamPlayer.SkinEditor.metainfo.xml` (`<releases>`) anheben,
committen und das Tag `v<version>` pushen. Der Workflow `.github/workflows/release.yml` baut
daraufhin alle vier Pakete (`make dist`, mit Prüfung) und hängt sie samt `SHA256SUMS` an ein
GitHub-Release.

## Player über die Kommandozeile

```
jamplayer EINGABE...                        # Dateien, Ordner, Playlists (.m3u/.pls/.xspf/.cue)
jamplayer --shuffle --repeat all ~/Musik    # Wiedergabemodi
jamplayer --save-playlist l.m3u8 ~/Musik    # zusammengestellte Playlist speichern
jamplayer                                   # letzte Sitzung fortsetzen (~/.config/jamplayer/session.json)
jamplayer --list-devices                    # Geräte auflisten
jamplayer --device ID DATEI...              # bestimmtes Gerät
jamplayer --render aus.wav [--rate 48000] DATEI...   # ohne Gerät rendern (z. B. in Containern)
```
Im Terminal startet eine vorläufige Oberfläche (Playlists als Registerkarten, Liste, Suche mit
`/`, Warteschlange mit `q`, Tastenhilfe in der Fußzeile, Ende mit Strg+Q). Ohne Terminal oder mit
`--line` gilt der Zeilenmodus: `p` Pause, `n`/`b` nächster/vorheriger Titel, `j 3` Titel 3, `s 42`
springen, `+`/`-` Lautstärke, `l` Playlist, `r` Wiederholmodus, `z` Zufall, `k` nach diesem Titel
anhalten, `m` Lesezeichen, `q` Ende. Alle Optionen: `jamplayer --help`.

## Skin-Werkzeug `jam-theme` (Bau und Diagnose)
`make themes` baut `target/debug/jam-theme` und die mitgelieferten Skins. Aufruf direkt:

```
jam-theme build themes/jamdark target/themes                  # theme.xml → .jamps
jam-theme preview SKIN FORMULAR bild.png [B H] [--scale=150] [--hide Name] # Formular als PNG
jam-theme layout SKIN FORMULAR [B H] [--scale=150] [--playing] [--counter Name=Wert]
jam-theme res SKIN ID [B H]                                   # Diagnose: Bild hinter einer ID
jam-theme --help
```
`SKIN` ist jede Skin-Datei, die der Player liest (ACS3/4/5, `.jamps`); sie wird wie beim Laden
umgewandelt. Beide Diagnosebefehle schreiben Text nach stdout, eine Zeile je Element bzw. Angabe in
Baumreihenfolge, Felder durch ` | ` getrennt (zum Kopieren in die Spec):

- **`layout`**: je Layout-Element und Steuerelement Pfad der Namen (unbenannte als `#Index`,
  eingebettete Formulare als `…/Dock-Bereich/[Formular]/…`), Klasse, Rechteck `x,y,B,H` in
  Formularkoordinaten (mit `--scale` zusätzlich Gerätepixel), sichtbar `ja` bzw. `nein (Grund)` –
  `Bindung`, `AutoHide`, `Eltern`, `Eigenschaft` (`Visible`/Skript), `gesetzt` (Klick/Abdocken),
  `Seite` (`LayoutTabbedGroup`), `Bildlauf` –, errechnete Mindestgröße (Steuerelemente: Größe aus
  `PlaceInfo`), `Alignment`/`AlignmentLevel` mit Rändern, `SizeMinimal`/`SizeMaximal`,
  `AutoHide`-Schwelle, `AllowResizeBy=False B/H` wie angegeben und `fest B/H` wie wirksam (eine 0
  in `SizeMaximal` lässt die Richtung frei) (Steuerelemente: Anker und Ränder) und die
  `Visibility`-Bindungen, dazu die Ereignis-Handler (`OnClick=…`) und `Tag`.
  Zustand wie beim Start des Players: Ruhewerte (gestoppt, kein Titel), Formularskript und Zähler
  laufen beim Layout, Timer und Verzögerer bis 2000 ms; Größe ohne Angabe = Anfangsgröße.
  Je Element zusätzlich die übrigen Bindungen (`Ziel <- Quelle.Pin [Ausdruck] TextFormat … = Wert
  der Quelle`), am Ende je Provider Klasse, Eingänge mit Werten und `Result`. `--playing`: statt
  der Ruhewerte spielt ein eigener Testtitel (Jam Test Band – Morning Light, 1:00 von 4:00).
  `--counter Name=Wert` (mehrfach möglich) stellt einen Zähler des Skins vor dem Layout wie
  gespeichert, z. B. `--counter ThemeSettingLayout=1` (Charm/M5: Modern); Skripte der Zähler laufen
  dann mit diesem Wert, per Skript abgedockte Formulare folgen am Ende als `(abgedockt)/[Formular]`
  in der Größe ihres eigenen Fensters (Kopfzeile `# Fenster Name BxH`: Dock-Bereich +
  `ContentExtends`, mindestens die Mindestgröße – wie im Player).
- **`res`**: Verweise auf die ID in allen Layouts (Element, Eigenschaft, Attribute an der
  Referenz), die Kette `link` → … → Bild mit den Attributen jeder Stufe, die zusammengeführten
  Attribute (`AllowColoration`, `Scalable`, `ColorMode`, `ColorID`, `HitTestMode`), Bildsatz mit
  dpi-Varianten und je Bild Format, Größe, Einzelbilder, Ausrichtung, Streckmodus, Ränder A und D,
  Tile Areas, Flags, Kopf von `fram`/`ifam` (A, B oder `-`); je Einzelbild „Zeilen/Spalten
  gleich“, bei Rändern A die Deckkraft der Mitte (`Mitte BxH Alpha min..max`), die Werte aus
  `fram` bzw. `ifam` (X, Y: Code ≤ 4 oder Farbe `#AARRGGBB`) und die
  Zeichenregel (Farbfläche,
  füllt Höhe/Breite, 9-Slice, Tile Areas, ganzes Einzelbild nach Streckmodus) für die Zielgröße
  `B H` (Vorgabe: doppelte Größe des Einzelbilds). Dieselbe Entscheidung wie beim Zeichnen
  (`jam_skin_engine::draw_rule`): Farbfläche nur bei einfarbigem Einzelbild mit `ifam` X = Y
  (v1.12); umgewandelte ACS3/ACS4-Skins haben `ifam` aus der Umwandlung. Keine ID im Verzeichnis:
  die Angabe gilt als Bildname.

`preview --hide Name` (mehrfach) verbirgt einzelne Elemente vor dem Zeichnen – um etwa ein
Panel zu finden, das andere zudeckt.

Golden-Tests: `crates/jam-tools/tests/diag_golden.rs` mit dem eigenen Muster
`testdata/own/diagmuster`; nach gewollten Änderungen der Ausgabe neu schreiben mit
`JAM_GOLDEN_UPDATE=1 cargo test -p jam-tools --test diag_golden` (sonst nur über `make`).

## Plattenplatz
`target/debug/build` sammelt je Bau neue Ordner, die cargo nie entfernt (nach vielen `make ci` über
100 GB, auch in Agenten-Arbeitskopien unter `.claude/worktrees/*/target`). `make clean-stale` löscht
dort Ordner, die seit 3 Stunden (`STALE_MIN=180`) unbenutzt sind; ein laufender Bau bleibt unberührt.
`make clean` entfernt alles.
