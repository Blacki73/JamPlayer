# Eigene Aktionsnamen (JamPlayer)

Erzeugt von `jamplayer --action-names` (F6c). Skins rufen die Originalnamen auf;
JamPlayer zeigt intern, in Meldungen und Tooltips nur die eigene ID bzw. Bezeichnung.
Nicht aufgeführte Namen: `AIMP…` → `JAMP…`, `ac…` → `cmd.…`,
`<Formular>.Minimize` → `window.minimize`.

| Originalname (Skin) | Eigene ID | Bezeichnung (de) | Bezeichnung (en) |
|---|---|---|---|
| `acPlayerPlay` | `player.play` | Wiedergabe | Play |
| `acPlayerPause` | `player.pause` | Pause | Pause |
| `acPlayerPlayPause` | `player.play_pause` | Wiedergabe/Pause | Play/Pause |
| `acPlayerStop` | `player.stop` | Stopp | Stop |
| `acPlayerNextTrack` | `player.next` | Nächster Titel | Next track |
| `acPlayerPrevTrack` | `player.prev` | Vorheriger Titel | Previous track |
| `acPlayerSeekForward` | `player.seek_forward` | Vorspulen | Seek forward |
| `acPlayerSeekBackward` | `player.seek_backward` | Zurückspulen | Seek backward |
| `acPlayerVolumeUp` | `player.volume_up` | Lauter | Volume up |
| `acPlayerVolumeDown` | `player.volume_down` | Leiser | Volume down |
| `acPlayerVolumeMute` | `player.mute` | Stumm | Mute |
| `acPlayerShuffle` | `player.shuffle` | Zufallswiedergabe | Shuffle |
| `acPlayerRepeat` | `player.repeat` | Wiederholen | Repeat |
| `acPlayerRadioCapture` | `radio.capture` | Stream aufnehmen | Record stream |
| `acPlayerRadioCapture.RecordingFileName` | `radio.capture_folder` | Aufnahmeordner öffnen | Open recording folder |
| `acPlayerRadioCaptureSingleTrack` | `radio.capture_track` | Nur laufenden Titel aufnehmen | Record current track only |
| `acMainExit` | `main.exit` | Beenden | Exit |
| `acMainMinimize` | `main.minimize` | Minimieren | Minimize |
| `acPlayerRepeatPartAB` | `player.repeat_ab` | A-B-Wiederholung | A-B repeat |
| `acVisualNext` | `visual.next` | Nächste Visualisierung | Next visualization |
| `acVisualPrev` | `visual.prev` | Vorige Visualisierung | Previous visualization |
| `acPlaylistManager` | `playlist.manager` | Playlists verwalten | Manage playlists |
| `DSPPluginInfo` | `dsp.plugin_info` | Info zu DSP-Plugins | DSP plugin info |
| `prvMusicLibraryManager.BackgroundTaskCancelAction` | `library.cancel_task` | Einlesen der Bibliothek abbrechen | Cancel library scan |
| `MLTable.GroupMode` | `library.group_mode` | Gruppierung der Bibliothek | Library grouping |
| `acMainStayOnTop` | `main.on_top` | Immer im Vordergrund | Stay on top |
| `acMainAbout` | `main.about` | Über JAM|Player | About JAM|Player |
| `acHelp` | `main.help` | Hilfe | Help |
| `acMainOpenFiles` | `main.open_files` | Dateien öffnen | Open files |
| `acMainOpenFolder` | `main.open_folder` | Ordner öffnen | Open folder |
| `acMainAddFiles` | `main.add_files` | Dateien hinzufügen | Add files |
| `acMainAddFolder` | `main.add_folder` | Ordner hinzufügen | Add folder |
| `acMainAddURL` | `main.add_url` | Adresse öffnen | Open URL |
| `acMainOpenPlaylist` | `main.open_playlist` | Playlist öffnen | Open playlist |
| `acMainAddPlaylist` | `main.add_playlist` | Playlist hinzufügen | Add playlist |
| `acMainDSPManager` | `eq.window` | Equalizer | Equalizer |
| `acMainDSPManagerEQ` | `eq.window_eq` | Equalizer | Equalizer |
| `EqualizerFrame.Visible` | `eq.visible` | Equalizer anzeigen | Show equalizer |
| `acEqualizerSwitch` | `eq.switch` | Equalizer ein/aus | Equalizer on/off |
| `prvEqualizer.Enabled` | `eq.enabled` | Equalizer ein/aus | Equalizer on/off |
| `acOptions` | `options.settings` | Einstellungen | Preferences |
| `acOptionSkins` | `options.skins` | Skins | Skins |
| `acOptionHotkeys` | `options.hotkeys` | Tastenkürzel | Hotkeys |
| `acOptionLangs` | `options.languages` | Sprache | Language |
| `acOptionPlugins` | `options.plugins` | Erweiterungen | Plugins |
| `acOptionShutdown` | `options.scheduler` | Schlaftimer und Wecker | Sleep timer and alarm |
| `acUtilsAudioLibrary` | `utils.library` | Musikbibliothek | Music library |
| `acUtilsAudioConverter` | `utils.converter` | Konvertieren | Convert |
| `acUtilsTagEditor` | `utils.tag_editor` | Tags bearbeiten | Edit tags |
| `acSendToAudioConverter` | `send.converter` | An Konverter senden | Send to converter |
| `acSendToTagEditor` | `send.tag_editor` | An Tag-Editor senden | Send to tag editor |
| `acPlaylistDeleteSelected` | `playlist.remove_selected` | Gewählte entfernen | Remove selected |
| `acPlaylistDeleteNonSelected` | `playlist.remove_unselected` | Nicht gewählte entfernen | Remove unselected |
| `acPlaylistDeleteDuplicates` | `playlist.remove_duplicates` | Doppelte entfernen | Remove duplicates |
| `acPlaylistDeleteNonExists` | `playlist.remove_missing` | Fehlende entfernen | Remove missing |
| `acPlaylistDeleteAll` | `playlist.clear` | Playlist leeren | Clear playlist |
| `acPlaylistSortByTitle` | `playlist.sort_title` | Nach Titel sortieren | Sort by title |
| `acPlaylistSortByArtist` | `playlist.sort_artist` | Nach Interpret sortieren | Sort by artist |
| `acPlaylistSortByFileName` | `playlist.sort_filename` | Nach Dateiname sortieren | Sort by file name |
| `acPlaylistSortByDuration` | `playlist.sort_duration` | Nach Dauer sortieren | Sort by duration |
| `acPlaylistSortRandomize` | `playlist.shuffle` | Mischen | Randomize |
| `acPlaylistReverse` | `playlist.reverse` | Umkehren | Reverse |
| `acPlaylistNew` | `playlist.new` | Neue Playlist | New playlist |
| `acPlaylistRename` | `playlist.rename` | Playlist umbenennen | Rename playlist |
| `acPlaylistClose` | `playlist.close` | Playlist schließen | Close playlist |
| `acPlaylistSave` | `playlist.save` | Playlist speichern | Save playlist |
| `acPlaylistNext` | `playlist.next` | Nächste Playlist | Next playlist |
| `acPlaylistPrev` | `playlist.prev` | Vorherige Playlist | Previous playlist |
| `acPlaylistPlayFocusedItem` | `playlist.play_focused` | Fokussierten Titel abspielen | Play focused track |
| `acPlaylistOpenFolderWithSelectedFile` | `playlist.open_folder` | Ordner öffnen | Open folder |
| `acPlaylistFocusedItemShowQTE` | `playlist.info` | Dateiinfo | File info |
| `acPlaylistAddSelectedToBookmarks` | `playlist.bookmark` | Zu Lesezeichen hinzufügen | Add to bookmarks |
| `acPlaylistCopySelectedToClipboard` | `playlist.copy` | Gewählte kopieren | Copy selected |
| `acSearchQuick` | `search.quick` | Schnellsuche | Quick search |
| `acSearchAdvanced` | `search.advanced` | Erweiterte Suche | Advanced search |
| `acPlayableFileFolder` | `file.folder` | Ordner der Datei öffnen | Open file folder |
| `acPlayableFileAddBookmark` | `file.bookmark` | Lesezeichen hinzufügen | Add bookmark |
| `acPlayableFileShowQTE` | `file.info` | Dateiinfo | File info |
| `acPlayableFileCopyInfoToClipboard` | `file.copy_info` | Titelangaben kopieren | Copy track info |
| `acPlayableFileCopyFileToClipboard` | `file.copy_file` | Datei kopieren | Copy file |
| `acPlayableFileSetMark0` | `file.rate0` | Bewertung entfernen | Remove rating |
| `acPlayableFileSetMark1` | `file.rate1` | 1 Stern | 1 star |
| `acPlayableFileSetMark2` | `file.rate2` | 2 Sterne | 2 stars |
| `acPlayableFileSetMark3` | `file.rate3` | 3 Sterne | 3 stars |
| `acPlayableFileSetMark4` | `file.rate4` | 4 Sterne | 4 stars |
| `acPlayableFileSetMark5` | `file.rate5` | 5 Sterne | 5 stars |
| `InfoBoxWindow.Visible` | `infobox.visible` | Infobox anzeigen | Show info box |
| `prvQFI.ActionEditInfo` | `qfi.edit` | Tags bearbeiten | Edit tags |
| `prvQFI.ActionCopyInfo` | `qfi.copy_info` | Titelangaben kopieren | Copy track info |
| `prvQFI.ActionCopyFile` | `qfi.copy_file` | Datei kopieren | Copy file |
| `prvQFI.ActionClose` | `qfi.close` | Schließen | Close |
| `prvQFI.FileName` | `qfi.folder` | Ordner der Datei öffnen | Open file folder |
| `acPlayableFileShowFileInfoAtCursor` | `file.quick_info` | Schnellinfo der laufenden Datei | Quick info of the playing file |
| `TrayControl.MinimizedToTray` | `tray.minimize` | In den Infobereich | Minimize to tray |
| `TrayControl.RestoreFromTray` | `tray.restore` | Wiederherstellen | Restore |
| `TrayControl.Pin` | `tray.pin` | Anheften | Pin |
| `TrayControl.StayOnTop` | `tray.on_top` | Immer im Vordergrund | Stay on top |
| `TrayControlFlow.RestoreFromTray` | `tray_flow.restore` | Wiederherstellen | Restore |
| `TrayControlFlow.Pin` | `tray_flow.pin` | Anheften | Pin |
| `TrayControlFlow.StayOnTop` | `tray_flow.on_top` | Immer im Vordergrund | Stay on top |
| `MusicLibraryFrame.Visible` | `library.visible` | Musikbibliothek anzeigen | Show music library |
| `acMLAddFiles` | `library.add_files` | Dateien zur Bibliothek hinzufügen | Add files to library |
| `acMLTableDeleteSelected` | `library.remove_selected` | Gewählte entfernen | Remove selected |
| `acMLGroupingTreeDeleteSelected` | `library.remove_group` | Gruppe entfernen | Remove group |
| `acMLTableFileFolder` | `library.open_folder` | Ordner öffnen | Open folder |
| `acMLPlaySelectedFiles` | `library.play_selected` | Gewählte abspielen | Play selected |
| `acMLSendFilesToActivePlaylist` | `library.to_playlist` | An aktive Playlist senden | Send to active playlist |
| `acMLTableFocusedItemShowQTE` | `library.info` | Dateiinfo | File info |
| `prvMusicLibraryManager.GroupingPresets` | `library.grouping` | Gruppierung | Grouping |
| `MLTable.QuickSearch` | `library.quick_search` | Schnellsuche | Quick search |
