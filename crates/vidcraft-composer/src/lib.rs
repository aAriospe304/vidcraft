//! VidCraft Post-Production Composer: color grading, transitions, animation overlay,
//! audio mixing, and multi-platform export.
//!
//! Fully offline. Handles:
//! - FFmpeg filter-based color grading (saturation/contrast/brightness/temperature)
//! - Animation overlay (text elements rendered via drawtext on the timeline)
//! - BGM mixing (--bgm)
//! - Multi-platform adaptive export (6 platforms)

use vidcraft_core::style::StyleProfile;
use std::path::{Path, PathBuf};

/// The post-production composer.
pub struct Composer {
    temp_dir: PathBuf,
}

/// Multi-platform export configuration.
#[derive(Debug, Clone)]
pub struct ExportConfig {
    pub platform: ExportPlatform,
    pub width: u32,
    pub height: u32,
    pub bitrate_mbps: f64,
    pub codec: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportPlatform {
    Douyin,
    Bilibili,
    Xiaohongshu,
    WechatVideo,
    YouTube,
    Instagram,
}

impl ExportPlatform {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "douyin" | "抖音" => Some(Self::Douyin),
            "bilibili" | "b站" => Some(Self::Bilibili),
            "xiaohongshu" | "小红书" => Some(Self::Xiaohongshu),
            "wechat" | "视频号" => Some(Self::WechatVideo),
            "youtube" | "yt" => Some(Self::YouTube),
            "instagram" | "ig" => Some(Self::Instagram),
            _ => None,
        }
    }

    pub fn default_config(&self) -> ExportConfig {
        match self {
            Self::Douyin => ExportConfig { platform: self.clone(), width: 1080, height: 1920, bitrate_mbps: 6.0, codec: "h264".into() },
            Self::Bilibili => ExportConfig { platform: self.clone(), width: 1920, height: 1080, bitrate_mbps: 10.0, codec: "h265".into() },
            Self::Xiaohongshu => ExportConfig { platform: self.clone(), width: 1080, height: 1440, bitrate_mbps: 4.0, codec: "h264".into() },
            Self::WechatVideo => ExportConfig { platform: self.clone(), width: 1080, height: 1080, bitrate_mbps: 5.0, codec: "h264".into() },
            Self::YouTube => ExportConfig { platform: self.clone(), width: 3840, height: 2160, bitrate_mbps: 45.0, codec: "av1".into() },
            Self::Instagram => ExportConfig { platform: self.clone(), width: 1080, height: 1920, bitrate_mbps: 4.0, codec: "h264".into() },
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Douyin => "Douyin",
            Self::Bilibili => "Bilibili",
            Self::Xiaohongshu => "Xiaohongshu",
            Self::WechatVideo => "WeChat Video",
            Self::YouTube => "YouTube",
            Self::Instagram => "Instagram",
        }
    }
}

/// Result of compositing.
#[derive(Debug, Clone)]
pub struct ComposeResult {
    pub output_path: String,
    pub duration_sec: f64,
    pub file_size_bytes: u64,
}

impl Composer {
    pub fn new() -> Self {
        let temp_dir = std::env::temp_dir().join(format!("vidcraft_compose_{}", std::process::id()));
        Self { temp_dir }
    }

    pub fn with_temp_dir(temp_dir: PathBuf) -> Self {
        Self { temp_dir }
    }

    /// Compose the final video: color grade → concat → animation overlay → BGM → export.
    pub async fn compose(
        &self,
        style: &StyleProfile,
        material_dir: &Path,
        animation_timeline: &vidcraft_animation::AnimationTimeline,
        export_config: &ExportConfig,
        bgm_path: Option<&Path>,
        output_path: &Path,
    ) -> Result<ComposeResult, ComposerError> {
        std::fs::create_dir_all(&self.temp_dir)
            .map_err(|e| ComposerError::Io(e.to_string()))?;

        tracing::info!(
            "Composing video for {} ({})", export_config.platform.name(), export_config.codec
        );

        // Step 1: Color grade all material clips
        let graded_dir = self.temp_dir.join("graded");
        let _ = std::fs::remove_dir_all(&graded_dir);
        std::fs::create_dir_all(&graded_dir).map_err(|e| ComposerError::Io(e.to_string()))?;

        let material_files = collect_material_files(material_dir)?;
        if material_files.is_empty() {
            return Err(ComposerError::ExportFailed(format!(
                "No material files found in {}", material_dir.display()
            )));
        }

        for (i, mat_path) in material_files.iter().enumerate() {
            let output = graded_dir.join(format!("shot_{:03}.mp4", i));
            let is_image = mat_path.extension()
                .and_then(|e| e.to_str())
                .map(|e| matches!(e.to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
                .unwrap_or(false);

            if is_image {
                // Turn still image into a 3s clip, then grade it
                let tmp_clip = self.temp_dir.join(format!("img_{:03}.mp4", i));
                image_to_clip(mat_path, &tmp_clip, export_config)?;
                apply_color_grade(&tmp_clip, &output, style)?;
            } else {
                apply_color_grade(mat_path, &output, style)?;
            }
        }

        // Step 2: Concatenate graded clips
        let grade_dir2 = graded_dir.clone();
        let concat_path = self.temp_dir.join("concat.mp4");
        concatenate_clips(&grade_dir2, &concat_path, style)?;

        // Step 3: Animation overlay (text elements)
        let overlay_path = self.temp_dir.join("overlay.mp4");
        apply_animation_overlay(&concat_path, &overlay_path, animation_timeline, style, export_config)?;

        // Step 4: Re-encode to platform spec (+ optional BGM)
        let final_path = self.temp_dir.join("final.mp4");
        reencode_to_platform(&overlay_path, &final_path, export_config, bgm_path, style)?;

        // Copy final output
        if let Some(parent) = output_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).ok();
            }
        }
        std::fs::copy(&final_path, output_path)
            .map_err(|e| ComposerError::Io(format!("Failed to copy output: {}", e)))?;

        let metadata = std::fs::metadata(output_path)
            .map_err(|e| ComposerError::Io(e.to_string()))?;

        Ok(ComposeResult {
            output_path: output_path.to_string_lossy().to_string(),
            duration_sec: 0.0,
            file_size_bytes: metadata.len(),
        })
    }
}

/// Collect all material files (video + image) from a directory, sorted.
fn collect_material_files(dir: &Path) -> Result<Vec<PathBuf>, ComposerError> {
    let mut files = Vec::new();
    if dir.exists() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().map_or(false, |e| {
                matches!(e.to_str().map(|s| s.to_lowercase()).as_deref(),
                    Some("mp4") | Some("mov") | Some("mkv") | Some("avi") | Some("webm")
                    | Some("png") | Some("jpg") | Some("jpeg") | Some("webp"))
            }) {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Convert a still image to a short clip at target resolution.
fn image_to_clip(input: &Path, output: &Path, config: &ExportConfig) -> Result<(), ComposerError> {
    let vf = format!(
        "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:black",
        config.width, config.height, config.width, config.height
    );
    run_ffmpeg(&[
        "-y", "-loop", "1", "-i", &input.to_string_lossy(),
        "-t", "3", "-vf", &vf, "-r", "30",
        "-c:v", "libx264", "-pix_fmt", "yuv420p",
        &output.to_string_lossy(),
    ])
}

/// Apply color grading to a single clip using FFmpeg filters.
fn apply_color_grade(input: &Path, output: &Path, style: &StyleProfile) -> Result<(), ComposerError> {
    let mut filters = Vec::new();
    let sat = style.color.saturation.clamp(0.0, 2.0);
    let contrast = style.color.contrast.clamp(0.1, 3.0);
    let brightness = match style.color.brightness_bias {
        vidcraft_core::style::BrightnessBias::Overexposed => 0.08,
        vidcraft_core::style::BrightnessBias::Underexposed => -0.08,
        vidcraft_core::style::BrightnessBias::Normal => 0.0,
    };
    filters.push(format!("eq=saturation={:.3}:contrast={:.3}:brightness={:.3}", sat, contrast, brightness));

    let temp = style.color.temperature_value;
    if temp > 0.55 {
        let warmth = (temp - 0.5) * 2.0;
        filters.push(format!("colorbalance=rs={:.3}:bs=-{:.3}", warmth * 0.15, warmth * 0.15));
    } else if temp < 0.45 {
        let coolness = (0.5 - temp) * 2.0;
        filters.push(format!("colorbalance=rs=-{:.3}:bs={:.3}", coolness * 0.15, coolness * 0.15));
    }

    let filter_chain = filters.join(",");
    run_ffmpeg(&[
        "-y", "-i", &input.to_string_lossy(),
        "-vf", &filter_chain,
        "-c:a", "copy",
        "-c:v", "libx264", "-pix_fmt", "yuv420p",
        &output.to_string_lossy(),
    ])
}

/// Concatenate graded clips (hard cuts) using FFmpeg concat demuxer.
fn concatenate_clips(clips_dir: &Path, output: &Path, _style: &StyleProfile) -> Result<(), ComposerError> {
    let concat_file = clips_dir.parent().unwrap().join("concat.txt");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(clips_dir)
        .map_err(|e| ComposerError::Io(e.to_string()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map_or(false, |e| e == "mp4"))
        .collect();
    entries.sort();

    let mut list_content = String::new();
    for path in &entries {
        list_content.push_str(&format!("file '{}'\n", path.to_string_lossy().replace('\\', "/")));
    }
    std::fs::write(&concat_file, &list_content).map_err(|e| ComposerError::Io(e.to_string()))?;

    run_ffmpeg(&[
        "-y", "-f", "concat", "-safe", "0", "-i", &concat_file.to_string_lossy(),
        "-c", "copy", &output.to_string_lossy(),
    ])
}

/// Find a default font file for drawtext (needed on Windows where fontconfig has no default).
pub fn find_default_font() -> Option<String> {
    let candidates = [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/System/Library/Fonts/PingFang.ttc",
    ];
    candidates.iter().find(|p| std::path::Path::new(p).exists()).map(|s| s.to_string())
}

/// Overlay animation text elements onto the video using FFmpeg drawtext.
fn apply_animation_overlay(
    input: &Path,
    output: &Path,
    timeline: &vidcraft_animation::AnimationTimeline,
    _style: &StyleProfile,
    _config: &ExportConfig,
) -> Result<(), ComposerError> {
    if timeline.elements.is_empty() {
        // Nothing to overlay — just copy
        return std::fs::copy(input, output)
            .map(|_| ())
            .map_err(|e| ComposerError::Io(e.to_string()));
    }

    // Windows ffmpeg has no fontconfig default config — pass an explicit fontfile
    let font_prefix = match find_default_font() {
        Some(f) => format!("fontfile='{}':", f.replace(':', "\\:")),
        None => String::new(),
    };

    let mut filters: Vec<String> = Vec::new();
    for el in &timeline.elements {
        let start = el.keyframes.entrance.start_sec;
        let end = el.keyframes.exit.start_sec + el.keyframes.exit.duration_sec;
        let content = el.content
            .replace('\\', "\\\\")
            .replace('\'', "\\'")
            .replace(':', "\\:")
            .replace('%', "\\%")
            .replace('\n', " ");
        if content.trim().is_empty() { continue; }

        let fontsize = (el.style.font_size.unwrap_or(40.0) as u32).clamp(20, 120);
        let color = el.style.color.clone().unwrap_or_else(|| "#FFFFFF".into());
        let color = if color.starts_with('#') { color } else { format!("#{}", color) };

        filters.push(format!(
            "drawtext={}text='{}':fontcolor={}:fontsize={}:x=(w-text_w)/2:y=h*{}:enable='between(t,{:.2},{:.2})':box=1:boxcolor=black@0.35:boxborderw=8",
            font_prefix, content, color, fontsize, el.keyframes.entrance.to_state.y.clamp(0.0, 0.9), start, end
        ));
    }

    if filters.is_empty() {
        return std::fs::copy(input, output).map(|_| ()).map_err(|e| ComposerError::Io(e.to_string()));
    }

    let vf = filters.join(",");
    run_ffmpeg(&[
        "-y", "-i", &input.to_string_lossy(),
        "-vf", &vf, "-c:v", "libx264", "-pix_fmt", "yuv420p",
        "-c:a", "copy", &output.to_string_lossy(),
    ])
    .or_else(|_| {
        // drawtext might not be available (no fontconfig on some builds); fall back to raw copy
        tracing::warn!("Animation overlay failed (drawtext unavailable?), continuing without overlay");
        std::fs::copy(input, output).map(|_| ()).map_err(|e| ComposerError::Io(e.to_string()))
    })
}

/// Re-encode video to target platform specification, optionally mixing BGM.
fn reencode_to_platform(
    input: &Path,
    output: &Path,
    config: &ExportConfig,
    bgm_path: Option<&Path>,
    style: &StyleProfile,
) -> Result<(), ComposerError> {
    let codec = match config.codec.as_str() {
        "h265" | "hevc" => "libx265",
        "av1" => "libaom-av1",
        _ => "libx264",
    };
    let scale = format!(
        "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:black",
        config.width, config.height, config.width, config.height
    );
    let bitrate = format!("{}M", config.bitrate_mbps);

    let mut args: Vec<String> = vec![
        "-y".into(), "-i".into(), input.to_string_lossy().to_string(),
    ];

    if let Some(bgm) = bgm_path {
        if bgm.exists() {
            args.push("-stream_loop".into()); args.push("-1".into());
            args.push("-i".into()); args.push(bgm.to_string_lossy().to_string());
        }
    }

    args.extend([
        "-vf".into(), scale,
        "-c:v".into(), codec.into(),
        "-b:v".into(), bitrate,
        "-pix_fmt".into(), "yuv420p".into(),
    ]);

    if bgm_path.map_or(false, |p| p.exists()) {
        let vol_db = style.audio.bgm.volume_db.unwrap_or(-18.0);
        let vol = (10f64).powf(vol_db / 20.0);
        args.extend([
            "-filter_complex".into(),
            format!("[0:a][1:a]amix=inputs=2:duration=first[aout]"),
            "-map".into(), "0:v".into(),
            "-map".into(), "[aout]".into(),
            "-c:a".into(), "aac".into(),
            "-b:a".into(), "128k".into(),
            "-shortest".into(),
        ]);
        let _ = vol; // volume factor reserved for future per-track control
    } else {
        args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "128k".into()]);
    }

    args.push(output.to_string_lossy().to_string());

    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_ffmpeg(&arg_refs)
}

/// Helper to run an FFmpeg command with arguments.
fn run_ffmpeg(args: &[&str]) -> Result<(), ComposerError> {
    let status = std::process::Command::new("ffmpeg")
        .args(args)
        .output()
        .map_err(|e| ComposerError::FfmpegNotFound(format!("ffmpeg: {}", e)))?;
    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(ComposerError::ExportFailed(stderr.to_string()));
    }
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum ComposerError {
    #[error("FFmpeg not found: {0}")]
    FfmpegNotFound(String),
    #[error("Export failed: {0}")]
    ExportFailed(String),
    #[error("I/O error: {0}")]
    Io(String),
}

impl From<std::io::Error> for ComposerError {
    fn from(e: std::io::Error) -> Self {
        ComposerError::Io(e.to_string())
    }
}