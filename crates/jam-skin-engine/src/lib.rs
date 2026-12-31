//! Skin-Engine: Formular-Objektbaum, Layout und Zeichnen ohne Fenster (Phase 5, Schritte 1–2).
//!
//! Grundlage: `docs/spec/skin-layout.md` v0.3, `skin-resources.md` v0.1 (Ressourcen-Verzeichnis,
//! Farben, Einfärben, Schriften), `skin-binding-expressions.md` (Ausdrücke),
//! `skin-data-providers.md` v0.2 §9 (`LogicalOperatorCounter`), `skin-object-model.md`,
//! `skin-image-formats.md` §3/§4 und `skin-binary-xml.md` (imageSet). Skripte folgen später.
//!
//! ```no_run
//! # fn demo(skin: &jam_skin_format::Skin) -> Result<(), jam_skin_engine::EngineError> {
//! use jam_skin_engine::Form;
//! let mut form = Form::load(skin, "AIMPMainForm")?;
//! let size = form.initial_size();
//! form.layout(size);
//! let mut surface = jam_render::Surface::new(size.0, size.1).unwrap();
//! form.render(&mut surface);
//! # Ok(()) }
//! ```
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod expr;
mod form;
mod hint;
pub mod library;
pub mod menu;
pub mod playback;
mod props;
pub mod providers;
pub mod resources;
pub mod reststate;
mod sbit;
pub mod script;
pub mod template;
pub mod text;
pub mod uitext;
pub mod visual;

pub use expr::{ExprContext, ExprError, ExprValue, Expression};
pub use form::target_dpi;
pub use form::LineMark;
pub use form::{
    digit_frame, fit_cells, running_offset, slider_masked_frame, time_text, RUNNING_LINE_TEMPLATE,
    RUNNING_REST_X,
};
pub use form::{
    draw_rule, draw_skin_image, legacy_ifam, load_schema, ml_line_height, skin_config_path,
    skin_element_names, skin_window_forms, Alignment, BackgroundProps, DrawMethod, DrawRule,
    FillAxis, ForeignObject, Form, FormLoader, HiddenReason, HitTarget, LayoutDirection,
    MenuRequest, MouseButton, MouseLook, Node, NodeKind, PlaceInfo, PointerResponse, PopupMenu,
    TabItem, TextItem, Tooltip, EXTRA_MENUS, MAX_FORM_SIZE, MAX_LAYOUT_PASSES, ML_COLUMNS,
    ML_ROW_EXTRA, SEARCH_HINT,
};
pub use form::{equalizer_curve, peak_levels, preamp_line, SpectrumFrame, VisualInput, LEVEL_FALL};
pub use form::{
    flat_wave, wave_shape, QuickSearch, SearchTarget, VisualMode, WaveShape, VIS_BACKGROUND,
    VIS_HIGH, VIS_LOW,
};
pub use form::{inactive_states, moved_order, ListKey, Modifiers, DRAG_THRESHOLD};
pub use form::{
    playlist_groups, playlist_text_offset, search_matches, state_names, PlMetrics, PlRow,
    PlRowKind, PlaylistUi, FORMAT_MAIN_LINE, FORMAT_SECOND_LINE, GROUP_FORMAT_LINE,
};
pub use form::{to_dbfs, MeterProps, LEVEL_METER_CLASS, METER_FALL_DB_PER_S};
pub use form::{CustomMenuEntry, FilterBoxColors, SharedChanges};
pub use library::{
    column_width, LibraryBar, LibraryHit, LibraryMetrics, LibraryView, TreeNode,
    ML_COLUMN_MIN_WIDTH, TREE_INDENT,
};
pub use playback::{
    format_size, CoverArt, EqualizerValues, PlayStatus, PlaybackState, PlaylistData, RadioCapture,
    StateFile, TrackData, Tracks,
};
pub use providers::{Binding, ProviderState, SkinProvider, SkinProviders};
pub use resources::{
    ColorRef, FontSpec, FontStyle, ResolvedTexture, ResourceClass, ResourceEntry, Resources,
    ShadowSpec, TextureRef,
};
pub use reststate::{rest_for_form, ActionHandler, PinSource, RestState, WINDOW_FORMS};

/// Name dieses Crates, für Diagnosezwecke.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

/// Fehler beim Laden eines Formulars.
#[derive(Debug)]
pub enum EngineError {
    /// Ressource nicht gefunden.
    NotFound(String),
    /// Ressource nicht lesbar.
    Format(jam_skin_format::Error),
    /// Struktur unzulässig.
    Invalid(String),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::NotFound(s) => write!(f, "{s} nicht gefunden"),
            EngineError::Format(e) => write!(f, "{e}"),
            EngineError::Invalid(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for EngineError {}

#[cfg(test)]
mod tests {
    #[test]
    fn crate_name_is_set() {
        assert_eq!(super::CRATE_NAME, "jam-skin-engine");
    }
}
