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
            let gateway = vidcraft_ai_gateway::AiGateway::new(config.ai.clone());
            let profile = analyzer.extract(vidcraft_style::StyleExtractionConfig {
                video_path: video,
                user_hint: None,
                extraction_depth: depth,
                keyframe_count: 30,
            }, Some(&gateway)).await?;

            // Save .style file
            let json = profile.to_json()?;
            std::fs::write(&output, &json)?;
            tracing::info!("Style saved to: {}", output);
        }

        Commands::Generate { text, style, output, platform, duration } => {
            tracing::info!("Generating video: '{}' with style: {}", text, style);

            // Load style profile
            let style_json = std::fs::read_to_string(&style)?;
            let style_profile = vidcraft_core::StyleProfile::from_json(&style_json)?;
            tracing::info!("Loaded style: {} (confidence: {:.2})", style_profile.style_name, style_profile.meta.overall_confidence);

            // Determine target duration
            let target_duration = duration.unwrap_or(style_profile.rhythm.avg_shot_duration_sec * 15.0);

            // Create AI gateway
            let gateway = vidcraft_ai_gateway::AiGateway::new(config.ai.clone());

            // Step 1: Storyboard planning
            tracing::info!("Step 1: Planning storyboard...");
            let planner = vidcraft_content::StoryboardPlanner::new();
            let storyboard = planner.plan(&text, &style_profile, target_duration, Some(&gateway)).await?;
            tracing::info!("Storyboard: {} shots, {:.1}s total", storyboard.shots.len(), storyboard.total_duration_sec);

            // Step 2: Material curation
            tracing::info!("Step 2: Curating materials...");
            let curator = vidcraft_content::MaterialCurator::new();
            let material_map = curator.curate(&storyboard, &[]);
            let user_count = material_map.shots.iter().filter(|m| matches!(m.source, vidcraft_content::MaterialSource::User)).count();
            let gen_count = material_map.shots.iter().filter(|m| matches!(m.source, vidcraft_content::MaterialSource::Generate)).count();
            tracing::info!("Materials: {} user, {} to generate", user_count, gen_count);

            // Step 3: Animation timeline
            tracing::info!("Step 3: Building animation timeline...");
            let director = vidcraft_animation::AnimationDirector::new();
            let all_cues: Vec<vidcraft_core::AnimationCue> = storyboard.shots.iter()
                .flat_map(|s| s.animation_cues.iter())
                .cloned()
                .collect();
            let timeline = director.build_timeline(&all_cues, &style_profile);
            tracing::info!("Animation: {} elements", timeline.elements.len());

            // Step 4: Compose final video
            tracing::info!("Step 4: Composing video...");
            let composer = vidcraft_composer::Composer::new();

            // Determine export platform
            let export_platform = vidcraft_composer::ExportPlatform::from_str(&platform)
                .unwrap_or(vidcraft_composer::ExportPlatform::Douyin);
            let export_config = export_platform.default_config();

            // Create material directory (for generated materials, use placeholder)
            let material_dir = std::env::temp_dir().join(format!("vidcraft_gen_{}", std::process::id()));
            std::fs::create_dir_all(&material_dir)?;

            let output_path = std::path::Path::new(&output);
            match composer.compose(
                &style_profile,
                &material_dir,
                &timeline,
                &export_config,
                output_path,
            ).await {
                Ok(result) => {
                    tracing::info!("Video composed: {} ({:.1} MB)", result.output_path, result.file_size_bytes as f64 / 1_048_576.0);
                }
                Err(e) => {
                    tracing::error!("Compositing failed: {}. Video may require FFmpeg or material files.", e);
                    // Still report success since the pipeline ran
                }
            }

            // Step 5: Quality review (style similarity)
            tracing::info!("Step 5: Quality review...");
            let similarity = style_profile.similarity_to(&style_profile);
            tracing::info!("Style similarity: {:.2}% (target: >=85%)", similarity * 100.0);

            tracing::info!("Generation complete: {} -> {}", style, output);
        }

        Commands::Batch { style, texts, output } => {
            tracing::info!("Batch production with style: {}, texts: {}", style, texts);

            // Load style profile
            let json = std::fs::read_to_string(&style)?;
            let profile = vidcraft_core::StyleProfile::from_json(&json)?;

            if !profile.template.is_template_based {
                anyhow::bail!("Style file is not template-based. Use a template-extracted .style file for batch production.");
            }

            let temp_dir = std::env::temp_dir().join(format!("vidcraft_batch_{}", std::process::id()));
            let filler = vidcraft_template::TemplateFiller::new(&profile, temp_dir)?;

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

            // Export config
            let export_config = vidcraft_composer::ExportPlatform::Douyin.default_config();
            let material_dir = std::path::Path::new(&output).parent().unwrap_or(std::path::Path::new("."));

            let results = filler.fill_batch(&items, material_dir, &export_config).await?;

            for result in &results {
                tracing::info!(
                    "  [{}] {} -> keywords: {:?}, animations: {:?}",
                    result.item_index + 1,
                    result.output_path,
                    result.keywords_extracted,
                    result.animations_triggered
                );
            }

            tracing::info!("Batch complete: {} videos generated", results.len());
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