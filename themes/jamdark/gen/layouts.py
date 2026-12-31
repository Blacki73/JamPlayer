"""Erzeugt die Quellen von JAM Dark unter themes/jamdark/ (theme-jamdark.md, eigene Arbeit).

Layouts als Text-XML, Formen als SVG, Beschreibung theme.xml. Aufruf: make themes-gen (oder
python3 themes/jamdark/gen/layouts.py). Teil der Quellen von JAM Dark (GPL-3.0-or-later,
bevorzugte Form zur Bearbeitung, theme-jamdark.md §1).
"""
import os
from xml.sax.saxutils import quoteattr

D = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.makedirs(f'{D}/shapes', exist_ok=True)

COLORS = [
    ('Window', '#1B1B1E'), ('Surface', '#222226'), ('Line', '#303036'), ('Hover', '#2A2A30'),
    ('Text', '#DADADA'), ('Text2', '#8E8E94'), ('Disabled', '#56565C'),
    ('Accent1', '#F5622D'), ('Accent1L', '#F78155'), ('Accent2', '#2D8D6C'), ('Accent2D', '#167B63'),
    ('High', '#E0443A'), ('Selected', '#3A2A24'), ('Playing', '#1F2E29'),
    # W-8 (theme-jamdark.md v0.7 §5 Nr. 1): Aufnahmeanzeige „recording“ [Vorschlag]
    ('Rec', '#E04040'),
]
FONT = 'Noto Sans'


# ---------------------------------------------------------------- XML-Bausteine
class E:
    def __init__(self, tag, attrs=None, children=None):
        self.tag, self.attrs, self.children = tag, dict(attrs or {}), list(children or [])

    def add(self, *c):
        self.children.extend(x for x in c if x is not None)
        return self

    def xml(self, ind=0):
        pad = '  ' * ind
        a = ''.join(f' {k}={quoteattr(str(v))}' for k, v in self.attrs.items())
        if not self.children:
            return f'{pad}<{self.tag}{a}/>\n'
        inner = ''.join(c.xml(ind + 1) for c in self.children)
        return f'{pad}<{self.tag}{a}>\n{inner}{pad}</{self.tag}>\n'


def P(name, value=None, *children, **attrs):
    a = {'name': name}
    if value is not None:
        a['value'] = value
    a.update(attrs)
    return E('property', a, children)


def color(name, cid):
    return P(name, None, P('ID', f'Skin.Color.{cid}'))


def font(name='Font', size=-12, cid='Text', bold=False):
    ch = [P('Name', FONT), P('Height', str(size)), P('ColorID', f'Skin.Color.{cid}')]
    if bold:
        ch.append(P('Style', 'fsBold'))
    return P(name, None, *ch)


def link(src, spin, tpin, expr=None):
    a = {'Source': src, 'SourcePin': spin, 'TargetPin': tpin}
    if expr:
        a['Expression'] = expr
    return E('link', a)


def binds(*links):
    return P('Bindings', None, *links)


def place(x, y, w, h, anchors='1,1,0,0', right=0, bottom=0):
    return P('PlaceInfo', None, anchors=anchors, margins=f'{x},{y},{right},{bottom}', Size=f'{w},{h}')


def control(cls, name, *props, link_=None):
    a = {'class': cls, 'name': name} if link_ is None else {'link': link_, 'name': name}
    return E('control', a, [E('properties', {}, props)])


def item(cls, name, props, controls=(), items=()):
    e = E('item', {'class': cls, 'name': name}, [E('properties', {}, props)])
    if controls:
        e.add(E('controls', {}, controls))
    if items:
        e.add(E('items', {}, items))
    return e


def layout(*items, **attrs):
    return E('layout', attrs, [E('items', {}, items)])


def write(name, root):
    open(f'{D}/{name}.xml', 'w').write('<?xml version="1.0" encoding="utf-8"?>\n' + root.xml())


# Knöpfe: Bild mit 4 Einzelbildern (normal, Hover, gedrückt, deaktiviert); Umschalter mit 8
def button(name, img, x, y, w, h, action=None, anchors='1,1,0,0', right=0, popup=None,
           toggle=None, extra=()):
    props = [place(x, y, w, h, anchors, right), P('Skin', img),
             P('FramesPerState', '4')]
    links = []
    if action:
        src, pin = action
        links.append(link(src, pin, 'Action'))
    if toggle:
        src, pin = toggle
        links.append(link(src, pin, 'State'))
    if links and not any(getattr(x, 'attrs', {}).get('name') == 'Bindings' for x in extra):
        props.append(binds(*links))
    if popup:
        props.append(P('PopupMenu', popup))
    props.extend(extra)
    return control('Button', name, *props)


def text(name, x, y, w, h, src=None, template=None, size=-12, cid='Text', bold=False,
         anchors='1,1,0,0', right=0, align=None, action=False):
    props = [place(x, y, w, h, anchors, right), font('Font', size, cid, bold)]
    if template is not None:
        props.append(P('Template', template))
    if align:
        props.append(P('Alignment', align))
    if src:
        links = [link(src[0], src[1], 'DisplayValue')]
        if action:
            links.append(link(src[0], src[1], 'Action'))
        props.append(binds(*links))
    return control('TextDisplay', name, *props)


# Vorschübe von Noto Sans bei 11 px (Geviert 1000: Ziffer 572, Doppelpunkt 268, Leerzeichen 260),
# gerundet wie beim Zeichnen
T_DIG, T_COLON, T_SPACE = 6, 3, 3


def duration(name, x, expr):
    """Dauer „/ 2:00“ der Zeitanzeige, sichtbar, wenn `expr` (Position in Sekunden) gilt."""
    return control('TextDisplay', name, place(x, 22, 80, 16), font('Font', -11, 'Text2'),
                   P('Template', '/ %time(HMS;:;Z)'),
                   binds(link('prvPlayerState', 'TrackDuration', 'DisplayValue'),
                         link('prvPlayerState', 'TrackPosition', 'Visibility', expr)))


def container(name, align, size_min=None, size_max=None, color_id=None, controls=(), items=(),
              extra=(), texture=None):
    props = [P('Alignment', align)]
    if size_min:
        props.append(P('SizeMinimal', size_min))
    if size_max:
        props.append(P('SizeMaximal', size_max))
    if texture:
        props.append(P('Texture', texture))
    if color_id:
        props.append(color('Color', color_id))
    props.extend(extra)
    return item('LayoutContainer', name, props, controls, items)


def centered(n, w, gap, total):
    """x-Lagen von n Knöpfen der Breite w, mittig in total."""
    span = n * w + (n - 1) * gap
    x0 = (total - span) // 2
    return [x0 + k * (w + gap) for k in range(n)]


def sym(x, w, total):
    """Ränder (l, r) für mittige Verankerung (anchors 0): l + B + r = Elternbreite."""
    return x, total - x - w


# ---------------------------------------------------------------- Vorlagen (Infoblock §5.1)
def nth(k, fields):
    """Vorlage: k-tes nicht leeres Feld (Leere rücken nach, §5.1)."""
    if not fields:
        return ''
    f, rest = fields[0], fields[1:]
    if k == 0:
        return f'%IF({f},{f},{nth(0, rest)})'
    return f'%IF({f},{nth(k - 1, rest)},{nth(k, rest)})'


DOT = ' · '
POS = '%Inc(%Index,0) / %Total'
F_TITLE = '%IF(%Title,%Title,%FileName)'
F_ARTIST = '%Artist'
F_ALBUM = f'%IF(%Album,%Album%IF(%Year,{DOT}%Year,),%Year)'
F_GENRE = f'%IF(%Genre,%Genre%IF(%Total,{DOT}{POS},),%IF(%Total,{POS},))'
F_TECH = ('%FileFormat' + ''.join(f'%IF(%{m},{DOT}%{m},)' for m in
                                   ['SampleRate', 'BitDepth', 'Bitrate', 'Channels', 'FileSize']))
INFO = [F_ARTIST, F_ALBUM, F_GENRE, F_TECH]


# ---------------------------------------------------------------- Hauptfenster (§5.1)
W, H_TOP, H_BOTTOM, W_RIGHT, H_MAIN = 560, 28, 68, 36, 230
H_INFO = H_MAIN - H_TOP - H_BOTTOM
# BUG-094: Spektrumanzeige (ACS5 `SpectrumDisplay`): 24 Bänder je 2 px + 1 px Abstand
SPEC_BANDS = 24
SPEC_W = SPEC_BANDS * 3 - 1
W_INFO = W - W_RIGHT


def main_form():
    title = container('mfTitleBar', 'laTop', f'0,{H_TOP}', controls=[
        button('mfMenu', 'Btn.MenuS', 8, 4, 20, 20, popup='pmMainMenu'),
        button('mfMinimize', 'Btn.MinimizeS', 0, 4, 20, 20, ('AIMPMainForm', 'Minimize'),
               anchors='0,1,1,0', right=56),
        button('mfMaximize', 'Btn.MaximizeS', 0, 4, 20, 20, ('AIMPMainForm', 'Maximize'),
               anchors='0,1,1,0', right=32),
        button('mfClose', 'Btn.CloseS', 0, 4, 20, 20, ('acMainExit', 'Action'),
               anchors='0,1,1,0', right=8),
    ])
    tx = centered(4, 32, 8, W)
    transport = []
    for (name, img, act, tog), x in zip([
        ('mfPrev', 'Btn.Prev', 'acPlayerPrevTrack', None),
        ('mfStop', 'Btn.Stop', 'acPlayerStop', None),
        ('mfPlay', 'Tgl.PlayPause', 'acPlayerPlayPause', 'acPlayerPlayPause'),
        ('mfNext', 'Btn.Next', 'acPlayerNextTrack', None),
    ], tx):
        l, r = sym(x, 32, W)
        transport.append(button(name, img, l, 28, 32, 32, (act, 'Action'), anchors='0,1,0,0',
                                right=r, toggle=(tog, 'State') if tog else None))
    bottom = container('mfBottom', 'laBottom', f'0,{H_BOTTOM}', controls=[
        control('SeekBar', 'mfSeek', place(12, 4, W - 24, 14, '1,1,1,0', 12),
                P('Skin', 'Seek.Track'), P('SkinThumb', 'Seek.Thumb'),
                binds(link('prvPlayerState', 'Action', 'Action'))),
        # Zeit bündig mit dem Cover (x 13): „0:14 / 2:00“. Ziffern von Noto Sans sind gleich
        # breit; die Dauer steht je nach Länge der Position (m:ss, mm:ss, h:mm:ss) an einer von
        # drei Stellen, sichtbar nach der Position in Sekunden.
        text('mfPosition', 13, 22, 64, 16, ('prvPlayerState', 'TrackPosition'),
             '%time(HMS;:;Z)', -11, 'Text2', action=True),
        *[duration(f'mfDuration{k}', 13 + w + T_SPACE, expr)
          for k, (w, expr) in enumerate([
              (3 * T_DIG + T_COLON, 'Value < 600'),
              (4 * T_DIG + T_COLON, 'If(Value < 600, 0, Value < 3600)'),
              (5 * T_DIG + 2 * T_COLON, 'Value >= 3600')])],
        *transport,
        # W-8 (v0.7 §5 Nr. 1): „recording“ unter der Zeitanzeige, linksbündig mit ihr; nur
        # während einer Aufnahme, blinkt 1 s an / 1 s aus über Skin-Mittel (Zeitgeber
        # `RecBlinkTimer` schaltet den Zähler `RecBlink`, siehe schema()), auch im ACS5-Export
        control('TextDisplay', 'mfRecording', place(13, 42, 80, 14),
                font('Font', -11, 'Rec', False), P('Template', 'recording'),
                binds(link('acPlayerRadioCapture', 'State', 'Visibility'),
                      link('RecBlink', 'Position', 'Visibility', 'Value = 0'))),
        button('mfMute', 'Tgl.Mute', 0, 32, 24, 24, ('acPlayerVolumeMute', 'Action'),
               anchors='0,1,1,0', right=112, toggle=('acPlayerVolumeMute', 'State')),
        control('Slider', 'mfVolume', place(0, 37, 96, 14, '0,1,1,0', 12),
                P('Skin', 'Vol.Track'), P('SkinThumb', 'Vol.Thumb'),
                binds(link('prvVolume', 'Action', 'Action'))),
    ])
    bar = []
    for k, (name, img, src, pin) in enumerate([
        ('mfEqualizer', 'Tgl.Equalizer', 'EqualizerFrame', 'Visible'),
        ('mfShuffle', 'Tgl.Shuffle', 'acPlayerShuffle', None),
        ('mfRepeat', 'Tgl.Repeat', 'acPlayerRepeat', None),
        ('mfLibrary', 'Tgl.Library', 'MusicLibraryFrame', 'Visible'),
        ('mfPlaylist', 'Tgl.Playlist', 'PlaylistFrame', 'Visible'),
    ]):
        p = pin or 'Action'
        bar.append(button(name, img, 6, 3 + 26 * k, 24, 24, (src, p),
                          toggle=(src, pin or 'State')))
    right = container('mfRightBar', 'laRight', f'{W_RIGHT},0', controls=bar)
    # BUG-094 (§5.1 v0.3): Spektrumanzeige links neben der Pegelanzeige
    tw = W_INFO - 152 - 40 - SPEC_W - 8
    TEXT_RIGHT = 40 + SPEC_W + 8
    lines = [
        text('mfTitle', 152, 8, tw, 22, ('prvPlayingFileInfo', 'FileInfo'), F_TITLE, -14,
             'Text', True, '1,1,1,0', TEXT_RIGHT),
        text('mfLine2', 152, 32, tw, 18, ('prvPlayingFileInfo', 'FileInfo'), nth(0, INFO), -12,
             'Text', False, '1,1,1,0', TEXT_RIGHT),
        text('mfLine3', 152, 52, tw, 18, ('prvPlayingFileInfo', 'FileInfo'), nth(1, INFO), -12,
             'Text2', False, '1,1,1,0', TEXT_RIGHT),
        text('mfLine4', 152, 72, tw, 16, ('prvPlayingFileInfo', 'FileInfo'), nth(2, INFO), -11,
             'Text2', False, '1,1,1,0', TEXT_RIGHT),
        text('mfLine5', 152, 90, tw, 16, ('prvPlayingFileInfo', 'FileInfo'), nth(3, INFO), -11,
             'Text2', False, '1,1,1,0', TEXT_RIGHT),
    ]
    rating = control('Rating', 'mfRating', place(152, 110, 70, 14), P('Skin', 'Rate.Star'),
                     binds(link('prvPlayingFileInfo', 'Mark', 'DisplayValue'),
                           link('prvPlayingFileInfo', 'MarkAvailable', 'Visibility')))
    meter = control('jam.LevelMeter', 'mfLevel', place(0, 12, 16, 110, '0,1,1,0', 12),
                    P('Orientation', 'Vertical'), P('Channels', 'Stereo'), P('Segments', '24'),
                    P('SegmentGap', '1'), color('ColorLow', 'Accent2'),
                    color('ColorMid', 'Accent1'), color('ColorHigh', 'High'),
                    color('ColorBackground', 'Surface'), color('PeakColor', 'Text'),
                    P('MidFrom', '-12'), P('HighFrom', '-3'))
    cover = control('CoverArtDisplay', 'mfCover', place(12, 3, 128, 128),
                    P('Skin', 'Cover.Placeholder'), P('ContentOffsets', '1,1,1,1'),
                    binds(link('prvPlayingFileInfo', 'CoverArt', 'DisplayValue')))
    spectrum = control('SpectrumDisplay', 'mfSpectrum',
                       place(0, 12, SPEC_W, 110, '0,1,1,0', 12 + 16 + 8),
                       P('ColumnsCount', str(SPEC_BANDS)), P('ColumnsIndent', '1'),
                       P('Source', 'ssCommon'), color('Color', 'Accent2'),
                       color('PeakColor', 'Accent1'))
    info = container('mfInfo', 'laClient', controls=[cover, *lines, rating, spectrum, meter])
    main = container('mfMain', 'laTop', f'{W},{H_MAIN}', f'0,{H_MAIN}', texture='Window.Frame',
                     items=[title, bottom, right, info])
    site = item('LayoutDockSite', 'PlaylistFrameSite', [
        P('Alignment', 'laClient'),
        P('AllowedForms', 'PlaylistFrame', E('form', {'name': 'PlaylistFrame'}),
          default='PlaylistFrame'),
    ])
    write('AIMPMainForm', layout(main, site))


# ---------------------------------------------------------------- Playlist (§5.2)
PW, PH = 560, 220


def list_fonts(name, size, cid_normal, playing=True, bold=False):
    ch = [font('Normal', size, cid_normal, bold), font('Selected', size, 'Text', bold)]
    if playing:
        ch += [font('Playing', size, 'Accent2', bold), font('PlayingSelected', size, 'Accent2', bold)]
    ch.append(font('Disabled', size, 'Disabled', bold))
    return P(name, None, *ch)


def playlist_form():
    win = container('plWindowBar', 'laTop', '0,28', color_id='Window', extra=[
        binds(link('PlaylistFrame', 'Docked', 'Visibility', 'NOT Value'))], controls=[
        text('plCaption', 12, 6, 200, 16, None, 'Playlist', -12, 'Text2', True),
        button('plMaximize', 'Btn.MaximizeS', 0, 4, 20, 20, ('PlaylistFrame', 'Maximize'),
               anchors='0,1,1,0', right=32),
        button('plClose', 'Btn.CloseS', 0, 4, 20, 20, ('PlaylistFrame', 'Visible'),
               anchors='0,1,1,0', right=8),
    ])
    tabs = control('TabControl', 'plTabs', place(8, 3, PW - 48, 26, '1,1,1,0', 40),
                   P('TabsOptions', None, P('Skin', 'Tab'), P('AutoSize', 'True'),
                     P('AutoSizeMaxWidth', '180'), P('TextOffsets', '10,0,10,0'),
                     P('TextOffsetsActive', '10,0,10,0'), P('IndentBetweenTabs', '2'),
                     font('Font', -12, 'Text2'), font('FontHot', -12, 'Text'),
                     font('FontActive', -12, 'Text'), font('FontActiveHot', -12, 'Text'),
                     font('FontPlaying', -12, 'Accent2'), font('FontPlayingHot', -12, 'Accent2'),
                     font('FontPlayingActive', -12, 'Accent2'),
                     font('FontPlayingActiveHot', -12, 'Accent2')),
                   color('DragDropIndicator', 'Accent1'),
                   binds(link('prvPlaylistManager', 'Action', 'Action')))
    head = container('plHead', 'laTop', '0,32', color_id='Window', controls=[
        tabs,
        button('plNew', 'Btn.Plus', 0, 4, 24, 24, ('acPlaylistNew', 'Action'),
               anchors='0,1,1,0', right=10),
    ])
    search = control('SearchEdit', 'plSearch', place(120, 5, 180, 24), P('Skin', 'Edit'),
                     font('Font', -12, 'Text'), color('HintTextColor', 'Disabled'),
                     color('SelectionColor', 'Accent1'), color('SelectionTextColor', 'Window'))
    foot = container('plFoot', 'laBottom', '0,34', color_id='Window', controls=[
        button('plAdd', 'Btn.Add', 8, 5, 24, 24, ('acMainAddFiles', 'Action')),
        button('plDelete', 'Btn.Remove', 34, 5, 24, 24, ('acPlaylistDeleteSelected', 'Action')),
        button('plSort', 'Btn.Sort', 60, 5, 24, 24, popup='pmSorting'),
        button('plMore', 'Btn.More', 86, 5, 24, 24, popup='pmMisc'),
        search,
        text('plInfo', 0, 9, 230, 16, ('Playlist', 'ContentInfo'), None, -11, 'Text2',
             anchors='0,1,1,0', right=10, align='taRightJustify'),
    ])
    body_h = PH - 32 - 34
    res = P('Resources', None,
            list_fonts('HeaderFonts', -12, 'Text', False, True),
            list_fonts('ItemLine1Fonts', -12, 'Text'),
            list_fonts('ItemLine2Fonts', -11, 'Text2', False),
            P('HeaderSwitches', 'PL.Switch'), P('ItemSwitches', 'PL.Switch'),
            P('ItemMarks', 'PL.Mark'), P('HeaderExpandButtons', 'PL.Expand'),
            P('ItemBackgroundColors', None, color('Selected', 'Selected'),
              color('Playing', 'Playing'), color('PlayingSelected', 'Selected')),
            P('HeaderBackgroundColors', None, color('Selected', 'Hover')),
            color('FocusRectColor', 'Accent1'), color('BackgroundColor', 'Surface'))
    plist = control(None, 'plList', place(0, 0, PW - 12, body_h, '1,1,1,1', 12), res,
                    link_='Playlist')
    scroll = control('ScrollBar', 'plScroll', place(0, 2, 8, body_h - 4, '0,1,1,1', 2, 2),
                     P('SkinThumb', 'Scroll.Thumb'), binds(link('plList', 'Viewport', 'Action')))
    body = container('plBody', 'laClient', color_id='Surface', controls=[plist, scroll])
    root = container('plRoot', 'laClient', f'{PW},{PH}', texture='Window.Frame',
                     items=[win, head, foot, body])
    write('PlaylistFrame', layout(root))


# ---------------------------------------------------------------- Bibliothek (§5.3)
MW, MH = 760, 480


def ml_form():
    # BUG-077: alle Angaben der Liste unter `Style` (skin-list-controls.md §3.1), die Farben
    # beim Baum zusätzlich unter `StyleTreeList` (Rückfrage 509) – sonst nimmt die
    # Referenzumgebung ihre hellen Vorgaben
    def colors():
        return [color('BackgroundColor', 'Surface'), color('RowColor1', 'Surface'),
                color('RowColor2', 'Window'), color('RowColorText', 'Text'),
                color('RowColorSelectedText', 'Text'), color('RowColorFocusedText', 'Text'),
                color('RowColorDisabledText', 'Disabled'), color('GridColor', 'Line'),
                color('BorderColor', 'Line')]

    def lst(link_name, name, w, h):
        tree = [P('StyleTreeList', None, *colors())] if link_name == 'MLGroupingTree' else []
        return control(None, name, place(0, 0, w, h, '1,1,1,1'), P('Style', None,
                       P('Borders', ''), P('GridLines', ''), P('ParentBackground', 'False'),
                       *colors(), font('Font', -12, 'Text'),
                       font('ColumnHeaderFont', -10, 'Text2', True),
                       font('AlphabeticIndexCellFont', -11, 'Text2'),
                       font('AlphabeticIndexCellFontSelected', -11, 'Window', True),
                       P('AlphabeticIndex', 'ML.Index'), P('AlphabeticIndexCell', 'ML.IndexCell'),
                       P('AlphabeticIndexIndentBetweenCells', '2'),
                       P('ColumnHeader', 'ML.ColumnHeader'),
                       P('ColumnHeaderFilterButton', 'ML.Filter'),
                       P('RowContentOffsets', None, P('Left', value='6'), P('Top', value='3'),
                         P('Right', value='6'), P('Bottom', value='3')),
                       P('TextureBackgroundHorz', 'Scroll.Track'),
                       P('TextureThumbHorz', 'Scroll.ThumbH'),
                       P('TextureBackgroundVert', 'Scroll.TrackV'),
                       P('TextureThumbVert', 'Scroll.Thumb')), *tree,
                       link_=link_name)
    head = container('mlHead', 'laTop', '0,36', color_id='Window', controls=[
        control('TabControl', 'mlSources', place(8, 5, 360, 26),
                P('TabsOptions', None, P('Skin', 'Tab'), P('AutoSize', 'True'),
                  P('TextOffsets', '10,0,10,0'), P('TextOffsetsActive', '10,0,10,0'),
                  P('IndentBetweenTabs', '2'), font('Font', -12, 'Text2'),
                  font('FontHot', -12, 'Text'), font('FontActive', -12, 'Text'),
                  font('FontActiveHot', -12, 'Text')),
                binds(link('prvMusicLibraryManager', 'DataSources', 'Action'))),
        text('mlInfo', 0, 10, 240, 16, ('MLTable', 'ContentInfo'), None, -11, 'Text2',
             anchors='0,1,1,0', right=86, align='taRightJustify'),
        button('mlMaximize', 'Btn.MaximizeS', 0, 8, 20, 20, ('MusicLibraryFrame', 'Maximize'),
               anchors='0,1,1,0', right=32),
        button('mlClose', 'Btn.CloseS', 0, 8, 20, 20, ('MusicLibraryFrame', 'Visible'),
               anchors='0,1,1,0', right=8),
    ])
    foot = container('mlFoot', 'laBottom', '0,34', color_id='Window', controls=[
        button('mlAdd', 'Btn.Add', 8, 5, 24, 24, ('acMLAddFiles', 'Action')),
        button('mlDelete', 'Btn.Remove', 34, 5, 24, 24, ('acMLTableDeleteSelected', 'Action')),
        control('SearchEdit', 'mlSearch', place(66, 5, 220, 24), P('Skin', 'Edit'),
                font('Font', -12, 'Text'), color('HintTextColor', 'Disabled'),
                color('SelectionColor', 'Accent1'), color('SelectionTextColor', 'Window'),
                binds(link('MLTable', 'QuickSearch', 'Action'))),
    ])
    body_h = MH - 36 - 34
    group = button('mlGrouping', 'Field', 6, 4, 208, 24,
                   ('prvMusicLibraryManager', 'GroupingPresets'),
                   extra=[binds(link('prvMusicLibraryManager', 'GroupingPresets', 'Action'),
                                link('prvMusicLibraryManager', 'GroupingPresets',
                                     'DisplayValue')),P('Fonts', None, font('Normal', -12, 'Text'), font('Hot', -12, 'Text'),
                                            font('Pressed', -12, 'Accent1'),
                                            font('Disabled', -12, 'Disabled')),
                          P('Alignment', 'taLeftJustify')])
    tree_pane = container('mlTreePane', 'laLeft', '220,0', color_id='Window', items=[
        container('mlGroupBar', 'laTop', '0,32', controls=[group]),
        container('mlTreeBox', 'laClient', controls=[lst('MLGroupingTree', 'mlTree', 220,
                                                         body_h - 32)]),
    ])
    table_pane = container('mlTablePane', 'laClient', controls=[
        lst('MLTable', 'mlTable', MW - 224, body_h)])
    split = item('LayoutSplitView', 'mlContent', [P('Alignment', 'laClient'),
                                                   P('TextureSplitter', 'Splitter')],
                 items=[tree_pane, table_pane])
    root = container('mlRoot', 'laClient', f'{MW},{MH}', texture='Window.Frame',
                     items=[head, foot, split])
    write('MusicLibraryFrame', layout(root))


# ---------------------------------------------------------------- Equalizer (§5.4)
EW, EH = 640, 250
BANDS = 18


def eq_form():
    ctl = [
        button('eqEnabled', 'Tgl.Power', 10, 6, 24, 24, ('prvEqualizer', 'Enabled'),
               toggle=('prvEqualizer', 'Enabled')),
        text('eqCaption', 40, 10, 100, 16, None, 'Equalizer', -12, 'Text', True),
        button('eqPresets', 'Field', 150, 6, 200, 24, popup='pmEQPresets',
               extra=[binds(link('prvEqualizer', 'Preset', 'DisplayValue')),
                      P('Fonts', None, font('Normal', -12, 'Text'), font('Hot', -12, 'Text'),
                        font('Pressed', -12, 'Accent1'), font('Disabled', -12, 'Disabled')),
                      P('Alignment', 'taLeftJustify')]),
        button('eqClose', 'Btn.CloseS', 0, 8, 20, 20, ('EqualizerFrame', 'Visible'),
               anchors='0,1,1,0', right=8),
        control('EqualizerDisplay', 'eqCurve', place(390, 6, EW - 430, 24), P('Skin', 'Eq.Curve'),
                P('ColorCurve', None, P('ID', 'Skin.Color.Accent1')),
                P('ColorPreamp', None, P('ID', 'Skin.Color.Text2')),
                binds(link('prvEqualizer', 'Curve', 'Action'))),
        # Vorverstärkung
        control('Slider', 'eqPreamp', place(16, 50, 14, 140), P('Orientation', 'oVertical'),
                P('Skin', 'Eq.Track'), P('SkinThumb', 'Eq.Thumb'),
                binds(link('prvEqualizer', 'Preamp', 'Action'))),
        text('eqPreampLabel', 4, 196, 38, 14, None, 'Pre', -10, 'Text2', align='taCenter'),
    ]
    for k in range(BANDS):
        x = 60 + k * 31
        ctl.append(control('Slider', f'eqBand{k + 1}', place(x, 50, 14, 140),
                           P('Orientation', 'oVertical'), P('Skin', 'Eq.Track'),
                           P('SkinThumb', 'Eq.Thumb'),
                           binds(link('prvEqualizer', f'Band{k + 1}', 'Action'))))
    labels = ['31', '45', '63', '90', '125', '180', '250', '355', '500', '710', '1k', '1.4k',
              '2k', '2.8k', '4k', '5.6k', '8k', '16k']
    for k, lb in enumerate(labels):
        ctl.append(text(f'eqLabel{k + 1}', 60 + k * 31 - 10, 196, 34, 14, None, lb, -10,
                        'Text2', align='taCenter'))
    ctl += [
        text('eqBalanceLabel', 16, 222, 60, 16, None, 'Balance', -11, 'Text2'),
        control('Slider', 'eqBalance', place(80, 223, 160, 14), P('Skin', 'Bal.Track'),
                P('SkinThumb', 'Vol.Thumb'), binds(link('prvBalance', 'Action', 'Action'))),
        button('eqReset', 'Btn.Reset', 250, 218, 24, 24, ('acMainDSPManagerEQ', 'Action')),
    ]
    root = container('eqRoot', 'laClient', f'{EW},{EH}', texture='Window.Frame', controls=ctl)
    write('EqualizerFrame', layout(root))


# ---------------------------------------------------------------- weitere Formulare (§5.5)
def info_form():
    W2, H2 = 420, 200
    info = lambda n, y, tpl, size, cid, bold=False: text(  # noqa: E731
        n, 160, y, W2 - 172, 18, ('prvPlayingFileInfo', 'FileInfo'), tpl, size, cid, bold,
        '1,1,1,0', 12)
    ctl = [
        control('CoverArtDisplay', 'ibCover', place(12, 40, 136, 136), P('Skin', 'Cover.Placeholder'),
                P('ContentOffsets', '1,1,1,1'),
                binds(link('prvPlayingFileInfo', 'CoverArt', 'DisplayValue'))),
        text('ibCaption', 12, 10, 200, 18, None, 'Info', -12, 'Text2', True),
        button('ibClose', 'Btn.CloseS', 0, 8, 20, 20, ('InfoBoxWindow', 'Visible'),
               anchors='0,1,1,0', right=8),
        info('ibTitle', 40, F_TITLE, -14, 'Text', True),
        info('ibLine2', 64, nth(0, INFO), -12, 'Text'),
        info('ibLine3', 84, nth(1, INFO), -12, 'Text2'),
        info('ibLine4', 104, nth(2, INFO), -11, 'Text2'),
        info('ibLine5', 122, nth(3, INFO), -11, 'Text2'),
        control('Rating', 'ibRating', place(160, 144, 70, 14), P('Skin', 'Rate.Star'),
                binds(link('prvPlayingFileInfo', 'Mark', 'DisplayValue'),
                      link('prvPlayingFileInfo', 'MarkAvailable', 'Visibility'))),
        button('ibEdit', 'Btn.Info', 160, 166, 24, 24, ('acPlayableFileShowQTE', 'Action')),
        button('ibCopyInfo', 'Btn.Copy', 188, 166, 24, 24,
               ('acPlayableFileCopyInfoToClipboard', 'Action')),
        button('ibCopyFile', 'Btn.File', 216, 166, 24, 24,
               ('acPlayableFileCopyFileToClipboard', 'Action')),
        button('ibFolder', 'Btn.Folder', 244, 166, 24, 24, ('acPlayableFileFolder', 'Action')),
    ]
    write('InfoBoxWindow', layout(container('ibRoot', 'laClient', f'{W2},{H2}',
                                            texture='Window.Frame', controls=ctl)))


def qfi_form():
    W2, H2 = 360, 112
    t = lambda n, y, tpl, size, cid, bold=False: text(  # noqa: E731
        n, 104, y, W2 - 140, 18, ('prvQFI', 'FileInfo'), tpl, size, cid, bold, '1,1,1,0', 36)
    ctl = [
        control('CoverArtDisplay', 'qfiCover', place(8, 8, 88, 88), P('Skin', 'Cover.Small'),
                P('ContentOffsets', '1,1,1,1'), binds(link('prvQFI', 'CoverArt', 'DisplayValue'))),
        t('qfiTitle', 8, F_TITLE, -13, 'Text', True),
        t('qfiLine2', 28, nth(0, INFO), -12, 'Text'),
        t('qfiLine3', 46, nth(1, INFO), -11, 'Text2'),
        t('qfiLine4', 64, nth(3, INFO), -11, 'Text2'),
        control('Rating', 'qfiRating', place(104, 88, 70, 14), P('Skin', 'Rate.Star'),
                binds(link('prvQFI', 'Mark', 'DisplayValue'),
                      link('prvQFI', 'MarkAvailable', 'Visibility'))),
        button('qfiClose', 'Btn.CloseS', 0, 8, 20, 20, ('prvQFI', 'ActionClose'),
               anchors='0,1,1,0', right=8),
        button('qfiEdit', 'Btn.Info', 0, 32, 24, 24, ('prvQFI', 'ActionEditInfo'),
               anchors='0,1,1,0', right=6),
        button('qfiCopy', 'Btn.Copy', 0, 58, 24, 24, ('prvQFI', 'ActionCopyInfo'),
               anchors='0,1,1,0', right=6),
        button('qfiCopyFile', 'Btn.File', 0, 84, 24, 24, ('prvQFI', 'ActionCopyFile'),
               anchors='0,1,1,0', right=6),
    ]
    write('QFI', layout(container('qfiRoot', 'laClient', f'{W2},{H2}', texture='Window.Frame',
                                  controls=ctl)))


def tray_form():
    W2, H2 = 320, 96
    bx = centered(5, 28, 4, W2)
    acts = [('trPrev', 'Btn.Prev', 'acPlayerPrevTrack', None),
            ('trStop', 'Btn.Stop', 'acPlayerStop', None),
            ('trPlay', 'Tgl.PlayPause', 'acPlayerPlayPause', 'acPlayerPlayPause'),
            ('trNext', 'Btn.Next', 'acPlayerNextTrack', None),
            ('trShuffle', 'Tgl.Shuffle', 'acPlayerShuffle', 'acPlayerShuffle')]
    ctl = [
        control('CoverArtDisplay', 'trCover', place(8, 8, 48, 48), P('Skin', 'Cover.Tiny'),
                P('ContentOffsets', '1,1,1,1'),
                binds(link('prvPlayingFileInfo', 'CoverArt', 'DisplayValue'))),
        text('trTitle', 64, 8, W2 - 140, 18, ('prvPlayingFileInfo', 'FileInfo'), F_TITLE, -13,
             'Text', True),
        text('trArtist', 64, 28, W2 - 140, 16, ('prvPlayingFileInfo', 'FileInfo'), nth(0, INFO),
             -11, 'Text2'),
        text('trTime', 64, 44, 120, 14, ('prvPlayerState', 'TrackPosition'), '%time(HMS;:;Z)',
             -11, 'Text2'),
        control('jam.LevelMeter', 'trLevel', place(0, 12, 56, 10, '0,1,1,0', 8),
                P('Orientation', 'Horizontal'), P('Channels', 'Stereo'), P('Segments', '16'),
                P('SegmentGap', '1'), color('ColorLow', 'Accent2'), color('ColorMid', 'Accent1'),
                color('ColorHigh', 'High'), color('ColorBackground', 'Surface'),
                color('PeakColor', 'Text')),
        button('trRestore', 'Btn.RestoreS', 0, 30, 20, 20, ('TrayControl', 'RestoreFromTray'),
               anchors='0,1,1,0', right=56),
        button('trPin', 'Tgl.Pin', 0, 30, 20, 20, ('TrayControl', 'Pin'), anchors='0,1,1,0',
               right=32, toggle=('TrayControl', 'Pin')),
        button('trTop', 'Tgl.Top', 0, 30, 20, 20, ('TrayControl', 'StayOnTop'),
               anchors='0,1,1,0', right=8, toggle=('TrayControl', 'StayOnTop')),
        control('Slider', 'trVolume', place(0, 70, 64, 14, '0,1,1,0', 8), P('Skin', 'Vol.Track'),
                P('SkinThumb', 'Vol.Thumb'), binds(link('prvVolume', 'Action', 'Action'))),
    ]
    for (n, img, act, tog), x in zip(acts, bx):
        ctl.append(button(n, img, x - 60, 64, 28, 28, (act, 'Action'),
                          toggle=(tog, 'State') if tog else None))
    write('TrayControl', layout(container('trRoot', 'laClient', f'{W2},{H2}',
                                          texture='Window.Frame', controls=ctl)))


# ---------------------------------------------------------------- Schema
def resource(cid, value):
    return E('item', {}, [P('ID', f'Skin.Color.{cid}'), P('ResourceClassName', 'TACLResourceColor'),
                          P('Resource', None, P('Value', f'${{{cid}}}'))])


def schema():
    def mfont(name, cid):
        return P(name, None, P('Name', FONT), P('Height', '-12'), P('ColorID', f'Skin.Color.{cid}'))
    menu = E('menu', {}, [
        mfont('Font', 'Text'), mfont('FontDisabled', 'Disabled'), mfont('FontSelected', 'Text'),
        color('ColorBorder1', 'Line'), color('ColorBorder2', 'Surface'),
        P('Texture', 'Menu.Item'), P('TextureGutter', 'Menu.Gutter'),
        P('TextureSeparator', 'Menu.Separator'), P('Glyphs', 'MenuImages'),
    ])
    res = E('resources', {}, [resource(c, v) for c, v in COLORS])
    # Antwort 532: Nebenfenster beim ersten Laden verborgen, im Menü geführt, am Hauptfenster
    def form(name, display=None):
        if display is None:
            return E('form', {'name': name})
        return E('form', {'name': name, 'master': 'AIMPMainForm'}, [E('properties', {}, [
            P('InitialVisible', 'False'), P('RegisterInMenu', 'True'),
            P('DisplayName', display)])])
    # BUG-125 (Antwort 560): Startsichtbarkeit nach `InitialVisible` – der kompakte
    # Grundzustand (theme-jamdark.md §5) braucht sie an der eingebetteten Playlist
    playlist = E('form', {'name': 'PlaylistFrame'}, [E('properties', {}, [
        P('InitialVisible', 'False')])])
    forms = E('forms', {}, [
        form('AIMPMainForm'), playlist, form('EqualizerFrame', 'Equalizer'),
        form('MusicLibraryFrame', 'Music Library'), form('InfoBoxWindow', 'Information Box'),
        form('QFI'), form('TrayControl')])
    # W-8: Blinken der Aufnahmeanzeige – Zeitgeber (1000 ms, nur während der Aufnahme) schaltet
    # einen Zähler mit zwei Stellungen weiter
    def provider(name, cls, *props):
        return E('provider', {'name': name, 'class': cls}, [E('properties', {}, list(props))])
    providers = E('providers', {}, [
        provider('RecBlink', 'LogicalOperatorCounter', P('Module', '2')),
        provider('RecBlinkTimer', 'LogicalOperatorTimer', P('Interval', '1000'),
                 binds(link('acPlayerRadioCapture', 'State', 'Accessibility'),
                       link('RecBlink', 'Position', 'Action'))),
    ])
    root = E('skin', {}, [E('properties', {}, [res, menu]), providers, forms])
    write('Schema', root)


# ---------------------------------------------------------------- Formen (SVG)
def svg(name, w, h, body):
    open(f'{D}/shapes/{name}.svg', 'w').write(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
        f'viewBox="0 0 {w} {h}">{body}</svg>\n')


def shapes():
    # Fensterrahmen: Grund mit 1-px-Linie (9-Teilung, Ränder 3)
    svg('window', 16, 16, '<rect x="0" y="0" width="16" height="16" fill="${Window}"/>'
        '<rect x="0.5" y="0.5" width="15" height="15" fill="none" stroke="${Line}"/>')
    # Bahn (Einzelbild 0 Bahn, 1 Fortschritt) waagerecht 40×14 bzw. senkrecht 14×40
    svg('track-h', 40, 14, '<rect x="1" y="5" width="38" height="4" rx="2" fill="{fg}"/>')
    svg('track-v', 14, 40, '<rect x="5" y="1" width="4" height="38" rx="2" fill="{fg}"/>')
    svg('thumb-12', 12, 12, '<circle cx="6" cy="6" r="5" fill="{fg}"/>')
    svg('thumb-10', 10, 10, '<circle cx="5" cy="5" r="4" fill="{fg}"/>')
    svg('thumb-eq', 14, 8, '<rect x="0.5" y="0.5" width="13" height="7" rx="3.5" fill="{fg}"/>')
    svg('tab', 40, 26, '<rect x="0" y="0" width="40" height="26" rx="5" fill="{bg}"/>'
        '<rect x="8" y="23" width="24" height="2" rx="1" fill="{fg}"/>')
    svg('edit', 40, 24, '<rect x="0.5" y="0.5" width="39" height="23" rx="5" fill="${Surface}" '
        'stroke="{fg}"/>')
    svg('field', 40, 24, '<rect x="0.5" y="0.5" width="39" height="23" rx="5" fill="{bg}" '
        'stroke="${Line}"/><path d="M28 10 L31 13 L34 10" fill="none" stroke="{fg}" '
        'stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>')
    svg('scroll-thumb', 8, 24, '<rect x="1.5" y="0.5" width="5" height="23" rx="2.5" fill="{fg}"/>')
    svg('ml-index', 40, 30, '<rect width="40" height="30" fill="${Window}"/>'
        '<rect x="0" y="29" width="40" height="1" fill="${Line}"/>')
    svg('ml-cell', 40, 20, '<rect x="0.5" y="0.5" width="39" height="19" rx="4" fill="{bg}"/>')
    svg('ml-header', 40, 24, '<rect width="40" height="24" fill="${Window}"/>'
        '<rect x="0" y="23" width="40" height="1" fill="${Line}"/>'
        '<rect x="39" y="5" width="1" height="14" fill="${Line}"/>')
    svg('ml-filter', 10, 10, '<path d="M2 3 H8 L5.8 5.8 V8 L4.2 7.2 V5.8 Z" fill="none" '
        'stroke="{fg}" stroke-width="1" stroke-linejoin="round"/>')
    # BUG-097 (§5.7 v0.4): Spur im Fenstergrund, abgesetzt von der Listenfläche
    svg('scroll-track', 24, 8, '<rect width="24" height="8" fill="${Window}"/>')
    svg('scroll-track-v', 8, 24, '<rect width="8" height="24" fill="${Window}"/>')
    svg('scroll-thumb-h', 24, 8, '<rect x="0.5" y="1.5" width="23" height="5" rx="2.5" fill="{fg}"/>')
    svg('splitter', 4, 16, '<rect x="1.5" y="0" width="1" height="16" fill="${Line}"/>')
    svg('eq-curve', 40, 24, '<rect x="0.5" y="0.5" width="39" height="23" rx="4" fill="${Surface}" '
        'stroke="${Line}"/>')
    for n, s in [('cover', 128), ('cover-small', 88), ('cover-tiny', 48)]:
        k = s / 128
        svg(n, s, s, f'<rect x="0.5" y="0.5" width="{s - 1}" height="{s - 1}" rx="{6 * k}" '
            f'fill="${{Surface}}" stroke="${{Line}}"/><g transform="translate({s / 2 - 20 * k} '
            f'{s / 2 - 20 * k}) scale({2 * k})" fill="none" stroke="${{Disabled}}" stroke-width="1.5" '
            'stroke-linecap="round" stroke-linejoin="round"><path d="M8 14 V5 L15 3.5 V12.5"/>'
            '<circle cx="6.5" cy="14" r="1.6"/><circle cx="13.5" cy="12.5" r="1.6"/></g>')
        svg(f'{n}-frame', s, s, f'<rect x="0.5" y="0.5" width="{s - 1}" height="{s - 1}" '
            f'rx="{6 * k}" fill="none" stroke="${{Line}}"/>')
    svg('menu-item', 40, 22, '<rect x="0" y="0" width="40" height="22" fill="${Surface}"/>'
        '<rect x="2" y="1" width="36" height="20" rx="4" fill="{bg}"/>')
    svg('gutter', 26, 22, '<rect width="26" height="22" fill="{bg}"/>')
    svg('gutter-check', 26, 22, '<rect width="26" height="22" fill="{bg}"/><path d="M8 11.5 '
        'L11.5 15 L18 8" fill="none" stroke="{fg}" stroke-width="1.5" stroke-linecap="round" '
        'stroke-linejoin="round"/>')
    svg('gutter-radio', 26, 22, '<rect width="26" height="22" fill="{bg}"/>'
        '<circle cx="13" cy="11" r="3" fill="{fg}"/>')
    svg('menu-sep', 40, 7, '<rect width="40" height="7" fill="${Surface}"/>'
        '<rect x="4" y="3" width="32" height="1" fill="${Line}"/>')
    # Vorschau 120×90: stilisiertes Hauptfenster, ohne Logo
    svg_prev = ('<rect width="120" height="90" fill="${Window}"/>'
                '<rect x="0.5" y="0.5" width="119" height="89" fill="none" stroke="${Line}"/>'
                '<rect x="8" y="12" width="34" height="34" rx="2" fill="${Surface}" stroke="${Line}"/>'
                '<rect x="48" y="14" width="44" height="5" rx="2" fill="${Text}"/>'
                '<rect x="48" y="24" width="32" height="4" rx="2" fill="${Text2}"/>'
                '<rect x="48" y="32" width="38" height="4" rx="2" fill="${Text2}"/>'
                + ''.join(f'<rect x="{100 + c * 4}" y="{14 + i * 4}" width="3" height="3" '
                          f'fill="{"${High}" if i < 1 else ("${Accent1}" if i < 3 else "${Accent2}")}"/>'
                          for c in range(2) for i in range(1 if c == 0 else 2, 8))
                + '<rect x="8" y="54" width="104" height="3" rx="1.5" fill="${Line}"/>'
                '<rect x="8" y="54" width="40" height="3" rx="1.5" fill="${Accent1}"/>'
                '<circle cx="48" cy="55.5" r="3" fill="${Text}"/>'
                '<path d="M56 64 L64 69 L56 74 Z" fill="none" stroke="${Text}" stroke-width="1.5" '
                'stroke-linejoin="round"/>'
                '<rect x="8" y="80" width="30" height="3" rx="1.5" fill="${Accent2}"/>')
    open(f'{D}/preview.svg', 'w').write(
        '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="90" viewBox="0 0 120 90">'
        + svg_prev + '</svg>\n')


# ---------------------------------------------------------------- theme.xml
BTN4 = 'fg="Text2,Text,Accent1,Disabled" bg="none,Hover,Hover,none"'
TGL8 = ('fg="Text2,Text,Accent1,Disabled,Accent2,Accent2,Accent1,Disabled" '
        'bg="none,Hover,Hover,none,none,Hover,Hover,none"')
GLYPHS = {4: 'play', 17: 'add', 3: 'info', 5: 'folder', 50: 'star', 7: 'send', 18: 'remove',
          15: 'remove', 2: 'clock', 28: 'tools', 8: 'gear', 46: 'plug', 39: 'brush', 36: 'keys'}


def theme_xml():
    img = []

    def add(name, svgs, size, attrs='', margins=None, orient=None, stretch=None):
        a = f'  <image name="{name}" svg="{svgs}" size="{size}" {attrs}'
        if margins:
            a += f' margins="{margins}"'
        if orient:
            a += f' orientation="{orient}"'
        if stretch:
            a += f' stretch="{stretch}"'
        img.append(a.rstrip() + '/>')
    for n in ['Prev', 'Stop', 'Next']:
        add(f'Btn.{n}', f'icons/{n.lower()}-l.svg', '32,32', BTN4)
    for n in ['Plus', 'Add', 'Remove', 'Sort', 'More', 'Info', 'Copy',
              'File', 'Folder', 'Reset']:
        add(f'Btn.{n}', f'icons/{n.lower()}.svg', '24,24', BTN4)
    for n in ['Menu', 'Minimize', 'Maximize', 'Close', 'Restore']:
        add(f'Btn.{n}S', f'icons/{n.lower()}-s.svg', '20,20', BTN4)
    for n, files in [('PlayPause', 'play.svg,icons/pause.svg'), ('Mute', 'speaker.svg,icons/mute.svg'),
                     ('Equalizer', 'equalizer.svg'), ('Shuffle', 'shuffle.svg'),
                     ('Repeat', 'repeat.svg'), ('Library', 'library.svg'),
                     ('Playlist', 'playlist.svg'), ('Power', 'power.svg'), ('Pin', 'pin.svg'),
                     ('Top', 'top.svg')]:
        if n == 'PlayPause':
            add('Tgl.PlayPause', 'icons/play-l.svg,icons/pause-l.svg', '32,32',
                'fg="Text,Text,Accent1,Disabled,Text,Text,Accent1,Disabled" '
                'bg="none,Hover,Hover,none,none,Hover,Hover,none"')
            continue
        if n == 'Mute':
            add('Tgl.Mute', 'icons/speaker.svg,icons/mute.svg', '24,24',
                'fg="Text2,Text,Accent1,Disabled,Accent1,Accent1L,Accent1,Disabled" '
                'bg="none,Hover,Hover,none,none,Hover,Hover,none"')
            continue
        if n in ('Pin', 'Top'):
            add(f'Tgl.{n}', f'icons/{n.lower()}-s.svg', '20,20', TGL8)
        else:
            add(f'Tgl.{n}', f'icons/{files}', '24,24', TGL8)
    # Knöpfe 32×32 des Transports: eigenes Raster (Symbol 20 mittig)
    add('Seek.Track', 'shapes/track-h.svg', '40,14', 'fg="Line,Accent1"', '4,0,4,0', 'vertical')
    add('Vol.Track', 'shapes/track-h.svg', '40,14', 'fg="Line,Accent1"', '4,0,4,0', 'vertical')
    add('Bal.Track', 'shapes/track-h.svg', '40,14', 'fg="Line,Accent1"', '4,0,4,0', 'vertical')
    add('Eq.Track', 'shapes/track-v.svg', '14,40', 'fg="Line,Accent1"', '0,4,0,4')
    add('Seek.Thumb', 'shapes/thumb-12.svg', '12,12', 'fg="Text"')
    add('Vol.Thumb', 'shapes/thumb-10.svg', '10,10', 'fg="Text"')
    add('Eq.Thumb', 'shapes/thumb-eq.svg', '14,8', 'fg="Text"')
    add('Eq.Curve', 'shapes/eq-curve.svg', '40,24', '', '5,5,5,5')
    add('Window.Frame', 'shapes/window.svg', '16,16', '', '3,3,3,3')
    add('Tab', 'shapes/tab.svg', '40,26', 'fg="none,Accent1,none,Accent1" '
        'bg="none,Surface,Hover,Surface"', '8,4,8,4')
    add('Edit', 'shapes/edit.svg', '40,24', 'fg="Line"', '6,6,6,6')
    add('Field', 'shapes/field.svg', '40,24', BTN4, '6,6,20,6')
    # BUG-097: Schieber in „Text zweitrangig“ – auf Spur und Liste deutlich sichtbar
    add('Scroll.Thumb', 'shapes/scroll-thumb.svg', '8,24', 'fg="Text2"', '0,5,0,5')
    add('Splitter', 'shapes/splitter.svg', '4,16', '', '0,2,0,2')
    add('ML.Index', 'shapes/ml-index.svg', '40,30', '', '4,4,4,4')
    add('ML.IndexCell', 'shapes/ml-cell.svg', '40,20', 'bg="none,Hover,Accent1,Accent1L"',
        '6,6,6,6')
    # W-4/W-5 (0.14.2): Spaltenköpfe 10 px höher (Inhaltsabstand oben und unten 5), Text 8 px vom Rand
    add('ML.ColumnHeader', 'shapes/ml-header.svg', '40,24', 'content="8,5,8,5"', '6,6,6,6')
    # N6: Einzelbild 1 = wirksamer Filter (Akzentfarbe, skin-library.md §3a)
    add('ML.Filter', 'shapes/ml-filter.svg', '10,10', 'fg="Disabled,Accent1"')
    add('Scroll.Track', 'shapes/scroll-track.svg', '24,8', '', '2,0,2,0')
    add('Scroll.TrackV', 'shapes/scroll-track-v.svg', '8,24', '', '0,2,0,2')
    add('Scroll.ThumbH', 'shapes/scroll-thumb-h.svg', '24,8', 'fg="Text2"', '5,0,5,0')
    for n, f, s in [('Cover.Placeholder', 'cover', 128), ('Cover.Small', 'cover-small', 88),
                    ('Cover.Tiny', 'cover-tiny', 48)]:
        add(n, f'shapes/{f}.svg,icons/empty.svg,shapes/{f}-frame.svg', f'{s},{s}',
            'fg="Text,Text,Text"')
    add('Rate.Star', 'icons/rate-star.svg', '14,14', 'fg="none,Accent1,none,Text" '
        'bg="Disabled,Accent1,Text2,Text"')
    add('PL.Mark', 'icons/rate-star.svg', '12,12', 'fg="none,Accent1" bg="Disabled,Accent1"')
    add('PL.Switch', 'icons/switch-off.svg,icons/switch-on.svg', '12,12', 'fg="Disabled,Text2"')
    add('PL.Expand', 'icons/chevron-right.svg,icons/chevron-down.svg', '12,12',
        'fg="Text2,Text2"')
    add('Menu.Item', 'shapes/menu-item.svg', '40,22', 'bg="none,Hover"', '4,4,4,4')
    add('Menu.Gutter', ','.join(f'shapes/{g}.svg' for g in
                                ['gutter', 'gutter', 'gutter-check', 'gutter-check',
                                 'gutter-radio', 'gutter-radio']), '26,22',
        'fg="Accent1,Accent1,Accent1,Accent1,Accent1,Accent1" '
        'bg="Surface,Hover,Surface,Hover,Surface,Hover"')
    add('Menu.Separator', 'shapes/menu-sep.svg', '40,7', '', '6,0,6,0')
    glyphs = ','.join(f'icons/glyph-{GLYPHS[k]}.svg' if k in GLYPHS else 'icons/empty.svg'
                      for k in range(57))
    add('MenuImages', glyphs, '16,16', 'fg="Text2"')

    t = f'''<?xml version="1.0" encoding="utf-8"?>
<!-- JAM Dark: mitgelieferter Standard-Skin (docs/spec/theme-jamdark.md). Eigene Arbeit,
     GPL-3.0-or-later; eingebettete Schrift Noto Sans unter OFL-1.1 (fonts/OFL.txt).
     Bauen: make themes (jam-theme build themes/jamdark target/themes). -->
<theme name="JAM Dark" author="JAM|Player-Projekt" version="1.0" license="GPL-3.0-or-later"
       file="JAMDark.jamps" extensions="jam.LevelMeter" dpi="96,120,144,192">
  <description>Dunkler, ruhiger Standard-Skin von JAM|Player.
    Kompaktes Hauptfenster mit Titelinformation und Pegelanzeige, andockbare Playlist.</description>
  <colors>
{chr(10).join(f'    <color id="{c}" value="{v}"/>' for c, v in COLORS)}
  </colors>
  <preview svg="preview.svg"/>
{chr(10).join(f'  <layout name="{n}" file="{n}.xml"/>' for n in
              ['Schema', 'AIMPMainForm', 'PlaylistFrame', 'MusicLibraryFrame', 'EqualizerFrame',
               'InfoBoxWindow', 'QFI', 'TrayControl'])}
  <font name="NotoSans-Regular" file="fonts/NotoSans-Regular.ttf"/>
  <font name="NotoSans-Bold" file="fonts/NotoSans-Bold.ttf"/>
{chr(10).join(img)}
</theme>
'''
    open(f'{D}/theme.xml', 'w').write(t)


main_form()
playlist_form()
ml_form()
eq_form()
info_form()
qfi_form()
tray_form()
schema()
shapes()
theme_xml()
