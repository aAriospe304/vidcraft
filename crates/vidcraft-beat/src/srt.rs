//! SubRip (.srt) parsing and writing, plus phrase-driven planning.
//!
//! A creator can bring subtitles from anywhere (CapCut, Premiere, a whisper run,
//! a hand-written file) and VidCraft will cut the picture to those phrase times —
//! so "voiceover pacing" works even without any ASR at all.

use crate::analysis::{BeatGrid, SpeechTrack};
use crate::plan::{Caption, EditPlan, PlanOptions, PlanSource, ShotSpan};

/// One subtitle cue.
#[derive(Debug, Clone, PartialEq)]
pub struct SubtitleCue {
    /// Start time in seconds.
    pub start: f64,
    /// End time in seconds.
    pub end: f64,
    /// Cue text (may contain line breaks).
    pub text: String,
}

/// Parse a SubRip file.
///
/// Tolerant on purpose: accepts `HH:MM:SS,mmm` and `HH:MM:SS.mmm`, skips the
/// numeric index lines, keeps multi-line text, and drops malformed blocks.
pub fn parse_srt(input: &str) -> Vec<SubtitleCue> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = Vec::new();
    let mut block: Vec<&str> = Vec::new();

    for line in normalized.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            if let Some(cue) = parse_block(&block) {
                cues.push(cue);
            }
            block.clear();
            continue;
        }
        block.push(line);
    }

    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    cues
}

fn parse_block(lines: &[&str]) -> Option<SubtitleCue> {
    if lines.is_empty() {
        return None;
    }
    // optional numeric index
    let mut idx = 0;
    if lines[0].trim().parse::<u32>().is_ok() {
        idx = 1;
    }
    let time_line = lines.get(idx)?;
    let (start, end) = parse_time_line(time_line)?;
    let text = lines
        .get(idx + 1..)
        .unwrap_or(&[])
        .iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if text.is_empty() {
        return None;
    }
    Some(SubtitleCue {
        start,
        end: end.max(start + 0.05),
        text,
    })
}

fn parse_time_line(line: &str) -> Option<(f64, f64)> {
    let (a, b) = line.split_once("-->")?;
    Some((parse_timestamp(a)?, parse_timestamp(b)?))
}

fn parse_timestamp(raw: &str) -> Option<f64> {
    let s = raw.trim().replace(',', ".");
    // HH:MM:SS.mmm
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h: f64 = parts[0].trim().parse().ok()?;
    let m: f64 = parts[1].trim().parse().ok()?;
    let sec: f64 = parts[2].trim().parse().ok()?;
    Some(h * 3600.0 + m * 60.0 + sec)
}

fn format_timestamp(t: f64) -> String {
    let t = t.max(0.0);
    let total_ms = (t * 1000.0).round() as u64;
    let ms = total_ms % 1000;
    let total_s = total_ms / 1000;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}

/// Render cues as SubRip.
pub fn to_srt(cues: &[SubtitleCue]) -> String {
    let mut out = String::new();
    for (i, cue) in cues.iter().enumerate() {
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            i + 1,
            format_timestamp(cue.start),
            format_timestamp(cue.end),
            cue.text
        ));
    }
    out
}

impl SpeechTrack {
    /// Build a speech track directly from known phrase times (e.g. subtitles),
    /// bypassing voice-activity detection entirely.
    pub fn from_phrases(phrases: &[(f64, f64)]) -> Self {
        let mut spans: Vec<(f64, f64)> = phrases
            .iter()
            .copied()
            .filter(|(s, e)| e > s && *s >= 0.0)
            .collect();
        spans.sort_by(|a, b| a.0.total_cmp(&b.0));

        let mut merged: Vec<(f64, f64)> = Vec::new();
        for (s, e) in spans {
            match merged.last_mut() {
                Some(last) if s <= last.1 + 0.05 => last.1 = last.1.max(e),
                _ => merged.push((s, e)),
            }
        }

        let speech_sec: f64 = merged.iter().map(|(s, e)| e - s).sum();
        let duration = merged.last().map(|(_, e)| *e).unwrap_or(0.0);
        let mut longest_gap = 0f64;
        let mut cursor = 0f64;
        for (s, e) in &merged {
            longest_gap = longest_gap.max((s - cursor).max(0.0));
            cursor = *e;
        }
        longest_gap = longest_gap.max((duration - cursor).max(0.0));

        Self {
            speech_ratio: if duration > 0.0 {
                speech_sec / duration
            } else {
                0.0
            },
            speech_sec,
            duration_sec: duration,
            longest_gap_sec: longest_gap,
            spans: merged,
        }
    }
}

/// Plan cuts directly from subtitle cues.
///
/// Each cue start becomes a cut (snapped to the nearest beat when a grid is
/// usable, because cue timings are ours to move), so **N cues give N shots** —
/// unlike the VAD path, which merges near-adjacent phrases and can collapse a
/// whole script into two shots.
pub fn plan_from_cues(
    cues: &[SubtitleCue],
    grid: Option<&BeatGrid>,
    opts: &PlanOptions,
) -> EditPlan {
    if cues.is_empty() {
        return EditPlan {
            source: PlanSource::None,
            notes: vec!["subtitle file had no usable cues".into()],
            ..Default::default()
        };
    }

    let last_end = cues.iter().map(|c| c.end).fold(0.0f64, f64::max);
    let duration = match opts.duration_sec {
        Some(d) if d > 0.5 => d,
        _ => last_end,
    };

    // half a beat of snap tolerance: cue times are authored, not measured
    let snap_tol = grid
        .filter(|g| g.is_usable())
        .map(|g| (g.interval_sec * 0.55).min(0.35))
        .map(|t| t.max(opts.snap_tolerance_sec))
        .unwrap_or(opts.snap_tolerance_sec);

    let mut bounds: Vec<f64> = Vec::new();
    let mut snapped = 0usize;
    for cue in cues {
        let mut t = cue.start;
        if let Some(g) = grid.filter(|g| g.is_usable())
            && let Some(beat) = g.snap(t, snap_tol)
        {
            if (beat - t).abs() > 1e-6 {
                snapped += 1;
            }
            t = beat;
        }
        // a boundary inside the opening beat just creates a 0.2 s stub; let the
        // first shot start at 0 instead
        if t > 0.30 && t < duration - 0.05 {
            bounds.push((t * 1000.0).round() / 1000.0);
        }
    }

    // Long cues keep the subtitle on screen but still need picture cuts, otherwise
    // a 6 s narration line becomes one 6 s shot and the beat is lost. Split any cue
    // longer than `max_shot_sec` into beat-aligned pieces of at most that length.
    let mut split_long = 0usize;
    let max_shot = opts.max_shot_sec.max(1.0);
    for cue in cues {
        let span = cue.end - cue.start;
        if span <= max_shot {
            continue;
        }
        let pieces = (span / max_shot).ceil() as usize;
        for k in 1..pieces {
            let target = cue.start + span * k as f64 / pieces as f64;
            if target <= 0.30 || target >= duration - 0.35 {
                continue;
            }
            let placed = match grid.filter(|g| g.is_usable()) {
                Some(g) => match g.snap(target, 0.30) {
                    Some(beat) => {
                        if (beat - target).abs() > 1e-6 {
                            snapped += 1;
                        }
                        beat
                    }
                    None => target,
                },
                None => target,
            };
            bounds.push((placed * 1000.0).round() / 1000.0);
            split_long += 1;
        }
    }
    bounds.sort_by(f64::total_cmp);
    bounds.dedup_by(|a, b| (*a - *b).abs() < 0.20);
    // a trailing sliver is worse than a slightly longer last shot
    if let Some(&last) = bounds.last()
        && duration - last < 0.35
    {
        bounds.pop();
    }

    let mut edges = vec![0.0];
    edges.extend(bounds);
    edges.push(duration);

    let mut shots = Vec::new();
    for w in edges.windows(2) {
        if w[1] - w[0] > 0.08 {
            shots.push(ShotSpan {
                index: shots.len() + 1,
                start: w[0],
                end: w[1],
            });
        }
    }

    // One caption per shot: the cue text that covers the shot's start.
    let captions: Vec<Caption> = shots
        .iter()
        .map(|s| Caption {
            start: s.start,
            end: s.end,
            text: cues
                .iter()
                .map(|c| {
                    let overlap = (s.end.min(c.end) - s.start.max(c.start)).max(0.0);
                    (overlap, c)
                })
                .filter(|(overlap, _)| *overlap > 0.05)
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, c)| c.text.replace('\n', " "))
                .unwrap_or_default(),
        })
        .collect();

    EditPlan {
        duration_sec: (duration * 1000.0).round() / 1000.0,
        shots: shots.clone(),
        captions,
        subtitles: cues
            .iter()
            .map(|c| Caption {
                start: c.start,
                end: c.end,
                text: c.text.replace('\n', " "),
            })
            .collect(),
        source: PlanSource::Voice,
        snapped_cuts: snapped.min(shots.len().saturating_sub(1)),
        bpm: grid.map(|g| g.bpm),
        notes: {
            let mut notes = vec![
                format!("{} cue(s) → {} shot(s)", cues.len(), shots.len()),
                format!("{} cue(s) on the subtitle track", cues.len()),
            ];
            if split_long > 0 {
                notes.push(format!(
                    "{split_long} long cue(s) split every {max_shot:.1} s so the cuts stay on the beat"
                ));
            }
            notes
        },
    }
}

/// Convenience: the cue list as `(start, end, text)` triples, in order.
pub fn cue_phrases(cues: &[SubtitleCue]) -> Vec<(f64, f64, String)> {
    cues.iter()
        .map(|c| (c.start, c.end, c.text.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRT: &str = "1\r\n00:00:00,500 --> 00:00:01,800\r\n先热锅\r\n\r\n2\r\n00:00:02,400 --> 00:00:04,000\r\n再下油\r\n第二行\r\n\r\n3\r\n00:00:05,000 --> 00:00:06,000\r\n最后翻炒\r\n";

    #[test]
    fn parses_cues_with_crlf_and_multiline() {
        let cues = parse_srt(SRT);
        assert_eq!(cues.len(), 3);
        assert!((cues[0].start - 0.5).abs() < 1e-6);
        assert!((cues[0].end - 1.8).abs() < 1e-6);
        assert_eq!(cues[0].text, "先热锅");
        assert_eq!(cues[1].text, "再下油\n第二行");
        assert!((cues[2].start - 5.0).abs() < 1e-6);
    }

    #[test]
    fn parses_dot_milliseconds_and_missing_index() {
        let srt = "00:00:01.250 --> 00:00:02.000\nhi\n";
        let cues = parse_srt(srt);
        assert_eq!(cues.len(), 1);
        assert!((cues[0].start - 1.25).abs() < 1e-6);
    }

    #[test]
    fn roundtrips_through_to_srt() {
        let cues = parse_srt(SRT);
        let rendered = to_srt(&cues);
        let again = parse_srt(&rendered);
        assert_eq!(cues, again);
    }

    #[test]
    fn builds_speech_track_from_phrases() {
        let track = SpeechTrack::from_phrases(&[(0.5, 1.8), (2.4, 4.0)]);
        assert_eq!(track.spans.len(), 2);
        assert!((track.speech_sec - 2.9).abs() < 1e-6);
        assert!((track.longest_gap_sec - 0.6).abs() < 1e-6);
    }

    #[test]
    fn plan_from_cues_uses_caption_text() {
        let cues = parse_srt(SRT);
        let plan = plan_from_cues(&cues, None, &PlanOptions::default());
        assert_eq!(plan.source, PlanSource::Voice);
        let texts: Vec<&str> = plan
            .captions
            .iter()
            .map(|c| c.text.as_str())
            .filter(|t| !t.is_empty())
            .collect();
        assert_eq!(texts, vec!["先热锅", "再下油 第二行", "最后翻炒"]);
        assert!(plan.shots.len() >= 3, "{:?}", plan.shots);
    }

    #[test]
    fn long_cue_is_split_at_beats_for_the_picture() {
        // one 6 s cue over a 120 BPM grid: the subtitle must stay whole but the
        // picture has to cut, otherwise the whole video is a single 6 s shot
        let cues = vec![SubtitleCue {
            start: 0.0,
            end: 6.0,
            text: "下班回家做一口热饭。".into(),
        }];
        let grid = BeatGrid {
            bpm: 120.0,
            interval_sec: 0.5,
            beats_per_bar: 4,
            beats: (0..16).map(|i| i as f64 * 0.5).collect(),
            confidence: 0.9,
            duration_sec: 8.0,
            offset_sec: 0.0,
        };
        let opts = PlanOptions {
            duration_sec: Some(6.0),
            max_shot_sec: 2.0,
            ..Default::default()
        };
        let plan = plan_from_cues(&cues, Some(&grid), &opts);
        assert!(
            plan.shots.len() >= 3,
            "expected the long cue to be split: {plan:?}"
        );
        assert_eq!(plan.subtitles.len(), 1, "subtitle stays whole");
        for shot in &plan.shots {
            assert!(shot.end - shot.start <= 2.05, "{shot:?}");
        }
        // every interior boundary sits on a beat
        for w in plan.shots.windows(2) {
            let boundary = w[1].start;
            assert!(
                grid.snap(boundary, 0.05).is_some(),
                "cut at {boundary} is not on a beat"
            );
        }
    }
}
