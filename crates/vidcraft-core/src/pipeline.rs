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
}

/// Decide the pipeline mode from config + input.
pub fn determine_mode(config: &VidCraftConfig, input: &PipelineInput) -> PipelineMode {
    if let Some(bt) = input.blogger_type.as_ref() {
        if bt.is_template_based() && input.style_file.is_some() {
            return PipelineMode::Template;
        }
    }
    if !config.has_llm_key() {
        return PipelineMode::Offline;
    }
    PipelineMode::Full
}