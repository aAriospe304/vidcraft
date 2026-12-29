//! Overlay-text *region* detection (not character recognition).
//!
//! Subtitles and titles are one of the strongest style signals a creator has:
//! where the text sits, how tall it is and how often it appears. This module finds
//! horizontal high-frequency bands (text strokes) in decoded frames and reports
//! their position and coverage, which is what the typography profile needs.
//!
//! Real OCR (reading the characters) would need an OCR engine — out of scope for
//! the offline pipeline; the region statistics are enough to *reproduce* the look.

use crate::video::Frame;

/// Where overlay text mostly sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextRegion {
    /// No overlay text found.
    None,
    /// Top of the frame (titles, brand badges).
    Top,
    /// Vertically centred (big captions).
    Center,
    /// Bottom (standard subtitles).
    Bottom,
}

/// Result of the overlay-text analysis.
#[derive(Debug, Clone)]
pub struct TextAnalysis {
    /// Region the text lives in.
    pub region: TextRegion,
    /// Height of the strongest text band as a share of the frame height (0..1).
    pub band_height_pct: f64,
    /// Share of the frame area covered by text bands.
    pub coverage_pct: f64,
    /// Share of analysed frames that contain a text band.
    pub presence: f64,
    /// Normalised edge energy in the text bands (higher = crisper/bolder text).
    pub edge_strength: f64,
}

impl TextAnalysis {
    /// Whether any overlay text was found in most frames.
    pub fn has_overlay(&self) -> bool {
        self.region != TextRegion::None && self.presence > 0.5
    }
}

/// Analyse decoded frames for overlay text bands.
pub fn analyze_text_overlays(frames: &[Frame]) -> TextAnalysis {
    if frames.is_empty() {
        return TextAnalysis {
            region: TextRegion::None,
            band_height_pct: 0.0,
            coverage_pct: 0.0,
            presence: 0.0,
            edge_strength: 0.0,
        };
    }

    // Bands per frame, then cluster across frames: overlay text sits in the *same*
    // rows for most of the clip, while texture bands wander. That temporal
    // stability is what separates a subtitle from busy footage.
    let mut per_frame: Vec<Vec<(f64, f64)>> = Vec::with_capacity(frames.len());
    let mut edges_total = 0.0f64;
    let mut frames_with_band = 0usize;
    for frame in frames {
        let (bands, edges) = frame_bands(frame);
        if !bands.is_empty() {
            frames_with_band += 1;
            edges_total += edges;
        }
        per_frame.push(bands);
    }

    if frames_with_band == 0 {
        return TextAnalysis {
            region: TextRegion::None,
            band_height_pct: 0.0,
            coverage_pct: 0.0,
            presence: 0.0,
            edge_strength: 0.0,
        };
    }

    // candidate bands = every band seen, deduplicated by overlap
    let mut candidates: Vec<(f64, f64)> = Vec::new();
    for bands in &per_frame {
        for (a, b) in bands {
            let overlaps = candidates
                .iter()
                .any(|(ca, cb)| overlap_ratio(*a, *b, *ca, *cb) > 0.5);
            if !overlaps {
                candidates.push((*a, *b));
            }
        }
    }

    let n = frames.len() as f64;
    let mut best: Option<(f64, (f64, f64), f64)> = None; // presence, band, height
    for (a, b) in &candidates {
        let present = per_frame
            .iter()
            .filter(|bands| {
                bands
                    .iter()
                    .any(|(x, y)| overlap_ratio(*a, *b, *x, *y) > 0.5)
            })
            .count() as f64;
        let presence = present / n;
        let height = b - a;
        if presence >= 0.45 && (0.012..=0.18).contains(&height) {
            let score = presence * (0.4 + height * 4.0);
            if best.is_none_or(|(bs, _, _)| score > bs) {
                best = Some((score, (*a, *b), presence));
            }
        }
    }

    let Some((_score, (band_a, band_b), presence)) = best else {
        return TextAnalysis {
            region: TextRegion::None,
            band_height_pct: 0.0,
            coverage_pct: 0.0,
            presence: frames_with_band as f64 / n,
            edge_strength: (edges_total / frames_with_band as f64).clamp(0.0, 1.0),
        };
    };

    let centre = (band_a + band_b) / 2.0;
    let region = if centre < 0.33 {
        TextRegion::Top
    } else if centre < 0.68 {
        TextRegion::Center
    } else {
        TextRegion::Bottom
    };

    TextAnalysis {
        region,
        band_height_pct: band_b - band_a,
        coverage_pct: ((band_b - band_a) * presence).clamp(0.0, 1.0),
        presence,
        edge_strength: (edges_total / frames_with_band as f64).clamp(0.0, 1.0),
    }
}

/// Intersection-over-union of two normalised bands.
fn overlap_ratio(a1: f64, b1: f64, a2: f64, b2: f64) -> f64 {
    let inter = (b1.min(b2) - a1.max(a2)).max(0.0);
    let union = (b1.max(b2) - a1.min(a2)).max(1e-6);
    inter / union
}

/// Per-row horizontal edge energy → contiguous bands of text-like rows.
///
/// Returns `(bands, mean_edge_strength)` where each band is `(start, end)` in
/// normalised frame coordinates.
fn frame_bands(frame: &Frame) -> (Vec<(f64, f64)>, f64) {
    let w = frame.width as usize;
    let h = frame.height as usize;
    if w < 8 || h < 8 || frame.data.len() < w * h * 3 {
        return (Vec::new(), 0.0);
    }
    let data = &frame.data;

    // downscale by sampling: stride keeps this O(pixels/4) for big frames
    let stride = (w / 320).max(1);
    let cols = w / stride;

    let mut row_energy = vec![0f64; h];
    for (y, energy) in row_energy.iter_mut().enumerate() {
        let base = y * w * 3;
        let mut acc = 0f64;
        let mut prev: Option<f32> = None;
        for c in 0..cols {
            let x = c * stride;
            let idx = base + x * 3;
            let lum = 0.299 * data[idx] as f32
                + 0.587 * data[idx + 1] as f32
                + 0.114 * data[idx + 2] as f32;
            if let Some(p) = prev {
                acc += (lum - p).abs() as f64;
            }
            prev = Some(lum);
        }
        *energy = acc / cols as f64;
    }

    let mean = row_energy.iter().sum::<f64>() / h as f64;
    let var = row_energy
        .iter()
        .map(|e| (e - mean) * (e - mean))
        .sum::<f64>()
        / h as f64;
    let std = var.sqrt().max(1e-6);

    // text rows carry far more horizontal transitions than flat areas
    let threshold = mean + 1.1 * std;
    let min_band_rows = (h as f64 * 0.012).max(2.0) as usize;

    let mut bands = Vec::new();
    let mut start: Option<usize> = None;
    for (y, energy) in row_energy.iter().enumerate() {
        let hot = *energy > threshold && *energy > 2.0;
        match (hot, start) {
            (true, None) => start = Some(y),
            (false, Some(s)) => {
                if y - s >= min_band_rows {
                    bands.push((s, y));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start
        && h - s >= min_band_rows
    {
        bands.push((s, h));
    }

    // overlays are thin bands; a band covering a huge slice is footage texture
    bands.retain(|(a, b)| ((*b - *a) as f64 / h as f64) < 0.20);

    let bands: Vec<(f64, f64)> = bands
        .into_iter()
        .map(|(a, b)| (a as f64 / h as f64, b as f64 / h as f64))
        .collect();

    let strength = (mean / 32.0).clamp(0.0, 1.0);
    (bands, strength)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_with_band(width: u32, height: u32, band: Option<(f64, f64)>) -> Frame {
        let mut data = vec![20u8; (width * height * 3) as usize];
        if let Some((a, b)) = band {
            let y0 = (height as f64 * a) as u32;
            let y1 = (height as f64 * b) as u32;
            // white glyph-ish vertical strokes inside the band
            for y in y0..y1 {
                for x in (width / 10..width - width / 10).step_by(6) {
                    let idx = ((y * width + x) * 3) as usize;
                    data[idx] = 240;
                    data[idx + 1] = 240;
                    data[idx + 2] = 240;
                }
            }
        }
        Frame {
            timestamp_sec: 0.0,
            width,
            height,
            data,
        }
    }

    #[test]
    fn bottom_subtitle_band_detected() {
        let frames = vec![
            frame_with_band(320, 568, Some((0.80, 0.88))),
            frame_with_band(320, 568, Some((0.81, 0.89))),
        ];
        let analysis = analyze_text_overlays(&frames);
        assert!(analysis.has_overlay(), "{analysis:?}");
        assert_eq!(analysis.region, TextRegion::Bottom);
        assert!(analysis.band_height_pct > 0.03, "{analysis:?}");
    }

    #[test]
    fn clean_frames_have_no_overlay() {
        let frames = vec![
            frame_with_band(320, 568, None),
            frame_with_band(320, 568, None),
        ];
        let analysis = analyze_text_overlays(&frames);
        assert!(!analysis.has_overlay(), "{analysis:?}");
        assert_eq!(analysis.region, TextRegion::None);
    }

    #[test]
    fn top_title_band_detected() {
        let frames = vec![frame_with_band(320, 568, Some((0.05, 0.12)))];
        let analysis = analyze_text_overlays(&frames);
        assert_eq!(analysis.region, TextRegion::Top, "{analysis:?}");
    }
}
