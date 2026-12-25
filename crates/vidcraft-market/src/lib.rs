//! VidCraft Style Market: browse, download, upload, and remix .style files.
//!
//! Distribution: HTTP API (centralized) + IPFS (decentralized backup).

use vidcraft_core::style::StyleProfile;

/// Client for the VidCraft Style Market.
pub struct MarketClient {
    api_base_url: String,
}

/// A style listing from the marketplace.
#[derive(Debug, Clone)]
pub struct StyleListing {
    pub style_id: String,
    pub name: String,
    pub blogger_type: String,
    pub author: String,
    pub downloads: u64,
    pub rating: f64,
    pub tags: Vec<String>,
}

impl MarketClient {
    /// Create a new market client.
    pub fn new(api_base_url: impl Into<String>) -> Self {
        Self {
            api_base_url: api_base_url.into(),
        }
    }

    /// Search for styles by query string.
    pub async fn search(
        &self,
        _query: &str,
        _blogger_type: Option<&str>,
        _limit: u32,
    ) -> Result<Vec<StyleListing>, MarketError> {
        tracing::info!("Searching market for: {}", _query);

        // TODO: HTTP API call to style market
        Err(MarketError::NotImplemented)
    }

    /// Download a .style file by ID.
    pub async fn download(
        &self,
        _style_id: &str,
    ) -> Result<StyleProfile, MarketError> {
        tracing::info!("Downloading style: {}", _style_id);

        // TODO: Download .style JSON and parse
        Err(MarketError::NotImplemented)
    }

    /// Upload a new .style to the market.
    pub async fn upload(
        &self,
        _profile: &StyleProfile,
    ) -> Result<String, MarketError> {
        tracing::info!("Uploading style: {}", _profile.style_name);

        // TODO: Upload .style JSON to market API
        Err(MarketError::NotImplemented)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MarketError {
    #[error("Network error: {0}")]
    Network(String),

    #[error("Style not found: {0}")]
    NotFound(String),

    #[error("Not yet implemented")]
    NotImplemented,
}