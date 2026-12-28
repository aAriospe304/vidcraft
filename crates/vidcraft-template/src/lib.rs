//! VidCraft Template Engine: mass production via template extraction and batch filling.
//!
//! Pipeline:
//!   Template video → Structure detection → Animation trigger extraction
//!   → .style (template-weighted) → Batch text input → Mass video generation

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use vidcraft_core::style::{AnimationTrigger, StyleProfile, TemplateProfile};
use vidcraft_style::cut_detect;
use vidcraft_style::video;

/// Template detection and extraction engine.
pub struct TemplateExtractor;

/// Template filler for batch production.
pub struct TemplateFiller {
    template: TemplateProfile,
    style: StyleProfile,
    temp_dir: PathBuf,
}

/// Result of template structure detection.
#[derive(Debug, Clone)]
pub struct TemplateStructure {
    pub fixed_segments: Vec<TemplateSegmentSpec>,
    pub variable_regions: Vec<VariableRegion>,
    pub animation_triggers: Vec<AnimationTrigger>,
    pub layer_stack: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct TemplateSegmentSpec {
    pub name: String,
    pub start_percent: f64,
    pub end_percent: f64,
}

#[derive(Debug, Clone)]
pub struct VariableRegion {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub content_type: VariableContentType,
}

#[derive(Debug, Clone)]
pub enum VariableContentType {
    Text,
    Image,
    Video,
    DataWidget,
}

/// A single text item for batch production.
#[derive(Debug, Clone)]
pub struct BatchItem {
    pub text: String,
    pub metadata: HashMap<String, String>,
}

/// Result of a single batch fill.
#[derive(Debug, Clone)]
pub struct BatchResult {
    pub item_index: usize,
    pub output_path: String,
    pub keywords_extracted: Vec<String>,
    pub animations_triggered: Vec<String>,
}

impl TemplateExtractor {
    pub fn new() -> Self {
        Self
    }

    /// Detect and extract template structure from a reference video.
    pub async fn extract(
        &self,
        video_path: &str,
        temp_dir: &Path,
    ) -> Result<TemplateStructure, TemplateError> {
        let video_p = Path::new(video_path);
        if !video_p.exists() {
            return Err(TemplateError::VideoNotFound(video_path.into()));
        }

        std::fs::create_dir_all(temp_dir).map_err(|e| TemplateError::Io(e.to_string()))?;

        // Step 1: Get video info and extract keyframes
        let info = video::probe_video(video_p)
            .map_err(|e| TemplateError::ExtractionFailed(e.to_string()))?;

        let keyframe_dir = temp_dir.join("template_keyframes");
        let _frame_paths = video::extract_keyframes(video_p, 20, &keyframe_dir)
            .map_err(|e| TemplateError::ExtractionFailed(e.to_string()))?;

        // Step 2: Detect cuts to understand template structure
        let cut_analysis = cut_detect::detect_cuts(video_p, 0.5)
            .map_err(|e| TemplateError::ExtractionFailed(e.to_string()))?;

        // Step 3: Detect template segments from cut pattern
        // Template videos have very regular cut patterns
        let segments = detect_template_segments(&cut_analysis, info.duration_sec);

        // Step 4: Detect variable regions (areas that change between template instances)
        // Simplified: assume standard regions based on template type
        let variable_regions = detect_variable_regions(&segments);

        // Step 5: Extract animation trigger rules from cut timing
        let triggers = extract_animation_triggers(&cut_analysis);

        tracing::info!(
            "Template extracted: {} segments, {} variable regions, {} triggers",
            segments.len(),
            variable_regions.len(),
            triggers.len()
        );

        Ok(TemplateStructure {
            fixed_segments: segments,
            variable_regions,
            animation_triggers: triggers,
            layer_stack: vec![
                "background".into(),
                "content".into(),
                "overlay_text".into(),
                "branding".into(),
            ],
        })
    }
}

impl Default for TemplateExtractor {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplateFiller {
    /// Create a new template filler from a style profile with template data.
    pub fn new(style: &StyleProfile, temp_dir: PathBuf) -> Result<Self, TemplateError> {
        if !style.template.is_template_based {
            return Err(TemplateError::NotTemplateBased);
        }
        Ok(Self {
            template: style.template.clone(),
            style: style.clone(),
            temp_dir,
        })
    }

    /// Fill the template with a batch of text items, producing one video per item.
    pub async fn fill_batch(
        &self,
        items: &[BatchItem],
        output_dir: &Path,
        export_config: &vidcraft_composer::ExportConfig,
    ) -> Result<Vec<BatchResult>, TemplateError> {
        let mut results = Vec::new();
        std::fs::create_dir_all(output_dir).map_err(|e| TemplateError::Io(e.to_string()))?;

        for (i, item) in items.iter().enumerate() {
            tracing::info!("Filling template item {}: {}", i, item.text);

            // Step 1: Extract keywords from text
            let keywords = extract_keywords(&item.text);

            // Step 2: Match keywords to animation triggers
            let triggered_animations = self.match_animations(&keywords);

            // Step 3: Fill template with content
            let output_path = output_dir.join(format!("batch_{:04}.mp4", i + 1));

            // For each template segment, render content
            // This would normally call the composer for each segment
            // For now, create a simple text overlay video using FFmpeg
            self.render_template_item(
                &item.text,
                &keywords,
                &triggered_animations,
                &output_path,
                export_config,
            )?;

            results.push(BatchResult {
                item_index: i,
                output_path: output_path.to_string_lossy().to_string(),
                keywords_extracted: keywords,
                animations_triggered: triggered_animations,
            });
        }

        Ok(results)
    }

    /// Render a single template item to video using the extracted template structure:
    /// segment windows from template.structure set where each element appears, and
    /// keyword-triggered animations become a highlight banner in the info window.
    fn render_template_item(
        &self,
        text: &str,
        _keywords: &[String],
        animations: &[String],
        output: &Path,
        config: &vidcraft_composer::ExportConfig,
    ) -> Result<(), TemplateError> {
        let _ = &self.temp_dir;
        let total = 5.0f64;

        // Segment windows in seconds from the extracted template structure
        let mut windows: Vec<(f64, f64, String)> = Vec::new();
        for s in &self.template.structure {
            let start = (s.start_percent / 100.0 * total).clamp(0.0, total);
            let end = (s.end_percent / 100.0 * total).clamp(0.0, total);
            if end > start + 0.05 {
                windows.push((start, end, s.name.clone()));
            }
        }
        if windows.is_empty() {
            windows = vec![
                (0.0, total * 0.08, "intro".into()),
                (total * 0.08, total * 0.35, "content".into()),
                (total * 0.35, total * 0.70, "info".into()),
                (total * 0.70, total, "cta".into()),
            ];
        }

        let fontcolor = self
            .style
            .typography
            .color_palette
            .first()
            .cloned()
            .unwrap_or_else(|| "#FFFFFF".into());
        let fontcolor = if fontcolor.starts_with('#') {
            fontcolor
        } else {
            format!("#{}", fontcolor)
        };
        let font_prefix = vidcraft_composer::find_default_font()
            .map(|f| format!("fontfile='{}':", f.replace(':', "\\:")))
            .unwrap_or_default();

        let full = vidcraft_composer::escape_drawtext(text);
        let headline: String = text.chars().take(18).collect();
        let headline = vidcraft_composer::escape_drawtext(&headline);
        let highlight = if animations.is_empty() {
            String::new()
        } else {
            vidcraft_composer::escape_drawtext(&animations.join(" · "))
        };

        let mut filters: Vec<String> = Vec::new();
        let last_idx = windows.len().saturating_sub(1);
        for (idx, (start, end, name)) in windows.iter().enumerate() {
            let (content, size) = if idx == 0 {
                (headline.as_str(), 64)
            } else if idx == last_idx {
                ("关注 · 点赞 · 收藏", 48)
            } else if name.contains("info") || name.contains("data") || name.contains("overlay") {
                (
                    if highlight.is_empty() {
                        full.as_str()
                    } else {
                        highlight.as_str()
                    },
                    56,
                )
            } else {
                (full.as_str(), 44)
            };
            if content.is_empty() {
                continue;
            }
            filters.push(format!(
                "drawtext={}text='{}':fontcolor={}:fontsize={}:x=(w-text_w)/2:y=(h-text_h)/2:enable='between(t,{:.2},{:.2})':box=1:boxcolor=black@0.5:boxborderw=10",
                font_prefix, content, fontcolor, size,
                start, (end - 0.03).max(*start)
            ));
        }

        if filters.is_empty() {
            filters.push(format!(
                "drawtext={}text='{}':fontcolor={}:fontsize=44:x=(w-text_w)/2:y=(h-text_h)/2",
                font_prefix, full, fontcolor
            ));
        }

        let vf = filters.join(",");
        let status = std::process::Command::new("ffmpeg")
            .args(["-y", "-f", "lavfi", "-i"])
            .arg(format!(
                "color=c=0x101828:s={}x{}:d={:.2}",
                config.width, config.height, total
            ))
            .args(["-vf", &vf])
            .args([
                "-c:v",
                match config.codec.as_str() {
                    "h265" => "libx265",
                    "av1" => "libaom-av1",
                    _ => "libx264",
                },
            ])
            .args(["-b:v", &format!("{}M", config.bitrate_mbps)])
            .args(["-pix_fmt", "yuv420p", "-r", "30", "-t"])
            .arg(format!("{:.2}", total))
            .arg(output)
            .output()
            .map_err(|e| TemplateError::FfmpegNotFound(e.to_string()))?;

        if !status.status.success() {
            let stderr = String::from_utf8_lossy(&status.stderr);
            return Err(TemplateError::RenderFailed(stderr.to_string()));
        }

        Ok(())
    }

    /// Match extracted keywords to animation trigger rules.
    fn match_animations(&self, keywords: &[String]) -> Vec<String> {
        let mut matched = Vec::new();
        for trigger in self.template.animation_triggers.values() {
            for keyword in keywords {
                if keyword.contains(&trigger.keyword) || trigger.keyword.contains(keyword) {
                    matched.push(trigger.animation.clone());
                    break;
                }
            }
        }
        matched
    }
}

/// Detect template segments from cut analysis.
fn detect_template_segments(
    cut_analysis: &cut_detect::CutAnalysis,
    total_duration: f64,
) -> Vec<TemplateSegmentSpec> {
    let mut segments = Vec::new();

    if cut_analysis.cuts.is_empty() {
        // Single segment video
        segments.push(TemplateSegmentSpec {
            name: "full".into(),
            start_percent: 0.0,
            end_percent: 100.0,
        });
        return segments;
    }

    // Detect segments based on cut timing regularity
    // If cuts are evenly spaced, likely a template with fixed segments
    let _avg_shot = cut_analysis.avg_shot_duration_sec;
    let mut current_start = 0.0;

    for cut in &cut_analysis.cuts {
        let start_pct = (cut.timestamp_sec / total_duration * 100.0).min(99.0);
        segments.push(TemplateSegmentSpec {
            name: format!("segment_{}", segments.len()),
            start_percent: current_start,
            end_percent: start_pct,
        });
        current_start = start_pct;
    }

    // Add final segment
    segments.push(TemplateSegmentSpec {
        name: format!("segment_{}", segments.len()),
        start_percent: current_start,
        end_percent: 100.0,
    });

    // If too many segments, simplify to 4-segment template
    if segments.len() > 4 {
        segments = vec![
            TemplateSegmentSpec {
                name: "intro".into(),
                start_percent: 0.0,
                end_percent: 8.0,
            },
            TemplateSegmentSpec {
                name: "content".into(),
                start_percent: 8.0,
                end_percent: 35.0,
            },
            TemplateSegmentSpec {
                name: "info".into(),
                start_percent: 35.0,
                end_percent: 70.0,
            },
            TemplateSegmentSpec {
                name: "cta".into(),
                start_percent: 70.0,
                end_percent: 100.0,
            },
        ];
    }

    segments
}

/// Detect variable regions in a template.
fn detect_variable_regions(_segments: &[TemplateSegmentSpec]) -> Vec<VariableRegion> {
    // Standard variable regions for mass-production templates
    vec![
        VariableRegion {
            name: "title_text".into(),
            x: 0.1,
            y: 0.05,
            width: 0.8,
            height: 0.15,
            content_type: VariableContentType::Text,
        },
        VariableRegion {
            name: "main_content".into(),
            x: 0.1,
            y: 0.25,
            width: 0.8,
            height: 0.55,
            content_type: VariableContentType::Video,
        },
        VariableRegion {
            name: "data_overlay".into(),
            x: 0.1,
            y: 0.85,
            width: 0.8,
            height: 0.1,
            content_type: VariableContentType::DataWidget,
        },
    ]
}

/// Extract animation trigger rules from cut timing.
fn extract_animation_triggers(_cut_analysis: &cut_detect::CutAnalysis) -> Vec<AnimationTrigger> {
    // Standard triggers for mass-production templates
    vec![
        AnimationTrigger {
            keyword: "比分".into(),
            animation: "scoreboard_bounce".into(),
            trigger_at_percent: 35.0,
        },
        AnimationTrigger {
            keyword: "价格".into(),
            animation: "price_pop".into(),
            trigger_at_percent: 50.0,
        },
        AnimationTrigger {
            keyword: "发布".into(),
            animation: "breaking_news".into(),
            trigger_at_percent: 20.0,
        },
    ]
}

/// Extract keywords from a text string.
fn extract_keywords(text: &str) -> Vec<String> {
    // Simple keyword extraction: split on common delimiters and filter
    let mut keywords = Vec::new();

    // Extract numbers (scores, prices, percentages)
    for word in text.split(|c: char| !c.is_ascii_digit() && c != '.' && c != ':' && c != '%') {
        let trimmed = word.trim();
        if !trimmed.is_empty() && trimmed.chars().any(|c| c.is_ascii_digit()) {
            keywords.push(trimmed.to_string());
        }
    }

    // Extract known trigger keywords
    let trigger_words = [
        "比分",
        "绝杀",
        "涨停",
        "暴跌",
        "发布",
        "上市",
        "开售",
        "闭眼入",
        "平替",
        "必点",
        "几块钱",
        "回购",
        "酥脆",
        "好吃",
        "反转",
        "高能",
        "泪目",
        "恋情",
        "分手",
        "官宣",
        "塌房",
        "突发",
        "地震",
        "政策",
        "价格",
        "新品",
    ];

    for word in &trigger_words {
        if text.contains(word) {
            keywords.push(word.to_string());
        }
    }

    // If no keywords found, use the whole text as a keyword
    if keywords.is_empty() {
        keywords.push(text.to_string());
    }

    keywords
}

#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    #[error("Video not found: {0}")]
    VideoNotFound(String),

    #[error("Template extraction failed: {0}")]
    ExtractionFailed(String),

    #[error("Video is not template-based")]
    NotTemplateBased,

    #[error("Render failed: {0}")]
    RenderFailed(String),

    #[error("FFmpeg not found: {0}")]
    FfmpegNotFound(String),

    #[error("I/O error: {0}")]
    Io(String),
}
