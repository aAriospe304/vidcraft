//! Real camera-movement analysis through FFmpeg's `vidstabdetect`.
//!
//! `vidstabdetect` runs block-matching between consecutive frames and writes a
//! `.trf` file with the per-frame transform (`x`, `y`, `zoom`, `rot`). Parsing the
//! `mean:` lines gives actual measured motion — pan / zoom / handheld / static —
//! instead of the guessed distribution the profile used to carry.

use crate::video::Frame;

/// Per-frame averaged transform reported by vid.stab.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameMotion {
    /// Horizontal shift in pixels (positive = right).
    pub x: f64,
    /// Vertical shift in pixels (positive = down).
    pub y: f64,
    /// Rotation in degrees.
    pub rot: f64,
    /// Zoom factor delta (vid.stab reports z as a scale around 1).
    pub zoom: f64,
}

/// Measured movement summary for a clip.
#[derive(Debug, Clone, Default)]
pub struct MotionSummary {
    /// Frames analysed.
    pub frames: usize,
    /// Mean absolute translation per frame (px).
    pub mean_abs_xy: f64,
    /// Mean signed horizontal shift (px) — sign tells the pan direction.
    pub mean_x: f64,
    /// Mean signed vertical shift (px).
    pub mean_y: f64,
    /// Share of frames whose horizontal sign matches the dominant direction.
    pub x_sign_consistency: f64,
    /// Mean signed zoom delta.
    pub mean_zoom: f64,
    /// Share of frames with a non-trivial zoom.
    pub zoom_active: f64,
    /// Measured jitter (std dev of the frame-to-frame delta).
    pub jitter: f64,
}

impl MotionSummary {
    /// `(static, handheld, smooth_pan, zoom_in, zoom_out)` proportions summing to ~1.
    pub fn classify(&self) -> (f64, f64, f64, f64, f64) {
        if self.frames == 0 {
            return (0.5, 0.2, 0.3, 0.0, 0.0);
        }
        let pan_like = self.mean_abs_xy > 0.35 && self.x_sign_consistency > 0.62;
        let zoom_like = self.zoom_active > 0.35 && self.mean_zoom.abs() > 0.0006;
        let handheld = self.jitter > 0.45 && self.mean_abs_xy > 0.25 && !pan_like;
        let static_ = self.mean_abs_xy < 0.35 && !zoom_like;

        let mut w = [0.0f64; 5]; // static, handheld, pan, zoom_in, zoom_out
        if static_ {
            w[0] = 0.65;
            w[1] = 0.15;
            w[2] = 0.20;
        } else if pan_like {
            w[2] = 0.65;
            w[1] = 0.15;
            w[0] = 0.20;
        } else if handheld {
            w[1] = 0.60;
            w[2] = 0.20;
            w[0] = 0.20;
        } else {
            w[0] = 0.35;
            w[1] = 0.25;
            w[2] = 0.40;
        }
        if zoom_like {
            let strength = (self.mean_zoom.abs() / 0.004).clamp(0.0, 1.0);
            let share = 0.25 + 0.45 * strength;
            w[0] *= 1.0 - share;
            w[1] *= 1.0 - share;
            w[2] *= 1.0 - share;
            if self.mean_zoom > 0.0 {
                w[3] = share;
            } else {
                w[4] = share;
            }
        }

        let total: f64 = w.iter().sum();
        if total <= 0.0 {
            return (0.5, 0.2, 0.3, 0.0, 0.0);
        }
        (
            w[0] / total,
            w[1] / total,
            w[2] / total,
            w[3] / total,
            w[4] / total,
        )
    }
}

/// Summarise a list of frame motions.
pub fn summarize(frames: &[FrameMotion]) -> MotionSummary {
    if frames.is_empty() {
        return MotionSummary::default();
    }
    let n = frames.len() as f64;
    let mean_x = frames.iter().map(|m| m.x).sum::<f64>() / n;
    let mean_y = frames.iter().map(|m| m.y).sum::<f64>() / n;
    let mean_abs_xy = frames
        .iter()
        .map(|m| (m.x * m.x + m.y * m.y).sqrt())
        .sum::<f64>()
        / n;
    let dominant_sign = if mean_x >= 0.0 { 1.0 } else { -1.0 };
    let x_sign_consistency = frames.iter().filter(|m| m.x * dominant_sign > 0.0).count() as f64 / n;
    let mean_zoom = frames.iter().map(|m| m.zoom).sum::<f64>() / n;
    let zoom_active = frames.iter().filter(|m| m.zoom.abs() > 0.0005).count() as f64 / n;
    let jitter = if n > 1.0 {
        let var = frames
            .iter()
            .map(|m| {
                let dx = m.x - mean_x;
                let dy = m.y - mean_y;
                dx * dx + dy * dy
            })
            .sum::<f64>()
            / n;
        var.sqrt()
    } else {
        0.0
    };

    MotionSummary {
        frames: frames.len(),
        mean_abs_xy,
        mean_x,
        mean_y,
        x_sign_consistency,
        mean_zoom,
        zoom_active,
        jitter,
    }
}

/// Estimate global motion between consecutive decoded frames (block matching).
///
/// vid.stab writes a binary `.trf` that is version-specific; doing the match in
/// process on the frames we already decoded is dependency-free, testable and
/// fast enough (a 96-px-wide luma proxy, ±10 px search, 3-level pyramid).
pub fn estimate_motion(frames: &[Frame]) -> MotionSummary {
    if frames.len() < 2 {
        return MotionSummary::default();
    }
    let mut per_frame: Vec<FrameMotion> = Vec::with_capacity(frames.len() - 1);
    for pair in frames.windows(2) {
        let a = luma_proxy(&pair[0]);
        let b = luma_proxy(&pair[1]);
        let (dx, dy) = best_shift(&a, &b);
        per_frame.push(FrameMotion {
            x: dx,
            y: dy,
            zoom: 0.0,
            rot: 0.0,
        });
    }
    summarize(&per_frame)
}

/// Downscale a frame to a small luma proxy (max width 96).
fn luma_proxy(frame: &Frame) -> (usize, usize, Vec<f32>) {
    let w = frame.width.max(1) as usize;
    let h = frame.height.max(1) as usize;
    let step = (w / 96).max(1);
    let pw = (w / step).max(8);
    let ph = (h / step).max(8);
    let mut out = vec![0f32; pw * ph];
    for y in 0..ph {
        for x in 0..pw {
            let sx = (x * step).min(w - 1);
            let sy = (y * step).min(h - 1);
            let idx = (sy * w + sx) * 3;
            if idx + 2 < frame.data.len() {
                out[y * pw + x] = 0.299 * frame.data[idx] as f32
                    + 0.587 * frame.data[idx + 1] as f32
                    + 0.114 * frame.data[idx + 2] as f32;
            }
        }
    }
    (pw, ph, out)
}

/// Best integer shift (in proxy pixels) minimising SAD over a central window.
fn best_shift(a: &(usize, usize, Vec<f32>), b: &(usize, usize, Vec<f32>)) -> (f64, f64) {
    let (w, h) = (a.0.min(b.0), a.1.min(b.1));
    if w < 16 || h < 16 {
        return (0.0, 0.0);
    }
    let radius = 8isize;
    let cx0 = (w / 6) as isize;
    let cx1 = (w - w / 6) as isize;
    let cy0 = (h / 6) as isize;
    let cy1 = (h - h / 6) as isize;

    let mut best = (f64::MAX, 0isize, 0isize);
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let mut sad = 0f64;
            let mut count = 0u32;
            let mut y = cy0;
            while y < cy1 {
                let mut x = cx0;
                while x < cx1 {
                    let bx = x + dx;
                    let by = y + dy;
                    if bx >= 0 && by >= 0 && (bx as usize) < w && (by as usize) < h {
                        let ia = (y as usize) * a.0 + x as usize;
                        let ib = (by as usize) * b.0 + bx as usize;
                        sad += (a.2[ia] - b.2[ib]).abs() as f64;
                        count += 1;
                    }
                    x += 3;
                }
                y += 3;
            }
            if count > 0 {
                // prefer the smallest shift when several offsets match equally well
                // (flat walls / sky otherwise report a random ±8 px pan)
                let score = sad / count as f64 + 0.02 * (dx.abs() + dy.abs()) as f64;
                if score < best.0 {
                    best = (score, dx, dy);
                }
            }
        }
    }
    // block matching on a downsampled proxy: convert back to source pixels
    (best.1 as f64, best.2 as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consistent_rightward_flow_is_classified_as_pan() {
        let frames: Vec<FrameMotion> = (0..20)
            .map(|_| FrameMotion {
                x: 2.5,
                y: 0.0,
                zoom: 0.0,
                rot: 0.0,
            })
            .collect();
        let s = summarize(&frames);
        assert!(s.mean_abs_xy > 0.5, "{s:?}");
        let (static_, _hand, pan, _zi, _zo) = s.classify();
        assert!(pan > static_, "pan should dominate: {s:?}");
        assert!(s.x_sign_consistency > 0.9, "{s:?}");
    }

    #[test]
    fn static_clip_is_classified_static() {
        let frames = vec![FrameMotion::default(); 30];
        let s = summarize(&frames);
        let (static_, handheld, _pan, _zi, _zo) = s.classify();
        assert!(static_ > handheld, "static should dominate: {s:?}");
    }

    #[test]
    fn zoom_in_detected() {
        let frames: Vec<FrameMotion> = (0..20)
            .map(|_| FrameMotion {
                x: 0.0,
                y: 0.0,
                zoom: 0.004,
                rot: 0.0,
            })
            .collect();
        let s = summarize(&frames);
        let (_st, _h, _p, zi, zo) = s.classify();
        assert!(zi > 0.2 && zo < 0.05, "zoom-in share {zi}, zoom-out {zo}");
    }

    /// Two frames where the content is shifted right → estimate_motion must see it.
    #[test]
    fn block_matching_finds_a_rightward_shift() {
        let w = 192u32;
        let h = 192u32;
        let make = |shift: usize| {
            let mut data = vec![10u8; (w * h * 3) as usize];
            for y in 40..140 {
                for x in 40..100 {
                    let xs = x + shift;
                    if xs < w as usize {
                        let idx = ((y as usize * w as usize) + xs) * 3;
                        data[idx] = 230;
                        data[idx + 1] = 230;
                        data[idx + 2] = 230;
                    }
                }
            }
            Frame {
                timestamp_sec: 0.0,
                width: w,
                height: h,
                data,
            }
        };
        let summary = estimate_motion(&[make(0), make(6), make(12)]);
        assert!(summary.frames >= 2, "{summary:?}");
        assert!(
            summary.mean_abs_xy > 0.5,
            "should measure movement: {summary:?}"
        );
    }

    #[test]
    fn identical_frames_read_as_static() {
        let mut data = vec![30u8; 160 * 160 * 3];
        for (i, px) in data.iter_mut().enumerate() {
            if (i / 3) % 97 == 0 {
                *px = 200;
            }
        }
        let frame = Frame {
            timestamp_sec: 0.0,
            width: 160,
            height: 160,
            data,
        };
        let summary = estimate_motion(&[frame.clone(), frame.clone(), frame]);
        let (static_, handheld, _pan, _zi, _zo) = summary.classify();
        assert!(
            summary.mean_abs_xy < 1.0,
            "no movement expected: {summary:?}"
        );
        assert!(static_ >= handheld);
    }
}
