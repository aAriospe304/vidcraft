//! VidCraft Core: foundational types and configuration.
//!
//! This crate defines the shared data model used by all other VidCraft crates:
//! - `.style` file schema ([`style::StyleProfile`])
//! - 64 blogger type taxonomy ([`blogger::BloggerType`])
//! - Pipeline shared types ([`pipeline::PipelineInput`])
//! - Error types
//!
//! Full pipeline orchestration lives in the `vidcraft-pipeline` crate.

pub mod animation;
pub mod blogger;
pub mod config;
pub mod error;
pub mod pipeline;
pub mod style;

pub use animation::AnimationCue;
pub use blogger::BloggerType;
pub use config::VidCraftConfig;
pub use error::{Result, VidCraftError};
pub use pipeline::{PipelineInput, PipelineMode, PipelineOutput};
pub use style::StyleProfile;
