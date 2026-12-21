# Spec: Fenster (Größe ändern, Verschieben, Andocken)

**Zweck:** Wie ein Skin-Fenster mit der Maus vergrößert, verschoben und angedockt wird. Grundlage
für Schritt U6 der Testversion 0.3 (`docs/PLAN.md`).

**Stand:** 2026-12-21 · Spec-Team · Version 0.1 (Entwurf, erste Beobachtungen)

## Quellen
- Beobachtung in der Referenzumgebung (AIMP 5.40 unter Wine, Xvfb, 96 DPI, Fenstermanager
  openbox), 2026-12-21, Skin Pandemic (Hauptfenster 369×640 mit angedockter Playlist): Ziehen mit
  der Maus in festen Abständen vom Fensterrand, Fenstergröße danach mit `xdotool`
  (`U6A`–`U6D`, nur lokal).
- `skin-layout.md` §2 (`AllowResizeByWidth`/`ByHeight`, `SizeMinimal`/`SizeMaximal`).

**Erklärung:** Keine Quelle dieser Spec beruht auf der Analyse von AIMP-Programmdateien
(EXE/DLL/Plugins/Skin-Editor) oder auf Informationen Dritter, die daraus gewonnen wurden.

## 1. Größe ändern (beobachtet)
- **Griffzone:** Ziehen am unteren Rand ändert die Höhe, wenn die Maus **4 … 8 px** innerhalb
  des Fensterrechtecks beginnt. 0 … 3 px vom Rand: keine Wirkung (bei Pandemic durchsichtiger
  Schattenrand; ob die Zone am ersten undurchsichtigen Pixel beginnt: [UNBESTÄTIGT]).
- Die Höhe folgt der Maus pixelgenau (Ziehen um 10 → +10, um 100 → +100), kein Raster.
- **`AllowResizeByWidth = False`** (Pandemic `Main`): Ziehen am linken oder rechten Rand
  ändert die Breite nicht, sondern **verschiebt das Fenster** (wie Ziehen an einer freien Fläche).
  Ebenso der obere Rand.
- Begrenzung durch `SizeMinimal`/`SizeMaximal` nach `skin-layout.md` §2 [Grenzwerte nicht gemessen].
- Mauszeiger über der Griffzone: Größenänderungspfeil [UNBESTÄTIGT, unter Xvfb nicht sichtbar].

## 2. Verschieben
- Ziehen an einer Fläche ohne Bedienelement verschiebt das Fenster (beobachtet, auch an den
  Rändern ohne Größenänderung).

## 3. Andocken (erste Beobachtung)
- Ziehen im unteren Bereich der angedockten Playlist (9 px über dem unteren Rand, auf der
  Fußleiste) **löst die Playlist ab**: danach sind Hauptteil (369×198) und Playlist zwei
  getrennte Fenster mit Lücke [UNBESTÄTIGT: genaue Auslösefläche, Rückweg].
- Ebenso nach Ziehen aus der rechten unteren Ecke (360, 630).
- Wiederandocken, Einrasten an Bildschirm- und Fensterrändern (Abstand): offen.

## Offene Punkte
- Griffzonen an Skins ohne Schattenrand; Ecken; Breitenänderung bei `AllowResizeByWidth = True`.
- Andocken: Auslösung, Einrastabstand, gemeinsames Verschieben, Speichern der Lage.
- Verhalten unter Wayland (Compositor bestimmt Lage; `xdg_toplevel.resize`/`move`).

## Testfälle (synthetisch)
1. Fenster mit `AllowResizeByHeight`: Ziehen ab 5 px über dem unteren Rand um +10 → Höhe +10;
   ab 2 px über dem Rand bei durchsichtigem Rand → keine Änderung.
2. `AllowResizeByWidth = False`: Ziehen am rechten Rand um +10 → Lage x +10, Breite gleich.
