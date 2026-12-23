# Build & Test

Alle Abläufe laufen über das `Makefile`.

| Ziel | Zweck |
|---|---|
| `make build` | Debug-Build des gesamten Workspaces |
| `make release` | Release-Build |
| `make test` | Alle Tests |
| `make lint` | `rustfmt --check` + `clippy -D warnings` |
| `make test-formats` | Formattests mit Dateien, die zur Laufzeit erzeugt werden (`flac`, `oggenc`, `lame`, `wavpack`, `ttaenc`, `mac`, `mpcenc`, `ffmpeg`, `opusenc`); zusätzlich ohne das Feature `opus`. DSD, Tracker-Module und MIDI testet `make test` mit im Test erzeugten Dateien |
| `make test-gui` | Smoke-Tests des Skin-Fensters (`jamplayer --skin`) unter Xvfb: Bild, Größe, Schließen, Klicks per XTEST (nacheinander, ein Fenster je Test); ohne `xvfb-run` übersprungen |
| `make smoke` | Smoke-Test der Testversion unter Xvfb (`tools/smoke-test.sh`): eigener Testskin, erzeugte WAVs, Abspielen/Pause/Weiter/Stopp/Beenden per XTEST; prüft Exit-Code 0, keine Skriptfehler, Sitzung geschrieben. Ohne Audiogerät stumme Wiedergabe. Optional `SMOKE_SKINS=a.acs5:b.acs4` (lokale Skins, keine Skriptfehler) |
| `make test-skin-scripts` | Nur die Skript-Prüfung mit `SMOKE_SKINS` (ohne: eigener Testskin) |
| `make test-wayland` | Start unter Wayland ohne Bildschirm (`tools/wayland-test.sh`, weston headless): eigener Testskin und Varianten mit einseitiger Höchstgröße, prüft den Protokollmitschnitt auf gültige Größen (BUG-010); ohne `weston` übersprungen |
| `make test-desktop` | Desktop-Einbindung (U1) unter Xvfb mit privatem Session-Bus (`dbus-run-session`): `playerctl` steuert Skin- und Terminal-Oberfläche (MPRIS), zweiter Aufruf übergibt Dateien, `--new-instance`, `_NET_WM_ICON`/WM_CLASS; ohne `xvfb-run`, `dbus-run-session` oder `playerctl` übersprungen |
| `make icons` | Programmsymbol-PNGs (hicolor 32–256) aus dem SVG neu erzeugen (`apps/jam-icons`, resvg); eingecheckt, der Test von jam-icons meldet veraltete Dateien |
| `make ci` | lint + test + test-formats + test-gui + test-wayland + test-desktop (wie CI) |
| `make run` | Player starten |
| `make editor` | Skin-Editor starten |
| `make deb` | Debian-Pakete → `dist/jamplayer_<ver>-1_amd64.deb` (Player), `dist/jamplayer-skin-editor_<ver>-1_amd64.deb` (Skin-Editor) |
| `make appimage` | AppImages → `dist/JamPlayer-<ver>-x86_64.AppImage` (Player), `dist/JamSkinEditor-<ver>-x86_64.AppImage` (Skin-Editor) |
| `make dist` | beide Pakete + `dist/SHA256SUMS` |
| `make container-ci` | `make ci` im Container (`Containerfile`, podman/docker via `CONTAINER=`) |

## Voraussetzungen

- Rust stable (siehe `rust-toolchain.toml`), mindestens **Rust 1.95** (MSRV, `rust-version` in
  `Cargo.toml`; seit 0.9.0 wegen der Dekoder-Crates)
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
gemeinsame Dateien, beide zusammen per `dpkg --root` installierbar, min-glibc je Paket) und
schreibt `SHA256SUMS`. Ohne FUSE (z. B. in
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
