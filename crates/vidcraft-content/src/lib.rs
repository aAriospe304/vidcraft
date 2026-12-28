//! VidCraft Content Engine: storyboard planning and material curation.
//!
//! Uses LLM to generate shot-by-shot storyboards from creative text,
//! constrained by a style profile's rhythm, camera, and mood parameters.

use vidcraft_core::AnimationCue;
use vidcraft_core::style::StyleProfile;

/// Storyboard planner agent: creative text → shot-by-shot storyboard.
pub struct StoryboardPlanner;

/// Material curator: storyboard → matched/generated video materials.
pub struct MaterialCurator;

impl StoryboardPlanner {
    pub fn new() -> Self {
        Self
    }

    /// Generate a storyboard from creative text, constrained by a style profile.
    ///
    /// Requires a configured LLM API key. Falls back to a simple template-based
    /// storyboard if LLM is not available.
    pub async fn plan(
        &self,
        creative_text: &str,
        style: &StyleProfile,
        target_duration_sec: f64,
        gateway: Option<&vidcraft_ai_gateway::AiGateway>,
    ) -> Result<Storyboard, ContentError> {
        // If LLM is available, use it
        if let Some(gw) = gateway
            && gw.llm_available()
        {
            return self
                .plan_with_llm(creative_text, style, target_duration_sec, gw)
                .await;
        }

        // Fallback: template-based storyboard
        tracing::info!("LLM not available, using template-based storyboard");
        Ok(self.template_storyboard(creative_text, style, target_duration_sec))
    }

    /// Generate storyboard using LLM.
    async fn plan_with_llm(
        &self,
        creative_text: &str,
        style: &StyleProfile,
        target_duration_sec: f64,
        gateway: &vidcraft_ai_gateway::AiGateway,
    ) -> Result<Storyboard, ContentError> {
        let system = include_str!("../prompts/storyboard_system.txt");

        let style_json =
            serde_json::to_string(style).map_err(|e| ContentError::Serialization(e.to_string()))?;

        let user = format!(
            "Creative text: {}\nTarget duration: {}s\nStyle profile:\n{}",
            creative_text, target_duration_sec, style_json
        );

        let request = vidcraft_ai_gateway::LlmRequest {
            system_prompt: system.to_string(),
            user_message: user,
            temperature: 0.7,
            max_tokens: 8000,
        };

        let storyboard: LlmStoryboard = gateway
            .chat_json(request)
            .await
            .map_err(|e| ContentError::LlmFailed(e.to_string()))?;

        Ok(Storyboard {
            total_duration_sec: storyboard.total_duration_sec,
            shots: storyboard
                .shots
                .into_iter()
                .map(|s| Shot {
                    shot_id: s.shot_id,
                    duration_sec: s.duration_sec,
                    shot_type: s.shot_type,
                    visual_description: s.visual_description,
                    transition_from_previous: s.transition_from_previous,
                    animation_cues: s
                        .animation_cues
                        .into_iter()
                        .map(|c| AnimationCue {
                            time_sec: c.time_sec,
                            animation: c.animation,
                            content: c.content,
                            duration_sec: None,
                        })
                        .collect(),
                    subtitle_text: s.subtitle_text,
                })
                .collect(),
        })
    }

    /// Generate a simple template-based storyboard without LLM.
    fn template_storyboard(
        &self,
        creative_text: &str,
        style: &StyleProfile,
        target_duration_sec: f64,
    ) -> Storyboard {
        let avg_shot = style.rhythm.avg_shot_duration_sec.max(2.0);
        let shot_count = (target_duration_sec / avg_shot).max(1.0) as u32;

        let shot_types = ["wide", "medium", "close_up"];
        let mut shots = Vec::new();

        for i in 0..shot_count {
            let shot_type = shot_types[i as usize % shot_types.len()];
            let desc = if i == 0 {
                format!("Opening shot establishing the scene: {}", creative_text)
            } else if i == shot_count - 1 {
                format!("Closing shot wrapping up: {}", creative_text)
            } else {
                format!("Detail shot {} of: {}", i, creative_text)
            };

            shots.push(Shot {
                shot_id: i + 1,
                duration_sec: avg_shot,
                shot_type: shot_type.to_string(),
                visual_description: desc,
                transition_from_previous: if i == 0 { "none".into() } else { "cut".into() },
                animation_cues: if i == 0 {
                    vec![AnimationCue {
                        time_sec: 0.5,
                        animation: "title_fade_in".into(),
                        content: creative_text.to_string(),
                        duration_sec: None,
                    }]
                } else {
                    vec![]
                },
                subtitle_text: String::new(),
            });
        }

        Storyboard {
            total_duration_sec: target_duration_sec,
            shots,
        }
    }
}

impl Default for StoryboardPlanner {
    fn default() -> Self {
        Self::new()
    }
}

impl MaterialCurator {
    pub fn new() -> Self {
        Self
    }

    /// Curate materials for a storyboard.
    /// Returns paths to existing materials found in user's library,
    /// and generation prompts for materials that need AI generation.
    pub fn curate(&self, storyboard: &Storyboard, user_materials: &[String]) -> MaterialMap {
        let mut map = MaterialMap { shots: Vec::new() };

        for shot in &storyboard.shots {
            // Round-robin through user materials: shot 1 → material 0, shot 2 → material 1, ...
            let matched = if user_materials.is_empty() {
                None
            } else {
                user_materials.get((shot.shot_id as usize - 1) % user_materials.len())
            };

            if let Some(path) = matched {
                map.shots.push(MaterialEntry {
                    shot_id: shot.shot_id,
                    source: MaterialSource::User,
                    clip_path: Some(path.clone()),
                    generation_prompt: None,
                });
            } else {
                // Generate a prompt for AI generation
                let prompt = format!(
                    "{} shot, {}, cinematic lighting, {}",
                    shot.shot_type, shot.visual_description, "4K resolution"
                );
                map.shots.push(MaterialEntry {
                    shot_id: shot.shot_id,
                    source: MaterialSource::Generate,
                    clip_path: None,
                    generation_prompt: Some(prompt),
                });
            }
        }

        map
    }
}

impl Default for MaterialCurator {
    fn default() -> Self {
        Self::new()
    }
}

/// A complete storyboard.
#[derive(Debug, Clone)]
pub struct Storyboard {
    pub total_duration_sec: f64,
    pub shots: Vec<Shot>,
}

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

/// Material map: per-shot material assignment.
#[derive(Debug, Clone)]
pub struct MaterialMap {
    pub shots: Vec<MaterialEntry>,
}

#[derive(Debug, Clone)]
pub struct MaterialEntry {
    pub shot_id: u32,
    pub source: MaterialSource,
    pub clip_path: Option<String>,
    pub generation_prompt: Option<String>,
}

#[derive(Debug, Clone)]
pub enum MaterialSource {
    User,
    Library,
    Generate,
}

// LLM response types for deserialization
#[derive(Debug, serde::Deserialize)]
struct LlmStoryboard {
    total_duration_sec: f64,
    shots: Vec<LlmShot>,
}

#[derive(Debug, serde::Deserialize)]
struct LlmShot {
    shot_id: u32,
    duration_sec: f64,
    shot_type: String,
    visual_description: String,
    transition_from_previous: String,
    #[serde(default)]
    animation_cues: Vec<LlmAnimationCue>,
    #[serde(default)]
    subtitle_text: String,
}

#[derive(Debug, serde::Deserialize)]
struct LlmAnimationCue {
    time_sec: f64,
    animation: String,
    content: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("LLM not configured for storyboard planning")]
    LlmNotConfigured,

    #[error("LLM call failed: {0}")]
    LlmFailed(String),

    #[error("Serialization error: {0}")]
    Serialization(String),
}
