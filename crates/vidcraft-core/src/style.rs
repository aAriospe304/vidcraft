//! StyleProfile — the `.style` file format.
//!
//! This is the central data structure of VidCraft. A StyleProfile encodes
//! the complete 12-dimension style signature extracted from a reference video.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A complete style profile representing the extracted style signature of a video.
///
/// This is serialized as the `.style` file format (JSON, 5-50KB).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyleProfile {
    /// Unique style identifier (UUID v4).
    pub style_id: Uuid,

    /// Human-readable name for this style.
    pub style_name: String,

    /// Semantic version of this style.
    #[serde(default = "default_version")]
    pub style_version: String,

    /// ISO 8601 creation timestamp.
    #[serde(default = "default_created_at")]
    pub created_at: String,

    /// SHA-256 hash of the source reference video (if any).
    pub source_video_hash: Option<String>,

    /// Duration of the source video in seconds.
    pub source_video_duration_sec: Option<f64>,

    /// Detected blogger type(s) with confidence.
    pub blogger_type: BloggerTypeInfo,

    /// Rhythm and editing DNA.
    pub rhythm: RhythmProfile,

    /// Color grading DNA.
    pub color: ColorProfile,

    /// Camera movement DNA.
    pub camera: CameraProfile,

    /// Transition DNA.
    pub transitions: TransitionProfile,

    /// Typography / subtitle DNA.
    pub typography: TypographyProfile,

    /// Audio DNA.
    pub audio: AudioProfile,

    /// Composition DNA.
    pub composition: CompositionProfile,

    /// Template structure DNA (for mass-production types).
    pub template: TemplateProfile,

    /// Mood and atmosphere.
    pub mood: MoodProfile,

    /// Branding / personal identity elements.
    pub branding: BrandingProfile,

    /// Platform adaptation.
    pub platform: PlatformProfile,

    /// Extraction metadata.
    pub meta: ExtractionMeta,

    /// Pipeline messages and warnings.
    #[serde(default)]
    #[serde(skip)]
    pub messages: Vec<String>,
}

fn default_version() -> String {
    "1.0.0".into()
}

fn default_created_at() -> String {
    chrono::Utc::now().to_rfc3339()
}

// ── Sub-types ────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloggerTypeInfo {
    /// Primary detected blogger type code.
    pub primary: String,
    /// Secondary matches with confidence.
    #[serde(default)]
    pub secondary: Vec<(String, f64)>,
    /// Overall confidence in the type classification.
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RhythmProfile {
    /// Average shot duration in seconds.
    pub avg_shot_duration_sec: f64,
    /// Distribution of shot durations by bucket.
    #[serde(default)]
    pub shot_duration_distribution: ShotDurationBuckets,
    /// Cuts per minute.
    pub cut_frequency_per_min: f64,
    /// Rhythm pattern classification.
    pub rhythm_pattern: RhythmPattern,
    /// Intro duration.
    #[serde(default)]
    pub intro_duration_sec: f64,
    /// Outro duration.
    #[serde(default)]
    pub outro_duration_sec: f64,
    /// Extraction confidence.
    pub confidence: f64,

    /// Beat-sync (卡点) defaults for this style. Optional so old `.style` files
    /// keep loading — `#[serde(default)]` fills it with “disabled”.
    #[serde(default)]
    pub beat_sync: BeatSyncProfile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ShotDurationBuckets {
    #[serde(rename = "<1s")]
    #[serde(default)]
    pub lt_1s: f64,
    #[serde(rename = "1-2s")]
    #[serde(default)]
    pub range_1_2s: f64,
    #[serde(rename = "2-4s")]
    #[serde(default)]
    pub range_2_4s: f64,
    #[serde(rename = "4-8s")]
    #[serde(default)]
    pub range_4_8s: f64,
    #[serde(rename = "8-15s")]
    #[serde(default)]
    pub range_8_15s: f64,
    #[serde(rename = ">15s")]
    #[serde(default)]
    pub gt_15s: f64,
}

/// Beat-sync / voiceover defaults carried by a style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeatSyncProfile {
    /// Whether `generate` should卡点 by default when a music track is supplied.
    pub enabled: bool,
    /// Cut every N beats (None = derive from avg_shot_duration_sec).
    pub beats_per_cut: Option<u32>,
    /// Snap tolerance for voiceover phrase boundaries, in seconds.
    pub snap_tolerance_sec: f64,
    /// Shortest shot allowed when snapping, in seconds.
    pub min_shot_sec: f64,
    /// Snap animation cues onto the beat grid so elements pop on the beat.
    pub pulse: bool,
}

impl Default for BeatSyncProfile {
    fn default() -> Self {
        Self {
            enabled: false,
            beats_per_cut: None,
            snap_tolerance_sec: 0.12,
            min_shot_sec: 0.6,
            pulse: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RhythmPattern {
    FastCut,
    SlowFlow,
    BeatSync,
    Narrative,
    Random,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorProfile {
    pub temperature: ColorTemperature,
    pub temperature_value: f64,
    pub saturation: f64,
    pub contrast: f64,
    pub brightness_bias: BrightnessBias,
    pub dominant_colors: Vec<String>,
    pub color_harmony: String,
    pub shadow_tint: Option<String>,
    pub highlight_tint: Option<String>,
    pub lut_description: Option<String>,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorTemperature {
    Warm,
    Cool,
    Neutral,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrightnessBias {
    Overexposed,
    Normal,
    Underexposed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraProfile {
    pub movement_distribution: CameraMovementDist,
    pub stabilization_level: f64,
    pub shot_type_distribution: ShotTypeDist,
    pub depth_of_field: DepthOfField,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CameraMovementDist {
    #[serde(default)]
    pub static_: f64,
    #[serde(default)]
    pub handheld: f64,
    #[serde(default)]
    pub smooth_pan: f64,
    #[serde(default)]
    pub drone: f64,
    #[serde(default)]
    pub zoom_in: f64,
    #[serde(default)]
    pub zoom_out: f64,
    #[serde(default)]
    pub overhead: f64,
    #[serde(default)]
    pub pov: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ShotTypeDist {
    #[serde(default)]
    pub wide: f64,
    #[serde(default)]
    pub medium: f64,
    #[serde(default)]
    pub medium_close_up: f64,
    #[serde(default)]
    pub close_up: f64,
    #[serde(default)]
    pub extreme_close_up: f64,
    #[serde(default)]
    pub overhead: f64,
    #[serde(default)]
    pub low_angle: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DepthOfField {
    Shallow,
    Medium,
    Deep,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TransitionProfile {
    pub distribution: TransitionDist,
    pub average_duration_sec: f64,
    pub rhythm: TransitionRhythm,
    pub dominant: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TransitionDist {
    #[serde(default)]
    pub cut: f64,
    #[serde(default)]
    pub dissolve: f64,
    #[serde(default)]
    pub fade_to_black: f64,
    #[serde(default)]
    pub zoom_transition: f64,
    #[serde(default)]
    pub wipe: f64,
    #[serde(default)]
    pub glitch: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionRhythm {
    OnBeat,
    Free,
    Minimal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypographyProfile {
    pub density: f64,
    pub style_category: TextStyleCategory,
    pub default_position: TextPosition,
    pub font_family: String,
    pub font_weight: FontWeight,
    pub font_size_pct_range: (f64, f64),
    pub color_palette: Vec<String>,
    pub stroke: Option<TextStroke>,
    pub entrance_animation: String,
    pub exit_animation: String,
    pub emoji_usage_frequency: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextStyleCategory {
    Pop,
    Minimal,
    Vlog,
    Professional,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPosition {
    Bottom,
    Center,
    Dynamic,
    Top,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontWeight {
    Bold,
    Regular,
    Light,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStroke {
    pub color: String,
    pub width_px: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioProfile {
    pub voiceover: VoiceoverConfig,
    pub bgm: BgmConfig,
    pub ducking: DuckingConfig,
    pub sfx_density: f64,
    pub ambient_level: f64,
    pub audio_transition: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceoverConfig {
    pub present: bool,
    #[serde(default)]
    pub style: Option<String>,
    #[serde(default)]
    pub speed_cps: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BgmConfig {
    pub present: bool,
    #[serde(default)]
    pub genre: Vec<String>,
    #[serde(default)]
    pub tempo_bpm: Option<f64>,
    #[serde(default)]
    pub volume_db: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DuckingConfig {
    pub enabled: bool,
    #[serde(default)]
    pub reduction_db: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositionProfile {
    pub aspect_ratio: String,
    pub rule: String,
    pub headroom: Headroom,
    pub subject_x_center: f64,
    pub subject_y_center: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Headroom {
    Tight,
    Standard,
    Loose,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TemplateProfile {
    pub is_template_based: bool,
    #[serde(default)]
    pub structure: Vec<TemplateSegment>,
    #[serde(default)]
    pub animation_triggers: std::collections::HashMap<String, AnimationTrigger>,
    pub confidence: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateSegment {
    pub name: String,
    pub start_percent: f64,
    pub end_percent: f64,
    pub content_type: String,
    pub is_fixed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationTrigger {
    pub keyword: String,
    pub animation: String,
    pub trigger_at_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoodProfile {
    pub overall: String,
    pub curve: Vec<MoodPoint>,
    pub energy_level: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoodPoint {
    pub time_pct: f64,
    pub mood: String,
    pub intensity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct BrandingProfile {
    pub logo: Option<LogoConfig>,
    pub watermark: Option<WatermarkConfig>,
    pub catchphrase: Option<String>,
    pub intro_style: Option<String>,
    pub outro_style: Option<String>,
    pub confidence: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogoConfig {
    pub present: bool,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub appear_at_percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatermarkConfig {
    pub present: bool,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub opacity: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlatformProfile {
    pub native_ratio: String,
    pub safe_zone: String,
    #[serde(default)]
    pub optimizations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtractionMeta {
    pub extraction_model_version: String,
    pub overall_confidence: f64,
    pub extraction_time_sec: f64,
    #[serde(default)]
    pub editable_params: Vec<String>,
    #[serde(default)]
    pub locked_params: Vec<String>,
}

// ── Constructors & utilities ─────────────────────────────────────

impl StyleProfile {
    /// Create a new default style profile with a random ID.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            style_id: Uuid::new_v4(),
            style_name: name.into(),
            style_version: default_version(),
            created_at: default_created_at(),
            source_video_hash: None,
            source_video_duration_sec: None,
            blogger_type: BloggerTypeInfo {
                primary: "A1DailyVlog".into(),
                secondary: vec![],
                confidence: 0.0,
            },
            rhythm: RhythmProfile {
                avg_shot_duration_sec: 4.0,
                shot_duration_distribution: ShotDurationBuckets::default(),
                cut_frequency_per_min: 15.0,
                rhythm_pattern: RhythmPattern::Narrative,
                intro_duration_sec: 0.0,
                outro_duration_sec: 3.0,
                confidence: 0.0,
                beat_sync: BeatSyncProfile::default(),
            },
            color: ColorProfile {
                temperature: ColorTemperature::Neutral,
                temperature_value: 0.5,
                saturation: 0.5,
                contrast: 0.5,
                brightness_bias: BrightnessBias::Normal,
                dominant_colors: vec![],
                color_harmony: "analogous".into(),
                shadow_tint: None,
                highlight_tint: None,
                lut_description: None,
                confidence: 0.0,
            },
            camera: CameraProfile {
                movement_distribution: CameraMovementDist::default(),
                stabilization_level: 0.5,
                shot_type_distribution: ShotTypeDist::default(),
                depth_of_field: DepthOfField::Medium,
                confidence: 0.0,
            },
            transitions: TransitionProfile {
                distribution: TransitionDist::default(),
                average_duration_sec: 0.3,
                rhythm: TransitionRhythm::Free,
                dominant: "cut".into(),
                confidence: 0.0,
            },
            typography: TypographyProfile {
                density: 0.3,
                style_category: TextStyleCategory::Vlog,
                default_position: TextPosition::Bottom,
                font_family: "sans-serif".into(),
                font_weight: FontWeight::Bold,
                font_size_pct_range: (3.0, 8.0),
                color_palette: vec!["#FFFFFF".into()],
                stroke: None,
                entrance_animation: "fade".into(),
                exit_animation: "fade".into(),
                emoji_usage_frequency: 0.1,
                confidence: 0.0,
            },
            audio: AudioProfile {
                voiceover: VoiceoverConfig {
                    present: false,
                    style: None,
                    speed_cps: None,
                },
                bgm: BgmConfig {
                    present: true,
                    genre: vec!["lofi".into()],
                    tempo_bpm: Some(85.0),
                    volume_db: Some(-18.0),
                },
                ducking: DuckingConfig {
                    enabled: false,
                    reduction_db: None,
                },
                sfx_density: 0.05,
                ambient_level: 0.5,
                audio_transition: "crossfade_0.5s".into(),
                confidence: 0.0,
            },
            composition: CompositionProfile {
                aspect_ratio: "16:9".into(),
                rule: "rule_of_thirds".into(),
                headroom: Headroom::Standard,
                subject_x_center: 0.5,
                subject_y_center: 0.45,
                confidence: 0.0,
            },
            template: TemplateProfile::default(),
            mood: MoodProfile {
                overall: "neutral".into(),
                curve: vec![],
                energy_level: 0.5,
                confidence: 0.0,
            },
            branding: BrandingProfile {
                logo: None,
                watermark: None,
                catchphrase: None,
                intro_style: None,
                outro_style: None,
                confidence: 0.0,
            },
            platform: PlatformProfile {
                native_ratio: "16:9".into(),
                safe_zone: "standard".into(),
                optimizations: vec![],
            },
            meta: ExtractionMeta {
                extraction_model_version: "vidcraft-style-v1".into(),
                overall_confidence: 0.0,
                extraction_time_sec: 0.0,
                editable_params: vec![],
                locked_params: vec![],
            },
            messages: vec![],
        }
    }

    /// Serialize to JSON string.
    pub fn to_json(&self) -> crate::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Deserialize from JSON string.
    pub fn from_json(json: &str) -> crate::Result<Self> {
        Ok(serde_json::from_str(json)?)
    }

    /// Compute a weighted style similarity score (0.0-1.0) against another profile.
    pub fn similarity_to(&self, other: &StyleProfile) -> f64 {
        let mut total = 0.0;
        let mut weights = 0.0;

        // Rhythm (weight 0.25)
        let rhythm_sim = 1.0
            - (self.rhythm.avg_shot_duration_sec - other.rhythm.avg_shot_duration_sec)
                .abs()
                .min(5.0)
                / 5.0;
        total += rhythm_sim * 0.25;
        weights += 0.25;

        // Color (weight 0.20)
        let color_sim = 1.0 - (self.color.saturation - other.color.saturation).abs();
        total += color_sim * 0.20;
        weights += 0.20;

        // Camera (weight 0.15)
        let camera_sim =
            1.0 - (self.camera.stabilization_level - other.camera.stabilization_level).abs();
        total += camera_sim * 0.15;
        weights += 0.15;

        // Typography (weight 0.15)
        let typo_sim = if self.typography.style_category == other.typography.style_category
            || matches!(
                (
                    &self.typography.style_category,
                    &other.typography.style_category
                ),
                (TextStyleCategory::None, _) | (_, TextStyleCategory::None)
            ) {
            1.0
        } else {
            0.3
        };
        total += typo_sim * 0.15;
        weights += 0.15;

        // Transitions (weight 0.10)
        let trans_sim = 1.0
            - (self.transitions.average_duration_sec - other.transitions.average_duration_sec)
                .abs()
                .min(1.0);
        total += trans_sim * 0.10;
        weights += 0.10;

        // Audio (weight 0.10)
        let audio_sim = if self.audio.bgm.present == other.audio.bgm.present {
            1.0
        } else {
            0.3
        };
        total += audio_sim * 0.10;
        weights += 0.10;

        // Other (weight 0.05)
        total += 0.05; // default to full score for misc
        weights += 0.05;

        if weights == 0.0 { 0.0 } else { total / weights }
    }
}
// ── Blogger-type default presets ────────────────────────────────

impl StyleProfile {
    /// Build a default StyleProfile tailored to a blogger type.
    ///
    /// Used when no reference video or .style file is available: the
    /// profile carries sensible defaults derived from the blogger type's
    /// category (aspect ratio, rhythm, animation style, audio defaults).
    pub fn for_blogger_type(bt: &crate::blogger::BloggerType) -> Self {
        use crate::blogger::BlogCategory;

        let mut p = Self::new(bt.display_name());
        p.blogger_type = BloggerTypeInfo {
            primary: bt.code().to_string(),
            secondary: vec![],
            confidence: 1.0,
        };
        p.composition.aspect_ratio = bt.default_aspect_ratio().to_string();
        p.platform.native_ratio = bt.default_aspect_ratio().to_string();

        match bt.category() {
            BlogCategory::DailyLife => {
                p.rhythm.avg_shot_duration_sec = 4.5;
                p.rhythm.rhythm_pattern = RhythmPattern::Narrative;
                p.rhythm.cut_frequency_per_min = 14.0;
                p.color.temperature = ColorTemperature::Neutral;
                p.color.temperature_value = 0.52;
                p.color.saturation = 0.46;
                p.color.contrast = 0.42;
                p.typography.style_category = TextStyleCategory::Vlog;
                p.typography.entrance_animation = "typewriter".into();
                p.audio.bgm.genre = vec!["lofi".into(), "acoustic".into()];
                p.audio.bgm.tempo_bpm = Some(85.0);
                p.mood.overall = "everyday_warm".into();
                p.mood.energy_level = 0.35;
            }
            BlogCategory::SceneryTravel => {
                p.rhythm.avg_shot_duration_sec = 8.0;
                p.rhythm.rhythm_pattern = RhythmPattern::SlowFlow;
                p.rhythm.cut_frequency_per_min = 7.0;
                p.color.temperature = ColorTemperature::Warm;
                p.color.temperature_value = 0.58;
                p.color.saturation = 0.58;
                p.color.contrast = 0.55;
                p.typography.style_category = TextStyleCategory::Minimal;
                p.typography.entrance_animation = "fade".into();
                p.audio.bgm.genre = vec!["ambient".into(), "cinematic".into()];
                p.audio.bgm.tempo_bpm = Some(70.0);
                p.audio.ambient_level = 0.8;
                p.mood.overall = "serene".into();
                p.mood.energy_level = 0.25;
            }
            BlogCategory::LifeSkills => {
                p.rhythm.avg_shot_duration_sec = 3.5;
                p.rhythm.rhythm_pattern = RhythmPattern::Narrative;
                p.rhythm.cut_frequency_per_min = 18.0;
                p.color.temperature = ColorTemperature::Warm;
                p.color.temperature_value = 0.6;
                p.color.saturation = 0.58;
                p.color.contrast = 0.5;
                p.camera.stabilization_level = 0.85;
                p.typography.style_category = TextStyleCategory::Minimal;
                p.typography.entrance_animation = "slide".into();
                p.audio.bgm.present = false;
                p.audio.ambient_level = 1.0;
                p.mood.overall = "satisfying".into();
                p.mood.energy_level = 0.4;
            }
            BlogCategory::CreativeVisual => {
                p.rhythm.avg_shot_duration_sec = 5.0;
                p.rhythm.rhythm_pattern = RhythmPattern::SlowFlow;
                p.color.temperature = ColorTemperature::Warm;
                p.color.temperature_value = 0.6;
                p.color.saturation = 0.62;
                p.color.contrast = 0.62;
                p.typography.style_category = TextStyleCategory::None;
                p.audio.bgm.genre = vec!["ambient".into(), "post_rock".into()];
                p.mood.overall = "atmospheric".into();
                p.mood.energy_level = 0.3;
            }
            BlogCategory::ZeroExpression => {
                p.rhythm.avg_shot_duration_sec = 15.0;
                p.rhythm.rhythm_pattern = RhythmPattern::SlowFlow;
                p.rhythm.cut_frequency_per_min = 3.0;
                p.color.saturation = 0.4;
                p.color.contrast = 0.35;
                p.typography.style_category = TextStyleCategory::None;
                p.typography.density = 0.0;
                p.audio.bgm.present = false;
                p.audio.voiceover.present = false;
                p.audio.ambient_level = 1.0;
                p.mood.overall = "calm".into();
                p.mood.energy_level = 0.15;
            }
            BlogCategory::NicheVertical => {
                p.rhythm.avg_shot_duration_sec = 5.0;
                p.rhythm.rhythm_pattern = RhythmPattern::Narrative;
                p.rhythm.cut_frequency_per_min = 10.0;
                p.color.saturation = 0.5;
                p.color.contrast = 0.5;
                p.typography.style_category = TextStyleCategory::Minimal;
                p.audio.bgm.present = false;
                p.audio.ambient_level = 0.9;
                p.mood.overall = "documentary".into();
                p.mood.energy_level = 0.3;
            }
            BlogCategory::EmergingPlatform => {
                p.rhythm.avg_shot_duration_sec = 2.5;
                p.rhythm.rhythm_pattern = RhythmPattern::FastCut;
                p.rhythm.cut_frequency_per_min = 24.0;
                p.color.saturation = 0.55;
                p.typography.style_category = TextStyleCategory::Pop;
                p.typography.entrance_animation = "bounce".into();
                p.typography.emoji_usage_frequency = 0.25;
                p.mood.overall = "snappy".into();
                p.mood.energy_level = 0.6;
            }
            BlogCategory::Unthemed => {
                p.rhythm.avg_shot_duration_sec = 6.0;
                p.rhythm.rhythm_pattern = RhythmPattern::Random;
                p.color.saturation = 0.45;
                p.color.contrast = 0.45;
                p.typography.style_category = TextStyleCategory::None;
                p.typography.density = 0.0;
                p.audio.bgm.present = false;
                p.mood.overall = "neutral".into();
                p.mood.energy_level = 0.3;
            }
            BlogCategory::MassProduction => {
                p.rhythm.avg_shot_duration_sec = 1.8;
                p.rhythm.rhythm_pattern = RhythmPattern::FastCut;
                p.rhythm.cut_frequency_per_min = 30.0;
                p.color.saturation = 0.6;
                p.color.contrast = 0.55;
                p.typography.style_category = TextStyleCategory::Pop;
                p.typography.density = 0.7;
                p.typography.entrance_animation = "bounce".into();
                p.typography.emoji_usage_frequency = 0.3;
                p.audio.bgm.present = true;
                p.audio.bgm.genre = vec!["news".into(), "synth".into()];
                p.audio.bgm.tempo_bpm = Some(120.0);
                p.template.is_template_based = true;
                p.template.confidence = Some(0.8);
                p.mood.overall = "urgent".into();
                p.mood.energy_level = 0.7;
            }
        }

        p.meta.overall_confidence = 0.5;
        p.meta.editable_params = vec![
            "saturation".into(),
            "contrast".into(),
            "bgm_volume".into(),
            "text_density".into(),
        ];
        p.meta.locked_params = vec!["aspect_ratio".into()];
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blogger::BloggerType;

    #[test]
    fn test_blogger_type_count_is_64() {
        assert_eq!(BloggerType::all().len(), 64);
    }

    #[test]
    fn test_blogger_codes_unique() {
        let mut codes: Vec<&str> = BloggerType::all().iter().map(|b| b.code()).collect();
        codes.sort();
        codes.dedup();
        assert_eq!(codes.len(), 64);
    }

    #[test]
    fn test_style_roundtrip() {
        let p = StyleProfile::for_blogger_type(&BloggerType::C1ImmersiveCooking);
        let json = p.to_json().unwrap();
        let back = StyleProfile::from_json(&json).unwrap();
        assert_eq!(back.style_id, p.style_id);
        assert_eq!(back.blogger_type.primary, "C1ImmersiveCooking");
        assert!((back.rhythm.avg_shot_duration_sec - p.rhythm.avg_shot_duration_sec).abs() < 1e-9);
    }

    #[test]
    fn test_similarity_self_is_one() {
        let p = StyleProfile::for_blogger_type(&BloggerType::A1DailyVlog);
        let sim = p.similarity_to(&p);
        assert!(
            (sim - 1.0).abs() < 1e-9,
            "self similarity should be 1.0, got {}",
            sim
        );
    }

    #[test]
    fn test_default_profiles_for_all_64() {
        for bt in BloggerType::all() {
            let p = StyleProfile::for_blogger_type(bt);
            assert_eq!(p.blogger_type.primary, bt.code());
            assert_eq!(p.platform.native_ratio, bt.default_aspect_ratio());
        }
    }

    #[test]
    fn test_different_types_differ() {
        let a = StyleProfile::for_blogger_type(&BloggerType::C1ImmersiveCooking);
        let b = StyleProfile::for_blogger_type(&BloggerType::I2SportsReport);
        let sim = a.similarity_to(&b);
        assert!(
            sim < 1.0,
            "different blogger types should not be identical: {}",
            sim
        );
    }
}
