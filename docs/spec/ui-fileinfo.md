# Spec: Dateiinfo-Fenster

**Zweck:** Inhalt und Aufbau des Fensters „Dateiinfo“ (Kontextmenü der Playlist, F4).
Grundlage für Schritt V2 der Testversion 0.4 (`docs/PLAN.md`). Die Gestaltung legt JamPlayer
selbst fest; übernommen werden nur Inhalt, Reihenfolge und Bedienung.

**Stand:** 2026-12-22 · Spec-Team · Version 0.1 (Entwurf)

## Quellen
- Beobachtung in der Referenzumgebung (AIMP 5.40 unter Wine, Xvfb, 96 DPI), 2026-12-22: Skin
  Pandemic, fünf eigene Testdateien, Klick auf den ersten Playlist-Eintrag, F4; Bildschirmfoto
  (`V2A`, nur lokal).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Fenster
- Eigenes Fenster (Fenstertitel „Tag Editor“), **nicht** aus dem Skin gezeichnet; 760×560,
  öffnet versetzt zum Hauptfenster (beobachtet: Haupt + (80, 49)) [UNBESTÄTIGT: Regel].
- JamPlayer verwendet **kein** fremdes Logo und keine fremde Markengestaltung; eigene
  Gestaltung (Vorschlag: Farben aus der Skin-Gruppe `menu`, sonst Systemvorgabe).

## 2. Aufbau von oben nach unten (beobachtet)
1. **Kopf:** links Logo; rechts Zähler „i / n“ (Eintrag i der n gewählten bzw. aller Einträge
   der Playlist; beobachtet „1 / 5“ bei einem gewählten Eintrag) [UNBESTÄTIGT: Bezug von n].
2. **Pfadzeile:** voller Dateipfad (nur lesbar), rechts davon Knöpfe mit Symbolen: Pfad
   kopieren, Dateiinfo, Ordner öffnen, (weitere, deaktiviert), vorheriger/nächster Eintrag
   (Pfeile), Kopieren [Bedeutung einzelner Symbole UNBESTÄTIGT].
3. **Registerkarten:** „Basic“ (gewählt), „Lyrics“, „Wave“ – gleich breit über die ganze Breite.
4. **Karte „Basic“**, zweispaltig (Beschriftung fett links, Wert ab x ≈ 138):
   - Tags: Title, Artist, Album, Genre, Year;
   - Trennlinie;
   - Technik: Format („WAVE (PCM)“), Duration („1:35.000“, Millisekunden), Quality
     („44100 Hz, 1411 kbps, 16 bit, Stereo“), Size („15.98 MB (16,758,158)“), Modified At
     („2026.12.18 13:01:22“), ReplayGain („- / -“ = Titel/Album fehlt).
   - Unten rechts: Coverfeld (≈ 100×100, gestrichelter Rahmen, leer ohne Cover).
5. **Fußleiste:** „Save“ und „Close“ rechts.

## 3. Bedienung
- Tags sind bearbeitbar (Werte als Eingabefelder) [UNBESTÄTIGT: Darstellung beim Bearbeiten];
  „Save“ schreibt in die Datei, „Close“ schließt.
- Vorheriger/nächster Eintrag blättert durch die Playlist (Zähler ändert sich) [UNBESTÄTIGT].
- Karte „Lyrics“: Liedtext (Tag), „Wave“: Wellenform der Datei [UNBESTÄTIGT, nicht geöffnet].

## 4. JamPlayer-Festlegung (Vorschlag)
- Deutsche Beschriftungen: Titel, Interpret, Album, Genre, Jahr · Format, Dauer, Qualität,
  Größe, Geändert, ReplayGain; zusätzlich Titelnummer, Albuminterpret, Kommentar.
- Formate über `lofty`; nicht schreibbare Formate: Felder nur lesbar.

## Testfälle (synthetisch)
1. WAV 44,1 kHz/16 Bit/Stereo, 95 s → Qualität „44100 Hz, 1411 kbps, 16 bit, Stereo“,
   Dauer „1:35.000“.
2. Größe 16 758 158 Byte → „15.98 MB (16,758,158)“ (bzw. deutsche Schreibweise).
3. Tag ändern, speichern, neu lesen → neuer Wert; Playlist-Zeile zeigt ihn.
