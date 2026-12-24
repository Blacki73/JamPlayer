//! Gemeinsame Typen für alle JamPlayer-Crates: Audioformat, Titelinformationen,
//! Player-Zustand und -Ereignisse.
#![forbid(unsafe_code)]

pub mod audio;
pub mod channels;
pub mod guard;
pub mod playback;
pub mod player;
pub mod track;

pub use audio::AudioSpec;
pub use channels::{ChannelMode, ChannelSettings, OutputOrder, Speaker};
pub use guard::{guard, guard_result};
pub use playback::{
    PlaybackSettings, ReplayGain, ReplayGainMode, ReplayGainSettings, SilenceSettings,
};
pub use player::{PlayerEvent, PlayerState};
pub use track::{TrackId, TrackInfo, TrackSource};
