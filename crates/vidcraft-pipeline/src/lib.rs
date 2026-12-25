//! VidCraft Pipeline Orchestrator.
//!
//! Wires the engines together into the full generation pipeline:
//!   1. Style:      load .style / extract from reference video / default for blogger type
//!   2. Storyboard: LLM storyboard planner (or offline template fallback)
//!   3. Materials:  curate user materials, generate missing shots (AI image or placeholder)
//!   4. Animation:  build keyframe timeline from cues + style
//!   5. Compose:    color grade + concat + overlay + export
//!   6. Review:     re-analyze output video, compute style similarity score

use vidcraft_core::pipeline::{determine_mode, PipelineInput, PipelineMode, PipelineOutput};
use vidcraft_core::style::StyleProfile;
use vidcraft_core::VidCraftConfig;
use std::path::{Path, PathBuf};

/// The full pipeline orchestrator.
pub struct PipelineOrchestrator {
    config: VidCraftConfig,
}

impl PipelineOrchestrator {
    pub fn new(config: VidCraftConfig) -> Self {
        Self { config }
    }

    /// Determine the execution mode.
    pub fn determine_mode(&self, input: &PipelineInput) -> PipelineMode {
        determine_mode(&self.config, input)
    }

    /// Run the complete pipeline.
    pub async fn run(&self, input: PipelineInput) -> Result<PipelineOutput, PipelineError> {
        let mode = self.determine_mode(&input);
        let mut messages = vec![format!("Pipeline mode: {:?}", mode)];
        tracing::info!("Starting pipeline in {:?} mode", mode);

        let gateway = vidcraft_ai_gateway::AiGateway::new(self.config.ai.clone());

        // ── Step 1: Style ──────────────────────────────────────
        let style = self.resolve_style(&input, &gateway, &mut messages).await?;
        tracing::info!("Style ready: {} (confidence {:.2})", style.style_name, style.meta.overall_confidence);

        // ── Step 2: Storyboard ─────────────────────────────────
        let target_duration = input.target_duration_sec
            .unwrap_or_else(|| style.rhythm.avg_shot_duration_sec.max(2.0) * 12.0);
        let planner = vidcraft_content::StoryboardPlanner::new();
        let storyboard = planner.plan(&input.creative_text, &style, target_duration, Some(&gateway)).await?;
        tracing::info!("Storyboard: {} shots, {:.1}s", storyboard.shots.len(), storyboard.total_duration_sec);

        // ── Step 3: Materials ──────────────────────────────────
        let work_dir = std::env::temp_dir().join(format!("vidcraft_run_{}", std::process::id()));
        let material_dir = work_dir.join("materials");
        std::fs::create_dir_all(&material_dir)
            .map_err(|e| PipelineError::Io(format!("create material dir: {}", e)))?;

        let curator = vidcraft_content::MaterialCurator::new();
        let map = curator.curate(&storyboard, &input.user_materials);

        let mut shot_files: Vec<(u32, PathBuf, f64)> = Vec::new();
        for entry in &map.shots {
            let shot = storyboard.shots.iter().find(|s| s.shot_id == entry.shot_id).unwrap();
            let out = material_dir.join(format!("shot_{:03}.mp4", entry.shot_id));

            match &entry.clip_path {
                Some(path) if Path::new(path).exists() => {
                    // Copy user material to material dir
                    std::fs::copy(path, &out).map_err(|e| PipelineError::Io(format!("copy material: {}", e)))?;
                    shot_files.push((entry.shot_id, out, shot.duration_sec));
                }
                _ => {
                    // Generate a placeholder clip (solid color + description overlay)
                    let desc = entry.generation_prompt.as_deref().unwrap_or(&shot.visual_description);
                    generate_placeholder_clip(&out, desc, shot.duration_sec, &style)?;
                    shot_files.push((entry.shot_id, out, shot.duration_sec));
                }
            }
        }
        tracing::info!("Materials ready: {} shots", shot_files.len());

        // ── Step 4: Animation timeline ─────────────────────────
        let director = vidcraft_animation::AnimationDirector::new();
        let all_cues: Vec<vidcraft_core::AnimationCue> = storyboard.shots.iter()
            .flat_map(|s| s.animation_cues.iter())
            .cloned()
            .collect();
        let timeline = director.build_timeline(&all_cues, &style);
        tracing::info!("Animation timeline: {} elements", timeline.elements.len());

        // ── Step 5: Compose ────────────────────────────────────
        let composer = vidcraft_composer::Composer::new();
        let platform = input.platform.as_deref()
            .and_then(vidcraft_composer::ExportPlatform::from_str)
            .unwrap_or_else(|| vidcraft_composer::ExportPlatform::from_str(&style.platform.native_ratio)
                .unwrap_or(vidcraft_composer::ExportPlatform::Douyin));
        let export_config = platform.default_config();
        let out_path = Path::new(&input.output_path);

        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).ok();
            }
        }

        let bgm_path = input.bgm_path.as_deref().map(Path::new);
        let result = composer.compose(
            &style,
            &material_dir,
            &timeline,
            &export_config,
            bgm_path,
            out_path,
        ).await?;
        tracing::info!("Composed: {} ({} bytes)", result.output_path, result.file_size_bytes);

        // ── Step 6: Quality review (similarity) ────────────────
        let mut similarity = 0.0;
        let mut review_rounds = 0u32;
        match vidcraft_style::StyleAnalyzer::new().extract(
            vidcraft_style::StyleExtractionConfig {
                video_path: input.output_path.clone(),
                user_hint: None,
                extraction_depth: vidcraft_style::ExtractionDepth::VisualOnly,
                keyframe_count: 12,
            },
            None,
        ).await {
            Ok(generated) => {
                similarity = style.similarity_to(&generated);
                review_rounds = 1;
                messages.push(format!("Style similarity: {:.2}", similarity));
            }
            Err(e) => {
                messages.push(format!("Quality review skipped: {}", e));
            }
        }

        Ok(PipelineOutput {
            video_path: input.output_path.clone(),
            style_profile: style,
            similarity_score: similarity,
            review_rounds,
            messages,
        })
    }

    /// Resolve style from .style file / reference video / blogger type / default.
    async fn resolve_style(
        &self,
        input: &PipelineInput,
        gateway: &vidcraft_ai_gateway::AiGateway,
        messages: &mut Vec<String>,
    ) -> Result<StyleProfile, PipelineError> {
        if let Some(path) = &input.style_file {
            let json = std::fs::read_to_string(path)
                .map_err(|e| PipelineError::Style(format!("read style {}: {}", path, e)))?;
            let p = StyleProfile::from_json(&json)?;
            messages.push(format!("Style loaded from {}", path));
            return Ok(p);
        }

        if let Some(video) = &input.reference_video {
            match vidcraft_style::StyleAnalyzer::new().extract(
                vidcraft_style::StyleExtractionConfig {
                    video_path: video.clone(),
                    user_hint: None,
                    extraction_depth: vidcraft_style::ExtractionDepth::Full,
                    keyframe_count: 20,
                },
                Some(gateway),
            ).await {
                Ok(p) => {
                    messages.push(format!("Style extracted from {}", video));
                    return Ok(p);
                }
                Err(e) => messages.push(format!("Style extraction failed: {}; using default", e)),
            }
        }

        if let Some(bt) = &input.blogger_type {
            messages.push(format!("Using default style for {}", bt.display_name()));
            return Ok(StyleProfile::for_blogger_type(bt));
        }

        messages.push("Using generic default style".into());
        Ok(StyleProfile::new("default"))
    }
}

/// Generate a placeholder clip for shots without material:
/// solid dark background + the shot description as text (via FFmpeg).
fn generate_placeholder_clip(
    out: &Path,
    description: &str,
    duration_sec: f64,
    style: &StyleProfile,
) -> Result<(), PipelineError> {
    let dur = duration_sec.clamp(1.0, 15.0);
    let w = if style.composition.aspect_ratio == "9:16" { 720 } else { 1280 };
    let h = if style.composition.aspect_ratio == "9:16" { 1280 } else { 720 };

    // Escape text for drawtext filter
    let safe = description
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace(':', "\\:")
        .replace('%', "\\%")
        .replace('\n', " ");
    let text = if safe.chars().count() > 80 {
        format!("{}…", safe.chars().take(78).collect::<String>())
    } else {
        safe
    };

    let vf = format!(
        "drawtext={}text='{}':fontcolor=white:fontsize=28:x=(w-text_w)/2:y=(h-text_h)/2:line_spacing=8:box=1:boxcolor=black@0.4:boxborderw=12",
        vidcraft_composer::find_default_font()
            .map(|f| format!("fontfile='{}':", f.replace(':', "\\:")))
            .unwrap_or_default(),
        text
    );

    let status = std::process::Command::new("ffmpeg")
        .args(["-y", "-f", "lavfi", "-i"])
        .arg(format!("color=c=0x1a1a2e:s={}x{}:d={:.2}", w, h, dur))
        .args(["-vf", &vf])
        .args(["-r", "30", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-t"])
        .arg(format!("{:.2}", dur))
        .arg(out)
        .output()
        .map_err(|e| PipelineError::Ffmpeg(format!("placeholder gen: {}", e)))?;

    if !status.status.success() {
        // drawtext may not be available (no font); fall back to plain color
        let status2 = std::process::Command::new("ffmpeg")
            .args(["-y", "-f", "lavfi", "-i"])
            .arg(format!("color=c=0x1a1a2e:s={}x{}:d={:.2}", w, h, dur))
            .args(["-r", "30", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-t"])
            .arg(format!("{:.2}", dur))
            .arg(out)
            .output()
            .map_err(|e| PipelineError::Ffmpeg(format!("placeholder fallback: {}", e)))?;
        if !status2.status.success() {
            let stderr = String::from_utf8_lossy(&status2.stderr);
            return Err(PipelineError::Ffmpeg(format!("placeholder: {}", stderr)));
        }
    }
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error("Style error: {0}")]
    Style(String),

    #[error("Content error: {0}")]
    Content(#[from] vidcraft_content::ContentError),

    #[error("Composer error: {0}")]
    Composer(#[from] vidcraft_composer::ComposerError),

    #[error("Core error: {0}")]
    Core(#[from] vidcraft_core::VidCraftError),

    #[error("FFmpeg error: {0}")]
    Ffmpeg(String),

    #[error("I/O error: {0}")]
    Io(String),
}