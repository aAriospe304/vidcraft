//! VidCraft Style Market: browse, download, upload, and remix .style files.
//!
//! Distribution: HTTP API (centralized, configurable base URL) + local cache.
//! The market server is optional — all other VidCraft features work offline.

use vidcraft_core::style::StyleProfile;

/// Build an HTTP client that never routes loopback URLs through a system proxy.
///
/// On Windows a system-wide proxy (Clash and friends) otherwise turns every
/// `http://127.0.0.1:7766` call into a 502.
pub(crate) fn http_client_for(base_url: &str) -> reqwest::Client {
    let host = base_url
        .split("://")
        .nth(1)
        .unwrap_or(base_url)
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    let loopback = host == "localhost" || host == "[::1]" || host.starts_with("127.");
    let builder = reqwest::Client::builder();
    if loopback {
        builder.no_proxy().build().unwrap_or_default()
    } else {
        builder.build().unwrap_or_default()
    }
}

/// Client for the VidCraft Style Market.
pub struct MarketClient {
    api_base_url: String,
    http: reqwest::Client,
}

/// A style listing from the marketplace.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct StyleListing {
    pub style_id: String,
    pub name: String,
    #[serde(default)]
    pub blogger_type: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub rating: f64,
    #[serde(default)]
    pub tags: Vec<String>,
}

impl MarketClient {
    /// Create a new market client.
    pub fn new(api_base_url: impl Into<String>) -> Self {
        let api_base_url: String = api_base_url.into();
        let http = http_client_for(&api_base_url);
        Self { api_base_url, http }
    }

    /// Search for styles by query string.
    pub async fn search(
        &self,
        query: &str,
        blogger_type: Option<&str>,
        limit: u32,
    ) -> Result<Vec<StyleListing>, MarketError> {
        let url = format!("{}/styles", self.api_base_url.trim_end_matches('/'));
        let mut req = self
            .http
            .get(&url)
            .query(&[("q", query), ("limit", &limit.to_string())]);
        if let Some(bt) = blogger_type {
            req = req.query(&[("blogger_type", bt)]);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| MarketError::Network(e.to_string()))?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(vec![]);
        }
        if !resp.status().is_success() {
            return Err(MarketError::Network(format!(
                "market returned {}",
                resp.status()
            )));
        }
        resp.json::<Vec<StyleListing>>()
            .await
            .map_err(|e| MarketError::Network(format!("bad response: {}", e)))
    }

    /// Download a .style file by ID.
    pub async fn download(&self, style_id: &str) -> Result<StyleProfile, MarketError> {
        let url = format!(
            "{}/styles/{}",
            self.api_base_url.trim_end_matches('/'),
            style_id
        );
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| MarketError::Network(e.to_string()))?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(MarketError::NotFound(style_id.into()));
        }
        if !resp.status().is_success() {
            return Err(MarketError::Network(format!(
                "market returned {}",
                resp.status()
            )));
        }
        let json = resp
            .text()
            .await
            .map_err(|e| MarketError::Network(e.to_string()))?;
        StyleProfile::from_json(&json)
            .map_err(|e| MarketError::Network(format!("invalid style: {}", e)))
    }

    /// Upload a new .style to the market.
    pub async fn upload(&self, profile: &StyleProfile) -> Result<String, MarketError> {
        let url = format!("{}/styles", self.api_base_url.trim_end_matches('/'));
        let body = profile
            .to_json()
            .map_err(|e| MarketError::Network(e.to_string()))?;
        let resp = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await
            .map_err(|e| MarketError::Network(e.to_string()))?;
        if !resp.status().is_success() {
            return Err(MarketError::Network(format!(
                "market returned {}",
                resp.status()
            )));
        }
        #[derive(serde::Deserialize)]
        struct UploadResp {
            style_id: String,
        }
        let parsed: UploadResp = resp
            .json()
            .await
            .map_err(|e| MarketError::Network(format!("bad response: {}", e)))?;
        Ok(parsed.style_id)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MarketError {
    #[error("Network error: {0}")]
    Network(String),

    #[error("Style not found: {0}")]
    NotFound(String),
}
