# CLAUDE.md

Verbindliche Projektregeln stehen in **AGENT.md** – zuerst lesen.

## Kurzfassung
- Ziel: JamPlayer, Cleanroom-Neuimplementierung von AIMP in Rust für Linux (Plan: `docs/PLAN.md`).
- Build/Test ausschließlich über `make` (`make ci` vor jedem Commit). Details: `BUILD.md`.
- Vor Fehlerbehebungen und größeren Änderungen `BUGS.md` lesen und pflegen.
- Vor Änderungen `docs/projektumwandlung-protokoll.txt` lesen, danach Eintrag ergänzen.
- Installierte Systempakete im `Containerfile` nachtragen.
- Git: Agenten dürfen nur committen, Branches anlegen und Versions-Tags (`v<version>`) setzen.
  **Nicht pushen** (auch keine Tags) – das macht der Projektinhaber.

## Cleanroom (nicht verhandelbar, siehe `docs/cleanroom/PROCESS.md`)
- **Kein Reverse Engineering der AIMP-Programmdateien** (EXE/DLL/Plugins/Skin-Editor): kein Disassemblieren,
  kein Dekompilieren, keine Debugger/Tracer, keine Hooks, keine Speicherabbilder, keine Ressourcen-Extraktion,
  keine Informationen Dritter, die darauf beruhen. Details: Grundregel in `docs/cleanroom/PROCESS.md`.
- Kein Einsehen von AIMP-Quellcode oder SDK-*Code*.
- Implementierung nur auf Basis von `docs/spec/**`, öffentlicher Doku und beobachtbarem Verhalten.
- Keine fremden Skins/Assets ins Repo; Testdaten nur selbst erstellt (`testdata/own/`).
- Name „AIMP“ nicht als Produktname, Crate-Name oder Logo verwenden.

## Code-Konventionen
- Workspace: `crates/*` (Bibliotheken), `apps/*` (Binaries); Präfix `jam-`.
- `#![forbid(unsafe_code)]` als Standard; Ausnahmen nur in klar abgegrenzten FFI-Modulen mit Begründung.
- Reines Rust bevorzugt; C-Abhängigkeiten nur für Systemschnittstellen (ALSA/PipeWire), dokumentiert in `docs/PLAN.md`.
