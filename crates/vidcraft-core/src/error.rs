//! Error types for VidCraft.

use thiserror::Error;

/// The unified error type for all VidCraft operations.
#[derive(Error, Debug)]
pub enum VidCraftError {
    /// I/O errors from file operations or FFmpeg.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization/deserialization errors.
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    /// YAML errors (config parsing).
    #[error("YAML error: {0}")]
    Yaml(#[from] serde_yaml::Error),

    /// A required AI API key is not configured.
    #[error(
        "AI API key not configured for provider '{provider}'. Set it in ~/.vidcraft/config.toml"
    )]
    ApiKeyMissing { provider: String },

    /// An AI API call failed.
    #[error("AI API call to '{provider}' failed: {message}")]
    ApiCallFailed { provider: String, message: String },

    /// Style extraction failed.
    #[error("Style extraction failed: {0}")]
    StyleExtraction(String),

    /// Content generation failed.
    #[error("Content generation failed: {0}")]
    ContentGeneration(String),

    /// A required file was not found.
    #[error("File not found: {0}")]
    FileNotFound(String),

    /// Invalid configuration.
    #[error("Invalid configuration: {0}")]
    Config(String),

    /// Video processing error.
    #[error("Video processing error: {0}")]
    VideoProcessing(String),

    /// A generic catch-all for other errors.
    #[error("{0}")]
    Other(String),
}

/// Convenience type alias for `Result<T, VidCraftError>`.
pub type Result<T> = std::result::Result<T, VidCraftError>;
