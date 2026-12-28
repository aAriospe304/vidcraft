//! VidCraft Animation Engine: keyframe timeline, easing functions,
//! and GPU-accelerated element rendering.
//!
//! Fully offline. Takes animation cues and style constraints to produce
//! a complete AnimationTimeline of keyframed overlay elements.

pub mod presets;

use vidcraft_core::AnimationCue;
use vidcraft_core::style::StyleProfile;

/// The animation director.
pub struct AnimationDirector;

/// Complete animation timeline for a video.
#[derive(Debug, Clone, Default)]
pub struct AnimationTimeline {
    pub elements: Vec<AnimationElement>,
    pub total_duration_sec: f64,
}

/// A single animation element.
#[derive(Debug, Clone)]
pub struct AnimationElement {
    pub element_id: String,
    pub element_type: ElementType,
    pub content: String,
    pub style: ElementStyle,
    pub keyframes: ElementKeyframes,
}

#[derive(Debug, Clone)]
pub enum ElementType {
    TextOverlay,
    /// Bottom-of-frame subtitle burned for a known time window.
    Subtitle,
    DataWidget,
    Sticker,
    ProgressBar,
    TransitionEffect,
    InteractiveButton,
}

#[derive(Debug, Clone)]
pub struct ElementStyle {
    pub font_family: Option<String>,
    pub font_size: Option<f64>,
    pub color: Option<String>,
    pub background_color: Option<String>,
    pub border_radius: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct ElementKeyframes {
    pub entrance: Keyframe,
    pub hold_duration_sec: f64,
    pub exit: Keyframe,
}

#[derive(Debug, Clone)]
pub struct Keyframe {
    pub easing: EasingFunction,
    pub start_sec: f64,
    pub duration_sec: f64,
    pub from_state: ElementState,
    pub to_state: ElementState,
}

#[derive(Debug, Clone)]
pub struct ElementState {
    pub opacity: f64,
    pub scale: f64,
    pub x: f64,
    pub y: f64,
}

/// Easing functions.
#[derive(Debug, Clone, Copy)]
pub enum EasingFunction {
    Linear,
    Ease,
    EaseIn,
    EaseOut,
    EaseInOut,
    Bounce,
    Elastic,
    Spring,
    CubicBezier(f64, f64, f64, f64),
}

impl EasingFunction {
    /// Evaluate the easing function at time t (0.0 to 1.0).
    pub fn evaluate(&self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Ease => cubic_bezier(0.25, 0.1, 0.25, 1.0, t),
            Self::EaseIn => cubic_bezier(0.42, 0.0, 1.0, 1.0, t),
            Self::EaseOut => cubic_bezier(0.0, 0.0, 0.58, 1.0, t),
            Self::EaseInOut => cubic_bezier(0.42, 0.0, 0.58, 1.0, t),
            Self::Bounce => bounce(t),
            Self::Elastic => elastic(t),
            Self::Spring => spring(t),
            Self::CubicBezier(x1, y1, x2, y2) => cubic_bezier(*x1, *y1, *x2, *y2, t),
        }
    }
}

/// Cubic bezier easing: standard implementation.
fn cubic_bezier(x1: f64, y1: f64, x2: f64, y2: f64, t: f64) -> f64 {
    // Use Newton-Raphson to find t for x, then evaluate y
    let mut guess = t;
    for _ in 0..8 {
        let x = sample_curve_x(x1, x2, guess) - t;
        if x.abs() < 1e-7 {
            break;
        }
        let dx = sample_curve_derivative_x(x1, x2, guess);
        if dx.abs() < 1e-7 {
            break;
        }
        guess -= x / dx;
    }
    sample_curve_y(y1, y2, guess)
}

fn sample_curve_x(x1: f64, x2: f64, t: f64) -> f64 {
    (1.0 - t).powi(3) * 0.0
        + 3.0 * (1.0 - t).powi(2) * t * x1
        + 3.0 * (1.0 - t) * t.powi(2) * x2
        + t.powi(3) * 1.0
}

fn sample_curve_derivative_x(x1: f64, x2: f64, t: f64) -> f64 {
    3.0 * (1.0 - t).powi(2) * (x1 - 0.0)
        + 6.0 * (1.0 - t) * t * (x2 - x1)
        + 3.0 * t.powi(2) * (1.0 - x2)
}

fn sample_curve_y(y1: f64, y2: f64, t: f64) -> f64 {
    (1.0 - t).powi(3) * 0.0
        + 3.0 * (1.0 - t).powi(2) * t * y1
        + 3.0 * (1.0 - t) * t.powi(2) * y2
        + t.powi(3) * 1.0
}

/// Bounce easing.
fn bounce(t: f64) -> f64 {
    let n1 = 7.5625;
    let d1 = 2.75;
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let t = t - 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        let t = t - 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / d1;
        n1 * t * t + 0.984375
    }
}

/// Elastic easing.
fn elastic(t: f64) -> f64 {
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let c4 = (2.0 * std::f64::consts::PI) / 3.0;
    -2.0f64.powf(10.0 * t - 10.0) * ((t * 10.0 - 10.75) * c4).sin()
}

/// Spring easing (damped harmonic oscillator).
fn spring(t: f64) -> f64 {
    let decay = (-6.0 * t).exp();
    1.0 - decay * (6.0 * t * std::f64::consts::PI).cos()
}

impl AnimationDirector {
    pub fn new() -> Self {
        Self
    }

    /// Build an animation timeline from storyboard animation cues and style constraints.
    pub fn build_timeline(&self, cues: &[AnimationCue], style: &StyleProfile) -> AnimationTimeline {
        let mut elements = Vec::new();
        let total_duration = cues.last().map(|c| c.time_sec + 3.0).unwrap_or(10.0);

        for (i, cue) in cues.iter().enumerate() {
            let (entrance_type, exit_type) = match style.typography.entrance_animation.as_str() {
                "typewriter" => (EasingFunction::EaseOut, EasingFunction::EaseIn),
                "bounce" => (EasingFunction::Bounce, EasingFunction::EaseIn),
                "slide" => (EasingFunction::EaseOut, EasingFunction::EaseIn),
                _ => (EasingFunction::Ease, EasingFunction::Ease),
            };

            let font_size = style.typography.font_size_pct_range.1 * 720.0 / 100.0; // Based on 720p height
            let color = style
                .typography
                .color_palette
                .first()
                .cloned()
                .unwrap_or_else(|| "#FFFFFF".into());

            let is_subtitle = cue.animation.contains("subtitle");
            // Subtitles sit at the bottom, hold for their cue window and do not
            // fly in — anything else would read as a title card.
            let hold = cue.duration_sec.unwrap_or(2.0);
            let (enter_dur, exit_dur) = if is_subtitle {
                (0.12, 0.12)
            } else {
                (0.5, 0.3)
            };
            // Preset text elements all default to the same y; stagger them into a
            // small caption block so "标题 / 日期 / 地点" don't render on top of
            // each other.
            let slot = (i % 4) as f64;
            let hold_y = if is_subtitle {
                0.88
            } else {
                0.10 + 0.085 * slot
            };
            let enter_y = if is_subtitle { hold_y } else { hold_y + 0.03 };
            let font_size = if is_subtitle {
                font_size * 0.78
            } else {
                font_size
            };

            let element = AnimationElement {
                element_id: format!("anim_{}", i),
                element_type: match cue.animation.as_str() {
                    a if a.contains("subtitle") => ElementType::Subtitle,
                    a if a.contains("scoreboard") || a.contains("data") => ElementType::DataWidget,
                    a if a.contains("progress") => ElementType::ProgressBar,
                    a if a.contains("sticker") || a.contains("emoji") => ElementType::Sticker,
                    _ => ElementType::TextOverlay,
                },
                content: cue.content.clone(),
                style: ElementStyle {
                    font_family: Some(style.typography.font_family.clone()),
                    font_size: Some(font_size),
                    color: Some(color),
                    background_color: None,
                    border_radius: None,
                },
                keyframes: ElementKeyframes {
                    entrance: Keyframe {
                        easing: entrance_type,
                        start_sec: cue.time_sec,
                        duration_sec: enter_dur,
                        from_state: ElementState {
                            opacity: 0.0,
                            scale: if is_subtitle { 1.0 } else { 0.8 },
                            x: 0.5,
                            y: enter_y,
                        },
                        to_state: ElementState {
                            opacity: 1.0,
                            scale: 1.0,
                            x: 0.5,
                            y: hold_y,
                        },
                    },
                    hold_duration_sec: (hold - enter_dur - exit_dur).max(0.05),
                    exit: Keyframe {
                        easing: exit_type,
                        start_sec: cue.time_sec
                            + enter_dur
                            + (hold - enter_dur - exit_dur).max(0.05),
                        duration_sec: exit_dur,
                        from_state: ElementState {
                            opacity: 1.0,
                            scale: 1.0,
                            x: 0.5,
                            y: hold_y,
                        },
                        to_state: ElementState {
                            opacity: 0.0,
                            scale: if is_subtitle { 1.0 } else { 0.9 },
                            x: 0.5,
                            y: hold_y,
                        },
                    },
                },
            };

            elements.push(element);
        }

        AnimationTimeline {
            elements,
            total_duration_sec: total_duration,
        }
    }
}

impl Default for AnimationDirector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_linear_easing() {
        assert!((EasingFunction::Linear.evaluate(0.5) - 0.5).abs() < 0.01);
    }

    #[test]
    fn test_ease_out() {
        let val = EasingFunction::EaseOut.evaluate(0.5);
        assert!(
            val > 0.5,
            "Ease out should be > 0.5 at midpoint, got {}",
            val
        );
    }

    #[test]
    fn test_ease_in() {
        let val = EasingFunction::EaseIn.evaluate(0.5);
        assert!(
            val < 0.5,
            "Ease in should be < 0.5 at midpoint, got {}",
            val
        );
    }

    #[test]
    fn test_bounce_returns_to_one() {
        let val = EasingFunction::Bounce.evaluate(1.0);
        assert!((val - 1.0).abs() < 0.01, "Bounce should return 1.0 at end");
    }

    #[test]
    fn test_spring_returns_to_one() {
        let val = EasingFunction::Spring.evaluate(1.0);
        assert!(
            (val - 1.0).abs() < 0.05,
            "Spring should approach 1.0 at end"
        );
    }
}
