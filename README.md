# JAM|Player – Just another (vibecoded) media Player

**English** · [Deutsch](README.de.md)

<img src="assets/JAMPlayer-Logo.svg" alt="JAM|Player logo" width="360">

> [!WARNING]
> **Very early alpha.** JAM|Player is a test version under active development and may
> contain bugs that modify files – for example when editing tags, converting, or in the
> music library. **Do not use it with your real music collection; use a copy instead.**
> Backing up `~/.config/jamplayer` before every update is also recommended.

<img src="manual/images/TerminalUI.png" alt="JAM|Player TerminalUI" width="260">
<img src="manual/images/JAMDarkPlayer.png" alt="JAM|Player JAMDark" width="160">
<img src="manual/images/skin-m5.png" alt="JAM|Player with the M5 skin" width="240">
<img src="manual/images/skin-pandemic.png" alt="JAM|Player with the Pandemic skin" width="160">

<sub>Screenshots: terminal UI, JAM Dark, and the third-party skins M5 and Pandemic running in JAM|Player. The third-party skins and cover art belong to their authors and are not included.</sub>

A skinnable audio player for Linux in pure Rust – a **clean-room reimplementation** of the
feature set of AIMP, including support for original AIMP skins (ACS3/ACS4/ACS5), its own skin
format `.jamps`, and its own skin/theme editor.

License: [GPL-3.0-or-later](LICENSE).

> JAM|Player is an independent project and is not affiliated with AIMP or its developers.
> "AIMP" is mentioned only to describe compatibility.

Status: **Test version 0.14.1 (alpha).** Changes per version:
[CHANGELOG.md](CHANGELOG.md) (German) · Plan: [docs/PLAN.md](docs/PLAN.md) · Clean-room
rules: [docs/cleanroom/PROCESS.md](docs/cleanroom/PROCESS.md) · Build: [BUILD.md](BUILD.md) ·
Test checklists: [docs/pruefliste.md](docs/pruefliste.md). Most project documentation is
written in German.

## Features

- **Skins:** AIMP skins ACS5, ACS4 and ACS3 (ACS2 only roughly), including skin scripts. Only
  the project's own default skin **JAM Dark** (`.jamps`) is shipped. AIMP skins are **not**
  included; use skin files you already have.
- **Playback:** MP3, AAC, ALAC, FLAC, Ogg Vorbis, Opus, WAV/AIFF/CAF, WavPack, TTA, Monkey's
  Audio, Musepack, AC-3/E-AC-3, DTS, DSD, tracker modules, MIDI; equalizer, ReplayGain,
  crossfade; spectrum and level meters.
- **Playlists:** multiple playlists, undo/redo, disabled entries, smart playlists,
  M3U/M3U8/PLS/XSPF/CUE/`.aimppl4`.
- **Music library:** grouping, sortable and filterable column headers, ratings, cover art;
  also embedded in the main window (e.g. M5).
- **Internet:** internet radio (including HLS) with recording, Radio Browser, podcasts,
  scrobbling.
- **Tools:** converter with built-in encoders, synchronized lyrics, sleep timer and alarm,
  file info with tag editing.
- **Desktop:** MPRIS, tray icon, global shortcuts, scaling for high-resolution displays, X11
  and Wayland; plus a terminal and a line-based interface (`--tui`).
- **Skin editor** (`jam-skin-editor`): view, edit and create skins and save them as ACS5.

## Structure

```
apps/jamplayer         Player (binary)
apps/jam-skin-editor   Skin/theme editor (binary)
crates/jam-core        Types, event bus, configuration
crates/jam-audio       Decoders, pipeline, output
crates/jam-dsp         EQ, effects, ReplayGain, crossfade
crates/jam-tags        Tags & cover art
crates/jam-playlist    Playlists, playback order, queue, CUE, playlist formats
crates/jam-session     Playback session (player + playlists + navigation)
crates/jam-library     Music library
crates/jam-skin-format Skin container (clean room)
crates/jam-skin-engine Skin object model, providers, bindings, scripts
crates/jam-render      2D rendering, windows, input
crates/jam-net         Radio, recording, scrobbling, podcasts
crates/jam-tools       Converter, CD grabber, scheduler
crates/jam-plugin-api  Plugin interface
docs/spec              Specifications (spec team, clean room)
```

## Testing

Before each release the project owner checks the packages against the
[test checklists](docs/pruefliste.md) (German). Please mind the warning above: **only test
with a copy of your music collection.**

## Installation

Player and skin editor are separate packages; each works without the other.

- **.deb** (Debian 12, Ubuntu 22.04 and newer):
  `sudo apt install ./jamplayer_0.14.1-1_amd64.deb` (player). The package pulls in the fonts
  (`fonts-liberation`, `fonts-wine`, `fonts-dejavu-core`), the X11 libraries and ALSA;
  recommended are `ca-certificates` (HTTPS stations and services) and the encoders for the
  converter, suggested is `fluid-soundfont-gm` (SoundFont for MIDI). The skin editor:
  `sudo apt install ./jamplayer-skin-editor_0.14.1-1_amd64.deb`
  (menu entry "JAM|Player Skin-Editor"; `wl-clipboard`, `xclip` or `xsel` are recommended for
  the clipboard). Both can be installed together.
- **AppImage** (x86_64, glibc ≥ 2.35): `chmod +x JamPlayer-0.14.1-x86_64.AppImage`, then run
  it; the skin editor is `JamSkinEditor-0.14.1-x86_64.AppImage`. Fonts are included.
- Packages of test version 0.14.1 (plus `JAMDark-0.14.1.jamps`): `jamplayer_0.14.1-1_amd64.deb`,
  `jamplayer-skin-editor_0.14.1-1_amd64.deb`, `JamPlayer-0.14.1-x86_64.AppImage`,
  `JamSkinEditor-0.14.1-x86_64.AppImage` (checksums in `SHA256SUMS`). License notices of the
  bundled libraries: `/usr/share/doc/<package>/THIRD-PARTY`, or `usr/share/doc/` inside the
  AppImage.
- Build it yourself: `make dist` (packages in `dist/`; Rust 1.95 or newer), see
  [BUILD.md](BUILD.md).

## Usage

```
jamplayer --skin /path/to/skin.acs5 music/ list.m3u track.flac
jamplayer                       # last session, stopped at the saved track
jamplayer --tui music/          # terminal interface
jamplayer --help
jam-skin-editor skin.acs5       # skin editor (see below)
```

- **Inputs:** files, folders (recursive) and playlists replace the saved playlist; files and
  folders can also be dropped onto the window (appended).
- **Formats:** see [Features](#features) and `jamplayer --help`, section "Formate". MIDI needs
  a SoundFont (Settings → Playback).
- **Skin folders:** without `--skin` the last used skin applies, otherwise the first skin
  (`.acs5`/`.acs4`/`.acs3`) in `~/.config/jamplayer/skins` (`$XDG_CONFIG_HOME/jamplayer/skins`)
  and in the former folder `~/.local/share/jamplayer/skins` (`$XDG_DATA_HOME/jamplayer/skins`);
  with equal names `~/.config` wins. "Install skin" and `.aimppack` packages write to
  `~/.config/jamplayer/skins`. `--skin` takes a path or the name of a skin in these folders,
  with or without extension, case-insensitive (`jamplayer --skin MySkin`).
- **Session and data:** playlists, current track, position, volume and skin, the music
  library and podcast subscriptions are stored in an SQLite database
  `~/.config/jamplayer/jamplayer.db` (`$XDG_CONFIG_HOME/jamplayer`). Next to it are
  `settings.json`, `smart-playlists.json`, `scrobble-queue.json` and
  `scrobble-credentials.json`. Older data (`session.json`, `library/library.json`,
  `podcasts.json`) is imported once; the originals are kept as a backup. Before every database
  format change, and on exit at most once a day, a backup `jamplayer.db.bak` is written. If the
  database is damaged at startup it is moved aside as `jamplayer.db.defekt-<time>` and restored
  from the backup. Downloaded podcast episodes and caches stay in `~/.local/share/jamplayer`
  and `~/.cache`. `--session FILE` selects another database (`.db`) or a JSON session
  (`.json`); `--no-session` disables the session.
- **Playlist:** click selects, Shift+click a range, Ctrl+click adds single entries; clicking a
  group header selects the group, its button collapses it. Double-click or Enter plays; ↑/↓
  (with Shift: range), Home, End, Page ↑/↓, Ctrl+A, Del removes the selection. Entries can be
  reordered by dragging. Missing files are shown dimmed as "< nicht gefunden >" and skipped.
- **Menus:** right-click in the playlist opens the context menu (play, add files/folders, open
  folder, remove selected/duplicates/missing, sort). A menu button of the skin opens the main
  menu (about, open files/folder, skins with switching at runtime, always on top, quit) or the
  list of playlists. Keyboard: arrows, Enter, Escape. File dialogs use the XDG Desktop Portal,
  otherwise `zenity` or `kdialog`.
- **Shortcuts** (focused window): Space play/pause, Ctrl+→/← next/previous track, →/← seek
  5 s, +/− volume, Ins add files, Ctrl+Ins add folder, Alt+O open folder, F4 file info, Ctrl+F
  quick search, Ctrl+P settings, Del remove, Enter play, Ctrl+N new playlist, F2 rename
  playlist, Ctrl+W delete playlist. They can be reassigned in the settings dialog.
- **Playlist management:** right-click a tab or the playlist list: new, rename, delete, export
  (M3U8, M3U, XSPF, PLS), import (also `.aimppl4`; paths `Z:\…` become `/…`). Tabs can be
  reordered by dragging; playlist files dropped on the tab bar open as new playlists.
- **Converter:** select tracks in the playlist or library, right-click → "Konvertieren …".
  WAV, AIFF, FLAC, WavPack, Monkey's Audio, Ogg Vorbis, MP3 or Opus, target folder with a
  template (`%Artist%/%Album%/%TrackNumber% - %Title%`), tags and cover art are kept. WAV,
  AIFF, FLAC and WavPack are written by JAM|Player itself; external programs (`flac`,
  `wavpack`, `vorbis-tools`, `lame`, `opus-tools`, `mac`) are optional or needed for the other
  formats.
- **Synchronized lyrics:** lyrics with LRC timestamps in the tag, as a `.lrc` file next to the
  audio file, or as ID3 `SYLT` scroll along in the info box and file info.
- **Sleep timer and alarm:** main menu. Stop (optionally fading out), quit, suspend or shut
  down after N minutes, at a time, at the end of the track or playlist; the alarm starts a
  playlist or file at a time on chosen weekdays with rising volume.
- **Settings:** main menu or Ctrl+P: playback (output device, ReplayGain, crossfade, gap,
  volume step), interface (skin, language German/English, quick info, always on top, close to
  tray, scaling), shortcuts, about. Stored in `~/.config/jamplayer/settings.json`.
- **Language:** German or English; without a choice in the dialog taken from `LANG`
  (`LANG=en_US.UTF-8 jamplayer` = English).
- **Equalizer window:** opened by the skin's equalizer button or the main menu; bands ±15 dB,
  preamp and balance take effect immediately; presets via the skin's preset button or the main
  menu.
- **Windows:** dragging at the window edge resizes (if the skin allows it), elsewhere moves the
  window. The embedded playlist can be undocked by dragging or via the main menu. Windows snap
  to each other and to the screen edge within 8 px (X11). Positions, sizes and docking state
  are saved in the session. To dock the undocked playlist again, Ctrl+drag it by its title bar
  and drop it onto the main window (also under Wayland), or use the main menu. Under Wayland
  undocking works only via the menu.
- **Volume control:** Settings › Playback › "Lautstärkeregler" chooses the volume curve: logarithmic (default), linear or loudness-compensated.
- **Bookmarks** show their type (file, podcast, radio) and can be removed via the main menu ("Lesezeichen entfernen") or with Del in the library tab "Lesezeichen".
- **Without an audio device** the window still opens; playback then runs silently.
- **Desktop (MPRIS):** media keys, the panel's media controls and `playerctl` work; name
  `jamplayer`.
- **Tray icon:** tooltip with the current track and a menu (play/pause, stop, next, previous,
  show/hide windows, quit); middle click play/pause, mouse wheel volume.
- **Single instance:** if JAM|Player is already running, `jamplayer track.flac` appends to the
  running instance's playlist and exits; `jamplayer --new-instance …` starts another window.
- Self-test under Xvfb: `make smoke`; MPRIS, single instance and tray: `make test-desktop`.
  Details: [BUILD.md](BUILD.md).

## Skin editor

Start: `jam-skin-editor [FILE]` (package `jamplayer-skin-editor`, menu entry "JAM|Player
Skin-Editor") or `JamSkinEditor-0.14.1-x86_64.AppImage [FILE]`; `--help`, `--version`. Opens
ACS5, ACS4 and ACS3 variant B (older formats are saved as new `.acs5`), also via Ctrl+O or
drag and drop. Window: structure or resources on the left (F4 switches), preview in the middle,
inspector on the right. German/English according to `LANG`. `--scale auto|PERCENT` sets the UI scale; without it the player's `ui_scale` setting applies.

| Area      | Keys                                                                                                                                                                              |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| File      | Ctrl+N new skin, Ctrl+O open, Ctrl+S save (ACS5), Ctrl+Shift+S save as, Ctrl+Q quit                                                                                               |
| Undo      | Ctrl+Z, Ctrl+Y or Ctrl+Shift+Z (unlimited)                                                                                                                                        |
| List      | typing filters, ↑/↓, Page ↑/↓, Home/End select, ←/→ collapse/expand, Tab to the inspector                                                                                         |
| Elements  | Ins add, Del delete, F2 rename, Ctrl+D duplicate, Alt+arrows move, Ctrl+C/X/V copy/cut/paste (also between windows and skins), Ctrl+Shift+N new form                              |
| Inspector | Enter/F2 opens the value editor, Del resets to the default                                                                                                                        |
| Preview   | click selects, drag moves, handles resize, arrows 1 px (Shift 10 px), Ctrl+click or rubber band selects several, Ctrl+G grid, menu "Anordnen" (align, distribute), Escape cancels |
| Resources | Ctrl+I import, Ctrl+E export (Ctrl+Shift+E all), menu "Ressourcen"                                                                                                                |
| Texture   | Enter/Ctrl+T opens, Ctrl+Plus/Minus or Ctrl+wheel zooms, Ctrl+P plays frames, Escape closes                                                                                       |
| Script    | Enter/Ctrl+T opens, Ctrl+F find, Ctrl+G go to error, Tab/Shift+Tab indent, Ctrl+H create handler, Escape closes                                                                   |

## Known limitations

- **Alpha:** expect bugs; see the warning at the top and the known limits in
  [CHANGELOG.md](CHANGELOG.md).
- `VisualDisplay`: only the built-in visualization, no full-screen visualizations.
- Marquee text: movement only approximated.
- Wayland: windows cannot be hidden (they are minimized), positions can neither be read nor
  set; no undocking by dragging, no snapping.
- AIMP2 skins (ACS2, ACS3 variant A) only roughly; they cannot be opened in the skin editor.
- No WMA. WavPack, TTA, APE, Musepack SV7 and AC-3/DTS files are read into memory completely
  when opened. DSD over DoP only if the output device already runs at the DoP rate.
- Scrobbling (Last.fm/Libre.fm) and podcasts have only been tested against local mock
  services and feeds.

## Tested skins

Spec team checklist (image comparison with the original in the reference environment; share of
differing pixels). The skins belong to their authors and are not included.

| State                 | Skin                                        | Difference |
| --------------------- | ------------------------------------------- | ---------- |
| stopped with playlist | Pandemic                                    | 0.17 %     |
|                       | Bliss 4K                                    | 1.6 %      |
|                       | Fantasy                                     | 1.2 %      |
|                       | WMP8                                        | 4.4 %      |
| idle image            | Obsidian AIO, EuphoriaLux, WMP8, WMP12BetaX | 0 %        |
|                       | GPM, WMP11, Pandemic                        | < 0.01 %   |
|                       | Fantasy, WMP11Beta                          | < 0.04 %   |
|                       | WMP9                                        | 0.12 %     |
|                       | Bliss                                       | 0.25 %     |
|                       | M5                                          | 0.55 %     |
