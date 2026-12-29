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
// clap builds its variants from CLI flags, so the size skew is inherent
#[allow(clippy::large_enum_variant)]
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

        /// Your own voiceover recording (wav/mp3/m4a…). Becomes the primary audio
        /// track and the music is ducked under it.
        #[arg(long)]
        voiceover: Option<String>,

        /// Cut picture on the beat of --bgm (音乐卡点)
        #[arg(long)]
        beat_sync: bool,

        /// Cut every N beats (implies --beat-sync). Default: derived from the style
        #[arg(long)]
        beats_per_cut: Option<u32>,

        /// Max seconds a shot boundary may move to land on a beat (default 0.12)
        #[arg(long)]
        snap: Option<f64>,

        /// Caption script: one line per spoken phrase (repeat the flag)
        #[arg(long = "line")]
        transcript: Vec<String>,

        /// Print the cut plan and exit without rendering
        #[arg(long)]
        cut_list: bool,

        /// Burn subtitles from a .srt file; its cue times also drive the cuts
        #[arg(long)]
        captions_file: Option<String>,

        /// Transcribe --voiceover with the configured ASR endpoint, write
        /// <output>.srt, and use it for the cuts + captions
        #[arg(long)]
        transcribe: bool,

        /// Spoken language for --transcribe (e.g. zh, en)
        #[arg(long)]
        lang: Option<String>,

        /// Force the cloud ASR endpoint instead of a local whisper model
        #[arg(long)]
        asr_api: bool,

        /// Speak this text with TTS and use it as the voiceover (no microphone
        /// needed). Combine with --transcribe for automatic captions.
        #[arg(long = "tts")]
        tts_text: Option<String>,

        /// Voice for --tts
        #[arg(long)]
        voice: Option<String>,

        /// Hardware encode with NVENC (falls back to x264 if unavailable)
        #[arg(long)]
        gpu: bool,

        /// Apply a .cube LUT instead of the measured style grade
        #[arg(long)]
        lut: Option<String>,

        /// Transition between shots: any FFmpeg xfade name
        /// (fade, wipeleft, wiperight, slideup, circleopen, circleclose, pixelize,
        ///  radial, smoothup, circlecrop, dissolve, fadeblack, fadewhite, hlslice…)
        #[arg(long)]
        transition: Option<String>,
    },

    /// Export a .cube 3D LUT baked from a style's colour profile
    Lut {
        /// Source .style file
        #[arg(short, long)]
        style: String,

        /// Output .cube path
        #[arg(short, long, default_value = "style.cube")]
        output: String,

        /// Lattice size (17 quick, 33 standard, 65 fine)
        #[arg(long, default_value_t = 33)]
        size: usize,
    },

    /// Speak text with the configured TTS (Edge TTS needs no key)
    Say {
        /// Text to speak
        text: String,

        /// Output audio path (mp3)
        #[arg(short, long, default_value = "narration.mp3")]
        output: String,

        /// Voice name, e.g. zh-CN-XiaoxiaoNeural / en-US-AriaNeural
        #[arg(long)]
        voice: Option<String>,
    },

    /// Split a stereo mix into approximate vocals + instrumental
    Separate {
        /// Stereo audio/video file
        audio: String,

        /// Output directory (default: alongside the input)
        #[arg(short, long)]
        out: Option<String>,
    },

    /// Transcribe an audio file to SubRip subtitles (Whisper-compatible API)
    Transcribe {
        /// Audio/video file to transcribe
        audio: String,

        /// Output .srt path (default: <audio>.srt)
        #[arg(short, long)]
        output: Option<String>,

        /// Spoken language (e.g. zh, en). Omit for auto-detect
        #[arg(long)]
        lang: Option<String>,

        /// Force the Whisper-compatible HTTP API instead of a local model
        #[arg(long)]
        api: bool,
    },

    /// Detect the beat grid (BPM + beat times) of a music track
    Beats {
        /// Audio or video file
        audio: String,

        /// Print every beat time instead of the first few
        #[arg(long)]
        all: bool,
    },

    /// Preview the cut plan for a voiceover / music pair, without rendering
    Cutlist {
        /// Music track (beat grid source)
        #[arg(long)]
        bgm: Option<String>,

        /// Voiceover recording (phrase source)
        #[arg(long)]
        voiceover: Option<String>,

        /// Target duration in seconds (default: the audio length)
        #[arg(long)]
        duration: Option<f64>,

        /// Cut every N beats
        #[arg(long)]
        beats_per_cut: Option<u32>,

        /// Preferred average shot length in seconds
        #[arg(long)]
        avg_shot: Option<f64>,

        /// Snap tolerance for voice boundaries, in seconds
        #[arg(long, default_value_t = 0.12)]
        snap: f64,

        /// Minimum shot length in seconds
        #[arg(long, default_value_t = 0.6)]
        min_shot: f64,

        /// Emit the plan as JSON
        #[arg(long)]
        json: bool,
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

    /// Interact with the style marketplace (or host one locally)
    Market {
        /// Market API base URL used by the client commands
        #[arg(long, default_value = "https://market.vidcraft.dev/api/v1")]
        server: String,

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
    /// Host a market from a directory of .style files
    Serve {
        /// Directory holding the .style files
        #[arg(short, long, default_value = "market-styles/")]
        dir: String,

        /// Port to listen on
        #[arg(short, long, default_value_t = 7766)]
        port: u16,

        /// Address to bind (127.0.0.1 keeps it local)
        #[arg(long, default_value = "127.0.0.1")]
        bind: String,

        /// Require this bearer token for uploads
        #[arg(long)]
        token: Option<String>,
    },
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
            for msg in &profile.messages {
                tracing::info!("  {}", msg);
            }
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
            voiceover,
            beat_sync,
            beats_per_cut,
            snap,
            transcript,
            cut_list,
            captions_file,
            transcribe,
            lang,
            asr_api,
            tts_text,
            voice,
            gpu,
            lut,
            transition,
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

            // --tts: no microphone needed — speak the script, then treat it exactly
            // like a recorded voiceover (VAD / ASR / captions all work on it).
            let mut voiceover = voiceover;
            if let Some(script) = tts_text.as_deref() {
                let tts_path = std::path::Path::new(&output).with_extension("voiceover.mp3");
                let tts_path = synth_to_file(&config, script, &tts_path, voice.as_deref()).await?;
                tracing::info!("Narration written: {}", tts_path.display());
                voiceover = Some(tts_path.to_string_lossy().to_string());
            }

            // --transcribe: turn the voiceover into an .srt next to the output and
            // feed it to the planner (same code path as an externally made .srt).
            let mut captions_file = captions_file;
            if transcribe {
                match voiceover.as_deref() {
                    Some(v) => {
                        let srt_path = std::path::Path::new(&output).with_extension("srt");
                        transcribe_to_srt(&config, v, &srt_path, lang.as_deref(), asr_api).await?;
                        tracing::info!("Subtitles written: {}", srt_path.display());
                        captions_file = Some(srt_path.to_string_lossy().to_string());
                    }
                    None => anyhow::bail!("--transcribe needs --voiceover <audio>"),
                }
            }

            // --cut-list: analyse, print the plan, render nothing.
            if cut_list {
                print_plan(
                    &bgm,
                    &voiceover,
                    duration,
                    beats_per_cut,
                    snap,
                    &captions_file,
                )?;
                return Ok(());
            }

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
                voiceover_path: voiceover,
                beat_sync: beat_sync || beats_per_cut.is_some(),
                beats_per_cut,
                snap_tolerance_sec: snap,
                transcript,
                captions_file,
                gpu,
                lut,
                transition,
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

        Commands::Say {
            text,
            output,
            voice,
        } => {
            let written = synth_to_file(
                &config,
                &text,
                std::path::Path::new(&output),
                voice.as_deref(),
            )
            .await?;
            println!("Speech written: {}", written.display());
        }

        Commands::Separate { audio, out } => {
            let out_dir = out.unwrap_or_else(|| {
                std::path::Path::new(&audio)
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .to_string_lossy()
                    .to_string()
            });
            let res = vidcraft_beat::separate_stereo(
                std::path::Path::new(&audio),
                std::path::Path::new(&out_dir),
            )?;
            println!("vocals      : {}", res.vocals.display());
            println!("instrumental: {}", res.instrumental.display());
            println!("channels    : {}", res.channels);
            println!("note        : centre/side isolation — good for ducking and rough beds,");
            println!("              not a neural separator (no Demucs/Spleeter model involved).");
        }

        Commands::Transcribe {
            audio,
            output,
            lang,
            api,
        } => {
            let out = output.unwrap_or_else(|| {
                std::path::Path::new(&audio)
                    .with_extension("srt")
                    .to_string_lossy()
                    .to_string()
            });
            transcribe_to_srt(
                &config,
                &audio,
                std::path::Path::new(&out),
                lang.as_deref(),
                api,
            )
            .await?;
            println!("Subtitles written: {}", out);
        }

        Commands::Lut {
            style,
            output,
            size,
        } => {
            let json = std::fs::read_to_string(&style)?;
            let profile = vidcraft_core::StyleProfile::from_json(&json)?;
            // measured through the real ffmpeg grade when ffmpeg is around
            let cube = vidcraft_composer::lut::style_to_cube_measured(&profile, size);
            std::fs::write(&output, cube)?;
            println!(
                "LUT written: {} ({}³ lattice from '{}')",
                output, size, profile.style_name
            );
            println!("  apply with: vidcraft generate … --lut {}", output);
        }

        Commands::Beats { audio, all } => {
            let grid = vidcraft_beat::beats(&audio)?;
            if !grid.is_usable() {
                println!("No stable tempo found in {}", audio);
                return Ok(());
            }
            println!("file       : {}", audio);
            println!("bpm        : {:.1}", grid.bpm);
            println!("interval   : {:.3}s", grid.interval_sec);
            println!("first beat : {:.3}s", grid.offset_sec);
            println!("beats      : {}", grid.beats.len());
            println!("confidence : {:.2}", grid.confidence);
            if all {
                for (i, b) in grid.beats.iter().enumerate() {
                    println!(
                        "  {:>4}  {:8.3}s{}",
                        i + 1,
                        b,
                        if i % grid.beats_per_bar as usize == 0 {
                            "  ← bar"
                        } else {
                            ""
                        }
                    );
                }
            } else {
                let head: Vec<String> = grid
                    .beats
                    .iter()
                    .take(8)
                    .map(|b| format!("{b:.2}s"))
                    .collect();
                println!("first few  : {}", head.join(" "));
                println!("hint       : --all prints every beat time");
            }
        }

        Commands::Cutlist {
            bgm,
            voiceover,
            duration,
            beats_per_cut,
            avg_shot,
            snap,
            min_shot,
            json,
        } => {
            let plan = build_plan(
                bgm.as_deref(),
                voiceover.as_deref(),
                duration,
                beats_per_cut,
                avg_shot,
                snap,
                min_shot,
            )?;
            if json {
                println!("{}", plan_to_json(&plan));
            } else {
                print_plan_table(&plan);
            }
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

        Commands::Market { server, action } => {
            let client = vidcraft_market::MarketClient::new(server.clone());
            match action {
                MarketAction::Serve {
                    dir,
                    port,
                    bind,
                    token,
                } => {
                    vidcraft_cli::market_server::serve(
                        &bind,
                        port,
                        std::path::PathBuf::from(dir),
                        token,
                    )
                    .await?;
                }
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

// ───────────────────────── beat-sync / cut plan helpers ─────────────────────

/// Analyse the supplied audio and build an edit plan.
#[allow(clippy::too_many_arguments)]
fn build_plan(
    bgm: Option<&str>,
    voiceover: Option<&str>,
    duration: Option<f64>,
    beats_per_cut: Option<u32>,
    avg_shot: Option<f64>,
    snap: f64,
    min_shot: f64,
) -> anyhow::Result<vidcraft_beat::EditPlan> {
    if bgm.is_none() && voiceover.is_none() {
        anyhow::bail!("nothing to plan: pass --bgm and/or --voiceover");
    }

    let grid = match bgm {
        Some(path) => {
            let g = vidcraft_beat::beats(path)?;
            if !g.is_usable() {
                eprintln!(
                    "warning: {} — tempo unclear ({:.1} BPM, confidence {:.2})",
                    path, g.bpm, g.confidence
                );
                None
            } else {
                Some(g)
            }
        }
        None => None,
    };

    let speech = match voiceover {
        Some(path) => {
            let s = vidcraft_beat::speech(path)?;
            if !s.is_usable() {
                eprintln!(
                    "warning: {} — no speech detected (speech ratio {:.2})",
                    path, s.speech_ratio
                );
                None
            } else {
                Some(s)
            }
        }
        None => None,
    };

    let total = duration
        .or_else(|| grid.as_ref().map(|g| g.duration_sec))
        .or_else(|| speech.as_ref().map(|s| s.duration_sec))
        .unwrap_or(8.0);

    let opts = vidcraft_beat::PlanOptions {
        duration_sec: Some(total),
        beats_per_cut,
        avg_shot_sec: avg_shot,
        min_shot_sec: min_shot,
        max_shot_sec: (avg_shot.unwrap_or(4.0) * 3.0).clamp(2.0, 12.0),
        snap_tolerance_sec: snap,
        transcript: Vec::new(),
    };

    let plan = match (grid.as_ref(), speech.as_ref()) {
        (Some(g), Some(s)) => vidcraft_beat::plan::plan_hybrid(g, s, &opts),
        (Some(g), None) => vidcraft_beat::plan::plan_beats(g, &opts),
        (None, Some(s)) => vidcraft_beat::plan::plan_voice(s, None, &opts),
        (None, None) => anyhow::bail!(
            "could not analyse either track well enough to plan cuts \
             (music tempo unclear and no speech detected)"
        ),
    };

    if !plan.is_usable() {
        anyhow::bail!("planner produced no shots: {:?}", plan.notes);
    }
    Ok(plan)
}

/// `generate --cut-list` convenience wrapper.
fn print_plan(
    bgm: &Option<String>,
    voiceover: &Option<String>,
    duration: Option<f64>,
    beats_per_cut: Option<u32>,
    snap: Option<f64>,
    captions_file: &Option<String>,
) -> anyhow::Result<()> {
    // A subtitle file is a plan source in its own right.
    if let Some(path) = captions_file.as_deref() {
        let cues = vidcraft_beat::read_srt(path)?;
        if !cues.is_empty() {
            let grid = match bgm.as_deref() {
                Some(b) => vidcraft_beat::beats(b).ok(),
                None => None,
            };
            let opts = vidcraft_beat::PlanOptions {
                duration_sec: duration,
                beats_per_cut,
                snap_tolerance_sec: snap.unwrap_or(0.12),
                ..Default::default()
            };
            let plan = vidcraft_beat::srt::plan_from_cues(&cues, grid.as_ref(), &opts);
            print_plan_table(&plan);
            return Ok(());
        }
    }
    let plan = build_plan(
        bgm.as_deref(),
        voiceover.as_deref(),
        duration,
        beats_per_cut,
        None,
        snap.unwrap_or(0.12),
        0.6,
    )?;
    print_plan_table(&plan);
    Ok(())
}

fn print_plan_table(plan: &vidcraft_beat::EditPlan) {
    println!("source     : {:?}", plan.source);
    if let Some(bpm) = plan.bpm {
        println!("bpm        : {:.1}", bpm);
    }
    println!("duration   : {:.2}s", plan.duration_sec);
    println!("shots      : {}", plan.shots.len());
    println!(
        "on beat    : {}/{} boundaries",
        plan.snapped_cuts,
        plan.shots.len().saturating_sub(1)
    );
    for note in &plan.notes {
        println!("note       : {}", note);
    }
    println!();
    println!("  #    start     end    length   beat  caption");
    for (span, caption) in plan.shots.iter().zip(plan.captions.iter()) {
        println!(
            "  {:<3}  {:7.2}s {:7.2}s  {:5.2}s  {:<5}  {}",
            span.index,
            span.start,
            span.end,
            span.duration(),
            if plan.bpm.is_some() { "·" } else { "-" },
            caption.text
        );
    }
}

fn plan_to_json(plan: &vidcraft_beat::EditPlan) -> serde_json::Value {
    serde_json::json!({
        "source": format!("{:?}", plan.source),
        "bpm": plan.bpm,
        "duration_sec": plan.duration_sec,
        "snapped_cuts": plan.snapped_cuts,
        "notes": plan.notes,
        "shots": plan.shots.iter().map(|s| serde_json::json!({
            "index": s.index, "start": s.start, "end": s.end, "duration": s.duration(),
        })).collect::<Vec<_>>(),
        "captions": plan.captions.iter().map(|c| serde_json::json!({
            "start": c.start, "end": c.end, "text": c.text,
        })).collect::<Vec<_>>(),
    })
}

/// Transcribe an audio file and write SubRip subtitles.
async fn transcribe_to_srt(
    config: &vidcraft_core::VidCraftConfig,
    audio: &str,
    out: &std::path::Path,
    lang: Option<&str>,
    force_api: bool,
) -> anyhow::Result<()> {
    let language = lang.unwrap_or("auto");

    // 1. Offline first: FFmpeg's whisper filter with a local ggml model.
    if !force_api {
        match vidcraft_beat::LocalAsr::discover(language) {
            Ok(asr) => {
                tracing::info!(
                    "Transcribing locally with {} (gpu: {})",
                    asr.model.display(),
                    asr.use_gpu
                );
                asr.transcribe_to_srt(std::path::Path::new(audio), out)
                    .map_err(|e| anyhow::anyhow!("local transcription failed: {e}"))?;
                return Ok(());
            }
            Err(e) => {
                tracing::info!("No local whisper model ({e}); trying the HTTP API");
            }
        }
    }

    // 2. Whisper-compatible HTTP endpoint (Whisper / Groq / local server).
    let gateway = vidcraft_ai_gateway::AiGateway::new(config.ai.clone());
    if !gateway.transcribe_available() {
        anyhow::bail!(
            "no way to transcribe: put a ggml-*.bin whisper model in D:/Tools/models/whisper \
             (or ~/.vidcraft/models) for the offline path, or set ai.asr.api_key (with \
             ai.asr.provider = \"teleai\" / \"openai\") for the cloud path"
        );
    }
    let transcript = gateway
        .transcribe_audio(std::path::Path::new(audio), lang)
        .await
        .map_err(|e| anyhow::anyhow!("transcription failed: {e}"))?;

    // Providers that only return plain text get evenly spread cues so the result
    // is still a valid, usable subtitle file.
    let cues = if transcript.segments.iter().all(|s| s.end <= s.start) {
        let duration = vidcraft_beat::beats(audio)
            .map(|g| g.duration_sec)
            .unwrap_or(0.0);
        let per = if transcript.segments.is_empty() {
            0.0
        } else {
            duration / transcript.segments.len() as f64
        };
        transcript
            .segments
            .iter()
            .enumerate()
            .map(|(i, s)| vidcraft_beat::SubtitleCue {
                start: i as f64 * per,
                end: (i + 1) as f64 * per,
                text: s.text.clone(),
            })
            .collect::<Vec<_>>()
    } else {
        transcript
            .segments
            .iter()
            .map(|s| vidcraft_beat::SubtitleCue {
                start: s.start,
                end: s.end,
                text: s.text.clone(),
            })
            .collect::<Vec<_>>()
    };

    if cues.is_empty() {
        anyhow::bail!("transcription produced no cues");
    }
    std::fs::write(out, vidcraft_beat::to_srt(&cues))?;
    Ok(())
}

/// Synthesise speech to a file with the configured TTS provider.
async fn synth_to_file(
    config: &vidcraft_core::VidCraftConfig,
    text: &str,
    out: &std::path::Path,
    voice: Option<&str>,
) -> anyhow::Result<std::path::PathBuf> {
    if text.trim().is_empty() {
        anyhow::bail!("--tts text is empty");
    }
    let mut ai = config.ai.clone();
    if let Some(v) = voice {
        ai.tts.voice = Some(v.to_string());
    }
    let gateway = vidcraft_ai_gateway::AiGateway::new(ai);
    let audio = gateway
        .text_to_speech(text)
        .await
        .map_err(|e| anyhow::anyhow!("tts failed: {e}"))?;
    // the provider decides the container (edge → mp3, SAPI → wav): keep the name honest
    let out_path = match out.extension().and_then(|e| e.to_str()) {
        Some(ext) if ext.eq_ignore_ascii_case(&audio.format) => out.to_path_buf(),
        _ => out.with_extension(&audio.format),
    };
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    std::fs::write(&out_path, &audio.audio_data)?;
    Ok(out_path)
}
