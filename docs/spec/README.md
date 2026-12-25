# Spezifikationen (Spec-Team)

Einzige Informationsquelle des Implementierungs-Teams für AIMP-Kompatibilität.
Zulässige Quellen für Specs: alle öffentlich verfügbaren Informationen (siehe `docs/cleanroom/PROCESS.md`, Regel 4).
Vorlage pro Datei: Zweck · Quellen (mit Datum) · Erklärung „keine Quelle beruht auf Analyse von
AIMP-Programmdateien“ · Spezifikation · offene Punkte · Testfälle.

Geplante Specs (Reihenfolge = Priorität):

| Datei | Inhalt | Status |
|---|---|---|
| `skin-container-acs5.md` | Containerlayout ACS5, Index, Kompression pro Ressource | v1 (2026-12-11) |
| `skin-container-acs3-acs4.md` | Ältere Container ACS3/ACS4 (Solid-Kompression), Anhang ACS2 | v1 (2026-12-11) |
| `skin-image-formats.md` | Bildressourcen ACLIMG32/ASEIMG32/MySknImg/BMP: Pixel, Einzelbilder, Ränder, DPI | v1.10 (2026-12-17) |
| `skin-binary-xml.md` | Kodierung BXML/SXML/Text-XML, Bildsätze `imageSet` (DPI-Varianten) | v1 (2026-12-11) |
| `skin-object-model.md` (+ `-katalog.md`) | Struktur: Objekte, Eigenschaften, Platzierung, Bindings, Provider; Katalog aller Klassen/Quellen | v0.1 (2026-12-11), Verhalten offen |
| `skin-templates.md` | Textvorlagen (`%T`, `%IF(…)`, `%time(…)`), Makroliste, BB-Codes | v0.4 (Makroname ganz), v0.3 (2026-12-18), Kurzformen und Werteformate beobachtet |
| `skin-text.md` | Textausgabe: Schriftsuche und Ersatz, Höhe (Windows-Semantik), Lage im Element, Rasterung, Schatten, `@Lng:`-Texte, Textvergleich | v0.20 (MS Sans Serif → Liberation Sans), v0.19 Entwurf (2026-12-18), Vorgabeschrift Liberation Sans, Hinting-Ziel je Element, Button-Kürzung, Ersatzglyphe, Raster ohne Instruktionen |
| `skin-data-providers.md` (+ `-katalog.md`) | Datenprovider (prv…), Aktionen (ac…), Dienste, Wertfluss, Button-Zustände; Katalog aller Pins | v0.17 (2026-12-18), Wiedergabezustand §11, Ruhewerte `WaveformEnabled` = 1, `Playlist.Viewport` = 0, Aktions-Pin an `Visibility`, Schieberegler 0,8 |
| `skin-migration.md` | Umwandlung alter Skins (ACS2/3/4) ins ACS5-Modell: Kompatibilitätsstufen, Namen, Klassen, Farben, FramesPerState | v0.4 (2026-12-12), Stufe 1 in `skin-legacy-aimp2.md` |
| `skin-legacy-aimp2.md` (+ `-katalog.md`) | Skins der AIMP2-Generation (Stufe 1): INI-Objekte → Objektmodell, Lage, Klassen-Codes; Katalog von 149 Objektnamen | v0.2 Entwurf (2026-12-18), Umsetzung ACS3 A freigegeben |
| `skin-binding-expressions.md` | Grammatik/Semantik der Binding-Ausdrücke | v0.1 (2026-12-12) |
| `skin-script.md` | Skriptformat FSXMLBIN, Syntaxbaum, Ausdrucksauswertung | v1.5 (2026-12-13) |
| `skin-script-runtime.md` | Laufzeit-API der Skripte, Ereignisbindung | v0.5 (2026-12-18), Aufrufzeitpunkte im Ruhezustand und im Betrieb (Ereignisse, Timer, Verzögerer, Animator), Namensauflösung |
| `skin-layout.md` | Layout (Alignment, PlaceInfo), Zeichnen (9-Slice, Streckmodi, PARGB), Bildvergleich als Abnahme | v0.20 (2026-12-21: `SliderMasked`-Wertekarte), v0.19 (SeekBar), v0.18 Entwurf (2026-12-18), `Rating` 5 Sterne, Schieberegler, Cover ohne Titel |
| `skin-list-controls.md` | Registerkarten (`TabControl`), Schnellsuche (`SearchEdit`), Bibliothekstabelle und -baum im Ruhezustand | v0.15 Entwurf (2026-12-21: Bedienung der Playlist §3.7), Playlist mit Einträgen §3.6, senkrechte Kartenbreite, Höhe der Bildlaufleiste, SearchEdit-Schrift ohne eingebettete Schriften, „…“, Indexzellengröße offen |
| `skin-resources.md` | Ressourcen-Verzeichnis: Farben (Schreibweise, Opacity), Texturen, Einfärben (ColorMode), Schriften | v0.3 Entwurf (2026-12-18), Verweis auf `TACLResourceFont` außerhalb der Listen wirkungslos; Masken/HitTest offen |
| `playlist-aimppl4.md` | Natives Playlist-Format | offen |
| `config-files.md` | Einstellungen, EQ-Presets, Hotkeys | offen |
| `skin-displays.md` | Zeit-, Ziffern- und Laufschriftanzeigen (`TimeDisplay`, `DigitsDisplay`, `RunningLine`) | v0.1 Entwurf (2026-12-18) |
| `ui-behaviour.md` | Verhalten Fenster/Andocken/Menüs/Tastenkürzel | v0.3 Entwurf (2026-12-21): Fenster verschieben, Knopfzustände, Schieberegler (Klick, Rad, Ziehen), `SliderMasked` über die Wertekarte; Rest offen |
| `ui-menus.md` | Menüs: Aussehen aus der Skin-Gruppe `menu`, Lage, Bedienung, beobachtete Inhalte | v0.1 Entwurf (2026-12-21) |
| `skin-visual.md` | Spektrumanzeige (`SpectrumDisplay`): Säulen, Bänder, Pegel, Zeitverhalten, Spitzen | v0.1 Entwurf (2026-12-21) |
- `ui-fileinfo.md` v0.1 – Dateiinfo-Fenster (Inhalt, Aufbau, Bedienung)
- `skin-forms.md` v0.1 – weitere Formulare (Infobox, Schnellinfo, Tray-Steuerung)
- `skin-library.md` v0.2 – Musikbibliothek im Skin (`MusicLibraryFrame`), Spaltenköpfe, eingebettet
| `jamps-format.md` | Eigenes Skinformat `.jamps` (ACS5-Aufbau, Signatur JAMS, Erweiterungen, `jam.LevelMeter`, Dock-Regel) | v0.3 (2026-12-25) |
| `theme-jamdark.md` | Mitgelieferter Standard-Skin JAM Dark | v0.2 (2026-12-25) |
| `ui-scaling.md` | Skalierung (HiDPI): Faktor, Bildvarianten, Kantenregel, Fenster, eigene Oberflächen | v0.2 (2026-12-25) |
