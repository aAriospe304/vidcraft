//! VidCraft user configuration间.
//!
//! Reads from `~/.vidcraft/config.toml`. Contains AI API keys
//! (user-provided, never committed) and application settings.

use serde::{Deserialize, Serialize};

/// Root configuration for VidCraft.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VidCraftConfig {
    /// AI provider configurations.
    #[serde(default)]
    pub ai: AiConfig,

    /// Application settings.
    #[serde(default)]
    pub app: AppConfig,

    /// Export defaults.
    #[serde(default)]
    pub export: ExportConfig,
}

/// AI provider API configurations. All keys are user-provided.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AiConfig {
    /// LLM provider for reasoning tasks (storyboard, style fusion).
    #[serde(default)]
    pub llm: LlmProvider,
    /// Image generation provider.
    #[serde(default)]
    pub image: ImageProvider,
    /// Video generation provider.
    #[serde(default)]
    pub video: VideoProvider,
    /// Text-to-speech provider.
    #[serde(default)]
    pub tts: TtsProvider,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmProvider {
    /// Provider name: "openai", "claude", "deepseek", "local"
    #[serde(default = "default_llm_provider")]
    pub provider: String,
    /// API key (user fills this in).
    #[serde(default)]
    pub api_key: String,
    /// Model name.
    #[serde(default = "default_llm_model")]
    pub model: String,
    /// Base URL for custom endpoints (e.g. local llama.cpp).
    #[serde(default)]
    pub base_url: Option<String>,
}

fn default_llm_provider() -> String {
    "openai".into()
}
fn default_llm_model() -> String {
    "gpt-4o".into()
}

impl Default for LlmProvider {
    fn default() -> Self {
        Self {
            provider: default_llm_provider(),
            api_key: String::new(),
            model: default_llm_model(),
            base_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ImageProvider {
    #[serde(default = "default_image_provider")]
    pub provider: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_image_model")]
    pub model: String,
    #[serde(default)]
    pub base_url: Option<String>,
}

fn default_image_provider() -> String {
    "openai".into()
}
fn default_image_model() -> String {
    "dall-e-3".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VideoProvider {
    #[serde(default = "default_video_provider")]
    pub provider: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default = "default_video_model")]
    pub model: String,
}

fn default_video_provider() -> String {
    "runway".into()
}
fn default_video_model() -> String {
    "gen-3".into()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsProvider {
    /// "edge" is free and needs no key. "elevenlabs", "azure", "openai" need keys.
    #[serde(default = "default_tts_provider")]
    pub provider: String,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub voice: Option<String>,
}

fn default_tts_provider() -> String {
    "edge".into()
}

impl Default for TtsProvider {
    // Hand-written so the constructor agrees with the serde default: `edge`
    // needs no key, which is what makes `vidcraft say` work out of the box.
    fn default() -> Self {
        Self {
            provider: default_tts_provider(),
            api_key: String::new(),
            voice: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    /// Default output directory.
    #[serde(default = "default_output_dir")]
    pub output_dir: String,
    /// Language preference.
    #[serde(default = "default_lang")]
    pub language: String,
    /// Maximum concurrent pipeline tasks.
    #[serde(default = "default_concurrency")]
    pub max_concurrency: usize,
}

fn default_output_dir() -> String {
    "./output".into()
}
fn default_lang() -> String {
    "zh-CN".into()
}
fn default_concurrency() -> usize {
    4
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            output_dir: default_output_dir(),
            language: default_lang(),
            max_concurrency: default_concurrency(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportConfig {
    /// Default platform to export for.
    #[serde(default = "default_export_platform")]
    pub default_platform: String,
    /// Default video codec.
    #[serde(default = "default_codec")]
    pub codec: String,
    /// Default bitrate in Mbps.
    #[serde(default = "default_bitrate")]
    pub bitrate_mbps: f64,
}

fn default_export_platform() -> String {
    "douyin".into()
}
fn default_codec() -> String {
    "h264".into()
}
fn default_bitrate() -> f64 {
    6.0
}

impl Default for ExportConfig {
    fn default() -> Self {
        Self {
            default_platform: default_export_platform(),
            codec: default_codec(),
            bitrate_mbps: default_bitrate(),
        }
    }
}

impl VidCraftConfig {
    /// Load configuration from the default path: `~/.vidcraft/config.toml`,
    /// or from a custom path if provided.
    pub fn load() -> crate::Result<Self> {
        Self::load_from(None)
    }

    /// Load from an explicit path, falling back to `~/.vidcraft/config.toml`.
    pub fn load_from(explicit_path: Option<&str>) -> crate::Result<Self> {
        let config_path = if let Some(p) = explicit_path {
            std::path::PathBuf::from(p)
        } else {
            let config_dir = dirs::home_dir()
                .ok_or_else(|| {
                    crate::VidCraftError::Config("Cannot determine home directory".into())
                })?
                .join(".vidcraft");
            config_dir.join("config.toml")
        };

        if !config_path.exists() {
            tracing::warn!(
                "Config file not found at {}. Using defaults. Create it to configure AI API keys.",
                config_path.display()
            );
            return Ok(Self::default());
        }

        let content = std::fs::read_to_string(&config_path)
            .map_err(|e| crate::VidCraftError::Config(format!("Failed to read config: {}", e)))?;

        let config: Self = toml::from_str(&content)
            .map_err(|e| crate::VidCraftError::Config(format!("Failed to parse config: {}", e)))?;

        Ok(config)
    }

    /// Check if a given AI provider has its API key configured.
    pub fn has_llm_key(&self) -> bool {
        !self.ai.llm.api_key.is_empty() || self.ai.llm.provider == "local"
    }

    pub fn has_image_key(&self) -> bool {
        !self.ai.image.api_key.is_empty()
    }

    pub fn has_video_key(&self) -> bool {
        !self.ai.video.api_key.is_empty()
    }

    pub fn has_tts_key(&self) -> bool {
        !self.ai.tts.api_key.is_empty() || self.ai.tts.provider == "edge"
    }
}
