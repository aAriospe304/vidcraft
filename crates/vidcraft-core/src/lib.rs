//! VidCraft Core: foundational types, configuration, and pipeline orchestration.
//!
//! This crate defines the shared data model used by all other VidCraft crates:
//! - `.style` file schema ([`style::StyleProfile`])
//! - 54 blogger type taxonomy ([`blogger::BloggerType`])
//! - Pipeline configuration and orchestration
//! - Error types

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
pub use pipeline::PipelineOrchestrator;
pub use style::StyleProfile;