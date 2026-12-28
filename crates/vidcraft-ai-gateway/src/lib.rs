//! VidCraft AI Gateway: unified API for LLM, image, video, and TTS providers.
//!
//! Routes calls to user-configured providers. Supports:
//! - OpenAI-compatible API (GPT-4, GPT-4o, DeepSeek, local llama.cpp)
//! - Anthropic Claude
//! - Edge TTS (free, no key needed)
//! - Runway / Kling / Wan for video generation

use serde::{Deserialize, Serialize};
use vidcraft_core::config::AiConfig;

/// The unified AI gateway.
pub struct AiGateway {
    config: AiConfig,
    http_client: reqwest::Client,
}

/// Response from an LLM completion request.
#[derive(Debug, Clone)]
pub struct LlmResponse {
    pub content: String,
    pub model: String,
    pub tokens_used: u64,
}

/// System message sent to the LLM.
#[derive(Debug, Clone)]
pub struct LlmRequest {
    pub system_prompt: String,
    pub user_message: String,
    pub temperature: f64,
    pub max_tokens: u32,
}

/// Result of an image generation request.
#[derive(Debug, Clone)]
pub struct ImageGenResponse {
    pub image_urls: Vec<String>,
    pub revised_prompt: Option<String>,
}

/// Result of a TTS request.
#[derive(Debug, Clone)]
pub struct TtsResponse {
    pub audio_data: Vec<u8>,
    pub format: String,
}

impl AiGateway {
    /// Create a new gateway with the given AI configuration.
    pub fn new(config: AiConfig) -> Self {
        Self {
            config,
            http_client: reqwest::Client::new(),
        }
    }

    // ── Capability checks ──────────────────────────────────────

    pub fn llm_available(&self) -> bool {
        !self.config.llm.api_key.is_empty() || self.config.llm.provider == "local"
    }

    pub fn image_available(&self) -> bool {
        !self.config.image.api_key.is_empty()
    }

    pub fn video_available(&self) -> bool {
        !self.config.video.api_key.is_empty()
    }

    pub fn tts_available(&self) -> bool {
        !self.config.tts.api_key.is_empty() || self.config.tts.provider == "edge"
    }

    // ── LLM Chat Completions ───────────────────────────────────

    /// Send a chat completion to the configured LLM provider.
    pub async fn chat_completion(
        &self,
        request: LlmRequest,
    ) -> Result<LlmResponse, AiGatewayError> {
        if !self.llm_available() {
            return Err(AiGatewayError::ProviderNotConfigured("llm".into()));
        }

        match self.config.llm.provider.as_str() {
            "openai" | "deepseek" => {
                self.openai_compatible_chat(&request, self.config.llm.api_key.as_str())
                    .await
            }
            "claude" => {
                self.claude_chat(&request, self.config.llm.api_key.as_str())
                    .await
            }
            "local" => self.local_chat(&request).await,
            other => Err(AiGatewayError::UnknownProvider(other.into())),
        }
    }

    /// Call an OpenAI-compatible API (OpenAI, DeepSeek, llama.cpp server, etc.).
    async fn openai_compatible_chat(
        &self,
        request: &LlmRequest,
        api_key: &str,
    ) -> Result<LlmResponse, AiGatewayError> {
        let base_url = self
            .config
            .llm
            .base_url
            .as_deref()
            .unwrap_or("https://api.openai.com/v1");

        #[derive(Serialize)]
        struct Message {
            role: String,
            content: String,
        }

        #[derive(Serialize)]
        struct ChatRequest {
            model: String,
            messages: Vec<Message>,
            temperature: f64,
            max_tokens: u32,
        }

        #[derive(Deserialize)]
        struct Choice {
            message: ChoiceMessage,
        }

        #[derive(Deserialize)]
        struct ChoiceMessage {
            content: String,
        }

        #[derive(Deserialize)]
        struct Usage {
            total_tokens: u64,
        }

        #[derive(Deserialize)]
        struct ChatResponse {
            model: String,
            choices: Vec<Choice>,
            usage: Usage,
        }

        let req_body = ChatRequest {
            model: self.config.llm.model.clone(),
            messages: vec![
                Message {
                    role: "system".into(),
                    content: request.system_prompt.clone(),
                },
                Message {
                    role: "user".into(),
                    content: request.user_message.clone(),
                },
            ],
            temperature: request.temperature,
            max_tokens: request.max_tokens,
        };

        let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
        let resp = self
            .http_client
            .post(&url)
            .header("Authorization", format!("Bearer {}", api_key))
            .header("Content-Type", "application/json")
            .json(&req_body)
            .send()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("HTTP request failed: {}", e)))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AiGatewayError::ApiError(format!(
                "API returned {}: {}",
                status, body
            )));
        }

        let chat_resp: ChatResponse = resp
            .json()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("Failed to parse response: {}", e)))?;

        let content = chat_resp
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();

        Ok(LlmResponse {
            content,
            model: chat_resp.model,
            tokens_used: chat_resp.usage.total_tokens,
        })
    }

    /// Call the Anthropic Claude API.
    async fn claude_chat(
        &self,
        request: &LlmRequest,
        api_key: &str,
    ) -> Result<LlmResponse, AiGatewayError> {
        #[derive(Serialize)]
        struct ClaudeMessage {
            role: String,
            content: String,
        }

        #[derive(Serialize)]
        struct ClaudeRequest {
            model: String,
            system: String,
            messages: Vec<ClaudeMessage>,
            max_tokens: u32,
            temperature: f64,
        }

        #[derive(Deserialize)]
        struct ClaudeContent {
            text: String,
        }

        #[derive(Deserialize)]
        struct ClaudeResponse {
            model: String,
            content: Vec<ClaudeContent>,
            usage: ClaudeUsage,
        }

        #[derive(Deserialize)]
        struct ClaudeUsage {
            output_tokens: u64,
        }

        let req_body = ClaudeRequest {
            model: self.config.llm.model.clone(),
            system: request.system_prompt.clone(),
            messages: vec![ClaudeMessage {
                role: "user".into(),
                content: request.user_message.clone(),
            }],
            max_tokens: request.max_tokens,
            temperature: request.temperature,
        };

        let resp = self
            .http_client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&req_body)
            .send()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("HTTP request failed: {}", e)))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AiGatewayError::ApiError(format!(
                "Claude API returned {}: {}",
                status, body
            )));
        }

        let claude_resp: ClaudeResponse = resp.json().await.map_err(|e| {
            AiGatewayError::ApiError(format!("Failed to parse Claude response: {}", e))
        })?;

        let text = claude_resp
            .content
            .first()
            .map(|c| c.text.clone())
            .unwrap_or_default();

        Ok(LlmResponse {
            content: text,
            model: claude_resp.model,
            tokens_used: claude_resp.usage.output_tokens,
        })
    }

    /// Call a local LLM server (llama.cpp, Ollama, etc.)
    async fn local_chat(&self, request: &LlmRequest) -> Result<LlmResponse, AiGatewayError> {
        let api_key = if self.config.llm.api_key.is_empty() {
            "not-needed"
        } else {
            self.config.llm.api_key.as_str()
        };

        // Local endpoints are usually OpenAI-compatible
        self.openai_compatible_chat(request, api_key).await
    }

    // ── JSON mode ──────────────────────────────────────────────

    /// Send a chat completion and parse the response as JSON.
    pub async fn chat_json<T: serde::de::DeserializeOwned>(
        &self,
        request: LlmRequest,
    ) -> Result<T, AiGatewayError> {
        let response = self.chat_completion(request).await?;
        // Try to extract JSON from the response (it may be wrapped in markdown code blocks)
        let json_str = extract_json(&response.content);
        serde_json::from_str(json_str).map_err(|e| {
            AiGatewayError::ApiError(format!(
                "Failed to parse JSON from LLM response: {}.\nRaw: {}",
                e,
                &response.content[..response.content.len().min(500)]
            ))
        })
    }

    // ── TTS ────────────────────────────────────────────────────

    /// Generate speech from text using the configured TTS provider.
    pub async fn text_to_speech(&self, text: &str) -> Result<TtsResponse, AiGatewayError> {
        if !self.tts_available() {
            return Err(AiGatewayError::ProviderNotConfigured("tts".into()));
        }

        match self.config.tts.provider.as_str() {
            "edge" => self.edge_tts(text).await,
            "openai" => self.openai_tts(text).await,
            _ => Err(AiGatewayError::UnknownProvider(
                self.config.tts.provider.clone(),
            )),
        }
    }

    // ── Image generation ───────────────────────────────────────

    /// Generate an image via the configured provider (OpenAI-compatible
    /// `/images/generations`). Returns raw image bytes (PNG).
    pub async fn generate_image(
        &self,
        prompt: &str,
        size: &str,
    ) -> Result<Vec<u8>, AiGatewayError> {
        if !self.image_available() {
            return Err(AiGatewayError::ProviderNotConfigured("image".into()));
        }
        let base_url = self
            .config
            .image
            .base_url
            .as_deref()
            .unwrap_or("https://api.openai.com/v1");

        #[derive(Serialize)]
        struct ImageReq<'a> {
            model: &'a str,
            prompt: &'a str,
            n: u32,
            size: &'a str,
            response_format: &'a str,
        }
        #[derive(Deserialize)]
        struct ImageData {
            b64_json: Option<String>,
            url: Option<String>,
        }
        #[derive(Deserialize)]
        struct ImageResp {
            data: Vec<ImageData>,
        }

        let req_body = ImageReq {
            model: &self.config.image.model,
            prompt,
            n: 1,
            size,
            response_format: "b64_json",
        };
        let url = format!("{}/images/generations", base_url.trim_end_matches('/'));
        let resp = self
            .http_client
            .post(&url)
            .header(
                "Authorization",
                format!("Bearer {}", self.config.image.api_key),
            )
            .header("Content-Type", "application/json")
            .json(&req_body)
            .send()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("image request failed: {}", e)))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AiGatewayError::ApiError(format!(
                "image API {}: {}",
                status, body
            )));
        }

        let parsed: ImageResp = resp
            .json()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("image response parse: {}", e)))?;
        let first = parsed
            .data
            .first()
            .ok_or_else(|| AiGatewayError::ApiError("empty image response".into()))?;

        if let Some(b64) = &first.b64_json {
            use base64::Engine;
            return base64::engine::general_purpose::STANDARD
                .decode(b64)
                .map_err(|e| AiGatewayError::ApiError(format!("b64 decode: {}", e)));
        }
        if let Some(u) = &first.url {
            let bytes = self
                .http_client
                .get(u)
                .send()
                .await
                .map_err(|e| AiGatewayError::ApiError(format!("image download: {}", e)))?
                .bytes()
                .await
                .map_err(|e| AiGatewayError::ApiError(format!("image bytes: {}", e)))?;
            return Ok(bytes.to_vec());
        }
        Err(AiGatewayError::ApiError("no image data in response".into()))
    }

    /// Free Microsoft Edge TTS (no API key needed).
    async fn edge_tts(&self, text: &str) -> Result<TtsResponse, AiGatewayError> {
        let voice = self
            .config
            .tts
            .voice
            .as_deref()
            .unwrap_or("zh-CN-XiaoxiaoNeural");

        // Edge TTS uses a simple SSML-based HTTP endpoint
        let ssml = format!(
            r#"<speak version="1.0" xmlns="http://www.w3.org/2001/10/synthesis" xml:lang="zh-CN"><voice name="{}">{}</voice></speak>"#,
            voice, text
        );

        let resp = self.http_client
            .post("https://speech.platform.bing.com/consumer/speech/synthesize/readaloud/edge/v1?TrustedClientToken=6A5AA1D4EAFF4E9FB37E23D68491D6F4".to_string())
            .header("Content-Type", "application/ssml+xml")
            .header("X-Microsoft-OutputFormat", "audio-24khz-48kbitrate-mono-mp3")
            .header("User-Agent", "Mozilla/5.0")
            .body(ssml)
            .send()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("Edge TTS request failed: {}", e)))?;

        if !resp.status().is_success() {
            return Err(AiGatewayError::ApiError(format!(
                "Edge TTS returned {}",
                resp.status()
            )));
        }

        let audio_data = resp
            .bytes()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("Failed to read TTS audio: {}", e)))?;

        Ok(TtsResponse {
            audio_data: audio_data.to_vec(),
            format: "mp3".into(),
        })
    }

    /// OpenAI TTS.
    async fn openai_tts(&self, text: &str) -> Result<TtsResponse, AiGatewayError> {
        #[derive(Serialize)]
        struct OpenAiTtsRequest {
            model: String,
            input: String,
            voice: String,
            response_format: String,
        }

        let req_body = OpenAiTtsRequest {
            model: "tts-1".into(),
            input: text.to_string(),
            voice: self.config.tts.voice.as_deref().unwrap_or("nova").into(),
            response_format: "mp3".into(),
        };

        let resp = self
            .http_client
            .post("https://api.openai.com/v1/audio/speech")
            .header(
                "Authorization",
                format!("Bearer {}", self.config.tts.api_key),
            )
            .header("Content-Type", "application/json")
            .json(&req_body)
            .send()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("OpenAI TTS request failed: {}", e)))?;

        if !resp.status().is_success() {
            return Err(AiGatewayError::ApiError(format!(
                "OpenAI TTS returned {}",
                resp.status()
            )));
        }

        let audio_data = resp
            .bytes()
            .await
            .map_err(|e| AiGatewayError::ApiError(format!("Failed to read TTS audio: {}", e)))?;

        Ok(TtsResponse {
            audio_data: audio_data.to_vec(),
            format: "mp3".into(),
        })
    }
}

/// Extract JSON from an LLM response that may be wrapped in markdown code blocks.
fn extract_json(text: &str) -> &str {
    let text = text.trim();

    // Try: ```json ... ```
    if let Some(inner) = text
        .strip_prefix("```json")
        .and_then(|s| s.strip_suffix("```"))
    {
        return inner.trim();
    }
    // Try: ``` ... ```
    if let Some(inner) = text.strip_prefix("```").and_then(|s| s.strip_suffix("```")) {
        return inner.trim();
    }
    // Return as-is
    text
}

#[derive(Debug, thiserror::Error)]
pub enum AiGatewayError {
    #[error("AI provider '{0}' is not configured. Set API key in ~/.vidcraft/config.toml")]
    ProviderNotConfigured(String),

    #[error("Unknown provider: {0}")]
    UnknownProvider(String),

    #[error("API call failed: {0}")]
    ApiError(String),
}
