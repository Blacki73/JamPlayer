# JamPlayer

Skinfähiger Audioplayer für Linux in reinem Rust – eine **Cleanroom-Neuimplementierung**
des Funktionsumfangs von AIMP, inklusive Unterstützung der originalen AIMP-Skins
(ACS3/ACS4/ACS5) und eines eigenen Skin-/Theme-Editors.

Lizenz: [GPL-3.0-or-later](LICENSE).

> JamPlayer ist ein unabhängiges Projekt und steht in keiner Verbindung zu AIMP
> oder dessen Entwicklern. „AIMP“ wird nur zur Beschreibung der Kompatibilität genannt.

Status: **Phase 3 – Playlists** (Wiedergabe mit Playlists, DSP und Wiedergabemodi über die
Kommandozeile, noch ohne Skin-Oberfläche). Plan: [docs/PLAN.md](docs/PLAN.md) ·
Cleanroom-Regeln: [docs/cleanroom/PROCESS.md](docs/cleanroom/PROCESS.md) ·
Build: [BUILD.md](BUILD.md)

## Struktur

```
apps/jamplayer         Player (Binary)
apps/jam-skin-editor   Skin-/Theme-Editor (Binary)
crates/jam-core        Typen, Ereignisbus, Konfiguration
crates/jam-audio       Decoder, Pipeline, Ausgabe
crates/jam-dsp         EQ, Effekte, ReplayGain, Crossfade
crates/jam-tags        Tags & Cover
crates/jam-playlist    Playlists, Wiedergabereihenfolge, Queue, CUE, Playlist-Formate
crates/jam-session     Wiedergabesitzung (Player + Playlists + Navigation)
crates/jam-library     Musikbibliothek
crates/jam-skin-format Skin-Container (Cleanroom)
crates/jam-skin-engine Skin-Objektmodell, Provider, Bindings, Skripte
crates/jam-render      2D-Rendering, Fenster, Eingabe
crates/jam-net         Radio, Aufnahme, Scrobbling, Podcasts
crates/jam-tools       Konverter, CD-Grabber, Scheduler
crates/jam-plugin-api  Plugin-Schnittstelle
docs/spec              Spezifikationen (Spec-Team, Cleanroom)
```
