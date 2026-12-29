//! VidCraft Post-Production Composer: color grading, shot trimming, transitions,
//! animation overlay, audio mixing, and multi-platform export.
//!
//! Fully offline pipeline stages:
//! 1. normalize + color-grade every material clip (scaled to export size, fps 30,
//!    trimmed/looped to the storyboard shot duration, silent-audio padded)
//! 2. concatenate — hard cuts via concat demuxer, or crossfade (xfade) when
//!    the style's transition distribution favours dissolves
//! 3. animation overlay (drawtext with keyframe enable windows)
//! 4. re-encode to platform spec + optional BGM mix (volume from style)

pub mod lut;

use std::path::{Path, PathBuf};
use vidcraft_core::style::StyleProfile;

/// Audio streams the composer can mix into the final render.
///
/// * `bgm` — background music (looped to the video length, level from
///   `style.audio.bgm.volume_db`)
/// * `voiceover` — the creator's own recording; when present it becomes the
///   primary track and the music is side-chain ducked under it
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioBed<'a> {
    /// Background music.
    pub bgm: Option<&'a Path>,
    /// Creator voiceover.
    pub voiceover: Option<&'a Path>,
    /// How much the music ducks under speech, in dB (default 9).
    pub duck_db: f64,
}

impl<'a> AudioBed<'a> {
    /// Music only.
    pub fn music(bgm: Option<&'a Path>) -> Self {
        Self {
            bgm,
            ..Default::default()
        }
    }

    /// Voiceover, optionally over music.
    pub fn voice(voiceover: &'a Path, bgm: Option<&'a Path>) -> Self {
        Self {
            bgm,
            voiceover: Some(voiceover),
            duck_db: 9.0,
        }
    }

    fn has_voice(&self) -> bool {
        self.voiceover.is_some_and(|p| p.exists())
    }

    fn has_music(&self) -> bool {
        self.bgm.is_some_and(|p| p.exists())
    }
}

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
    /// Hardware-encode with NVENC (falls back to x264/x265 when unavailable).
    pub gpu: bool,
    /// Optional `.cube` LUT: replaces the automatic per-style grade.
    pub lut: Option<PathBuf>,
    /// Override the transition used between shots (any FFmpeg `xfade` name).
    pub transition: Option<String>,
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
    #[allow(clippy::should_implement_trait)]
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
            Self::Douyin => ExportConfig {
                platform: self.clone(),
                width: 1080,
                height: 1920,
                bitrate_mbps: 6.0,
                codec: "h264".into(),
                gpu: false,
                lut: None,
                transition: None,
            },
            Self::Bilibili => ExportConfig {
                platform: self.clone(),
                width: 1920,
                height: 1080,
                bitrate_mbps: 10.0,
                codec: "h265".into(),
                gpu: false,
                lut: None,
                transition: None,
            },
            Self::Xiaohongshu => ExportConfig {
                platform: self.clone(),
                width: 1080,
                height: 1440,
                bitrate_mbps: 4.0,
                codec: "h264".into(),
                gpu: false,
                lut: None,
                transition: None,
            },
            Self::WechatVideo => ExportConfig {
                platform: self.clone(),
                width: 1080,
                height: 1080,
                bitrate_mbps: 5.0,
                codec: "h264".into(),
                gpu: false,
                lut: None,
                transition: None,
            },
            Self::YouTube => ExportConfig {
                platform: self.clone(),
                width: 3840,
                height: 2160,
                bitrate_mbps: 45.0,
                codec: "av1".into(),
                gpu: false,
                lut: None,
                transition: None,
            },
            Self::Instagram => ExportConfig {
                platform: self.clone(),
                width: 1080,
                height: 1920,
                bitrate_mbps: 4.0,
                codec: "h264".into(),
                gpu: false,
                lut: None,
                transition: None,
            },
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
        let temp_dir =
            std::env::temp_dir().join(format!("vidcraft_compose_{}", std::process::id()));
        Self { temp_dir }
    }

    pub fn with_temp_dir(temp_dir: PathBuf) -> Self {
        Self { temp_dir }
    }

    /// Compose the final video.
    ///
    /// `shot_durations` aligns with the sorted material files and trims/loops
    /// each clip to the storyboard shot length.
    #[allow(clippy::too_many_arguments)]
    pub async fn compose(
        &self,
        style: &StyleProfile,
        material_dir: &Path,
        shot_durations: &[f64],
        animation_timeline: &vidcraft_animation::AnimationTimeline,
        export_config: &ExportConfig,
        bgm_path: Option<&Path>,
        output_path: &Path,
    ) -> Result<ComposeResult, ComposerError> {
        self.compose_with_audio(
            style,
            material_dir,
            shot_durations,
            animation_timeline,
            export_config,
            AudioBed::music(bgm_path),
            output_path,
        )
        .await
    }

    /// Compose with an explicit audio bed (music and/or creator voiceover).
    #[allow(clippy::too_many_arguments)]
    pub async fn compose_with_audio(
        &self,
        style: &StyleProfile,
        material_dir: &Path,
        shot_durations: &[f64],
        animation_timeline: &vidcraft_animation::AnimationTimeline,
        export_config: &ExportConfig,
        audio: AudioBed<'_>,
        output_path: &Path,
    ) -> Result<ComposeResult, ComposerError> {
        std::fs::create_dir_all(&self.temp_dir).map_err(|e| ComposerError::Io(e.to_string()))?;

        tracing::info!(
            "Composing video for {} ({})",
            export_config.platform.name(),
            export_config.codec
        );

        // ── Step 1: normalize + trim + color grade every clip ──
        let graded_dir = self.temp_dir.join("graded");
        let _ = std::fs::remove_dir_all(&graded_dir);
        std::fs::create_dir_all(&graded_dir).map_err(|e| ComposerError::Io(e.to_string()))?;

        let material_files = collect_material_files(material_dir)?;
        if material_files.is_empty() {
            return Err(ComposerError::ExportFailed(format!(
                "No material files found in {}",
                material_dir.display()
            )));
        }

        let mut clip_durations: Vec<f64> = Vec::new();
        for (i, mat_path) in material_files.iter().enumerate() {
            let output = graded_dir.join(format!("shot_{:03}.mp4", i));
            let dur = shot_durations.get(i).copied().unwrap_or(0.0).max(0.0);
            let is_image = mat_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| matches!(e.to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
                .unwrap_or(false);

            if is_image {
                let tmp_clip = self.temp_dir.join(format!("img_{:03}.mp4", i));
                image_to_clip(
                    mat_path,
                    &tmp_clip,
                    export_config,
                    if dur > 0.0 { dur } else { 3.0 },
                )?;
                grade_clip(&tmp_clip, &output, style, export_config, None)?;
                clip_durations.push(if dur > 0.0 { dur } else { 3.0 });
            } else {
                grade_clip(
                    mat_path,
                    &output,
                    style,
                    export_config,
                    if dur > 0.0 { Some(dur) } else { None },
                )?;
                clip_durations.push(if dur > 0.0 {
                    dur
                } else {
                    probe_duration(mat_path).unwrap_or(3.0)
                });
            }
        }

        // ── Step 2: concatenate (hard cuts or xfade crossfade) ──
        let concat_path = self.temp_dir.join("concat.mp4");
        let dissolve_ratio = style.transitions.distribution.dissolve;
        let clips: Vec<PathBuf> = (0..material_files.len())
            .map(|i| graded_dir.join(format!("shot_{:03}.mp4", i)))
            .collect();
        let used_xfade = if dissolve_ratio >= 0.25 && clips.len() >= 2 {
            match concat_with_xfade(
                &clips,
                &clip_durations,
                &concat_path,
                style.transitions.average_duration_sec.clamp(0.2, 1.0),
                export_config,
            ) {
                Ok(()) => {
                    tracing::info!(
                        "Transitions: xfade crossfade (dissolve ratio {:.2})",
                        dissolve_ratio
                    );
                    true
                }
                Err(e) => {
                    tracing::warn!("xfade failed ({}), falling back to hard cuts", e);
                    concatenate_clips(&graded_dir, &concat_path, style)?;
                    false
                }
            }
        } else {
            concatenate_clips(&graded_dir, &concat_path, style)?;
            false
        };
        let _ = used_xfade;

        // ── Step 3: animation overlay (text elements) ──
        let overlay_path = self.temp_dir.join("overlay.mp4");
        apply_animation_overlay(
            &concat_path,
            &overlay_path,
            animation_timeline,
            style,
            export_config,
        )?;

        // ── Step 4: re-encode to platform spec (+ music / voiceover bed) ──
        let final_path = self.temp_dir.join("final.mp4");
        reencode_to_platform(&overlay_path, &final_path, export_config, &audio, style)?;

        // Copy final output
        if let Some(parent) = output_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).ok();
        }
        std::fs::copy(&final_path, output_path)
            .map_err(|e| ComposerError::Io(format!("Failed to copy output: {}", e)))?;

        let metadata =
            std::fs::metadata(output_path).map_err(|e| ComposerError::Io(e.to_string()))?;

        let total_duration: f64 = clip_durations.iter().sum();

        Ok(ComposeResult {
            output_path: output_path.to_string_lossy().to_string(),
            duration_sec: total_duration,
            file_size_bytes: metadata.len(),
        })
    }
}

impl Default for Composer {
    fn default() -> Self {
        Self::new()
    }
}

/// Collect all material files (video + image) from a directory, sorted.
fn collect_material_files(dir: &Path) -> Result<Vec<PathBuf>, ComposerError> {
    let mut files = Vec::new();
    if dir.exists() {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().is_some_and(|e| {
                matches!(
                    e.to_str().map(|s| s.to_lowercase()).as_deref(),
                    Some("mp4")
                        | Some("mov")
                        | Some("mkv")
                        | Some("avi")
                        | Some("webm")
                        | Some("png")
                        | Some("jpg")
                        | Some("jpeg")
                        | Some("webp")
                )
            }) {
                files.push(path);
            }
        }
    }
    files.sort();
    Ok(files)
}

/// Probe duration via ffprobe (seconds).
fn probe_duration(path: &Path) -> Option<f64> {
    let out = std::process::Command::new("ffprobe")
        .args(["-v", "quiet", "-print_format", "json", "-show_format"])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    v["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
}

/// Check whether a file has an audio stream.
fn has_audio(path: &Path) -> bool {
    let out = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=codec_type",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).contains('a'),
        Err(_) => false,
    }
}

/// Convert a still image into a clip at target size for `dur` seconds.
fn image_to_clip(
    input: &Path,
    output: &Path,
    config: &ExportConfig,
    dur: f64,
) -> Result<(), ComposerError> {
    let vf = format!(
        "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:black,fps=30",
        config.width, config.height, config.width, config.height
    );
    run_ffmpeg(&[
        "-y",
        "-loop",
        "1",
        "-t",
        &format!("{:.2}", dur),
        "-i",
        &input.to_string_lossy(),
        "-vf",
        &vf,
        "-r",
        "30",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        &output.to_string_lossy(),
    ])
}

/// Normalize (size/fps) + color grade + trim/loop to `dur` (if given), and
/// guarantee an audio track (silence padded) so downstream filters are uniform.
fn grade_clip(
    input: &Path,
    output: &Path,
    style: &StyleProfile,
    config: &ExportConfig,
    dur: Option<f64>,
) -> Result<(), ComposerError> {
    // NOTE: style.color.saturation / contrast are measured 0..1 values (analysis
    // output), while FFmpeg's eq filters are multipliers (1.0 = unchanged).
    // Map measured → multiplier around a neutral baseline of 0.45.
    let sat_mult = (0.60 + (style.color.saturation - 0.45) * 2.5).clamp(0.50, 2.00);
    let con_mult = (0.70 + (style.color.contrast - 0.45) * 1.5).clamp(0.60, 2.00);
    let brightness = match style.color.brightness_bias {
        vidcraft_core::style::BrightnessBias::Overexposed => 0.06,
        vidcraft_core::style::BrightnessBias::Underexposed => -0.06,
        vidcraft_core::style::BrightnessBias::Normal => 0.0,
    };
    let mut vf = format!(
        "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:black,fps=30",
        config.width, config.height, config.width, config.height
    );

    // A supplied .cube replaces the measured grade: applying both would grade twice.
    if let Some(lut) = config.lut.as_ref().filter(|p| p.exists()) {
        vf.push_str(&format!(
            ",lut3d=file='{}'",
            lut.to_string_lossy()
                .replace('\\', "/")
                .replace(':', "\\\\:")
        ));
        return grade_with_vf(input, output, &vf, config, dur);
    }

    vf.push_str(&format!(
        ",eq=saturation={:.3}:contrast={:.3}:brightness={:.3}",
        sat_mult, con_mult, brightness
    ));

    let temp = style.color.temperature_value;
    if temp > 0.55 {
        let warmth = (temp - 0.5) * 2.0;
        vf.push_str(&format!(
            ",colorbalance=rs={:.3}:bs=-{:.3}",
            warmth * 0.15,
            warmth * 0.15
        ));
    } else if temp < 0.45 {
        let coolness = (0.5 - temp) * 2.0;
        vf.push_str(&format!(
            ",colorbalance=rs=-{:.3}:bs={:.3}",
            coolness * 0.15,
            coolness * 0.15
        ));
    }

    let src_has_audio = has_audio(input);
    let mut args: Vec<String> = vec!["-y".into()];
    if dur.is_some() {
        args.push("-stream_loop".into());
        args.push("-1".into());
    }
    args.push("-i".into());
    args.push(input.to_string_lossy().to_string());
    if !src_has_audio {
        args.push("-f".into());
        args.push("lavfi".into());
        args.push("-i".into());
        args.push("anullsrc=r=44100:cl=stereo".into());
    }
    if let Some(d) = dur {
        args.push("-t".into());
        args.push(format!("{:.2}", d));
    }
    args.push("-vf".into());
    args.push(vf);
    if !src_has_audio {
        args.push("-map".into());
        args.push("0:v:0".into());
        args.push("-map".into());
        args.push("1:a:0".into());
    }
    args.push("-c:v".into());
    args.push("libx264".into());
    args.push("-pix_fmt".into());
    args.push("yuv420p".into());
    args.push("-c:a".into());
    args.push("aac".into());
    args.push("-ar".into());
    args.push("44100".into());
    args.push("-ac".into());
    args.push("2".into());
    args.push(output.to_string_lossy().to_string());

    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_ffmpeg(&arg_refs)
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
    candidates
        .iter()
        .find(|p| std::path::Path::new(p).exists())
        .map(|s| s.to_string())
}

/// Escape a text for use inside an ffmpeg drawtext filter value.
pub fn escape_drawtext(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace(':', "\\:")
        .replace('%', "\\%")
        .replace('\n', " ")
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
        return std::fs::copy(input, output)
            .map(|_| ())
            .map_err(|e| ComposerError::Io(e.to_string()));
    }

    let font_prefix = match find_default_font() {
        Some(f) => format!("fontfile='{}':", f.replace(':', "\\:")),
        None => String::new(),
    };

    let mut filters: Vec<String> = Vec::new();
    for el in &timeline.elements {
        let start = el.keyframes.entrance.start_sec.max(0.0);
        let end = el.keyframes.exit.start_sec + el.keyframes.exit.duration_sec;
        let drawable: String = el
            .content
            .chars()
            .filter(|c| {
                let cp = *c as u32;
                cp <= 0xFFFF && !(0x1F000..=0x1FAFF).contains(&cp)
            })
            .collect();
        let content = escape_drawtext(&drawable);
        if content.trim().is_empty() {
            continue;
        }

        let fontsize = (el.style.font_size.unwrap_or(40.0) as u32).clamp(20, 120);
        let color = el.style.color.clone().unwrap_or_else(|| "#FFFFFF".into());
        let color = if color.starts_with('#') {
            color
        } else {
            format!("#{}", color)
        };

        // Subtitles are anchored to the bottom edge; every other element keeps
        // its keyframed relative position.
        let (x_expr, y_expr, box_color, box_border) =
            if matches!(el.element_type, vidcraft_animation::ElementType::Subtitle) {
                (
                    "(w-text_w)/2".to_string(),
                    "h-text_h-56".to_string(),
                    "black@0.62",
                    10,
                )
            } else {
                (
                    "(w-text_w)/2".to_string(),
                    format!("h*{:.3}", el.keyframes.entrance.to_state.y.clamp(0.0, 0.9)),
                    "black@0.35",
                    8,
                )
            };

        filters.push(format!(
            "drawtext={}text='{}':fontcolor={}:fontsize={}:x={}:y={}:enable='between(t,{:.2},{:.2})':box=1:boxcolor={}:boxborderw={}",
            font_prefix, content, color, fontsize, x_expr, y_expr, start, end, box_color, box_border
        ));
    }

    if filters.is_empty() {
        return std::fs::copy(input, output)
            .map(|_| ())
            .map_err(|e| ComposerError::Io(e.to_string()));
    }

    let vf = filters.join(",");
    run_ffmpeg(&[
        "-y",
        "-i",
        &input.to_string_lossy(),
        "-vf",
        &vf,
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "copy",
        &output.to_string_lossy(),
    ])
    .or_else(|_| {
        tracing::warn!(
            "Animation overlay failed (drawtext unavailable?), continuing without overlay"
        );
        std::fs::copy(input, output)
            .map(|_| ())
            .map_err(|e| ComposerError::Io(e.to_string()))
    })
}

/// Concatenate graded clips (hard cuts) using FFmpeg concat demuxer.
fn concatenate_clips(
    clips_dir: &Path,
    output: &Path,
    _style: &StyleProfile,
) -> Result<(), ComposerError> {
    let concat_file = clips_dir.parent().unwrap().join("concat.txt");
    let mut entries: Vec<PathBuf> = std::fs::read_dir(clips_dir)
        .map_err(|e| ComposerError::Io(e.to_string()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "mp4"))
        .collect();
    entries.sort();

    let mut list_content = String::new();
    for path in &entries {
        list_content.push_str(&format!(
            "file '{}'\n",
            path.to_string_lossy().replace('\\', "/")
        ));
    }
    std::fs::write(&concat_file, &list_content).map_err(|e| ComposerError::Io(e.to_string()))?;

    run_ffmpeg(&[
        "-y",
        "-f",
        "concat",
        "-safe",
        "0",
        "-i",
        &concat_file.to_string_lossy(),
        "-c",
        "copy",
        &output.to_string_lossy(),
    ])
}

/// Concatenate clips with crossfade (xfade) transitions.
fn concat_with_xfade(
    clips: &[PathBuf],
    durations: &[f64],
    output: &Path,
    xfade_dur: f64,
    config: &ExportConfig,
) -> Result<(), ComposerError> {
    let n = clips.len();
    if n < 2 {
        return concatenate_clips(clips[0].parent().unwrap(), output, &StyleProfile::new("x"));
    }

    let mut inputs: Vec<String> = Vec::new();
    for c in clips {
        inputs.push("-i".into());
        inputs.push(c.to_string_lossy().to_string());
    }

    // Build xfade chain: [0:v][1:v]xfade=...[vx1]; [vx1][2:v]xfade=...[vout]
    let mut chains: Vec<String> = Vec::new();
    let mut vprev = "[0:v]".to_string();
    let mut elapsed = durations[0];
    for (i, d) in durations.iter().enumerate().skip(1) {
        let offset = (elapsed - xfade_dur).max(0.0);
        let label = if i == n - 1 {
            "[vout]".to_string()
        } else {
            format!("[vx{}]", i)
        };
        chains.push(format!(
            "{}[{}:v]xfade=transition={}:duration={:.2}:offset={:.2}{}",
            vprev,
            i,
            config.transition.as_deref().unwrap_or("fade"),
            xfade_dur,
            offset,
            label
        ));
        vprev = label;
        elapsed += d - xfade_dur;
    }

    // Audio: matching acrossfade chain so audio length == video length
    let mut aprev = "[0:a]".to_string();
    for i in 1..n {
        let label = if i == n - 1 {
            "[aout]".to_string()
        } else {
            format!("[ax{}]", i)
        };
        chains.push(format!(
            "{}[{}:a]acrossfade=d={:.2}{}",
            aprev, i, xfade_dur, label
        ));
        aprev = label;
    }
    let filter = chains.join(";");

    let mut args: Vec<String> = vec!["-y".into()];
    args.extend(inputs);
    args.push("-filter_complex".into());
    args.push(filter);
    args.push("-map".into());
    args.push("[vout]".into());
    args.push("-map".into());
    args.push("[aout]".into());
    args.push("-c:v".into());
    args.push("libx264".into());
    args.push("-pix_fmt".into());
    args.push("yuv420p".into());
    args.push("-r".into());
    args.push("30".into());
    args.push("-s".into());
    args.push(format!("{}x{}", config.width, config.height));
    args.push("-c:a".into());
    args.push("aac".into());
    args.push("-b:a".into());
    args.push("128k".into());
    args.push("-shortest".into());
    args.push(output.to_string_lossy().to_string());

    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_ffmpeg(&arg_refs)
}

/// Re-encode video to target platform specification and mix the audio bed.
///
/// Three cases:
/// * voiceover only  → voiceover is the audio track, padded with silence to the
///   video length (`apad`), so the picture is never cut short.
/// * music only      → music is looped and mixed under the (silent) clip audio.
/// * both            → music is ducked under the voice with
///   `sidechaincompress`, then mixed, then limited to avoid clipping.
fn reencode_to_platform(
    input: &Path,
    output: &Path,
    config: &ExportConfig,
    audio: &AudioBed<'_>,
    style: &StyleProfile,
) -> Result<(), ComposerError> {
    // NVENC keeps the same output but moves the encode to the GPU; the source
    // filters stay on the CPU, so this is hardware *encoding*, not compositing.
    let (codec, nvenc_preset) = if config.gpu {
        let gpu_codec = match config.codec.as_str() {
            "h265" | "hevc" => "hevc_nvenc",
            "av1" => "av1_nvenc",
            _ => "h264_nvenc",
        };
        (gpu_codec, Some("p5"))
    } else {
        (
            match config.codec.as_str() {
                "h265" | "hevc" => "libx265",
                "av1" => "libaom-av1",
                _ => "libx264",
            },
            None,
        )
    };
    let scale = format!(
        "scale={}:{}:force_original_aspect_ratio=decrease,pad={}:{}:(ow-iw)/2:(oh-ih)/2:black,fps=30",
        config.width, config.height, config.width, config.height
    );
    let bitrate = format!("{}M", config.bitrate_mbps);

    let has_voice = audio.has_voice();
    let has_music = audio.has_music();

    let mut args: Vec<String> = vec![
        "-y".into(),
        "-i".into(),
        input.to_string_lossy().to_string(),
    ];

    // input 1 = voiceover, input 2 = music (looped)
    if has_voice {
        args.push("-i".into());
        args.push(audio.voiceover.unwrap().to_string_lossy().to_string());
    }
    if has_music {
        args.push("-stream_loop".into());
        args.push("-1".into());
        args.push("-i".into());
        args.push(audio.bgm.unwrap().to_string_lossy().to_string());
    }

    let music_idx = if has_voice { 2 } else { 1 };
    let bgm_db = style.audio.bgm.volume_db.unwrap_or(-18.0);
    let bgm_gain = (10f64).powf(bgm_db / 20.0);
    // FFmpeg caps sidechaincompress ratio at 20; map the duck depth in dB onto
    // that range (9 dB of ducking ≈ 15:1, which reads as "music steps back").
    let duck_ratio = (2.0 + audio.duck_db.max(0.0) * 1.5).clamp(1.0, 20.0);

    args.extend([
        "-vf".into(),
        scale,
        "-c:v".into(),
        codec.into(),
        "-b:v".into(),
        bitrate,
        "-pix_fmt".into(),
        "yuv420p".into(),
    ]);

    if let Some(preset) = nvenc_preset {
        args.extend([
            "-preset".into(),
            preset.into(),
            "-rc".into(),
            "vbr".into(),
            "-tune".into(),
            "hq".into(),
        ]);
    }

    if has_voice && has_music {
        let filter = format!(
            "[{m}:a]volume={g:.4}[bed];             [bed][1:a]sidechaincompress=threshold=0.03:ratio={r:.1}:attack=15:release=320:makeup=1[ducked];             [ducked][1:a]amix=inputs=2:duration=longest:normalize=0[mixed];             [mixed]alimiter=limit=0.95[aout]",
            m = music_idx,
            g = bgm_gain,
            r = duck_ratio
        );
        args.extend([
            "-filter_complex".into(),
            filter,
            "-map".into(),
            "0:v".into(),
            "-map".into(),
            "[aout]".into(),
        ]);
    } else if has_voice {
        args.extend([
            "-filter_complex".into(),
            "[1:a]apad[aout]".into(),
            "-map".into(),
            "0:v".into(),
            "-map".into(),
            "[aout]".into(),
        ]);
    } else if has_music {
        args.extend([
            "-filter_complex".into(),
            format!(
                "[{m}:a]volume={g:.4}[bgm];[0:a][bgm]amix=inputs=2:duration=first:dropout_transition=0[aout]",
                m = music_idx,
                g = bgm_gain
            ),
            "-map".into(),
            "0:v".into(),
            "-map".into(),
            "[aout]".into(),
        ]);
    }

    args.extend([
        "-c:a".into(),
        "aac".into(),
        "-b:a".into(),
        "128k".into(),
        "-shortest".into(),
        output.to_string_lossy().to_string(),
    ]);

    if nvenc_preset.is_some() {
        tracing::info!("Encoding with {} (NVENC, preset p5)", codec);
    }
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match run_ffmpeg(&arg_refs) {
        Ok(()) => Ok(()),
        Err(e) if nvenc_preset.is_some() => {
            // NVENC missing/unsupported on this machine: redo the same graph on CPU.
            tracing::warn!("NVENC encode failed ({e}); retrying with libx264");
            let mut cpu: Vec<String> = args.clone();
            if let Some(pos) = cpu.iter().position(|a| *a == codec) {
                cpu[pos] = "libx264".into();
            }
            cpu.retain(|a| {
                a != "-preset" && a != "p5" && a != "-rc" && a != "vbr" && a != "-tune" && a != "hq"
            });
            let refs: Vec<&str> = cpu.iter().map(|s| s.as_str()).collect();
            run_ffmpeg(&refs)
        }
        Err(e) => Err(e),
    }
}

/// Render a clip with an explicit filter chain (used by the LUT path, which skips
/// the measured grading but keeps the same scale/audio handling as `grade_clip`).
fn grade_with_vf(
    input: &Path,
    output: &Path,
    vf: &str,
    _config: &ExportConfig,
    dur: Option<f64>,
) -> Result<(), ComposerError> {
    let src_has_audio = has_audio(input);
    let mut args: Vec<String> = vec!["-y".into()];
    if dur.is_some() {
        args.push("-stream_loop".into());
        args.push("-1".into());
    }
    args.push("-i".into());
    args.push(input.to_string_lossy().to_string());
    if !src_has_audio {
        args.extend([
            "-f".into(),
            "lavfi".into(),
            "-i".into(),
            "anullsrc=r=44100:cl=stereo".into(),
        ]);
    }
    if let Some(d) = dur {
        args.push("-t".into());
        args.push(format!("{d:.2}"));
    }
    args.push("-vf".into());
    args.push(vf.to_string());
    if !src_has_audio {
        args.extend(["-map".into(), "0:v:0".into(), "-map".into(), "1:a:0".into()]);
    }
    args.extend([
        "-c:v".into(),
        "libx264".into(),
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-c:a".into(),
        "aac".into(),
        "-ar".into(),
        "44100".into(),
        "-ac".into(),
        "2".into(),
        output.to_string_lossy().to_string(),
    ]);
    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    run_ffmpeg(&refs)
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
