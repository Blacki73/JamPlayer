"""Eigene Liniensymbole für JAM Dark (theme-jamdark.md §4): 20×20, Strich 1,5 px bei 96 dpi.

Schreibt themes/jamdark/icons/*.svg. Platzhalter {fg}/{bg} füllt jam-theme je Einzelbild.
Aufruf: make themes-gen (oder python3 themes/jamdark/gen/icons.py). Teil der Quellen von JAM Dark
(GPL-3.0-or-later, bevorzugte Form zur Bearbeitung, theme-jamdark.md §1).
"""
import os

OUT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'icons')
os.makedirs(OUT, exist_ok=True)

HEAD = '<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
STROKE = '<g fill="none" stroke="{{fg}}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" transform="translate({dx} {dy})">{body}</g>'


def button(name, body, w=24, h=24, fill=''):
    """Knopf w×h: Hoverfläche {bg} (abgerundet), Symbol 20×20 mittig."""
    dx, dy = (w - 20) / 2, (h - 20) / 2
    s = HEAD.format(w=w, h=h)
    s += f'<rect x="0.5" y="0.5" width="{w - 1}" height="{h - 1}" rx="5" fill="{{bg}}"/>'
    if fill:
        s += f'<g fill="{{fg}}" transform="translate({dx} {dy})">{fill}</g>'
    s += STROKE.format(dx=dx, dy=dy, body=body)
    s += '</svg>\n'
    open(f'{OUT}/{name}.svg', 'w').write(s)


def glyph(name, body, fill=''):
    """Menüsymbol 16×16 (Symbol auf 0,8 verkleinert), ohne Fläche."""
    s = HEAD.format(w=16, h=16)
    if fill:
        s += f'<g fill="{{fg}}" transform="scale(0.8)">{fill}</g>'
    s += ('<g fill="none" stroke="{fg}" stroke-width="1.875" stroke-linecap="round" '
          f'stroke-linejoin="round" transform="scale(0.8)">{body}</g></svg>\n')
    open(f'{OUT}/glyph-{name}.svg', 'w').write(s)


ICONS = {
    'play': ('<path d="M7 4.5 L15.5 10 L7 15.5 Z"/>', ''),
    'pause': ('<path d="M7.5 5 V15 M12.5 5 V15"/>', ''),
    'stop': ('<rect x="5.5" y="5.5" width="9" height="9" rx="1.5"/>', ''),
    'prev': ('<path d="M5.5 5 V15 M15 5 L8 10 L15 15 Z"/>', ''),
    'next': ('<path d="M14.5 5 V15 M5 5 L12 10 L5 15 Z"/>', ''),
    'shuffle': ('<path d="M3.5 6.5 H6.5 L13 13.5 H16.5 M3.5 13.5 H6.5 L13 6.5 H16.5 '
                'M14.5 4.5 L16.5 6.5 L14.5 8.5 M14.5 11.5 L16.5 13.5 L14.5 15.5"/>', ''),
    'repeat': ('<path d="M4 9.5 V8.5 A2.5 2.5 0 0 1 6.5 6 H15.5 M13.5 4 L15.5 6 L13.5 8 '
               'M16 10.5 V11.5 A2.5 2.5 0 0 1 13.5 14 H4.5 M6.5 12 L4.5 14 L6.5 16"/>', ''),
    'equalizer': ('<path d="M5 4 V16 M10 4 V16 M15 4 V16 M3 12 H7 M8 7 H12 M13 10 H17"/>', ''),
    'library': ('<path d="M4.5 4 V16 M8.5 4 V16 M11.5 4.8 L15.5 15.2"/>', ''),
    'playlist': ('<path d="M3.5 6 H15.5 M3.5 10 H15.5 M3.5 14 H10"/>',
                 '<path d="M13 12.5 L17.5 14.75 L13 17 Z"/>'),
    'menu': ('<path d="M4 6 H16 M4 10 H16 M4 14 H16"/>', ''),
    'minimize': ('<path d="M5 14.5 H15"/>', ''),
    'maximize': ('<rect x="5" y="5" width="10" height="10" rx="1.5"/>', ''),
    'close': ('<path d="M5.5 5.5 L14.5 14.5 M14.5 5.5 L5.5 14.5"/>', ''),
    'undock': ('<rect x="4" y="8" width="8" height="8" rx="1.5"/><path d="M10.5 4 H16 V9.5 M16 4 L10 10"/>', ''),
    'plus': ('<path d="M10 4.5 V15.5 M4.5 10 H15.5"/>', ''),
    'minus': ('<path d="M4.5 10 H15.5"/>', ''),
    'search': ('<circle cx="8.5" cy="8.5" r="4.5"/><path d="M12 12 L16 16"/>', ''),
    'sort': ('<path d="M6.5 4 V16 M3.5 13 L6.5 16 L9.5 13 M13.5 16 V4 M10.5 7 L13.5 4 L16.5 7"/>', ''),
    'star': ('<path d="M10 3.5 L11.9 7.6 L16.4 8.1 L13 11.1 L14 15.6 L10 13.3 L6 15.6 L7 11.1 '
             'L3.6 8.1 L8.1 7.6 Z"/>', ''),
    'more': ('', '<circle cx="5" cy="10" r="1.4"/><circle cx="10" cy="10" r="1.4"/>'
                 '<circle cx="15" cy="10" r="1.4"/>'),
    'speaker': ('<path d="M3.5 8 H6.5 L10.5 5 V15 L6.5 12 H3.5 Z M13 7.5 A3.5 3.5 0 0 1 13 12.5 '
                'M15 5.5 A6.5 6.5 0 0 1 15 14.5"/>', ''),
    'mute': ('<path d="M3.5 8 H6.5 L10.5 5 V15 L6.5 12 H3.5 Z M13 8 L17 12 M17 8 L13 12"/>', ''),
    'info': ('<circle cx="10" cy="10" r="6.5"/><path d="M10 9 V13.5"/>', '<circle cx="10" cy="6.6" r="1"/>'),
    'copy': ('<rect x="7" y="7" width="9" height="9" rx="1.5"/><path d="M13 4 H5.5 A1.5 1.5 0 0 0 4 5.5 V13"/>', ''),
    'file': ('<path d="M5 3.5 H11.5 L15 7 V16.5 H5 Z M11.5 3.5 V7 H15"/>', ''),
    'folder': ('<path d="M3.5 6 A1.5 1.5 0 0 1 5 4.5 H8 L9.5 6 H15 A1.5 1.5 0 0 1 16.5 7.5 V14 '
               'A1.5 1.5 0 0 1 15 15.5 H5 A1.5 1.5 0 0 1 3.5 14 Z"/>', ''),
    'pin': ('<path d="M7 3.5 H13 M8 3.5 V9 L5.5 12 H14.5 L12 9 V3.5 M10 12 V16.5"/>', ''),
    'restore': ('<rect x="4" y="7" width="9" height="9" rx="1.5"/><path d="M7 4 H16 V13"/>', ''),
    'top': ('<path d="M4 4.5 H16 M10 16 V8 M6.5 11.5 L10 8 L13.5 11.5"/>', ''),
    'reset': ('<path d="M5 10 A5 5 0 1 0 6.5 6.5 M5 4 V7 H8"/>', ''),
    'power': ('<path d="M10 3.5 V9.5 M6.2 6 A5.5 5.5 0 1 0 13.8 6"/>', ''),
    'clock': ('<circle cx="10" cy="10" r="6.5"/><path d="M10 6 V10 L13 12"/>', ''),
    'gear': ('<circle cx="10" cy="10" r="2.5"/><path d="M10 3 V5 M10 15 V17 M3 10 H5 M15 10 H17 '
             'M5 5 L6.5 6.5 M13.5 13.5 L15 15 M5 15 L6.5 13.5 M13.5 6.5 L15 5"/>', ''),
    'plug': ('<path d="M7.5 3.5 V7 M12.5 3.5 V7 M5.5 7 H14.5 V10 A4.5 4.5 0 0 1 5.5 10 Z M10 14.5 V16.5"/>', ''),
    'brush': ('<path d="M15.5 4.5 L9 11 M8.5 11.5 A2.5 2.5 0 0 0 5 14 C5 15.5 4 16 3.5 16 '
              'C6 16.5 9 16 9 13.5 Z"/>', ''),
    'keys': ('<rect x="3" y="6" width="14" height="8" rx="1.5"/><path d="M6 9 H6.1 M9 9 H9.1 M12 9 H12.1 '
             'M14 9 H14.1 M7 11.5 H13"/>', ''),
    'tools': ('<path d="M12.5 4 A3.5 3.5 0 0 0 9 8.5 L4 13.5 L6.5 16 L11.5 11 A3.5 3.5 0 0 0 16 7.5 '
              'L13.5 10 L11 9 L10 6.5 Z"/>', ''),
    'remove': ('<path d="M4.5 6 H15.5 M8 6 V4.5 H12 V6 M6 6 L6.8 16 H13.2 L14 6"/>', ''),
    'send': ('<path d="M4 10 H15 M11 6 L15 10 L11 14"/>', ''),
    'add': ('<path d="M10 4.5 V15.5 M4.5 10 H15.5"/>', ''),
}

for name, (body, fill) in ICONS.items():
    button(name, body, fill=fill)
    glyph(name, body, fill=fill)

# kleine Knöpfe 20×20 (Fensterknöpfe, Fuß der Listen)
for name in ['minimize', 'maximize', 'close', 'menu', 'pin', 'top', 'restore']:
    body, fill = ICONS[name]
    button(f'{name}-s', body, w=20, h=20, fill=fill)

# Transport 32×32
for name in ['play', 'pause', 'prev', 'stop', 'next']:
    body, fill = ICONS[name]
    button(f'{name}-l', body, w=32, h=32, fill=fill)

# Leeres Bild (ungenutzte Einzelbilder)
open(f'{OUT}/empty.svg', 'w').write(HEAD.format(w=16, h=16) + '</svg>\n')

# Stern der Bewertung: 12×12, gefüllt mit {fg}, Rand {bg}
open(f'{OUT}/rate-star.svg', 'w').write(
    HEAD.format(w=12, h=12) +
    '<path transform="scale(0.6)" d="M10 2.5 L12.2 7.3 L17.4 7.9 L13.5 11.4 L14.6 16.6 L10 14 L5.4 16.6 '
    'L6.5 11.4 L2.6 7.9 L7.8 7.3 Z" fill="{fg}" stroke="{bg}" stroke-width="1.6" stroke-linejoin="round"/></svg>\n')

# Auf-/Zuklappen (Playlist-Gruppen): 12×12, Einzelbild 0 zu (›), 1 auf (⌄)
open(f'{OUT}/chevron-right.svg', 'w').write(
    HEAD.format(w=12, h=12) + '<path d="M4.5 3 L7.5 6 L4.5 9" fill="none" stroke="{fg}" '
    'stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>\n')
open(f'{OUT}/chevron-down.svg', 'w').write(
    HEAD.format(w=12, h=12) + '<path d="M3 4.5 L6 7.5 L9 4.5" fill="none" stroke="{fg}" '
    'stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>\n')
# Schalter der Playlist (Einträge/Gruppen ein/aus): 12×12, Kreis leer bzw. Haken
open(f'{OUT}/switch-off.svg', 'w').write(
    HEAD.format(w=12, h=12) + '<rect x="1.5" y="1.5" width="9" height="9" rx="2" fill="none" '
    'stroke="{fg}" stroke-width="1"/></svg>\n')
open(f'{OUT}/switch-on.svg', 'w').write(
    HEAD.format(w=12, h=12) + '<rect x="1.5" y="1.5" width="9" height="9" rx="2" fill="none" '
    'stroke="{fg}" stroke-width="1"/><path d="M3.8 6.2 L5.4 7.8 L8.4 4.4" fill="none" stroke="{fg}" '
    'stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/></svg>\n')
