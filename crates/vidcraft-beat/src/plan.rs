//! Turning a beat grid and/or a voiceover track into a concrete edit plan.
//!
//! The plan is the tunable surface of the "卡点" feature: every parameter here
//! changes the shot boundaries deterministically, and `vidcraft cutlist` can
//! print the result before rendering anything.

use crate::analysis::{BeatGrid, SpeechTrack};

/// One shot in the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotSpan {
    /// 1-based shot number (matches the composer's shot ordering).
    pub index: usize,
    /// Start time on the timeline, in seconds.
    pub start: f64,
    /// End time on the timeline, in seconds.
    pub end: f64,
}

impl ShotSpan {
    /// Shot length in seconds.
    pub fn duration(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    /// Whether this shot's start sits exactly on a beat.
    pub fn on_beat(&self, grid: &BeatGrid, tolerance_sec: f64) -> bool {
        grid.snap(self.start, tolerance_sec).is_some()
    }
}

/// A caption window.
#[derive(Debug, Clone, PartialEq)]
pub struct Caption {
    /// Start time in seconds.
    pub start: f64,
    /// End time in seconds.
    pub end: f64,
    /// Caption text (empty when no transcript was supplied).
    pub text: String,
}

/// What drove the cut positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlanSource {
    /// Cuts on the music beat grid.
    Beats,
    /// Cuts on voiceover phrase boundaries.
    Voice,
    /// Voice boundaries snapped to the beat grid, gaps filled on beats.
    Hybrid,
    /// Neither input was usable; the caller should fall back to defaults.
    #[default]
    None,
}

/// A complete, renderable edit plan.
#[derive(Debug, Clone, Default)]
pub struct EditPlan {
    /// Total duration the plan covers.
    pub duration_sec: f64,
    /// Ordered shots.
    pub shots: Vec<ShotSpan>,
    /// Caption windows (one per shot; empty for shots without speech).
    pub captions: Vec<Caption>,
    /// Subtitle track: every source cue, independent of the shot boundaries.
    /// Multiple cues can fall inside one shot — they all still get burned.
    pub subtitles: Vec<Caption>,
    /// What drove the cuts.
    pub source: PlanSource,
    /// How many shot boundaries sit on a beat.
    pub snapped_cuts: usize,
    /// Tempo used, if any.
    pub bpm: Option<f64>,
    /// Human readable notes for the CLI / logs.
    pub notes: Vec<String>,
}

impl EditPlan {
    fn empty(source: PlanSource, note: impl Into<String>) -> Self {
        Self {
            duration_sec: 0.0,
            shots: Vec::new(),
            captions: Vec::new(),
            subtitles: Vec::new(),
            source,
            snapped_cuts: 0,
            bpm: None,
            notes: vec![note.into()],
        }
    }

    /// Whether the plan produced any shot.
    pub fn is_usable(&self) -> bool {
        !self.shots.is_empty()
    }

    /// Shot durations in order (what the composer consumes).
    pub fn durations(&self) -> Vec<f64> {
        self.shots.iter().map(ShotSpan::duration).collect()
    }

    /// One-line summary for logs.
    pub fn summary(&self) -> String {
        format!(
            "{:?}: {} shots / {:.2}s total / avg {:.2}s / {}/{} cuts on beat",
            self.source,
            self.shots.len(),
            self.duration_sec,
            self.duration_sec / self.shots.len().max(1) as f64,
            self.snapped_cuts,
            self.shots.len().saturating_sub(1)
        )
    }
}

/// Knobs a creator can turn without re-editing anything by hand.
#[derive(Debug, Clone)]
pub struct PlanOptions {
    /// Hard target duration; otherwise the audio length is used.
    pub duration_sec: Option<f64>,
    /// Cut every N beats. `None` derives it from `avg_shot_sec`.
    pub beats_per_cut: Option<u32>,
    /// Preferred shot length (usually `style.rhythm.avg_shot_duration_sec`).
    pub avg_shot_sec: Option<f64>,
    /// Never shorter than this (keeps the cut readable).
    pub min_shot_sec: f64,
    /// Never longer than this (keeps the pace).
    pub max_shot_sec: f64,
    /// How far a voice boundary may move to land on a beat.
    pub snap_tolerance_sec: f64,
    /// Transcript lines, one per shot, when the creator supplied a script.
    pub transcript: Vec<String>,
}

impl Default for PlanOptions {
    fn default() -> Self {
        Self {
            duration_sec: None,
            beats_per_cut: None,
            avg_shot_sec: None,
            min_shot_sec: 0.6,
            max_shot_sec: 7.0,
            snap_tolerance_sec: 0.12,
            transcript: Vec::new(),
        }
    }
}

impl PlanOptions {
    /// Beats per cut, derived from the desired average shot length.
    fn effective_beats_per_cut(&self, grid: &BeatGrid) -> u32 {
        let interval = grid.interval_sec;
        if interval <= 0.0 {
            return 1;
        }
        let mut bpc = self
            .beats_per_cut
            .unwrap_or_else(|| match self.avg_shot_sec {
                Some(avg) if avg > 0.0 => (avg / interval).round().max(1.0) as u32,
                _ => 4,
            });
        // enforce the readable / pace bounds
        let min_for_min_shot = (self.min_shot_sec / interval).ceil().max(1.0) as u32;
        let max_for_max_shot = (self.max_shot_sec / interval).floor().max(1.0) as u32;
        bpc = bpc
            .max(min_for_min_shot)
            .min(max_for_max_shot.max(min_for_min_shot));
        // clamp against absurd values (a 4-hour shot from a 300 BPM track)
        bpc.clamp(1, 64)
    }
}

fn dedup_sorted(mut times: Vec<f64>, min_gap: f64) -> Vec<f64> {
    times.retain(|t| t.is_finite() && *t >= 0.0);
    times.sort_by(f64::total_cmp);
    let mut out: Vec<f64> = Vec::with_capacity(times.len());
    for t in times {
        if let Some(&last) = out.last()
            && t - last < min_gap
        {
            continue;
        }
        out.push(t);
    }
    out
}

fn shots_from_boundaries(boundaries: &[f64], duration: f64) -> Vec<ShotSpan> {
    let mut edges: Vec<f64> = vec![0.0];
    edges.extend(
        boundaries
            .iter()
            .copied()
            .filter(|t| *t > 0.02 && *t < duration - 0.02),
    );
    edges.push(duration);
    let mut shots = Vec::new();
    for w in edges.windows(2) {
        let (start, end) = (w[0], w[1]);
        if end - start > 0.05 {
            shots.push(ShotSpan {
                index: shots.len() + 1,
                start: round_ms(start),
                end: round_ms(end),
            });
        }
    }
    shots
}

fn round_ms(t: f64) -> f64 {
    (t * 1000.0).round() / 1000.0
}

/// Drop boundaries that would create a shot shorter than `min_shot_sec`,
/// keeping the later boundary of each cluster (it is the one aligned to a beat).
fn enforce_min_shot(bounds: Vec<f64>, duration: f64, min_shot: f64) -> Vec<f64> {
    let mut kept: Vec<f64> = Vec::with_capacity(bounds.len());
    let mut cursor = 0.0f64;
    for b in bounds {
        if b - cursor >= min_shot && duration - b >= min_shot {
            kept.push(b);
            cursor = b;
        }
    }
    kept
}

/// Assign transcript lines to shots in order, but only to shots that actually
/// carry speech — a lead-in or a breathing-pause shot stays caption-free so
/// subtitles never drift away from the voice.
fn captions_for(
    shots: &[ShotSpan],
    transcript: &[String],
    speech: Option<&SpeechTrack>,
) -> Vec<Caption> {
    let mut next_line = 0usize;
    shots
        .iter()
        .map(|s| {
            let speaks = match speech {
                Some(track) => track.spans.iter().any(|(a, b)| {
                    let overlap = (s.end.min(*b) - s.start.max(*a)).max(0.0);
                    overlap >= s.duration() * 0.5
                }),
                None => true,
            };
            let text = if speaks && next_line < transcript.len() {
                let text = transcript[next_line].clone();
                next_line += 1;
                text
            } else {
                String::new()
            };
            Caption {
                start: s.start,
                end: s.end,
                text,
            }
        })
        .collect()
}

/// Plan cuts on the music beat grid.
pub fn plan_beats(grid: &BeatGrid, opts: &PlanOptions) -> EditPlan {
    if !grid.is_usable() {
        return EditPlan::empty(
            PlanSource::Beats,
            "beat grid not usable (no clear tempo found)",
        );
    }
    let bpc = opts.effective_beats_per_cut(grid);
    let step = grid.interval_sec * bpc as f64;
    let duration = opts
        .duration_sec
        .filter(|d| *d > step)
        .unwrap_or(grid.duration_sec.max(step));

    let mut boundaries = Vec::new();
    let mut t = grid.offset_sec + step;
    while t < duration - 0.02 {
        boundaries.push(round_ms(t));
        t += step;
    }
    // a trailing stub shorter than min_shot merges into the previous shot
    if let Some(&last) = boundaries.last()
        && duration - last < opts.min_shot_sec
    {
        boundaries.pop();
    }

    let shots = shots_from_boundaries(&boundaries, duration);
    let snapped = shots
        .iter()
        .skip(1)
        .filter(|s| s.on_beat(grid, 0.03))
        .count();

    let captions = captions_for(&shots, &opts.transcript, None);
    EditPlan {
        duration_sec: round_ms(duration),
        subtitles: captions.clone(),
        captions,
        source: PlanSource::Beats,
        snapped_cuts: snapped,
        bpm: Some(grid.bpm),
        notes: vec![format!(
            "cut every {} beat(s) = {:.2}s @ {:.1} BPM",
            bpc, step, grid.bpm
        )],
        shots,
    }
}

/// Plan cuts on voiceover phrase boundaries.
pub fn plan_voice(track: &SpeechTrack, grid: Option<&BeatGrid>, opts: &PlanOptions) -> EditPlan {
    if !track.is_usable() {
        return EditPlan::empty(
            PlanSource::Voice,
            "no speech detected in the voiceover track",
        );
    }

    // An explicit target length wins; otherwise cover the whole recording.
    let duration = match opts.duration_sec {
        Some(d) if d > 0.5 => d,
        _ => track
            .duration_sec
            .max(track.spans.last().map_or(0.0, |(_, e)| *e)),
    };

    // 1. phrase boundaries, split overly long phrases, merge tiny shots
    let mut bounds: Vec<f64> = Vec::new();
    for (s, e) in &track.spans {
        let (mut a, b) = (*s, *e);
        if a > 0.02 {
            bounds.push(a);
        }
        while b - a > opts.max_shot_sec {
            a += opts.max_shot_sec;
            bounds.push(a);
        }
        if b < duration - 0.02 {
            bounds.push(b);
        }
    }
    if bounds.is_empty() {
        return EditPlan::empty(PlanSource::Voice, "degenerate speech track");
    }
    let mut bounds = dedup_sorted(bounds, 0.12);

    // 2. pull each boundary onto a beat when one is close enough
    let mut snapped = 0usize;
    if let Some(grid) = grid.filter(|g| g.is_usable()) {
        for b in bounds.iter_mut() {
            if let Some(snapped_t) = grid.snap(*b, opts.snap_tolerance_sec)
                && snapped_t > 0.02
                && snapped_t < duration - 0.02
            {
                *b = snapped_t;
                snapped += 1;
            }
        }
        bounds = dedup_sorted(bounds, 0.12);
    }
    let bounds = enforce_min_shot(bounds, duration, opts.min_shot_sec);

    let mut shots = shots_from_boundaries(&bounds, duration);

    // 3. silence at the end: extend the last shot rather than leaving dead air
    if let Some(last) = shots.last_mut()
        && duration - last.end > 0.05
        && duration - last.start <= opts.max_shot_sec
    {
        last.end = round_ms(duration);
    }

    let captions = captions_for(&shots, &opts.transcript, Some(track));
    EditPlan {
        duration_sec: round_ms(duration),
        subtitles: captions.clone(),
        captions,
        source: PlanSource::Voice,
        snapped_cuts: snapped,
        bpm: grid.map(|g| g.bpm),
        notes: vec![format!(
            "{} phrases, {:.2}s spoken ({:.0}% of the track), longest pause {:.2}s",
            track.spans.len(),
            track.speech_sec,
            track.speech_ratio * 100.0,
            track.longest_gap_sec
        )],
        shots,
    }
}

/// Plan cuts from both: voice phrase boundaries snapped to the beat grid, with
/// the silent gaps filled by beat cuts so the music keeps driving the picture.
pub fn plan_hybrid(grid: &BeatGrid, track: &SpeechTrack, opts: &PlanOptions) -> EditPlan {
    let voice = plan_voice(track, Some(grid), opts);
    if !voice.is_usable() {
        return plan_beats(grid, opts);
    }
    if !grid.is_usable() {
        return voice;
    }

    let bpc = opts.effective_beats_per_cut(grid);
    let step = grid.interval_sec * bpc as f64;
    // an explicit target duration wins over the raw voiceover length
    let duration = opts
        .duration_sec
        .filter(|d| *d > 0.5)
        .unwrap_or(voice.duration_sec);

    // When music drives the edit, every cut should land on a beat — so phrase
    // boundaries get a wider snap window than in voice-only mode.
    let snap_tol = opts
        .snap_tolerance_sec
        .max(grid.interval_sec * 0.35)
        .min(0.30);

    let mut bounds: Vec<f64> = voice
        .shots
        .iter()
        .skip(1)
        .map(|s| grid.snap(s.start, snap_tol).unwrap_or(s.start))
        .filter(|t| *t > 0.02 && *t < duration - 0.02)
        .collect();

    // fill long silent gaps with beat cuts taken straight from the grid, so the
    // picture keeps changing with the music while nobody is talking
    let mut extra = Vec::new();
    for shot in &voice.shots {
        if shot.duration() > step * 1.5 {
            let lo = shot.start + opts.min_shot_sec;
            let hi = shot.end - opts.min_shot_sec;
            let mut cursor = lo;
            for &b in grid.beats.iter().filter(|b| **b >= lo && **b <= hi) {
                if b - cursor >= step - 0.02 {
                    extra.push(b);
                    cursor = b;
                }
            }
        }
    }
    bounds.extend(extra);
    let bounds = enforce_min_shot(dedup_sorted(bounds, 0.12), duration, opts.min_shot_sec);
    let shots = shots_from_boundaries(&bounds, duration);
    let snapped = shots
        .iter()
        .skip(1)
        .filter(|s| s.on_beat(grid, 0.05))
        .count();

    let captions = captions_for(&shots, &opts.transcript, Some(track));
    EditPlan {
        duration_sec: duration,
        subtitles: captions.clone(),
        captions,
        source: PlanSource::Hybrid,
        snapped_cuts: snapped,
        bpm: Some(grid.bpm),
        notes: vec![
            format!("{:.1} BPM grid, cut every {} beats", grid.bpm, bpc),
            format!(
                "{} voice phrases / {:.2}s spoken",
                track.spans.len(),
                track.speech_sec
            ),
        ],
        shots,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid_120(duration: f64) -> BeatGrid {
        let interval = 0.5;
        let mut beats = Vec::new();
        let mut t = 0.0;
        while t <= duration {
            beats.push(t);
            t += interval;
        }
        BeatGrid {
            bpm: 120.0,
            interval_sec: interval,
            offset_sec: 0.0,
            beats,
            confidence: 0.8,
            beats_per_bar: 4,
            duration_sec: duration,
        }
    }

    #[test]
    fn beat_plan_cuts_every_n_beats() {
        let grid = grid_120(8.0);
        let plan = plan_beats(
            &grid,
            &PlanOptions {
                beats_per_cut: Some(4),
                duration_sec: Some(8.0),
                ..Default::default()
            },
        );
        assert_eq!(plan.shots.len(), 4, "{:?}", plan.shots);
        for shot in &plan.shots {
            assert!((shot.duration() - 2.0).abs() < 0.01, "{:?}", shot);
        }
        assert_eq!(plan.snapped_cuts, 3);
    }

    #[test]
    fn beats_per_cut_respects_min_shot() {
        let grid = grid_120(10.0);
        // 1 beat = 0.5 s < min_shot 0.9 s → must be promoted to 2 beats
        let plan = plan_beats(
            &grid,
            &PlanOptions {
                beats_per_cut: Some(1),
                min_shot_sec: 0.9,
                duration_sec: Some(10.0),
                ..Default::default()
            },
        );
        assert!(
            plan.shots.iter().all(|s| s.duration() >= 0.95),
            "{:?}",
            plan.shots
        );
    }

    #[test]
    fn voice_plan_follows_phrases_and_captions() {
        let track = SpeechTrack {
            spans: vec![(0.5, 1.8), (2.4, 4.0)],
            speech_sec: 2.9,
            duration_sec: 5.0,
            speech_ratio: 0.58,
            longest_gap_sec: 0.6,
        };
        let plan = plan_voice(
            &track,
            None,
            &PlanOptions {
                transcript: vec!["第一句".into(), "第二句".into()],
                ..Default::default()
            },
        );
        assert!(plan.shots.len() >= 3, "{:?}", plan.shots);
        assert_eq!(plan.captions.len(), plan.shots.len());
        let spoken: Vec<&str> = plan
            .captions
            .iter()
            .map(|c| c.text.as_str())
            .filter(|t| !t.is_empty())
            .collect();
        assert_eq!(spoken, vec!["第一句", "第二句"], "{:?}", plan.captions);
        assert!((plan.captions[0].start - 0.0).abs() < 0.01);
        assert!((plan.shots.last().unwrap().end - 5.0).abs() < 0.01);
    }

    #[test]
    fn voice_boundaries_snap_to_beats() {
        let grid = grid_120(6.0);
        let track = SpeechTrack {
            spans: vec![(0.52, 1.52), (2.03, 3.4)],
            speech_sec: 2.37,
            duration_sec: 4.0,
            speech_ratio: 0.59,
            longest_gap_sec: 0.5,
        };
        let plan = plan_voice(
            &track,
            Some(&grid),
            &PlanOptions {
                snap_tolerance_sec: 0.12,
                ..Default::default()
            },
        );
        assert!(plan.snapped_cuts >= 2, "{:?}", plan.shots);
        for shot in plan.shots.iter().skip(1) {
            assert!(grid.snap(shot.start, 0.06).is_some(), "{:?}", shot);
        }
    }

    #[test]
    fn hybrid_fills_long_silence_with_beat_cuts() {
        let grid = grid_120(8.0);
        let track = SpeechTrack {
            spans: vec![(0.4, 1.4)],
            speech_sec: 1.0,
            duration_sec: 6.0,
            speech_ratio: 0.16,
            longest_gap_sec: 4.6,
        };
        let plan = plan_hybrid(
            &grid,
            &track,
            &PlanOptions {
                beats_per_cut: Some(2),
                duration_sec: Some(6.0),
                ..Default::default()
            },
        );
        assert!(plan.shots.len() >= 3, "{:?}", plan.shots);
        assert_eq!(plan.source, PlanSource::Hybrid);
        assert_eq!(
            plan.snapped_cuts,
            plan.shots.len() - 1,
            "every interior cut should sit on a beat: {:?}",
            plan.shots
        );
    }

    #[test]
    fn unusable_inputs_fall_back() {
        let plan = plan_beats(&BeatGrid::default(), &PlanOptions::default());
        assert!(!plan.is_usable());
        assert_eq!(plan.source, PlanSource::Beats);
        let plan = plan_voice(&SpeechTrack::default(), None, &PlanOptions::default());
        assert!(!plan.is_usable());
    }
}
