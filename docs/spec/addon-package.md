# Spec: Add-on-Pakete `.aimppack` (v0.1)

**Stand:** 2026-12-24 · Spec-Team · Entwurf

## Quellen
- AIMP-SDK 5.40, Dokumente „AIMP Addon Package“ und „Integration of CLI-encoders“, in eigenen Worten
  (`docs/cleanroom/PROCESS.md` 4a).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien.

**Ziel:** JamPlayer kann Skins aus Add-on-Paketen installieren, die Skin-Seiten zum Herunterladen
anbieten. Plugins (Windows-Bibliotheken) und Symbolsätze werden **nicht** installiert (PLAN §6).

## 1. Aufbau
Ein Add-on-Paket ist ein ZIP-Archiv mit der Endung `.aimppack` (oder `.zip`).

- **Skin oder Symbolsatz:** genau **eine** Datei im Wurzelverzeichnis des Archivs; bei einem Skin eine
  `.acs*`-Datei, bei einem Symbolsatz eine Windows-Bibliothek.
- **Plugin:** ein Ordner mit dem Namen des Plugins, darin die 32-Bit-Dateien und Begleitdateien, die
  64-Bit-Dateien im Unterordner `x64`, Sprachdateien unter `Langs`.
- **Externer Kodierer** (Sonderfall eines Plugin-Pakets): statt einer Bibliothek eine XML-Beschreibung
  `enc_*.xml` im Ordner (Kodierer liest WAV über die Standardeingabe im Strom-Modus; Vorgaben mit
  Platzhaltern in der Befehlszeile). Für JamPlayer nur von Belang, falls später Kodierer-Beschreibungen
  importiert werden sollen [nicht geplant; Windows-Programme].

## 2. Verhalten in JamPlayer
1. „Skin installieren …“ und Ziehen einer `.aimppack`/`.zip` auf das Fenster bzw. die Skin-Auswahl:
   - Archiv enthält genau eine Datei `*.acs5` oder `*.acs4` im Wurzelverzeichnis → in das Skin-Verzeichnis
     (`$XDG_DATA_HOME/jamplayer/skins`) kopieren, Liste aktualisieren, auf Wunsch anwenden.
   - `.acs3`/`.acs2` → installieren wie bisher, mit dem Hinweis auf eingeschränkte Unterstützung
     (Entscheidung 2026-12-24: Entwicklung auf ACS5/ACS4 beschränkt).
   - Plugin-, Kodierer- oder Symbolsatz-Paket → Meldung „Dieses Paket enthält ein AIMP-Plugin; Plugins
     für Windows werden nicht unterstützt.“, nichts installieren.
   - Sonst (mehrere Dateien im Wurzelverzeichnis, leer, kein ZIP) → Meldung „Kein gültiges Add-on-Paket“.
2. Schutz: Pfade mit `..`, absolute Pfade und Verknüpfungen nicht entpacken; Größenobergrenze wie für
   Skins (H2); vorhandene Datei gleichen Namens nur nach Rückfrage ersetzen.

## Testfälle (synthetisch)
1. ZIP mit `Test.acs5` im Wurzelverzeichnis → installiert.
2. ZIP mit Ordner `plug\plug.dll` → Plugin-Meldung, nichts installiert.
3. ZIP mit zwei `.acs5` im Wurzelverzeichnis → „Kein gültiges Add-on-Paket“.
4. ZIP mit Eintrag `../x.acs5` → abgelehnt.
