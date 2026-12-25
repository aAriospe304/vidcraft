//! VidCraft AI Gateway: unified API for LLM, image, video, and TTS providers.
//!
//! All providers are user-configured via `~/.vidcraft/config.toml`.
//! No API keys are baked in — the gateway routes calls to whatever
//! provider the user has configured.

use vidcraft_core::config::AiConfig;

/// The unified AI gateway.
pub struct AiGateway {
    config: AiConfig,
}

/// Response from an LLM completion request.
#[derive(Debug, Clone)]
pub struct LlmResponse {
    pub content: String,
    pub model: String,
    pub tokens_used: u64,
}

impl AiGateway {
    /// Create a new gateway with the given AI configuration.
    pub fn new(config: AiConfig) -> Self {
        Self { config }
    }

    /// Check if the LLM provider is configured and ready.
    pub fn llm_available(&self) -> bool {
        !self.config.llm.api_key.is_empty() || self.config.llm.provider == "local"
    }

    /// Check if the image generation provider is configured.
    pub fn image_available(&self) -> bool {
        !self.config.image.api_key.is_empty()
    }

    /// Check if the video generation provider is configured.
    pub fn video_available(&self) -> bool {
        !self.config.video.api_key.is_empty()
    }

    /// Check if TTS is available.
    pub fn tts_available(&self) -> bool {
        !self.config.tts.api_key.is_empty() || self.config.tts.provider == "edge"
    }

    /// Send a chat completion request to the configured LLM provider.
    ///
    /// Returns an error if the provider is not configured.
    pub async fn chat_completion(
        &self,
        system_prompt: &str,
        user_message: &str,
    ) -> Result<LlmResponse, AiGatewayError> {
        if !self.llm_available() {
            return Err(AiGatewayError::ProviderNotConfigured("llm".into()));
        }

        // TODO: Implement routing to OpenAI / Claude / DeepSeek / local
        tracing::info!(
            "LLM request to {}: system={}, user_len={}",
            self.config.llm.provider,
            system_prompt.len(),
            user_message.len()
        );

        Err(AiGatewayError::NotImplemented("chat_completion".into()))
    }
}

/// Errors from the AI gateway.
#[derive(Debug, thiserror::Error)]
pub enum AiGatewayError {
    #[error("AI provider '{0}' is not configured. Set API key in ~/.vidcraft/config.toml")]
    ProviderNotConfigured(String),

    #[error("API call failed: {0}")]
    ApiError(String),

    #[error("Not yet implemented: {0}")]
    NotImplemented(String),
}