//! Beat grid, voiceover analysis and cut planning.
//!
//! Everything here is offline: audio is decoded through FFmpeg to mono `f32`
//! PCM and all detection (tempo, beat phase, voice activity, silence) runs in
//! pure Rust, so "music beat sync + voiceover pacing" works with no API key.
//!
//! The pipeline is:
//!
//! 1. [`analysis::detect_beats`] / [`analysis::detect_speech`] turn audio files
//!    into a [`analysis::BeatGrid`] and a [`analysis::SpeechTrack`].
//! 2. [`plan::plan_beats`] / [`plan::plan_voice`] / [`plan::plan_hybrid`] turn
//!    those into an [`plan::EditPlan`] (exact shot spans, cut list, caption
//!    times) that the compiler renders without any further guessing.
//!
//! The plan is a plain data structure, which is what makes the result *tunable*:
//! `beats_per_cut`, `snap_tolerance_sec`, `min/max_shot_sec` and an explicit
//! duration all change the plan deterministically, and `vidcraft cutlist` prints
//! it before a single frame is rendered.

pub mod analysis;
pub mod asr;
pub mod plan;
pub mod separate;
pub mod srt;

pub use analysis::{BeatError, BeatGrid, SpeechTrack};
pub use asr::{AsrError, LocalAsr, discover_model};
pub use plan::{Caption, EditPlan, PlanOptions, PlanSource, ShotSpan};
pub use separate::{SeparateError, Separated, separate_stereo};
pub use srt::{SubtitleCue, parse_srt, to_srt};

/// Convenience: analyse a music track for its beat grid.
pub fn beats(path: impl AsRef<std::path::Path>) -> Result<BeatGrid, BeatError> {
    analysis::detect_beats(path.as_ref())
}

/// Convenience: analyse a voiceover track for its speech spans.
pub fn speech(path: impl AsRef<std::path::Path>) -> Result<SpeechTrack, BeatError> {
    analysis::detect_speech(path.as_ref())
}

/// Read a `.srt` file into cues.
pub fn read_srt(path: impl AsRef<std::path::Path>) -> Result<Vec<SubtitleCue>, BeatError> {
    let raw = std::fs::read_to_string(path.as_ref())
        .map_err(|e| BeatError::Io(format!("{}: {e}", path.as_ref().display())))?;
    Ok(parse_srt(&raw))
}
