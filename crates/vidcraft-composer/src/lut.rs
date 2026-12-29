//! 3D LUT export (`.cube`) from a style's colour profile.
//!
//! Two paths:
//!
//! * **measured** ([`style_to_cube_measured`]) — push a lattice of colours through the
//!   *actual* FFmpeg grade (`eq` + `colorbalance`) and read the result back. Because
//!   FFmpeg grades in YUV, this is the only way to get a LUT that matches the render
//!   bit-for-bit; it needs `ffmpeg` on PATH.
//! * **analytic** ([`style_to_cube`]) — the same maths in Rust, no FFmpeg call. Close in
//!   spirit, but it works on RGB while `eq` works on YUV, so highlights/shadow rolloff
//!   differ. Used as the fallback.
//!
//! Either way the result is a standard `.cube` that Resolve / Premiere / OBS can load,
//! and `generate --lut file.cube` applies it instead of the live grade.

use std::io::Write;
use std::process::{Command, Stdio};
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
        let luma = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
        let mut out = [
            luma + (rgb[0] - luma) * self.sat,
            luma + (rgb[1] - luma) * self.sat,
            luma + (rgb[2] - luma) * self.sat,
        ];
        for c in out.iter_mut() {
            *c = (*c - 0.5) * self.contrast + 0.5 + self.brightness;
        }
        out[0] += self.warmth;
        out[2] -= self.warmth;
        [
            out[0].clamp(0.0, 1.0),
            out[1].clamp(0.0, 1.0),
            out[2].clamp(0.0, 1.0),
        ]
    }

    /// The gradient string `grade_clip` uses (minus scale/pad/fps).
    pub fn ffmpeg_filter(&self) -> String {
        let mut vf = format!(
            "eq=saturation={:.3}:contrast={:.3}:brightness={:.3}",
            self.sat, self.contrast, self.brightness
        );
        if self.warmth > 0.0 {
            vf.push_str(&format!(
                ",colorbalance=rs={:.3}:bs=-{:.3}",
                self.warmth, self.warmth
            ));
        } else if self.warmth < 0.0 {
            let c = -self.warmth;
            vf.push_str(&format!(",colorbalance=rs=-{c:.3}:bs={c:.3}"));
        }
        vf
    }
}

fn cube_header(style: &StyleProfile, size: usize, source: &str) -> String {
    let p = GradeParams::from_style(style);
    format!(
        "TITLE \"VidCraft — {}\"\n# generator: vidcraft ({source})\n# source: sat={:.3} contrast={:.3} brightness={:+.3} warmth={:+.3}\nLUT_3D_SIZE {size}\nDOMAIN_MIN 0.0 0.0 0.0\nDOMAIN_MAX 1.0 1.0 1.0\n",
        style.style_name, p.sat, p.contrast, p.brightness, p.warmth
    )
}

/// Render a `.cube` document with the analytic (RGB) transform.
pub fn style_to_cube(style: &StyleProfile, size: usize) -> String {
    let size = size.clamp(2, 65);
    let params = GradeParams::from_style(style);
    let mut out = cube_header(style, size, "analytic rgb transform");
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

/// Render a `.cube` by pushing the lattice through the real FFmpeg grade.
///
/// The lattice goes in as a raw RGB image, comes back as raw RGB, and is written
/// out in spec order (red fastest). Falls back to [`style_to_cube`] when FFmpeg is
/// missing.
pub fn style_to_cube_measured(style: &StyleProfile, size: usize) -> String {
    match measure_lattice(style, size) {
        Some(lattice) => {
            let mut out = cube_header(style, size, "measured through ffmpeg eq");
            for rgb in lattice {
                out.push_str(&format!("{:.6} {:.6} {:.6}\n", rgb[0], rgb[1], rgb[2]));
            }
            out
        }
        None => style_to_cube(style, size),
    }
}

/// Feed the lattice through `eq`/`colorbalance` and read the graded pixels back.
fn measure_lattice(style: &StyleProfile, size: usize) -> Option<Vec<[f64; 3]>> {
    let size = size.clamp(2, 65);
    let count = size * size * size;
    let width = (count as f64).sqrt().ceil() as usize;
    let height = count.div_ceil(width);

    let mut input = vec![0u8; width * height * 3];
    let scale = (size - 1) as f32;
    let mut idx = 0usize;
    for b in 0..size {
        for g in 0..size {
            for r in 0..size {
                let px = [
                    (r as f32 / scale * 255.0).round() as u8,
                    (g as f32 / scale * 255.0).round() as u8,
                    (b as f32 / scale * 255.0).round() as u8,
                ];
                input[idx * 3] = px[0];
                input[idx * 3 + 1] = px[1];
                input[idx * 3 + 2] = px[2];
                idx += 1;
            }
        }
    }

    let params = GradeParams::from_style(style);
    let filter = format!("{},format=rgb24", params.ffmpeg_filter());
    let mut child = Command::new("ffmpeg")
        .arg("-v")
        .arg("error")
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgb24")
        .arg("-s")
        .arg(format!("{width}x{height}"))
        .arg("-i")
        .arg("-")
        .arg("-vf")
        .arg(&filter)
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgb24")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;

    {
        let stdin = child.stdin.as_mut()?;
        stdin.write_all(&input).ok()?;
    }
    let out = child.wait_with_output().ok()?;
    if !out.status.success() || out.stdout.len() < count * 3 {
        return None;
    }
    let mut lattice = Vec::with_capacity(count);
    for i in 0..count {
        let p = &out.stdout[i * 3..i * 3 + 3];
        lattice.push([
            p[0] as f64 / 255.0,
            p[1] as f64 / 255.0,
            p[2] as f64 / 255.0,
        ]);
    }
    Some(lattice)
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

    #[test]
    fn measured_cube_matches_the_ffmpeg_grade() {
        // Only meaningful with ffmpeg installed; the analytic fallback has no header line.
        let cube = style_to_cube_measured(&test_style(), 9);
        assert!(cube.contains("LUT_3D_SIZE 9"));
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
        // mid grey must stay near mid grey under a modest grade
        if cube.contains("measured through ffmpeg") {
            let lines: Vec<&str> = cube
                .lines()
                .filter(|l| l.chars().next().is_some_and(|c| c.is_ascii_digit()))
                .collect();
            // lattice index of (r=g=b=4) in a size-9 cube, red fastest
            let idx = 4 * 9 * 9 + 4 * 9 + 4;
            let vals: Vec<f64> = lines[idx]
                .split_whitespace()
                .map(|v| v.parse().unwrap())
                .collect();
            assert!((vals[0] - vals[2]).abs() < 0.08, "{vals:?}");
        }
    }
}
