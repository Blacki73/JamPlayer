# JamPlayer – Umsetzungsplan

Stand: 2026-12-11 · Referenzversion: AIMP 5.40 (Windows; unter Linux offiziell nur über Wine)

## 1. Ziel

Eine Cleanroom-Neuimplementierung von AIMP in Rust, zunächst nur für Linux:

1. alle Funktionen des Originals (Liste: `docs/FEATURES.md`),
2. originale Skins (ACS5, ACS4, ACS3) unverändert nutzbar,
3. alle gängigen Audioformate,
4. ein eigener Skin-/Theme-Editor, ebenfalls in Rust.

**Was „100 % kompatibel“ hier konkret heißt (Abnahmekriterium):** Ein Skin gilt als kompatibel, wenn
er ohne Fehler lädt, alle Elemente funktionieren und der Screenshot-Vergleich mit AIMP unter Wine
(gleiche DPI, gleicher Zustand) unter einer festgelegten Pixel-Toleranz liegt. Gemessen wird über
eine Testsuite aus Katalog-Skins (lokal, nicht im Repo). Pixelgenaue Gleichheit bei Schrift-Rendering
und Blur ist nicht erreichbar, weil Windows-GDI/DirectWrite anders rendert. Diese Abweichungen werden
als Toleranz dokumentiert.

## 2. Informationslage (öffentliche Quellen)

Fest steht:
- Skin-Container ACS5 (ab AIMP 5): jede Ressource ist einzeln komprimiert, nicht „solid“. Texturen
  werden erst beim ersten Zugriff entpackt. Einfarbige Texturen werden als Farbwert gespeichert.
  Skripte und Binding-Ausdrücke liegen **vorkompiliert** im Container.
  Quelle: aimp.ru/blogs/?p=1025
- Ältere Container (ACS4 und früher) sind solid komprimiert. AIMP 5 packt sie beim ersten Laden in
  ACS5 um. Zum Skin gehört eine Einstellung für die Kompatibilitätsversion der Skin-Engine.
- Skin-Engine: Elementklassen mit Präfix `TASE…` (z. B. Playlist, Rating, TextDisplay(Ex),
  StateDisplay, SeekBar mit Waveform, PageSelector, LayoutDockSite, Animator, CoverArtDisplay),
  Datenprovider `prv…` mit „Access Points“, ein Ressourcen-Repository für Bilder und Farben
  (Referenz über ID, auch zur Laufzeit per Skript berechnet), Ereignisse wie OnClick und
  OnHyperlinkClick, Hi-DPI-Varianten (96/120/144/192 DPI), Masken, Stack-Blur, Animationen.
- Funktionsumfang laut aimp.ru/?do=features: siehe `docs/FEATURES.md`.

Nicht öffentlich und deshalb Aufgabe des Spec-Teams (`docs/spec/`):
- Binärlayout von ACS3/4/5 (Header, Index, Kompressionsverfahren)
- Grammatik der Binding-Ausdrücke, Skriptsprache, Bytecode-Format der kompilierten Skripte
- vollständige Liste der Elementklassen, Eigenschaften, Provider und Access Points
  (die Hilfe des offiziellen Skin-Editors dokumentiert sie und ist als öffentliche Quelle zulässig)
- Format der nativen Playlist (AIMPPL4) und der Konfigurationsdateien

Die Engine muss außerdem **unkompilierte** Skripte und Ausdrücke (ACS3/ACS4) und **kompilierte**
(ACS5) ausführen können. Es braucht also Parser *und* Bytecode-Lader.

## 3. Architektur

```
apps/jamplayer ─┬─ jam-skin-engine ── jam-skin-format
                ├─ jam-render (Fenster, 2D, Eingabe)
                ├─ jam-audio ── jam-dsp
                ├─ jam-session ── jam-audio, jam-playlist (Wiedergabesitzung)
                ├─ jam-playlist ── jam-tags
                ├─ jam-library
                ├─ jam-net, jam-tools, jam-plugin-api
                └─ jam-core (Typen, Ereignisbus, Konfiguration)
apps/jam-skin-editor ── jam-skin-format, jam-skin-engine, jam-render
```

- **Threads:** Audio-Thread (echtzeitfähig, ohne Allokation und ohne Locks) ↔ Ringpuffer ↔
  Decoder-Thread; UI-Thread mit Skin-Engine; Hintergrund-Worker für Bibliothek, Tags und Netz.
  Kommunikation über einen typisierten Ereignisbus in `jam-core`.
- **Skin-Engine = Datenbindungsmodell:** Provider stellen Werte bereit (Titel, Position,
  EQ-Bänder …). Elemente binden sich über Ausdrücke daran. Skripte reagieren auf Ereignisse.
  Der Player-Kern kennt keine Skins, nur Provider. Darum lässt sich die Engine isoliert testen.
- **Rendering:** CPU-Rasterisierung (ARGB/PARGB) für exakte Kontrolle über Blending, Masken und
  9-Slice/Kachelung. GPU-Pfad optional, erst später.

### Geplante Abhängigkeiten (reines Rust bevorzugt)

| Bereich | Kandidat | Anmerkung |
|---|---|---|
| Dekodierung | `symphonia` 0.6 (MPL-2.0) | im Einsatz: MP1/2/3, AAC-**LC**, ALAC, FLAC, Vorbis, PCM/ADPCM; Container WAV, AIFF, CAF, MP4, MKV/WebM, Ogg. **Fehlt:** HE-AAC/AAC+ (wichtig für Radio, Phase 11), Opus, alle übrigen Formate aus Phase 9 |
| Opus | Rust-Opus-Decoder [UNBESTÄTIGT: Reifegrad prüfen] | sonst Eigenimplementierung nach RFC 6716 |
| APE, WV, MPC, TTA, TAK, OFR, WMA, DSD, AC3/DTS | Eigenimplementierung pro Format (öffentliche Spezifikationen bzw. offene Referenzimplementierungen) | größter Aufwand, Phase 9 |
| Tracker-Module | Eigenimplementierung [MO3: Format prüfen] | Phase 9 |
| MIDI | Rust-Synthesizer mit SoundFont (z. B. `rustysynth`) | |
| Resampling | `rubato` 5 (MIT/Apache) | im Einsatz: synchroner FFT-Resampler, Latenz ausgeglichen, exakte Ausgabelänge |
| Ringpuffer | `rtrb` (MIT/Apache) | lock-frei, Echtzeit-tauglich |
| FFT (Visualisierung, Waveform) | `rustfft` | |
| Tags | `lofty` | |
| Ausgabe | `cpal` 0.18 (Apache-2.0), Host ALSA → **C-Bibliothek libasound** (keine brauchbare Rust-Alternative). cpal hat optionale Hosts `pipewire`/`pulseaudio`, die werden in Phase 2 geprüft | **Hinweis:** `cpal` und die `alsa`-Crate binden die C-Bibliothek libasound. „Reines Rust“ heißt hier: unser Code ist Rust, Systemschnittstellen laufen über FFI. Optional später ein reiner ALSA-ioctl-Pfad. |
| Fenster/Eingabe | `winit` + `softbuffer` | X11 und Wayland; geformte und transparente Fenster prüfen (R4) |
| 2D | `tiny-skia` + eigene Blend-, Masken- und Blur-Routinen | |
| Text | `ttf-parser` 0.25 (MIT OR Apache-2.0, ohne Standard-Features außer `std`) + `ab_glyph_rasterizer` 0.1 (Apache-2.0) | im Einsatz in `jam-skin-engine` (Phase 5 Schritt 3, `skin-text.md`): Tabellen (`name`, `OS/2`, `head`, `gasp`) und Konturen lesen, Abdeckung rastern; reines Rust, keine weiteren Abhängigkeiten. Eingebettete Bitmaps (`EBLC`/`EBDT`, `skin-text.md` §6 v0.5) mit eigenem kleinem Leser (`sbit.rs`), weil `ttf-parser` keinen Strike-Vorschub liefert und nur den nächstliegenden Strike wählt. Gehintete Vorschübe für das Textmaß (`skin-text.md` §5.1 v0.8): `skrifa` 0.44 (MIT OR Apache-2.0, ohne Standard-Features außer `std`; zieht `read-fonts`, `font-types`, `bytemuck`(+`_derive`), `once_cell` nach, alle MIT/Apache/Zlib) als reiner Rust-Hinter (`hint.rs`, Engine-Wahl wie FreeType: TrueType-Interpreter, bei Schriften ohne Instruktionen Autohinter); eigener Interpreter wäre unverhältnismäßig, `ttf-parser` hintet nicht. Schriftsuche ohne fontconfig (Schriftverzeichnisse selbst durchsucht). Mehrzeiliger Satz/Bidi später ggf. `cosmic-text`/`swash` |
| Bilder | `png` 0.17 (MIT OR Apache-2.0), später ggf. `image` | `png` im Einsatz in `jam-render` (PNG-Ausgabe, Bildvergleich, Phase 5 Schritt 1) |
| Kompression im Skin-Container | je nach Spec (`flate2`/`miniz_oxide`, `lzma-rs`, `zstd`-Rust …) | |
| Datenbank (Bibliothek) | `redb` | statt SQLite, reines Rust |
| HTTP/Streams | `ureq` oder `reqwest` + `rustls` | |
| D-Bus (MPRIS, globale Hotkeys) | `zbus` | |

## 4. Phasen

Jede Phase endet mit grünem `make ci`, aktualisiertem `docs/FEATURES.md` und Protokolleintrag.

| # | Phase | Ergebnis / Abnahme |
|---|---|---|
| **0** | **Fundament** *(erledigt: Gerüst)* | Workspace, Makefile, Containerfile, Cleanroom-Prozess, Doku. Lizenz GPL-3.0-or-later. Release-Pakete .deb und AppImage (`make dist`, Release-Workflow). Noch offen: CI-Pipeline für Pull Requests |
| **1** | **Audio-Kern** *(Branch `phase-1-audio`: Kern fertig, Echtzeittest auf Hardware offen)* | `jam-audio`: Decoder-Abstraktion, symphonia-Formate, Float-Pipeline, Resampler, ALSA- und PipeWire-Ausgabe, Seek, Gapless. Abnahme: CLI spielt alle symphonia-Formate gapless ab, Bit-Vergleichstests gegen Referenz-WAVs |
| **2** | **DSP** *(Branch `phase-2-dsp`: EQ, Effekte, ReplayGain, Übergänge, Tempo/Tonhöhe, Kanalzuordnung fertig; zurückgestellt bis Hardwaretest: bit-perfect/64 Bit, native PipeWire)* | 20-Band-EQ (Biquad-Kette) mit Presets, alle 10 Effekte, ReplayGain/Peak-Normalisierung, Fades und Crossfade, Stilleentferner, Kanal-Remapping. Abnahme: Frequenzgang- und Golden-File-Tests |
| **3** | **Playlist & Kern-App** *(Branch `phase-3-playlist`: fertig bis auf Gruppierung/Anzeigevorlagen und AIMPPL – beide brauchen Specs)* | Playlists, Queue, Lesezeichen, Suche, Gruppierung, CUE, M3U/PLS/XSPF, Wiedergabemodi; Player-Zustandsmaschine; vorläufige Debug-Oberfläche ohne Skin |
| **4** | **Skin-Container** *(braucht Specs)* | `jam-skin-format`: ACS5-Leser (Lazy-Dekompression, mmap), ACS3/ACS4-Leser, ACS5-Schreiber. Abnahme: alle lokalen Katalog-Skins öffnen, Round-Trip ACS5 → ACS5 bitgleich auf Inhaltsebene |
| **5** | **Skin-Engine & Rendering** | Objektmodell aller Elementklassen, Ressourcen-Repository, DPI-Varianten, Provider und Access Points, Ausdrucks-Parser und Bytecode-VM, Skript-Interpreter, Animationen, Masken, Blur, Visualisierungen. Abnahme: Screenshot-Vergleichssuite (siehe Abschnitt 1) für die drei mitgelieferten Skin-Typen von AIMP und 20 Katalog-Skins |
| **6** | **Desktop-Integration** | Andocken, Transformer- und Mini-Modi, Tray, Kontextmenüs, lokale und globale Hotkeys, MPRIS, Drag & Drop, Mehrsprachigkeit (Sprachdateien), Mehrbenutzermodus, Einstellungsdialoge (als eigene Skin-Elemente) |
| **7** | **Musikbibliothek** | Indexierung, Dateisystem-Überwachung, Statistik, Bewertungen, Auto-Bewertung, Smart-Playlists |
| **8** | **Werkzeuge** | Tag-Editor (alle Funktionen), Konverter (3 Modi, multithreaded, externe Encoder), CD-Grabber, Scheduler und Wecker (Aufwecken über RTC/systemd) |
| **9** | **Formatabdeckung** | restliche Decoder: APE, WV, MPC, TTA, TAK, OFR, WMA, DSD, AC3/DTS, Tracker, MIDI. Encoder für den Konverter |
| **10** | **Plugins** | stabile Plugin-API (`jam-plugin-api`, C-ABI-Schicht für dynamische Bibliotheken), DSP-Kette, LV2/VST3-Host |
| **11** | **Netz** | Internetradio (ICY-Metadaten, HLS/DASH), Stream-Aufnahme, Scrobbling (Last.fm, Libre.fm, ListenBrainz), Podcasts, WebDAV und weitere Cloud-Quellen |
| **12** | **Skin-/Theme-Editor** | Strukturansicht mit Filter, Objektinspektor (Eigenschaften und Ereignisse), Ressourcen-Repository mit Abhängigkeitssuche, Textur-Editor (Skalierung, DPI-Import/-Export), Skript-Editor, Live-Vorschau mit der echten Engine, Kopieren/Klonen mit Link-Korrektur, Export nach ACS5, **Undo** (fehlt im Original) |
| **13** | **Härtung & Release** | Fuzzing der Container- und Formatparser (`cargo-fuzz`), Performance (Speicherbedarf großer 4K-Skins), Paketierung: .deb und AppImage gibt es schon seit Phase 0 (`make dist`). Hier kommen Flatpak, arm64 und automatische Updates per zsync dazu |

**Parallelisierung:** Das Spec-Team arbeitet ab sofort an den Specs für Phase 4/5. Das ist der
kritische Pfad. Die Phasen 1–3 brauchen keine AIMP-Specs und laufen parallel dazu.

### Nächste konkrete Schritte
1. Offene Entscheidungen klären (Abschnitt 6).
2. CI einrichten (GitHub Actions → `make container-ci`).
3. Spec-Team: Referenzumgebung (AIMP 5.40 unter Wine, festgelegtes Wine-Prefix, DPI-Profile),
   eigene Test-Skins mit dem offiziellen Skin-Editor, Analyse von `skin-container-acs5.md`.
4. Implementierung: Phase 1 beginnen (`jam-core`-Typen: `SampleFormat`, `TrackInfo`, Ereignisbus;
   `jam-audio`: Decoder-Trait, symphonia-Backend, ALSA-Ausgabe; Systempaket `libasound2-dev`
   ins Containerfile aufnehmen).

## 5. Risiken

| ID | Risiko | Gegenmaßnahme |
|---|---|---|
| R1 | EULA von AIMP bzw. Skin-Editor kann Reverse Engineering der *Programme* untersagen | Entschieden (2026-12-11): alle öffentlich verfügbaren Informationen sind zulässig (Doku, Skin-Editor-Hilfe, Foren, Analyse von Skin-/Playlist-*Dateien* als Daten). Programmcode von AIMP wird weiterhin nicht disassembliert oder dekompiliert. |
| R2 | Bytecode-Format der kompilierten Skripte ist komplex oder ändert sich zwischen AIMP-Versionen | Specs pro Engine-Version führen. Fallback: unkompilierte Quellen aus ACS3/ACS4 |
| R3 | Pixelgenaues Text-Rendering wie unter Windows nicht erreichbar | Toleranz im Screenshot-Vergleich, Font-Fallback-Tabelle |
| R4 | Wayland erlaubt keine frei positionierten bzw. angedockten Fenster und keine globalen Hotkeys | X11/XWayland als Primärziel für Andock-Skins; Wayland über Portals; Einschränkungen dokumentieren |
| R5 | Proprietäre und seltene Codecs (WMA Pro, TAK, OFR, MO3) haben keine offene Spezifikation | Priorisierung nach Verbreitung; Cleanroom-Specs nur aus öffentlichen Quellen |
| R6 | Unklares Urheberrecht an Katalog-Skins | Nie ins Repo einchecken, nur lokale Tests |
| R8 | Paketabhängigkeiten auf C-Bibliotheken unterscheiden sich je nach Distribution (z. B. `libasound2` auf Debian 12 und Ubuntu 22.04, `libasound2t64` auf Ubuntu 24.04) | Sobald die erste C-Bibliothek dazukommt: alternative Abhängigkeiten (`libasound2 \| libasound2t64`) in `build-deb.sh` eintragen und das AppImage auf Debian 12, Ubuntu 22.04/24.04 und Mint testen |
| R7 | Umfang: das Projekt umfasst viele Personenjahre | Strikte Phasen; nach Phase 5 ein nutzbares Produkt (Player + Skins) |

## 6. Entscheidungen

Getroffen am 2026-12-11 durch den Projektinhaber:

| Thema | Entscheidung | Folge |
|---|---|---|
| Lizenz | GPL-3.0 (im Projekt als `GPL-3.0-or-later` eingetragen) | Alle Abhängigkeiten müssen GPL-3-kompatibel sein (MIT, Apache-2.0, BSD, MPL-2.0, LGPL, GPL-3). Prüfung per `cargo-deny`, sobald es Abhängigkeiten gibt. |
| Name | JamPlayer | – |
| Quellen | Alle öffentlich verfügbaren Informationen | Skin-Editor-Hilfe, Foren, Blog und SDK-*Dokumentation* sind Spec-Quellen. Keine Disassemblierung von AIMP-Binärdateien (Cleanroom). |
| Skin-Dateien | Analyse als Daten erlaubt, auch der kompilierten Skripte und Ausdrücke in ACS5 | Spec-Team darf Bytecode-Format aus Skin-Dateien ableiten (Phase 4/5, Risiko R2 entschärft). AIMP-Programmdateien bleiben tabu. |
| Native Bibliotheken | Erlaubt, wenn keine brauchbare Rust-Alternative existiert | Jede C-Abhängigkeit wird mit Begründung in §3 eingetragen. Erste Fälle: libasound (ALSA), libpipewire. |
| Plugins | Vorerst nur native Linux-Plugins | Phase 10: Rust-/C-ABI-Plugins (`.so`) sowie LV2/VST3 (Linux). Keine Windows-DLLs, keine Wine-Brücke. |
