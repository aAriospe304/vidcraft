//! Pipeline shared types: input, output, and execution mode.
//!
//! The full pipeline orchestration lives in the `vidcraft-pipeline` crate,
//! which wires together the style, content, animation and composer engines.
//! Core keeps only the shared data types so every crate can depend on them
//! without circular dependencies.

use crate::blogger::BloggerType;
use crate::config::VidCraftConfig;
use crate::style::StyleProfile;

/// Pipeline execution mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineMode {
    /// Full pipeline with all AI capabilities.
    Full,
    /// Offline mode: skip steps that require external APIs.
    Offline,
    /// Template mode: use pre-extracted template for mass production.
    Template,
}

/// The input to a pipeline run.
#[derive(Debug, Clone)]
pub struct PipelineInput {
    /// The creative text input (one sentence / description).
    pub creative_text: String,
    /// Optional path to a reference video for style extraction.
    pub reference_video: Option<String>,
    /// Optional pre-existing .style file path.
    pub style_file: Option<String>,
    /// User-provided raw footage paths.
    pub user_materials: Vec<String>,
    /// Optional background music path.
    pub bgm_path: Option<String>,
    /// Target blogger type hint.
    pub blogger_type: Option<BloggerType>,
    /// Target duration in seconds.
    pub target_duration_sec: Option<f64>,
    /// Output video path.
    pub output_path: String,
    /// Target export platform (douyin, bilibili, xiaohongshu, wechat, youtube, instagram).
    pub platform: Option<String>,
    /// Optional voiceover recording by the creator (replaces the synthetic audio bed).
    pub voiceover_path: Option<String>,
    /// Cut on the beat grid of `bgm_path` (音乐卡点).
    pub beat_sync: bool,
    /// Cut every N beats; `None` derives it from the style's average shot length.
    pub beats_per_cut: Option<u32>,
    /// How far a voiceover phrase boundary may move to land on a beat (seconds).
    pub snap_tolerance_sec: Option<f64>,
    /// One caption line per spoken phrase, in order (creator's script).
    pub transcript: Vec<String>,
    /// Optional `.srt` file: its cue times drive the cuts and its text becomes
    /// the burned-in subtitles (works with or without a voiceover file).
    pub captions_file: Option<String>,
    /// Hardware (NVENC) encode instead of libx264/libx265.
    pub gpu: bool,
    /// `.cube` LUT to apply instead of the measured per-style grade.
    pub lut: Option<String>,
    /// Transition between shots (any FFmpeg `xfade` name, e.g. wipeleft, circleopen).
    pub transition: Option<String>,
}

impl Default for PipelineInput {
    fn default() -> Self {
        Self {
            creative_text: String::new(),
            reference_video: None,
            style_file: None,
            user_materials: Vec::new(),
            bgm_path: None,
            blogger_type: None,
            target_duration_sec: None,
            output_path: "output.mp4".into(),
            platform: None,
            voiceover_path: None,
            beat_sync: false,
            beats_per_cut: None,
            snap_tolerance_sec: None,
            transcript: Vec::new(),
            captions_file: None,
            gpu: false,
            lut: None,
            transition: None,
        }
    }
}

/// The output of a pipeline run.
#[derive(Debug, Clone)]
pub struct PipelineOutput {
    /// Path to the generated video file.
    pub video_path: String,
    /// The style profile used (extracted or loaded).
    pub style_profile: StyleProfile,
    /// Style similarity score (0.0-1.0) between generated video and source style.
    pub similarity_score: f64,
    /// Number of review/retry rounds performed.
    pub review_rounds: u32,
    /// Warnings or info messages.
    pub messages: Vec<String>,
    /// Beat-sync / voiceover plan that drove the cut positions, when one was used.
    pub edit_plan: Option<serde_json::Value>,
}

/// Decide the pipeline mode from config + input.
pub fn determine_mode(config: &VidCraftConfig, input: &PipelineInput) -> PipelineMode {
    if let Some(bt) = input.blogger_type.as_ref()
        && bt.is_template_based()
        && input.style_file.is_some()
    {
        return PipelineMode::Template;
    }
    if !config.has_llm_key() {
        return PipelineMode::Offline;
    }
    PipelineMode::Full
}
