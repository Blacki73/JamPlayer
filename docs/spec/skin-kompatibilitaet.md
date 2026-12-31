# Spec: Kompatibilität mit ACS3-, ACS4- und ACS5-Skins (Prüfrunde 1)

**Zweck:** Befunde aus dem Vergleich JamPlayer ↔ Referenz mit den Standard-Skins der Skin-Editoren
V3, V4 und V5 sowie Regeln, damit Eigenheiten der Formate sich nicht vermischen.

**Stand:** 2026-12-31 · Spec-Team · Version 0.2 (v0.2: K2 Ursache, K7, K8)

## Quellen
- Standard-Skins der Editoren V3 (`NewSkin`, `NewSkinAllInOne`, ACS3), V4 (`BlissLite`,
  `Bliss4k`, ACS4) und V5 (`Bliss4k`, `Charm`, ACS5); ausschließlich als Daten und in der
  Referenzumgebung betrachtet (nur Spec-Team; keine Datei ins Projekt).
- Referenzfotos `spec-ref/shots/compat/r-*.png`, JamPlayer `j-*.png`, Gegenüberstellung `cmp-*.png`.

## 1. Formatgrenzen (Anweisung Projektinhaber: „nicht vermischen“)
- Die Referenz wandelt ACS3/ACS4 beim Anwenden in ACS5 um (im Skin-Ordner liegen danach
  `<Name>.acs5` und `<Name>.acs3.bak` bzw. `.acs4.bak`, beobachtet). JamPlayer bildet das mit
  `skin-migration.md` im Speicher nach; danach gilt **ein** Objektmodell.
- Daraus folgt:
  1. **Formatabhängige Regeln nur an einer Stelle:** Unterschiede zwischen ACS3 (Dialekte A/B),
     ACS4 und ACS5 werden ausschließlich beim Lesen/Umwandeln behandelt (Container, Dialekt,
     Vorgabewerte, umbenannte Eigenschaften, `skin-migration.md`). Engine und Player fragen das
     Format danach nicht mehr ab. Wo heute doch nach Format verzweigt wird, ist das zu begründen
     (Kommentar mit Spec-Verweis) oder in die Umwandlung zu verlegen.
  2. **Vorgabewerte je Format:** Fehlende Eigenschaften erhalten die Vorgabe des Formats, aus dem
     der Skin stammt, *vor* der Umwandlung (z. B. `skin-editor-properties.md` gilt für V5;
     abweichende V3/V4-Vorgaben in `skin-migration.md`). Eine V5-Vorgabe darf einen alten Skin nicht
     verändern, wenn die Umwandlung einen anderen Wert setzt.
  3. **Keine Funktion nur „weil ein anderes Format sie hat“:** ACS5-Neuheiten (Skripte mit
     `ScriptableOperatorCounter`, `variables`, eigene Formulare usw.) entstehen bei alten Skins nur,
     wenn die Umwandlung sie erzeugt.
  4. **Tests:** je Format mindestens ein Muster-Skin, der dieselbe Struktur in ACS3, ACS4 und
     ACS5 abbildet und gleiche Darstellung ergibt, wo die Referenz gleich zeigt.

## 2. Befunde
| Nr. | Skin (Format) | Befund | Status |
|---|---|---|---|
| K1 | NewSkin, NewSkinAllInOne (ACS3) | Darstellung weitgehend gleich. | ok |
| K2 | BlissLite (ACS4), Bliss4k (ACS4/ACS5), Bliss 4K (Benutzer) | Hauptfenster startet kompakt (450×207 bzw. 450×205) **ohne** die eingebettete Playlist/Bibliothek; Referenz: BlissLite 450×607 mit Playlist im Dock-Bereich (`LayoutDockSite` `liPlaylistPane`, `ControlName` `PlaylistFrame`, `SizeMinimal` 320,400, laClient, `ContentExtends` 6,6,6,6, unter `mfCaptionArea` 0,195) und Bibliothek als eigenes Fenster 592×412; Bliss4k 920×640 mit Bibliothek und Playlist nebeneinander. Schon in 0.14.2 so (kein Rückschritt). Widerspricht `skin-layout.md` §7 („Bliss 4K zeigt beim ersten Anwenden …“). | BUG-125 |
| K3 | Charm (ACS5) | Navigationsknöpfe des Hauptfensters liegen oberhalb des Fensters (abgeschnitten); Referenz: mittig in der Kopfzone (`mwControls` 0,117 mit `mwTrackInfo`/`mwNavigation` 310/`mwControlPanel`, `AlignmentLevel` 0–3; Ersatz `mwCompactNavigationHost` über die Kette `mwNavigation.Visibility` → NOT; `mwControlPanel` ↔ `mwControlPanelCompact.Visibility`). Vermutlich Selbstausblenden bei Platzmangel und die Pins `Visibility` von Layout-Elementen als Quelle. | BUG-126 |
| K4 | Charm | `TextDisplayEx` mit `Template` `@Lng:27;` = „… revert to the [url=]old skin[/url].“, `Layout` MultiLine, `AutoSize` csHeight, `Alignment` taRightJustify, `FontColorForHyperlinks` (`Skin.Common.Color.HyperlinkText`), `HitTestByText` True, `OnHyperlinkClick` = Handler `ThemeBackToOldSkinHelper` (`ApplySkin('Bliss 4K')`). JamPlayer zeigt den Rohtext einzeilig abgeschnitten; Referenz: zweizeilig rechtsbündig, „old skin“ in Linkfarbe unterstrichen. BB-Codes kommen auch klein geschrieben und ohne `#` vor (`[color=FFFFFF]`), `[url=]` mit leerer Adresse ruft `OnHyperlinkClick` statt eine Adresse zu öffnen. Ergänzt `skin-templates.md` §5. | BUG-127 |
| K5 | Charm | Skriptfehler „Zugriff auf nil (Set)“: `FindObject('Theme:ContextMenu').Set('CornerRadius.Value', 0)` und `.Set('Borders.All', 1)`. `Theme:<Gruppe>` bezeichnet eine Eigenschaftsgruppe des Schemas (`ContextMenu` = Abschnitt `menu`), Pfade mit Punkt setzen Untereigenschaften (`Borders.All` = alle vier Ränder) [UNBESTÄTIGT, aus dem Skript abgeleitet]. | BUG-128 |
| K6 | Charm | „Skin Settings“ beim Start offen, 584×448 mittig mit schwarzem Rahmen: wie Referenz. | ok |
| K2b | Messa (ACS4) frisch | Referenz ohne gespeicherten Zustand: 562×247 kompakt. Messa hat `InitialVisible` = False an `PlaylistFrame`/`MusicLibraryFrame`; BlissLite nicht. → Startsichtbarkeit nach `InitialVisible`, nicht nach Format (Antwort 560). | BUG-125 |
| K7 | Charm | Skriptfehler „Zugriff auf nil“ bei `FindObject('mlTreeToolbar')`, `('pwToolbar')` usw.: Objekte aus **anderen** Formularen (`MusicLibraryWindow`, `PlaylistWindow`). Ein Skript eines Schema-Providers findet mit `FindObject` Elemente aller Formulare des Skins [Vorschlag: erst das eigene Formular, dann die übrigen]. | BUG-129 |
| K8 | Charm | Untere Leiste rechts: weiße Rechtecke/Streifen statt Symbolen (Referenz: „−“, „···“, Raster, Pfeile, Lupe, Menü). | BUG-130 |
