# Anhang: Objektkatalog Stufe 1 (AIMP2-Generation)

Automatisch erzeugt aus den ACS5-Dateien, die AIMP 5.40 aus 12 Skins der Stufe 1 erzeugt hat (5 ACS2,
7 ACS3 Variante A; siehe `skin-legacy-aimp2.md`, Quellen). Die Dateien wurden nur als Daten ausgewertet.
Nicht enthalten sind die Bereiche, die AIMP selbst ergänzt (`LyricsFrame`, `MusicLibraryFrame`,
Steuerelemente `clf*`; `skin-migration.md` §6).

Schlüssel: Objektname ohne Beachtung der Groß-/Kleinschreibung. Eine Ziffernfolge am Ende ist durch `#` ersetzt.
Spalte „n“ zählt die Vorkommen. Eigenschaften erscheinen nur, wenn sie in mindestens der Hälfte der Vorkommen
denselben Wert haben; der Anteil steht dabei. Abweichende Klassen oder Verknüpfungen stehen mit Anzahl darunter.

## `AddBtn`
- n = 11 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmAdd"

## `AIMPEQDisplay`
- n = 6 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `EqualizerDisplay`
- Bindings: `<link Source="prvEqualizer" SourcePin="Curve" TargetPin="Action"/>`

## `AIMPOptions`
- n = 7 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acOptions"/>`
- `FramesPerState`: value="4"

## `AIMPSlider#`
- n = 144 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band1" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band10" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band11" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band12" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band13" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band14" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band15" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band16" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band17" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band18" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band2" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band3" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band4" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band5" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band6" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band7" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band8" TargetPin="Action"/>`
- Bindings (8): `<link Source="prvEqualizer" SourcePin="Band9" TargetPin="Action"/>`
- `Orientation`: value="oVertical"
- `ProgressFillingMode`: value="pfmOverlay" (90/144)

## `AnalogEQ_DSP`
- n = 2 (ACS2); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="EqualizerFrame" SourcePin="Visible" TargetPin="Action"/>`
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmEqualizer"

## `Animator#`
- n = 10 (ACS3 A); Dokument: AIMPMainForm, TrayControl, EqualizerFrame, QFI, TrayControlFlow
- Klasse: `Animator`
- Bindings: (keine Verknüpfung)
- `PopupMenu`: value="pmDisplay"

## `balance`
- n = 4 (ACS2); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvBalance" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `SkinThumb`: value="balance_thumb" (2/4)

## `balanceSlider`
- n = 4 (ACS2, ACS3 A); Dokument: AIMPMainForm, EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvBalance" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `SkinThumb`: value="balanceSlider_thumb" (2/4)

## `Bookmarks`
- n = 7 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="prvBookmarks"/>`
- `FramesPerState`: value="4"

## `BookmarksClone#`
- n = 1 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="prvBookmarks"/>`
- `FramesPerState`: value="4"

## `BRINFO`
- n = 4 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="BitRate" TargetPin="DisplayValue"/>`
- `Digits`: value="3" (3/4)

## `btnABRepeat`
- n = 2 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayerRepeatPartAB"/>`
- `FramesPerState`: value="4"

## `btnPlaylistsListMenu`
- n = 7 (ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmPlaylistList"

## `CapRadio`
- n = 6 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerRadioCapture"/>`
- `FramesPerState`: value="3"

## `CapRadioClone#`
- n = 2 (ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerRadioCapture"/>`
- `FramesPerState`: value="3"

## `Chorus`
- n = 1 (ACS2); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvChorus" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `SkinThumb`: value="Chorus_thumb"

## `CloseBtn`
- n = 12 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acMainExit"/>`
- `FramesPerState`: value="4"

## `CloseBtnClone#`
- n = 7 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acMainExit"/>`
- `FramesPerState`: value="4"

## `CountLabel`
- n = 8 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `TextDisplay`
- Bindings: `<link Source="Playlist" SourcePin="Count" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (7/8)

## `CoverArt#`
- n = 5 (ACS3 A); Dokument: AIMPMainForm, TrayControl, QFI
- Klasse: `CoverArtDisplay`
- Bindings (4): `<link Source="prvPlayingFileInfo" SourcePin="CoverArt" TargetPin="DisplayValue"/>`
- Bindings (1): `<link Source="prvQFI" SourcePin="CoverArt" TargetPin="DisplayValue"/>`
- `BorderColor`: value="0" (4/5)
- `ContentOffsets`: value="0,0,0,0" (4/5)

## `CoverArtClone#`
- n = 3 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `CoverArtDisplay`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="CoverArt" TargetPin="DisplayValue"/>`
- `BorderColor`: value="0" (2/3)
- `ContentOffsets`: value="0,0,0,0"

## `DelBtn`
- n = 11 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmDelete"

## `DSPBox`
- n = 7 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `TextDisplay`
- Bindings: `<link Source="DSPPluginInfo" SourcePin="Info" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify"

## `DspCfg`
- n = 7 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `Button`
- Bindings: `<link Source="DSPPluginInfo" SourcePin="Action" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `Echo`
- n = 5 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvEcho" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `SkinThumb`: value="Echo_thumb"

## `EQBtn`
- n = 8 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="EqualizerFrame" SourcePin="Visible" TargetPin="Action"/>`
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmEqualizer"

## `EQSwitch`
- n = 8 (ACS2, ACS3 A); Dokument: EqualizerFrame, AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acEqualizerSwitch"/>`
- `FramesPerState`: value="3"

## `EQSwitchClone#`
- n = 2 (ACS3 A); Dokument: EqualizerFrame
- Klasse: `Switch`
- Bindings: `<link Source="acEqualizerSwitch"/>`
- `FramesPerState`: value="3"

## `EQSwitchClone1Clone#`
- n = 1 (ACS3 A); Dokument: EqualizerFrame
- Klasse: `Switch`
- Bindings: `<link Source="acEqualizerSwitch"/>`
- `FramesPerState`: value="3"

## `FILECOPY`
- n = 2 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayableFileCopyFileToClipboard"/>`
- `FramesPerState`: value="4"

## `FileInfo`
- n = 3 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayableFileShowFileInfo"/>`
- `FramesPerState`: value="4"

## `FileInfoClone#`
- n = 2 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acPlayableFileShowFileInfo"/>`
- `FramesPerState`: value="4"

## `FindBtn`
- n = 7 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acSearchAdvanced"/>`
- `FramesPerState`: value="4"

## `FindBtnClone#`
- n = 1 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acSearchAdvanced"/>`
- `FramesPerState`: value="4"

## `Flanger`
- n = 2 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvFlanger" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `Segmentation`: value="0" (1/2)
- `SkinThumb`: value="Flanger_thumb"

## `HideBtn`
- n = 8 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `Button`
- Bindings: `<link Source="EqualizerFrame" SourcePin="Visible" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `Infobar`
- n = 11 (ACS2, ACS3 A); Dokument: AIMPMainForm, EqualizerFrame
- Klasse: `RunningLine`
- Bindings: (keine Verknüpfung)

## `LengthLabel`
- n = 8 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `TextDisplay`
- Bindings: `<link Source="Playlist" SourcePin="Duration" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (7/8)

## `LevelGauge#`
- n = 66 (ACS3 A); Dokument: PlaylistFrame, AIMPMainForm, DropWheel, TrayControl, QFI, EqualizerFrame
- Klasse: `Gauge`
- Bindings (49): `<link Source="prvVisual" SourcePin="LevelL" TargetPin="DisplayValue"/>`
- Bindings (17): `<link Source="prvVisual" SourcePin="LevelR" TargetPin="DisplayValue"/>`
- `Kind`: value="3"
- `PopupMenu`: value="pmDisplay"
- `ReactionSpeedLevelDown`: value="10" (64/66)
- `ReactionSpeedLevelUp`: value="10" (64/66)

## `LiB`
- n = 9 (ACS2, ACS3 A); Dokument: EqualizerFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmEqualizer"

## `MenuBtn`
- n = 12 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmMainMenu"

## `MenuBtnClone#`
- n = 1 (ACS3 A); Dokument: TrayControlFlow
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmMainMenu"

## `MiscBtn`
- n = 11 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmMisc"

## `MultiDisplay`
- n = 7 (ACS2, ACS3 A); Dokument: AIMPMainForm, EqualizerFrame
- Klasse: `VisualDisplay`
- Bindings: `<link Source="prvVisual" SourcePin="DisplayValue" TargetPin="DisplayValue"/>`
- `PopupMenu`: value="pmDisplay"

## `MuteBtn`
- n = 10 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerVolumeMute"/>`
- `FramesPerState`: value="3"

## `MuteBtnClone#`
- n = 3 (ACS3 A); Dokument: TrayControl
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerVolumeMute"/>`
- `FramesPerState`: value="3"

## `NextBtn`
- n = 12 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayerNextTrack"/>`
- `FramesPerState`: value="4"

## `NextBtnClone#`
- n = 2 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acPlayerNextTrack"/>`
- `FramesPerState`: value="4"

## `NextPLS`
- n = 4 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlaylistNext"/>`
- `FramesPerState`: value="4"

## `OpenBtn`
- n = 7 (ACS2, ACS3 A); Dokument: AIMPMainForm, PlaylistFrame
- Klasse: `Button`
- Bindings: `<link Source="acMainOpenFiles"/>`
- `FramesPerState`: value="4"

## `PauseBtn`
- n = 8 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPause"/>`
- `FramesPerState`: value="4"

## `PauseBtnClone#`
- n = 3 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPause"/>`
- `FramesPerState`: value="4"

## `PitchSlider`
- n = 1 (ACS3 A); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvPitch" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `Segmentation`: value="0"
- `SkinThumb`: value="PitchSlider_thumb"

## `PlayBtn`
- n = 8 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPlay"/>`
- `FramesPerState`: value="4"

## `PlayBtnClone#`
- n = 3 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPlay"/>`
- `FramesPerState`: value="4"

## `PlayerMode`
- n = 3 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayerState" SourcePin="State" TargetPin="DisplayValue"/>`
- `Digits`: value="1"

## `PlaylistScrollBar`
- n = 12 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `ScrollBar`
- Bindings: `<link Source="Playlist" SourcePin="Viewport" TargetPin="Action"/>`
- `Orientation`: value="oVertical"
- `SkinButtonDown`: value="PlaylistScrollButtonDown"
- `SkinButtonUp`: value="PlaylistScrollButtonUp"
- `SkinThumb`: value="PlaylistScrollThumb"

## `PlayPauseBtn`
- n = 4 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPlayPause"/>`
- `FramesPerState`: value="4"

## `PlayPauseBtnClone#`
- n = 3 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPlayPause"/>`
- `FramesPerState`: value="4"

## `PlsBtn`
- n = 9 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="PlaylistFrame" SourcePin="Visible" TargetPin="Action"/>`
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmQuickOptions"

## `PLSBTNClone#`
- n = 1 (ACS2); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="PlaylistFrame" SourcePin="Visible" TargetPin="Action"/>`
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmQuickOptions"

## `PlsClose`
- n = 6 (ACS2, ACS3 A); Dokument: PlaylistFrame
- Klasse: `Button`
- Bindings: `<link Source="PlaylistFrame" SourcePin="Visible" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `PlsManBtn`
- n = 10 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmManagePlaylist"

## `PlsMenu`
- n = 4 (ACS2, ACS3 A); Dokument: PlaylistFrame
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmMainMenu"

## `PlsOpt`
- n = 7 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmQuickOptions"

## `PreAmp`
- n = 8 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvEqualizer" SourcePin="Preamp" TargetPin="Action"/>`
- `Orientation`: value="oVertical" (7/8)
- `ProgressFillingMode`: value="pfmOverlay" (5/8)
- `SkinThumb`: value="PreAmp_thumb" (6/8)

## `PrevBtn`
- n = 12 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPrevTrack"/>`
- `FramesPerState`: value="4"

## `PrevBtnClone#`
- n = 2 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPrevTrack"/>`
- `FramesPerState`: value="4"

## `PrevPLS`
- n = 4 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlaylistPrev"/>`
- `FramesPerState`: value="4"

## `QFIAlbum`
- n = 11 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (9/11)
- `Template`: value="%A"

## `QFIArtist`
- n = 12 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (10/12)
- `Template`: value="%R" (11/12)

## `QFIClose`
- n = 11 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `Button`
- Bindings: `<link Source="prvQFI" SourcePin="ActionClose" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `QFICopyFile`
- n = 8 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `Button`
- Bindings: `<link Source="prvQFI" SourcePin="ActionCopyFile" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `QFICopyFileInfo`
- n = 10 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `Button`
- Bindings: `<link Source="prvQFI" SourcePin="ActionCopyInfo" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `QFICover`
- n = 10 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `CoverArtDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="CoverArt" TargetPin="DisplayValue"/>`
- `ContentOffsets`: value="0,0,0,0" (6/10)

## `QFIDuration`
- n = 11 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (10/11)
- `Template`: value="%L" (10/11)

## `QFIEditTags`
- n = 9 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `Button`
- Bindings: `<link Source="prvQFI" SourcePin="ActionEditInfo" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `QFIFileInfo`
- n = 10 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (8/10)
- `Template`: value="%H, %B, %C, %S" (9/10)

## `QFIFileName`
- n = 10 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileName" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (8/10)

## `QFIGenre`
- n = 5 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (4/5)
- `Template`: value="%G"

## `QFIRating`
- n = 12 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `Rating`
- Bindings: `<link Source="prvQFI" SourcePin="Mark" TargetPin="DisplayValue"/>` · `<link Source="prvQFI" SourcePin="MarkAvailable" TargetPin="Visibility"/>`
- `IndentBetweenFrames`: value="0" (6/12)

## `QFITitle`
- n = 12 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (10/12)
- `Template`: value="%T" (11/12)

## `QFIYear`
- n = 10 (ACS2, ACS3 A); Dokument: QFI
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taRightJustify" (5/10)
- `Template`: value="%Y"

## `QuickSearchBtn`
- n = 6 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acSearchQuick"/>`
- `FramesPerState`: value="4"

## `Rating#`
- n = 1 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `Rating`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="Mark" TargetPin="DisplayValue"/>` · `<link Source="prvPlayingFileInfo" SourcePin="MarkAvailable" TargetPin="Visibility"/>`
- `IndentBetweenFrames`: value="0"

## `RatingClone#`
- n = 3 (ACS3 A); Dokument: AIMPMainForm, QFI
- Klasse: `Rating`
- Bindings (2): `<link Source="prvPlayingFileInfo" SourcePin="Mark" TargetPin="DisplayValue"/>` · `<link Source="prvPlayingFileInfo" SourcePin="MarkAvailable" TargetPin="Visibility"/>`
- Bindings (1): `<link Source="prvQFI" SourcePin="Mark" TargetPin="DisplayValue"/>` · `<link Source="prvQFI" SourcePin="MarkAvailable" TargetPin="Visibility"/>`
- `IndentBetweenFrames`: value="0"

## `Repeat_`
- n = 11 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerRepeat"/>`
- `FramesPerState`: value="3"

## `Repeat_Clone#`
- n = 5 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow, AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerRepeat"/>`
- `FramesPerState`: value="3"

## `Reverb`
- n = 4 (ACS2, ACS3 A); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvReverb" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `SkinThumb`: value="Reverb_thumb"

## `SeekBar`
- n = 12 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `SeekBar`
- Bindings: `<link Source="prvPlayerState" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `PopupMenu`: value="pmJump"
- `ProgressFillingMode`: value="pfmOverlay" (8/12)
- `Segmentation`: value="0" (7/12)
- `SkinThumb`: value="SeekBar_thumb" (9/12)

## `SeekBar#`
- n = 2 (ACS3 A); Dokument: TrayControl
- Klasse: `SeekBar`
- Bindings: `<link Source="prvPlayerState" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `PopupMenu`: value="pmJump"
- `ProgressFillingMode`: value="pfmReplace"
- `Segmentation`: value="0"
- `SkinThumb`: value="SeekBar1_thumb"

## `Shuffle`
- n = 11 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerShuffle"/>`
- `FramesPerState`: value="3"

## `ShuffleClone#`
- n = 5 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow, AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerShuffle"/>`
- `FramesPerState`: value="3"

## `SizeLabel`
- n = 8 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `TextDisplay`
- Bindings: `<link Source="Playlist" SourcePin="Size" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (7/8)

## `SleepBtn`
- n = 7 (ACS2, ACS3 A); Dokument: AIMPMainForm, EqualizerFrame
- Klasse: `Button`
- Bindings: `<link Source="acOptionShutdown"/>`
- `FramesPerState`: value="4"

## `SleepBTNClone#`
- n = 1 (ACS2); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acOptionShutdown"/>`
- `FramesPerState`: value="4"

## `SleepTime`
- n = 11 (ACS2, ACS3 A); Dokument: AIMPMainForm, EqualizerFrame
- Klasse: `TimeDisplay`
- Bindings: `<link Source="prvScheduler" SourcePin="Time" TargetPin="DisplayValue"/>` · `<link Source="prvScheduler" SourcePin="Flashing" TargetPin="Flashing"/>`
- `Digits`: value="8"

## `SortBtn`
- n = 11 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmSorting"

## `Source#`
- n = 2 (ACS3 A); Dokument: AIMPMainForm, TrayControl
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="Source" TargetPin="DisplayValue"/>`
- `Digits`: value="1"
- `IndentBetweenDigits`: value="0"

## `Spectrum`
- n = 6 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `SpectrumDisplay`
- Bindings: `<link Source="prvVisual" SourcePin="DisplayValue" TargetPin="DisplayValue"/>`
- `DisablePeaks`: value="0" (4/6)
- `Orientation`: value="asoTop"
- `PeakColumns`: value="SpectrumPeaks" (4/6)
- `PeakLimits`: value="SpectrumPeakLimits" (4/6)
- `Source`: value="ssCommon"

## `Spectrum#`
- n = 24 (ACS3 A); Dokument: AIMPMainForm, TrayControl, PlaylistFrame
- Klasse: `SpectrumDisplay`
- Bindings: `<link Source="prvVisual" SourcePin="DisplayValue" TargetPin="DisplayValue"/>`
- `Color`: value="-1"
- `ColumnsIndent`: value="0"
- `DisablePeaks`: value="1"
- `Orientation`: value="asoTop" (18/24)
- `PeakColor`: value="-256"
- `Source`: value="ssCommon" (18/24)

## `SpectrumClone#`
- n = 3 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `SpectrumDisplay`
- Bindings: `<link Source="prvVisual" SourcePin="DisplayValue" TargetPin="DisplayValue"/>`
- `ColumnsCount`: value="20"
- `ColumnsIndent`: value="1"
- `DisablePeaks`: value="0"
- `FlipVertically`: value="1" (2/3)
- `PeakColumns`: value="SpectrumClone1Peaks" (2/3)
- `PeakLimits`: value="SpectrumClone1PeakLimits" (2/3)
- `Source`: value="ssLeft" (2/3)

## `Speed`
- n = 2 (ACS2); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvSpeed" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `SkinThumb`: value="Speed_thumb"

## `SpeedSlider`
- n = 1 (ACS2); Dokument: AIMPMainForm
- Klasse: `Slider`
- Bindings: `<link Source="prvSpeed" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `SkinThumb`: value="SpeedSlider_thumb"

## `SRINFO`
- n = 4 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="SampleRate" TargetPin="DisplayValue"/>`
- `Digits`: value="2" (3/4)

## `Status#`
- n = 101 (ACS3 A); Dokument: AIMPMainForm, PlaylistFrame, DropWheel, TrayControl, QFI, EqualizerFrame
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayerState" SourcePin="State" TargetPin="DisplayValue"/>`
- `Digits`: value="1"
- `IndentBetweenDigits`: value="0" (97/101)

## `StatusClone#`
- n = 1 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayerState" SourcePin="State" TargetPin="DisplayValue"/>`
- `Digits`: value="1"
- `IndentBetweenDigits`: value="0"

## `StayOnTop`
- n = 12 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Switch`
- Bindings: `<link Source="acMainStayOnTop"/>`
- `FramesPerState`: value="3"

## `StopBtn`
- n = 10 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acPlayerStop"/>`
- `FramesPerState`: value="4"

## `StopBtnClone#`
- n = 2 (ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="acPlayerStop"/>`
- `FramesPerState`: value="4"

## `TagEditBtn`
- n = 1 (ACS2); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acUtilsTagEditor"/>`
- `FramesPerState`: value="4"

## `TCN`
- n = 10 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="PlaylistTabs" SourcePin="ScrollUp" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `TCP`
- n = 10 (ACS2, ACS3 A); Dokument: PlaylistFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="PlaylistTabs" SourcePin="ScrollDown" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `TempoSlider`
- n = 1 (ACS3 A); Dokument: EqualizerFrame
- Klasse: `Slider`
- Bindings: `<link Source="prvTempo" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay"
- `Segmentation`: value="0"
- `SkinThumb`: value="TempoSlider_thumb"

## `TextLabel#`
- n = 5 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `TextDisplay`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taLeftJustify" (4/5)
- `Font`: value="Segoe UI,14604240,21,0" (3/5)

## `TextLabelClone#`
- n = 11 (ACS3 A); Dokument: AIMPMainForm, TrayControl, EqualizerFrame, QFI
- Klasse: `TextDisplay`
- Bindings (10): `<link Source="prvPlayingFileInfo" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- Bindings (1): `<link Source="prvQFI" SourcePin="FileInfo" TargetPin="DisplayValue"/>`
- `Alignment`: value="taCenter" (7/11)
- `Font`: value="Tahoma,13816530,13,2" (6/11)

## `Time`
- n = 9 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `TimeDisplay`
- Bindings: `<link Source="prvPlayerState" SourcePin="TrackPosition" TargetPin="DisplayValue"/>`
- `Digits`: value="6"

## `Time#`
- n = 6 (ACS3 A); Dokument: EqualizerFrame, QFI, AIMPMainForm
- Klasse: `TimeDisplay`
- Bindings (3): `<link Source="prvPlayerState" SourcePin="TrackPositionRemaining" TargetPin="DisplayValue"/>`
- Bindings (2): `<link Source="prvPlayerState" SourcePin="TrackPosition" TargetPin="DisplayValue"/>`
- Bindings (1): `<link Source="prvPlayerState" SourcePin="TrackDuration" TargetPin="DisplayValue"/>`
- `Digits`: value="6" (3/6)
- `IndentBetweenDigits`: value="0" (4/6)

## `TimeClone#`
- n = 1 (ACS3 A); Dokument: AIMPMainForm
- Klasse: `TimeDisplay`
- Bindings: `<link Source="prvPlayerState" SourcePin="TrackPosition" TargetPin="DisplayValue"/>`
- `Digits`: value="6"
- `IndentBetweenDigits`: value="0"

## `ToTrayBtn`
- n = 12 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="AIMPMainForm" SourcePin="Minimize" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `TrayCPY`
- n = 2 (ACS2); Dokument: TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acPlayableFileCopyFileToClipboard"/>`
- `FramesPerState`: value="4"

## `TrayDHFI`
- n = 7 (ACS2, ACS3 A); Dokument: TrayControlFlow
- Klasse: `Switch`
- Bindings: `<link Source="TrayControl" SourcePin="PinChildren" TargetPin="Action"/>` · `<link Source="TrayControl" SourcePin="PinChildren" TargetPin="State"/>`
- `FramesPerState`: value="3" (6/7)

## `TrayKBPS`
- n = 5 (ACS2, ACS3 A); Dokument: TrayControlFlow
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="BitRate" TargetPin="DisplayValue"/>`
- `Digits`: value="3" (4/5)

## `TrayKHZ`
- n = 5 (ACS2, ACS3 A); Dokument: TrayControlFlow
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayingFileInfo" SourcePin="SampleRate" TargetPin="DisplayValue"/>`
- `Digits`: value="2"

## `TrayLC`
- n = 6 (ACS2, ACS3 A); Dokument: TrayControl
- Klasse: `Gauge`
- Bindings: `<link Source="prvVisual" SourcePin="LevelL" TargetPin="DisplayValue"/>`
- `Kind`: value="0" (5/6)
- `PopupMenu`: value="pmDisplay"

## `TrayNext`
- n = 9 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acPlayerNextTrack"/>`
- `FramesPerState`: value="4"

## `TrayOpen`
- n = 6 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acMainOpenFiles"/>`
- `FramesPerState`: value="4"

## `trayopt`
- n = 1 (ACS2); Dokument: TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acOptions"/>`
- `FramesPerState`: value="4"

## `TrayPause`
- n = 5 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPause"/>`
- `FramesPerState`: value="4"

## `TrayPlay`
- n = 6 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPlay"/>`
- `FramesPerState`: value="4"

## `TrayPrev`
- n = 9 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acPlayerPrevTrack"/>`
- `FramesPerState`: value="4"

## `TrayRC`
- n = 6 (ACS2, ACS3 A); Dokument: TrayControl
- Klasse: `Gauge`
- Bindings: `<link Source="prvVisual" SourcePin="LevelR" TargetPin="DisplayValue"/>`
- `Kind`: value="0"
- `PopupMenu`: value="pmDisplay"

## `TrayRep`
- n = 6 (ACS2, ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerRepeat"/>`
- `FramesPerState`: value="3"

## `TrayRnd`
- n = 7 (ACS2, ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `Switch`
- Bindings: `<link Source="acPlayerShuffle"/>`
- `FramesPerState`: value="3"

## `TrayRoll`
- n = 11 (ACS2, ACS3 A); Dokument: TrayControl
- Klasse: `Button`
- Bindings: `<link Source="TrayControl" SourcePin="RestoreFromTray" TargetPin="Action"/>`
- `FramesPerState`: value="4"

## `TrayRS`
- n = 9 (ACS2, ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `RunningLine`
- Bindings: (keine Verknüpfung)

## `TraySeek`
- n = 9 (ACS2, ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `SeekBar`
- Bindings: `<link Source="prvPlayerState" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `PopupMenu`: value="pmJump"
- `ProgressFillingMode`: value="pfmOverlay" (6/9)
- `SkinThumb`: value="TraySeek_thumb" (7/9)

## `TraySot`
- n = 11 (ACS2, ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `Switch`
- Bindings: `<link Source="TrayControl" SourcePin="StayOnTop" TargetPin="Action"/>` · `<link Source="TrayControl" SourcePin="StayOnTop" TargetPin="State"/>`
- `FramesPerState`: value="3" (10/11)

## `TrayStatus`
- n = 4 (ACS2, ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `DigitsDisplay`
- Bindings: `<link Source="prvPlayerState" SourcePin="State" TargetPin="DisplayValue"/>`
- `Digits`: value="1"
- `IndentBetweenDigits`: value="0" (2/4)

## `TrayStop`
- n = 9 (ACS2, ACS3 A); Dokument: TrayControl, TrayControlFlow
- Klasse: `Button`
- Bindings: `<link Source="acPlayerStop"/>`
- `FramesPerState`: value="4"

## `TrayTime`
- n = 8 (ACS2, ACS3 A); Dokument: TrayControl
- Klasse: `TimeDisplay`
- Bindings: `<link Source="prvPlayerState" SourcePin="TrackPosition" TargetPin="DisplayValue"/>`
- `Digits`: value="6"

## `TrayVol`
- n = 7 (ACS2, ACS3 A); Dokument: TrayControlFlow, TrayControl
- Klasse: `Slider`
- Bindings: `<link Source="prvVolume" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay" (6/7)
- `SkinThumb`: value="TrayVol_thumb" (5/7)

## `Utils`
- n = 7 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: (keine Verknüpfung)
- `FramesPerState`: value="4"
- `PopupMenu`: value="pmUtilities"

## `VisNext`
- n = 2 (ACS3 A); Dokument: EqualizerFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acVisualNext"/>`
- `FramesPerState`: value="4"

## `VisPrev`
- n = 2 (ACS3 A); Dokument: EqualizerFrame, AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="acVisualPrev"/>`
- `FramesPerState`: value="4"

## `VisPrevClone#`
- n = 1 (ACS3 A); Dokument: EqualizerFrame
- Klasse: `Button`
- Bindings: `<link Source="acVisualPrev"/>`
- `FramesPerState`: value="4"

## `VisualBtn`
- n = 3 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Button`
- Bindings: `<link Source="prvVisual" SourcePin="ContextMenu" TargetPin="ContextMenu"/>`
- `FramesPerState`: value="4"

## `VolumeBar`
- n = 11 (ACS2, ACS3 A); Dokument: AIMPMainForm
- Klasse: `Slider`
- Bindings: `<link Source="prvVolume" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmOverlay" (8/11)
- `SkinThumb`: value="VolumeBar_thumb" (9/11)

## `VolumeBarClone#`
- n = 5 (ACS3 A); Dokument: TrayControl, AIMPMainForm
- Klasse: `Slider`
- Bindings: `<link Source="prvVolume" SourcePin="Action" TargetPin="Action"/>`
- `Orientation`: value="oHorizontal"
- `ProgressFillingMode`: value="pfmReplace" (3/5)
- `Segmentation`: value="0" (4/5)
- `SkinThumb`: value="VolumeBarClone1_thumb" (4/5)
