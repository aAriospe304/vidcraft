//! VidCraft Pipeline Orchestrator.
//!
//! Wires the engines together into the full generation pipeline:
//!
//! 1. **Style** — load `.style` / extract from reference video / default for blogger type
//! 2. **Storyboard** — LLM storyboard planner (or offline template fallback)
//! 3. **Materials** — curate user materials (round-robin), generate missing shots
//!    (AI image if configured, otherwise placeholder clip)
//! 4. **Animation** — build keyframe timeline; shot cues are offset by the shot start,
//!    and shots without cues get cues from the blogger-type animation preset
//! 5. **Compose** — grade + trim to shot durations + transitions + overlay + export
//! 6. **Review** — re-analyze the output video, compute style similarity, and
//!    rework (adjust grade) up to 3 rounds when below 0.85

use std::path::{Path, PathBuf};
use vidcraft_core::VidCraftConfig;
use vidcraft_core::pipeline::{PipelineInput, PipelineMode, PipelineOutput, determine_mode};
use vidcraft_core::style::StyleProfile;

/// Similarity threshold for the quality review gate.
const REVIEW_THRESHOLD: f64 = 0.85;
/// Maximum compose/review rounds.
const MAX_REVIEW_ROUNDS: u32 = 3;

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
        tracing::info!(
            "Style ready: {} (confidence {:.2})",
            style.style_name,
            style.meta.overall_confidence
        );

        // ── Step 2: Storyboard (beat-synced / voice-led, or LLM) ──
        let target_duration = input
            .target_duration_sec
            .unwrap_or_else(|| style.rhythm.avg_shot_duration_sec.max(2.0) * 12.0);

        // 音乐卡点 / 配音驱动: build the cut plan first, then turn it into a
        // storyboard with exact shot lengths. Without a voiceover or a beat
        // request this is skipped entirely and the LLM planner runs as before.
        let sync = self.plan_edit(&input, &style, target_duration, &mut messages);
        let (edit_plan, grid) = sync;
        let storyboard = match edit_plan.as_ref().filter(|p| p.is_usable()) {
            Some(plan) => {
                messages.push(format!("Edit plan: {}", plan.summary()));
                for note in &plan.notes {
                    messages.push(format!("  · {}", note));
                }
                storyboard_from_plan(plan, &style, &input.creative_text)
            }
            None => {
                let planner = vidcraft_content::StoryboardPlanner::new();
                planner
                    .plan(
                        &input.creative_text,
                        &style,
                        target_duration,
                        Some(&gateway),
                    )
                    .await?
            }
        };
        tracing::info!(
            "Storyboard: {} shots, {:.1}s",
            storyboard.shots.len(),
            storyboard.total_duration_sec
        );

        // ── Step 3: Materials ──────────────────────────────────
        let work_dir = std::env::temp_dir().join(format!("vidcraft_run_{}", std::process::id()));
        let material_dir = work_dir.join("materials");
        let _ = std::fs::remove_dir_all(&material_dir);
        std::fs::create_dir_all(&material_dir)
            .map_err(|e| PipelineError::Io(format!("create material dir: {}", e)))?;

        let curator = vidcraft_content::MaterialCurator::new();
        let map = curator.curate(&storyboard, &input.user_materials);

        let mut shot_files: Vec<(u32, PathBuf, f64)> = Vec::new();
        let mut generated_images = 0u32;
        for entry in &map.shots {
            let shot = storyboard
                .shots
                .iter()
                .find(|s| s.shot_id == entry.shot_id)
                .unwrap();
            let out = material_dir.join(format!("shot_{:03}.mp4", entry.shot_id));

            match &entry.clip_path {
                Some(path) if Path::new(path).exists() => {
                    std::fs::copy(path, &out)
                        .map_err(|e| PipelineError::Io(format!("copy material: {}", e)))?;
                    shot_files.push((entry.shot_id, out, shot.duration_sec));
                }
                _ => {
                    let desc = entry
                        .generation_prompt
                        .as_deref()
                        .unwrap_or(&shot.visual_description);
                    // Try AI image generation first (needs an image API key)
                    let mut used_ai = false;
                    if gateway.image_available() {
                        let img_path = material_dir.join(format!("shot_{:03}.png", entry.shot_id));
                        match gateway.generate_image(desc, "1024x1024").await {
                            Ok(bytes) if !bytes.is_empty() => {
                                if std::fs::write(&img_path, &bytes).is_ok() {
                                    shot_files.push((entry.shot_id, img_path, shot.duration_sec));
                                    generated_images += 1;
                                    used_ai = true;
                                }
                            }
                            Err(e) => tracing::warn!("AI image generation failed: {}", e),
                            _ => {}
                        }
                    }
                    if !used_ai {
                        generate_placeholder_clip(&out, desc, shot.duration_sec, &style)?;
                        shot_files.push((entry.shot_id, out, shot.duration_sec));
                    }
                }
            }
        }
        if generated_images > 0 {
            messages.push(format!(
                "AI generated {} images for missing shots",
                generated_images
            ));
        }
        tracing::info!(
            "Materials ready: {} shots ({} AI images)",
            shot_files.len(),
            generated_images
        );

        // ── Step 4: Animation timeline ─────────────────────────
        // Cues from the storyboard are per-shot relative times — offset by the
        // cumulative shot duration. Shots without cues get cues from the
        // blogger-type animation preset.
        let director = vidcraft_animation::AnimationDirector::new();
        let preset =
            vidcraft_animation::presets::preset_for_blogger_code(&style.blogger_type.primary)
                .unwrap_or_else(vidcraft_animation::presets::default_preset);
        let mut all_cues = build_timeline_cues(&storyboard, preset);

        // Subtitle cues come straight from the plan, so the burned text matches
        // the spoken phrase windows exactly (a .srt, an ASR run or the VAD).
        if let Some(plan) = edit_plan.as_ref() {
            let mut subs = 0usize;
            // Prefer the dedicated subtitle track: several cues may live inside a
            // single shot and all of them must be burned.
            let source: &[vidcraft_beat::Caption] = if plan.subtitles.is_empty() {
                &plan.captions
            } else {
                &plan.subtitles
            };
            for cap in source {
                let text = cap.text.trim();
                if text.is_empty() || cap.end <= cap.start {
                    continue;
                }
                all_cues.push(vidcraft_core::AnimationCue {
                    time_sec: cap.start,
                    animation: "subtitle_hold".into(),
                    content: text.to_string(),
                    duration_sec: Some((cap.end - cap.start).max(0.4)),
                });
                subs += 1;
            }
            if subs > 0 {
                messages.push(format!("{subs} subtitle cue(s) burned from the plan"));
            }
        }
        // Beat-sync also drives the animation: every cue slides onto the nearest
        // beat so text pops with the music instead of drifting.
        if style.rhythm.beat_sync.pulse
            && let Some(grid) = grid.as_ref().filter(|g| g.is_usable())
        {
            let moved = snap_cues_to_beats(
                &mut all_cues,
                grid,
                style.rhythm.beat_sync.snap_tolerance_sec,
            );
            if moved > 0 {
                messages.push(format!("{moved} animation cue(s) snapped to the beat grid"));
            }
        }
        let timeline = director.build_timeline(&all_cues, &style);
        tracing::info!(
            "Animation timeline: {} elements (preset: {})",
            timeline.elements.len(),
            preset.name
        );

        // ── Step 5+6: Compose + quality review loop ────────────
        let composer = vidcraft_composer::Composer::new();
        let platform = input
            .platform
            .as_deref()
            .and_then(vidcraft_composer::ExportPlatform::from_str)
            .unwrap_or_else(|| {
                vidcraft_composer::ExportPlatform::from_str(&style.platform.native_ratio)
                    .unwrap_or(vidcraft_composer::ExportPlatform::Douyin)
            });
        let mut export_config = platform.default_config();
        // Output overrides travel with the request, not the style.
        export_config.gpu = input.gpu;
        export_config.lut = input.lut.as_deref().map(PathBuf::from);
        export_config.transition = input.transition.clone();
        let out_path = Path::new(&input.output_path);

        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).ok();
        }

        let shot_durations: Vec<f64> = shot_files.iter().map(|(_, _, d)| *d).collect();
        let bgm_path = input.bgm_path.as_deref().map(Path::new);
        let voice_path = input
            .voiceover_path
            .as_deref()
            .map(Path::new)
            .filter(|p| p.exists());
        let audio_bed = match voice_path {
            Some(v) => vidcraft_composer::AudioBed::voice(v, bgm_path),
            None => vidcraft_composer::AudioBed::music(bgm_path),
        };
        if audio_bed.voiceover.is_some() {
            messages
                .push("Voiceover: mixed as the primary track, music ducked under speech".into());
        }

        let mut current_style = style.clone();
        let mut similarity = 0.0f64;
        let mut review_rounds = 0u32;
        let mut best_sim = 0.0f64;
        let mut best_style = style.clone();

        loop {
            let result = composer
                .compose_with_audio(
                    &current_style,
                    &material_dir,
                    &shot_durations,
                    &timeline,
                    &export_config,
                    audio_bed,
                    out_path,
                )
                .await?;
            review_rounds += 1;
            tracing::info!(
                "Compose round {}: {} ({:.1}s, {} bytes)",
                review_rounds,
                result.output_path,
                result.duration_sec,
                result.file_size_bytes
            );

            match vidcraft_style::StyleAnalyzer::new()
                .extract(
                    vidcraft_style::StyleExtractionConfig {
                        video_path: input.output_path.clone(),
                        user_hint: None,
                        extraction_depth: vidcraft_style::ExtractionDepth::VisualOnly,
                        keyframe_count: 12,
                    },
                    None,
                )
                .await
            {
                Ok(generated) => {
                    similarity = current_style.similarity_to(&generated);
                    messages.push(format!(
                        "Review round {}: similarity {:.2}",
                        review_rounds, similarity
                    ));
                    if similarity > best_sim {
                        best_sim = similarity;
                        best_style = current_style.clone();
                    }
                    if best_sim >= REVIEW_THRESHOLD || review_rounds >= MAX_REVIEW_ROUNDS {
                        break;
                    }
                    // Rework: damped nudge of saturation / contrast toward the measured gap
                    let sat_t = current_style.color.saturation;
                    let sat_m = generated.color.saturation;
                    current_style.color.saturation =
                        (sat_t + 0.5 * (sat_t - sat_m)).clamp(0.0, 1.0);
                    let con_t = current_style.color.contrast;
                    let con_m = generated.color.contrast;
                    current_style.color.contrast = (con_t + 0.5 * (con_t - con_m)).clamp(0.1, 1.0);
                    tracing::info!(
                        "Similarity {:.2} < {:.2}: adjusting grade (sat {:.2}→{:.2}, contrast {:.2}→{:.2})",
                        similarity,
                        REVIEW_THRESHOLD,
                        sat_t,
                        current_style.color.saturation,
                        con_t,
                        current_style.color.contrast
                    );
                }
                Err(e) => {
                    messages.push(format!("Quality review skipped: {}", e));
                    break;
                }
            }
        }

        // If an earlier round scored best, re-compose once with that style so the
        // delivered video matches the reported (best) similarity.
        if review_rounds > 1
            && best_sim > similarity
            && let Ok(_) = composer
                .compose_with_audio(
                    &best_style,
                    &material_dir,
                    &shot_durations,
                    &timeline,
                    &export_config,
                    audio_bed,
                    out_path,
                )
                .await
        {
            similarity = best_sim;
            messages.push(format!(
                "Reverted to best round output (similarity {:.2})",
                similarity
            ));
        }

        Ok(PipelineOutput {
            video_path: input.output_path.clone(),
            style_profile: style,
            similarity_score: similarity,
            review_rounds,
            messages,
            edit_plan: edit_plan.as_ref().map(|p| {
                serde_json::json!({
                    "source": format!("{:?}", p.source),
                    "duration_sec": p.duration_sec,
                    "bpm": p.bpm,
                    "snapped_cuts": p.snapped_cuts,
                    "shots": p.shots.iter().map(|s| serde_json::json!({
                        "index": s.index,
                        "start": s.start,
                        "end": s.end,
                        "duration": s.duration(),
                    })).collect::<Vec<_>>(),
                    "captions": p.captions.iter().map(|c| serde_json::json!({
                        "start": c.start, "end": c.end, "text": c.text,
                    })).collect::<Vec<_>>(),
                    "subtitles": p.subtitles.iter().map(|c| serde_json::json!({
                        "start": c.start, "end": c.end, "text": c.text,
                    })).collect::<Vec<_>>(),
                    "notes": p.notes,
                })
            }),
        })
    }

    /// Build the beat-sync / voiceover edit plan for this run.
    ///
    /// Returns the plan (when one is usable) and the beat grid (used later to
    /// snap animation cues). Everything here is offline analysis.
    fn plan_edit(
        &self,
        input: &PipelineInput,
        style: &StyleProfile,
        target_duration: f64,
        messages: &mut Vec<String>,
    ) -> (
        Option<vidcraft_beat::EditPlan>,
        Option<vidcraft_beat::BeatGrid>,
    ) {
        let voice = input
            .voiceover_path
            .as_deref()
            .map(Path::new)
            .filter(|p| p.exists());
        let music = input
            .bgm_path
            .as_deref()
            .map(Path::new)
            .filter(|p| p.exists());
        let beat_requested = input.beat_sync || style.rhythm.beat_sync.enabled;

        if voice.is_none() && !beat_requested {
            return (None, None);
        }

        // ── beat grid from the music ──
        let grid = match music {
            Some(m) => match vidcraft_beat::beats(m) {
                Ok(g) if g.is_usable() => {
                    messages.push(format!(
                        "Beat grid: {:.1} BPM, confidence {:.2}, {} beats",
                        g.bpm,
                        g.confidence,
                        g.beats.len()
                    ));
                    Some(g)
                }
                Ok(g) => {
                    messages.push(format!(
                        "Beat detection weak ({:.1} BPM, confidence {:.2}) — falling back",
                        g.bpm, g.confidence
                    ));
                    None
                }
                Err(e) => {
                    messages.push(format!("Beat detection failed: {e}"));
                    None
                }
            },
            None if beat_requested => {
                messages.push("Beat sync requested but no music track was supplied".into());
                None
            }
            None => None,
        };

        // ── speech spans from the creator's voiceover ──
        let speech = match voice {
            Some(v) => match vidcraft_beat::speech(v) {
                Ok(t) if t.is_usable() => {
                    messages.push(format!(
                        "Voiceover: {:.1}s of speech in {} phrase(s), longest pause {:.2}s",
                        t.speech_sec,
                        t.spans.len(),
                        t.longest_gap_sec
                    ));
                    Some(t)
                }
                Ok(t) => {
                    messages.push(format!(
                        "Voiceover analysed but no speech found ({:.2}s speech ratio) — check the recording level",
                        t.speech_ratio
                    ));
                    None
                }
                Err(e) => {
                    messages.push(format!("Voiceover analysis failed: {e}"));
                    None
                }
            },
            None => None,
        };

        // A subtitle file wins: its cue times are already what the creator wants
        // the picture and the captions to follow.
        let cues = match input.captions_file.as_deref().map(Path::new) {
            Some(path) => match vidcraft_beat::read_srt(path) {
                Ok(cues) if !cues.is_empty() => {
                    messages.push(format!(
                        "Subtitles: {} cues from {}",
                        cues.len(),
                        path.display()
                    ));
                    Some(cues)
                }
                Ok(_) => {
                    messages.push(format!(
                        "Subtitle file {} has no usable cues",
                        path.display()
                    ));
                    None
                }
                Err(e) => {
                    messages.push(format!("Subtitle file failed to load: {e}"));
                    None
                }
            },
            None => None,
        };

        // Narration decides the length: padding a 4 s voiceover out to a requested
        // 8 s only buys silence, and one long shot throws the beat sync away. Round
        // up to the next bar so the ending lands musically.
        let narrated = {
            // the VAD track reports speech content, not file length; the file is what
            // the renderer actually mixes, so trust ffprobe when a voiceover exists
            let voice_end = input
                .voiceover_path
                .as_deref()
                .and_then(probe_duration_sec)
                .or_else(|| speech.as_ref().map(|s| s.duration_sec))
                .map(|d| d + 0.25);
            let cue_end = cues.as_ref().and_then(|c| c.last().map(|x| x.end + 0.25));
            match (voice_end, cue_end) {
                (Some(v), Some(c)) => Some(v.min(c)),
                (v, c) => v.or(c),
            }
        };
        let duration = match narrated {
            Some(d) => {
                // end the video where the narration ends; only the music length caps it
                let music = grid.as_ref().map(|g| g.duration_sec).unwrap_or(f64::MAX);
                d.min(music)
            }
            None => input
                .target_duration_sec
                .or_else(|| grid.as_ref().map(|g| g.duration_sec))
                .unwrap_or(target_duration),
        };

        let opts = vidcraft_beat::PlanOptions {
            duration_sec: Some(duration),
            beats_per_cut: input.beats_per_cut.or(style.rhythm.beat_sync.beats_per_cut),
            avg_shot_sec: Some(style.rhythm.avg_shot_duration_sec),
            min_shot_sec: style.rhythm.beat_sync.min_shot_sec.max(0.3),
            // long material-free stretches must still cut on the beat, so the cap
            // follows the beat interval as well as the style's average shot
            max_shot_sec: {
                let style_cap = (style.rhythm.avg_shot_duration_sec * 3.0).clamp(2.0, 12.0);
                let beat_cap = grid.as_ref().filter(|g| g.is_usable()).map(|g| {
                    let beats = input
                        .beats_per_cut
                        .or(style.rhythm.beat_sync.beats_per_cut)
                        .unwrap_or(2)
                        .max(1);
                    g.interval_sec * beats as f64 * 2.0
                });
                match beat_cap {
                    Some(b) => style_cap.min(b).max(1.2),
                    None => style_cap,
                }
            },
            snap_tolerance_sec: input
                .snap_tolerance_sec
                .unwrap_or(style.rhythm.beat_sync.snap_tolerance_sec),
            transcript: input.transcript.clone(),
        };

        let plan = match (cues.as_ref(), grid.as_ref(), speech.as_ref()) {
            (Some(cues), grid, _) => vidcraft_beat::srt::plan_from_cues(cues, grid, &opts),
            (None, Some(g), Some(s)) => vidcraft_beat::plan::plan_hybrid(g, s, &opts),
            (None, Some(g), None) => vidcraft_beat::plan::plan_beats(g, &opts),
            (None, None, Some(s)) => vidcraft_beat::plan::plan_voice(s, None, &opts),
            (None, None, None) => return (None, grid),
        };
        (Some(plan), grid)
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
            match vidcraft_style::StyleAnalyzer::new()
                .extract(
                    vidcraft_style::StyleExtractionConfig {
                        video_path: video.clone(),
                        user_hint: None,
                        extraction_depth: vidcraft_style::ExtractionDepth::Full,
                        keyframe_count: 20,
                    },
                    Some(gateway),
                )
                .await
            {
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

/// Build the global animation cue list:
/// - storyboard cues are per-shot relative → offset by cumulative shot duration
/// - shots without any cue get cues synthesized from the animation preset
///   (spread over the first 80% of the shot)
fn build_timeline_cues(
    storyboard: &vidcraft_content::Storyboard,
    preset: &vidcraft_animation::presets::AnimationPreset,
) -> Vec<vidcraft_core::AnimationCue> {
    let mut cues = Vec::new();
    let mut cursor = 0.0f64;
    // Placeholders are substituted once: the second "标题" of the same shot would
    // otherwise render the identical string right underneath the first.
    let mut used: Vec<String> = Vec::new();

    for shot in &storyboard.shots {
        used.clear();
        if shot.animation_cues.is_empty() {
            let n = preset.elements.len().max(1) as f64;
            for (i, el) in preset.elements.iter().enumerate() {
                let rel = ((i as f64 + 0.5) / n) * shot.duration_sec * 0.8;
                // Preset elements carry placeholder copy ("标题"/"Title"); replace
                // it with the video's own subject so the render is never generic.
                let content =
                    substitute_preset_text(el.animation, el.content, storyboard, &mut used);
                cues.push(vidcraft_core::AnimationCue {
                    time_sec: cursor + rel.min((shot.duration_sec - 0.6).max(0.0)),
                    animation: el.animation.to_string(),
                    content,
                    duration_sec: None,
                });
            }
        } else {
            for cue in &shot.animation_cues {
                let mut c = cue.clone();
                c.time_sec = cursor + c.time_sec.max(0.0);
                cues.push(c);
            }
        }
        cursor += shot.duration_sec;
    }

    cues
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
    let w = if style.composition.aspect_ratio == "9:16" {
        720
    } else {
        1280
    };
    let h = if style.composition.aspect_ratio == "9:16" {
        1280
    } else {
        720
    };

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

/// Turn an edit plan into a storyboard with exact shot lengths.
fn storyboard_from_plan(
    plan: &vidcraft_beat::EditPlan,
    style: &StyleProfile,
    creative_text: &str,
) -> vidcraft_content::Storyboard {
    let text = creative_text.trim();
    let shots = plan
        .shots
        .iter()
        .enumerate()
        .map(|(i, span)| vidcraft_content::Shot {
            shot_id: (i + 1) as u32,
            duration_sec: span.duration(),
            shot_type: "medium".into(),
            visual_description: if text.is_empty() {
                format!("shot {}", i + 1)
            } else {
                text.to_string()
            },
            transition_from_previous: if i == 0 {
                "none".into()
            } else {
                style.transitions.dominant.clone()
            },
            animation_cues: Vec::new(),
            subtitle_text: plan
                .captions
                .get(i)
                .map(|c| c.text.clone())
                .unwrap_or_default(),
        })
        .collect();
    vidcraft_content::Storyboard {
        total_duration_sec: plan.duration_sec,
        shots,
    }
}

/// Slide animation cue times onto the nearest beat.
fn snap_cues_to_beats(
    cues: &mut [vidcraft_core::AnimationCue],
    grid: &vidcraft_beat::BeatGrid,
    tolerance_sec: f64,
) -> usize {
    let tol = tolerance_sec.max(0.02);
    let mut moved = 0usize;
    for cue in cues.iter_mut() {
        if cue.animation.contains("subtitle") {
            continue;
        }
        if let Some(beat) = grid.snap(cue.time_sec, tol)
            && (beat - cue.time_sec).abs() > 1e-6
        {
            cue.time_sec = beat;
            moved += 1;
        }
    }
    moved
}

/// Placeholder copy shipped by some animation presets ("标题" / "日期" / …).
fn is_placeholder_text(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > 8 {
        return false;
    }
    const MARKERS: [&str; 12] = [
        "标题",
        "字幕",
        "日期",
        "剪辑",
        "场景",
        "地点",
        "位置",
        "音乐",
        "配乐",
        "标题文字",
        "TITLE",
        "Title",
    ];
    MARKERS.iter().any(|m| t.contains(m))
}

/// Swap a preset placeholder for something the viewer can actually read:
/// a date stamp gets today's date, everything else gets the video's subject.
fn substitute_preset_text(
    animation: &str,
    content: &str,
    storyboard: &vidcraft_content::Storyboard,
    used: &mut Vec<String>,
) -> String {
    if !is_placeholder_text(content) {
        return sanitize_renderable(content);
    }
    let candidate = if animation.contains("date") || content.contains("日期") {
        chrono::Local::now().format("%Y.%m.%d").to_string()
    } else {
        placeholder_replacement(storyboard)
    };
    if used.iter().any(|u| u == &candidate) {
        // duplicate chip (e.g. "标题" and "场景标题"): drop it
        return String::new();
    }
    used.push(candidate.clone());
    candidate
}

/// Strip characters the bundled fonts cannot draw (emoji, astral plane), so a
/// sticker preset never renders as a tofu box.
fn sanitize_renderable(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .filter(|c| {
            let cp = *c as u32;
            cp <= 0xFFFF
                && !(0x1F000..=0x1FAFF).contains(&cp)
                && !(0x2600..=0x27BF).contains(&cp)
                && !(0xFE00..=0xFE0F).contains(&cp)
                && *c != '\u{FFFD}'
        })
        .collect();
    let trimmed = cleaned.trim().to_string();
    if trimmed.is_empty() && !text.trim().is_empty() {
        // the element was pure emoji: a bullet keeps the layout intact
        "·".to_string()
    } else {
        trimmed
    }
}

/// What to show instead of a preset placeholder: the video's subject.
fn placeholder_replacement(storyboard: &vidcraft_content::Storyboard) -> String {
    for shot in &storyboard.shots {
        let d = shot.visual_description.trim();
        if !d.is_empty() {
            // keep it title-sized
            return d.chars().take(14).collect::<String>();
        }
    }
    "VidCraft".into()
}

/// Length of an audio/video file in seconds, via ffprobe.
fn probe_duration_sec(path: &str) -> Option<f64> {
    let out = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=nw=1:nk=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vidcraft_content::{Shot, Storyboard};
    use vidcraft_core::AnimationCue;

    fn shot(id: u32, dur: f64, cues: Vec<AnimationCue>) -> Shot {
        Shot {
            shot_id: id,
            duration_sec: dur,
            shot_type: "medium".into(),
            visual_description: "test".into(),
            transition_from_previous: "cut".into(),
            animation_cues: cues,
            subtitle_text: String::new(),
        }
    }

    #[test]
    fn test_cues_offset_by_shot_start() {
        let sb = Storyboard {
            total_duration_sec: 10.0,
            shots: vec![
                shot(
                    1,
                    4.0,
                    vec![AnimationCue {
                        time_sec: 0.5,
                        animation: "a".into(),
                        content: "x".into(),
                        duration_sec: None,
                    }],
                ),
                shot(
                    2,
                    6.0,
                    vec![AnimationCue {
                        time_sec: 1.0,
                        animation: "b".into(),
                        content: "y".into(),
                        duration_sec: None,
                    }],
                ),
            ],
        };
        let preset = vidcraft_animation::presets::default_preset();
        let cues = build_timeline_cues(&sb, preset);
        assert_eq!(cues.len(), 2);
        assert!((cues[0].time_sec - 0.5).abs() < 1e-9);
        // second cue must be offset by the first shot's 4.0s duration
        assert!(
            (cues[1].time_sec - 5.0).abs() < 1e-9,
            "got {}",
            cues[1].time_sec
        );
    }

    #[test]
    fn test_empty_cues_synthesized_from_preset() {
        let sb = Storyboard {
            total_duration_sec: 4.0,
            shots: vec![shot(1, 4.0, vec![])],
        };
        let preset = vidcraft_animation::presets::default_preset();
        let cues = build_timeline_cues(&sb, preset);
        assert_eq!(cues.len(), preset.elements.len());
        assert!(cues.iter().all(|c| c.time_sec >= 0.0 && c.time_sec < 4.0));
    }

    #[test]
    fn test_multi_shot_preset_cues_stay_in_shot_window() {
        let sb = Storyboard {
            total_duration_sec: 8.0,
            shots: vec![shot(1, 4.0, vec![]), shot(2, 4.0, vec![])],
        };
        let preset = vidcraft_animation::presets::default_preset();
        let cues = build_timeline_cues(&sb, preset);
        let n = preset.elements.len();
        assert_eq!(cues.len(), 2 * n);
        assert!(cues[..n].iter().all(|c| c.time_sec < 4.0));
        assert!(
            cues[n..]
                .iter()
                .all(|c| c.time_sec >= 4.0 && c.time_sec < 8.0)
        );
    }
}
