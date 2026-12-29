//! Composition analysis: detects aspect ratio, composition rules,
//! headroom, subject placement, and horizon position from frames.

use crate::video::Frame;

/// Result of composition analysis.
#[derive(Debug, Clone)]
pub struct CompositionAnalysis {
    /// Aspect ratio as string: "16:9", "9:16", etc.
    pub aspect_ratio: String,
    /// Dominant composition rule.
    pub composition_rule: CompositionRule,
    /// Headroom preference.
    pub headroom: HeadroomType,
    /// Average subject center position (0.0-1.0 normalized).
    pub subject_x_center: f64,
    pub subject_y_center: f64,
    /// Horizon vertical position (0.0 = top, 1.0 = bottom).
    pub horizon_y: f64,
}

#[derive(Debug, Clone)]
pub enum CompositionRule {
    Centered,
    RuleOfThirds,
    Symmetrical,
    Dynamic,
}

#[derive(Debug, Clone)]
pub enum HeadroomType {
    Tight,
    Standard,
    Loose,
}

/// Analyze composition from keyframe images.
pub fn analyze_composition(
    frame_paths: &[String],
) -> Result<CompositionAnalysis, CompositionError> {
    if frame_paths.is_empty() {
        return Err(CompositionError::NoFrames);
    }

    // Load first frame for aspect ratio
    let first = load_frame_png(&frame_paths[0])?;
    let aspect_ratio = compute_aspect_ratio(first.width, first.height);

    // Accumulate subject position across frames
    let mut total_x = 0.0f64;
    let mut total_y = 0.0f64;
    let mut total_horizon = 0.0f64;
    let mut frame_count = 0u32;

    for path in frame_paths.iter().take(10) {
        // Only analyze up to 10 frames
        let frame = load_frame_png(path)?;

        let (cx, cy) = detect_subject_center(&frame);
        total_x += cx;
        total_y += cy;

        let horizon = detect_horizon(&frame);
        total_horizon += horizon;

        frame_count += 1;
    }

    if frame_count == 0 {
        return Ok(CompositionAnalysis {
            aspect_ratio,
            composition_rule: CompositionRule::RuleOfThirds,
            headroom: HeadroomType::Standard,
            subject_x_center: 0.5,
            subject_y_center: 0.45,
            horizon_y: 0.5,
        });
    }

    let avg_x = total_x / frame_count as f64;
    let avg_y = total_y / frame_count as f64;
    let avg_horizon = total_horizon / frame_count as f64;

    // Determine composition rule from subject position
    let rule = classify_composition(avg_x, avg_y);

    // Headroom from subject vertical position
    let headroom = if avg_y < 0.3 {
        HeadroomType::Tight
    } else if avg_y > 0.6 {
        HeadroomType::Loose
    } else {
        HeadroomType::Standard
    };

    Ok(CompositionAnalysis {
        aspect_ratio,
        composition_rule: rule,
        headroom,
        subject_x_center: avg_x,
        subject_y_center: avg_y,
        horizon_y: avg_horizon,
    })
}

/// Load a PNG frame into RGB pixel data.
pub fn load_frame_png(path: &str) -> Result<Frame, CompositionError> {
    let img =
        image::open(path).map_err(|e| CompositionError::ImageError(format!("{}: {}", path, e)))?;
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    Ok(Frame {
        timestamp_sec: 0.0,
        width: w,
        height: h,
        data: rgb.into_raw(),
    })
}

/// Compute aspect ratio string from dimensions.
fn compute_aspect_ratio(w: u32, h: u32) -> String {
    let gcd = gcd(w as u64, h as u64);
    let rw = w as u64 / gcd;
    let rh = h as u64 / gcd;

    // Map common ratios
    match (rw, rh) {
        (16, 9) => "16:9".into(),
        (9, 16) => "9:16".into(),
        (4, 3) => "4:3".into(),
        (3, 4) => "3:4".into(),
        (1, 1) => "1:1".into(),
        _ => format!("{}:{}", rw, rh),
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Detect approximate subject center using edge density.
///
/// Finds the point in the frame with the highest local contrast,
/// which typically corresponds to the main subject.
fn detect_subject_center(frame: &Frame) -> (f64, f64) {
    let w = frame.width as usize;
    let h = frame.height as usize;

    // Use a simple brightness-weighted center of mass
    // Edges/high-contrast areas get higher weight
    let mut total_weight = 0.0f64;
    let mut weighted_x = 0.0f64;
    let mut weighted_y = 0.0f64;

    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let idx = (y * w + x) * 3;

            // Compute local contrast (Sobel-like)
            let center = frame.data[idx] as f64;
            let left = frame.data[idx - 3] as f64;
            let right = frame.data[idx + 3] as f64;
            let up = frame.data[idx - w * 3] as f64;
            let down = frame.data[idx + w * 3] as f64;

            let edge_strength = ((center - left).abs()
                + (center - right).abs()
                + (center - up).abs()
                + (center - down).abs())
                / 4.0;

            // Weight = edge strength + brightness (subjects tend to be well-lit)
            let brightness =
                (center + frame.data[idx + 1] as f64 + frame.data[idx + 2] as f64) / 3.0;
            let weight = edge_strength * 2.0 + brightness * 0.5;

            weighted_x += (x as f64 / w as f64) * weight;
            weighted_y += (y as f64 / h as f64) * weight;
            total_weight += weight;
        }
    }

    if total_weight > 0.0 {
        (weighted_x / total_weight, weighted_y / total_weight)
    } else {
        (0.5, 0.45) // Default: center, slightly above midline
    }
}

/// Detect approximate horizon position using horizontal edge density.
fn detect_horizon(frame: &Frame) -> f64 {
    let w = frame.width as usize;
    let h = frame.height as usize;

    let mut max_horiz_edge = 0.0f64;
    let mut horizon_y = 0.5f64;

    for y in (h / 4)..(3 * h / 4) {
        // Only search middle half
        let mut row_edge = 0.0f64;
        for x in 1..w - 1 {
            let idx = (y * w + x) * 3;
            let lum = 0.299 * frame.data[idx] as f64
                + 0.587 * frame.data[idx + 1] as f64
                + 0.114 * frame.data[idx + 2] as f64;
            let above_idx = ((y - 1) * w + x) * 3;
            let above_lum = 0.299 * frame.data[above_idx] as f64
                + 0.587 * frame.data[above_idx + 1] as f64
                + 0.114 * frame.data[above_idx + 2] as f64;
            row_edge += (lum - above_lum).abs();
        }

        let avg_edge = row_edge / w as f64;
        if avg_edge > max_horiz_edge {
            max_horiz_edge = avg_edge;
            horizon_y = y as f64 / h as f64;
        }
    }

    horizon_y
}

/// Classify composition rule from subject center position.
fn classify_composition(x: f64, y: f64) -> CompositionRule {
    // Check if centered (within 15% of center in both axes)
    let dx = (x - 0.5).abs();
    let dy = (y - 0.5).abs();

    if dx < 0.12 && dy < 0.12 {
        return CompositionRule::Centered;
    }

    // Check if near rule-of-thirds intersection points
    let thirds_x = [0.33, 0.5, 0.67];
    let thirds_y = [0.33, 0.5, 0.67];

    let mut min_dist = f64::MAX;
    for &tx in &thirds_x {
        for &ty in &thirds_y {
            let d = ((x - tx).powi(2) + (y - ty).powi(2)).sqrt();
            min_dist = min_dist.min(d);
        }
    }

    if min_dist < 0.18 {
        CompositionRule::RuleOfThirds
    } else {
        CompositionRule::Dynamic
    }
}

#[derive(Debug, thiserror::Error)]
pub enum CompositionError {
    #[error("No frames provided")]
    NoFrames,

    #[error("Image error: {0}")]
    ImageError(String),
}
