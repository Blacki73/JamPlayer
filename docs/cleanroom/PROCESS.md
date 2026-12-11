# Cleanroom-Prozess

Ziel: Kompatibilität mit AIMP (Verhalten, Skins, Playlist-/Konfigurationsformate) ohne
Übernahme von geschütztem Code oder geschützten Assets.

## Grundregel: kein Reverse Engineering der AIMP-Programme

Die Programmdateien von AIMP werden **in keiner Form** analysiert. Das gilt für alle Teams, alle
Agenten und alle Versionen. Programmdateien sind `AIMP.exe`, alle DLLs, Plugins, der Skin-Editor
und Installer.

Verboten:
- Disassemblieren und Dekompilieren (z. B. Ghidra, IDA, Binary Ninja, radare2/rizin,
  Delphi-Decompiler wie IDR/DeDe, `objdump -d`)
- Debugger, Tracer oder Profiler an AIMP-Prozessen (z. B. x64dbg, gdb, `strace`/`ltrace` an Wine-Prozessen,
  `WINEDEBUG=+relay`)
- Speicherabbilder, API-Hooking, DLL-Injection, Patchen von Programmdateien
- Extrahieren und Auswerten von Ressourcen, Strings oder Formularen *aus* den Programmdateien
- Nutzung von Informationen Dritter, die erkennbar auf Dekompilierung oder Disassemblierung
  beruhen, auch wenn sie öffentlich zugänglich sind

Erlaubt:
- AIMP und den Skin-Editor unter Wine als normaler Anwender **benutzen** und das sichtbare Verhalten
  beobachten (Screenshots, Bildschirmaufnahmen, Messung von Audio-Ausgaben)
- **Datendateien** analysieren, die die Programme lesen oder schreiben: Skins (ACS3/4/5, auch die
  darin enthaltenen kompilierten Skripte als Dateiformat), Playlists, Konfiguration, Presets.
  Dazu zählen Hexdump, Strukturvergleich und Variantenvergleich zwischen selbst erzeugten Dateien.
  Der Projektinhaber hat am 2026-12-11 ausdrücklich bestätigt, dass Skin-Dateien einschließlich der
  kompilierten Skripte und Ausdrücke als Daten analysiert werden dürfen.
- Öffentliche Dokumentation: Skin-Editor-Hilfe, Blog, Foren, SDK-*Dokumentation*

Im Zweifel gilt etwas als verboten, bis der Projektinhaber es freigibt.

## Rollen

| Rolle | Darf | Darf nicht |
|---|---|---|
| **Spec-Team (Analyse)** | AIMP unter Wine *benutzen*, Verhalten beobachten, Screenshots/Messungen erstellen, eigene Test-Skins mit dem offiziellen Skin-Editor bauen, Dateiformate von **selbst erzeugten** Dateien als Datenstrom analysieren (Hexdump, Entropie, Strukturvergleich), öffentliche Doku/Blog/Hilfe lesen | Code aus `crates/`/`apps/` schreiben; Binärcode disassemblieren/dekompilieren; Code-Schnipsel in Specs übernehmen |
| **Implementierungs-Team** | `docs/spec/**` und öffentliche, nicht-AIMP-Quellen lesen; Code schreiben; Rückfragen an das Spec-Team als Issue stellen | AIMP-Binärdateien, -Installationen oder Rohanalysen einsehen |
| **Review/Kontrolle** | Specs auf „keine Ausdrucksform des Originals“ prüfen, Herkunft jeder Spec dokumentieren | – |

Bei Einsatz von KI-Agenten gilt dieselbe Trennung: getrennte Sitzungen für Spec und Implementierung;
der Implementierungsagent erhält nur `docs/spec/**`.

## Regeln
1. Jede Spec in `docs/spec/` nennt ihre **Quellen** (Beobachtung, Testdatei-ID, öffentliche URL) und Datum
   und bestätigt, dass keine Quelle auf der Analyse von AIMP-Programmdateien beruht (siehe Grundregel).
2. Specs beschreiben *Was* (Felder, Semantik, Verhalten), nie *Wie AIMP es intern tut*.
3. Testfixtures: nur selbst erstellte Dateien (`testdata/own/`) mit Herkunftsvermerk. Fremde Skins
   aus dem Katalog dürfen lokal zum Kompatibilitätstest benutzt, aber **nicht** eingecheckt werden
   (`testdata/thirdparty/` ist in `.gitignore`).
4. Zulässig sind alle öffentlich verfügbaren Informationen (Entscheidung vom 2026-12-11, siehe
   PLAN.md §6): Doku, Skin-Editor-Hilfe, Foren, Blogs, SDK-Dokumentation sowie die Analyse von
   Skin-, Playlist- und Konfigurations*dateien* als Daten. Weiterhin verboten: Disassemblieren oder
   Dekompilieren von AIMP-Programmcode und das Kopieren von Code aus dem AIMP-SDK.
5. Unsicherheiten in Specs werden mit **[UNBESTÄTIGT]** markiert.
6. Referenzumgebung (AIMP unter Wine, eigener Container) und ihre Zusatzregeln:
   `docs/cleanroom/REFERENZUMGEBUNG.md`.
7. KI-Implementierungsagenten arbeiten in einem eigenen Git-Worktree (ohne nicht eingecheckte
   Daten wie `testdata/thirdparty/`) mit der Anweisung, nur `docs/spec/**` als Formatquelle zu
   lesen; Rückfragen an das Spec-Team gehen nach `docs/cleanroom/rueckfragen.md`
   (Entscheidung des Projektinhabers vom 2026-12-11).
