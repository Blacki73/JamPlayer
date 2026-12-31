# JAM|Player – Umsetzungsplan

Stand: 2026-12-18 (Meilenstein Testversion ergänzt) · Referenzversion: AIMP 5.40 (Windows; unter Linux offiziell nur über Wine)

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
                ├─ jam-desktop (MPRIS, eine Instanz, Infobereich, globale Kürzel; zbus)
                ├─ jam-render (Fenster, 2D, Eingabe)
                ├─ jam-audio ── jam-dsp
                ├─ jam-session ── jam-audio, jam-playlist (Wiedergabesitzung)
                ├─ jam-playlist ── jam-tags
                ├─ jam-library
                ├─ jam-convert ── jam-audio, jam-tags (Konverter, externe Encoder)
                ├─ jam-net, jam-tools, jam-plugin-api
                └─ jam-core (Typen, Ereignisbus, Konfiguration)
apps/jam-skin-editor ── jam-skin-format, jam-skin-engine, jam-render, jam-desktop, jam-ui
jam-ui (gemeinsame Zeichenhilfen der Dialoge: Palette, Text, Knöpfe; seit Z2, auch vom Player genutzt)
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
| Dekodierung | `symphonia` 0.6 (MPL-2.0) | im Einsatz: MP1/2/3, AAC-**LC**, ALAC, FLAC, Vorbis, PCM/ADPCM; Container WAV, AIFF, CAF, MP4, MKV/WebM, Ogg. **Fehlt:** HE-AAC/AAC+ (wichtig für Radio, Phase 11); Opus, Musepack, AC-3/DTS seit F3 (siehe unten), übrige Formate aus Phase 9 |
| Opus (F3/F4) | `symphonia-opus` =0.1.3 (MPL-2.0, `forbid(unsafe_code)`, nutzt das vorhandene `symphonia-core`), Cargo-Feature `opus`, **seit F4 Vorgabe an** (Entscheidung 386) | In `jam-audio/src/decoder.rs` (Pre-Skip, Endkürzung, Kanalordnung, 240 ms Vorlauf beim Spulen); 135 dB gegen `opusdec --float`. Lizenzhinweis `THIRD-PARTY` und MPL-Text in den Paketen (`packaging/common/licenses/`, Rückfrage 398) |
| Musepack, AC-3/E-AC-3, DTS (F3) | `musepack-rs` =0.2.0 (BSD-3, SV8, keine Abhängigkeiten), `oxideav-ac3` =0.0.13 und `oxideav-dts` =0.0.4 (MIT, ziehen nur das schon vorhandene `oxideav-core`); alle reines Rust, genau gepinnt | **Seit F3 (Rückfragen 383–390)** in `jam-audio/src/lossy.rs`: Musepack gestreamt (eigener Thread), AC-3/DTS-Rohströme ganz im Speicher mit Rahmenindex, als Spur in MKA/MP4 über symphonia zerlegt; Rahmenköpfe und DTS-in-WAV-Erkennung in `jam-tags/src/elementary.rs`. Grenzen: DTS-HD (Musepack SV7 seit H5, Zeile unten). Abgesichert durch Vergleichstests gegen `mpcdec`/`ffmpeg` in `make test-formats` |
| WavPack, TTA, Monkey's Audio (F2) | `oxideav-wavpack` =0.0.6 (MIT; zieht `oxideav-core` 0.1 (MIT) mit `bytemuck`, `serde_json`, `thiserror`), `oxideav-tta` =0.0.5 und `oxideav-ape` =0.0.6 (MIT, ohne Standard-Features, keine Abhängigkeiten); alle `forbid(unsafe_code)`, genau gepinnt (0.0.x) | **Seit F2 (Rückfragen 376–382)** in `jam-audio/src/lossless.rs` neben symphonia: Erkennung über die Kennung, ganze Datei im Speicher, Dekodieren je Block/Rahmen, sample-genaues Spulen; WavPack mit `.wvc`. Grenzen: TTA 8 Bit (seit F6c eigen), APE mit Gleitkomma (`MACF`, seit H5 eigene Rückwandlung der Wörter, Rückfrage 446). Junge Crates eines einzelnen Betreuers – abgesichert durch Bit-Vergleichstests in `make test-formats` (Encoder `wavpack`, `ttaenc`, `mac` im Containerfile). APEv2 für `.tta` über `jam-tags/src/apefile.rs` (Schlüssel über `lofty`). MSRV dadurch 1.95 |
| DSD (F4) | Eigenimplementierung nach den öffentlichen Beschreibungen (DSF 1.01, DSDIFF 1.5), keine Abhängigkeit | **Seit F4 (Rückfragen 391–393):** Köpfe/Tags `jam-tags/src/dsd.rs`, Wandlung `jam-audio/src/dsd.rs` (Kaiser-FIR mit Bytetabellen, Dezimation auf 88,2/176,4 kHz, −6-dB-Konvention). DST und DoP offen |
| Tracker-Module (F4) | `xmrsplayer` =0.15.0 mit `xmrs` =0.15.2 (MIT, `forbid(unsafe_code)`; zieht `serde`, `oplon` (MIT, OPL2 für S3M-AdLib)) | **Seit F4 (Rückfrage 394):** MOD/S3M/XM/IT, Spieler im eigenen Thread (`jam-audio/src/tracker.rs`), Info und Dauer aus der Zeitleiste (`jam-tags/src/tracker.rs`). [MO3, 15-Sample-MOD: nicht erkannt] |
| MIDI (F4) | `rustysynth` =1.3.8 (MIT, keine Abhängigkeiten; zwei `unsafe`-Blöcke beim Lesen der Sampledaten) | **Seit F4 (Rückfragen 395/396):** eigener SMF-Leser/Sequenzer (`jam-tags/src/midi.rs`, `jam-audio/src/midi.rs`), SoundFont aus den Einstellungen, keine mitgeliefert |
| Konverter-Encoder (F5) | `flac-codec` =1.3.3 (MIT/Apache-2.0, `forbid(unsafe_code)`; zieht `bitstream-io`, `md5`, `arrayvec`, `no_std_io2`, alle MIT/Apache), WavPack-Encoder aus `oxideav-wavpack` =0.0.6 (schon Dekoder), WAV/AIFF eigen | **Seit F5 (Rückfrage 399):** `jam-convert/src/{flac,wavpack,aiff,wav,pcm}.rs`, eingebaut zuerst, extern wählbar. Opus/MP3/Vorbis/AAC weiter extern (`opus-rs` zu viel `unsafe`; `oxideav-opus`/`-mp3`/`-vorbis`/`-aac` jung, später messen; Rückfragen 400–403) |
| TAK, OFR, WMA | Eigenimplementierung pro Format (öffentliche Spezifikationen bzw. offene Referenzimplementierungen) | größter Aufwand, Phase 9; WMA später (Entscheidung 387) |
| Resampling | `rubato` 5 (MIT/Apache) | im Einsatz: synchroner FFT-Resampler, Latenz ausgeglichen, exakte Ausgabelänge |
| Ringpuffer | `rtrb` (MIT/Apache) | lock-frei, Echtzeit-tauglich |
| FFT (Visualisierung, Waveform) | `rustfft` (geplant) | seit 0.3-U4 eigene kleine Radix-2-FFT (2048 Punkte, `jam-skin-engine/src/visual.rs`, ohne Abhängigkeit); `rustfft` erst, falls Vollbild-Visualisierungen mehr brauchen |
| Tags | `lofty` 0.26 (MIT OR Apache-2.0) | seit 0.4-V2 in `jam-tags` (`fileinfo.rs`): Dateiinfo lesen (Tags, technische Daten, Cover, ReplayGain) und Tags schreiben (Haupttag des Formats, bei WAV zusätzlich RIFF-INFO); reines Rust, zieht u. a. `byteorder`, `flate2`, `ogg_pager`, `data-encoding` nach. Dazu `chrono` 0.4 (MIT OR Apache-2.0, ohne Standard-Features, `clock`; zieht `iana-time-zone` nach) für die Ortszeit in „Geändert“; seit 0.6-X3 auch direkt in `jamplayer` (Ortszeit für Schlaftimer und Wecker), seit 0.7-Y3 in `jam-net` (Datum im Namen einer Stream-Aufnahme ohne Aufteilen; `jam-net` nutzt dafür außerdem `jam-convert` und `jam-tags`). Bild des Covers: PNG über `png` (schon da), JPEG über `jpeg-decoder` 0.3 (MIT OR Apache-2.0, reines Rust, ohne Standard-Features) in `jamplayer`, seit Z3 auch in `jam-skin-editor` (Import von JPEG-Bildern). Zwischenablage ohne Abhängigkeit über `wl-copy`/`wl-paste`, `xclip`, `xsel` (`jam_desktop::clipboard`). Davor seit Testversion T2: Standard-Tags über symphonia (`jam-audio`), RIFF-INFO in WAV mit eigenem kleinem Leser in `jam-tags` (`riff.rs`, ohne Abhängigkeiten), weil symphonia `LIST INFO` hinter den Audiodaten nicht liest |
| Ausgabe | `cpal` 0.18 (Apache-2.0), Host ALSA → **C-Bibliothek libasound** (keine brauchbare Rust-Alternative). cpal hat optionale Hosts `pipewire`/`pulseaudio`, die werden in Phase 2 geprüft | **Hinweis:** `cpal` und die `alsa`-Crate binden die C-Bibliothek libasound. „Reines Rust“ heißt hier: unser Code ist Rust, Systemschnittstellen laufen über FFI. Optional später ein reiner ALSA-ioctl-Pfad. Seit 0.3-U4 direkte Abhängigkeit `alsa` 0.11 (MIT/Apache-2.0, ohnehin über cpal im Baum) in `jam-audio`: thread-lokaler Fehler-Handler (`Output::local_error_handler`, sicheres API), damit libasound ohne Soundkarte nicht selbst auf stderr schreibt (BUG-015) |
| Musepack SV7, DST (H5) | `oxideav-musepack` =0.0.5 (MIT, `forbid(unsafe_code)`, zieht nur das vorhandene `oxideav-core`), `dsd-dst` =0.1.0 (MIT OR Apache-2.0, `forbid(unsafe_code)`, keine Abhängigkeiten); genau gepinnt (junge Crates) | **Seit H5 (Rückfragen 445, 448):** SV7 in `jam-audio/src/mpc7.rs` (Kopf, Bitleser, Rahmen-Dekodierung aus der Crate, eigene Synthese mit vorab berechneter Matrix, Spulen über Bitstrom-Vorlauf), DST in `jam-audio/src/dsd.rs` (Rahmen einzeln, zwischengespeichert). Abgesichert durch Vergleich gegen `mpcdec` bzw. `ffmpeg` und gegen unkomprimierte Dateien mit denselben Bits |
| Fenster/Eingabe | `winit` **=0.31.0-beta.5** (Apache-2.0; bis 0.4/V5 `winit` 0.30) + `softbuffer` 0.4 (MIT OR Apache-2.0), ohne Standard-Features: `x11`, `wayland`, `wayland-dlopen` bzw. `x11`, `x11-dlopen`, `wayland`, `wayland-dlopen` | im Einsatz seit Testversion T1 (`jam-render`, Feature `window`). **Seit V6 (Rückfrage 217):** winit 0.31 (Vorabversion, genau gepinnt; zieht `winit-core`/`winit-x11`/`winit-wayland`/`winit-common` =0.31.0-beta.5 (Apache-2.0), `smithay-client-toolkit` 0.21 (MIT), `keyboard-types` 0.8 und `x11rb` 0.14 neben 0.13 (MIT OR Apache-2.0)) für Menüs als `xdg_popup` unter Wayland (`WindowType::Popup` mit `WindowPositioner`); MSRV dadurch 1.88. Einzige `unsafe`-Stelle in jam-render: `WindowAttributes::with_parent_window` (Modul `wl_parent`, begründet). Beim Erscheinen von winit 0.31.0 auf die stabile Fassung wechseln. **C-Bibliotheken zur Laufzeit per dlopen:** libX11, libX11-xcb, libXcursor, libXrandr, libXi, libxkbcommon(-x11), libwayland-client. Begründung: Fensterverwaltung und Tastaturbelegung gibt es unter Linux nur über diese Systembibliotheken; eine Rust-Alternative für das gesamte X11-/Wayland-Client-Protokoll mit Tastaturbelegung existiert nicht. Zum Bauen sind keine -dev-Pakete nötig; im .deb seit 0.2.0 (Skin-Oberfläche als Standard) die X11-Bibliotheken als `Depends`, libwayland-client als `Recommends`; dazu die Schriften `fonts-liberation`, `fonts-wine`, `fonts-dejavu-core` als `Depends` (`skin-text.md` §3), im AppImage mitgeliefert (`JAMPLAYER_FONT_DIR`). Durchsichtigkeit: X11 mit ARGB-Visual (vormultipliziert); Wayland seit 0.2.0-fix3 mit `Argb8888` über eine angepasste Kopie von softbuffer 0.4.8 unter `vendor/softbuffer` (`[patch.crates-io]`, eine Zeile geändert: Pufferformat; MIT OR Apache-2.0; BUG-013, Rückfrage 147). `x11rb` 0.13 (MIT OR Apache-2.0, reines Rust, keine C-Bibliothek): seit T3 in `jam-render` (Feature `window`) für die Zeigerlage in Bildschirmkoordinaten beim Verschieben des Fensters unter X11 (`QueryPointer`; winit bietet sie nicht), außerdem Dev-Abhängigkeit für `make test-gui` (Bildschirmfoto, Klicks per XTEST) |
| 2D | `tiny-skia` + eigene Blend-, Masken- und Blur-Routinen | |
| Text | `ttf-parser` 0.25 (MIT OR Apache-2.0, ohne Standard-Features außer `std`) + `ab_glyph_rasterizer` 0.1 (Apache-2.0) | im Einsatz in `jam-skin-engine` (Phase 5 Schritt 3, `skin-text.md`), `ttf-parser` seit Z3 auch in `jam-skin-editor` (Prüfen importierter Schriften): Tabellen (`name`, `OS/2`, `head`, `gasp`) und Konturen lesen, Abdeckung rastern; reines Rust, keine weiteren Abhängigkeiten. Eingebettete Bitmaps (`EBLC`/`EBDT`, `skin-text.md` §6 v0.5) mit eigenem kleinem Leser (`sbit.rs`), weil `ttf-parser` keinen Strike-Vorschub liefert und nur den nächstliegenden Strike wählt. Gehintete Vorschübe für das Textmaß (`skin-text.md` §5.1 v0.8): `skrifa` 0.44 (MIT OR Apache-2.0, ohne Standard-Features außer `std`; zieht `read-fonts`, `font-types`, `bytemuck`(+`_derive`), `once_cell` nach, alle MIT/Apache/Zlib) als reiner Rust-Hinter (`hint.rs`, Engine-Wahl wie FreeType: TrueType-Interpreter, bei Schriften ohne Instruktionen Autohinter); eigener Interpreter wäre unverhältnismäßig, `ttf-parser` hintet nicht. Schriftsuche ohne fontconfig (Schriftverzeichnisse selbst durchsucht). Mehrzeiliger Satz/Bidi später ggf. `cosmic-text`/`swash` |
| Bilder | `png` 0.17 (MIT OR Apache-2.0), später ggf. `image` | `png` im Einsatz in `jam-render` (PNG-Ausgabe, Bildvergleich, Phase 5 Schritt 1) |
| Kompression im Skin-Container | je nach Spec (`flate2`/`miniz_oxide`, `lzma-rs`, `zstd`-Rust …) | |
| Datenbank (Bibliothek) | **ab H5d: SQLite über `rusqlite` (Feature `bundled`, SQLite gemeinfrei; C-Ausnahme, Entscheidung 2026-12-24)**; bis 0.9: eigene JSON-Datei über `serde_json` (schon im Baum); Überwachung mit `rustix` 1 (Features `std`, `fs`; Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT, schon über winit/wayland im Baum) | **Seit 0.5-W1 (Rückfrage 219):** `jam-library` hält alle Titel im Speicher (vorberechnete Schlüssel für Suche, Gruppen, Sortierung; 10 000 Titel je Abfrage wenige ms) und speichert eine Datei mit Formatkennung und Schemaversion (Migration Schritt für Schritt, Sicherung der alten Datei). Statt `redb` (Schlüssel-Wert ohne Teilwortsuche, Binärformat) bzw. SQLite (C-Code). inotify über die sichere Schnittstelle `rustix::fs::inotify` (kein eigenes `unsafe`, kein `notify`-Crate); Entprellung selbst. Bewertungen in Tags (`POPM`/`FMPS_RATING`) über `lofty` in `jam-tags` **Seit 0.10-H5d:** gemeinsame Datenbank `jamplayer.db` (Bibliothek, Podcasts, Sitzung) im neuen Crate `jam-store` über `rusqlite` 0.44 (MIT) mit Feature `bundled`: `libsqlite3-sys` 0.41 (MIT) baut die mitgelieferte SQLite 3.55 (gemeinfrei, mit FTS5) über `cc` 1 (MIT OR Apache-2.0; Systemcompiler, im Basisabbild `rust:1-bookworm` enthalten, kein neues Paket). Weiter im Baum: `hashlink` 0.12, `hashbrown` 0.17, `smallvec` 1, `bitflags` 2, `fallible-iterator` 0.3, `fallible-streaming-iterator` 0.1, `pkg-config`, `vcpkg`, `find-msvc-tools`, `shlex` (alle MIT OR Apache-2.0), `foldhash` 0.2 (Zlib). **SQLite ist C-Code: begründete Ausnahme wie `ring` (Entscheidung des Projektinhabers 2026-12-24):** eine reine Rust-Datenbank mit Teilwortsuche, WAL und Transaktionen in dieser Reife gibt es nicht; `bundled` statt System-SQLite, damit FTS5 mit Trigramm-Zerleger sicher vorhanden ist und keine Laufzeitabhängigkeit entsteht. Das `unsafe` bleibt in `rusqlite` gekapselt; `jam-store` und alle Nutzer bleiben `#![forbid(unsafe_code)]`. Schema mit Versionsnummer (`PRAGMA user_version`), Migration Schritt für Schritt (seit H5e alle Schritte in einer Transaktion, vorher Sicherung `jamplayer.db.bak` über `VACUUM INTO`); neuere Datei → Fehler statt Überschreiben. **Seit H5e:** `quick_check` beim Start (beschädigte Datei beiseite, Wiederherstellung aus der Sicherung), Sicherung beim Beenden höchstens einmal je 24 h; Schema 2 ohne Nebenindizes, Suchindex `detail='none'`, Seiten 16 KiB; keine neue Abhängigkeit |
| HTTP/Streams | eigener kleiner HTTP/1.0-Client in `jam-net` über `rustls` 0.23 (Apache-2.0 OR ISC OR MIT; ohne Standard-Features: `ring`, `std`, `tls12`) mit Krypto-Anbieter `ring` 0.17 (Apache-2.0 AND ISC) und `rustls-native-certs` 0.8 (Apache-2.0 OR ISC OR MIT) | **Seit 0.7-Y1:** Internetradio. Eigener Client statt `ureq`/`reqwest`, weil Shoutcast-v1-Server mit `ICY 200 OK` antworten (von üblichen Clients abgelehnt) und der Strom roh mit `icy-metaint` gelesen werden muss; HTTP/1.0-Anfragen (keine Chunked-Antworten nötig, `Transfer-Encoding: chunked` wird trotzdem gelesen), höchstens 5 Weiterleitungen, Zeitlimits. Zieht `rustls-webpki` (ISC), `rustls-pki-types`, `zeroize` (MIT OR Apache-2.0), `subtle` (BSD-3-Clause), `untrusted` (ISC), `openssl-probe` (MIT OR Apache-2.0), `once_cell` nach. **`ring` enthält C/Assembler (Krypto-Primitive): begründete Ausnahme, Entscheidung in §6 (Rückfrage 272)**; der Vorgabe-Anbieter `aws-lc-rs` bräuchte cmake und viel mehr C. Zertifikate aus dem System (folgt den Updates der Distribution, .deb Recommends `ca-certificates`) statt eingebauter `webpki-roots`. Dev-Abhängigkeit `rcgen` 0.14 (MIT OR Apache-2.0, `ring`, `pem`) für das eigene Zertifikat des HTTPS-Testservers **Seit 0.7-Y3b:** Radio-Browser über denselben Client; JSON über `serde_json` (schon im Baum, jetzt auch direkt in `jam-net`); Rückwärtsauflösung (PTR) mit eigener kleiner UDP-Abfrage in `jam-net` (`dns.rs`) statt einer Resolver-Bibliothek (Rückfrage 299). **Seit 0.7-Y4:** Scrobbling über denselben Client; MD5 für die Audioscrobbler-Signatur als eigene kleine Umsetzung nach RFC 1321 (`jam-net/src/md5.rs`, keine neue Abhängigkeit). **Seit 0.7-Y5:** Podcasts über denselben Client (Bereichsanfragen für Spulen und Fortsetzen); `quick-xml` (Feeds, OPML), `encoding_rs` (Zeichensätze) und `serde` (Ablage `podcasts.json`) sind jetzt auch direkte Abhängigkeiten von `jam-net` – alle schon im Baum, keine neue Crate. **Seit 0.7-Y6:** HLS-Segmente mit AES-128-CBC: RustCrypto `aes` 0.9 und `cbc` 0.2 (Feature `block-padding`), beide MIT OR Apache-2.0, reines Rust; ziehen `cipher`, `inout`, `block-padding`, `crypto-common`, `hybrid-array`, `typenum`, `cpufeatures` nach (alle MIT OR Apache-2.0). SRV-Abfrage (`_api._tcp.radio-browser.info`) im eigenen DNS-Leser; fMP4 mit eigenem Box-Leser (`jam-net/src/fmp4.rs`). |
| D-Bus (MPRIS, globale Hotkeys) | `zbus` 5 (MIT), ohne Standard-Features: `async-io`, `blocking-api` | im Einsatz seit 0.3-U1 in `jam-desktop`: MPRIS 2 (`org.mpris.MediaPlayer2.jamplayer`), Übergabe an die laufende Instanz (`io.github.blacki73.JamPlayer.Open`). Reines Rust, eigener Bus-Thread (async-io, kein tokio); zieht u. a. `zvariant`, `async-io`, `async-executor`, `event-listener`, `serde` nach (MIT bzw. MIT OR Apache-2.0). Medientasten kommen über MPRIS vom Desktop, keine eigene Tastenbehandlung. Seit 0.3-U3 auch Dateiauswahl über das XDG Desktop Portal (`org.freedesktop.portal.FileChooser`); ohne Portal werden, falls vorhanden, die Programme `zenity` bzw. `kdialog` aufgerufen (keine Abhängigkeit; Paket: Recommends `xdg-desktop-portal`, `xdg-utils` für „Dateiordner öffnen“, Suggests `zenity \| kdialog`). Seit 0.4-V1: Symbol im Infobereich (StatusNotifierItem + dbusmenu) und globale Kürzel über das Portal `org.freedesktop.portal.GlobalShortcuts`; dafür `zvariant` (MIT, schon über zbus da) und `serde` (MIT OR Apache-2.0, schon da) als direkte Abhängigkeiten von `jam-desktop` (Typ des dbusmenu-Layouts). Kein X11-Tastatur-Grab |
| Konverter (X4) | keine neue Bibliothek: `jam-convert` dekodiert über `jam-audio` (symphonia, `rubato` für 44,1/48 kHz), schreibt WAV selbst und gibt rohes PCM über eine Pipe an die Programme `flac`, `oggenc` (vorbis-tools), `lame`, `opusenc` (opus-tools); Tags und Titelbild danach über `lofty` in `jam-tags` | Encoder sind Laufzeitprogramme, keine Bau-Abhängigkeit (.deb: Recommends; fehlen sie, ist das Format im Dialog ausgegraut mit Hinweis auf das Paket). Kein `libmp3lame`/`libFLAC` gelinkt (keine C-Abhängigkeit) |
| Test-Werkzeug `jam-reap` (BUG-021) | `rustix` 1 (Feature `process`; Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT, schon im Baum) | nur für `make`: `PR_SET_CHILD_SUBREAPER`, `wait`, `kill` über die sichere Schnittstelle, damit Xvfb, dbus-daemon und weston-Hilfsprogramme nach den GUI-Tests geerntet werden; nicht im Paket |
| Fuzzing (H1) | keine neue Bibliothek: eigene Harness `jam-fuzz` auf stable (Zufall xorshift, Mutationen, Wörterbuch, Ergebnis-Signatur als Rückmeldung, je Ziel ein Kindprozess mit Überwachung auf Panik, Hänger und Speicher); nutzt nur Crates, die schon im Baum sind (`miniz_oxide`, `encoding_rs`, `lofty` für die Startdateien) | **Seit H1 (Rückfrage 436):** `cargo-fuzz` verworfen (braucht nightly und libFuzzer/C++, `-Z sanitizer`); `afl.rs` ebenso (eigener Compiler-Wrapper, C-Teile). Ohne Abdeckungsmessung findet die Harness weniger als libFuzzer, läuft aber im Container mit der festen Toolchain und in `make ci`. Nicht im Paket. Kann später durch `cargo-fuzz` ergänzt werden (Ziele sind Funktionen `fn(&Input) -> u64`) |
| Signale (R3, BUG-057) | `signal-hook` 0.3 (MIT OR Apache-2.0), ohne Standard-Features; zieht `signal-hook-registry` (MIT OR Apache-2.0) und `libc` (MIT OR Apache-2.0), alle drei schon über `crossterm`/`ratatui` im Baum | **Seit R3** direkte Abhängigkeit von `jamplayer`: SIGTERM, SIGINT und SIGHUP setzen über `signal_hook::flag` eine Marke (sichere Schnittstelle, der Handler selbst liegt in der Crate); die Oberflächen fragen sie im Takt ab und beenden geordnet, ein zweites Signal beendet sofort (`flag::register_conditional_shutdown`). Unser Code bleibt `forbid(unsafe_code)`. Alternativen: `ctrlc` (nur SIGINT/SIGTERM, eigener Thread), eigener Handler (bräuchte `unsafe`) |
| Programmsymbol rastern | `resvg` 0.45 (Apache-2.0 OR MIT), ohne Standard-Features (kein Text, keine Systemschriften, keine Rasterbilder) | nur im Werkzeug `apps/jam-icons` (`make icons`): SVG → PNG 32/64/128/256 unter `packaging/common/icons/hicolor` (eingecheckt, Test prüft Aktualität). Das Programm bettet 32/64/128 ein und setzt `_NET_WM_ICON` über `x11rb`; zur Laufzeit keine neue Abhängigkeit |

## 4. Phasen

Jede Phase endet mit grünem `make ci`, aktualisiertem `docs/FEATURES.md` und Protokolleintrag.

| # | Phase | Ergebnis / Abnahme |
|---|---|---|
| **0** | **Fundament** *(erledigt: Gerüst)* | Workspace, Makefile, Containerfile, Cleanroom-Prozess, Doku. Lizenz GPL-3.0-or-later. Release-Pakete .deb und AppImage (`make dist`, Release-Workflow). Noch offen: CI-Pipeline für Pull Requests |
| **1** | **Audio-Kern** *(Branch `phase-1-audio`: Kern fertig, Echtzeittest auf Hardware offen)* | `jam-audio`: Decoder-Abstraktion, symphonia-Formate, Float-Pipeline, Resampler, ALSA- und PipeWire-Ausgabe, Seek, Gapless. Abnahme: CLI spielt alle symphonia-Formate gapless ab, Bit-Vergleichstests gegen Referenz-WAVs |
| **2** | **DSP** *(Branch `phase-2-dsp`: EQ, Effekte, ReplayGain, Übergänge, Tempo/Tonhöhe, Kanalzuordnung fertig; zurückgestellt bis Hardwaretest: bit-perfect/64 Bit, native PipeWire)* | 20-Band-EQ (Biquad-Kette) mit Presets, alle 10 Effekte, ReplayGain/Peak-Normalisierung, Fades und Crossfade, Stilleentferner, Kanal-Remapping. Abnahme: Frequenzgang- und Golden-File-Tests |
| **3** | **Playlist & Kern-App** *(Branch `phase-3-playlist`: fertig bis auf Gruppierung/Anzeigevorlagen und AIMPPL – beide brauchen Specs)* | Playlists, Queue, Lesezeichen, Suche, Gruppierung, CUE, M3U/PLS/XSPF, Wiedergabemodi; Player-Zustandsmaschine; vorläufige Debug-Oberfläche ohne Skin |
| **4** | **Skin-Container** *(erledigt, in `main`)* | `jam-skin-format`: ACS5-Leser (Lazy-Dekompression, mmap), ACS3/ACS4-Leser, ACS5-Schreiber. Abnahme: alle lokalen Katalog-Skins öffnen, Round-Trip ACS5 → ACS5 bitgleich auf Inhaltsebene |
| **5** | **Skin-Engine & Rendering** *(Branch `phase-5-skin-engine`: Ruhebild offline als PNG für ACS5/ACS4/ACS3; Bildvergleich 14 Katalog-Skins, 11 davon ≤ 0,04 %; interaktiver Betrieb siehe Meilenstein Testversion)* | Objektmodell aller Elementklassen, Ressourcen-Repository, DPI-Varianten, Provider und Access Points, Ausdrucks-Parser und Bytecode-VM, Skript-Interpreter, Animationen, Masken, Blur, Visualisierungen. Abnahme: Screenshot-Vergleichssuite (siehe Abschnitt 1) für die drei mitgelieferten Skin-Typen von AIMP und 20 Katalog-Skins |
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

### Meilenstein Testversion v0.2.0 (festgelegt 2026-12-18)

**Ausgangslage:**
- Audio, DSP, Playlists und Sitzung (Phasen 1–3) laufen in der Terminal-Oberfläche.
- Die Skin-Engine (Phase 5) liest alle Skin-Generationen außer ACS2. Sie rendert das Ruhebild
  eines Formulars nur offline als PNG.
- Es gibt kein Fenster, keine Verbindung zwischen Engine und Player und keine Eingabe.
- `make dist` baut .deb und AppImage mit der Terminal-Oberfläche.

**Ziel der Testversion:** Ein Tester installiert .deb oder AppImage und startet
`jamplayer --skin <datei.acs5|acs4|acs3>` mit einem eigenen AIMP-Skin. Danach:
- **Darstellung:** Das Hauptformular erscheint als echtes Fenster, die angedockte Playlist
  gehört dazu.
- **Laden:** Dateien und Ordner kommen über Programmargumente oder Drag & Drop hinzu.
- **Playlist:** Einträge erscheinen in der Playlist des Skins; ein Doppelklick spielt ab.
- **Bedienung:**
  - Knöpfe: Wiedergabe, Pause, Stopp, Weiter und Zurück.
  - Ziehen: Lautstärke und Position.
- **Anzeigen:** Zeit und Titel laufen mit.
- **Fenster:** Es lässt sich verschieben, minimieren und schließen.
- **Sitzung:** Sie bleibt erhalten.
- **Ausweg:** Die Terminal-Oberfläche bleibt als `--tui`.

**Nicht enthalten:**
- Bibliothek;
- Equalizer- und Effektfenster;
- Einstellungsdialoge, Kontextmenüs, Tray, MPRIS, globale Hotkeys;
- Visualisierungen;
- weitere Formulare (QFI, Mini-Modus);
- ACS2.

Skins der AIMP2-Generation (ACS3 A) laden, sind aber noch nicht abgeglichen.

**Zurückgestellt bis nach der Testversion:**
- weitere Katalog-Skins;
- Restabweichungen in M5 und Bliss 4K;
- Feinabgleich der AIMP2-Umwandlung;
- K-2.

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **T0** | Phase 5 (Stand nach 4l) nach `main` mergen (Freigabe liegt vor) | – | `make ci` grün auf `main` |
| **T1** | **Fenster** (`jam-render`, `winit` + `softbuffer`): ein randloses Fenster je sichtbarem Formular. Durchsichtige Pixel sind durchsichtig (ARGB-Visual unter X11, Wayland soweit möglich, R4). Neu gezeichnet wird nur bei Änderung. DPI fest 100 % | `ui-behaviour.md` §1: Fenstergröße, Verschieben, Rand zum Größenändern (Referenzumgebung, `xdotool`) | Fensterinhalt pixelgleich zu `skin-render`; automatischer Test unter Xvfb |
| **T2** | **Live-Provider:** Die Pins der Provider (`prvPlayerState`, `prvPlayingFileInfo`, `prvVolume`, `prvPlaylistManager` …) kommen aus `jam-session` statt aus Ruhewerten. Bindings, Ausdrücke und Vorlagen werden bei Änderung neu berechnet; Takt für Zeitanzeigen | Wiedergabezustand fotografieren: eigene Test-WAVs mit Tags, Zeit- und Titelanzeigen, Schalterbilder; Formate aus `skin-templates.md` prüfen | Bildvergleich im Zustand „spielt, 0:05“ für 3 Skins |
| **T2b** | **Zeit-, Ziffern- und Laufschriftanzeigen:** `TimeDisplay`, `DigitsDisplay`, `RunningLine` zeichnen ihre Werte (Ziffernbilder, Laufschrift mit Bewegung) | Spec der Zeichenregeln aus Referenzbildern und Skin-Daten (`skin-text.md` §1.2 offen) | Bildvergleich `PS-`, Elemente nicht mehr maskiert |
| **T3** | **Eingabe:** Treffertest (Rechteck, später Maske), Knopfzustände normal/hot/gedrückt, Klick → Aktion. Ebenso Schalter, Ziehen von Slider und SeekBar, Mausrad, Fenster ziehen, Minimieren und Schließen | `ui-behaviour.md` §2: Hover und Drücken beobachten, Ziehbereiche, Reihenfolge bei überlappenden Elementen | Klickfolge per `xdotool` unter Xvfb ändert den Player-Zustand wie erwartet |
| **T4** | **Playlist mit Einträgen:** Zeilen nach Vorlage, laufender Titel, Fokus und Auswahl, Bildlauf, Doppelklick spielt, Entf entfernt; Registerkarten wechseln | `skin-list-controls.md`: Playlist mit Einträgen (Referenzbilder mit geladener Test-Playlist), Gruppenkopf, Zeilenhöhe, Farben; `skin-templates.md` ergänzen | Bildvergleich Playlist mit 5 Einträgen für 3 Skins |
| **T5** | **Laden und Start:** Argumente, Drag & Drop, Skinwahl (`--skin`, Konfiguration, Ordner `~/.local/share/jamplayer/skins`), Sitzung wie Terminal-Oberfläche. Ohne Skin eine klare Meldung und Hinweis auf `--tui` | – (eigene Festlegung, kein AIMP-Verhalten nötig) | Integrationstest: Start mit Dateien, Neustart stellt Sitzung her |
| **T6** | **Skripte im Betrieb:** Ereignisse und Timer laufen live, `Animator` wechselt Bilder. Nur soweit die Testskins es brauchen | `skin-script-runtime.md`: Ereignisse bei Wertänderung und Klick | Testskins ohne Laufzeitfehler im Protokoll |
| **T7** | **Freigabe Testversion:** Smoke-Test-Skript unter Xvfb, `make dist`, README-Abschnitt „Testen“ mit bekannten Einschränkungen und Liste geprüfter Skins, Version 0.2.0 | – | Projektinhaber testet; Tag `v0.2.0` nur nach seiner Freigabe |

**Stand (2026-12-21):** T0–T7 erledigt, nach dem Test des Projektinhabers BUG-010 bis BUG-014
behoben (Wayland-Fenstergröße und Durchsichtigkeit, `--skin NAME`, Optionsprüfung, `SliderMasked`).
Mit seiner Freigabe nach `main` zusammengeführt, Tag `v0.2.0` gesetzt (nicht gepusht).

Reihenfolge: T0 → T1 → T2/T3 (parallel möglich) → T4 → T5 → T6 → T7. Der kritische Pfad ist
die Spec-Arbeit für T2–T4: Referenzbilder im Wiedergabezustand und mit geladener Playlist.

### Meilenstein Testversion v0.3.0 „Alltag“ (festgelegt 2026-12-21)

**Ziel:** Mit JamPlayer und einem eigenen Skin lässt sich Musik im Alltag hören, ohne auf die
Terminal-Oberfläche auszuweichen. Schwerpunkt sind die Lücken, die ein Tester der 0.2.0 sofort
bemerkt: Bedienung der Playlist, Menüs, Tastatur, Einbindung in den Desktop, die sichtbaren
Spektrum-/Wellenformanzeigen und das Equalizer-Fenster.

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **U1** | **Desktop-Einbindung ohne AIMP-Spec:** MPRIS (D-Bus, `org.mpris.MediaPlayer2.Player`: Play/Pause/Stop/Next/Previous/Seek/Volume/Metadata), Medientasten über MPRIS, Fensterbild zur Laufzeit (X11 `_NET_WM_ICON`, Wayland über `app_id` + Desktop-Datei), eine Instanz (zweiter Aufruf übergibt Dateien an die laufende) | – (eigene Festlegungen, Rückfragen) | Integrationstest mit privatem D-Bus (`dbus-run-session`): `playerctl`-Befehle ändern den Zustand; zweiter Aufruf fügt Dateien hinzu |
| **U2** | **Playlist-Bedienung:** Auswahl mit Umschalt/Strg, Tastatur (Pfeile, Bild auf/ab, Pos1/Ende, Eingabe, Entf), Bildlauf (Rad, Leiste), Gruppen zuklappen, Registerkarten wechseln und schließen, Schnellsuche, Ziehen zum Umsortieren | `skin-list-controls.md` §3.7 ff.: Beobachtung der Bedienung in der Referenzumgebung (xdotool), Farben für Auswahl ohne Fokus, Bildlaufleiste | Klickfolgen unter Xvfb, Bildvergleich nach Auswahl/Zuklappen für Pandemic, Fantasy, WMP8 |
| **U3** | **Tastatur und Kontextmenüs:** lokale Standard-Tastenkürzel (öffentliche Hilfe, Profil als Daten), Hauptmenü und Playlist-Kontextmenü mit den Grundbefehlen (Dateien/Ordner hinzufügen mit Dateiauswahl über XDG-Portal bzw. eigenem Dialog, Entfernen, Sortieren, Skin wählen, Beenden) | `ui-menus.md` (neu): Aufbau und Aussehen der Menüs nach Beobachtung, gezeichnet über die Skin-Ressourcen (`Skin.Menu*`, sofern vorhanden) | Tastenfolgen unter Xvfb; Bildvergleich geöffnetes Menü für 2 Skins |
| **U4** | **Visualisierung im Skin:** `SpectrumDisplay`, `WaveformDisplay`, `EqualizerDisplay` aus den Audiodaten (FFT, Abfall, Spitzen) | `skin-visual.md` (neu): Balkenzahl, Abstände, Farben/Texturen, Abfallzeiten aus Zeitreihen der Referenzumgebung mit eigenen Testtönen | Bild bei festem Sinuston und fester Phase gegen Referenz; Zeitverhalten als Kurvenvergleich |
| **U5** | **Equalizer- und Effektfenster:** Formular `AIMPEqualizerForm` (bzw. das Equalizer-Formular des Skins) mit den DSP-Werten aus Phase 2 verbunden; Öffnen über den Skin-Knopf | `skin-data-providers.md`: Provider des Equalizers; Ruhebild und Bedienung des Formulars | Bildvergleich Ruhebild für 3 Skins; Schieber ändern den Frequenzgang (Test über die DSP-Kette) |
| **U6** | **Fenster:** Größe ändern am Rand (Skins mit veränderlicher Größe), Andocken/Abdocken der Playlist, Einrasten an Bildschirmrändern, „immer oben“ | `ui-behaviour.md` §1 ergänzen (Beobachtung) | Ziehfolgen unter Xvfb, Fenstergrößen wie Referenz |
| **U7** | **Freigabe 0.3.0:** Smoke-Test erweitert, README „Testen“ aktualisiert, `make dist`, Version 0.3.0 | – | Projektinhaber testet; Tag `v0.3.0` nur nach seiner Freigabe |

Reihenfolge: U1 sofort (keine Spec nötig), parallel Spec-Arbeit für U2 und U3; danach U2 → U3 →
U4/U5 → U6 → U7. Branch des Meilensteins: `testversion-0.3` (ab `main`), Schritte als
`t03-uN`.

**Stand (2026-12-22):** U1–U7 erledigt; mit Freigabe des Projektinhabers nach `main`
zusammengeführt, Tag `v0.3.0` gesetzt (nicht gepusht).

### Meilenstein Testversion v0.4.0 „Komfort“ (festgelegt 2026-12-22)

**Ziel:** Die Grenzen der 0.3.0 schließen und die Funktionen ergänzen, die man im täglichen
Gebrauch neben dem Hauptfenster erwartet: Tray, globale Tastenkürzel, Dateiinfo, Einstellungen,
Mini-Formulare des Skins und die restlichen Anzeigen.

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **V1** | **Tray und globale Tastenkürzel (ohne AIMP-Spec):** Symbol im Infobereich über StatusNotifierItem (D-Bus, zbus), Menü Wiedergabe/Beenden, Klick zeigt/versteckt das Fenster; globale Kürzel über das XDG-Portal `GlobalShortcuts`, sonst Hinweis | – | Tests mit privatem Bus; Portal-Fallback |
| **V2** | **Dateiinfo:** Fenster mit Tags, technischen Daten und Cover (eigene Gestaltung in den Farben des Skin-Menüs), Tags bearbeiten für die gängigen Formate (`lofty`) | `ui-fileinfo.md` (neu): Inhalt des AIMP-Dateiinfo-Fensters aus Beobachtung (Felder, Reihenfolge) | Tags ändern und zurücklesen |
| **V3** | **Weitere Formulare des Skins:** Infobox (`InfoBoxWindow`), Schnellinfo (`QFI`) zu Playlist-Einträgen, Tray-Steuerung (`TrayControl`); Mini-Modus nur, falls ein Skin ihn mitbringt | `skin-forms.md` (neu): Formulare, Auslöser, Provider (Beobachtung, Skin-Daten) | Bildvergleich gegen AIMP |
| **V4** | **Restliche Anzeigen:** `WaveformDisplay`, `VisualDisplay` (eingebaute einfache Visualisierung), Schnellsuche der Playlist | `skin-visual.md` §9 (Wellenform), `skin-list-controls.md` (Schnellsuche) | Bildvergleich, Tests mit Testtönen |
| **V5** | **Einstellungen:** eigener Dialog (Ausgabegerät, Skin, Sprache, Kürzel, Verhalten beim Schließen), Mehrsprachigkeit über eigene Sprachdateien (de, en) | – (JamPlayer-Festlegung) | Einstellungen bleiben erhalten |
| **V6** | **Wayland-Verbesserungen:** Menüs als echte Popups, sobald `winit` es kann, sonst eigene Lösung über `smithay-client-toolkit` [Rückfrage 217: winit 0.31.0-beta.5, `xdg_popup` mit Positioner; Schnellinfo als Popup] | – | Weston-Test (`wayland_menu_is_popup_at_anchor`) |
| **V7** | **Freigabe 0.4.0:** Smoke-Test, README „Testen“, `make dist`, Version 0.4.0 | – | Projektinhaber testet; Tag `v0.4.0` nur nach seiner Freigabe |

Reihenfolge: V1 sofort (keine Spec nötig), parallel Spec-Arbeit für V2 und V3; danach V2 → V3 →
V4 → V5 → V6 → V7. Branch des Meilensteins: `testversion-0.4` (ab `main`), Schritte als
`t04-vN`.

**Stand (2026-12-22):** V1–V7 erledigt; mit Freigabe des Projektinhabers nach `main`
zusammengeführt, Tag `v0.4.0` gesetzt (nicht gepusht).

### Meilenstein Testversion v0.5.0 „Bibliothek“ (festgelegt 2026-12-22)

**Ziel:** Musik nicht nur über Ordner und Playlists, sondern über eine Bibliothek finden
(Phase 7 in Grundzügen), dazu die offenen Reste der 0.4.0: Cover und Bewertungen überall,
Bildlauf in Textbereichen.

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **W1** | **Bibliothek-Kern (ohne AIMP-Spec):** `jam-library`: Musikordner indexieren (Tags, Dauer, Cover-Verweis), Datenbank (Wahl begründen, reines Rust bevorzugt), Überwachung auf Änderungen (inotify), Statistik (Wiedergaben, zuletzt gespielt), Bewertungen 0–5 | – | Tests mit eigenen Dateien; 10 000 Einträge in vertretbarer Zeit |
| **W2** | **Musikbibliothek im Skin:** `MusicLibraryFrame` mit Baum (Interpret/Album/Genre/Jahr/Ordner) und Liste, Suche, Doppelklick/Ziehen in die Playlist | `skin-library.md` (neu): Aufbau, Pins, Bedienung (Beobachtung, Skin-Daten) | Bildvergleich gegen AIMP |
| **W3** | **Bewertungen und Cover überall:** `Rating` in Playlist, Infobox, Schnellinfo, Tray-Steuerung (Klick setzt); `CoverArtDisplay` aus Tags/Ordner mit Cache | `skin-layout.md`: Rating-Darstellung (Beobachtung) | Bildvergleich, Tests |
| **W4** | **Bildlauf in Textbereichen:** `LayoutScrollView` mit Lage/Seitengröße, Mausrad, Ziehen; Liedtext-Bildlauf | – (Regeln aus §3.7/§7.13 übertragen) | Tests |
| **W5** | **Intelligente Playlists:** gespeicherte Bibliothekssuchen (z. B. „5 Sterne“, „zuletzt hinzugefügt“, „nie gespielt“) als dynamische Playlists | – (JamPlayer-Festlegung) | Tests |
| **W6** | **winit 0.31.0** (sobald veröffentlicht) statt Beta; sonst Prüfung und Rückfrage *(2026-12-22: noch nicht veröffentlicht, entfällt für 0.5.0)* | – | Wayland-/Xvfb-Tests grün |
| **W7** | **Freigabe 0.5.0:** Smoke-Test, README „Testen“, `make dist`, Version 0.5.0 | – | Projektinhaber testet; Tag `v0.5.0` nur nach seiner Freigabe |

Reihenfolge: W1 sofort, parallel Spec-Arbeit für W2 und W3; danach W2 → W3 → W4 → W5 → W6 → W7.
Branch: `testversion-0.5` (ab `main`), Schritte als `t05-wN`.

**Stand (2026-12-22):** W1–W5 und W7 erledigt, W6 entfallen (winit 0.31.0 nicht veröffentlicht);
mit Freigabe des Projektinhabers nach `main` zusammengeführt, Tag `v0.5.0` (nicht gepusht).

### Meilenstein Testversion v0.6.0 „Werkzeuge“ (festgelegt 2026-12-22)

**Ziel:** Offene Reste der 0.5.0 schließen und die ersten Werkzeuge aus Phase 8 ergänzen.

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **X1** | **Bibliothek sparsamer** (Antwort 237, Stufe 1): Werte nur einmal, kein vorberechneter Suchtext, Lesen als Strom; Ziel ≤ 150 MB bei 100 000 Titeln. **Umgesetzt (t06-x1):** 63 MB, Laden 0,46 s (§5 R10) | – | `make bench-library` |
| **X2** | **Playlists verwalten:** löschen, umbenennen, neu, Reihenfolge der Registerkarten; Export/Import M3U8/XSPF *(`.aimppl4`-Import verschoben nach X6: Referenz-Playlist mit Inhalt muss erst in AIMP erzeugt werden, nach Container-Neustart)*. **Umgesetzt (t06-x2):** Kartenmenü/Playlist-Liste, Strg+N/F2/Strg+W, Umbenennen-Dialog, Ziehen der Karten, Export M3U8/M3U/XSPF/PLS, Import per Menü und Ablegen (Rückfragen 238–243) | – | Round-Trip-Tests |
| **X3** | **Schlaftimer und Wecker:** Wiedergabe nach Zeit/Ende der Playlist anhalten, ausklingen lassen, optional Rechner herunterfahren/ruhen (über logind, mit Nachfrage); Wecker startet Wiedergabe zu einer Uhrzeit (nur solange JamPlayer läuft). **Umgesetzt (t06-x3):** Dialog „Schlaftimer und Wecker“, Meldungsfenster (auch Löschnachfrage), logind Suspend/PowerOff, Tooltip-Restzeit, nicht verfügbare Einträge nach §3.9 (Rückfragen 244–251) | – (JamPlayer-Festlegung) | Tests mit simulierter Uhr |
| **X4** | **Konverter (Grundstufe):** gewählte Titel in WAV/FLAC/Ogg/MP3 umwandeln, Encoder extern (flac, oggenc, lame), Tags übernehmen, parallel, Fortschritt. **Umgesetzt (t06-x4):** Crate `jam-convert` (WAV 16/24, FLAC, Ogg Vorbis, MP3, Opus; Vorlagen, freie Namen, N Aufträge, Abbrechen), Dialog „Konverter“ aus dem Kontextmenü von Playlist und Bibliothek, Abtastrate 44,1/48 kHz über `rubato`, „In Playlist aufnehmen“ (Rückfragen 252–258) | – | Tests mit eigenen Dateien |
| **X5** | **Synchroner Liedtext:** LRC/SYLT lesen, aktuelle Zeile hervorheben und mitscrollen (Antwort 230). **Umgesetzt (t06-x5):** `jam_tags::lrc::parse` (mehrere Marken, `[offset]`, Wortmarken entfernt), `jam_tags::lyrics` (SYLT ms/MPEG-Frames, `.lrc`, Reihenfolge SYLT > Tag mit Marken > `.lrc` > Tag), Hervorhebung in Infobox und Dateiinfo in der Farbe des laufenden Playlist-Eintrags (sonst fett), weiches Mitscrollen mit 5 s Ruhe nach eigenem Blättern, Klick auf eine Zeile springt (Rückfragen 259–264) | `skin-visual.md`/`skin-layout.md`: Hervorhebung (Beobachtung) | Tests |
| **X6** | **Abgleich mit AIMP (Spec-Team):** `playlist-aimppl.md` (Dateiformat als Daten aus eigenen Testplaylists) und `.aimppl4`-Import; Bibliothek mit Inhalt, Cover, Bewertungen, Bildlauf-Klick, Splitter – nach Neustart des Containers; Korrekturen als Nachaufträge. **Umgesetzt (t06-x6):** `jam_playlist::formats::aimppl` (Abschnitte, Felder 2–11/15, `Name=`, `PlaybackCursor`, Pfade `Z:\` → `/`, Nachbarordner), Import über Menü und Registerleiste; Bibliothek nach §3.10 (Zeilenhöhe Schrift + 5, „(alle anzeigen)“ und Musikordner, Buchstabenindex, Sortierung Dateipfad); übrige zenity-Hinweise im eigenen Meldungsfenster (Rückfragen 265–270) | Beobachtung | Bildvergleiche |
| **X7** | **Freigabe 0.6.0**. **Umgesetzt (t06-x7):** Version 0.6.0 (Workspace, Hilfe, AppStream-Release 2026-12-22), CHANGELOG 0.6.0 mit bekannten Grenzen, README-Checkliste 0.6.0, Smoke-Test mit `.aimppl4`-Import, WAV-Konvertierung und Schlaftimer (beschleunigte Uhr); Nachtrag Bibliothek (Zelltext 4/3 px eingerückt, Buchstabenzellen direkt neben `*`, Rückfrage 271) | – | Projektinhaber testet; Tag `v0.6.0` nur nach seiner Freigabe |

Reihenfolge: X1 sofort; X2 → X3 → X4 → X5; X6, sobald der Container neu gestartet ist; X7.
Branch: `testversion-0.6` (ab `main`), Schritte als `t06-xN`.

**Stand (2026-12-22):** V1–V6 erledigt und in `testversion-0.4` zusammengeführt; V7 (Version
0.4.0, CHANGELOG, Checkliste, Smoke-Test, Pakete) auf `t04-v7` fertig. Wartet auf die
Freigabe durch den Projektinhaber (danach Merge nach `main` und Tag `v0.4.0`).

**Stand 0.5.0 (2026-12-22):** W1 (Bibliothek-Kern `jam-library`: Einlesen, Datenbank,
Überwachung, Statistik, Bewertungen, Abfrage-API, Seite „Bibliothek“ in den Einstellungen) auf
`t05-w1` fertig, Rückfragen 219–221. W2 (Musikbibliothek im Skin: Fenster
`MusicLibraryFrame`, Baum, Tabelle, Suche, Doppelklick/Ziehen in die Playlist, Entfernen mit
Nachfrage, Teiler) auf `t05-w2` fertig, Rückfragen 222–224; Bildvergleich des Ruhezustands
0,087 %. W3 (Bewertungen und Cover: `Rating` mit Wert und Bedienung, Bewertungsbilder der
Playlist, „Bewertung ▸“, nicht indexierte Einträge; `CoverArtDisplay` mit Cover, gefiltertes
Einpassen, Zwischenspeicher im Speicher und auf der Platte, MPRIS `artUrl`) auf `t05-w3`
fertig, Rückfragen 225–227. W4 (Bildlauf: `LayoutScrollView` mit Lage/Seitengröße, Rad,
Pfeilen, Bahn, Ziehen und Tasten; Liedtext der Infobox zeilenweise und scrollbar, Dateiinfo
„Liedtext“ mit Leiste; Bewerten per Klick in der Bibliothekstabelle) auf `t05-w4` fertig,
Rückfragen 228–231 (LRC/SYLT offen). W5 (intelligente Playlists: Regeln, Vorgaben,
Registerkarten mit Zusatz, Abgleich bei Bibliotheksänderung, Dialog mit Vorschau, Datei
`smart-playlists.json`; LRC-Zeitmarken in der Anzeige ausgeblendet) auf `t05-w5` fertig,
Rückfragen 232–236. W6 entfällt (winit 0.31.0 noch nicht erschienen, weiter beta.5). W7
(Freigabe 0.5.0: Version 0.5.0, tägliche Neuberechnung intelligenter Playlists, Messung R10,
CHANGELOG, README-Checkliste 0.5.0, Smoke-Test mit Bibliothek und intelligenter Playlist,
Pakete) auf `t05-w7` fertig, Rückfrage 237; wartet auf die Freigabe durch den
Projektinhaber (danach Merge nach `main` und Tag `v0.5.0`).

**Stand 0.6.0 (2026-12-22):** X1 (Bibliothek sparsamer), X2 (Playlists verwalten, Export/Import),
X3 (Schlaftimer und Wecker, Meldungsfenster, nicht verfügbare Einträge), X4 (Konverter), X5
(synchroner Liedtext) und X6 (`.aimppl4`-Import, Bibliothek nach §3.10, Hinweise im eigenen
Meldungsfenster) sind in `testversion-0.6` zusammengeführt. X7 (Freigabe 0.6.0) auf `t06-x7`
fertig, Rückfrage 271; wartet auf die Freigabe durch den Projektinhaber (danach Merge nach
`main` und Tag `v0.6.0` durch das Spec-Team).

**Stand (2026-12-22):** X1–X7 erledigt; mit Freigabe des Projektinhabers nach `main` zusammengeführt,
Tag `v0.6.0` (nicht gepusht).

### Meilenstein Testversion v0.7.0 „Netz“ (festgelegt 2026-12-22)

**Ziel:** Phase 11 in Grundzügen – Internetradio, Aufnahme, Scrobbling, Podcasts – plus Reste aus 0.6.0.
Grundsatz: Tests nie gegen echte Dienste; lokale Testserver mit eigenen Daten. Keine Zugangsdaten im Repo.

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **Y1** | **Internetradio:** HTTP/HTTPS-Streams (Icecast/Shoutcast), ICY-Metadaten → Titelanzeige, Radio-Links in M3U/PLS/XSPF, Puffer und Wiederverbinden, Formate MP3/AAC-LC/Ogg Vorbis/FLAC; reines Rust (HTTP-Client mit rustls). **Umgesetzt (t07-y1):** Crate `jam-net` (URL, HTTP/1.0-Client über TCP/rustls mit `ICY 200 OK`, 5 Weiterleitungen; ICY-Leser über Blockgrenzen; `Radio`: Playlist-Adressen (PLS/M3U/XSPF) auflösen, Ringpuffer N s mit Füllstand, Wiederverbinden mit Backoff, Titel ab der Lese-Position), Engine: Strom-Quelle ohne Länge und Spulen in eigenem Dekoder-Thread (`StreamOpener`), `http(s)`-Einträge (auch `.aimppl4`) spielbar ohne Dauer, „Adresse öffnen …“ (Strg+U), ICY-Titel/Sender/Bitrate in Hauptfenster, Playlist, Infobereich (mit Füllstand) und MPRIS; Rückfragen 272–279 | – (Protokolle öffentlich) | Tests mit lokalem Server |
| **Y2** | **HLS** (m3u8-Segmente, live) für Radio; Senderliste als Playlist-Gruppe „Radio“. **Umgesetzt (t07-y2):** HLS nach RFC 8216 in `jam-net` (`hls`: Master/Media-Playlist, Variante ≤ `radio_max_kbps`; `hlslive`: Live-Neuladen nach Target Duration, Einstieg 3 Segmente vor dem Ende, Diskontinuität = neuer Teilstrom; `ts`: eigener MPEG-TS-Demultiplexer für ADTS-AAC/MP3 und ID3-Metadaten; `id3`: Titel aus TIT2/TPE1; AES-128 und fMP4 als nicht unterstützt gemeldet), Gruppe „Radio“ in der Playlist, „Sender speichern“ (Playlist „Radio“). Nachträge Y1: Verbinden im Hintergrund mit „Verbinde …“ (273), neuer Dekoder nach Wiederverbinden bzw. Formatwechsel (275), letzte 10 Adressen im Dialog mit ↑/↓ (279); Rückfragen 280–287 | – | Tests mit lokalem Server |
| **Y3** | **Stream-Aufnahme:** laufenden Stream mitschneiden, Aufteilen nach ICY-Titel, Dateinamen-Vorlage wie Konverter. Umgesetzt (t07-y3): `jam-net` record/ogg (Rohdaten ab der Hörposition, Teilung bytegenau am Titelwechsel, Ogg an Seitengrenzen mit Kopfseiten, ID3v2.4 bzw. Vorbis-Kommentare, `.part`, Neukodieren über `jam-convert`), Menü/Strg+R/`acPlayerRadioCapture`, Seite „Aufnahme“, Tooltip; Rückfragen 288–298 | – | Tests |
| **Y3b** | **Radio-Browser** (Wunsch des Projektinhabers 2026-12-22): Sendersuche über die öffentliche API von radio-browser.info – Serverwahl per DNS `all.api.radio-browser.info` (Ersatz `/json/servers`), User-Agent `JamPlayer/<Version>`; Suche nach Name, Genre-Tag, Land, Sprache, Codec (`/json/stations/search`, `hidebroken=true`), Listen „Beliebt“/„Bestbewertet“ (`topclick`, `topvote`), Tag-/Länder-/Sprachlisten; Ergebnis abspielen (`url_resolved`), zur Playlist „Radio“ hinzufügen, Favoriten; Senderlogo (`favicon`) mit Cache; Klickzählung `/json/url/{stationuuid}` beim Abspielen (abschaltbar, Datenschutzhinweis). Daten werden nur abgefragt, nicht mitgeliefert. **Umgesetzt (t07-y3b):** `jam-net` radiobrowser/dns/logos (Serverwahl per DNS mit eigener PTR-Abfrage über UDP, Ersatz `/json/servers`, Liste je Sitzung, Wechsel bei Ausfall, Umlenkung mit `JAMPLAYER_RADIOBROWSER`; Suche, `topclick`/`topvote`, Tag-/Länder-/Sprachlisten nach Senderzahl, `byuuid`, Klickzählung; Logo-Speicher 16 MiB nur PNG/JPEG/ICO), Fenster „Radio-Browser“ (Strg+Umschalt+R; Reiter Suche/Beliebt/Bestbewertet/Favoriten, Filter als Auswahl, seitenweise, Doppelklick spielt, „Zur Playlist ‚Radio‘“, Favoriten in `settings.json`, Klickzählung mit Datenschutzhinweis), Logo als Cover-Ersatz in Hauptfenster/Infobox/MPRIS; Rückfragen 299–305. | – (öffentliche API-Doku) | Tests gegen lokale Attrappe, nie gegen den echten Dienst |
| **Y4** | **Scrobbling:** ListenBrainz (Token), Libre.fm und Last.fm (Audioscrobbler 2.0; Last.fm-API-Schlüssel vom Nutzer einzutragen), Regeln (50 % oder 4 min), Warteschlange offline, „Spielt gerade“. **Umgesetzt (t07-y4):** `jam-net` scrobble (ListenBrainz `submit-listens` playing_now/single/import und `validate-token`; Audioscrobbler 2.0 für Last.fm und Libre.fm mit Browser-Freigabe, `updateNowPlaying`, `scrobble` zu 50, MD5-Signatur mit eigenem `md5.rs`; Regeln mit Hörzeit, Radio je ICY-Titel; Warteschlange `scrobble-queue.json` mit Wartezeit und Fehlerarten; Hintergrund-Thread, mehrere Dienste), Zugangsdaten `scrobble-credentials.json` (0600), Einstellungsseite „Scrobbling“ mit Datenschutzhinweis, Hinweis bei Anmeldefehler einmal; Rückfragen 306–312. | – (öffentliche API-Doku ListenBrainz) | Tests gegen Attrappen-Server |
| **Y5** | **Podcasts:** RSS/Atom abonnieren, Folgen laden oder streamen, gehört-Markierung, Aktualisieren. **Umgesetzt (t07-y5):** `jam-net` podcast (feed: RSS 2.0 mit iTunes/content/media und Atom, relative Adressen, Zeichensätze, Klartext aus HTML; opml; Library `podcasts.json` mit Status, Position, Dateien, Ordner je Abo, Aufräumen nur eigener Dateien; fetch mit ETag/Last-Modified; download mit `.part`, Fortsetzen, Abbruch) und httpseek (spulbare HTTP-Quelle über `Range`); `jam-audio` spulbare Ströme (`SeekSource`, Spulen während des Verbindens); Fenster „Podcasts“ (pcwin/pcctl), Dialog „Podcast abonnieren“, Ablegen von Feed-Adressen, Einstellungsseite „Podcasts“, Playlist „Podcasts“, Position über Neustart; Rückfragen 313–320. | – | Tests mit lokalem Feed |
| **Y6** | **Reste:** Bibliothek (Kürzung, Indexbuchstabe, Antwort 271); Opus-Dekodierung prüfen (Konverter schreibt Opus, Engine kann es nicht lesen) – Rückfrage zum Weg; vorgemerkt aus Antwort 299: Radio-Browser-Serverwahl zusätzlich über den SRV-Eintrag `_api._tcp.radio-browser.info` (optional, wenn mit dem eigenen DNS-Leser `jam-net/src/dns.rs` einfach); aus Antworten 281/282/287/295: fMP4-AAC, AES-128, übersetzbarer Gruppenname „Radio“, `acPlayerRadioCaptureSingleTrack`. **Umgesetzt (t07-y6):** BUG-023 (`Session::forget_playlist`); Seite „Tastenkürzel“ mit Bildlauf, Kürzel Strg+Umschalt+A für „Podcast abonnieren …“; MPRIS-Track-ID je ICY/HLS-Titel (auch für Scrobbling); `acPlayerRadioCaptureSingleTrack`; HLS fMP4-AAC (`fmp4.rs`) und AES-128-CBC (`aes`/`cbc`); SRV als erste Quelle der Radio-Browser-Serverwahl; „Radio“ über die Sprachdateien; Bibliothek rechter Abstand und Indexbuchstabe (Vorschlag); Opus nur Bericht (Rückfrage 330, kein reifer Rust-Dekoder); Rückfragen 321–330. | Beobachtung | Bildvergleich |
| **Y7** | **Freigabe 0.7.0**. **Umgesetzt (t07-y7):** Version 0.7.0 (Workspace, Hilfe, AppStream-Release 2026-12-22), CHANGELOG 0.7.0 (Neu Y1–Y6, Behoben BUG-022/023, Verhaltensänderung Umschalt bei Buchstaben-Kürzeln, bekannte Grenzen), README-Checkliste 0.7.0 (0.6.0 unter „Bisheriges“), Smoke-Test um ICY-Sender, Radio-Browser-, Podcast- und ListenBrainz-Attrappe erweitert (nur 127.0.0.1); .deb Recommends mit `ca-certificates` geprüft | – | Projektinhaber testet; Tag `v0.7.0` nur nach seiner Freigabe |

Branch: `testversion-0.7` (ab `main`), Schritte als `t07-yN`.

**Stand 0.7.0 (2026-12-22):** Y1–Y6 (Internetradio, HLS, Aufnahme, Radio-Browser, Scrobbling,
Podcasts, Nachbesserungen) sind zusammengeführt. Y7 (Freigabe 0.7.0) auf `t07-y7` fertig; wartet
vom Projektinhaber freigegeben am 2026-12-23: nach `main` zusammengeführt, Tag `v0.7.0` gesetzt
(nicht gepusht).

### Zwischenschritt „Editor-Grundlage“ (festgelegt 2026-12-22, Wunsch des Projektinhabers)

**Ziel:** Phase 12 vorbereiten, ohne die 0.7.0 aufzuhalten. Zwei Spuren:

| Schritt | Wer | Inhalt | Ergebnis |
|---|---|---|---|
| **E0** | Spec-Team, **parallel zu 0.7.0** | Den Original-Skin-Editor in der Referenzumgebung **nur beobachten** (Bedienoberfläche, Objektinspektor, Hilfe): je Elementklasse die Eigenschaften mit **Vorgabewert, Typ und Wertebereich** sammeln (neues Objekt anlegen, Inspektor ablesen, Grenzwerte eingeben und gespeicherte Skin-Datei als Daten lesen). Keine Programmanalyse (Cleanroom-Grundregel). | `docs/spec/skin-editor-properties.md` (+ Katalog), Ergänzungen in `skin-object-model.md` |
| **E1** | Implementierungs-Agent, **nach 0.7.0** (Beginn 0.8.0) | **Schreibgeschützter Inspektor** in `apps/jam-skin-editor`: Skin öffnen, Strukturbaum mit Filter, Eigenschaften und Ereignisse eines Elements anzeigen (Typ, Wert, Vorgabe aus E0 markiert), Ressourcen-Liste mit Vorschau und „wird verwendet von“, Live-Vorschau des gewählten Formulars mit der echten Engine | Tests; Bildvergleich der Vorschau mit dem Ruhebild |

E1 nutzt den Stand von E0, soweit fertig; fehlende Vorgaben werden als „unbekannt“ gezeigt, nicht geraten.
Danach (0.8.0 ff.): Bearbeiten mit Undo, Textur-Editor, Skript-Editor, Export ACS5 (Phase 12).

### Meilenstein Testversion v0.8.0 „Editor“ (festgelegt 2026-12-23)

**Ziel:** Phase 12 in Grundzügen – eigener Skin-Editor `apps/jam-skin-editor`, der Skins öffnet,
anzeigt, bearbeitet (mit Undo, das dem Original fehlt) und als ACS5 speichert. Grundlage: Specs
`skin-*.md`, `skin-editor-properties.md` (E0) und die vorhandene Engine. Das Spec-Team setzt E0
parallel fort (verschachtelte Eigenschaften, Wertebereiche, Containertypen, `[OCR?]`-Werte).
Grundsatz: Testskins nur selbst erstellt (`testdata/own/`); Vergleiche mit fremden Skins macht das Spec-Team.

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **Z1** | **= E1: Schreibgeschützter Inspektor:** Skin (ACS5/ACS4/ACS3) öffnen, Strukturbaum mit Filter, Eigenschaften und Ereignisse eines Elements (Typ, Wert, Vorgabe aus E0 markiert, unbekannte Vorgaben als „unbekannt“), Ressourcen-Liste mit Vorschau und „wird verwendet von“, Live-Vorschau des gewählten Formulars mit der echten Engine | E0 (erste Fassung vorhanden) | Tests; Bildvergleich Vorschau ↔ Ruhebild — **Umgesetzt (t08-z1)**, Rückfragen 331–339 |
| **Z2** | **Bearbeiten mit Undo/Redo:** Eigenschaften ändern (Editoren je Typ: Zahl, Bool, Aufzählung, Farbe, Schrift, Rechteck/Abstände, Ressourcen-Verweis), Elemente anlegen/löschen/verschieben im Baum, Mehrfach-Undo, „geändert“-Markierung; Speichern als ACS5 (vorhandener Schreiber), Round-Trip ohne Änderung inhaltsgleich | Wertebereiche aus E0 | Round-Trip-Tests, Undo-Tests — **Umgesetzt (t08-z2)**, Rückfragen 340–347 |
| **Z3** | **Ressourcen-Repository:** Bilder/Schriften/Skripte importieren, exportieren, umbenennen (mit Link-Korrektur), ungenutzte finden, Abhängigkeitssuche | – | Tests — **Umgesetzt (t08-z3)**, Rückfragen 348–355 |
| **Z4** | **Textur-Editor:** Teilbilder/Rahmen (9-Slice), Kacheln, DPI-Varianten importieren/exportieren, Vorschau skaliert | skin-image-formats, skin-resources | Bildtests — **Umgesetzt (t08-z4)**, Rückfragen 356–361; BUG-024 behoben |
| **Z5** | **Skript-Editor:** Quelltext mit Syntaxhervorhebung, Prüfen über den vorhandenen Parser mit Fehlerstelle, Ereignisse zuordnen | skin-script | Tests — **Umgesetzt (t08-z5)**, Rückfragen 362–368; dazu Bindungen bearbeiten |
| **Z6** | **Kopieren/Klonen und Neu:** Elemente/Formulare kopieren mit Link-Korrektur, neuer Skin aus eigener Vorlage, Vorschau mit Ziehen/Größe im Formular (Ausrichtungshilfen) | Beobachtung E0 | Tests, Bildvergleich — **Umgesetzt (t08-z6)**, Rückfragen 369–373 |
| **Z7** | **Freigabe 0.8.0**: Version, CHANGELOG, README-Checkliste, Smoke-Test, Pakete (Editor als eigenes Programm im .deb/AppImage) | – | Projektinhaber testet; Tag `v0.8.0` nur nach seiner Freigabe — **Vorbereitet (t08-z7)** |

Branch: `testversion-0.8` (ab `main`), Schritte als `t08-zN`.

### Meilenstein Testversion v0.9.0 „Formate“ (festgelegt 2026-12-23)

**Ziel:** Phase 9 – Formatabdeckung – plus Aufteilung der Pakete (Wunsch des Projektinhabers 2026-12-23:
Skin-Editor als eigenes AppImage und eigenes .deb). Grundsatz: reines Rust; wo es keinen reifen
Rust-Weg gibt, **vorher Rückfrage** an den Projektinhaber (wie bei ring/Opus). Fremde Open-Source-
Decoder dürfen als Referenz gelesen werden, sofern die Lizenz zu GPL-3.0-or-later passt (Cleanroom
gilt nur für AIMP). Testdateien nur selbst erzeugt (Encoder im Container, Quellen eigene WAVs).

| Schritt | Inhalt | Spec-Arbeit vorab | Abnahme |
|---|---|---|---|
| **F1** | **Pakete trennen:** `JamPlayer-<v>-x86_64.AppImage` nur Player, `JamSkinEditor-<v>-x86_64.AppImage` nur Editor (eigener AppRun, Desktop-Datei, Icon, Metainfo, Schriften); .deb `jamplayer` und `jamplayer-skin-editor` (Editor schlägt Player nicht vor; Player `Suggests: jamplayer-skin-editor`); README/Installation, Smoke-Test, Release-Workflow | – | beide AppImages und beide .deb starten bzw. installieren getrennt — **Umgesetzt (t09-f1)**, Rückfragen 374–375 |
| **F2** | **Verlustfreie Formate:** WavPack, TTA, Monkey's Audio (APE), dazu APEv2-Tags lesen/schreiben (Tag-Editor, Bibliothek); Weg je Format (Crate oder eigene Umsetzung nach öffentlicher Beschreibung) mit Rückfrage **Umgesetzt (t09-f2):** `oxideav-wavpack`/`-tta`/`-ape` in `jam-audio` (Bit-Vergleich, Spulen, Gapless), APEv2 mit Cover und ID3v1, Dateidialog-Filter, Hilfe „Formate“ (Rückfragen 376–382) | – | Bit-Vergleich gegen Referenz-WAVs |
| **F3** | **Verlustbehaftete Formate:** Musepack (SV7/SV8), AC3 und DTS-Kern, Opus neu bewerten (Entscheidung 2026-12-22, Rückfrage 330); WMA nur nach Prüfung des Aufwands. **Umgesetzt (t09-f3):** Musepack SV8 (`musepack-rs`), AC-3/E-AC-3 (`oxideav-ac3`), DTS-Kern inkl. DTS in WAV (`oxideav-dts`), auch in MKA/MP4; Opus mit `symphonia-opus` hinter Feature `opus` (Vorgabe aus); SV7 abgelehnt, WMA nur eingeschätzt (Rückfragen 383–390) | – | Vergleich gegen Referenz-Dekodierung (Toleranz) |
| **F4** | **DSD und Module:** DSF/DFF (DSD → PCM, optional DoP), Tracker-Module (MOD/S3M/XM/IT), MIDI mit SoundFont (Nutzer wählt SF2; Lizenzfrage einer mitgelieferten SoundFont als Rückfrage). **Umgesetzt (t09-f4):** Opus eingeschaltet (MPL-Hinweise in den Paketen); DSD eigene Wandlung (Einstellung „DSD → PCM“), Module über `xmrsplayer`, MIDI über `rustysynth` mit eigenem Sequenzer (Einstellung „SoundFont (MIDI)“); DST, DoP und mitgelieferte SoundFont nur als Rückfrage (391–398) | – | Tests mit eigenen Dateien |
| **F5** | **Konverter:** eingebaute Encoder wo reines Rust reif (z. B. FLAC, WAV/AIFF), externe Encoder bleiben; neue Formate als Quelle. **Umgesetzt (t09-f5):** eingebaut und Vorgabe WAV, AIFF (eigene Schreiber), FLAC (`flac-codec`), WavPack verlustfrei (`oxideav-wavpack`); je Format „eingebaut“/„extern“ (`flac`, `wavpack`, `mac`, `oggenc`, `lame`, `opusenc`); neue Ziele AIFF, WavPack, Monkey's Audio (extern); Bit-Tiefe, Dither (TPDF), 88,2/96 kHz; DSD/Module/MIDI als Quelle geprüft. Opus/MP3/Vorbis/AAC in reinem Rust nur bewertet (Rückfragen 399–404) | – | Round-Trip-Tests, Gegenprobe `flac -t`/`-d`, `wvunpack -v`/`-r` |
| **F6** | **Reste und Fehlerbehebung** (Entscheidung des Projektinhabers 2026-12-23): BUG-026–BUG-043 aus BUGS.md (Playlist, Titelleiste, Musikbibliothek, Eingabefelder, Skin-Editor), eigene Aktionsnamen (Zuordnung Original → JAMP), Tooltips, Podcasts-Playlist mit Gruppe je Podcast und Podcast-Suche (iTunes); dazu Formatliste in Dateidialogen, Bibliothek/Tag-Editor für neue Formate, Dauer/Bitrate/Info-Anzeige, Gapless wo das Format es erlaubt | – | Tests |
| **F7** | **Freigabe 0.9.0**: Version, CHANGELOG, README-Checkliste, Smoke-Test (Formate, Podcast-Suche), Lizenzhinweise aller Crates in den Paketen | – | Projektinhaber testet; Tag `v0.9.0` nur nach seiner Freigabe — **Vorbereitet (t09-f7)**, Rückfragen 434–435 |

Branch: `testversion-0.9` (ab `main`), Schritte als `t09-fN`.

### Meilenstein Testversion v0.10.0 „Härtung“ (festgelegt 2026-12-24)

Entscheidung des Projektinhabers 2026-12-24: Stabilität vor neuen Funktionen (Teil von Phase 13 und
Restpunkte aus Phase 9). Branch `testversion-0.10`, Schritt-Branches `t10-hN`.

| # | Schritt | Abnahme |
|---|---|---|
| **H1** | *(umgesetzt t10-h1, Rückfragen 436, 440)* **Fuzzing:** Ziele für Skin-Container (ACS3/4/5), Skin-XML/Skripte/Ausdrücke, Bildformate, Tag-Leser (ID3/APE/Vorbis/MP4/DSD), Playlist-Formate (M3U/PLS/XSPF/CUE/AIMPPL), Netz (ICY, HLS-Listen, Feeds, JSON). Werkzeug nach Prüfung (cargo-fuzz braucht nightly; Alternative auf stable) – Rückfrage; gefundene Fehler als BUG-Einträge mit Regressionstest; Korpus nur aus eigenen Testdaten | `make fuzz` (zeitbegrenzt) läuft; Kurzlauf in `make ci`; keine Panik/Endlosschleife/Speicherexplosion in N min je Ziel |
| **H2** | *(umgesetzt t10-h1, Rückfragen 437–439)* **Robustheit:** Panik in Dekoder-, Netz- und Skript-Threads darf den Player nicht beenden (Titel überspringen, Meldung); `unwrap`/Indexzugriffe in Parsern prüfen; Grenzen für Größen (Bilder, Archive, Feeds) | Tests mit kaputten Dateien; Player läuft weiter |
| **H3** | *(umgesetzt t10-h3, Rückfragen 441, 444; `make bench`)* **Speicher und Tempo:** großer 4K-Skin und Bibliothek 50 000 Titel messen (Speicher, Startzeit, Zeit je Bild); Engpässe beheben | Messwerte vorher/nachher im CHANGELOG |
| **H4** | *(umgesetzt t10-h3, Rückfragen 442, 443)* **Playlist Rückgängig/Wiederholen** (Strg+Z / Umschalt+Strg+Z, Menü `pmMisc`; Rückfrage 422) | Tests für alle Änderungsarten |
| **H5** | *(umgesetzt t10-h5, Rückfragen 445–448)* **Format-Grenzen:** Musepack SV7 (`oxideav-musepack`, eigene Synthese), APE Gleitkomma (Abbildung aus dem Verhalten von `mac`), DSD DoP-Ausgabe (Einstellung, Vorgabe aus; Gerät je Titel umschalten offen, 447), DST (`dsd-dst`) [nach Aufwand, sonst Rückfrage] | Testdateien selbst erzeugt, bitgenaue bzw. Referenzvergleiche |
| **H5b** | *(umgesetzt t10-h5b, Rückfragen 450–452; `make bench` Fall C, `jamplayer --skin-report`)* **ACS4-Kompatibilität** (Entscheidung des Projektinhabers 2026-12-24: Entwicklung auf ACS5 und ACS4 beschränken, ACS2/ACS3 ggf. später): alle lokalen ACS4-Skins starten zügig und sind bedienbar; Befund Spec-Team: WMP11/WMP12BetaX brauchen ~25 s bis zum Fenster (Debug-Bau). Dazu SV7-ReplayGain (445), DoP-Grenze (447), Risiko R11 (448), BUG-053 (Xvfb) | Startzeit und Bedienprobe je ACS4-Skin; Vergleich mit AIMP im Referenz-Xvfb |
| **H5c** | *(umgesetzt t10-h5c, Rückfragen 453–472; dazu ACS4-Nachtrag aus 450/451)* **Austausch mit AIMP-Dateien** (Specs aus der SDK-Doku, PROCESS 4a): `.aimppl4`-Import nach `playlist-aimppl.md` v0.2 (Schalter, Wiedergabereihenfolge, Gruppenzustand, `Flags`), AIMP-Erweiterungen in XSPF (`playlist-xspf-aimp.md`), Skins aus `.aimppack` installieren (`addon-package.md`) | Testfälle der drei Specs |
| **H5d** | *(umgesetzt t10-h5d, Rückfragen 473–480)* **Bibliothek und Podcasts in SQLite** (Entscheidung des Projektinhabers 2026-12-24, Variante 1; Podcasts ebenso): auch `podcasts.json` (Abos, Folgen, Status, Positionen) in dieselbe Datenbank, mit Übernahme beim ersten Start; ebenso die Sitzung (`sitzung.json`/`session.json`: Playlists mit Einträgen, Schreiben nur geänderter Playlists/Einträge, Notfall-Sichern aus H4 weiter atomar); `settings.json`, `smart-playlists.json`, `scrobble-queue.json`, `scrobble-credentials.json` bleiben vorerst JSON; **Ablageorte** (Entscheidung des Projektinhabers 2026-12-24): Datenbank und alle Einstellungs-/Zustandsdateien unter `$XDG_CONFIG_HOME/jamplayer` (Standard `~/.config/jamplayer`), vorhandene Dateien aus `~/.local/share/jamplayer` beim ersten Start dorthin übernehmen (Original als Sicherung belassen); Skins zusätzlich aus `~/.config/jamplayer/skins` laden (bisheriges `~/.local/share/jamplayer/skins` bleibt Suchort; bei gleichem Namen gewinnt `~/.config`; „Skin installieren“ schreibt nach `~/.config/jamplayer/skins`); heruntergeladene Podcast-Folgen und Caches bleiben, wo sie sind; `rusqlite` mit mitgebauter SQLite-Quelle (begründete C-Ausnahme wie `ring`), Daten auf der Platte statt ganz im Speicher; Teilwortsuche über FTS5 mit Trigramm-Zerleger; Indizes für Gruppieren/Sortieren; Schreiben nur geänderter Zeilen (WAL); Übernahme der vorhandenen JSON-Bibliothek beim ersten Start (alte Datei als Sicherung behalten); Intelligente Playlists, Statistik, Überwachung unverändert in der Wirkung | `make bench` vorher/nachher mit 50 000 und 200 000 Titeln (Start, Speicher, Suche, Gruppieren, Speichern); alle Bibliothekstests grün; Migrationstest |
| **H6** | *(umgesetzt t10-h5, Rückfrage 449; `make audit`, `make msrv`)* **Abhängigkeiten:** winit 0.31.0 (falls erschienen) statt Beta – noch nicht stabil, Beta 5 bleibt; Aktualisierungen, Lizenzliste, Sicherheitsmeldungen (RustSec, offline gespiegelt) | `make ci`, Wayland-/Xvfb-Tests grün |
| **H5e** | *(umgesetzt t10-h5e, Rückfragen 481–484)* Nachtrag zu H5d (Rückfragen 473–480): Übernahme der `library.json` im Hintergrund (Fenster sofort, Marke erst nach Abschluss); ganzes Speichern beschleunigen (Volltextindex in einem Zug neu aufbauen); Sicherung `jamplayer.db.bak` über `VACUUM INTO` vor Migration und höchstens einmal je 24 h beim Beenden; `quick_check` beim Öffnen mit Beiseitelegen und Wiederherstellung; Mehrkosten beim Gruppieren untersuchen | Richtwert ganz speichern ≤ 0,4 s / 50 000, ≤ 1,6 s / 200 000 Titel (`make bench`); Tests für Übernahme-Abbruch, Sicherung, defekte Datei |
| **H7** | *(umgesetzt t10-h7, ohne Rückfragen; Tag und Merge nach Freigabe)* **Freigabe 0.10.0** | wie F7; Pakete auch in `/workspace/dist/` |

### Wünsche des Projektinhabers (2026-12-23, noch keinem Schritt zugeordnet)

- **Eigene Aktionsnamen:** Skins rufen weiter die Original-Aktionsnamen auf (z. B. `AIMPMainForm.Minimize`,
  `acOptions`); intern bildet eine Zuordnungstabelle sie auf eigene Namen ab (z. B. `JAMPMainForm.Minimize`).
  Ziel: spätere eigene Theme-Engine mit eigenen Namen, kompatibel zu den Original-Skins. Meldungen und
  Doku verwenden die eigenen Namen.
- **Tooltips:** in den Einstellungen abschaltbar; Knöpfe der Skins und der eigenen Fenster erhalten Tooltips.
- **Skin-Editor mit dem Original vergleichen:** je geladenem Skin Aussehen und Eigenschaften gegen den
  Original-Editor prüfen (Spec-Team, E0-Fortsetzung).
- **Eigenes Symbol für den Skin-Editor:** liefert der Projektinhaber (Rückfrage 375).
- **Podcasts in eigener Playlist** (2026-12-24): Folgen landen in einer Playlist „Podcasts“ (nicht „Radio“);
  Gruppe = Titel des Podcasts (in der Albumansicht als Albumname), darunter die ungehörten Folgen.
- **Podcast-Suche zum Abonnieren** (2026-12-24): Suche über ein Verzeichnis (Vorschlag des Projektinhabers:
  iTunes Search API `https://itunes.apple.com/search?media=podcast`), manuelle Feed-Adresse bleibt.
  Nutzungsbedingungen geprüft (performance-partners.apple.com/search-api): etwa 20 Abrufe/min, kein
  Schlüssel; Inhalte nur „to promote store content“ mit Badge/Link – Eignung für einen Player offen,
  **Entscheidung des Projektinhabers (2026-12-24):** iTunes als Quelle mit Vermerk „Suche über Apple
  Podcasts“ und Link zur Podcast-Seite; Quelle austauschbar gebaut; manuelle Feed-Adresse bleibt.
  Beide Podcast-Wünsche in F6c.
- Fehlermeldungen BUG-026–BUG-043 (Testversion 0.8.0) siehe BUGS.md; Behebung in F6 (Entscheidung 2026-12-23).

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
| R9 | Fensterschicht hängt an einer Vorabversion (`winit` =0.31.0-beta.5, V6/Rückfrage 217): API kann sich bis 0.31.0 ändern, Fehler der Beta | Version genau gepinnt; nach Erscheinen von winit 0.31.0 umstellen (eigener Schritt, GUI- und Wayland-Tests als Abnahme); Drag & Drop und Menüs bei jeder Freigabe von Hand prüfen |
| R10 | Ladezeit großer Bibliotheken: jam-library liest die ganze Datenbank (JSON) beim Start ein und hält sie im Speicher (W1, Rückfrage 219); bei sehr großen Sammlungen (100 000 Titel und mehr) kann der Start spürbar dauern | In W7 mit erzeugten Bibliotheken (10 000, 100 000 Titel) messen (Laden, Speichern, Abfragen, Speicherbedarf); bei Bedarf Laden im Hintergrund bzw. ein kompakteres oder inkrementelles Format. **Gemessen (W7, 2026-12-22, `make bench-library`, Release-Build, Ryzen 5 3600, je frischer Prozess):** 10 000 Titel: Datei 3,7 MB, Laden 79 ms, Speicher 33 MB (Spitze 41 MB), Speichern 18 ms; 50 000: 18,9 MB, 426 ms, 162 MB (205 MB), 78 ms; 100 000: 37,7 MB, **856 ms**, **324 MB** (Spitze 410 MB), Speichern 137–205 ms. Abfragen bei 100 000: Gruppen 17–22 ms, Suche 15–17 ms, alles sortiert 14 ms, intelligente Playlists 2–27 ms. Ladezeit unter 2 s, Speicher über 300 MB → Vorschlag Rückfrage 237 (kein Umbau in W7). **Nach X1 (Antwort 237 Stufe 1, 2026-12-22, gleiche Messung):** Werte geteilt (`jam_library::intern`), kein Suchtext, Laden als Strom ohne JSON-Baum: 10 000 Titel: Laden 46 ms, Speicher 6,5 MB (Spitze 9,4 MB); 50 000: 229 ms, 31,6 MB (48,5 MB); 100 000: **458 ms**, **63 MB** (Spitze 97 MB), Speichern 111–150 ms. Abfragen bei 100 000: Gruppen 8–15 ms, Suche 15–20 ms, alles sortiert 9 ms, intelligente Playlists 2–18 ms (keine langsamer als vorher). Ziel X1 (≤ 150 MB, Laden ≤ 1 s, Abfragen ≤ 2×) erreicht |
| R11 | Junge Format-Crates eines einzelnen Betreuers: `dsd-dst` =0.1.0 (DST, eine Fassung vom 2026-11-29, ein Betreuer; Rahmen mit mehreren Segmenten werden abgelehnt), ebenso die `oxideav-*`-Crates. Fehler werden spät oder nicht behoben, die Crate kann verwaist sein | Antwort 448: akzeptiert. Genau gepinnt (`=`), Aktualisierung nur bewusst; `make audit` (RustSec) bei jeder Freigabe; Dekodierung abgeschottet (H2: Panik → Titel übersprungen); Tests gegen `ffmpeg` und unkomprimierte Dateien mit denselben Bits. Fällt die Crate aus oder zeigt Fehler: DST selbst nach der öffentlichen Norm umsetzen (eigener Auftrag) oder DST-Dateien wieder ablehnen |
| R7 | Umfang: das Projekt umfasst viele Personenjahre | Strikte Phasen; nach Phase 5 ein nutzbares Produkt (Player + Skins) |

## 6. Entscheidungen

Getroffen am 2026-12-11 durch den Projektinhaber:

| Thema | Entscheidung | Folge |
|---|---|---|
| Kryptografie (HTTPS) | `ring` (über rustls) als Ausnahme von „C nur für Systemschnittstellen“ | Entscheidung des Projektinhabers 2026-12-22 (Rückfrage 272): Kryptografie gilt wie eine Systemschnittstelle; `ring` ist weit verbreitet und geprüft. |
| Opus-Dekodierung | `symphonia-opus` (reines Rust, MPL-2.0), standardmäßig an; ersetzt die Entscheidung vom 2026-12-22 | Entscheidung des Projektinhabers 2026-12-23 (Rückfrage 386) |
| WMA | nicht in 0.9.0; später eigener Schritt nach Klärung der Patentlage | Entscheidung des Projektinhabers 2026-12-23 (Rückfrage 387) |
| Lizenz | GPL-3.0 (im Projekt als `GPL-3.0-or-later` eingetragen) | Alle Abhängigkeiten müssen GPL-3-kompatibel sein (MIT, Apache-2.0, BSD, MPL-2.0, LGPL, GPL-3). Prüfung per `cargo-deny`, sobald es Abhängigkeiten gibt. |
| Name | JamPlayer | – |
| Quellen | Alle öffentlich verfügbaren Informationen | Skin-Editor-Hilfe, Foren, Blog und SDK-*Dokumentation* sind Spec-Quellen. Keine Disassemblierung von AIMP-Binärdateien (Cleanroom). |
| Skin-Dateien | Analyse als Daten erlaubt, auch der kompilierten Skripte und Ausdrücke in ACS5 | Spec-Team darf Bytecode-Format aus Skin-Dateien ableiten (Phase 4/5, Risiko R2 entschärft). AIMP-Programmdateien bleiben tabu. |
| Native Bibliotheken | Erlaubt, wenn keine brauchbare Rust-Alternative existiert | Jede C-Abhängigkeit wird mit Begründung in §3 eingetragen. Erste Fälle: libasound (ALSA), libpipewire. |
| Plugins | Vorerst nur native Linux-Plugins | Phase 10: Rust-/C-ABI-Plugins (`.so`) sowie LV2/VST3 (Linux). Keine Windows-DLLs, keine Wine-Brücke. |
| Skin-Formate | Entwicklung auf ACS5 und ACS4 beschränkt; ACS2/ACS3 bleiben im bisherigen Stand (Lesen, grobe Darstellung), weitere Arbeit ggf. später | Entscheidung des Projektinhabers 2026-12-24 |
| Bibliothek-/Podcast-Speicher | SQLite (`rusqlite`, mitgebaut; Bibliothek, `podcasts.json`, Sitzung) mit FTS5-Trigramm-Index statt JSON im Speicher | Entscheidung des Projektinhabers 2026-12-24 (geringerer Speicher, schneller Start, Schreiben nur geänderter Zeilen); zweite begründete C-Ausnahme nach `ring`; ersetzt Rückfrage 219 |

## Wünsche des Projektinhabers nach 0.10.0 (2026-12-24)

Aufgenommen vor dem nächsten Meilenstein; Fehler dazu stehen in BUGS.md (BUG-055–057).

| # | Wunsch | Anmerkung Spec-Team |
|---|---|---|
| W1 | **Podcast-Fortschritt:** sichtbar machen, wie viel einer Folge gehört ist (z. B. 30 %, 100 %), und beim nächsten Abspielen dort weitermachen, wo man aufgehört hat – auch beim Abspielen aus der Playlist „Podcasts“. | Position und Fortsetzen gibt es im Podcast-Fenster schon; fehlt: Anzeige in Prozent (Fenster und Playlist) und Fortsetzen aus der Playlist. |
| W2 | **„Gehört“ nur bei vollständigem Hören** oder manuell; Kontextmenü der Podcast-Einträge in der Playlist bietet „Gehört“ (bzw. „Nicht gehört“). | Regel „vollständig“ festlegen (Vorschlag: Rest unter 30 s bzw. 2 %). |
| W3 | **Podcasts in der Playlist nach Datum sortierbar** (Veröffentlichungsdatum, auf- und absteigend). | |
| W4 | **„Podcast hinzufügen …“ und „Radiosender hinzufügen …“** auch im Kontextmenü der Playlist unter „Hinzufügen“. | |
| W5 | **Einstellungen: Auswahllisten (Dropdown)** für Ausgabegerät, Skin und Sprache. | |
| W6 | **Podcast-Zielordner einstellbar** wie bei den Aufnahmen; Vorgabe `<Musikordner>/Podcasts`, Musikordner aus `XDG_MUSIC_DIR` (Umgebung oder `user-dirs.dirs`), sonst `~/Music` – wie beim Aufnahmeordner. | Bisher `$XDG_DATA_HOME/jamplayer/podcasts/<Abo>/`; vorhandene Folgen beim Wechsel nicht verlieren (Pfade in der Datenbank behalten oder verschieben – Rückfrage). |

## Meilenstein Testversion v0.11.0 „Rückmeldungen“ (ab 2026-12-24, Branch testversion-0.11)

Umsetzung der Meldungen des Projektinhabers nach 0.10.0 (BUG-055–057, W1–W6).

| Schritt | Inhalt | Abnahme |
|---|---|---|
| **R1** | *(umgesetzt t11-r1, Rückfragen 485, 486, 490)* **BUG-055 und Schnellinfo (Formular `QFI`):** Die Detailinfo beim Überfahren eines Playlist-Eintrags zeigt Cover und Angaben **des überfahrenen Eintrags** (`prvQFI.FileInfo`, `prvQFI.FileName`, `prvQFI.Mark`), nicht der Wiedergabe; ohne Cover kein fremdes Bild. Befehl `acPlayableFileShowFileInfoAtCursor` (Schnellinfo des Eintrags unter dem Zeiger bzw. des fokussierten) | Test: zwei Einträge mit verschiedenen Covern, Überfahren des nicht spielenden zeigt dessen Cover; M5 und eigener Muster-Skin |
| **R2** | *(umgesetzt t11-r1 mit eigenem Muster-Skin, Rückfragen 487–489; M5 misst das Spec-Team nach)* **BUG-056, Skins M5 (sowie Deep Dark, Messa, sobald vorhanden):** (a) Ausdrucksparser: Vergleiche innerhalb von `AND`/`OR` (`Value > 0 AND Value < 39`, `Value1 = 0 AND Value2 = 2 AND Value3 = 0`) werden abgelehnt – Vorrang der Vergleiche vor `AND`/`OR` herstellen (`docs/spec/` Ausdrücke prüfen, sonst Rückfrage); (b) Quellen `acPlayerRadioCapture.State/Flashing/RecordingFileName`, `acPlayerStop.Flashing`, `acPlayerPauseOnNextTrack.Flashing`, `prvScheduler.Flashing`, `TrayControl.State`, `prvPlayerState.TrackDuration/TrackPosition/TrackSelection`, `prvPlaylistManager.ActivePlaylistName`, `Notificator.Result`, `RadioCaptureStatusHelper.Result`, soweit JamPlayer die Werte hat; (c) Aktionen `TrayControl.MinimizedToTray`, `<Objekt>.Position` als Pin-Schreiben (`ShowHideArt3.Position`), `<Menüobjekt>.ContextMenu` (`NewCustomContextMenu1`); (d) Menüs `pmNewPlaylist`, `pmPlaylistTabs`, `pmTray`, `CopyToClipboardContextMenu` (Übergangsinhalte wie H5c, Spec-Team beobachtet); weitere Einzelfehler aus dem Spec-Vergleich trägt das Spec-Team in BUG-056 nach | `--skin-report` M5: 0 Warnungen, keine nicht unterstützte Aktion; Tests für den Ausdrucksvorrang |
| **R2b** | *(umgesetzt t11-r4, Rückfrage 497)* **BUG-056 Symbolknöpfe:** Ein-Zeichen-Beschriftungen nie zu „…“ kürzen, mittig zeichnen und beschneiden (`skin-text.md` v0.21); Tests anpassen, die das Kästchen nachbilden | M5: Transportknöpfe zeigen Symbole (Sichtprüfung Spec-Team); Test mit eigener Symbolschrift, Knopf 26 px, Schatten Blur 8 |
| **R3** | *(umgesetzt t11-r1, Rückfrage 491)* **BUG-057:** SIGTERM, SIGINT und SIGHUP lösen ein geordnetes Beenden aus wie Schließen über das Fenster (Sitzung speichern, WAL übertragen); zweites Signal beendet sofort. Sichere Kapselung über ein Crate (z. B. `signal-hook` mit Pipe/Iterator; Lizenz prüfen), unser Code bleibt `forbid(unsafe_code)`; gilt für Skin-Oberfläche und Terminal-Wiedergabe | Test: Prozess starten, Änderung, SIGTERM → gespeichert, keine `-wal`/`-journal`-Reste |
| **R4** | *(umgesetzt t11-r4, Rückfragen 492, 493)* **W1, W2 Podcast-Fortschritt und „Gehört“:** Fortschritt je Folge in Prozent im Podcast-Fenster und in der Playlist „Podcasts“ (Spalte bzw. zweite Zeile, z. B. „30 %“, „gehört“); Abspielen aus der Playlist setzt an der gespeicherten Stelle fort (wie im Podcast-Fenster); „gehört“ nur, wenn der Rest unter 30 s bzw. 2 % der Dauer liegt oder manuell markiert; Kontextmenü der Podcast-Einträge in der Playlist: „Als gehört markieren“/„Als nicht gehört markieren“ (setzt Fortschritt auf 100 % bzw. 0) | Tests: Abbruch bei 30 % → 30 %, Fortsetzen; Ende → gehört; manuell |
| **R5** | *(umgesetzt t11-r4, Rückfrage 494)* **W3, W4:** Playlist „Podcasts“ nach Veröffentlichungsdatum sortierbar (auf-/absteigend; Sortiermenü der Playlist, Vorgabe für die Podcast-Playlist: neueste zuerst); Kontextmenü der Playlist unter „Hinzufügen“: „Podcast hinzufügen …“ und „Radiosender hinzufügen …“ (dieselben Dialoge wie bisher) | Tests für Sortierung und Menüeinträge |
| **R6** | *(umgesetzt t11-r4, Rückfrage 495)* **W5:** Einstellungsfenster: Ausgabegerät, Skin und Sprache als Auswahlliste (Dropdown) mit den vorhandenen Werten; Wechsel wirkt wie bisher | GUI-Test: Auswahl öffnen, Wert wählen, übernommen |
| **R7** | *(umgesetzt t11-r4, Rückfrage 496)* **W6 Podcast-Zielordner:** Einstellung „Zielordner für Podcast-Folgen“ wie beim Aufnahmeordner; Vorgabe `<Musikordner>/Podcasts` (Musikordner aus `XDG_MUSIC_DIR` bzw. `user-dirs.dirs`, sonst `~/Music`, gleiche Funktion wie bei Aufnahmen), Unterordner je Abo. Schon heruntergeladene Folgen bleiben, wo sie sind (Pfad steht in der Datenbank) [UNBESTÄTIGT: Vorschlag Spec-Team, bis der Projektinhaber anders entscheidet]; neue Downloads in den neuen Ordner | Tests: Vorgabeordner mit/ohne `XDG_MUSIC_DIR`, alte Folge weiter abspielbar |
| **R2c** | *(umgesetzt t11-r2c, Rückfragen 498–501)* **BUG-055 Nachtrag und BUG-058:** Schnellinfo beim Überfahren von Einträgen einer **nicht spielenden** Playlist (Radio, Podcasts) zeigt den überfahrenen Eintrag (Sender-Logo bzw. Folgen-/Podcast-Bild oder Platzhalter), nie das laufende Cover; ACS4-Startzustand: `PlaylistFrame`/`MusicLibraryFrame` beim ersten Start verborgen, danach je Skin gemerkt | Tests: Titel aus „Default“ spielt, Überfahren in zweiter Playlist mit Sender und Podcast-Folge; Muster-ACS4 mit beiden Frames und Knöpfen `…Visible` → `Action`; Sichtprüfung Messa/Deep Dark durch das Spec-Team |
| **R2d** | *(umgesetzt t11-r2d, Rückfragen 502–503)* **BUG-058 Nachtrag:** kompakte Startgröße von ACS4-Skins = Mindestgröße des Hauptformulars nach `SizeMinimal` (Antwort 500); `AutoHide` mit `AutoHideParentSizeThreshold` muss bei dieser Breite greifen; Umwandlung der Listen-Stile in Layout-Dokumenten (`skin-migration.md` v0.5 §4.7) | Test mit Muster: Mindestbreite < Schwelle → Container verborgen; Sichtprüfung Deep Dark 700×190 durch das Spec-Team |
| **R8** | *(vorbereitet t11-r8, Freigabe durch den Projektinhaber)* **Freigabe 0.11.0** | wie H7; Pakete auch in `/workspace/dist/` |

## Meilenstein Testversion v0.12.0 „Feinschliff“ (ab 2026-12-24, Branch testversion-0.12)

Weitere Meldungen des Projektinhabers nach 0.11.0 (BUG-060–063, W7, W8).

| Schritt | Inhalt | Abnahme |
|---|---|---|
| **S1** *(erledigt)* | **W7 Podcasts ohne Bewertung:** In der Playlist „Podcasts“ (und für Einträge, die Podcast-Folgen sind) wird keine Sternbewertung gezeichnet und keine gesetzt (Klick auf die Sterne ohne Wirkung, Kontextmenü ohne „Bewertung“); ohne Änderung am Skin – JamPlayer lässt den Bewertungsbereich der Zeile leer. Schnellinfo und Infobox einer Folge zeigen ebenfalls keine Bewertung (`…MarkAvailable` = 0) | Tests: Podcast-Playlist ohne Sterne, andere Playlists unverändert |
| **S2** *(erledigt)* | **BUG-061, BUG-062 (Messa):** `PlaylistFrame.Visible` bei eingedockter Playlist ändert die Fensterhöhe wie beim Auf-/Zuklappen (R2c/R2d); Abdocken verkleinert, Andocken vergrößert das Hauptfenster; bei abgedockter Playlist blendet `PlaylistFrame.Visible` deren eigenes Fenster aus/ein (Zustand am Knopf), der Schließen-Knopf der abgedockten Playlist verbirgt sie; keine Meldung „nicht unterstützt“ mehr | Tests mit ACS4-Muster: ausblenden/einblenden, abdocken/andocken, Knopf und Schließen im abgedockten Zustand; Sichtprüfung Messa durch das Spec-Team |
| **S3** *(erledigt)* | **BUG-063 Terminal-Oberfläche:** Bei Sendern laufenden Titel aus den Strom-Metadaten anzeigen (wie Skin-Oberfläche), Sendername daneben; Wechsel des Titels sofort nachführen | Test mit lokalem Mock-Strom (127.0.0.1) mit Titelwechsel |
| **S4** *(erledigt)* | **W8 Playlisten in der Terminal-Oberfläche:** Fußzeile mit Funktionstasten (Stil wie bekannte Terminal-Dateimanager), z. B. F1 Hilfe, F2 Playlist-Menü (Neu, Laden …, Speichern unter …, Umbenennen, Schließen/Löschen), F3 Suchen (wie bisher), F4 Einträge hinzufügen (Datei/Ordner/Adresse über eine einfache Eingabezeile mit Pfad-Vervollständigung per Tab), F5 Sortieren, F7 Neue Playlist, F8 Eintrag entfernen, F10 Beenden; Tab/Umschalt+Tab wechseln die Playlist wie bisher; einfache Auswahl-Dialoge im Terminal; Änderungen wirken auf dieselbe Sitzung wie die Skin-Oberfläche | Tests: Playlist anlegen, umbenennen, laden (M3U/XSPF), speichern, Eintrag hinzufügen/entfernen über Tasten; Fußzeile passt sich der Breite an |
| **S5** *(erledigt)* | **BUG-060 AppImage-Signale:** SIGTERM an die AppImage-PID führt zum geordneten Beenden des Players (z. B. `AppRun` als Skript mit `exec`, sodass der Player den Prozess ersetzt, oder Weiterreichen) | Test im AppImage-Bau bzw. Rauchtest: `kill <AppImage-PID>` → gespeichert |
| **S7** *(erledigt)* | **BUG-064:** Sortierung der Playlist „Podcasts“ bleibt nach „Als gehört markieren“ und jedem Abgleich erhalten | Test: Datum absteigend, Folge markieren, Reihenfolge unverändert |
| **S8** *(erledigt)* | **BUG-066:** Hauptmenü „Musikbibliothek“ schaltet bei eingebetteter Bibliothek den Bereich `MusicLibraryFrame`; ohne Equalizer-Formular öffnet „Equalizer“ ein eigenes Equalizer-Fenster (eigene Zeichnung wie Einstellungen, alle Funktionen des Equalizers), Menüeinträge nicht ausgegraut | Tests mit ACS4-Muster ohne Equalizer-Formular und mit eingebetteter Bibliothek |
| **S9** *(erledigt)* | **BUG-067:** „Vorheriger Titel“ überspringt deaktivierte Einträge (wie „Nächster“) | Test: A, B (deaktiviert), C; von C zurück → A |
| **S10** *(erledigt)* | **BUG-065:** Bibliothekslisten zeichnen Zeilentext mit `RowColorText`, fokussiert/ausgewählt mit `RowColorFocusedText`/`RowColorSelectedText(Inactive)`, Hover mit `RowColorHoveredText` aus der `Style`-Gruppe (bzw. `StyleTreeList`), kein Rückfall auf Schwarz; keine fetten Anfangsbuchstaben ohne aktive Schnellsuche | Test mit umgewandeltem ACS4-Muster (Farben als Wert und als `ID`); Sichtprüfung Messa/Deep Dark durch das Spec-Team |
| **S11** *(erledigt)* | **BUG-068:** Strom in PipeWire als „JAM|Player“ (Symbol, Medienrolle Musik); ohne `unsafe` im eigenen Code; ohne PipeWire unverändert lauffähig | Test: Umgebung/Eigenschaften gesetzt (Einheitentest); Rauchtest mit `pw-dump` bzw. `pactl list sink-inputs`, falls verfügbar |
| **S12** *(erledigt)* | **BUG-069:** richtiges Symbol in der Anwendungsleiste unter Wayland für .deb und AppImage (app_id aller Fenster prüfen; AppImage: `xdg-toplevel-icon-v1` oder abschaltbare Desktop-Integration) | Wayland-Test (`make test-wayland`): app_id gesetzt; Prüfpunkt für den Projektinhaber |
| **S13** *(erledigt)* | **BUG-070:** Kurze Geräteliste (Systemstandard, Soundserver, je Kartenausgang ein lesbarer Eintrag); „Alle ALSA-Geräte anzeigen“ bzw. `--list-devices --all` für den Rest; gespeichertes Gerät bleibt gültig | Tests mit festen Hinweis-Listen (Namen/Beschreibungen wie in BUG-070) |
| **S6** | *(vorbereitet t12-s6, Freigabe durch den Projektinhaber)* **Freigabe 0.12.0** (dazu: Beschriftungen im eigenen Equalizer-Fenster überlappen – „Vorverst.“ abgeschnitten, „11.2k“/„16k“ ineinander; Abstände bzw. Schrift anpassen) | wie R8; Pakete auch in `/workspace/dist/` |

## Meilenstein Testversion v0.13.0 „Skalierung und JAM Dark“ (Freigabe vorbereitet t13-rel, Entscheidungen des Projektinhabers 2026-12-24/25)

Anlass: Projektinhaber nutzt 4K mit 130 % Desktop-Skalierung; JamPlayer zeichnet fest mit 100 % (T1, Rückfrage 128).
Spec: `docs/spec/ui-scaling.md` v0.1 (2026-12-25).

| Schritt | Inhalt |
|---|---|
| **D0a** *(erledigt)* | **BUG-061 Rest:** Abdocken der Playlist verkleinert das Hauptfenster (Andocken vergrößert) wie das Ausblenden |
| **D0b** *(erledigt)* | **BUG-072:** Fensteraktionen wirken auf das Fenster des Knopfs (abgedockte Playlist maximiert sich selbst) |
| **D0d** *(erledigt)* | **BUG-074:** M5 – Playlist durch Ziehen des Reiterkopfs abdockbar; frei werdender Platz geht an den Nachbarbereich (Bibliothek), Hauptfenster behält die Größe, wenn der Bereich nicht am Rand der Höhe liegt |
| **D0c** *(erledigt)* | **BUG-073:** Zustände normal/Hover/gedrückt/deaktiviert/Fokus für alle Bedienelemente der eigenen Oberflächen; zusammen mit D4 (gleiche Zeichenschicht) |
| **D1** *(erledigt, t13-d)* | Skalierungsfaktor je Fenster aus dem Desktop (winit `scale_factor`, Wayland fractional-scale, X11 Xft.dpi/Einstellung), Wechsel zwischen Bildschirmen |
| **D2** *(erledigt, t13-d)* | Einstellung „Skalierung: Automatisch / 100 / 125 / 150 / 175 / 200 %“ |
| **D3** *(erledigt, t13-d; Rückfragen 525, 526)* | Skin-Zeichnen skaliert: Koordinaten, Ränder (9-Slice), Schriften, Fenstergrößen und Andock-Raster; Bildvarianten nach `imageSet`-Regel (kleinste Variante ≥ Ziel-dpi, sonst größte), Zwischenwerte durch Skalieren der gewählten Variante |
| **D4** *(erledigt, t13-d)* | Eigene Oberflächen (Einstellungen, Dialoge, Equalizer, Menüs, Schnellinfo) skaliert |
| **D5** *(erledigt, t13-d; Rückfrage 529)* | Skin-Editor: Vorschau mit wählbarer Skalierung |
| **J1** | **Format `.jamps`** (`jamps-format.md` v0.1): Lesen/Schreiben (Signatur JAMS, Version 1, `JamExtensions`), Laden nach Signatur, Skin-Editor Öffnen/Speichern/Export ACS5, MIME-Typ in den Paketen – *erledigt (t13-j)* |
| **J2** | **Baukette für mitgelieferte Skins:** `themes/<name>/` (Text-XML + SVG) → `make themes` → `.jamps` mit Bildvarianten 96/120/144/192 dpi; Werkzeug in `jam-tools`; SVG-Rasterung als Bau-Abhängigkeit (Wahl als Rückfrage) – *erledigt (t13-j, Rückfragen 518, 519)* |
| **J3** | **Standard-Skin JAM Dark** (`theme-jamdark.md` v0.1): Formulare, Symbole, Farben, Schrift; in Paketen unter `/usr/share/jamplayer/skins`; Standard beim ersten Start – *erledigt (t13-j, Rückfragen 520–522)* |
| **J4** | Abnahme JAM Dark (Bericht 0 Warnungen, GUI-Tests; Spec-Team: ACS5-Export in der Referenzumgebung; Projektinhaber: Sichtprüfung) – *Implementierung erledigt (t13-j): Bericht ohne Warnungen, GUI-Test `jamdark_default_skin`; offen: ACS5-Export in der Referenzumgebung, Sichtprüfung* |
| **D6** *(Tests erledigt, t13-d; Freigabe vorbereitet t13-rel, Prüfliste im README)* | Bildvergleich bei 100 % unverändert; Tests bei 125/130/150/200 %; Freigabe |

## Meilenstein Testversion v0.14.3 (Freigabe vorbereitet t143-n2)

| Schritt | Inhalt |
|---|---|
| **N1** *(erledigt, t143-n1)* | Prüfliste 0.14.2: BUG-106 (Gruppen nach Album), BUG-107/108 (Hervorhebung in der Bibliothek), BUG-109 abgesichert (Dialoge fester Größe), BUG-110/111 (Skin-Editor: Zoom der Vorschau, Ressourcenkette), W-6 (alle Gruppen ein-/ausklappen) |
| **N2** *(erledigt, t143-n2)* | Antwort 545: `RowColorHovered`/`RowColorHoveredText` nur mit Alpha > 0 (`skin-list-controls.md` §3.1); Freigabe 0.14.3: Version, CHANGELOG, metainfo |

## Meilenstein Testversion v0.14.2 (Freigabe vorbereitet t142-n2)

| Schritt | Inhalt |
|---|---|
| **N1** *(erledigt, t142-n1)* | Prüfliste 0.14.1: BUG-100 bis BUG-105 (Lesezeichen, Podcasts, Skin-Editor `.jamps`), Wünsche W-1 bis W-4 (Lautstärkeregler, Datum und Dauer der Folgen, Lesezeichen-Typ, Spaltenköpfe JAM Dark); BUG-099 abgesichert |
| **N2** *(erledigt, t142-n2)* | Antwort 543 (Datum der Folgen in Ortszeit, Format nach Sprache); BUG-099 unter Wayland nachgestellt und behoben (Fenstergröße bei Faktor 2); Freigabe 0.14.2: Version, CHANGELOG, metainfo |

## Meilenstein Testversion v0.14.1 (Freigabe vorbereitet t141-n2)

| Schritt | Inhalt |
|---|---|
| **N1** *(erledigt, t141-n1)* | BUG-095 (M5 abdocken, Muster), BUG-096 (Strg+Ziehen unter Wayland), BUG-097 (Bildlaufleisten), BUG-098 (Ersatzschrift) |
| **N2** *(erledigt, t141-n2)* | BUG-095 mit echtem M5 (SplitView mit einem Kind, §7.14 v0.6), BUG-098 je Zeichen (§3 v0.24), Vermerk BUG-096; Freigabe 0.14.1: Version, CHANGELOG, metainfo |

## Meilenstein Testversion v0.14.0 „Bibliothek“ (Freigabe vorbereitet t14-rel)

| Schritt | Inhalt |
|---|---|
| **N1** *(erledigt, t14-n)* | **BUG-078:** Anzeigename überall „JAM|Player“ (technische Namen bleiben) |
| **N2** *(erledigt, t14-n/t14-n6)* | **BUG-077:** JAM Dark setzt alle Farben und Startzustände selbst; ACS5-Fassung sieht in AIMP aus wie in JamPlayer (ohne Pegel) |
| **N3** *(erledigt, t14-n)* | `make dist` legt `JAMDark-<version>.jamps` zusätzlich als Einzeldatei nach `dist/` (in SHA256SUMS) |
| **N0** *(erledigt, t14-n, t14-n7)* | **BUG-082 Rest (Rückfrage 531):** eingebettete Bibliothek wird beim Start geladen/abgeglichen; Gruppierungswahl wirkt und führt die (übersetzte) Beschriftung nach; Escape schließt Popup-Menüs; Reiter (Local files, Bookmarks, My Clouds, Podcasts) und Spaltenköpfe der Tabelle reagieren in M5 (Nachtrag BUG-082) |
| **N5** *(erledigt, t14-n)* | **BUG-085 Leistung der Bibliothek:** messen (Profil bei 10k/50k/100k Einträgen, eingebettet und eigenes Fenster), dann nur sichtbare Zeilen zeichnen und messen, Abfragen/Sortieren/Gruppieren zwischenspeichern und im Hintergrund, keine Arbeit pro Bild proportional zur Bibliotheksgröße; Zielwerte siehe BUG-085 |
| **N6** *(erledigt, t14-n6)* | **Spaltenköpfe der Bibliothek** (`skin-library.md` §3a, Rückfrage 533): Sortieren per Klick (auf/ab/aus), Filter-Popup je Spalte; JAM Dark `InitialVisible` (Rückfrage 532) |
| **N4** *(erledigt, t13-fix)* | Ergebnisse der Prüfliste 0.13.0 des Projektinhabers |
| **N9** | **Rückmeldungen zur Prüfliste 0.14.0** (vor der Freigabe): BUG-086 (M5 Playlist abdocken), BUG-087 (Bildlaufleisten Bibliothek), BUG-088 (Schrift Skin-Editor), BUG-089 (Wiederandocken durch Ziehen), BUG-090 (Spaltenbreiten), BUG-091 (Über-Dialog friert ein), BUG-092 (Wiederholen/Zufall sofort), BUG-093 (EQ-Vorgabename), BUG-094 (JAM Dark Spektrum) |
| **N8** *(vorbereitet t14-rel)* | Freigabe 0.14.0: Version, CHANGELOG, Prüfliste (jetzt `docs/pruefliste.md`), Lizenzlisten, audit, msrv, `make dist` mit `JAMDark-0.14.0.jamps` |

## Meilenstein Testversion v0.14.3 (ab 2026-12-25, Branch testversion-0.14.3)
Rückmeldungen nach 0.14.2: BUG-106 bis BUG-111, W-6 (Auftrag 0.14.3/N1).
Rückmeldungen Prüfliste 0.14.3: BUG-112 (Farbschemata, NightMode aus dem XDG-Portal), Nachtrag
BUG-106 („Interpret – Album“), W-7 (Bibliotheksfilter je Spaltenart) (Auftrag 0.14.3/N3, t143-n3).
Antworten 548/549: Farbschema-Menü (`CustomContextMenu` als Kontextmenü eines Knopfs), Farben
der Filterliste (`StyleFilterBox`) im Filterdialog, „Zuletzt gespielt“ in Ortszeit (Auftrag
0.14.3/N4, t143-n4).
Prüfliste 0.14.3, zweite Runde: BUG-113 (Filter als Aufklappfeld), BUG-114 (Menüstil
`ColorItem`, Trennlinie, Häkchen-Eintrag), BUG-115 (eigene Fenster des Skins) (Auftrag
0.14.3/N5, t143-n5).
Prüfung mit M5: BUG-116 (Anfangsgröße ohne ScrollView-Inhalt, Lage im Bildschirm,
`InitialVisible`, Elternfenster unter Wayland), BUG-117 (Symbolzeichen ohne Ersatzschrift,
`BlendingModeOpacity`), Antworten 550/551 (Auftrag 0.14.3/N6, t143-n6).
BUG-118 (Knöpfe im ScrollView von „Skin Settings“, gebundene Zähler nehmen geschriebene
Positionen an) (Auftrag 0.14.3/N7, t143-n7); Ursache mit echtem M5: `HitTestMode` 2 des
Rahmen-Panels (Auftrag 0.14.3/N8, t143-n8).
Prüfliste 0.14.3, dritte Runde: BUG-119 (getrennte Schnellsuchen), BUG-120 (Selawik für Segoe
UI), BUG-121 (keine Doppeleinträge im Menü), BUG-122 (feste Formulare keine Fenster,
Rechtsklick auf das Cover), BUG-123 (`BlendingModeOpacity` nur mit Modus), BUG-124 (ScrollView-
Regel nur in eigenen Fenstern) (Auftrag 0.14.3/N9, t143-n9).
BUG-123 Nachtrag (Deckkraft immer, `acPlayerStopAtEnd.Action` mit Titel), Kompatibilität Runde 1:
BUG-127 (BB-Codes, Verweise), BUG-128 (`Theme:`-Objekte), Formatgrenzen aufgelistet; BUG-125/126
offen (Auftrag 0.14.3/N10, t143-n10).
BUG-125 (Startsichtbarkeit nach `InitialVisible`, `SizeMinimal` des Dock-Bereichs zählt),
BUG-129 (`FindObject` über Formulargrenzen), BUG-131 (`TextFormat`, `%UserTemplate4/5`, Marquee);
BUG-126/130 offen (Daten erfragt) (Auftrag 0.14.3/N11, t143-n11).
BUG-130 (gleiche Zeilen nur mit Rändern), Nachträge 555/558, ACS3-Vergleichstest; BUG-126 mit
Anhang A nicht nachgestellt (Rückfrage 566) (Auftrag 0.14.3/N12, t143-n12).
Diagnosewerkzeug `jam-theme layout`/`res` für die Ist-Werte zu BUG-126/130 (mit `fram`/`ifam`),
BUG-126 behoben (`SizeMaximal` 0 = frei auch bei `AllowResizeBy…` = False) (Auftrag 0.14.3/N13,
t143-n13).
BUG-130 (Farbfläche nur mit `ifam` X = Y, v1.12), BUG-132 (`%UserTemplate1–3`), BUG-133
(Wellenform-Leiste als Fläche mit Fortschritt, Übergang), BUG-129 Rest (Layout-Elemente anderer
Formulare, `Color.ID`); `layout --playing` mit Bindungen und Providern (Auftrag 0.14.3/N14,
t143-n14).
BUG-129 Rest 2 (Elementnamen ab dem Laden in jedem Formular), BUG-133 `Waveform.Offsets`
geprüft, Umwandlung schreibt `ifam` wie die Referenz (Antwort 569) (Auftrag 0.14.3/N15, t143-n15).
BUG-134 (Kontextmenü-Umschalter an den Eltern), BUG-135 (`ApplySkin` über den Namen), BUG-136
(gemeinsame Bildlaufleiste `jam_ui::listbar` in fünf Listen), W-8 (JAM Dark „recording“) (Auftrag
0.14.3/N16, t143-n16).
BUG-137 Teil 1: Layout-Umschaltung per Skript (`Tag`, Zählerskript ohne Binding, Formular-Objekte
mit `Visible`/`RegisterInMenu`/`Dock`/`Undock`, `Restriction`, `WindowState`, `Width`/`Height` = 1),
`jam-theme layout --counter`; Teil 2: eigenes Fenster für per Skript abgedockte Formulare außer der
Playlist (Auftrag 0.14.3/N17, t143-n17).
BUG-137 Teil 2: eigenes Fenster für per Skript abgedockte Formulare (Größe Dock-Bereich +
`ContentExtends`, mittig über dem Hauptfenster, Schließen blendet aus, gemerkt je Skin), `jam-theme
layout` mit Fenstergröße (Auftrag 0.14.3/N18, t143-n18).
BUG-137 Nachtrag: Mindestgröße bei der Zielgröße (AutoHide), abgedockte Bibliothek mit Daten und
Bedienung (Auftrag 0.14.3/N19, t143-n19).
BUG-139 (Zugriffe auf nil übergehen), BUG-138 nicht nachstellbar – `Switch` mit `OnClick` geht
(Rückfrage 571), `jam-theme layout` mit Ereignis-Handlern (Auftrag 0.14.3/N20, t143-n20).
BUG-140/141 und „erster Klick“ mit Mustern nicht nachgestellt, Tests als Absicherung, Ist-Werte
erfragt (Rückfragen 572, 573) (Auftrag 0.14.3/N21, t143-n21).
BUG-141 Rahmen-Panel mit Varianten/Einfärben und BUG-140 `Dock` auf angedockte Playlist im
Muster ohne Fehler; `res` mit Deckkraft der 9-Slice-Mitte, `preview --hide` (Auftrag 0.14.3/N22,
t143-n22).
BUG-141 behoben: Zwischenspeicher skalierter Bildteile prüft den Inhalt (kurzlebige eingefärbte
Kopien bekamen sonst fremde Teile), eingefärbte Bilder mit dpi-Variante (Auftrag 0.14.3/N23,
t143-n23).
BUG-142: nach der Layout-Umschaltung per Skript mindestens die Mindestgröße des neuen Layouts,
auch ohne Größenwunsch des Skripts (Auftrag 0.14.3/N24, t143-n24).
BUG-142 Nachtrag: Größe des Hauptfensters gegen die vom Fenstersystem bestätigte Größe
(`WindowContent::surface_resized`), Anforderung bis zur Bestätigung wiederholt; X11-GUI-Test
(Auftrag 0.14.3/N25, t143-n25).
BUG-143: Equalizer-Fenster des Skins beim ersten Start nach `InitialVisible`, erste Lage nach
`Placement` value 2; BUG-144 Einzelbildgruppen nach §5 v0.11 (Auftrag 0.14.3/N26, t143-n26).
BUG-145: Dock-`SizeMinimal` zählt nicht (Regel aus N11 zurückgenommen, Antwort 559 berichtigt);
`Placement` value 2 nach Messung (Auftrag 0.14.3/N27, t143-n27).
BUG-146: abgedockte Bibliothek (Classic) ganz bedienbar – übrige Ereignisse an das abgedockte
Formular (Auftrag 0.14.3/N28, t143-n28).

## Meilenstein Testversion v0.15.0 „Skin-Editor“ (geplant, festgelegt 2026-12-25 mit dem Projektinhaber)
Ausbau des Skin-Editors nach dem Funktionsumfang, den der öffentliche Blogbeitrag zum Skin-Editor
von AIMP 5 (aimp.ru/blogs/?p=1054, März 2021) beschreibt (nur als Funktionsliste, eigene Umsetzung,
eigene Bedienung; was der Editor schon kann – Strukturfilter, ungenutzte Ressourcen, Duplizieren,
Formulare klonen, Rückgängig – bleibt). Reihenfolge, Ressourcen zuerst (passt zu BUG-111):
1. **Ressourcen:** Verweise verfolgen (Element → Verzeichniseintrag → Ressource → Bildsatz → DPI-
   Varianten, ungenutzte grau), Abhängigkeiten einer Ressource suchen, Ressource ersetzen (in Skripten
   nicht möglich, Hinweis), reine Verweis-Ressourcen ausblendbar.
2. **Inspektor/Struktur:** Reiter „Eigenschaften“/„Ereignisse“; Hervorhebungsfarben für Einträge,
   je Skin-Projekt gespeichert; „Spezial kopieren“ mit Auswahl der Eigenschaftsgruppen; Einfügen
   benennt bei Namenskonflikten um und richtet Bindungen auf die Kopien aus.
3. **Textur-Editor:** Textur skalieren; Transparenz der Hintergrundfarbe; aktuelles Vorschaubild in die
   Zwischenablage; Umwandlung PARGB → ARGB für Bilder aus fremden Programmen; alle Auflösungen einer
   Textur gemeinsam importieren/exportieren.
4. **Sonstiges:** Bildschirmfoto der Vorschau als PNG (mit Transparenz); Arbeitsfläche mit
   durchscheinender Farbe und Schachbrett; Gruppen für eigene Datenquellen; eingebaute Hilfe zu allen
   Datenquellen, Zugriffspunkten und Skriptfunktionen (aus docs/spec, eigene Texte).
Spec-Arbeit (Spec-Team) je Punkt vor der Umsetzung; Prüfliste je Runde.
