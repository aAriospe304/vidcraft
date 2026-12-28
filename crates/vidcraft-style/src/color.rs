//! Color analysis: extracts dominant colors, temperature, saturation,
//! contrast, and brightness from video frames.
//!
//! Uses k-means clustering on pixel colors to find dominant palette,
//! then derives color temperature and other grading parameters.

use crate::video::Frame;

/// Result of color analysis on a set of frames.
#[derive(Debug, Clone)]
pub struct ColorAnalysis {
    /// 5 dominant colors as hex strings.
    pub dominant_colors: Vec<String>,
    /// Color temperature: warm (>0.5), cool (<0.5), neutral (~0.5).
    pub temperature: f64,
    /// Average saturation (0.0 = grayscale, 1.0 = fully saturated).
    pub saturation: f64,
    /// Average contrast (0.0 = flat, 1.0 = high contrast).
    pub contrast: f64,
    /// Brightness bias: overexposed (bright), normal, underexposed (dark).
    pub brightness: f64,
    /// Estimated shadow tint as hex.
    pub shadow_tint: String,
    /// Estimated highlight tint as hex.
    pub highlight_tint: String,
}

/// Analyze color characteristics from a set of keyframe images.
pub fn analyze_colors(frame_paths: &[String]) -> Result<ColorAnalysis, ColorAnalysisError> {
    if frame_paths.is_empty() {
        return Err(ColorAnalysisError::NoFrames);
    }

    // Accumulate statistics across all frames
    let mut all_pixels: Vec<(f64, f64, f64)> = Vec::new(); // (r, g, b) all 0-1
    let mut total_saturation = 0.0f64;
    let mut total_contrast = 0.0f64;
    let mut total_brightness = 0.0f64;
    let mut total_shadow = (255.0f64, 255.0f64, 255.0f64);
    let mut total_highlight = (0.0f64, 0.0f64, 0.0f64);

    for path in frame_paths {
        let frame = load_frame(path)?;
        let (saturation, contrast, brightness) = compute_frame_stats(&frame);
        total_saturation += saturation;
        total_contrast += contrast;
        total_brightness += brightness;

        // Sample pixels for k-means clustering (downsample to avoid O(n²))
        for chunk in frame.data.as_chunks::<3>().0.iter().step_by(16) {
            let r = chunk[0] as f64 / 255.0;
            let g = chunk[1] as f64 / 255.0;
            let b = chunk[2] as f64 / 255.0;
            all_pixels.push((r, g, b));
        }

        // Track shadow/highlight
        for chunk in frame.data.as_chunks::<3>().0 {
            let r = chunk[0] as f64;
            let g = chunk[1] as f64;
            let b = chunk[2] as f64;
            let luminance = 0.299 * r + 0.587 * g + 0.114 * b;

            if luminance < 30.0 {
                total_shadow.0 = total_shadow.0.min(r);
                total_shadow.1 = total_shadow.1.min(g);
                total_shadow.2 = total_shadow.2.min(b);
            }
            if luminance > 225.0 {
                total_highlight.0 = total_highlight.0.max(r);
                total_highlight.1 = total_highlight.1.max(g);
                total_highlight.2 = total_highlight.2.max(b);
            }
        }
    }

    let n = frame_paths.len() as f64;
    let avg_saturation = total_saturation / n;
    let avg_contrast = total_contrast / n;
    let avg_brightness = total_brightness / n;

    // Find dominant colors via k-means (k=5)
    let dominant = find_dominant_colors(&all_pixels, 5);

    // Compute temperature from dominant colors
    // Warm = red/orange heavy, Cool = blue heavy
    let temperature = compute_temperature(&dominant);

    let shadow_hex = rgb_to_hex(
        total_shadow.0 as u8,
        total_shadow.1 as u8,
        total_shadow.2 as u8,
    );
    let highlight_hex = rgb_to_hex(
        total_highlight.0 as u8,
        total_highlight.1 as u8,
        total_highlight.2 as u8,
    );

    Ok(ColorAnalysis {
        dominant_colors: dominant
            .iter()
            .map(|(r, g, b)| rgb_to_hex(*r, *g, *b))
            .collect(),
        temperature,
        saturation: avg_saturation,
        contrast: avg_contrast,
        brightness: avg_brightness,
        shadow_tint: shadow_hex,
        highlight_tint: highlight_hex,
    })
}

/// Load a frame from a PNG file into raw RGB pixels.
fn load_frame(path: &str) -> Result<Frame, ColorAnalysisError> {
    let img = image::open(path)
        .map_err(|e| ColorAnalysisError::ImageError(format!("{}: {}", path, e)))?;
    let rgb = img.to_rgb8();
    let (w, h) = rgb.dimensions();
    Ok(Frame {
        timestamp_sec: 0.0,
        width: w,
        height: h,
        data: rgb.into_raw(),
    })
}

/// Compute per-frame statistics: saturation, contrast, brightness.
fn compute_frame_stats(frame: &Frame) -> (f64, f64, f64) {
    let mut total_sat = 0.0f64;
    let mut min_lum = 255.0f64;
    let mut max_lum = 0.0f64;
    let mut total_lum = 0.0f64;
    let mut pixel_count = 0u64;

    for chunk in frame.data.as_chunks::<3>().0 {
        let r = chunk[0] as f64 / 255.0;
        let g = chunk[1] as f64 / 255.0;
        let b = chunk[2] as f64 / 255.0;

        let (_, s, _) = crate::cut_detect::rgb_to_hsv(r, g, b);
        total_sat += s;

        let lum = 0.299 * r + 0.587 * g + 0.114 * b;
        total_lum += lum;
        let lum8 = (lum * 255.0) as u8 as f64;
        min_lum = min_lum.min(lum8);
        max_lum = max_lum.max(lum8);
        pixel_count += 1;
    }

    if pixel_count == 0 {
        return (0.0, 0.0, 0.5);
    }

    let avg_sat = total_sat / pixel_count as f64;
    let contrast = (max_lum - min_lum) / 255.0;
    let brightness = total_lum / pixel_count as f64;

    (avg_sat, contrast, brightness)
}

/// Simple k-means clustering to find dominant colors.
fn find_dominant_colors(pixels: &[(f64, f64, f64)], k: usize) -> Vec<(u8, u8, u8)> {
    if pixels.len() <= k {
        return pixels
            .iter()
            .map(|(r, g, b)| ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8))
            .collect();
    }

    // Initialize centroids: evenly spaced in pixel space
    let mut centroids: Vec<(f64, f64, f64)> = (0..k)
        .map(|i| {
            let idx = i * pixels.len() / k;
            pixels[idx]
        })
        .collect();

    let mut assignments = vec![0usize; pixels.len()];

    // Run k-means for a fixed number of iterations
    for _iter in 0..10 {
        // Assignment step
        for (i, pixel) in pixels.iter().enumerate() {
            let mut min_dist = f64::MAX;
            let mut best = 0;
            for (j, centroid) in centroids.iter().enumerate() {
                let dr = pixel.0 - centroid.0;
                let dg = pixel.1 - centroid.1;
                let db = pixel.2 - centroid.2;
                let dist = dr * dr + dg * dg + db * db;
                if dist < min_dist {
                    min_dist = dist;
                    best = j;
                }
            }
            assignments[i] = best;
        }

        // Update step
        let mut new_centroids = vec![(0.0, 0.0, 0.0); k];
        let mut counts = vec![0u64; k];
        for (i, pixel) in pixels.iter().enumerate() {
            let c = assignments[i];
            new_centroids[c].0 += pixel.0;
            new_centroids[c].1 += pixel.1;
            new_centroids[c].2 += pixel.2;
            counts[c] += 1;
        }

        let mut changed = false;
        for j in 0..k {
            if counts[j] > 0 {
                let new_c = (
                    new_centroids[j].0 / counts[j] as f64,
                    new_centroids[j].1 / counts[j] as f64,
                    new_centroids[j].2 / counts[j] as f64,
                );
                let dr = (centroids[j].0 - new_c.0).abs();
                let dg = (centroids[j].1 - new_c.1).abs();
                let db = (centroids[j].2 - new_c.2).abs();
                if dr > 0.01 || dg > 0.01 || db > 0.01 {
                    changed = true;
                }
                centroids[j] = new_c;
            }
        }
        if !changed {
            break;
        }
    }

    // Convert centroids to 8-bit RGB sorted by brightness
    let mut colors: Vec<(u8, u8, u8, f64)> = centroids
        .iter()
        .map(|(r, g, b)| {
            let lum = 0.299 * r + 0.587 * g + 0.114 * b;
            (
                (r * 255.0).min(255.0) as u8,
                (g * 255.0).min(255.0) as u8,
                (b * 255.0).min(255.0) as u8,
                lum,
            )
        })
        .collect();
    colors.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal));

    colors.iter().map(|(r, g, b, _)| (*r, *g, *b)).collect()
}

/// Compute color temperature from dominant colors.
/// High red/green ratio = warm; high blue = cool.
fn compute_temperature(dominant: &[(u8, u8, u8)]) -> f64 {
    if dominant.is_empty() {
        return 0.5;
    }
    let top = dominant[0]; // Brightest color
    let r = top.0 as f64;
    let g = top.1 as f64;
    let b = top.2 as f64;
    let sum = r + g + b;
    if sum == 0.0 {
        return 0.5;
    }
    // Warmth = (r - b) / (r + b) normalized to 0-1
    let warmth = ((r - b) / (r + b + 1.0)).clamp(-1.0, 1.0);
    (warmth + 1.0) / 2.0
}

fn rgb_to_hex(r: u8, g: u8, b: u8) -> String {
    format!("#{:02X}{:02X}{:02X}", r, g, b)
}

#[derive(Debug, thiserror::Error)]
pub enum ColorAnalysisError {
    #[error("No frames provided")]
    NoFrames,

    #[error("Image error: {0}")]
    ImageError(String),
}
