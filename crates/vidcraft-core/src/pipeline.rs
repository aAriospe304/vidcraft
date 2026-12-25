//! Pipeline orchestrator: coordinates the multi-agent video generation pipeline.
//!
//! The orchestrator decides which agents to activate based on the
//! blogger type and whether required AI APIs are configured.

use crate::blogger::BloggerType;
use crate::config::VidCraftConfig;
use crate::style::StyleProfile;

/// The main pipeline orchestrator.
pub struct PipelineOrchestrator {
    config: VidCraftConfig,
}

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
    /// Target blogger type hint.
    pub blogger_type: Option<BloggerType>,
    /// Target duration in seconds.
    pub target_duration_sec: Option<f64>,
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

impl PipelineOrchestrator {
    /// Create a new orchestrator with the given configuration.
    pub fn new(config: VidCraftConfig) -> Self {
        Self { config }
    }

    /// Determine the execution mode based on available API keys and blogger type.
    pub fn determine_mode(&self, input: &PipelineInput) -> PipelineMode {
        let bt = input.blogger_type.as_ref();

        // Template-based types with style file → template mode
        if let Some(bt) = bt {
            if bt.is_template_based() && input.style_file.is_some() {
                return PipelineMode::Template;
            }
        }

        // No LLM key → offline mode
        if !self.config.has_llm_key() {
            tracing::info!("No LLM API key configured. Running in offline mode.");
            return PipelineMode::Offline;
        }

        PipelineMode::Full
    }

    /// Run the complete pipeline: style extraction → content generation → animation → compositing.
    pub async fn run(&self, input: PipelineInput) -> crate::Result<PipelineOutput> {
        let mode = self.determine_mode(&input);
        tracing::info!("Starting pipeline in {:?} mode", mode);

        // Phase 1: Style extraction
        let style_profile = self.extract_or_load_style(&input, mode).await?;

        // Phase 2: Content generation (storyboard + materials)
        // Phase 3: Animation
        // Phase 4: Compositing + export
        // Phase 5: Quality review

        // TODO: Implement full pipeline integration
        // For now, return a placeholder
        Ok(PipelineOutput {
            video_path: String::new(),
            style_profile,
            similarity_score: 0.0,
            review_rounds: 0,
            messages: vec![format!("Pipeline completed in {:?} mode", mode)],
        })
    }

    async fn extract_or_load_style(
        &self,
        input: &PipelineInput,
        mode: PipelineMode,
    ) -> crate::Result<StyleProfile> {
        // If a .style file is provided, load it directly
        if let Some(path) = &input.style_file {
            let json = std::fs::read_to_string(path)
                .map_err(|e| crate::VidCraftError::FileNotFound(format!("{}: {}", path, e)))?;
            return StyleProfile::from_json(&json);
        }

        // If a reference video is provided, run style extraction
        if let Some(_ref_video) = &input.reference_video {
            if mode == PipelineMode::Offline {
                tracing::warn!("Style extraction with LLM disabled in offline mode. Using basic extraction only.");
            }
            // TODO: Call Style Analyzer engine
            // For now, return default
        }

        // Fallback: use a default profile based on blogger type
        let mut profile = StyleProfile::new("default");
        if let Some(bt) = &input.blogger_type {
            profile.style_name = bt.display_name().to_string();
        }
        Ok(profile)
    }
}