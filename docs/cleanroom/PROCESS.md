# Cleanroom-Prozess

Ziel: Kompatibilität mit AIMP (Verhalten, Skins, Playlist-/Konfigurationsformate) ohne
Übernahme von geschütztem Code oder geschützten Assets.

## Rollen

| Rolle | Darf | Darf nicht |
|---|---|---|
| **Spec-Team (Analyse)** | AIMP unter Wine *benutzen*, Verhalten beobachten, Screenshots/Messungen erstellen, eigene Test-Skins mit dem offiziellen Skin-Editor bauen, Dateiformate von **selbst erzeugten** Dateien als Datenstrom analysieren (Hexdump, Entropie, Strukturvergleich), öffentliche Doku/Blog/Hilfe lesen | Code aus `crates/`/`apps/` schreiben; Binärcode disassemblieren/dekompilieren; Code-Schnipsel in Specs übernehmen |
| **Implementierungs-Team** | `docs/spec/**` und öffentliche, nicht-AIMP-Quellen lesen; Code schreiben; Rückfragen an das Spec-Team als Issue stellen | AIMP-Binärdateien, -Installationen oder Rohanalysen einsehen |
| **Review/Kontrolle** | Specs auf „keine Ausdrucksform des Originals“ prüfen, Herkunft jeder Spec dokumentieren | – |

Bei Einsatz von KI-Agenten gilt dieselbe Trennung: getrennte Sitzungen für Spec und Implementierung;
der Implementierungsagent erhält nur `docs/spec/**`.

## Regeln
1. Jede Spec in `docs/spec/` nennt ihre **Quellen** (Beobachtung, Testdatei-ID, öffentliche URL) und Datum.
2. Specs beschreiben *Was* (Felder, Semantik, Verhalten), nie *Wie AIMP es intern tut*.
3. Testfixtures: nur selbst erstellte Dateien (`testdata/own/`) mit Herkunftsvermerk. Fremde Skins
   aus dem Katalog dürfen lokal zum Kompatibilitätstest benutzt, aber **nicht** eingecheckt werden
   (`testdata/thirdparty/` ist in `.gitignore`).
4. Lizenzbedingungen (EULA) von AIMP und AIMP Skin-Editor werden vor Beginn der Formatanalyse
   rechtlich geprüft (siehe PLAN.md, Risiko R1). Bis dahin: nur öffentliche Informationen.
5. Unsicherheiten in Specs werden mit **[UNBESTÄTIGT]** markiert.
