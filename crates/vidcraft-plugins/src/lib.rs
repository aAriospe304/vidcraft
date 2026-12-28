//! VidCraft Plugin System: WASM plugin management + sandboxed execution (wasmtime).
//!
//! Five plugin types:
//! - StyleAnalyzer: custom style extraction algorithms
//! - Animation: custom animation effects
//! - Transition: custom transition effects
//! - Export: custom export configurations
//! - MaterialSource: custom material providers
//!
//! ## Plugin ABI (core wasm — no WASI, no imports)
//!
//! A plugin exports:
//! - `memory`             — the plugin's linear memory
//! - `vidcraft_alloc(i32) -> i32` — allocate `n` bytes, return pointer
//! - `vidcraft_process(i32, i32) -> i64` — transform `(ptr, len)` bytes; returns
//!   `(out_ptr << 32) | out_len`
//!
//! The host passes JSON text (UTF-8) and expects JSON text back.
//!
//! ## Sandbox
//! - fuel metering (`Config::consume_fuel`), default 10M fuel per call
//! - limited memory via `StoreLimits` (64 MB)
//! - no imports are provided → plugins cannot touch the filesystem or network

use std::path::{Path, PathBuf};

/// Plugin execution fuel per call.
const PLUGIN_FUEL: u64 = 10_000_000;
/// Memory limit for a plugin instance.
const PLUGIN_MEMORY_LIMIT: usize = 64 * 1024 * 1024;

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

    /// The plugins directory.
    pub fn plugins_dir(&self) -> &Path {
        &self.plugins_dir
    }

    /// Install a plugin from a `.wasm` or `.wat` file (compiles WAT, copies the
    /// wasm binary, validates it with wasmtime, and writes the manifest).
    pub fn install(&self, source_path: &str) -> Result<PluginMeta, PluginError> {
        let src = Path::new(source_path);
        if !src.exists() {
            return Err(PluginError::NotFound(source_path.into()));
        }
        let raw = std::fs::read(src).map_err(|e| PluginError::Io(e.to_string()))?;

        // Accept .wasm binaries or WAT text (compile WAT → wasm)
        let wasm_bytes: Vec<u8> = if raw.len() >= 4 && &raw[..4] == b"\0asm" {
            raw
        } else {
            wat::parse_bytes(&raw)
                .map_err(|e| PluginError::InvalidWasm(format!("not wasm / invalid wat: {}", e)))?
                .into_owned()
        };

        // Validate: compile with wasmtime (catches syntax/type errors early)
        validate_module(&wasm_bytes)?;

        std::fs::create_dir_all(&self.plugins_dir).map_err(|e| PluginError::Io(e.to_string()))?;

        let name = src
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("plugin")
            .to_string();

        let dest_wasm = self.plugins_dir.join(format!("{}.wasm", name));
        std::fs::write(&dest_wasm, &wasm_bytes).map_err(|e| PluginError::Io(e.to_string()))?;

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
        for entry in
            std::fs::read_dir(&self.plugins_dir).map_err(|e| PluginError::Io(e.to_string()))?
        {
            let path = entry.map_err(|e| PluginError::Io(e.to_string()))?.path();
            if path.extension().and_then(|e| e.to_str()) == Some("json")
                && let Ok(text) = std::fs::read_to_string(&path)
                && let Ok(meta) = serde_json::from_str::<PluginMeta>(&text)
            {
                result.push(meta);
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
        let wasm_bytes: Vec<u8> = if bytes.len() >= 4 && &bytes[..4] == b"\0asm" {
            bytes
        } else {
            wat::parse_bytes(&bytes)
                .map_err(|e| PluginError::InvalidWasm(format!("not wasm / invalid wat: {}", e)))?
                .into_owned()
        };
        validate_module(&wasm_bytes)?;

        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("plugin")
            .to_string();
        let manifest = self.plugins_dir.join(format!("{}.plugin.json", name));
        if manifest.exists() {
            let text =
                std::fs::read_to_string(&manifest).map_err(|e| PluginError::Io(e.to_string()))?;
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

    /// Execute a plugin inside a wasmtime sandbox.
    ///
    /// The plugin receives `input` (UTF-8 text — normally JSON) via its linear
    /// memory and returns the transformed text through `vidcraft_process`.
    /// Fuel and memory are capped; no imports are provided.
    pub fn execute(&self, wasm_path: &str, input: &str) -> Result<String, PluginError> {
        let path = Path::new(wasm_path);
        if !path.exists() {
            return Err(PluginError::NotFound(wasm_path.into()));
        }
        let raw = std::fs::read(path).map_err(|e| PluginError::Io(e.to_string()))?;

        let mut config = wasmtime::Config::new();
        config.consume_fuel(true);
        let engine = wasmtime::Engine::new(&config)
            .map_err(|e| PluginError::Runtime(format!("engine: {}", e)))?;

        // `Module::new` accepts both wasm binary and WAT text
        let module = wasmtime::Module::new(&engine, &raw)
            .map_err(|e| PluginError::InvalidWasm(e.to_string()))?;

        let limits = wasmtime::StoreLimitsBuilder::new()
            .memory_size(PLUGIN_MEMORY_LIMIT)
            .build();
        let mut store = wasmtime::Store::new(&engine, StoreState { limits });
        store.limiter(|s| &mut s.limits);
        store
            .set_fuel(PLUGIN_FUEL)
            .map_err(|e| PluginError::Runtime(format!("set_fuel: {}", e)))?;

        let instance = wasmtime::Instance::new(&mut store, &module, &[])
            .map_err(|e| PluginError::Trap(format!("instantiate: {}", e)))?;

        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| PluginError::MissingExport("memory".into()))?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&mut store, "vidcraft_alloc")
            .map_err(|_| PluginError::MissingExport("vidcraft_alloc".into()))?;
        let process = instance
            .get_typed_func::<(i32, i32), i64>(&mut store, "vidcraft_process")
            .map_err(|_| PluginError::MissingExport("vidcraft_process".into()))?;

        let input_bytes = input.as_bytes();
        let len = input_bytes.len() as i32;
        let ptr = alloc
            .call(&mut store, len)
            .map_err(|e| PluginError::Trap(format!("alloc: {}", e)))?;

        {
            let data = memory.data_mut(&mut store);
            let start = ptr as usize;
            let slice = data
                .get_mut(start..start + len as usize)
                .ok_or_else(|| PluginError::Trap("alloc out of bounds".into()))?;
            slice.copy_from_slice(input_bytes);
        }

        let ret = process
            .call(&mut store, (ptr, len))
            .map_err(|e| PluginError::Trap(format!("process: {}", e)))?;

        let out_ptr = ((ret as u64) >> 32) as usize;
        let out_len = ((ret as u64) & 0xFFFF_FFFF) as usize;
        let data = memory.data(&store);
        let slice = data
            .get(out_ptr..out_ptr.saturating_add(out_len))
            .ok_or_else(|| PluginError::Trap("result out of bounds".into()))?;

        String::from_utf8(slice.to_vec())
            .map_err(|e| PluginError::Trap(format!("result utf8: {}", e)))
    }
}

/// Store data holding the wasmtime resource limits.
struct StoreState {
    limits: wasmtime::StoreLimits,
}

/// Compile a wasm module with default config to validate it.
fn validate_module(wasm_bytes: &[u8]) -> Result<(), PluginError> {
    let engine = wasmtime::Engine::default();
    wasmtime::Module::new(&engine, wasm_bytes)
        .map(|_| ())
        .map_err(|e| PluginError::InvalidWasm(e.to_string()))
}

impl Default for PluginRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("Plugin not found: {0}")]
    NotFound(String),

    #[error("Invalid WASM plugin: {0}")]
    InvalidWasm(String),

    #[error("Missing export: {0}")]
    MissingExport(String),

    #[error("Plugin trap: {0}")]
    Trap(String),

    #[error("Runtime error: {0}")]
    Runtime(String),

    #[error("I/O error: {0}")]
    Io(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny WAT plugin: copies the input and appends " [wasm]".
    const APPEND_PLUGIN: &str = r#"
(module
  (memory (export "memory") 1)
  (global $bump (mut i32) (i32.const 1024))

  (func $alloc (param $size i32) (result i32)
    (local $p i32)
    (local.set $p (global.get $bump))
    (global.set $bump
      (i32.add (local.get $p)
               (i32.and (i32.add (local.get $size) (i32.const 15)) (i32.const -16))))
    (local.get $p))

  (func (export "vidcraft_alloc") (param $size i32) (result i32)
    (call $alloc (local.get $size)))

  (func (export "vidcraft_process") (param $ptr i32) (param $len i32) (result i64)
    (local $out i32)
    (local $i i32)
    (local.set $out (call $alloc (i32.add (local.get $len) (i32.const 8))))
    (block $done
      (loop $loop
        (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
        (i32.store8
          (i32.add (local.get $out) (local.get $i))
          (i32.load8_u (i32.add (local.get $ptr) (local.get $i))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $loop)))
    ;; append " [wasm]" (7 bytes)
    (i32.store8 (i32.add (local.get $out) (local.get $len)) (i32.const 32))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 1))) (i32.const 91))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 2))) (i32.const 119))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 3))) (i32.const 97))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 4))) (i32.const 115))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 5))) (i32.const 109))
    (i32.store8 (i32.add (local.get $out) (i32.add (local.get $len) (i32.const 6))) (i32.const 93))
    (i64.or
      (i64.shl (i64.extend_i32_u (local.get $out)) (i64.const 32))
      (i64.extend_i32_u (i32.add (local.get $len) (i32.const 7))))
  )
)"#;

    #[test]
    fn test_execute_append_plugin() {
        let tmp = std::env::temp_dir().join(format!("vidcraft_plugin_test_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let wasm_path = tmp.join("append.wasm");
        std::fs::write(&wasm_path, APPEND_PLUGIN).unwrap(); // wasmtime accepts WAT text

        let rt = PluginRuntime::with_dir(tmp.clone());
        let out = rt.execute(wasm_path.to_str().unwrap(), "hello").unwrap();
        assert_eq!(out, "hello [wasm]");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_install_wat_and_execute() {
        let tmp =
            std::env::temp_dir().join(format!("vidcraft_plugin_install_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let wat_path = tmp.join("append.wat");
        std::fs::write(&wat_path, APPEND_PLUGIN).unwrap();

        let rt = PluginRuntime::with_dir(tmp.join("store"));
        let meta = rt.install(wat_path.to_str().unwrap()).unwrap();
        assert_eq!(meta.name, "append");

        let installed = rt.plugins_dir().join("append.wasm");
        let out = rt
            .execute(installed.to_str().unwrap(), r#"{"a":1}"#)
            .unwrap();
        assert_eq!(out, r#"{"a":1} [wasm]"#);

        let list = rt.list().unwrap();
        assert_eq!(list.len(), 1);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_infinite_loop_hits_fuel_limit() {
        let wat = r#"
(module
  (memory (export "memory") 1)
  (func (export "vidcraft_alloc") (param $n i32) (result i32) (i32.const 0))
  (func (export "vidcraft_process") (param $p i32) (param $l i32) (result i64)
    (loop $l (br $l))
    (i64.const 0))
)"#;
        let tmp = std::env::temp_dir().join(format!("vidcraft_plugin_fuel_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let wasm_path = tmp.join("loop.wasm");
        std::fs::write(&wasm_path, wat).unwrap();

        let rt = PluginRuntime::with_dir(tmp.clone());
        let err = rt.execute(wasm_path.to_str().unwrap(), "x").unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("process"), "expected trap, got: {}", msg);

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
