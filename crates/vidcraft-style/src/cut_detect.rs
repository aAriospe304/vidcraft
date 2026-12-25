//! Cut detection: identifies shot boundaries in a video.
//!
//! Uses frame differencing with HSV histogram comparison to detect
//! hard cuts and gradual transitions (dissolves, fades).

use crate::video::{probe_video, Frame};
use std::path::Path;

/// A detected shot boundary.
#[derive(Debug, Clone)]
pub struct CutPoint {
    /// Timestamp in seconds where the cut occurs.
    pub timestamp_sec: f64,
    /// Type of transition.
    pub transition_type: TransitionType,
    /// Confidence (0.0-1.0) that this is a real cut.
    pub confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TransitionType {
    HardCut,
    Dissolve,
    FadeToBlack,
    FadeFromBlack,
    Wipe,
}

/// Result of full cut analysis on a video.
#[derive(Debug, Clone)]
pub struct CutAnalysis {
    pub cuts: Vec<CutPoint>,
    pub avg_shot_duration_sec: f64,
    pub cut_frequency_per_min: f64,
    pub shot_count: u32,
    pub total_duration_sec: f64,
}

/// Detect cuts by analyzing frame differences.
///
/// Samples frames at regular intervals and compares HSV histograms.
/// Returns a CutAnalysis with all detected shot boundaries.
pub fn detect_cuts(
    video_path: &Path,
    sample_interval_sec: f64,
) -> Result<CutAnalysis, CutDetectionError> {
    let info = probe_video(video_path)
        .map_err(|e| CutDetectionError::VideoError(e.to_string()))?;

    let total_duration = info.duration_sec;
    if total_duration <= 0.0 {
        return Err(CutDetectionError::VideoError("Video has zero duration".into()));
    }

    // Sample frames at regular intervals
    let total_samples = (total_duration / sample_interval_sec.max(0.1)) as u32;
    let max_samples = total_samples.min(500); // Cap to prevent excessive processing

    // Extract frames using FFmpeg at each sample point
    let mut cuts = Vec::new();
    let mut prev_frame_data: Option<Vec<Vec<u32>>> = None;
    let mut prev_timestamp = 0.0;

    for i in 0..max_samples {
        let time_sec = (i as f64) * sample_interval_sec;
        if time_sec >= total_duration {
            break;
        }

        // Extract a single frame at this timestamp
        let frame = extract_single_frame(video_path, time_sec)?;

        // Compute a simplified HSV histogram (8×3×3 bins = 72 dim)
        let hist = compute_hsv_histogram(&frame);

        if let Some(ref prev_hist) = prev_frame_data {
            let diff = histogram_difference(prev_hist, &hist);

            // Threshold for hard cut: difference > 0.35 (adjustable)
            if diff > 0.35 {
                cuts.push(CutPoint {
                    timestamp_sec: time_sec,
                    transition_type: if diff > 0.6 {
                        TransitionType::HardCut
                    } else {
                        TransitionType::Dissolve
                    },
                    confidence: (diff * 1.5).min(1.0),
                });
            }
        }

        prev_frame_data = Some(hist);
        prev_timestamp = time_sec;
    }

    // Compute aggregate statistics
    let shot_count = (cuts.len() + 1) as u32;
    let avg_shot_duration = if cuts.is_empty() {
        total_duration
    } else {
        total_duration / (cuts.len() as f64 + 1.0)
    };
    let cut_freq = if total_duration > 0.0 {
        (cuts.len() as f64 / total_duration) * 60.0
    } else {
        0.0
    };

    Ok(CutAnalysis {
        cuts,
        avg_shot_duration_sec: avg_shot_duration,
        cut_frequency_per_min: cut_freq,
        shot_count,
        total_duration_sec: total_duration,
    })
}

/// Extract a single frame at a given timestamp using FFmpeg.
fn extract_single_frame(
    video_path: &Path,
    time_sec: f64,
) -> Result<Frame, CutDetectionError> {
    use std::process::Command;

    // Use FFmpeg to extract a frame as raw RGB24
    let output = Command::new("ffmpeg")
        .args([
            "-y",
            "-ss", &format!("{:.3}", time_sec),
            "-i",
        ])
        .arg(video_path.to_string_lossy().to_string())
        .args([
            "-vframes", "1",
            "-f", "rawvideo",
            "-pix_fmt", "rgb24",
            "-s", "320x240", // Small resolution for fast histogram computation
            "-",
        ])
        .output()
        .map_err(|e| CutDetectionError::VideoError(format!("ffmpeg frame extract: {}", e)))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(CutDetectionError::VideoError(stderr.to_string()));
    }

    // Raw RGB24 data at 320x240
    let data = output.stdout;
    let expected_size = 320 * 240 * 3;
    let data = if data.len() >= expected_size {
        data[..expected_size].to_vec()
    } else {
        let mut padded = data;
        padded.resize(expected_size, 0);
        padded
    };

    Ok(Frame {
        timestamp_sec: time_sec,
        width: 320,
        height: 240,
        data,
    })
}

/// Compute a simplified HSV histogram from RGB frame data.
///
/// Uses 8 hue bins, 3 saturation bins, 3 value bins = 72-dim histogram.
fn compute_hsv_histogram(frame: &Frame) -> Vec<Vec<u32>> {
    let h_bins = 8;
    let s_bins = 3;
    let v_bins = 3;
    let mut hist = vec![vec![0u32; v_bins * s_bins]; h_bins];

    for chunk in frame.data.chunks_exact(3) {
        let r = chunk[0] as f64 / 255.0;
        let g = chunk[1] as f64 / 255.0;
        let b = chunk[2] as f64 / 255.0;

        let (h, s, v) = rgb_to_hsv(r, g, b);

        let h_idx = ((h * h_bins as f64) as usize).min(h_bins - 1);
        let s_idx = ((s * s_bins as f64) as usize).min(s_bins - 1);
        let v_idx = ((v * v_bins as f64) as usize).min(v_bins - 1);

        let combined = v_idx * s_bins + s_idx;
        hist[h_idx][combined] += 1;
    }

    hist
}

/// Convert RGB (0-1) to HSV (0-1).
pub fn rgb_to_hsv(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let v = max;

    let s = if max == 0.0 { 0.0 } else { delta / max };

    let h = if delta == 0.0 {
        0.0
    } else if max == r {
        (60.0 * ((g - b) / delta) + 360.0) % 360.0
    } else if max == g {
        60.0 * ((b - r) / delta) + 120.0
    } else {
        60.0 * ((r - g) / delta) + 240.0
    };

    (h / 360.0, s, v)
}

/// Compute the chi-squared distance between two histograms.
fn histogram_difference(h1: &[Vec<u32>], h2: &[Vec<u32>]) -> f64 {
    let total_pixels: f64 = h1.iter().flat_map(|row| row.iter()).sum::<u32>() as f64;
    if total_pixels == 0.0 {
        return 0.0;
    }

    let mut diff = 0.0f64;
    for (row1, row2) in h1.iter().zip(h2.iter()) {
        for (c1, c2) in row1.iter().zip(row2.iter()) {
            let sum = (*c1 + *c2) as f64;
            if sum > 0.0 {
                let d = (*c1 as f64 - *c2 as f64).abs();
                diff += d * d / sum;
            }
        }
    }

    diff / total_pixels
}

#[derive(Debug, thiserror::Error)]
pub enum CutDetectionError {
    #[error("Video error: {0}")]
    VideoError(String),
}