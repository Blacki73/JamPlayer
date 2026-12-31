# Spec: Datenprovider, Aktionen und Bindings zur Laufzeit

**Zweck:** Was hinter den Binding-Quellen steckt (`skin-object-model.md` §6). Die Spec beschreibt
- Provider (`prv…`) und Aktionen (`ac…`) mit ihren Pins und Diensten,
- wie Werte zwischen Provider und Element fließen,
- wie Elemente Zustände auf Einzelbilder abbilden.

Die vollständige Liste der Provider, Aktionen und Pins steht in `skin-data-providers-katalog.md`.

**Stand:** 2026-12-21 · Spec-Team · Version 0.18 (v0.18: §12 Equalizer und Balance; §9 Zähler-Provider, §10 Ruhezustand, §11 Wiedergabezustand; v0.17: §11; v0.16: Ruhewerte der Schieberegler; v0.15: Aktions-Pin an `Visibility`; v0.14: Ruhewert `Playlist.Viewport` = 0; v0.13: Ruhewert `WaveformEnabled` = 1; v0.9: §10 Verfügbarkeit der Aktionen beobachtet; v0.10: §10 Bibliothek, Viewport; v0.11: §10 Action-Bindung mit Ausdruck; v0.12: §9.1 Operator-Provider)

## Quellen
- Hilfe des AIMP Skin Editors 5.40 (öffentliche Dokumentation, PROCESS.md Regel 4), gelesen am
  2026-12-12 in der Referenzumgebung. Inhalt sinngemäß wiedergegeben; Namen von Providern, Pins
  und Diensten als Schnittstellenangaben übernommen. Benutzte Seiten:
  - 25 Provider- und 142 Aktionsseiten
  - `bindings`, `bindings_service_types`, `editor_bindings`
  - Beispiele `bindings_button_example1`–`7`, `_slider_`, `_text_`, `_digits_`, `_gauge_`,
    `_scrollbar_`, `_animator_`
- Binding-Quellen und Pins der Stichprobe (`skin-object-model-katalog.md` Abschnitt B), als Daten.

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Begriffe
- **Element:** ein Objekt des Skins.
  - Es hat Eigenschaften mit festen Werten aus dem Skin.
  - Es hat **Zugangspunkte** (Pins), deren Werte sich zur Laufzeit ändern, z. B. `Action`,
    `State`, `DisplayValue`, `Visibility`.
- **Provider:** Schnittstelle zu einem Teil des Players, z. B. `prvPlayerState` oder `prvVolume`.
  Auch eine **Aktion** (`ac…`) ist ein Provider: Sie hat den Pin `Action` und meist `State`.
- **Pin eines Providers:** hat einen oder mehrere **Dienste** (§2).
- **Verknüpfung (`link`):** Ein Pin des Elements (`TargetPin`) wird mit einem Pin einer Quelle
  (`Source.SourcePin`) verbunden. Welcher Dienst genutzt wird, hängt vom Zielpin ab (§3).
- **Quellen** sind eingebaute Provider und Aktionen, Skin-eigene Provider (`skin-object-model.md`
  §2) sowie andere Elemente des Skins, etwa ein Container mit dem Pin `IsActive`.

Laut Editorhilfe kann eine Verknüpfung in eine Richtung laufen (Provider → Element oder
Element → Provider) oder in beide. Die Richtung ergibt sich aus Ziel- und Dienstart (§3);
gespeichert wird sie nicht [UNBESTÄTIGT: kein Attribut in den Daten].

## 2. Dienstarten
| Dienst | Richtung | Wert |
|---|---|---|
| `Action` | Element → Provider | löst die Aktion aus |
| `Action: Slider` | beidseitig | wie `Action`, für Schieberegler; Position über §4 |
| `Action: Scroll` | beidseitig | wie `Action`, für Bildlaufleisten |
| `Accessibility` | Provider → Element | Bool: ob der Pin verfügbar ist, z. B. weil ein Plugin fehlt. Fehlt der Dienst, gilt die Verfügbarkeit von `Action` |
| `Data: Boolean` | Provider → Element | 0/1 |
| `Data: Integer` | Provider → Element | Ganzzahl ohne Formatierung |
| `Data: Text` | Provider → Element | Text; in der Vorlage des Elements steht `%v` für den Wert |
| `Data: Text (Formatting supports)` | Provider → Element | wie Text; zusätzlich gelten die Titelmakros (`skin-templates.md`) über `TextFormat` |
| `Data: Text (Formatted)` | Provider → Element | Zeitwerte; Format über `%time` in `TextFormat` |
| `Data: Image` | Provider → Element | Bild, z. B. Cover oder Visualisierung |
| `Data: Range` | Provider → Element | Bereich, z. B. die A-B-Auswahl |
| `Data: Rating` | beidseitig | Bewertung anzeigen und ändern (Element `Rating`) |
| `Data: Region` | Provider → Element | Punktliste, die mit Farbe oder Textur gefüllt wird |
| `Hint` | Provider → Element | Tooltip-Text |
| `ContextMenu` | Provider → Element | Kontextmenü bei Rechtsklick. Fehlt der Dienst, gilt das Menü von `Action` |
| `TabControl` | beidseitig | Registerkarten (Playlists) |
| `Event` | Provider → Skript | ruft einen gebundenen `ScriptableEventHandler` auf, z. B. bei `OnTrackStarted` |

**Standarddienste einer Aktion:** Der Pin `Action` hat `Action`, `Accessibility`, `Hint` und
`ContextMenu`. `State` liefert `Data: Integer`; bei Aktionen ohne Zustand ist er laut Hilfe
ungenutzt (Vorschlag: 0). Viele Umschalt-Aktionen haben zusätzlich `Flashing`: Solange die
Funktion aktiv ist, wechselt der Wert per Timer zwischen 0 und 1 [UNBESTÄTIGT: Takt; Vorschlag
500 ms].

**Abkürzung beim Binden:** Wird nur `Action` eines Elements mit `Action` einer Quelle verbunden,
übernimmt das Element `Accessibility` und `ContextMenu` automatisch von dort.

## 3. Wertfluss
1. Der Provider liefert den Rohwert des Dienstes, den der Zielpin braucht.
2. Ist `Expression` gesetzt, wird der Wert umgerechnet (`skin-binding-expressions.md`, Variable
   `Value`).
3. Bei Textzielen wird `TextFormat` bzw. die Vorlage des Elements angewandt (`skin-templates.md`).
4. Das Element übernimmt den Wert:
   - `Visibility`: 0 = verborgen, sonst sichtbar.
   - `State`: Index der Bildgruppe (§5).
   - `DisplayValue`: anzuzeigender Wert.
   - `Accessibility` am Animator: 1 = läuft, 0 = steht.
5. Bei `Action` löst das Element beim Klicken die Aktion aus. Bei `ActionOnHold` (Spulen) wird sie
   wiederholt, solange die Taste gedrückt ist [UNBESTÄTIGT: Wiederholrate].
   - Mit `Expression` schreibt das Element den umgerechneten Wert zurück.
   - Beispiel Registerkarten: `(value + 1) mod X` schaltet in einer Gruppe mit X Seiten zur
     nächsten Seite.
   - Beispiel Spulen: `Value + ScrollDelta` spult um die eingestellte Schrittweite.

Aktualisierung: Der Provider meldet Änderungen, und alle verbundenen Pins werden neu berechnet. Wann
ein Provider meldet, etwa wie oft sich die Wiedergabeposition ändert, ist [UNBESTÄTIGT]. Vorschlag:
Position 4× pro Sekunde, Visualisierung mit der Bildrate, alles andere bei Änderung.

## 4. Positionsmodell (`Action: Slider`)
Provider mit Schieberegler, z. B. Lautstärke, Position, Tempo und Effekte, haben dieselben
Eigenschaften für Skripte:

| Eigenschaft | Bedeutung |
|---|---|
| `Position` | aktueller Wert |
| `PositionMin`, `PositionMax` | Bereich, nur lesbar |
| `PositionDefault` | Vorgabewert, etwa beim Zurücksetzen |
| `PositionImmediateChanging` | True = sofort übernehmen, False = erst beim Loslassen |
| `PositionSmallChange` | Schritt pro Taste oder Mausrad |

Die drei letzten gelten laut Hilfe für alle Skins der laufenden Sitzung. Für den Pin `Progress`
gilt: `Data: Integer` = Prozent zwischen Min und Max, `Data: Text` = formatierter Wert. Bereiche
und Vorgaben je Provider stehen im Katalog, z. B. `prvVolume` 0.0–1.0 und `prvPitch`
−10…+10 Halbtöne.

## 5. Einzelbilder und Zustände (Button-artige Elemente)
Aus den Beispielen der Hilfe:
- **Einfacher Button:** 4 Einzelbilder in dieser Reihenfolge: normal, Maus darüber, gedrückt,
  nicht verfügbar. „Nicht verfügbar“ gilt, wenn `Accessibility` = 0 ist.
- **Umschalter und Button mit Zustand:** Der Wert am Pin `State` wählt eine Gruppe von
  Einzelbildern, Gruppe = `State`.
  - Gruppen mit 4 Bildern: n = 4·N bei N Zuständen. Beispiele sind 8 Bilder für an/aus und 12 für
    die A-B-Wiederholung (0 = aus, 1 = A gesetzt, 2 = B gesetzt).
  - Gruppen mit 3 Bildern: n = 6 für an/aus. Die Hilfe nennt diese Form ausdrücklich, ohne zu
    sagen, welcher Zustand entfällt [UNBESTÄTIGT: vermutlich „nicht verfügbar“].
  - Regel für andere n (v0.11, 2026-12-31, ersetzt „sonst 3“): Gruppengröße 3 nur, wenn n durch 3,
    aber nicht durch 4 teilbar ist (z. B. 6); sonst 4. Eine Gruppe `State` = k gilt nur, wenn sie
    vollständig vorhanden ist ((k+1)·Gruppengröße ≤ n), sonst gilt Gruppe 0.
    - Beobachtet (Referenz, M5 „Skin Settings“, `Skin.TextureEx.Skinopt`, **7 Einzelbilder**:
      0–2 leerer Kreis normal/hot/gedrückt, 3 oranger Kreis, 4–5 orange, 6 leer): Es zählen nur
      Einzelbild 0–3 (normal, hot, gedrückt, **nicht verfügbar**); `State` wirkt nicht. Belege:
      „Playlist tabs“ – Horizontal-Knopf (`Accessibility` = `Value = 1`, `State` = Wert) zeigt bei
      Wert 0 den orangen Kreis (nicht verfügbar), bei Wert 1 (State 1, verfügbar) den leeren Kreis;
      Vertical-Knopf (`State` fest 0) zeigt bei Wert 1 (nicht verfügbar) den orangen Kreis. Die
      gewählte Option ist in M5 also immer der **gesperrte** Knopf. JamPlayer zeigte mit Gruppen zu
      3 das Gegenteil (Meldung Projektinhaber, BUG-144).
    - Die Beschriftungen neben den Kreisen (`Button` ohne Aktion) sind in der Referenz **nicht
      klickbar** (Klick auf „Horizontal“ ändert nichts).
- **Blinken:** Ist `Flashing` an `State` gebunden, wechselt der Button zwischen Gruppe 0 und 1.
- **Registerkarten-Button:** `State` = Index der sichtbaren Seite (Z-Order), eine Gruppe je Seite.

## 6. Element-Pins (Auswahl aus den Beispielen)
| Pin | Bedeutung |
|---|---|
| `Action` | Aktion beim Klicken |
| `ActionOnHold` | Aktion wiederholt, solange gedrückt |
| `State` | Zustand bzw. Bildgruppe |
| `Visibility` | sichtbar (≠ 0) |
| `DisplayValue` | Anzeigewert von Text-, Ziffern-, Pegel- und Bildanzeigen |
| `IsActive` | Container: 1, solange die Maus über ihm oder einem Kind ist (Quelle für andere Elemente) |
| `Accessibility` | Animator: läuft (1) oder steht (0); sonst Verfügbarkeit |

Die vollständige Pin-Liste je Elementklasse ist Teil der Element-Specs (offen).

## 7. Interne Quellen ohne Hilfeseite
Diese Quellen benutzt die Stichprobe, die Hilfe beschreibt sie aber nicht (Katalog Abschnitt C):
- `prvMusicLibraryManager`
- `prvSleepTime`
- `DSPPluginInfo`
- die Namen `Playlist`, `MLTable` und `MLGroupingTree`; vermutlich eingebaute Elemente der
  Standardformulare: Playlist und Tabelle bzw. Baum der Musikbibliothek [UNBESTÄTIGT]

Ihre Pins lassen sich nur aus den Namen erschließen, z. B. `Count`, `Duration`, `QuickSearch`
oder `Time`. Beobachtung in AIMP nötig.

## 8. Vorgaben für JamPlayer
- Ein Pin, den der Player nicht kennt oder nicht anbietet, liefert `Accessibility` = 0, Zahl 0
  bzw. leeren Text und erzeugt einmal pro Skin eine Warnung im Protokoll. Das betrifft z. B.
  Scrobbler, Musikbibliothek und Plugins, die es unter Linux noch nicht gibt.
- Aktionen, die Dialoge öffnen (`acOptions…`, `acMainDSPManager…`), öffnen die entsprechende
  JamPlayer-Seite. Fehlt sie, ist die Aktion nicht verfügbar.
- Laut Hilfe ist „automatisch zum nächsten Titel“ (`acPlayerAutoJumpToNextTrack.State`) bei 0 an.
  Das widerspricht der üblichen Konvention und ist in AIMP zu beobachten [UNBESTÄTIGT].

## 9. Provider des Skins: `LogicalOperatorCounter`
Quelle: Hilfeseite `LogicalOperatorCounter`, sinngemäß; Anfangszustand in AIMP indirekt
bestätigt (`skin-layout.md` §7.2).
- Ein Zähler mit `Module` Zuständen (mindestens 1). Jedes Steuersignal, z. B. ein Klick auf eine
  gebundene Schaltfläche, erhöht die Position um 1. Nach dem letzten Zustand folgt wieder 0.
- Pin `Position`: `Data: Integer` bzw. `Data: Text` liefert die Position, `Action: …` lässt sie
  über Schaltfläche, Schieberegler oder Bildlaufleiste weiterschalten.
- Eigenschaften (auch aus Skripten): `Module`, `Position`, `PositionDefault`.
- **Anfangswert:** `PositionDefault`, Vorgabe 0.
- Ob AIMP die Position über einen Neustart hinweg speichert, ist [UNBESTÄTIGT]. Für den
  Bildvergleich gilt der frische Zustand.

### 9.1 Weitere Operator-Provider des Skins (v0.12)
Quelle: Hilfeseiten `ScriptableOperatorCounter`, `LogicalOperatorCommutator`,
`LogicalOperatorMultiplexer`, `LogicalOperatorDelayer`, `LogicalOperatorTimer`,
`StringOperatorConcatenator`, `StringOperatorConcatenatorNotificator` (sinngemäß); Ruhewerte
abgeleitet [UNBESTÄTIGT, wo nicht anders vermerkt]. Eingänge werden über `Bindings` mit
`TargetPin` = Eingangsname belegt. Ein unbelegter Eingang hat den Wert 0 bzw. leeren Text.

| Klasse | Eingänge | Ausgang | Wert |
|---|---|---|---|
| `ScriptableOperatorCounter` | wie `LogicalOperatorCounter`, dazu ein Binding auf `Position` | `Position` | Zähler nach §9 (`Module`, `PositionDefault`). Ist `Position` gebunden, gilt der Wert der Quelle (mit `Expression`). Das Skript (`Script`) läuft nach `skin-script-runtime.md` §2.1 (beobachtet) |
| `LogicalOperatorCommutator` | `Value1`…`Value9` | `Result` | `Expression` mit den Namen `Value1`…`Value9`, ausgewertet nach `skin-binding-expressions.md`. Beispiel aus der Hilfe: `Value1-Value2`. Im Katalog: `If(Value1=0,Value2,Value1=2)`, `Value1 or Value2` |
| `LogicalOperatorMultiplexer` | `Switch`, `Value1`…`Value9` | `Result` | Wert von `Value<Switch>`, Switch 1…9; außerhalb 0 |
| `LogicalOperatorDelayer` | `Value1` | `Result` | `Value1`, Änderungen werden erst nach `Interval` ms gemeldet. Im Ruhezustand (Foto nach Ablauf aller Verzögerungen): `Value1` |
| `LogicalOperatorTimer` | `Accessibility`, `Action` | `Data` (Bool, an/aus) | löst `Action` alle `Interval` ms aus. Ruhezustand: `Data` = 1, solange `Accessibility` nicht 0 ist; ausgelöste Aktionen werden für das Ruhefoto nicht ausgeführt |
| `StringOperatorConcatenator` | `Value1`…`Value9` | `Result` (Text) | `Expression` ist eine Formatzeile ohne Rechnen. `%TextValueN` wird durch den Text des Eingangs N ersetzt, `%ValueN` durch seinen Zahlenwert. Längere Namen zuerst, damit `%Value1` nicht `%Value10` trifft. Beispiel aus M5: `%TextValue1 / %TextValue2` |
| `StringOperatorConcatenatorNotificator` | wie oben | `Result` | wie `StringOperatorConcatenator`, dazu Benachrichtigungen bei Änderungen (Lautstärke, Zufall …). Ruhezustand: wie oben, keine Benachrichtigung |

Element- und Formular-Pins als Quellen im Ruhezustand:
- `<Element>.Visibility` = 1, wenn das Element sichtbar ist, sonst 0.
- `<Formular>.Visible` = 1 für sichtbare Formulare.
- `<Formular>.Docked` = 1, wenn das Formular an einem `LayoutDockSite` angedockt ist
  (`skin-layout.md` §7.12).
- `AIMPMainForm.NightMode` = 0 (beobachtet, `JAMTEST-SC2`).
- `<Element>.IsActive` = 0 [UNBESTÄTIGT].
Grund für v0.12: M5 bindet die Sichtbarkeit der Leisten des Layouts „Modern“ an
`ThemeSettingLayout.Position` (ein `ScriptableOperatorCounter`, `Module` 3, Vorgabe 0). Fehlt der
Provider, bleiben diese Leisten sichtbar; AIMP zeigt sie im Ruhezustand nicht.

## 10. Ruhezustand (Referenzzustand für den Bildvergleich)
Der Ruhezustand ist der Zustand des Players direkt nach dem Start:
- frisches Profil, kein Titel geladen, Wiedergabe gestoppt;
- Standardeinstellungen, Fenster nicht maximiert, Maus nicht über dem Fenster.

In diesem Zustand fotografiert das Spec-Team die Referenzbilder. Werte der Pins, soweit sie die
Sichtbarkeit in der Stichprobe steuern:

| Quelle.Pin | Wert | Grundlage |
|---|---|---|
| `prvPlayerState.State` | 0 (gestoppt) | §5; AIMP blendet bei einem Skin Symbole aus, die daran hängen |
| `prvPlayerState.TrackBuffering` | 0 | nichts geladen |
| `prvPlayingFileInfo.CoverArt`, `.MarkAvailable` | 0 | kein Titel |
| `prvPlayingFileInfo.WaveformEnabled` | **1** (beobachtet, frisches Profil) | Einstellung „Wellenform-Navigator“, unabhängig vom Titel. Beleg: Bliss 4K zeigt im Ruhezustand `mwSeekBarWaveformMode` (Binding `Visibility` = Wert) und blendet `mwSeekBarClassicMode` (`NOT Value`) mit den Zeitanzeigen `0:00` aus. Das Skript `MainWindowSeekBarHelper` ändert nur die Vorlagen der Zeitanzeigen, nicht die Sichtbarkeit |
| `prvScheduler.State`, `.DisplayValue`, `.Time` | 0 | Zeitplaner aus |
| `acPlayerRepeat.State`, `acPlayerShuffle.State`, `acPlayerVolumeMute.State`, `acPlayerPlayPause.State`, `acOptionShutdown.State` | 0 | Standardeinstellungen aus bzw. gestoppt |
| `acPlayerRadioCapture.Action` | nicht verfügbar (beobachtet, v0.9) | kein Radiostream |
| `acPlayerStopAtEnd.Action` | 0 (nicht verfügbar) [UNBESTÄTIGT] | nichts geladen |
| `acPlayerRepeatPartAB.Action`, `acPlaylistFocusedItemShowQTE.Action`, `acPlaylistOpenFolderWithSelectedFile.Action` | nicht verfügbar (beobachtet, v0.9) | kein Titel geladen, kein Eintrag markiert |
| `acPlayableFile….Action` (alle mit diesem Präfix; beobachtet: `ShowQTE`, `CopyFileToClipboard`, `CopyInfoToClipboard`, `ShowFileInfoAtCursor`, `Folder`) | nicht verfügbar (beobachtet, v0.9) | kein Titel geladen |
| `<Formular>.Maximize` | 0 | nicht maximiert |
| `<Formular>.Active` | 1 [UNBESTÄTIGT] | Hauptfenster hat nach dem Anwenden des Skins den Fokus |
| `<TabControl>.ScrollUp`, `.ScrollDown` (als Aktion) | nicht verfügbar (v0.5) | eine Playlist, nichts zu blättern; beobachtet |
| `<TabControl>.ScrollUp`, `.ScrollDown` an `Visibility` | 0 = verborgen (v0.15, beobachtet) | Wert = Verfügbarkeit der Aktion. Beleg: Bliss 4K, `pwbScrollTabsDown`/`pwbScrollTabsUp` (Binding `pwpTabs.ScrollDown`/`ScrollUp` → `Action`, `ActionOnHold` und `Visibility`) fehlen in AIMP; der Reiter `Default` beginnt am linken Rand von `pwpTabs`. Allgemein: Aktions-Pins an `Visibility` liefern ihre Verfügbarkeit (1/0) [UNBESTÄTIGT für andere Aktionen] |
| alle anderen Aktionen (`ac…`, Pins `Action`) | verfügbar (v0.5; v0.9 beobachtet für die 39 übrigen Aktionen des Katalogs, darunter `acPlayerNextTrack`, `acPlayerPrevTrack`, `acPlayerStop`, `acPlayerPlay`, `acPlayerSeekForward`, `acPlaylistNext`, `acUtilsTagEditor`) | Testskin `JAMTEST-Actions`: 48 Knöpfe mit einem 4-Bild-Skin, je an eine Aktion gebunden; „nicht verfügbar“ zeigt pixelgleich Einzelbild 3 |
| `prvMusicLibraryManager.BackgroundTaskCount` | 0 (v0.10) | keine Hintergrundaufgabe. Beobachtet: In einem Referenzfoto war der daran gebundene Abbrechen-Knopf von Bliss 4K sichtbar, in einem anderen nicht; es hängt davon ab, ob AIMP gerade die Bibliothek durchsucht. Solche Elemente werden im Bildvergleich maskiert |
| `prvMusicLibraryManager.GroupingPresets` als `DisplayValue` | Text `No grouping` (v0.10, beobachtet bei Sprache `english`) | Name der Gruppierungsvorlage; ein Button zeigt einen gebundenen `DisplayValue` als Beschriftung statt `Caption` [UNBESTÄTIGT: Vorrang] |
| Binding auf `TargetPin="Action"`, dessen `SourcePin` **nicht** `Action` ist (z. B. `GroupA.ActivePage` mit `Expression="(value + 1) MOD 7"`) | Element verfügbar, Einzelbild 0 (v0.11, beobachtet) | Der Wert wählt nur, welche Aktion ausgelöst wird; das Element wird dadurch nicht „nicht verfügbar“. Beobachtet: WMP11 `TextDisplay101`, Textur mit 2 Einzelbildern (0 durchsichtig, 1 weiß): AIMP zeigt Bild 0 |
| `<TabControl>.Viewport` (z. B. Registerkarten der Playlist bzw. Bibliothek) | 0 (v0.10, beobachtet) | alle Registerkarten passen. Beobachtet: Bliss 4K blendet die daran gebundenen Listen-Knöpfe aus, der Stern rückt nach rechts |
| `<Playlist>.Viewport` (Liste, auch `link:Playlist`) | 0 (v0.14, beobachtet) | leere Liste, kein Bildlauf nötig. Beleg: M5, `LayoutContainer48` (Binding `Playlist.Viewport` → `Visibility`, enthält die senkrechte Bildlaufleiste) ist verborgen; die Inhaltsangabe `infoplaylist` liegt mittig in der vollen Breite 265 (Mitte 606), nicht in 252. Für `MLTable`/`MLGroupingTree` vermutlich ebenso [UNBESTÄTIGT] |
| `prvVolume.Action` (Schieberegler-Position) | **0,8** (v0.16, beobachtet) | Vorgabe im frischen Profil (`[AIMPSoundOut] Volume=0.800000011920929`). Belege: Lage des Schiebers in Bliss 4K, Gilly, Obsidian AIO, WMP8, WMP9, WMP11Beta; Einzelbild von `SliderMasked` in Fantasy und WMP11Beta (`skin-layout.md` §7.16) |
| `prvBalance.Action` | 0,5 (Mitte; Profil `Balance=0`; bestätigt v0.18, §12) | |
| andere `Action: Slider`-Provider (Effekte, Tempo, Equalizer-Bänder) | Vorgabewert des Providers (Katalog) [UNBESTÄTIGT] | |
| `<Objekt>.IsActive` | 0 | weder Fokus noch Maus (Hilfe: aktiv = fokussiert oder Maus darüber) |
| `PlaylistFrameSite.Visibility` | 1 (Playlist angedockt und sichtbar) | Referenzfotos der mitgelieferten Skins; Hilfebeispiel „visibility control“ (v0.4) |
| `<SearchEdit>.Text` (Suchfeld, z. B. Schnellsuche) | leerer Text; als Zahl (etwa für `Visibility`) 0 (v0.8) | Ruhezustand: nichts eingegeben. Beobachtet: Der an `Text` gebundene Löschknopf eines Suchfelds ist in AIMP nicht zu sehen |
| `<Formular>.Docked` | 1, wenn das Formular in einem sichtbaren Dock-Bereich eingebettet ist (`skin-layout.md` §7.12), sonst 0 (v0.7) | beobachtet: eingebettete Playlist ohne eigene Titelleiste |
| `<Formular>.Visible` | 1 für `AIMPMainForm`, `PlaylistFrame` und jedes Formular, das ein sichtbarer Dock-Bereich zeigt (v0.6, `skin-layout.md` §7.12); 0 für alle anderen Formulare, insbesondere für eigene Formulare des Skins (`form` mit `master`) (v0.4) | beobachtet: Ein Knopf mit `PL_Win.Visible` und `NOT Value` ist in AIMP sichtbar |

- Andere eingebaute Quellen ohne Eintrag liefern weiterhin den Wert nach §8, also 0. Für die
  Sichtbarkeit gilt die Übergangslösung aus `skin-layout.md` §7.2: Das Objekt bleibt sichtbar.

## 11. Wiedergabezustand (v0.17, beobachtet)
Grundlage: Testskin `JAMTEST-TM` (siehe `skin-templates.md` §3) mit Textanzeigen `X=[%v]` an den
Pins, Referenzzustände „gestoppt mit geladener Playlist“ (`PL-…`), „spielt bei 0:03“ (`PP-…`) und
„pausiert bei 0:05“ (`PS-…`), Testdateien aus `spec-ref/own/audio` (nur lokal). Werte als Text:

| Pin | gestoppt | spielt / pausiert | Regel |
|---|---|---|---|
| `prvPlayerState.State` | `0` | `1` / `2` | 0 gestoppt, 1 spielt, 2 pausiert |
| `prvPlayerState.TrackPosition` | `00:00:00` | `00:00:05` | Sekunden abgeschnitten, `hh:mm:ss` |
| `prvPlayerState.TrackDuration` | `00:00:00` | `00:01:35` | Dauer der laufenden Datei; gestoppt 0 (auch mit geladener Playlist) |
| `prvPlayerState.TrackPositionRemaining` | `00:00:00` | `-00:01:30` | `-` + (⌊Dauer⌋ − ⌊Position⌋); bei 0 ohne Vorzeichen |
| `prvPlayerState.Progress` | `0.00%` | `5.82%` | Position / Dauer · 100, zwei Nachkommastellen (Position hier 5,53 s) |
| `prvPlayingFileInfo.BitRate` | `0` | `1411` | kbit/s |
| `prvPlayingFileInfo.SampleRate` | `000` | `044` | kHz, dreistellig mit führenden Nullen [UNBESTÄTIGT: Ziffernzahl] |
| `prvPlayingFileInfo.Mark` | `0` | `0` | Bewertung, ohne Bibliothek 0 |
| `prvPlaylistManager.ActivePlaylistName` | `Default` | `Default` | Name der aktiven Playlist |
| `prvVolume.Progress` | `80.00%` | `80.00%` | wie `Progress` |
| `prvPlayerState.Action` (Schieberegler) | 0 | Position / Dauer | wie §4 |

- Die Schalter- und Knopfbilder (z. B. Wiedergabe/Pause) folgen `State`. Die Laufschrift und die
  Zeitanzeigen folgen ihren Vorlagen (`skin-templates.md`).
- Gestoppt nach Laden: Die Playlist ist gefüllt, aber `prvPlayingFileInfo` ist leer (kein
  laufender Titel); erst Wiedergabe füllt ihn.
- Referenzbilder dieser Zustände gibt es für Pandemic, Bliss 4K, Fantasy und WMP8 (`PL-`, `PS-`).

## 12. Equalizer und Balance (v0.18, beobachtet 2026-12-21)
Beobachtet am `EqualizerFrame` von Pandemic; Werte über das AIMP-Profil (als Daten) gesetzt,
danach zurückgesetzt (`EQ1`, `EQa`–`EQe`, `BAL-50`, `BAL0.5`, nur lokal).

- **`prvEqualizer.Band1` … `Band18`:** Verstärkung je Band in dB, Bereich **−15 … +15**;
  Schieberegler p = (v + 15) / 30 (Belege: 0 → Mitte, +6, −12, +12 und Begrenzung bei ±15
  an allen 18 Reglern).
- **`prvEqualizer.Preamp`:** Vorverstärkung in dB, Bereich −15 … +15 wie die Bänder
  [UNBESTÄTIGT: Regler wie Bänder, Anzeige §8 von `skin-visual.md` mit anderem Maßstab].
- **`prvEqualizer.Curve`:** die Bandwerte für `EqualizerDisplay` (`skin-visual.md` §8).
- **Ein/Aus:** Schalter `EQSwitch` zeigt „on“, wenn der Equalizer eingeschaltet ist.
- Im Profil liegen 20 Werte; Pandemic bindet `Band1`…`Band18` an die Profilwerte 1…18, Wert 0
  und 19 ohne Regler. Ob es `Band0`/`Band19` gibt: [UNBESTÄTIGT]. Frequenzen der Bänder:
  Festlegung JamPlayer (Phase 2, 18 Bänder 31 Hz … 16 kHz), Rückfrage.
- **`prvBalance.Action`:** Balance −100 … +100 (Profil-Ganzzahl), p = (b + 100) / 200.
  Beleg: −50 → Schieber bei p 0,25; 0,5 im Profil gilt als 0 (Mitte).

## Offene Punkte
1. Takt von `Flashing`, Aktualisierungsrate der Provider, Wiederholrate von `ActionOnHold`.
2. Bildgruppen bei 6 Einzelbildern; Verhalten bei n, das weder durch 3 noch durch 4 teilbar ist.
3. Quellen ohne Hilfeseite (§7).
4. Pin-Listen je Elementklasse.
5. Speicherung der Zählerposition (§9).

## Testfälle
1. Test-Provider mit `Data: Integer`, Verknüpfung mit `Expression` `(value + 1) MOD 3` → Werte am
   Zielpin.
2. Button mit 4, 8 und 12 Einzelbildern: Zustände normal/hot/gedrückt/nicht verfügbar × `State`
   ergeben das richtige Einzelbild.
3. `Flashing` an `State` → abwechselnd Gruppe 0 und 1.
4. Unbekannte Quelle bzw. unbekannter Pin → `Accessibility` = 0, Warnung, kein Absturz.
5. Schieberegler an `prvVolume.Action`: Ziehen setzt `Position` zwischen 0.0 und 1.0; mit
   `PositionImmediateChanging` = False erst beim Loslassen.
6. (v0.9) Ruhezustand: Button mit 4 Einzelbildern an `acPlayableFileShowQTE.Action` → Einzelbild 3;
   an `acPlayerNextTrack.Action` → Einzelbild 0; an `acPlayerRepeatPartAB.Action` → Einzelbild 3.
7. (v0.10) Ruhezustand: Container mit Binding `T.Viewport` → `Visibility`, T ist ein `TabControl` → unsichtbar.
   Button mit Binding `prvMusicLibraryManager.GroupingPresets` → `DisplayValue` → Beschriftung `No grouping`
   (`--dump-rects` mit `text „No grouping“`).
8. (v0.11) TextDisplay mit 2-Bild-Textur und Binding `X.ActivePage` → `Action` mit Ausdruck → Einzelbild 0.
9. (v0.12) `ScriptableOperatorCounter` `Module` 3 ohne Vorgabe; Container mit Binding
   `Position` → `Visibility`, `Expression="Value = 1"` → unsichtbar. Commutator mit `Value1`=1,
   `Value2`=0 und `Value1 or Value2` → 1. Concatenator `%TextValue1 / %TextValue2` mit Texten „a“
   und „b“ → „a / b“. Delayer mit `Value1`=1 → 1.

## Eigene Formulare des Skins als Fenster (v0.7, beobachtet in der Referenz mit M5, 2026-12-26)
Quelle: Skin-Daten M5 (`Schema.xml` `<forms>`, `opt.xml`, Bindungen im Hauptfenster), Referenz-
fotos `spec-ref/shots/m5-a.png` … `m5-d.png` (nur Spec-Team).
- Ein Formular aus `<forms>` mit `master` und eigener Layoutdatei, das kein Dock-Bereich zeigt (M5:
  `opt` „Skin Settings“, `EQ1`, `Lyrics`, `info`, `VisualizationFrame`), ist ein **eigenes
  Fenster des Skins**.
- **Berichtigung v0.10 (2026-12-31):** Die festen Formulare aus `skin-forms.md` §1 sind **keine**
  eigenen Fenster, auch wenn sie im Skin stehen: `DropWheel` (Auswahl beim Ziehen von Dateien,
  erscheint nur während eines Dateizugs über dem Player [UNBESTÄTIGT, bis die Funktion umgesetzt
  ist: nie anzeigen]), `QFI` (Schnellinfo), `TrayControl`/`TrayControlFlow` (Infobereich),
  `InfoBoxWindow`, `EqualizerFrame`, `MusicLibraryFrame`, `PlaylistFrame`. Ebenso Formulare
  ohne `master` und Formulare, deren `master` kein sichtbares Fenster ist (M5 `LyricsTRY` mit
  `master="TrayControl"`): nur anzeigen, wenn ihr Master sichtbar ist [Vorschlag], sonst nie
  beim Start. Gemeldet: ein unabhängiges rechteckiges Fenster mit M5 (vermutlich `DropWheel`,
  in der Referenz ein Quadrat mit dem Logo, das nur beim Ziehen erscheint).
- `<Formular>.Visible` als `Action` eines Knopfs **schaltet das Fenster um** (zeigen ↔
  verbergen). Lesen: `<Formular>.Visible` = 1, solange das Fenster sichtbar ist (ersetzt für solche
  Formulare die bisherige Festlegung „0 für eigene Formulare“, §Pins). `<Formular>.Active` = 1,
  solange es sichtbar ist [UNBESTÄTIGT: ob nur bei Fokus]; M5 blendet damit Knöpfe um.
- Beobachtet (M5 `opt`): Fenster 314×526 ohne Systemrahmen, Titel „SKIN SETTINGS“
  (`DisplayName` `@Lng:44;`) aus dem eigenen Layout, eigener Schließen-Knopf; **mittig über dem
  Master-Fenster** geöffnet (Mitte = Mitte von `AIMPMainForm`), über ihm liegend. Schließen-Knopf
  verbirgt es, erneuter Klick auf den Paletten-Knopf zeigt es an derselben Stelle.
- `InitialVisible` (Formular-Eigenschaft, v0.8 beobachtet 2026-12-31): Fehlt sie, ist das Fenster
  beim ersten Start **sichtbar** (Referenz ohne gespeicherten Zustand: `opt` erscheint beim Start,
  314×526, mittig über dem Hauptfenster); `False` = verborgen. Danach Sichtbarkeit und Lage je Skin
  aus dem gespeicherten Zustand.
- **Anfangsgröße (v0.8, beobachtet):** Mindestgröße des Layouts. Ein `LayoutScrollView` trägt
  seinen Inhalt **nicht** zur Mindestgröße bei (sein Inhalt wird gerollt); maßgeblich ist das
  `SizeMinimal` der umgebenden Container. M5 `opt`: Breite 288 (`LayoutContainer79`) + 2×13
  (`AlignmentMargins` von `LayoutItem2`) = 314; Höhe 13 + 30 (`topsettings`) + 46
  (`LayoutContainer79`) + 394 (`LayoutContainer31`, enthält den ScrollView) + 30
  (`bottomsettings`) + 13 = 526. JamPlayer öffnete mit 314×1211 (Inhalt des ScrollViews
  mitgerechnet) und oben außerhalb des Bildschirms.
- Lage: mittig über dem Master-Fenster, aber vollständig im Arbeitsbereich des Bildschirms
  (an den Rand schieben, wenn nötig).
- `RegisterInMenu` = False: kein Eintrag im Hauptmenü/Fenstermenü; True: Eintrag mit `DisplayName`.
  **Keine Doppeleinträge (v0.9, 2026-12-31, Meldung Projektinhaber):** Entspricht ein eigenes
  Formular einem festen Fenstereintrag von JamPlayer, **ersetzt** es diesen Eintrag statt einen
  zweiten anzulegen: Der Eintrag behält Platz und Haken-Logik, öffnet/schließt aber das Formular des
  Skins. Entsprechung über `DisplayName`: `@Lng:16;` = Equalizer, `@Lng:2;` = Musikbibliothek,
  `@Lng:3;` = Playlist, `@Lng:8;` = Visualisierung, `@Lng:43;` = Liedtext; als Klartext
  „Information Box“ = Infobox (Vergleich ohne Groß-/Kleinschreibung). M5: `EQ1` (`@Lng:16;`)
  ersetzt den Equalizer-Eintrag (bisher zwei „Equalizer“, einer öffnete den eigenen Equalizer von
  JamPlayer statt des Skin-Layouts), `info` ersetzt die Infobox. Die Menüs `pmEqualizer`/
  „Equalizer-Einstellungen ▸“ bleiben unverändert. Hat der Skin kein solches Formular, bleibt der
  feste Eintrag wie bisher.
- Weitere Formular-Eigenschaften: `MagnetRectOffsets` (Andocken an Fensterkanten),
  `SizingHitTestAreaWidth`, `BorderWidth`, `CaptionAreaHeight` (Ziehbereich oben), wie bei den
  bekannten Fenstern; `AllowResizeByWidth/Height` aus dem Layout.
- Das Fenster teilt Provider, Verzeichnis und Farbschema mit den übrigen Fenstern des Skins
  (BUG-112), Skripte darin (`FindObject` auf andere Formulare) wirken fensterübergreifend.
- Kontextmenü am Paletten-Knopf in der Referenz (m5-d): hell, dunkle Schrift, runde Ecken,
  Radiopunkt bei „Use app settings“, Trennlinie vor „Show more button“ (BUG-114).

