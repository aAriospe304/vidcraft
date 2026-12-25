//! VidCraft Content Engine: storyboard planning and material curation.

use vidcraft_core::style::StyleProfile;
use vidcraft_core::AnimationCue;

/// Storyboard planner agent: creative text → shot-by-shot storyboard.
pub struct StoryboardPlanner;

/// Material curator: storyboard → matched/generated video materials.
pub struct MaterialCurator;

impl StoryboardPlanner {
    pub fn new() -> Self {
        Self
    }

    /// Generate a storyboard from a creative text, constrained by a style profile.
    pub async fn plan(
        &self,
        creative_text: &str,
        style: &StyleProfile,
        target_duration_sec: f64,
    ) -> Result<Storyboard, ContentError> {
        tracing::info!(
            "Planning storyboard for: '{}' (target: {}s, style: {})",
            creative_text,
            target_duration_sec,
            style.style_name
        );

        // TODO: Call LLM with Storyboard Planner system prompt,
        // constrained by style.rhythm, style.camera, style.mood
        Err(ContentError::NotImplemented)
    }
}

/// A complete storyboard — a sequence of shots.
#[derive(Debug, Clone)]
pub struct Storyboard {
    pub total_duration_sec: f64,
    pub shots: Vec<Shot>,
}

/// A single shot in the storyboard.
#[derive(Debug, Clone)]
pub struct Shot {
    pub shot_id: u32,
    pub duration_sec: f64,
    pub shot_type: String,
    pub visual_description: String,
    pub transition_from_previous: String,
    pub animation_cues: Vec<AnimationCue>,
    pub subtitle_text: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("LLM not configured for storyboard planning")]
    LlmNotConfigured,

    #[error("Not yet implemented")]
    NotImplemented,
}