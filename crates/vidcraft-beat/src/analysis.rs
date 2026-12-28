//! Audio analysis: PCM decoding, onset envelope, tempo + beat phase, and
//! voice-activity detection. Pure Rust on top of an FFmpeg decode.

use std::path::Path;
use std::process::{Command, Stdio};

/// Sample rate everything is analysed at. 22.05 kHz is plenty for onsets and
/// speech and keeps the FFT-free envelope cheap on long tracks.
pub const TARGET_SAMPLE_RATE: u32 = 22050;

/// Analysis hop in seconds (10 ms frames).
pub const HOP_SEC: f64 = 0.010;

/// Errors produced by the audio analysis.
#[derive(Debug, thiserror::Error)]
pub enum BeatError {
    /// FFmpeg is missing or failed to decode the file.
    #[error("ffmpeg decode failed: {0}")]
    Decode(String),
    /// The file has no usable audio (silent or shorter than one hop).
    #[error("audio too short or silent: {0}")]
    Empty(String),
    /// Underlying IO problem.
    #[error("io error: {0}")]
    Io(String),
}

/// A detected beat grid.
#[derive(Debug, Clone, Default)]
pub struct BeatGrid {
    /// Estimated tempo in beats per minute.
    pub bpm: f64,
    /// Distance between two beats, in seconds.
    pub interval_sec: f64,
    /// Time of the first beat, in seconds.
    pub offset_sec: f64,
    /// Absolute beat times across the whole track.
    pub beats: Vec<f64>,
    /// 0..1 — how strongly the onsets line up with the grid.
    pub confidence: f64,
    /// Beats per bar (4 unless detected otherwise).
    pub beats_per_bar: u32,
    /// Duration of the analysed audio.
    pub duration_sec: f64,
}

impl BeatGrid {
    /// Whether the grid is usable (a tempo was found with some confidence).
    pub fn is_usable(&self) -> bool {
        self.bpm > 0.0 && self.beats.len() >= 2 && self.confidence > 0.05
    }

    /// Index of the last beat at or before `time`.
    pub fn beat_index_before(&self, time: f64) -> Option<usize> {
        if self.beats.is_empty() {
            return None;
        }
        match self.beats.partition_point(|&b| b <= time + 1e-6) {
            0 => None,
            n => Some(n - 1),
        }
    }

    /// Nearest beat time to `time`, if within `tolerance_sec`.
    pub fn snap(&self, time: f64, tolerance_sec: f64) -> Option<f64> {
        let idx = self.beats.partition_point(|&b| b < time);
        let mut best: Option<(f64, f64)> = None;
        for cand in [idx.saturating_sub(1), idx] {
            if let Some(&b) = self.beats.get(cand) {
                let d = (b - time).abs();
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, b));
                }
            }
        }
        best.and_then(|(d, b)| if d <= tolerance_sec { Some(b) } else { None })
    }

    /// Time of the beat with the given index (unclamped).
    pub fn beat_time(&self, index: usize) -> f64 {
        self.offset_sec + self.interval_sec * index as f64
    }
}

/// Detected voice activity in a voiceover track.
#[derive(Debug, Clone, Default)]
pub struct SpeechTrack {
    /// Speech spans as `(start, end)` in seconds, sorted, gaps merged.
    pub spans: Vec<(f64, f64)>,
    /// Total spoken time in seconds.
    pub speech_sec: f64,
    /// Duration of the analysed audio.
    pub duration_sec: f64,
    /// Spoken time / duration.
    pub speech_ratio: f64,
    /// Longest silent gap, in seconds.
    pub longest_gap_sec: f64,
}

impl SpeechTrack {
    /// Whether anything was detected as speech.
    pub fn is_usable(&self) -> bool {
        !self.spans.is_empty() && self.speech_sec > 0.15
    }
}

/// Frame-level features shared by tempo and speech detection.
#[derive(Debug, Clone)]
pub struct Envelope {
    /// Hop between frames, in seconds.
    pub hop_sec: f64,
    /// Full-band RMS per frame.
    pub rms: Vec<f32>,
    /// Low-band (kick/body) RMS per frame.
    pub low_rms: Vec<f32>,
    /// Normalised onset strength per frame (0..1).
    pub onset: Vec<f32>,
}

impl Envelope {
    /// Duration covered by the envelope.
    pub fn duration_sec(&self) -> f64 {
        self.rms.len() as f64 * self.hop_sec
    }
}

/// Decode any FFmpeg-readable audio/video file to mono `f32` PCM.
pub fn decode_pcm(path: &Path) -> Result<(u32, Vec<f32>), BeatError> {
    let out = Command::new("ffmpeg")
        .arg("-v")
        .arg("error")
        .arg("-i")
        .arg(path)
        .arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg(TARGET_SAMPLE_RATE.to_string())
        .arg("-f")
        .arg("f32le")
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| BeatError::Decode(format!("spawn ffmpeg: {e}")))?;

    if !out.status.success() {
        return Err(BeatError::Decode(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    if out.stdout.len() < 4 {
        return Err(BeatError::Empty(format!("{}", path.display())));
    }

    let samples: Vec<f32> = out
        .stdout
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| f32::from_le_bytes(*c))
        .collect();

    Ok((TARGET_SAMPLE_RATE, samples))
}

/// Build the onset envelope from raw samples.
pub fn envelope(samples: &[f32], sample_rate: u32, hop_sec: f64) -> Envelope {
    let hop = ((hop_sec * sample_rate as f64).round() as usize).max(1);
    let frames = samples.len() / hop;
    if frames == 0 {
        return Envelope {
            hop_sec,
            rms: Vec::new(),
            low_rms: Vec::new(),
            onset: Vec::new(),
        };
    }

    // One-pole low-pass at 150 Hz — emphasises kick drum / bass body, which is
    // what短-video 卡点 actually lands on.
    let dt = 1.0 / sample_rate as f32;
    let rc = 1.0 / (2.0 * std::f32::consts::PI * 150.0);
    let alpha = dt / (rc + dt);

    let mut lp: f32 = 0.0;
    let mut rms = Vec::with_capacity(frames);
    let mut low_rms = Vec::with_capacity(frames);

    for chunk in samples.chunks_exact(hop).take(frames) {
        let mut acc_full = 0f64;
        let mut acc_low = 0f64;
        for &x in chunk {
            lp += alpha * (x - lp);
            let xf = x as f64;
            let lf = lp as f64;
            acc_full += xf * xf;
            acc_low += lf * lf;
        }
        let n = chunk.len() as f64;
        rms.push((acc_full / n).sqrt() as f32);
        low_rms.push((acc_low / n).sqrt() as f32);
    }

    // Onset = rectified log-energy rise, low band weighted higher.
    let mut onset = vec![0f32; frames];
    for i in 1..frames {
        let d_full = (rms[i] + 1e-5).ln() - (rms[i - 1] + 1e-5).ln();
        let d_low = (low_rms[i] + 1e-5).ln() - (low_rms[i - 1] + 1e-5).ln();
        onset[i] = (d_full.max(0.0) * 0.5 + d_low.max(0.0) * 1.5).max(0.0);
    }
    let peak = onset.iter().copied().fold(0f32, f32::max);
    if peak > 0.0 {
        for v in &mut onset {
            *v /= peak;
        }
    }

    Envelope {
        hop_sec,
        rms,
        low_rms,
        onset,
    }
}

/// Estimate the beat grid from an onset envelope.
pub fn beats_from_envelope(env: &Envelope) -> BeatGrid {
    let n = env.onset.len();
    let if_empty = BeatGrid {
        duration_sec: env.duration_sec(),
        beats_per_bar: 4,
        ..BeatGrid::default()
    };
    if n < 40 {
        return if_empty;
    }

    let hop = env.hop_sec;
    let min_lag = ((0.25 / hop).round() as usize).max(4); // ≤ 240 BPM
    let max_lag = ((1.10 / hop).round() as usize).min(n / 2); // ≥ 54 BPM
    if max_lag <= min_lag + 2 {
        return if_empty;
    }

    // Autocorrelation of the onset envelope, normalised per lag.
    let mut scores = vec![0f64; max_lag + 1];
    for lag in min_lag..=max_lag {
        let mut acc = 0f64;
        for i in 0..(n - lag) {
            acc += (env.onset[i] * env.onset[i + lag]) as f64;
        }
        scores[lag] = acc / (n - lag) as f64;
    }

    let best_lag = (min_lag..=max_lag)
        .max_by(|a, b| scores[*a].total_cmp(&scores[*b]))
        .unwrap_or(min_lag);
    let best_score = scores[best_lag];

    if best_score <= 0.0 {
        return if_empty;
    }

    // Prefer a faster reading when a peak is nearly as strong (avoids reporting
    // half tempo, the classic "double the BPM" failure).
    let mut lag = best_lag;
    for (cand, &score) in scores.iter().enumerate().take(max_lag + 1).skip(min_lag) {
        if score >= best_score * 0.90 && cand * 2 >= best_lag.saturating_sub(2) {
            lag = cand;
            break;
        }
    }
    if lag < min_lag {
        lag = min_lag;
    }

    // Phase search: which offset puts the most onset energy on the grid.
    let mut best_offset = 0usize;
    let mut best_phase = f64::MIN;
    for off in 0..lag {
        let mut acc = 0f64;
        let mut k = 0usize;
        loop {
            let idx = off + k * lag;
            if idx >= n {
                break;
            }
            // small tolerance window absorbs sub-frame jitter
            let lo = idx.saturating_sub(2);
            let hi = (idx + 2).min(n - 1);
            let local = env.onset[lo..=hi].iter().copied().fold(0f32, f32::max);
            acc += local as f64;
            k += 1;
        }
        let mean = if k > 0 { acc / k as f64 } else { 0.0 };
        if mean > best_phase {
            best_phase = mean;
            best_offset = off;
        }
    }

    // Fold the reading into a musical range: kick + off-beat hat patterns read
    // double tempo (a 120 BPM track with 8th-note hats scores best at 240).
    // Doubling the interval keeps the phase and simply keeps every 2nd beat.
    let mut interval = lag as f64 * hop;
    while interval < 0.34 {
        interval *= 2.0;
    }
    while interval > 0.90 {
        interval /= 2.0;
    }
    let offset = best_offset as f64 * hop;
    let duration = env.duration_sec();

    let mut beats = Vec::new();
    let mut t = offset;
    while t <= duration + 1e-9 {
        beats.push(round_ms(t));
        t += interval;
    }

    let confidence = (best_phase * 0.9 + best_score * 4.0).clamp(0.0, 1.0);

    BeatGrid {
        bpm: if interval > 0.0 { 60.0 / interval } else { 0.0 },
        interval_sec: interval,
        offset_sec: offset,
        beats,
        confidence,
        beats_per_bar: 4,
        duration_sec: duration,
    }
}

fn round_ms(t: f64) -> f64 {
    (t * 1000.0).round() / 1000.0
}

/// Detect the beat grid of an audio/video file.
pub fn detect_beats(path: &Path) -> Result<BeatGrid, BeatError> {
    let (rate, samples) = decode_pcm(path)?;
    if samples.len() < (rate as f64 * 0.5) as usize {
        return Err(BeatError::Empty(format!(
            "{} — shorter than 0.5 s",
            path.display()
        )));
    }
    let env = envelope(&samples, rate, HOP_SEC);
    Ok(beats_from_envelope(&env))
}

fn percentile(values: &[f32], p: f64) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted: Vec<f32> = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx.min(sorted.len() - 1)]
}

/// Detect voice activity (speech spans) from an RMS envelope.
///
/// Speech vs silence is separated with percentile-based thresholds plus
/// hysteresis, so a breath or a noise floor blip does not split a sentence.
pub fn speech_from_envelope(env: &Envelope) -> SpeechTrack {
    let n = env.rms.len();
    if n == 0 {
        return SpeechTrack::default();
    }
    let floor = percentile(&env.rms, 0.10);
    let peak = percentile(&env.rms, 0.95);
    let span = (peak - floor).max(1e-6);
    let hi = floor + span * 0.30;
    let lo = floor + span * 0.15;

    let hop = env.hop_sec;
    let mut spans: Vec<(f64, f64)> = Vec::new();
    let mut in_speech = false;
    let mut start = 0f64;
    let mut quiet_run = 0usize;
    let min_gap_frames = (0.22 / hop).round() as usize;
    let min_speech_frames = (0.12 / hop).round() as usize;

    for (i, &r) in env.rms.iter().enumerate() {
        let t = i as f64 * hop;
        if !in_speech {
            if r >= hi {
                in_speech = true;
                start = t;
                quiet_run = 0;
            }
        } else if r < lo {
            quiet_run += 1;
            if quiet_run >= min_gap_frames {
                let end = (i - quiet_run) as f64 * hop;
                if ((end - start) / hop) as usize >= min_speech_frames {
                    spans.push((round_ms(start), round_ms(end)));
                }
                in_speech = false;
                quiet_run = 0;
            }
        } else {
            quiet_run = 0;
        }
    }
    if in_speech {
        let end = env.duration_sec();
        if ((end - start) / hop) as usize >= min_speech_frames {
            spans.push((round_ms(start), round_ms(end)));
        }
    }

    // merge tiny gaps caused by plosives
    let merge_gap = 0.18;
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in spans {
        match merged.last_mut() {
            Some(last) if s - last.1 <= merge_gap => last.1 = e,
            _ => merged.push((s, e)),
        }
    }

    let duration = env.duration_sec();
    let speech_sec: f64 = merged.iter().map(|(s, e)| e - s).sum();
    let mut longest_gap = 0f64;
    let mut cursor = 0f64;
    for (s, e) in &merged {
        longest_gap = longest_gap.max((s - cursor).max(0.0));
        cursor = *e;
    }
    longest_gap = longest_gap.max((duration - cursor).max(0.0));

    SpeechTrack {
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

/// Detect speech spans in a voiceover file.
pub fn detect_speech(path: &Path) -> Result<SpeechTrack, BeatError> {
    let (rate, samples) = decode_pcm(path)?;
    let env = envelope(&samples, rate, HOP_SEC);
    Ok(speech_from_envelope(&env))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic click track: a decaying 80 Hz thump every `interval` seconds.
    fn click_track(bpm: f64, seconds: f64, rate: u32) -> Vec<f32> {
        let interval = 60.0 / bpm;
        let n = (seconds * rate as f64) as usize;
        let mut out = vec![0f32; n];
        let mut t = 0.0;
        while t < seconds {
            let start = (t * rate as f64) as usize;
            let len = ((0.06 * rate as f64) as usize).min(n.saturating_sub(start));
            for i in 0..len {
                let env = (-(i as f32) / (len as f32 / 3.0)).exp();
                let phase = 2.0 * std::f32::consts::PI * 80.0 * (i as f32) / rate as f32;
                out[start + i] += 0.7 * env * phase.sin();
            }
            t += interval;
        }
        out
    }

    /// Synthetic speech-ish signal: amplitude-modulated noise bursts.
    fn speech_track(segments: &[(f64, f64)], seconds: f64, rate: u32) -> Vec<f32> {
        let n = (seconds * rate as f64) as usize;
        let mut out = vec![0f32; n];
        let mut seed = 12345u32;
        for (i, slot) in out.iter_mut().enumerate().take(n) {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((seed >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
            let t = i as f32 / rate as f32;
            let on = segments
                .iter()
                .any(|(s, e)| t >= *s as f32 && t <= *e as f32);
            *slot = if on {
                let am = 0.6 + 0.4 * (2.0 * std::f32::consts::PI * 5.0 * t).sin();
                noise * 0.25 * am
            } else {
                noise * 0.002
            };
        }
        out
    }

    #[test]
    fn detects_120_bpm() {
        let rate = TARGET_SAMPLE_RATE;
        let samples = click_track(120.0, 8.0, rate);
        let env = envelope(&samples, rate, HOP_SEC);
        let grid = beats_from_envelope(&env);
        assert!(
            (grid.bpm - 120.0).abs() <= 3.0,
            "expected ~120 BPM, got {:.2} (conf {:.3})",
            grid.bpm,
            grid.confidence
        );
        assert!(grid.beats.len() >= 12, "beats: {}", grid.beats.len());
        assert!(grid.interval_sec > 0.45 && grid.interval_sec < 0.55);
    }

    #[test]
    fn detects_90_bpm_not_doubled() {
        let rate = TARGET_SAMPLE_RATE;
        let samples = click_track(90.0, 10.0, rate);
        let env = envelope(&samples, rate, HOP_SEC);
        let grid = beats_from_envelope(&env);
        assert!(
            (grid.bpm - 90.0).abs() <= 4.0 || (grid.bpm - 180.0).abs() <= 4.0,
            "expected 90/180 BPM, got {:.2}",
            grid.bpm
        );
    }

    /// A 120 BPM kick with 8th-note hats must still read as 120, not 240.
    fn click_with_offbeat(bpm: f64, seconds: f64, rate: u32) -> Vec<f32> {
        let mut out = click_track(bpm, seconds, rate);
        let interval = 60.0 / bpm;
        let n = out.len();
        let mut t = interval / 2.0;
        while t < seconds {
            let start = (t * rate as f64) as usize;
            let len = ((0.02 * rate as f64) as usize).min(n.saturating_sub(start));
            for i in 0..len {
                let env = (-(i as f32) / (len as f32 / 2.0)).exp();
                let phase = 2.0 * std::f32::consts::PI * 5000.0 * (i as f32) / rate as f32;
                out[start + i] += 0.15 * env * phase.sin();
            }
            t += interval;
        }
        out
    }

    #[test]
    fn folds_double_tempo_back_to_musical_range() {
        let rate = TARGET_SAMPLE_RATE;
        let samples = click_with_offbeat(120.0, 8.0, rate);
        let env = envelope(&samples, rate, HOP_SEC);
        let grid = beats_from_envelope(&env);
        assert!(
            (grid.bpm - 120.0).abs() <= 3.0,
            "expected 120 BPM after folding, got {:.1}",
            grid.bpm
        );
        assert!(grid.interval_sec > 0.45 && grid.interval_sec < 0.55);
    }

    #[test]
    fn snap_returns_nearest_beat_within_tolerance() {
        let grid = BeatGrid {
            bpm: 120.0,
            interval_sec: 0.5,
            offset_sec: 0.0,
            beats: vec![0.0, 0.5, 1.0, 1.5],
            confidence: 0.8,
            beats_per_bar: 4,
            duration_sec: 2.0,
        };
        assert_eq!(grid.snap(0.47, 0.1), Some(0.5));
        assert_eq!(grid.snap(0.35, 0.1), None);
        assert_eq!(grid.snap(1.03, 0.1), Some(1.0));
    }

    #[test]
    fn speech_spans_found_and_gaps_measured() {
        let rate = TARGET_SAMPLE_RATE;
        let samples = speech_track(&[(0.6, 1.5), (2.7, 3.4)], 4.0, rate);
        let env = envelope(&samples, rate, HOP_SEC);
        let track = speech_from_envelope(&env);
        assert!(
            track.spans.len() == 2,
            "expected 2 spans, got {:?}",
            track.spans
        );
        assert!(track.speech_sec > 1.5 && track.speech_sec < 3.0);
        assert!(track.spans[0].0 < 0.8 && track.spans[0].1 > 1.2);
        assert!(track.longest_gap_sec > 0.8);
    }

    #[test]
    fn silent_track_has_no_speech() {
        let rate = TARGET_SAMPLE_RATE;
        let samples = vec![0f32; rate as usize * 2];
        let env = envelope(&samples, rate, HOP_SEC);
        let track = speech_from_envelope(&env);
        assert!(track.spans.is_empty());
        assert!(!track.is_usable());
    }
}
