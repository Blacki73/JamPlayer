//! Echtzeit-Effekte. Parameterbereiche sind eigene Festlegungen; die Bereiche des Originals
//! sind **[UNBESTÄTIGT]** und werden per Spec (Beobachtung der Oberfläche) abgeglichen.

pub mod bass;
pub mod delay;
pub mod echo;
pub mod enhancer;
pub mod modulation;
pub mod reverb;
pub mod voice_remover;

pub use bass::{Bass, BassSettings};
pub use echo::{Echo, EchoSettings};
pub use enhancer::{Enhancer, EnhancerSettings};
pub use modulation::{ModSettings, Modulation};
pub use reverb::{Reverb, ReverbSettings};
pub use voice_remover::{VoiceRemover, VoiceRemoverSettings};
