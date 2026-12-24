//! Eigene Aktionsnamen (F6c, Wunsch des Projektinhabers): zentrale Zuordnung der Namen, die
//! Skins aufrufen (`ac*`, `AIMP*`, Provider-Pins), zu eigenen Befehls-IDs und übersetzten
//! Bezeichnungen.
//!
//! - Skins rufen weiter die Originalnamen auf; die Ausführung prüft sie wie bisher.
//! - In Meldungen, Tooltips und der Doku erscheinen nur die eigenen Namen
//!   ([`own_action_name`], [`action_label`]).
//! - Nicht in der Tabelle: `AIMP…` → `JAMP…`, `ac…` → `cmd.…`, sonst unverändert.
//! - Ausgabe als Datei: `jamplayer --action-names` (Markdown, wie
//!   `docs/spec/eigene-aktionsnamen.md`).
//!
//! Pflege: Eintrag in [`ACTION_NAMES`] und je Sprache der Schlüssel `act.<ID>`.

use crate::i18n::{tr, tr_in, Lang};

/// (Originalname, eigene ID, Sprachschlüssel der Bezeichnung)
pub const ACTION_NAMES: &[(&str, &str, &str)] = &[
    ("acPlayerPlay", "player.play", "act.player.play"),
    ("acPlayerPause", "player.pause", "act.player.pause"),
    (
        "acPlayerPlayPause",
        "player.play_pause",
        "act.player.play_pause",
    ),
    ("acPlayerStop", "player.stop", "act.player.stop"),
    ("acPlayerNextTrack", "player.next", "act.player.next"),
    ("acPlayerPrevTrack", "player.prev", "act.player.prev"),
    (
        "acPlayerSeekForward",
        "player.seek_forward",
        "act.player.seek_forward",
    ),
    (
        "acPlayerSeekBackward",
        "player.seek_backward",
        "act.player.seek_backward",
    ),
    (
        "acPlayerVolumeUp",
        "player.volume_up",
        "act.player.volume_up",
    ),
    (
        "acPlayerVolumeDown",
        "player.volume_down",
        "act.player.volume_down",
    ),
    ("acPlayerVolumeMute", "player.mute", "act.player.mute"),
    ("acPlayerShuffle", "player.shuffle", "act.player.shuffle"),
    ("acPlayerRepeat", "player.repeat", "act.player.repeat"),
    ("acPlayerRadioCapture", "radio.capture", "act.radio.capture"),
    (
        "acPlayerRadioCapture.RecordingFileName",
        "radio.capture_folder",
        "act.radio.capture_folder",
    ),
    (
        "acPlayerRadioCaptureSingleTrack",
        "radio.capture_track",
        "act.radio.capture_track",
    ),
    ("acMainExit", "main.exit", "act.main.exit"),
    ("acMainMinimize", "main.minimize", "act.main.minimize"),
    // H5c (Antwort 451 Nr. 3)
    (
        "acPlayerRepeatPartAB",
        "player.repeat_ab",
        "act.player.repeat_ab",
    ),
    ("acVisualNext", "visual.next", "act.visual.next"),
    ("acVisualPrev", "visual.prev", "act.visual.prev"),
    (
        "acPlaylistManager",
        "playlist.manager",
        "act.playlist.manager",
    ),
    ("DSPPluginInfo", "dsp.plugin_info", "act.dsp.plugin_info"),
    (
        "prvMusicLibraryManager.BackgroundTaskCancelAction",
        "library.cancel_task",
        "act.library.cancel_task",
    ),
    (
        "MLTable.GroupMode",
        "library.group_mode",
        "act.library.group_mode",
    ),
    ("acMainStayOnTop", "main.on_top", "act.main.on_top"),
    ("acMainAbout", "main.about", "act.main.about"),
    ("acHelp", "main.help", "act.main.help"),
    ("acMainOpenFiles", "main.open_files", "act.main.open_files"),
    (
        "acMainOpenFolder",
        "main.open_folder",
        "act.main.open_folder",
    ),
    ("acMainAddFiles", "main.add_files", "act.main.add_files"),
    ("acMainAddFolder", "main.add_folder", "act.main.add_folder"),
    ("acMainAddURL", "main.add_url", "act.main.add_url"),
    (
        "acMainOpenPlaylist",
        "main.open_playlist",
        "act.main.open_playlist",
    ),
    (
        "acMainAddPlaylist",
        "main.add_playlist",
        "act.main.add_playlist",
    ),
    ("acMainDSPManager", "eq.window", "act.eq.window"),
    ("acMainDSPManagerEQ", "eq.window_eq", "act.eq.window_eq"),
    ("EqualizerFrame.Visible", "eq.visible", "act.eq.visible"),
    ("acEqualizerSwitch", "eq.switch", "act.eq.switch"),
    ("prvEqualizer.Enabled", "eq.enabled", "act.eq.enabled"),
    ("acOptions", "options.settings", "act.options.settings"),
    ("acOptionSkins", "options.skins", "act.options.skins"),
    ("acOptionHotkeys", "options.hotkeys", "act.options.hotkeys"),
    (
        "acOptionLangs",
        "options.languages",
        "act.options.languages",
    ),
    ("acOptionPlugins", "options.plugins", "act.options.plugins"),
    (
        "acOptionShutdown",
        "options.scheduler",
        "act.options.scheduler",
    ),
    ("acUtilsAudioLibrary", "utils.library", "act.utils.library"),
    (
        "acUtilsAudioConverter",
        "utils.converter",
        "act.utils.converter",
    ),
    (
        "acUtilsTagEditor",
        "utils.tag_editor",
        "act.utils.tag_editor",
    ),
    (
        "acSendToAudioConverter",
        "send.converter",
        "act.send.converter",
    ),
    (
        "acSendToTagEditor",
        "send.tag_editor",
        "act.send.tag_editor",
    ),
    (
        "acPlaylistDeleteSelected",
        "playlist.remove_selected",
        "act.playlist.remove_selected",
    ),
    (
        "acPlaylistDeleteNonSelected",
        "playlist.remove_unselected",
        "act.playlist.remove_unselected",
    ),
    (
        "acPlaylistDeleteDuplicates",
        "playlist.remove_duplicates",
        "act.playlist.remove_duplicates",
    ),
    (
        "acPlaylistDeleteNonExists",
        "playlist.remove_missing",
        "act.playlist.remove_missing",
    ),
    (
        "acPlaylistDeleteAll",
        "playlist.clear",
        "act.playlist.clear",
    ),
    (
        "acPlaylistSortByTitle",
        "playlist.sort_title",
        "act.playlist.sort_title",
    ),
    (
        "acPlaylistSortByArtist",
        "playlist.sort_artist",
        "act.playlist.sort_artist",
    ),
    (
        "acPlaylistSortByFileName",
        "playlist.sort_filename",
        "act.playlist.sort_filename",
    ),
    (
        "acPlaylistSortByDuration",
        "playlist.sort_duration",
        "act.playlist.sort_duration",
    ),
    (
        "acPlaylistSortRandomize",
        "playlist.shuffle",
        "act.playlist.shuffle",
    ),
    (
        "acPlaylistReverse",
        "playlist.reverse",
        "act.playlist.reverse",
    ),
    ("acPlaylistNew", "playlist.new", "act.playlist.new"),
    ("acPlaylistRename", "playlist.rename", "act.playlist.rename"),
    ("acPlaylistClose", "playlist.close", "act.playlist.close"),
    ("acPlaylistSave", "playlist.save", "act.playlist.save"),
    ("acPlaylistNext", "playlist.next", "act.playlist.next"),
    ("acPlaylistPrev", "playlist.prev", "act.playlist.prev"),
    (
        "acPlaylistPlayFocusedItem",
        "playlist.play_focused",
        "act.playlist.play_focused",
    ),
    (
        "acPlaylistOpenFolderWithSelectedFile",
        "playlist.open_folder",
        "act.playlist.open_folder",
    ),
    (
        "acPlaylistFocusedItemShowQTE",
        "playlist.info",
        "act.playlist.info",
    ),
    (
        "acPlaylistAddSelectedToBookmarks",
        "playlist.bookmark",
        "act.playlist.bookmark",
    ),
    (
        "acPlaylistCopySelectedToClipboard",
        "playlist.copy",
        "act.playlist.copy",
    ),
    ("acSearchQuick", "search.quick", "act.search.quick"),
    ("acSearchAdvanced", "search.advanced", "act.search.advanced"),
    ("acPlayableFileFolder", "file.folder", "act.file.folder"),
    (
        "acPlayableFileAddBookmark",
        "file.bookmark",
        "act.file.bookmark",
    ),
    ("acPlayableFileShowQTE", "file.info", "act.file.info"),
    (
        "acPlayableFileCopyInfoToClipboard",
        "file.copy_info",
        "act.file.copy_info",
    ),
    (
        "acPlayableFileCopyFileToClipboard",
        "file.copy_file",
        "act.file.copy_file",
    ),
    ("acPlayableFileSetMark0", "file.rate0", "act.file.rate0"),
    ("acPlayableFileSetMark1", "file.rate1", "act.file.rate1"),
    ("acPlayableFileSetMark2", "file.rate2", "act.file.rate2"),
    ("acPlayableFileSetMark3", "file.rate3", "act.file.rate3"),
    ("acPlayableFileSetMark4", "file.rate4", "act.file.rate4"),
    ("acPlayableFileSetMark5", "file.rate5", "act.file.rate5"),
    (
        "InfoBoxWindow.Visible",
        "infobox.visible",
        "act.infobox.visible",
    ),
    ("prvQFI.ActionEditInfo", "qfi.edit", "act.qfi.edit"),
    (
        "prvQFI.ActionCopyInfo",
        "qfi.copy_info",
        "act.qfi.copy_info",
    ),
    (
        "prvQFI.ActionCopyFile",
        "qfi.copy_file",
        "act.qfi.copy_file",
    ),
    ("prvQFI.ActionClose", "qfi.close", "act.qfi.close"),
    ("prvQFI.FileName", "qfi.folder", "act.qfi.folder"),
    (
        "acPlayableFileShowFileInfoAtCursor",
        "file.quick_info",
        "act.file.quick_info",
    ),
    (
        "TrayControl.MinimizedToTray",
        "tray.minimize",
        "act.tray.minimize",
    ),
    (
        "TrayControl.RestoreFromTray",
        "tray.restore",
        "act.tray.restore",
    ),
    ("TrayControl.Pin", "tray.pin", "act.tray.pin"),
    ("TrayControl.StayOnTop", "tray.on_top", "act.tray.on_top"),
    (
        "TrayControlFlow.RestoreFromTray",
        "tray_flow.restore",
        "act.tray_flow.restore",
    ),
    ("TrayControlFlow.Pin", "tray_flow.pin", "act.tray_flow.pin"),
    (
        "TrayControlFlow.StayOnTop",
        "tray_flow.on_top",
        "act.tray_flow.on_top",
    ),
    (
        "MusicLibraryFrame.Visible",
        "library.visible",
        "act.library.visible",
    ),
    ("acMLAddFiles", "library.add_files", "act.library.add_files"),
    (
        "acMLTableDeleteSelected",
        "library.remove_selected",
        "act.library.remove_selected",
    ),
    (
        "acMLGroupingTreeDeleteSelected",
        "library.remove_group",
        "act.library.remove_group",
    ),
    (
        "acMLTableFileFolder",
        "library.open_folder",
        "act.library.open_folder",
    ),
    (
        "acMLPlaySelectedFiles",
        "library.play_selected",
        "act.library.play_selected",
    ),
    (
        "acMLSendFilesToActivePlaylist",
        "library.to_playlist",
        "act.library.to_playlist",
    ),
    (
        "acMLTableFocusedItemShowQTE",
        "library.info",
        "act.library.info",
    ),
    (
        "prvMusicLibraryManager.GroupingPresets",
        "library.grouping",
        "act.library.grouping",
    ),
    (
        "MLTable.QuickSearch",
        "library.quick_search",
        "act.library.quick_search",
    ),
];

/// Eintrag zu `name` (ohne Groß-/Kleinschreibung; `.State`/`.Action` wie die Aktion).
pub fn lookup(name: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    let name = name.trim();
    let find = |n: &str| {
        ACTION_NAMES
            .iter()
            .find(|(o, _, _)| o.eq_ignore_ascii_case(n))
    };
    find(name).or_else(|| {
        let (base, pin) = name.rsplit_once('.')?;
        (pin.eq_ignore_ascii_case("State") || pin.eq_ignore_ascii_case("Action"))
            .then(|| find(base))
            .flatten()
    })
}

/// Eigener Name einer Skin-Aktion für Meldungen und Doku.
pub fn own_action_name(name: &str) -> String {
    let name = name.trim();
    if let Some((_, id, _)) = lookup(name) {
        return (*id).to_owned();
    }
    if let Some((_, pin)) = name.rsplit_once('.') {
        if pin.eq_ignore_ascii_case("Minimize") {
            return "window.minimize".to_owned();
        }
    }
    match name.get(..4) {
        Some(p) if p.eq_ignore_ascii_case("AIMP") => return format!("JAMP{}", &name[4..]),
        _ => {}
    }
    match name.get(..2) {
        Some("ac") if name[2..].starts_with(|c: char| c.is_ascii_uppercase()) => {
            format!("cmd.{}", &name[2..])
        }
        _ => name.to_owned(),
    }
}

/// Übersetzte Bezeichnung einer Skin-Aktion (Tooltips), sonst `None`.
pub fn action_label(name: &str) -> Option<&'static str> {
    if let Some((_, _, key)) = lookup(name) {
        return Some(tr(key));
    }
    name.rsplit_once('.')
        .is_some_and(|(_, p)| p.eq_ignore_ascii_case("Minimize"))
        .then(|| tr("act.main.minimize"))
}

/// Tabelle als Markdown (Doku, `--action-names`).
pub fn table_markdown() -> String {
    let mut s = String::from(
        "# Eigene Aktionsnamen (JamPlayer)\n\n\
         Erzeugt von `jamplayer --action-names` (F6c). Skins rufen die Originalnamen auf;\n\
         JamPlayer zeigt intern, in Meldungen und Tooltips nur die eigene ID bzw. Bezeichnung.\n\
         Nicht aufgeführte Namen: `AIMP…` → `JAMP…`, `ac…` → `cmd.…`,\n\
         `<Formular>.Minimize` → `window.minimize`.\n\n\
         | Originalname (Skin) | Eigene ID | Bezeichnung (de) | Bezeichnung (en) |\n\
         |---|---|---|---|\n",
    );
    for (o, id, key) in ACTION_NAMES {
        s.push_str(&format!(
            "| `{o}` | `{id}` | {} | {} |\n",
            tr_in(Lang::De, key),
            tr_in(Lang::En, key)
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_fallbacks() {
        assert_eq!(own_action_name("acPlayerPlay"), "player.play");
        assert_eq!(own_action_name(" ACPLAYERSTOP "), "player.stop");
        assert_eq!(own_action_name("acEqualizerSwitch.State"), "eq.switch");
        assert_eq!(own_action_name("AIMPMainForm.Minimize"), "window.minimize");
        assert_eq!(own_action_name("AIMPMainForm.Foo"), "JAMPMainForm.Foo");
        assert_eq!(own_action_name("acGibtEsNicht"), "cmd.GibtEsNicht");
        assert_eq!(own_action_name("prvVolume.Action"), "prvVolume.Action");
        assert_eq!(action_label("acPlayerPlay"), Some(tr("act.player.play")));
        assert_eq!(action_label("acGibtEsNicht"), None);
    }

    /// Jede unterstützte Aktion steht in der Tabelle; jede ID hat Bezeichnungen.
    #[test]
    fn table_complete() {
        use crate::skinwin::{formwins, mlwin, ACTIONS, MENU_ACTIONS};
        let all = ACTIONS
            .iter()
            .chain(formwins::FORM_ACTIONS)
            .chain(mlwin::ML_ACTIONS)
            .copied()
            .chain(MENU_ACTIONS.iter().map(|(a, _)| *a));
        for a in all {
            if a.ends_with(".State") {
                continue;
            }
            assert!(lookup(a).is_some(), "„{a}“ fehlt in ACTION_NAMES");
        }
        for (_, id, key) in ACTION_NAMES {
            assert_eq!(*key, format!("act.{id}"));
            assert_ne!(tr_in(Lang::De, key), *key, "{key} (de)");
            assert_ne!(tr_in(Lang::En, key), *key, "{key} (en)");
        }
    }

    /// Die Doku in `docs/spec` ist die Ausgabe von `--action-names`.
    #[test]
    fn doc_matches_table() {
        let doc = include_str!("../../../docs/spec/eigene-aktionsnamen.md");
        assert_eq!(
            doc,
            table_markdown(),
            "docs/spec/eigene-aktionsnamen.md neu erzeugen: jamplayer --action-names"
        );
    }
}
