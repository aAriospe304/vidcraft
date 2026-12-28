//! Video I/O utilities using FFmpeg CLI.
//!
//! Provides video decoding, frame extraction, and encoding through
//! FFmpeg subprocess calls. This avoids complex native binding issues
//! while still providing full FFmpeg capability.

use std::path::Path;
use std::process::Command;

/// Information about a video file.
#[derive(Debug, Clone)]
pub struct VideoInfo {
    pub path: String,
    pub duration_sec: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub codec: String,
    pub bitrate_kbps: u64,
}

/// A single decoded frame as raw RGB data.
#[derive(Debug, Clone)]
pub struct Frame {
    pub timestamp_sec: f64,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>, // RGB24 pixel data
}

/// Probe a video file for metadata using ffprobe.
pub fn probe_video(path: &Path) -> Result<VideoInfo, FfmpegError> {
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "quiet",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .map_err(|e| FfmpegError::FfmpegNotFound(format!("ffprobe: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(FfmpegError::ProbeFailed(stderr.to_string()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let probe: serde_json::Value = serde_json::from_str(&stdout)
        .map_err(|e| FfmpegError::ParseError(format!("ffprobe JSON: {}", e)))?;

    let format = &probe["format"];
    let duration = format["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let video_stream = probe["streams"]
        .as_array()
        .and_then(|streams| streams.iter().find(|s| s["codec_type"] == "video"));

    let (width, height, fps, codec) = if let Some(vs) = video_stream {
        let w = vs["width"].as_u64().unwrap_or(1920) as u32;
        let h = vs["height"].as_u64().unwrap_or(1080) as u32;
        let f = parse_fps(vs["r_frame_rate"].as_str().unwrap_or("30/1"));
        let c = vs["codec_name"].as_str().unwrap_or("unknown").to_string();
        (w, h, f, c)
    } else {
        (1920, 1080, 30.0, "unknown".into())
    };

    let bitrate = format["bit_rate"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .map(|b| b / 1000)
        .unwrap_or(0);

    Ok(VideoInfo {
        path: path.to_string_lossy().to_string(),
        duration_sec: duration,
        width,
        height,
        fps,
        codec,
        bitrate_kbps: bitrate,
    })
}

/// Extract uniformly sampled keyframes from a video.
///
/// Returns `count` frames evenly spaced throughout the video duration.
pub fn extract_keyframes(
    video_path: &Path,
    count: u32,
    output_dir: &Path,
) -> Result<Vec<String>, FfmpegError> {
    std::fs::create_dir_all(output_dir).map_err(|e| FfmpegError::Io(e.to_string()))?;

    let info = probe_video(video_path)?;
    let interval = if count > 1 {
        info.duration_sec / (count as f64)
    } else {
        0.0
    };

    let mut frame_paths = Vec::new();

    for i in 0..count {
        let time_sec = interval * (i as f64);
        let output_path = output_dir.join(format!("frame_{:04}.png", i));

        let status = Command::new("ffmpeg")
            .args(["-y", "-ss", &format!("{:.3}", time_sec), "-i"])
            .arg(video_path)
            .args(["-vframes", "1", "-q:v", "2"])
            .arg(&output_path)
            .output()
            .map_err(|e| FfmpegError::FfmpegNotFound(format!("ffmpeg: {}", e)))?;

        if status.status.success() && output_path.exists() {
            frame_paths.push(output_path.to_string_lossy().to_string());
        }
    }

    Ok(frame_paths)
}

/// Extract audio waveform as raw samples for analysis.
pub fn extract_audio(video_path: &Path, output_wav: &Path) -> Result<(), FfmpegError> {
    let status = Command::new("ffmpeg")
        .args(["-y", "-i"])
        .arg(video_path)
        .args([
            "-vn", // No video
            "-acodec",
            "pcm_s16le", // 16-bit PCM
            "-ar",
            "22050", // 22.05 kHz (enough for BPM detection)
            "-ac",
            "1", // Mono
        ])
        .arg(output_wav)
        .output()
        .map_err(|e| FfmpegError::FfmpegNotFound(format!("ffmpeg audio extract: {}", e)))?;

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(FfmpegError::ExtractionFailed(stderr.to_string()));
    }

    Ok(())
}

/// Get the duration of a video file in seconds.
pub fn get_duration(path: &Path) -> Result<f64, FfmpegError> {
    let info = probe_video(path)?;
    Ok(info.duration_sec)
}

/// Encode frames + audio into a final video file.
#[allow(clippy::too_many_arguments)]
pub fn encode_video(
    input_frames_dir: &Path,
    audio_path: Option<&Path>,
    output_path: &Path,
    fps: f64,
    width: u32,
    height: u32,
    codec: &str,
    bitrate_mbps: f64,
) -> Result<(), FfmpegError> {
    let fps_str = format!("{}", fps);
    let frame_pattern = input_frames_dir
        .join("frame_%04d.png")
        .to_string_lossy()
        .to_string();
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-framerate".into(),
        fps_str.clone(),
        "-i".into(),
        frame_pattern.clone(),
    ];

    // Add audio if provided
    if let Some(audio) = audio_path {
        args.push("-i".into());
        args.push(audio.to_string_lossy().to_string());
    }

    // Codec and quality
    let bitrate = format!("{}M", bitrate_mbps);
    let size = format!("{}x{}", width, height);
    let codec_str = match codec {
        "h265" | "hevc" => "libx265".to_string(),
        "av1" => "libaom-av1".to_string(),
        _ => "libx264".to_string(),
    };
    args.extend_from_slice(&[
        "-c:v".into(),
        codec_str,
        "-b:v".into(),
        bitrate,
        "-pix_fmt".into(),
        "yuv420p".into(),
        "-s".into(),
        size,
    ]);

    // Map audio if present
    if audio_path.is_some() {
        args.extend_from_slice(&[
            "-c:a".into(),
            "aac".into(),
            "-b:a".into(),
            "128k".into(),
            "-shortest".into(),
        ]);
    }

    args.push(output_path.to_string_lossy().to_string());

    let status = Command::new("ffmpeg")
        .args(&args)
        .output()
        .map_err(|e| FfmpegError::FfmpegNotFound(format!("ffmpeg encode: {}", e)))?;

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(FfmpegError::ExtractionFailed(stderr.to_string()));
    }

    Ok(())
}

/// Parse a frame rate string like "30000/1001" or "30/1" to f64.
fn parse_fps(s: &str) -> f64 {
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() == 2 {
        let num: f64 = parts[0].parse().unwrap_or(30.0);
        let den: f64 = parts[1].parse().unwrap_or(1.0);
        if den != 0.0 { num / den } else { 30.0 }
    } else {
        s.parse().unwrap_or(30.0)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum FfmpegError {
    #[error("FFmpeg/FFprobe not found: {0}")]
    FfmpegNotFound(String),

    #[error("Video probe failed: {0}")]
    ProbeFailed(String),

    #[error("Frame/audio extraction failed: {0}")]
    ExtractionFailed(String),

    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("I/O error: {0}")]
    Io(String),
}
