//! VidCraft CLI — command-line interface for all operations.
//!
//! Usage:
//!   vidcraft extract <video>           Extract .style from a reference video
//!   vidcraft generate <text>           Generate video from text + style
//!   vidcraft batch <style> <texts...>  Mass-produce videos from template style
//!   vidcraft market search <query>     Search the style marketplace
//!   vidcraft plugin install <path>     Install a WASM plugin

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "vidcraft", version, about = "Open-source video style extraction and generation engine")]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Path to config file (default: ~/.vidcraft/config.toml)
    #[arg(long, global = true)]
    config: Option<String>,

    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Extract a .style profile from a reference video
    Extract {
        /// Path to the reference video
        video: String,

        /// Output path for the .style file
        #[arg(short, long, default_value = "output.style")]
        output: String,

        /// Extraction depth: full, visual_only, template_only
        #[arg(long, default_value = "full")]
        depth: String,
    },

    /// Generate a video from text and a style
    Generate {
        /// Creative text (one sentence describing what to create)
        text: String,

        /// Path to a .style file
        #[arg(short, long)]
        style: String,

        /// Output video path
        #[arg(short, long, default_value = "output.mp4")]
        output: String,

        /// Target platform: douyin, bilibili, xiaohongshu, wechat, youtube, instagram
        #[arg(long, default_value = "douyin")]
        platform: String,

        /// Target duration in seconds
        #[arg(long)]
        duration: Option<f64>,
    },

    /// Mass-produce videos from a template style and batch text input
    Batch {
        /// Path to a template .style file
        #[arg(short, long)]
        style: String,

        /// Path to a text file (one video per line)
        #[arg(short, long)]
        texts: String,

        /// Output directory
        #[arg(short, long, default_value = "output/")]
        output: String,
    },

    /// Interact with the style marketplace
    Market {
        #[command(subcommand)]
        action: MarketAction,
    },

    /// Manage plugins
    Plugin {
        #[command(subcommand)]
        action: PluginAction,
    },
}

#[derive(Subcommand)]
enum MarketAction {
    /// Search for styles
    Search { query: String },
    /// Download a style by ID
    Download { id: String },
    /// Upload a style
    Upload { path: String },
}

#[derive(Subcommand)]
enum PluginAction {
    /// Install a plugin from a .wasm file
    Install { path: String },
    /// List installed plugins
    List,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .init();

    let cli = Cli::parse();

    if cli.verbose {
        // Already handled by EnvFilter if RUST_LOG is set
    }

    // Load configuration
    let config = vidcraft_core::VidCraftConfig::load()?;

    match cli.command {
        Commands::Extract { video, output, depth } => {
            tracing::info!("Extracting style from: {}", video);
            let analyzer = vidcraft_style::StyleAnalyzer::new();
            let depth = match depth.as_str() {
                "full" => vidcraft_style::ExtractionDepth::Full,
                "visual_only" => vidcraft_style::ExtractionDepth::VisualOnly,
                "template_only" => vidcraft_style::ExtractionDepth::TemplateOnly,
                _ => {
                    anyhow::bail!("Unknown extraction depth: {}. Use full, visual_only, or template_only", depth);
                }
            };
            let _profile = analyzer.extract(vidcraft_style::StyleExtractionConfig {
                video_path: video,
                user_hint: None,
                extraction_depth: depth,
            }).await?;

            // TODO: Save profile to output
            tracing::info!("Style extraction complete. TODO: save to {}", output);
        }

        Commands::Generate { text, style, output, platform: _, duration } => {
            tracing::info!("Generating video: '{}' with style: {}", text, style);

            let orchestrator = vidcraft_core::PipelineOrchestrator::new(config);
            let input = vidcraft_core::pipeline::PipelineInput {
                creative_text: text,
                reference_video: None,
                style_file: Some(style),
                user_materials: vec![],
                blogger_type: None,
                target_duration_sec: duration,
            };

            let result = orchestrator.run(input).await?;
            tracing::info!(
                "Generation complete. Style similarity: {:.2}%. Messages: {:?}",
                result.similarity_score * 100.0,
                result.messages
            );
            tracing::info!("TODO: Save video to {}", output);
        }

        Commands::Batch { style, texts, output } => {
            tracing::info!("Batch production with style: {}, texts: {}", style, texts);

            // Load style profile
            let json = std::fs::read_to_string(&style)?;
            let profile = vidcraft_core::StyleProfile::from_json(&json)?;

            let filler = vidcraft_template::TemplateFiller::new(&profile)?;

            // Read batch texts
            let text_content = std::fs::read_to_string(&texts)?;
            let items: Vec<_> = text_content
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|line| vidcraft_template::BatchItem {
                    text: line.to_string(),
                    metadata: std::collections::HashMap::new(),
                })
                .collect();

            tracing::info!("Filling template for {} items", items.len());
            let _results = filler.fill_batch(&items).await?;
            tracing::info!("Batch complete. TODO: save to {}", output);
        }

        Commands::Market { action } => {
            let client = vidcraft_market::MarketClient::new("https://market.vidcraft.dev/api/v1");
            match action {
                MarketAction::Search { query } => {
                    let _results = client.search(&query, None, 20).await?;
                    tracing::info!("TODO: display search results");
                }
                MarketAction::Download { id } => {
                    let _profile = client.download(&id).await?;
                    tracing::info!("TODO: save downloaded style");
                }
                MarketAction::Upload { path } => {
                    let json = std::fs::read_to_string(&path)?;
                    let profile = vidcraft_core::StyleProfile::from_json(&json)?;
                    let _id = client.upload(&profile).await?;
                    tracing::info!("TODO: show upload result");
                }
            }
        }

        Commands::Plugin { action } => {
            let runtime = vidcraft_plugins::PluginRuntime::new();
            match action {
                PluginAction::Install { path } => {
                    let _meta = runtime.load_plugin(&path)?;
                    tracing::info!("TODO: install plugin");
                }
                PluginAction::List => {
                    tracing::info!("TODO: list installed plugins");
                }
            }
        }
    }

    Ok(())
}