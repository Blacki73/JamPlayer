# Spec: Fenster (Größe ändern, Verschieben, Andocken)

**Zweck:** Wie ein Skin-Fenster mit der Maus vergrößert, verschoben und angedockt wird. Grundlage
für Schritt U6 der Testversion 0.3 (`docs/PLAN.md`).

**Stand:** 2026-12-21 · Spec-Team · Version 0.2 (Entwurf; v0.2: §3 Ablösen, Einrasten, gemeinsames Verschieben)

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

## 3. Andocken (beobachtet, `U6E`–`U6K`)
- **Sichtbarer Rand:** Pandemic-Fenster haben einen 4 px breiten durchsichtigen Schattenrand
  (vgl. §1 Griffzone ab 4 px). Abstände unten gelten zwischen den **sichtbaren** Rändern
  [UNBESTÄTIGT: Ermittlung über den ersten undurchsichtigen Pixel bzw. eine feste Randbreite].
- **Ablösen:** Ziehen an einer freien Fläche der angedockten Playlist (Fußleiste) verschiebt sie;
  danach sind Hauptteil (369×198) und Playlist (369×442) zwei Fenster. Ein Fenster aus zwei
  Teilen (`LayoutDockSite`) zerfällt dabei in getrennte Fenster.
- **Einrasten (Magnet):** Kommt der sichtbare Rand eines Fensters beim Verschieben dem sichtbaren
  Rand eines anderen Fensters näher als etwa **8 px**, springt es bündig daran (sichtbare Ränder
  berühren sich; die Fensterrechtecke überlappen sich um die Schattenränder, Beleg: Playlist-y 370
  bei Hauptteil 180 + 198). Belege: sichtbarer Abstand 6 und 7 → eingerastet; 9 und 12 → nicht.
  Schwelle 8 [UNBESTÄTIGT, zwischen 7 und 9]. Eingerastete Fenster bleiben getrennte Fenster.
- **Gemeinsames Verschieben:** Wird der Hauptteil verschoben, bewegen sich die an ihm
  eingerasteten Fenster (Playlist unten, Equalizer rechts) um denselben Betrag mit (Beleg: +100/+60
  für alle drei). Ob umgekehrt ein eingerastetes Fenster allein bewegt werden kann: ja (Ablösen).
- **Equalizer** rastet rechts neben dem Hauptteil ein (beobachtet bei x = Haupt-x + 349,
  y = Haupt-y + 10) [UNBESTÄTIGT: Ursprung der Lage].
- **Bildschirmränder:** Einrasten am Bildschirmrand [UNBESTÄTIGT, Vorschlag: dieselbe Schwelle].

## Offene Punkte
- Griffzonen an Skins ohne Schattenrand; Ecken; Breitenänderung bei `AllowResizeByWidth = True`.
- Andocken: Auslösung, Einrastabstand, gemeinsames Verschieben, Speichern der Lage.
- Verhalten unter Wayland (Compositor bestimmt Lage; `xdg_toplevel.resize`/`move`).

## Hinweis zur Messung
- Unter Xvfb/Wine kommen beim Verschieben nur etwa 90 % der Mausstrecke an (erster Schritt
  verschluckt); die Belege sind darauf umgerechnet. Beim Größeändern 100 %.

## Testfälle (synthetisch)
1. Fenster mit `AllowResizeByHeight`: Ziehen ab 5 px über dem unteren Rand um +10 → Höhe +10;
   ab 2 px über dem Rand bei durchsichtigem Rand → keine Änderung.
2. `AllowResizeByWidth = False`: Ziehen am rechten Rand um +10 → Lage x +10, Breite gleich.
3. Zwei Fenster mit 4-px-Schattenrand: sichtbarer Abstand 7 beim Loslassen → bündig (Rechtecke
   überlappen 8); Abstand 9 → bleibt.
4. Hauptfenster mit eingerasteter Playlist um (+100, +60) verschieben → Playlist ebenso.
