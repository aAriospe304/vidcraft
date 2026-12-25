//! VidCraft Plugin System: WASM plugin management.
//!
//! Five plugin types:
//! - StyleAnalyzer: custom style extraction algorithms
//! - Animation: custom animation effects
//! - Transition: custom transition effects
//! - Export: custom export configurations
//! - MaterialSource: custom material providers
//!
//! Plugins are `.wasm` binaries stored in `~/.vidcraft/plugins/`, each with a
//! JSON manifest describing name/version/type. The runtime verifies the WASM
//! magic header on install; full sandboxed execution is scheduled for a later
//! milestone (wasmtime integration).

use std::path::{Path, PathBuf};

/// The plugin runtime manager.
pub struct PluginRuntime {
    plugins_dir: PathBuf,
}

/// Types of plugins supported by VidCraft.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginType {
    StyleAnalyzer,
    Animation,
    Transition,
    Export,
    MaterialSource,
}

/// Metadata for a plugin (persisted as `<name>.plugin.json`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PluginMeta {
    pub name: String,
    pub version: String,
    pub plugin_type: PluginType,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
}

impl PluginRuntime {
    /// Create a runtime using the default directory `~/.vidcraft/plugins`.
    pub fn new() -> Self {
        let dir = dirs::home_dir()
            .map(|h| h.join(".vidcraft").join("plugins"))
            .unwrap_or_else(|| PathBuf::from(".vidcraft/plugins"));
        Self { plugins_dir: dir }
    }

    /// Create a runtime with a custom plugins directory.
    pub fn with_dir(dir: PathBuf) -> Self {
        Self { plugins_dir: dir }
    }

    /// Install a plugin from a `.wasm` file (copies it + writes the manifest).
    pub fn install(&self, wasm_path: &str) -> Result<PluginMeta, PluginError> {
        let src = Path::new(wasm_path);
        if !src.exists() {
            return Err(PluginError::NotFound(wasm_path.into()));
        }
        let bytes = std::fs::read(src).map_err(|e| PluginError::Io(e.to_string()))?;
        // Verify WASM magic header: 0x00 0x61 0x73 0x6D
        if bytes.len() < 4 || &bytes[..4] != b"\0asm" {
            return Err(PluginError::InvalidWasm("missing \\0asm magic header".into()));
        }

        std::fs::create_dir_all(&self.plugins_dir).map_err(|e| PluginError::Io(e.to_string()))?;

        let name = src.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("plugin")
            .to_string();

        let dest_wasm = self.plugins_dir.join(format!("{}.wasm", name));
        std::fs::write(&dest_wasm, &bytes).map_err(|e| PluginError::Io(e.to_string()))?;

        let meta = PluginMeta {
            name: name.clone(),
            version: "0.1.0".into(),
            plugin_type: PluginType::Animation,
            author: String::new(),
            description: String::new(),
        };
        let manifest_path = self.plugins_dir.join(format!("{}.plugin.json", name));
        std::fs::write(&manifest_path, serde_json::to_string_pretty(&meta).unwrap())
            .map_err(|e| PluginError::Io(e.to_string()))?;

        Ok(meta)
    }

    /// List installed plugins by scanning manifests in the plugins directory.
    pub fn list(&self) -> Result<Vec<PluginMeta>, PluginError> {
        let mut result = Vec::new();
        if !self.plugins_dir.exists() {
            return Ok(result);
        }
        for entry in std::fs::read_dir(&self.plugins_dir).map_err(|e| PluginError::Io(e.to_string()))? {
            let path = entry.map_err(|e| PluginError::Io(e.to_string()))?.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Ok(text) = std::fs::read_to_string(&path) {
                    if let Ok(meta) = serde_json::from_str::<PluginMeta>(&text) {
                        result.push(meta);
                    }
                }
            }
        }
        result.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(result)
    }

    /// Load and validate a plugin `.wasm` file (returns its manifest if present).
    pub fn load_plugin(&self, wasm_path: &str) -> Result<PluginMeta, PluginError> {
        let path = Path::new(wasm_path);
        if !path.exists() {
            return Err(PluginError::NotFound(wasm_path.into()));
        }
        let bytes = std::fs::read(path).map_err(|e| PluginError::Io(e.to_string()))?;
        if bytes.len() < 4 || &bytes[..4] != b"\0asm" {
            return Err(PluginError::InvalidWasm("missing \\0asm magic header".into()));
        }
        let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("plugin").to_string();
        let manifest = self.plugins_dir.join(format!("{}.plugin.json", name));
        if manifest.exists() {
            let text = std::fs::read_to_string(&manifest).map_err(|e| PluginError::Io(e.to_string()))?;
            if let Ok(meta) = serde_json::from_str::<PluginMeta>(&text) {
                return Ok(meta);
            }
        }
        Ok(PluginMeta {
            name,
            version: "0.1.0".into(),
            plugin_type: PluginType::Animation,
            author: String::new(),
            description: String::new(),
        })
    }
}

impl Default for PluginRuntime {
    fn default() -> Self { Self::new() }
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    NotFound(String),

    #[error("Invalid WASM plugin: {0}")]
    InvalidWasm(String),

    #[error("I/O error: {0}")]
    Io(String),
}