//! Shared animation types used across crates.

use serde::{Deserialize, Serialize};

/// An animation cue — when and what animation to trigger.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnimationCue {
    /// Time in seconds from the start of the shot when this animation triggers.
    pub time_sec: f64,
    /// The animation preset name to play.
    pub animation: String,
    /// The text or data content for the animation element.
    pub content: String,
}
