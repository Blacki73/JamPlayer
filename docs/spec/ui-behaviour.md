# Spec: Verhalten von Fenstern und Maus-Eingabe

**Zweck:** Wie sich Skin-Fenster und Steuerelemente bei Maus-Eingabe verhalten. Grundlage für
Schritt T1 und T3 der Testversion (`docs/PLAN.md`). Tastatur, Menüs und Andocken folgen später.

**Stand:** 2026-12-21 · Spec-Team · Version 0.3 (Entwurf; v0.3: §2.3 SliderMasked über die Wertekarte; v0.2: Hinweise der Hilfe zu Umschalt+Klick, Escape, Rechtsklick)

## Quellen
- Beobachtung in der Referenzumgebung (AIMP 5.40 unter Wine, Xvfb, 96 DPI), 2026-12-18:
  Mausbewegungen und Klicks per `xdotool`, danach Bildschirmfoto des Fensters und Fensterlage.
  Skins Pandemic (`T3`) und Bliss 4K (`T3b`), Ruhezustand nach `skin-data-providers.md` §10.
- Beobachtung 2026-12-21: Fantasy, Lautstärke im Profil 0 / 0,5 / 0,995 / 1 und fünf Klicks auf
  den Drehknopf `Volume`; Einzelbilder der Textur `Volume.Skin` als Daten gelesen
  (`VOL-Fantasy-*`, `VOLCLK`, nur lokal).
  Bilder nur lokal unter `spec-ref/shots/ref/T3*`.
- Profilwerte als Daten: `[Player] VolumeInc=2`.
- Öffentliche AIMP-Hilfe `features_player` (Abschnitt Controls).
- `skin-data-providers.md` §5 (Einzelbilder normal / Maus darüber / gedrückt / nicht verfügbar).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Fenster
- Ein Formular wird als randloses Fenster gezeigt; Größe nach `skin-layout.md` §7.3.
  Fensterlage, Titel und das Verhalten unter Wayland legt JamPlayer selbst fest (Rückfrage 128).
- **Verschieben (beobachtet):** Drückt man die linke Maustaste auf einer Stelle, an der kein
  sichtbares Steuerelement (`control`) liegt, sondern nur Layout-Objekte (`item`), und zieht, folgt
  das Fenster der Maus um genau dieselbe Strecke.
  - Pandemic: Druck bei (150, 10) (nur `layout`, `Main`, `MainClient`), Zug um (+100, +60) →
    Fenster von (340, 180) nach (440, 240).
  - Bliss 4K: Druck bei (250, 20) in der Kopfzeile, Zug (+30, +20) → Fenster um (+30, +20).
  - Kein Verschieben über einem Steuerelement: Pandemic (150, 90) liegt auf der `VisualDisplay`
    `MultiDisplay`; Bliss (300, 400) auf der Bibliothekstabelle.
  - Ob unsichtbare oder nicht verfügbare Steuerelemente ebenfalls sperren: [UNBESTÄTIGT].
- Größe ändern, Andocken, Einrasten an Bildschirmrändern: offen.

## 2. Maus an Steuerelementen
### 2.1 Treffer
- Getroffen wird das oberste sichtbare Steuerelement unter der Maus (Zeichenreihenfolge nach
  `skin-layout.md` §4.1, das zuletzt gezeichnete gewinnt). Rechteck des Elements; durchsichtige
  Pixel und `HitTestMask` [UNBESTÄTIGT, offen].

### 2.2 Knöpfe (`Button`, `Switch`)
Beobachtet an Pandemic `StopBtn` (4 Einzelbilder):

| Vorgang | gezeigtes Einzelbild der Gruppe |
|---|---|
| Maus außerhalb | 0 (normal) |
| Maus über dem Knopf | 1 (Maus darüber) |
| Taste gedrückt über dem Knopf | 2 (gedrückt) |
| losgelassen, Maus noch über dem Knopf | 1 |
| gedrückt, dann bei gehaltener Taste aus dem Knopf gezogen | **2 bleibt** (die Maus ist eingefangen) |
| außerhalb losgelassen | 0 |

- Die Aktion (`Action`) wird beim **Loslassen über dem Element** ausgelöst [UNBESTÄTIGT:
  Windows-Konvention, nicht beobachtbar am Stopp-Knopf im Ruhezustand]. Loslassen außerhalb löst
  nichts aus [UNBESTÄTIGT].
- `ActionOnHold`: solange gedrückt wiederholt (`skin-data-providers.md` §3) [UNBESTÄTIGT: Takt].
- Nicht verfügbare Elemente (Einzelbild 3) reagieren nicht [UNBESTÄTIGT].
- `Switch`: wie `Button`; die Aktion schaltet den Zustand um, das Bild folgt `State`.

### 2.3 Schieberegler (`Slider`, waagerecht)
Beobachtet an Bliss 4K `mwsVolume` (W 160, Schieber 12, Bahn 148 = W − tw), Lautstärke 0,8:

| Vorgang | Schieber links (relativ) | Regel |
|---|---|---|
| Ruhe | 118 | `skin-layout.md` §7.16 |
| Klick bei x 40 auf die Bahn | 33 | **Sprung:** Schiebermitte unter die Maus, p = (x − tw/2) / (W − tw) (34 ± 1 [UNBESTÄTIGT: Rundung]) |
| Mausrad 2 Rasten hoch | 39 | +2 % je Raste (`VolumeInc=2`), allgemein `PositionSmallChange` |
| Mausrad 1 Raste runter | 36 | −2 % |
| Druck bei x 40 (auf dem Schieber), Zug nach x 120 | 114 | Schiebermitte folgt der Maus (120 − 6), kein Erhalt des Griffversatzes |
| weiter gehalten, Maus 32 px unterhalb | 114 | Maus eingefangen; maßgeblich ist nur x |
| losgelassen | 114 | Wert bleibt |

- Der Wert wird während des Ziehens laufend übernommen, wenn `PositionImmediateChanging` gilt
  (`skin-data-providers.md` §4), sonst beim Loslassen. Für die Lautstärke laufend [UNBESTÄTIGT].
- Senkrechte Regler sinngemäß, unten = 0 [UNBESTÄTIGT].
- **`SliderMasked` (v0.3, beobachtet an Fantasy `Volume`, 2026-12-21):** Das letzte Einzelbild
  von `Skin` ist eine **Wertekarte**. Ein Klick an Stelle (x, y) im Element setzt
  **p = g / 255**, wobei g der Grauwert (Rot-Anteil) der Wertekarte an (x, y) ist; ist das Pixel der
  Karte völlig durchsichtig (Alpha 0), passiert nichts.

  | Klick (relativ) | g der Karte | p | gezeigtes Einzelbild (`skin-layout.md` §7.16) |
  |---|---|---|---|
  | (20, 47) | 38 | 0,149 | 15 |
  | (74, 47) | 216 | 0,847 | 85 |
  | (47, 14) | 126 | 0,494 | 49 |
  | (80, 70) | 241 | 0,945 | 95 |
  | (47, 82), Alpha 0 | – | unverändert | 15 |

  - Ziehen: Wert folgt der Karte unter der Maus [UNBESTÄTIGT, nicht beobachtet]; außerhalb der
    Karte oder auf Alpha 0 bleibt der letzte Wert [UNBESTÄTIGT].
  - Mausrad: wie `Slider` [UNBESTÄTIGT].
  - Teilweise durchsichtige Pixel der Karte (0 < Alpha < 255): [UNBESTÄTIGT, wie deckend].
- `SeekBar`: wie `Slider` an `prvPlayerState.Action`; Sprung beim Klick [UNBESTÄTIGT].
- Hilfe (`features_player`): „Click at scrollbar with pressed Shift key to jump to position under
  mouse cursor“ – Umschalt+Klick springt immer [Bedeutung für Klick ohne Umschalt am Regler offen;
  beobachtet ist dort der Sprung]. **Escape** bricht das Ziehen ab (alter Wert bleibt
  [UNBESTÄTIGT]). **Rechtsklick** auf einen Regler wie Balance oder Vorverstärkung setzt ihn auf
  `PositionDefault` zurück.

## 3. Offene Punkte
- Aktion beim Loslassen (Beleg mit geladener Playlist und Wiedergabe-Knopf).
- Doppelklick, Rechtsklick (`ContextMenu`, `PopupMenu`), Tastatur, Fokus.
- Größenänderung, Andocken, Magnetkanten (`MagnetRectOffsets`).
- Treffermasken.

## Testfälle (für die Umsetzung)
1. Synthetisches Formular mit einem 4-Bild-Knopf: Maus darüber → Bild 1, gedrückt → 2, heraus
   gezogen → 2, außerhalb losgelassen → 0 und keine Aktion; innerhalb losgelassen → Aktion, Bild 1.
2. Regler W 160, tw 12, p 0,8: Klick bei x 40 → p ≈ 0,2297; zwei Rasten hoch → +0,04; Ziehen nach
   x 120 → Schieber links 114; Maus unterhalb → Wert bleibt.
4. `SliderMasked` mit 4 Einzelbildern, letztes = Wertekarte (linke Hälfte g 64, rechte g 255,
   eine Ecke Alpha 0): p = 1 → Einzelbild 2; Klick links → p = 64/255, Einzelbild ⌊0,251 · 3⌋ = 0;
   Klick rechts → p = 1, Einzelbild 2; Klick in die Ecke → unverändert.
3. Druck auf freie Fläche (nur Layout-Objekte), Zug um (dx, dy) → Fenster um (dx, dy) verschoben;
   Druck auf ein Steuerelement → kein Verschieben.
