//! VidCraft Style Engine: 12-dimension style extraction from reference videos.
//!
//! Pipeline:
//!   1. FFmpeg: extract keyframes + audio
//!   2. Cut detection: shot boundaries, rhythm analysis
//!   3. Color analysis: dominant colors, temperature, saturation, contrast
//!   4. Composition analysis: aspect ratio, subject placement, composition rules
//!   5. Audio analysis: BPM, voiceover detection, genre classification
//!   6. LLM fusion: mood, blogger type, natural language description
//!
//! The first 5 steps are fully offline. Step 6 requires a configured LLM API key.
//! Without LLM, steps 1-5 still produce a valid StyleProfile with lower confidence.

pub mod audio;
pub mod color;
pub mod composition;
pub mod cut_detect;
pub mod motion;
pub mod text;
pub mod video;

use std::path::{Path, PathBuf};
use vidcraft_core::style::*;

/// The style analyzer engine.
pub struct StyleAnalyzer {
    temp_dir: PathBuf,
}

/// Configuration for style extraction.
#[derive(Debug, Clone)]
pub struct StyleExtractionConfig {
    /// Path to the reference video.
    pub video_path: String,
    /// Optional user hint about the style.
    pub user_hint: Option<String>,
    /// Extraction depth.
    pub extraction_depth: ExtractionDepth,
    /// Keyframe sample count for visual analysis.
    pub keyframe_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtractionDepth {
    /// Full 12-dimension analysis (requires LLM for fusion).
    Full,
    /// Visual-only: color, composition, cuts (offline only).
    VisualOnly,
    /// Template-only: template structure detection.
    TemplateOnly,
}

impl Default for StyleAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

impl StyleAnalyzer {
    /// Create a new style analyzer with a temporary working directory.
    pub fn new() -> Self {
        let temp_dir = std::env::temp_dir().join(format!("vidcraft_style_{}", std::process::id()));
        Self { temp_dir }
    }

    /// Create with a specific temp directory.
    pub fn with_temp_dir(temp_dir: PathBuf) -> Self {
        Self { temp_dir }
    }

    /// Extract a complete StyleProfile from a reference video.
    ///
    /// Runs the full analysis pipeline. If LLM is not configured,
    /// performs visual-only analysis with a note in the output.
    pub async fn extract(
        &self,
        config: StyleExtractionConfig,
        llm_gateway: Option<&vidcraft_ai_gateway::AiGateway>,
    ) -> Result<StyleProfile, StyleError> {
        let start_time = std::time::Instant::now();
        let video_path = Path::new(&config.video_path);

        if !video_path.exists() {
            return Err(StyleError::VideoNotFound(config.video_path));
        }

        // Ensure temp dir exists
        std::fs::create_dir_all(&self.temp_dir)
            .map_err(|e| StyleError::VideoProcessing(format!("Cannot create temp dir: {}", e)))?;

        tracing::info!(
            "Starting style extraction for: {} (depth: {:?})",
            config.video_path,
            config.extraction_depth
        );

        // ── Step 1: Video info + keyframe extraction (offline) ──
        let video_info = video::probe_video(video_path)
            .map_err(|e| StyleError::VideoProcessing(e.to_string()))?;

        let keyframe_dir = self.temp_dir.join("keyframes");
        let frame_paths =
            video::extract_keyframes(video_path, config.keyframe_count, &keyframe_dir)
                .map_err(|e| StyleError::VideoProcessing(e.to_string()))?;

        let mut profile = StyleProfile::new(&config.video_path);
        profile.source_video_duration_sec = Some(video_info.duration_sec);

        // ── Step 2: Cut detection (offline) ──
        if config.extraction_depth != ExtractionDepth::TemplateOnly {
            let cut_sample_interval = (video_info.duration_sec / 60.0).clamp(0.2, 2.0);

            match cut_detect::detect_cuts(video_path, cut_sample_interval) {
                Ok(cut_analysis) => {
                    profile.rhythm = RhythmProfile {
                        avg_shot_duration_sec: cut_analysis.avg_shot_duration_sec,
                        shot_duration_distribution: ShotDurationBuckets {
                            lt_1s: cut_analysis
                                .cuts
                                .iter()
                                .filter(|c| {
                                    // Approximate: cuts close together indicate short shots
                                    c.timestamp_sec < 1.0
                                })
                                .count() as f64
                                / cut_analysis.cuts.len().max(1) as f64,
                            ..Default::default()
                        },
                        cut_frequency_per_min: cut_analysis.cut_frequency_per_min,
                        rhythm_pattern: classify_rhythm(
                            cut_analysis.avg_shot_duration_sec,
                            cut_analysis.cut_frequency_per_min,
                        ),
                        intro_duration_sec: 0.0,
                        outro_duration_sec: 0.0,
                        confidence: 0.85,
                        beat_sync: vidcraft_core::style::BeatSyncProfile::default(),
                    };

                    // Populate transition distribution
                    let total = cut_analysis.cuts.len().max(1) as f64;
                    let hard_cuts = cut_analysis
                        .cuts
                        .iter()
                        .filter(|c| c.transition_type == cut_detect::TransitionType::HardCut)
                        .count() as f64;
                    let dissolves = cut_analysis
                        .cuts
                        .iter()
                        .filter(|c| c.transition_type == cut_detect::TransitionType::Dissolve)
                        .count() as f64;

                    profile.transitions.distribution = TransitionDist {
                        cut: hard_cuts / total,
                        dissolve: dissolves / total,
                        ..Default::default()
                    };
                    profile.transitions.dominant = if hard_cuts > dissolves {
                        "cut".into()
                    } else {
                        "dissolve".into()
                    };
                    profile.transitions.confidence = 0.80;
                }
                Err(e) => {
                    tracing::warn!("Cut detection failed: {}", e);
                }
            }
        }

        // ── Step 3: Color analysis (offline) ──
        if !frame_paths.is_empty() && config.extraction_depth != ExtractionDepth::TemplateOnly {
            match color::analyze_colors(&frame_paths) {
                Ok(color_analysis) => {
                    profile.color = ColorProfile {
                        temperature: if color_analysis.temperature > 0.55 {
                            ColorTemperature::Warm
                        } else if color_analysis.temperature < 0.45 {
                            ColorTemperature::Cool
                        } else {
                            ColorTemperature::Neutral
                        },
                        temperature_value: color_analysis.temperature,
                        saturation: color_analysis.saturation,
                        contrast: color_analysis.contrast,
                        brightness_bias: if color_analysis.brightness > 0.6 {
                            BrightnessBias::Overexposed
                        } else if color_analysis.brightness < 0.3 {
                            BrightnessBias::Underexposed
                        } else {
                            BrightnessBias::Normal
                        },
                        dominant_colors: color_analysis.dominant_colors,
                        color_harmony: "analogous".into(),
                        shadow_tint: Some(color_analysis.shadow_tint),
                        highlight_tint: Some(color_analysis.highlight_tint),
                        lut_description: None,
                        confidence: 0.85,
                    };
                }
                Err(e) => tracing::warn!("Color analysis failed: {}", e),
            }
        }

        // ── Step 4: Composition analysis (offline) ──
        if !frame_paths.is_empty() && config.extraction_depth != ExtractionDepth::TemplateOnly {
            match composition::analyze_composition(&frame_paths) {
                Ok(comp) => {
                    profile.composition = CompositionProfile {
                        aspect_ratio: comp.aspect_ratio,
                        rule: match comp.composition_rule {
                            composition::CompositionRule::Centered => "centered".into(),
                            composition::CompositionRule::RuleOfThirds => "rule_of_thirds".into(),
                            composition::CompositionRule::Symmetrical => "symmetrical".into(),
                            composition::CompositionRule::Dynamic => "dynamic".into(),
                        },
                        headroom: match comp.headroom {
                            composition::HeadroomType::Tight => Headroom::Tight,
                            composition::HeadroomType::Standard => Headroom::Standard,
                            composition::HeadroomType::Loose => Headroom::Loose,
                        },
                        subject_x_center: comp.subject_x_center,
                        subject_y_center: comp.subject_y_center,
                        confidence: 0.75,
                    };

                    // Update camera shot type distribution based on composition
                    if comp.subject_x_center > 0.45
                        && comp.subject_x_center < 0.55
                        && comp.subject_y_center > 0.30
                        && comp.subject_y_center < 0.60
                    {
                        profile.camera.shot_type_distribution.medium += 0.3;
                    }
                    profile.camera.shot_type_distribution.wide += 0.2;
                    profile.camera.confidence = 0.65;
                }
                Err(e) => tracing::warn!("Composition analysis failed: {}", e),
            }
        }

        // ── Step 4b/4c: decode the sampled frames once, then measure both ──
        let decoded_frames: Vec<video::Frame> = frame_paths
            .iter()
            .take(14)
            .filter_map(|p| composition::load_frame_png(p).ok())
            .collect();

        // Camera motion from block matching between consecutive frames.
        if config.extraction_depth != ExtractionDepth::TemplateOnly {
            let m = motion::estimate_motion(&decoded_frames);
            if m.frames >= 3 {
                let (st, hand, pan, zi, zo) = m.classify();
                profile.camera.movement_distribution = CameraMovementDist {
                    static_: st,
                    handheld: hand,
                    smooth_pan: pan,
                    drone: 0.0,
                    zoom_in: zi,
                    zoom_out: zo,
                    overhead: 0.0,
                    pov: 0.0,
                };
                profile.camera.confidence = if profile.camera.confidence > 0.0 {
                    profile.camera.confidence.max(0.80)
                } else {
                    0.80
                };
                profile.messages.push(format!(
                        "Motion: {:.2}px/frame (proxy) | jitter {:.2} → static {:.0}% / pan {:.0}% / handheld {:.0}%",
                        m.mean_abs_xy,
                        m.jitter,
                        st * 100.0,
                        pan * 100.0,
                        hand * 100.0
                    ));
            } else {
                profile
                    .messages
                    .push(format!("Motion: only {} frame pairs analysed", m.frames));
            }
        }

        // ── Step 4c: overlay text regions (typography) ──
        if config.extraction_depth != ExtractionDepth::TemplateOnly && !decoded_frames.is_empty() {
            let analysis = text::analyze_text_overlays(&decoded_frames);
            if analysis.has_overlay() {
                profile.typography.default_position = match analysis.region {
                    text::TextRegion::Top => TextPosition::Top,
                    text::TextRegion::Center => TextPosition::Center,
                    text::TextRegion::Bottom => TextPosition::Bottom,
                    text::TextRegion::None => profile.typography.default_position.clone(),
                };
                profile.typography.density = analysis.coverage_pct.clamp(0.0, 1.0);
                let pct = (analysis.band_height_pct * 100.0).clamp(1.5, 14.0);
                profile.typography.font_size_pct_range = (pct * 0.85, pct * 1.35);
                profile.typography.confidence = 0.80;
                profile.messages.push(format!(
                    "Text overlay: {:?}, band {:.1}% of height, present in {:.0}% of frames",
                    analysis.region,
                    analysis.band_height_pct * 100.0,
                    analysis.presence * 100.0
                ));
            } else {
                profile
                    .messages
                    .push("Text overlay: none detected (clean footage)".into());
            }
        }

        // ── Step 5: Audio analysis (offline) ──
        if config.extraction_depth != ExtractionDepth::TemplateOnly {
            match audio::analyze_audio(video_path, &self.temp_dir) {
                Ok(audio_analysis) => {
                    profile.audio = AudioProfile {
                        voiceover: VoiceoverConfig {
                            present: audio_analysis.has_voiceover,
                            style: None,
                            speed_cps: None,
                        },
                        bgm: BgmConfig {
                            present: audio_analysis.has_bgm || audio_analysis.bpm.is_some(),
                            genre: audio_analysis.bgm_genre,
                            tempo_bpm: audio_analysis.bpm,
                            volume_db: Some(-18.0),
                        },
                        ducking: DuckingConfig {
                            enabled: audio_analysis.has_ducking,
                            reduction_db: None,
                        },
                        sfx_density: 0.05,
                        ambient_level: audio_analysis.energy_level * 10.0,
                        audio_transition: "crossfade_0.5s".into(),
                        confidence: 0.80,
                    };

                    // If BPM detected, update rhythm
                    if let Some(bpm) = audio_analysis.bpm {
                        profile.rhythm.rhythm_pattern = if bpm > 130.0 {
                            RhythmPattern::BeatSync
                        } else {
                            RhythmPattern::Narrative
                        };
                    }
                }
                Err(e) => tracing::warn!("Audio analysis failed: {}", e),
            }
        }

        // ── Step 6: Template detection ──
        let is_template = config.extraction_depth == ExtractionDepth::TemplateOnly
            || detect_if_template(&profile.rhythm, &profile.transitions);
        profile.template.is_template_based = is_template;

        // ── Step 7: LLM fusion (online) ──
        if config.extraction_depth == ExtractionDepth::Full
            && let Some(gateway) = llm_gateway
        {
            if gateway.llm_available() {
                match self.llm_fusion(gateway, &profile, &config).await {
                    Ok(enriched) => {
                        profile = enriched;
                        tracing::info!(
                            "LLM fusion complete, overall confidence: {:.2}",
                            profile.meta.overall_confidence
                        );
                    }
                    Err(e) => {
                        tracing::warn!("LLM fusion skipped: {}", e);
                        profile
                            .messages
                            .push(format!("LLM fusion not available: {}", e));
                    }
                }
            } else {
                tracing::info!("LLM not configured, skipping fusion step");
            }
        }

        // ── Done ──
        let elapsed = start_time.elapsed();
        profile.meta.extraction_time_sec = elapsed.as_secs_f64();
        profile.meta.extraction_model_version = "vidcraft-style-v1".into();
        profile.meta.overall_confidence = compute_overall_confidence(&profile);
        profile.meta.editable_params = vec![
            "saturation".into(),
            "contrast".into(),
            "brightness".into(),
            "bgm_volume".into(),
            "text_density".into(),
        ];
        profile.meta.locked_params = vec!["rhythm_pattern".into(), "aspect_ratio".into()];

        tracing::info!(
            "Style extraction complete in {:.1}s. Overall confidence: {:.2}",
            elapsed.as_secs_f64(),
            profile.meta.overall_confidence
        );

        Ok(profile)
    }

    /// Use LLM to enrich the style profile with narrative descriptions,
    /// mood analysis, blogger type classification, and LUT description.
    async fn llm_fusion(
        &self,
        gateway: &vidcraft_ai_gateway::AiGateway,
        profile: &StyleProfile,
        _config: &StyleExtractionConfig,
    ) -> Result<StyleProfile, StyleError> {
        let system = include_str!("../prompts/style_fusion_system.txt");
        let user = format!(
            "Analyze this style profile and enrich it:\n\n{}",
            serde_json::to_string_pretty(profile).unwrap_or_default()
        );

        let request = vidcraft_ai_gateway::LlmRequest {
            system_prompt: system.to_string(),
            user_message: user,
            temperature: 0.3,
            max_tokens: 4000,
        };

        let response = gateway
            .chat_json::<StyleFusionResponse>(request)
            .await
            .map_err(|e| StyleError::LlmFailed(e.to_string()))?;

        let mut enriched = profile.clone();

        // Apply LLM enrichments
        enriched.blogger_type.primary = response
            .blogger_type
            .unwrap_or_else(|| "A1DailyVlog".into());
        enriched.blogger_type.confidence = response.blogger_confidence.unwrap_or(0.7);

        if let Some(lut) = response.lut_description {
            enriched.color.lut_description = Some(lut);
        }

        if let Some(mood) = response.overall_mood {
            enriched.mood.overall = mood;
            enriched.mood.confidence = 0.7;
        }
        if let Some(energy) = response.energy_level {
            enriched.mood.energy_level = energy;
        }
        if let Some(curve) = response.mood_curve {
            enriched.mood.curve = curve
                .iter()
                .map(|p| MoodPoint {
                    time_pct: p.time_pct,
                    mood: p.mood.clone(),
                    intensity: p.intensity,
                })
                .collect();
        }

        if let Some(editable) = response.editable_params {
            enriched.meta.editable_params = editable;
        }
        if let Some(locked) = response.locked_params {
            enriched.meta.locked_params = locked;
        }

        Ok(enriched)
    }
}

#[derive(Debug, serde::Deserialize)]
struct StyleFusionResponse {
    blogger_type: Option<String>,
    blogger_confidence: Option<f64>,
    lut_description: Option<String>,
    overall_mood: Option<String>,
    energy_level: Option<f64>,
    mood_curve: Option<Vec<MoodPointRaw>>,
    editable_params: Option<Vec<String>>,
    locked_params: Option<Vec<String>>,
}

#[derive(Debug, serde::Deserialize)]
struct MoodPointRaw {
    time_pct: f64,
    mood: String,
    intensity: f64,
}

/// Classify rhythm pattern from shot statistics.
fn classify_rhythm(avg_shot: f64, cuts_per_min: f64) -> RhythmPattern {
    if cuts_per_min > 25.0 {
        RhythmPattern::FastCut
    } else if avg_shot > 8.0 {
        RhythmPattern::SlowFlow
    } else if cuts_per_min > 15.0 {
        RhythmPattern::BeatSync
    } else {
        RhythmPattern::Narrative
    }
}

/// Heuristic detection of template-based content.
fn detect_if_template(rhythm: &RhythmProfile, transitions: &TransitionProfile) -> bool {
    // Template videos typically have very consistent shot lengths
    // and standardized transitions
    rhythm.avg_shot_duration_sec < 2.0
        && rhythm.cut_frequency_per_min > 20.0
        && transitions.distribution.cut > 0.80
}

/// Compute overall confidence from individual dimension confidences.
fn compute_overall_confidence(profile: &StyleProfile) -> f64 {
    let confidences = [
        profile.rhythm.confidence,
        profile.color.confidence,
        profile.camera.confidence,
        profile.transitions.confidence,
        profile.typography.confidence,
        profile.audio.confidence,
        profile.composition.confidence,
        profile.mood.confidence,
    ];

    let sum: f64 = confidences.iter().sum();
    let count = confidences.iter().filter(|&&c| c > 0.0).count() as f64;

    if count == 0.0 { 0.0 } else { sum / count }
}

#[derive(Debug, thiserror::Error)]
pub enum StyleError {
    #[error("Video file not found: {0}")]
    VideoNotFound(String),

    #[error("Video processing failed: {0}")]
    VideoProcessing(String),

    #[error("LLM fusion failed: {0}")]
    LlmFailed(String),
}
