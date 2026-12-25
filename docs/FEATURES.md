# Funktionsumfang (Referenz: AIMP 5.40, öffentliche Feature-Seite, Stand 2026-12-11)

Status: ☐ offen · ◐ teilweise · ☑ fertig. Phase = Phase in `docs/PLAN.md`.

## Wiedergabe & Klang
| Funktion | Phase | Status |
|---|---|---|
| Formate über symphonia: MP1/2/3, AAC-LC (M4A/M4B/ADTS), ALAC, FLAC, Ogg Vorbis, WAV, AIFF, CAF, MKA/WebM (mit diesen Codecs) | 1 | ☑ (MP3, FLAC, Vorbis, WAV automatisch getestet) |
| Formate offen: OPUS, SPX, HE-AAC/AAC+, APE, WV, MPC, TTA, TAK, OFR, WMA, AC3, DTS, DSF/DFF, AA3/AT3/OMA, MIDI/RMI | 9 | ☐ |
| Tracker: MOD, XM, IT, S3M, MTM, UMX, MO3, MDZ/ITZ/S3Z/XMZ | 9 | ☐ |
| CUE-Sheets | 3 | ☑ |
| Audio-CD (CDA) | 8 | ☐ |
| 32-Bit-Float-Pipeline, Resampling auf Geräterate (FFT, rubato) | 1 | ☑ |
| 64-Bit-Pipeline, bis 768 kHz, Ausgabe in Quellrate (bit-perfect) | 2 | ☐ |
| Ausgabe ALSA (über deren Plugins auch PipeWire/PulseAudio), Geräteauswahl | 1 | ◐ (Echtzeit auf echter Hardware noch ungetestet) |
| Native PipeWire-/PulseAudio-Ausgabe; Exklusivmodus (ALSA hw) als Pendant zu WASAPI exclusive | 2 | ☐ |
| Gapless (auch mit Resampling), sample-genaues Springen, Pause, Stopp, Weiter | 1 | ☑ |
| Ein-/Ausblenden bei Pause/Start, Entknacksen bei Seek/Stopp/Weiter, Crossfade, Pause zwischen Titeln, Stilleentferner | 2 | ☑ (Standardzeiten [UNBESTÄTIGT]) |
| 20-Band-EQ (31 Hz–22 kHz, ±15 dB, Vorverstärkung, Überlappungsausgleich), eigene Presets | 2 | ☑ (Bandraster/Bereich des Originals [UNBESTÄTIGT]; 0.3-U5: bedienbar im Equalizer-Fenster des Skins mit Ein/Aus, Balance, Voreinstellungen, in der Sitzung gespeichert) |
| Import von EQ-Presets des Originals, Auto-EQ | 2/6 | ☐ (Dateiformat braucht Spec) |
| Effekte: Reverb, Flanger, Chorus, Echo, Bass, Enhancer, Voice Remover (sofort wirksam) | 2 | ☑ (Parameterbereiche [UNBESTÄTIGT]) |
| Effekte: Tempo (WSOLA), Tonhöhe (±12 Halbtöne), Geschwindigkeit, sofort wirksam | 2 | ☑ (Bereiche [UNBESTÄTIGT]) |
| Lautstärke-Kennlinien linear / logarithmisch / Loudness, gleitende Änderung, Begrenzer | 2 | ☑ |
| ReplayGain (Titel/Album, Vorverstärkung, Ersatzwert, Übersteuerungsschutz per Peak), sofort wirksam | 2 | ☑ |
| Peak-Normalisierung ohne Tags (Analyse der Datei) | 7/8 | ☐ (braucht Hintergrundanalyse) |
| Kanalzuordnung nach Lautsprecherpositionen (bis 7.1, ITU-Downmix, WAVE→ALSA-Reihenfolge), Mono, L/R tauschen, LFE einmischen | 2 | ☑ (freie Zuordnungstabelle wie im Original: [UNBESTÄTIGT], braucht Spec) |
| DSP-Plugin-Kette (Reihenfolge änderbar), nur Linux-Plugins: LV2/VST3, native `.so` | 10 | ☐ |

## Playlists & Bibliothek
| Funktion | Phase | Status |
|---|---|---|
| Mehrere Playlists (anlegen, umbenennen, duplizieren, verschieben), Sperren, Sortieren (natürlich), Mischen, Duplikate/fehlende entfernen | 3 | ☑ (Modell) |
| Gruppierung und Anzeige per Vorlage, 1-/2-zeilige Ansicht | 3/5 | ◐ (Vorgabevorlagen 2-zeilig, Gruppen nach Ordner, Zuklappen; eigene Vorlagen fehlen) |
| Playlist-Bedienung im Skin: Mehrfachauswahl, Tasten, Entfernen, Umsortieren per Ziehen, Bildlauf | 5 | ◐ (0.3-U2, Kontextmenü 0.3-U3, Schnellsuche 0.4-V4; Registerkarten fehlen) |
| Suche (in einer und über alle Playlists) | 3 | ☑ |
| Warteschlange (mit „nach Warteschlange anhalten“), Lesezeichen, „nach diesem Titel anhalten“ | 3 | ☑ |
| Wiedergabemodi: Wiederholen (aus/Titel/Playlist), Zufall in Runden, Zurück über Verlauf | 3 | ☑ |
| CUE-Titel abspielen (sampelgenaue Abschnitte, lückenlos), Export als Verweis auf das Sheet | 3 | ☑ |
| Ordner rekursiv hinzufügen (CUE-Sheets ersetzen ihre Abbilddatei) | 3 | ☑ |
| Vorläufige Terminal-Oberfläche (Registerkarten, Liste, Suche, Warteschlange, Sperre, Modi) – Ersatz bis zur Skin-Oberfläche | 3 | ☑ |
| Sitzung speichern/fortsetzen (Playlists, Position, Modi, Warteschlange, Lesezeichen, Einstellungen) | 3 | ☑ (eigenes JSON-Format; Konfigurationsformat des Originals: Phase 6, braucht Spec) |
| Import/Export M3U/M3U8/PLS/XSPF, Import CUE (Codepage-Fallback, relative Pfade) | 3 | ☑ |
| AIMP-Playlist-Format (AIMPPL4) | 3 | ☐ (braucht Spec aus eigenen Beispieldateien) |
| Musikbibliothek, Statistik, Bewertung, Auto-Bewertung | 7 | ☐ |
| Smart-Playlists (DB oder Ordner, Filter, Gruppierung) | 7 | ☐ |
| Cloud-Quellen (WebDAV, weitere Anbieter) | 11 | ☐ |
| Podcasts | 11 | ☐ |

## Skins & Oberfläche
| Funktion | Phase | Status |
|---|---|---|
| ACS5-Skins laden | 4 | ◐ (Container/Ressourcen lesbar und schreibbar: `jam-skin-format`; Engine fehlt) |
| ACS3/ACS4-Skins laden (inkl. Umwandlung in ACS5) | 4 | ◐ (ACS2/ACS3/ACS4 lesbar, Bilder nach ACLIMG32 umwandelbar, Schreiben als ACS5; Engine fehlt) |
| Skin-Engine: alle Elementklassen, Provider, Bindings, Skripte | 5 | ☐ |
| Hi-DPI (100–200 %), Animationen, Masken, Blur, Cover-Anzeige | 5 | ◐ (0.13-D1–D6: Skalierung 100–300 % aus dem Desktop bzw. Einstellung/`--scale`, Bildsatz-Varianten, scharfe Schrift; Animationen, Blur offen) |
| Visualisierungen | 5 | ◐ (0.3-U4: `SpectrumDisplay` mit FFT, Bändern, Abfall und Spitzen, `EqualizerDisplay`-Kurve; 0.4-V4: `WaveformDisplay`, eingebaute Visualisierung in `VisualDisplay` (Spektrum, Oszilloskop); Vollbild-Visualisierungen fehlen) |
| Menüs aus der Skin-Gruppe `menu`: Kontextmenü der Playlist, Hauptmenü (Skinwechsel, Vordergrund), Playlist-Liste; Dateiauswahl (Portal, zenity, kdialog) | 6 | ◐ (0.3-U3; Dateiinfo seit 0.4-V2; unter Wayland Popups am Fenster seit 0.4-V6; weitere Befehle, Bildlauf langer Menüs fehlen) |
| Andocken/Transformer-Skins, Mini-Player, Tray | 6 | ◐ (0.3-U6: Größe am Rand, Ablösen/Andocken der Playlist, Einrasten, gemeinsames Verschieben, Lagen in der Sitzung; 0.4-V1: Symbol im Infobereich mit Menü, Zeigen/Verstecken, Mausrad-Lautstärke, Schließen in den Infobereich; 0.4-V3: Infobox, Schnellinfo und Tray-Steuerung aus den Formularen des Skins, Pegelanzeigen; 0.4-V6: Menüs und Schnellinfo unter Wayland als Popups am Fenster; Transformer, Mini-Player offen) |
| Lokale & globale Hotkeys, MPRIS | 6 | ◐ (MPRIS 2 seit 0.3-U1: Steuerung, Metadaten, Lautstärke, Position, Medientasten über den Desktop; lokale Tastenkürzel seit 0.3-U3, belegbar seit 0.4-V5 (Dialog „Einstellungen“, Konflikte gemeldet); globale Kürzel seit 0.4-V1 über das XDG-Portal `GlobalShortcuts`, Tasten legt der Desktop fest, erneut anfragbar seit 0.4-V5) |
| Einstellungsdialog (Wiedergabe, Oberfläche, Tastenkürzel, Über) | 6 | ◐ (0.4-V5: eigenes Fenster im Stil der Dateiinfo, `settings.json` neben der Sitzung; Ausgabegerät erst beim nächsten Start; Einstellungsdialoge als Skin-Elemente offen) |
| Eine Instanz (weiterer Aufruf übergibt Dateien), Fensterbild, Desktop-Kennung | 6 | ☑ (0.3-U1; `--new-instance`) |
| Mehrsprachigkeit | 6 | ◐ (0.4-V5: eigene Sprachdateien Deutsch/Englisch für Skin-Oberfläche, Dialoge, Infobereich, Terminal-Oberfläche und Hilfe; Vorgabe aus `LANG`, Wahl im Dialog; Zeilenmodus und Fehlersuche-Hinweise nur Deutsch; Sprachdateien des Originals nicht) |
| Skin-/Theme-Editor (Struktur, Inspektor, Ressourcen, Texturen, Skripte, Export ACS5) | 12 | ☐ |

## Werkzeuge & Netz
| Funktion | Phase | Status |
|---|---|---|
| Tag-Editor (ID3v1/v2, APE, Vorbis, MP4; Batch, Umbenennen, Auto-Nummerierung, ReplayGain, BPM, Kapitel/CUE) | 8 | ◐ (0.4-V2: Dateiinfo-Fenster mit F4/Kontextmenü: Tags Titel … Kommentar und Liedtext bearbeiten und speichern über `lofty` mit Prüfung von Größe/Zeit, technische Daten, Cover, Blättern; Batch, Umbenennen, Nummerierung, Wellenform-Karte offen) |
| Konverter (multithreaded, 3 Modi, Encoder FLAC/WAV/OGG/OPUS/MP3/…, externe CLI-Encoder) | 8 | ☐ |
| CD-Grabber | 8 | ☐ |
| Scheduler & Wecker | 8 | ☐ |
| Internetradio inkl. Aufnahme | 11 | ☐ |
| Scrobbling: Last.fm, Libre.fm, ListenBrainz | 11 | ☐ |
| Plugin-System | 10 | ☐ |
