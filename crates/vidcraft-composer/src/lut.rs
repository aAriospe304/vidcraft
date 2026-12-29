//! 3D LUT export (`.cube`) from a style's colour profile.
//!
//! The composer's automatic grade is `eq(saturation, contrast, brightness)` plus a
//! warm/cool `colorbalance` shift. This module bakes exactly that transform into a
//! standard 3D LUT, so the same look can be reused in Resolve / Premiere / OBS —
//! and `generate --lut file.cube` can apply it instead of the live grade.

use vidcraft_core::style::{BrightnessBias, StyleProfile};

/// Size of the generated lattice (33 is the industry default; 17 is lighter).
pub const DEFAULT_SIZE: usize = 33;

/// The measured→multiplier mapping used by the composer grade.
pub struct GradeParams {
    /// Saturation multiplier (1.0 = unchanged).
    pub sat: f64,
    /// Contrast multiplier (1.0 = unchanged).
    pub contrast: f64,
    /// Brightness offset in [-1, 1].
    pub brightness: f64,
    /// Positive = warmer (adds red, removes blue), negative = cooler.
    pub warmth: f64,
}

impl GradeParams {
    /// Derive the grade from a style profile (same maths as `grade_clip`).
    pub fn from_style(style: &StyleProfile) -> Self {
        let sat = (0.60 + (style.color.saturation - 0.45) * 2.5).clamp(0.50, 2.00);
        let contrast = (0.70 + (style.color.contrast - 0.45) * 1.5).clamp(0.60, 2.00);
        let brightness = match style.color.brightness_bias {
            BrightnessBias::Overexposed => 0.06,
            BrightnessBias::Underexposed => -0.06,
            BrightnessBias::Normal => 0.0,
        };
        let temp = style.color.temperature_value;
        let warmth = if temp > 0.55 {
            (temp - 0.5) * 2.0 * 0.15
        } else if temp < 0.45 {
            -((0.5 - temp) * 2.0 * 0.15)
        } else {
            0.0
        };
        Self {
            sat,
            contrast,
            brightness,
            warmth,
        }
    }

    /// Apply the transform to one RGB triplet (each channel 0..1).
    pub fn apply(&self, rgb: [f64; 3]) -> [f64; 3] {
        // saturation around luma
        let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        let mut out = [
            luma + (rgb[0] - luma) * self.sat,
            luma + (rgb[1] - luma) * self.sat,
            luma + (rgb[2] - luma) * self.sat,
        ];
        // contrast around mid grey + brightness
        for c in out.iter_mut() {
            *c = (*c - 0.5) * self.contrast + 0.5 + self.brightness;
        }
        // warm/cool shift (mirrors colorbalance rs/bs)
        out[0] += self.warmth;
        out[2] -= self.warmth;
        [
            out[0].clamp(0.0, 1.0),
            out[1].clamp(0.0, 1.0),
            out[2].clamp(0.0, 1.0),
        ]
    }
}

/// Render a `.cube` document for the style.
///
/// The lattice follows the spec: `N` is written as `LUT_3D_SIZE`, and the data is
/// ordered with red changing fastest (b outer, then g, then r).
pub fn style_to_cube(style: &StyleProfile, size: usize) -> String {
    let size = size.clamp(2, 65);
    let params = GradeParams::from_style(style);
    let mut out = String::with_capacity(size * size * size * 12 + 200);
    out.push_str(&format!("TITLE \"VidCraft — {}\"\n", style.style_name));
    out.push_str("# generator: vidcraft (style-derived grade)\n");
    out.push_str(&format!(
        "# source: sat={:.3} contrast={:.3} brightness={:+.3} warmth={:+.3}\n",
        params.sat, params.contrast, params.brightness, params.warmth
    ));
    out.push_str(&format!("LUT_3D_SIZE {size}\n"));
    out.push_str("DOMAIN_MIN 0.0 0.0 0.0\nDOMAIN_MAX 1.0 1.0 1.0\n");

    let scale = (size - 1) as f64;
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                let rgb = [r as f64 / scale, g as f64 / scale, b as f64 / scale];
                let graded = params.apply(rgb);
                out.push_str(&format!(
                    "{:.6} {:.6} {:.6}\n",
                    graded[0], graded[1], graded[2]
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_style() -> StyleProfile {
        let mut s = StyleProfile::new("t");
        s.color.saturation = 0.68;
        s.color.contrast = 0.99;
        s.color.temperature_value = 0.58;
        s
    }

    #[test]
    fn cube_has_header_and_full_lattice() {
        let cube = style_to_cube(&test_style(), 9);
        assert!(cube.starts_with("TITLE \"VidCraft"));
        assert!(cube.contains("LUT_3D_SIZE 9"));
        assert!(cube.contains("DOMAIN_MAX 1.0 1.0 1.0"));
        let data_lines = cube
            .lines()
            .filter(|l| {
                !l.starts_with('#')
                    && !l.starts_with("TITLE")
                    && !l.starts_with("LUT_")
                    && !l.starts_with("DOMAIN_")
                    && !l.trim().is_empty()
            })
            .count();
        assert_eq!(data_lines, 9 * 9 * 9);
    }

    #[test]
    fn neutral_black_and_white_stay_put() {
        let p = GradeParams::from_style(&test_style());
        let black = p.apply([0.0, 0.0, 0.0]);
        let white = p.apply([1.0, 1.0, 1.0]);
        // contrast/brightness may lift black a little, but pure white must not clip below 0.9
        assert!(black.iter().all(|c| *c <= 0.12), "{black:?}");
        assert!(white.iter().all(|c| *c >= 0.90), "{white:?}");
    }

    #[test]
    fn saturation_changes_colour_but_not_mid_grey() {
        let p = GradeParams {
            sat: 1.6,
            contrast: 1.0,
            brightness: 0.0,
            warmth: 0.0,
        };
        let grey = p.apply([0.5, 0.5, 0.5]);
        assert!((grey[0] - 0.5).abs() < 1e-6);
        let orange = p.apply([0.8, 0.45, 0.2]);
        assert!(orange[0] > 0.8 - 1e-9, "red should be pushed: {orange:?}");
        assert!(orange[2] < 0.2 + 1e-9, "blue should be pulled: {orange:?}");
    }

    #[test]
    fn warmth_moves_red_up_and_blue_down() {
        let p = GradeParams {
            sat: 1.0,
            contrast: 1.0,
            brightness: 0.0,
            warmth: 0.1,
        };
        let mid = p.apply([0.5, 0.5, 0.5]);
        assert!(mid[0] > 0.5 && mid[2] < 0.5, "{mid:?}");
    }
}
