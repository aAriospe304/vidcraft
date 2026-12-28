//! VidCraft CLI — command-line interface for all operations.
//!
//! Usage:
//!   vidcraft extract <video>             Extract .style from a reference video
//!   vidcraft generate "<text>" -s style  Generate video from text + style
//!   vidcraft batch -s style -t texts.txt Mass-produce videos from template style
//!   vidcraft presets [--out styles/]     Export the 64 built-in blogger-type preset styles
//!   vidcraft market search <query>       Search the style marketplace
//!   vidcraft plugin install <path>       Install a WASM plugin

use clap::{Parser, Subcommand};
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "vidcraft",
    version,
    about = "Open-source video style extraction and generation engine"
)]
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

        /// User-provided material files (video or image), repeatable
        #[arg(short, long, num_args = 1..)]
        materials: Vec<String>,

        /// Optional background music file
        #[arg(long)]
        bgm: Option<String>,

        /// Blogger type code hint (e.g. C1ImmersiveCooking)
        #[arg(long)]
        blogger_type: Option<String>,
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

    /// Start the local Web UI server (http://127.0.0.1:7765)
    Serve {
        /// Port to listen on (127.0.0.1 only)
        #[arg(short, long, default_value_t = 7765)]
        port: u16,
    },

    /// Export the built-in default .style presets for all 64 blogger types
    Presets {
        /// Directory to write the .style files to
        #[arg(short, long, default_value = "styles/")]
        out: String,
    },

    /// Mix style fields from a donor style into a base style (e.g. base rhythm + donor color)
    Mix {
        /// Base style file (keeps all fields not replaced)
        base: String,

        /// Donor style file (fields are copied from here)
        donor: String,

        /// Comma-separated fields to copy: color,rhythm,transitions,typography,audio,composition,camera,mood,branding,template
        #[arg(long, default_value = "color")]
        fields: String,

        /// Output path
        #[arg(short, long, default_value = "mixed.style")]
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
    Download {
        id: String,
        #[arg(short, long, default_value = "downloaded.style")]
        output: String,
    },
    /// Upload a style
    Upload { path: String },
}

#[derive(Subcommand)]
enum PluginAction {
    /// Install a plugin from a .wasm / .wat file
    Install { path: String },
    /// List installed plugins
    List,
    /// Execute a plugin in the wasmtime sandbox: transforms input text via the plugin
    Run {
        /// Path to the plugin .wasm/.wat file (or installed name)
        path: String,
        /// Input text (UTF-8; normally JSON)
        input: String,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let cli = Cli::parse();

    // Load configuration (respect --config)
    let config = vidcraft_core::VidCraftConfig::load_from(cli.config.as_deref())?;

    match cli.command {
        Commands::Extract {
            video,
            output,
            depth,
        } => {
            tracing::info!("Extracting style from: {}", video);
            let analyzer = vidcraft_style::StyleAnalyzer::new();
            let depth = match depth.as_str() {
                "full" => vidcraft_style::ExtractionDepth::Full,
                "visual_only" => vidcraft_style::ExtractionDepth::VisualOnly,
                "template_only" => vidcraft_style::ExtractionDepth::TemplateOnly,
                _ => {
                    anyhow::bail!(
                        "Unknown extraction depth: {}. Use full, visual_only, or template_only",
                        depth
                    );
                }
            };
            let is_template_only = matches!(depth, vidcraft_style::ExtractionDepth::TemplateOnly);
            let gateway = vidcraft_ai_gateway::AiGateway::new(config.ai.clone());
            let profile = analyzer
                .extract(
                    vidcraft_style::StyleExtractionConfig {
                        video_path: video.clone(),
                        user_hint: None,
                        extraction_depth: depth,
                        keyframe_count: 30,
                    },
                    Some(&gateway),
                )
                .await?;

            // For template_only depth, also run the dedicated template extractor
            let mut profile = profile;
            if is_template_only {
                let temp_dir =
                    std::env::temp_dir().join(format!("vidcraft_tpl_{}", std::process::id()));
                match vidcraft_template::TemplateExtractor::new()
                    .extract(&video, &temp_dir)
                    .await
                {
                    Ok(structure) => {
                        let mut triggers = std::collections::HashMap::new();
                        for t in &structure.animation_triggers {
                            triggers.insert(t.keyword.clone(), t.clone());
                        }
                        profile.template.is_template_based = true;
                        profile.template.structure = structure
                            .fixed_segments
                            .iter()
                            .map(|s| vidcraft_core::style::TemplateSegment {
                                name: s.name.clone(),
                                start_percent: s.start_percent,
                                end_percent: s.end_percent,
                                content_type: "segment".into(),
                                is_fixed: true,
                            })
                            .collect();
                        profile.template.animation_triggers = triggers;
                        profile.template.confidence = Some(0.7);
                        tracing::info!(
                            "Template structure: {} segments, {} triggers",
                            structure.fixed_segments.len(),
                            structure.animation_triggers.len()
                        );
                    }
                    Err(e) => tracing::warn!("Template extraction failed: {}", e),
                }
            }

            // Save .style file
            let json = profile.to_json()?;
            std::fs::write(&output, &json)?;
            tracing::info!("Style saved to: {}", output);
        }

        Commands::Generate {
            text,
            style,
            output,
            platform,
            duration,
            materials,
            bgm,
            blogger_type,
        } => {
            tracing::info!("Generating video: '{}' with style: {}", text, style);

            let bt = match blogger_type.as_deref() {
                Some(code) => {
                    let bt = vidcraft_core::BloggerType::from_code(code)
                        .ok_or_else(|| anyhow::anyhow!("Unknown blogger type code: {}", code))?;
                    Some(bt)
                }
                None => None,
            };

            let orchestrator = vidcraft_pipeline::PipelineOrchestrator::new(config.clone());
            let input = vidcraft_core::PipelineInput {
                creative_text: text,
                reference_video: None,
                style_file: Some(style),
                user_materials: materials,
                bgm_path: bgm,
                blogger_type: bt,
                target_duration_sec: duration,
                output_path: output.clone(),
                platform: Some(platform),
            };

            let result = orchestrator.run(input).await?;
            tracing::info!(
                "Generation complete: {} (style similarity: {:.1}%)",
                result.video_path,
                result.similarity_score * 100.0
            );
            for msg in &result.messages {
                tracing::info!("  {}", msg);
            }
        }

        Commands::Batch {
            style,
            texts,
            output,
        } => {
            tracing::info!("Batch production with style: {}, texts: {}", style, texts);

            let json = std::fs::read_to_string(&style)?;
            let profile = vidcraft_core::StyleProfile::from_json(&json)?;

            if !profile.template.is_template_based {
                anyhow::bail!(
                    "Style file is not template-based. Use a template-extracted .style file for batch production."
                );
            }

            let temp_dir =
                std::env::temp_dir().join(format!("vidcraft_batch_{}", std::process::id()));
            let filler = vidcraft_template::TemplateFiller::new(&profile, temp_dir)?;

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

            let export_config = vidcraft_composer::ExportPlatform::Douyin.default_config();
            let out_dir = std::path::Path::new(&output);
            std::fs::create_dir_all(out_dir)?;

            let results = filler.fill_batch(&items, out_dir, &export_config).await?;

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

        Commands::Serve { port } => {
            vidcraft_cli::web::serve(port, config).await?;
        }

        Commands::Presets { out } => {
            let out_dir = std::path::Path::new(&out);
            std::fs::create_dir_all(out_dir)?;
            let mut count = 0;
            for bt in vidcraft_core::BloggerType::all() {
                let profile = vidcraft_core::StyleProfile::for_blogger_type(bt);
                let filename = format!("{}.style", bt.code());
                let path = out_dir.join(&filename);
                std::fs::write(&path, profile.to_json()?)?;
                count += 1;
            }
            tracing::info!("Exported {} preset styles to {}", count, out_dir.display());
        }

        Commands::Mix {
            base,
            donor,
            fields,
            output,
        } => {
            let base_json = std::fs::read_to_string(&base)?;
            let donor_json = std::fs::read_to_string(&donor)?;
            let mut base_val: serde_json::Value = serde_json::from_str(&base_json)
                .map_err(|e| anyhow::anyhow!("invalid base style JSON: {}", e))?;
            let donor_val: serde_json::Value = serde_json::from_str(&donor_json)
                .map_err(|e| anyhow::anyhow!("invalid donor style JSON: {}", e))?;

            let mut copied = Vec::new();
            for field in fields
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
            {
                if let Some(v) = donor_val.get(field) {
                    base_val[field] = v.clone();
                    copied.push(field.to_string());
                } else {
                    tracing::warn!("Field '{}' not found in donor style", field);
                }
            }
            if let Some(name) = base_val.get_mut("style_name") {
                *name = serde_json::Value::String(format!(
                    "{} (mixed)",
                    name.as_str().unwrap_or("style")
                ));
            }
            std::fs::write(&output, serde_json::to_string_pretty(&base_val)?)?;
            tracing::info!(
                "Mixed {} field(s) from {} into {} -> {}",
                copied.len(),
                donor,
                base,
                output
            );
        }

        Commands::Market { action } => {
            let client = vidcraft_market::MarketClient::new("https://market.vidcraft.dev/api/v1");
            match action {
                MarketAction::Search { query } => {
                    let results = client.search(&query, None, 20).await?;
                    println!("Found {} styles:", results.len());
                    for r in &results {
                        println!(
                            "  [{:.1}★] {} ({}) — {} downloads — id: {}",
                            r.rating, r.name, r.blogger_type, r.downloads, r.style_id
                        );
                    }
                }
                MarketAction::Download { id, output } => {
                    let profile = client.download(&id).await?;
                    std::fs::write(&output, profile.to_json()?)?;
                    println!("Saved style '{}' to {}", profile.style_name, output);
                }
                MarketAction::Upload { path } => {
                    let json = std::fs::read_to_string(&path)?;
                    let profile = vidcraft_core::StyleProfile::from_json(&json)?;
                    let id = client.upload(&profile).await?;
                    println!("Uploaded style '{}' — id: {}", profile.style_name, id);
                }
            }
        }

        Commands::Plugin { action } => {
            let runtime = vidcraft_plugins::PluginRuntime::new();
            match action {
                PluginAction::Install { path } => {
                    let meta = runtime.install(&path)?;
                    println!(
                        "Installed plugin '{}' v{} ({:?})",
                        meta.name, meta.version, meta.plugin_type
                    );
                }
                PluginAction::List => {
                    let plugins = runtime.list()?;
                    println!("{} plugins installed:", plugins.len());
                    for p in plugins {
                        println!(
                            "  {} v{} — {:?} — {}",
                            p.name, p.version, p.plugin_type, p.description
                        );
                    }
                }
                PluginAction::Run { path, input } => {
                    // Allow passing an installed plugin name without extension
                    let resolved = if std::path::Path::new(&path).exists() {
                        path.clone()
                    } else {
                        let cand = runtime.plugins_dir().join(format!("{}.wasm", path));
                        if cand.exists() {
                            cand.to_string_lossy().to_string()
                        } else {
                            path.clone()
                        }
                    };
                    let out = runtime.execute(&resolved, &input)?;
                    println!("{}", out);
                }
            }
        }
    }

    Ok(())
}
