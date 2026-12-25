//! Audio analysis: BPM detection, music genre classification,
//! voiceover detection, and audio feature extraction.
//!
//! Extracts audio via FFmpeg to WAV, then performs analysis in pure Rust.

use crate::video::extract_audio;
use std::path::Path;

/// Result of audio analysis.
#[derive(Debug, Clone)]
pub struct AudioAnalysis {
    /// Detected BPM (beats per minute) of the background music.
    pub bpm: Option<f64>,
    /// Whether a voiceover/commentary track is present.
    pub has_voiceover: bool,
    /// Whether background music is present.
    pub has_bgm: bool,
    /// Estimated BGM genre tags.
    pub bgm_genre: Vec<String>,
    /// Approximate voiceover-to-BGM volume ratio in dB.
    /// Positive = voiceover is louder than BGM.
    pub voiceover_volume_db: Option<f64>,
    /// Whether audio ducking (BGM lowers during voice) is detected.
    pub has_ducking: bool,
    /// Average RMS energy (0.0-1.0).
    pub energy_level: f64,
}

/// Analyze audio from a video file.
pub fn analyze_audio(video_path: &Path, temp_dir: &Path) -> Result<AudioAnalysis, AudioError> {
    // Extract audio to WAV
    let wav_path = temp_dir.join("extracted_audio.wav");
    extract_audio(video_path, &wav_path)
        .map_err(|e| AudioError::ExtractionFailed(e.to_string()))?;

    // Read WAV file
    let wav_data = std::fs::read(&wav_path)
        .map_err(|e| AudioError::Io(e.to_string()))?;

    // Parse WAV header
    let (sample_rate, samples) = parse_wav(&wav_data)?;

    if samples.is_empty() {
        return Ok(AudioAnalysis {
            bpm: None,
            has_voiceover: false,
            has_bgm: false,
            bgm_genre: vec![],
            voiceover_volume_db: None,
            has_ducking: false,
            energy_level: 0.0,
        });
    }

    let energy = compute_rms_energy(&samples);

    // Detect BPM using autocorrelation
    let bpm = detect_bpm(&samples, sample_rate);

    // Detect voiceover vs BGM presence
    let (has_voiceover, has_bgm, voiceover_vol, has_ducking) =
        detect_audio_content(&samples, sample_rate);

    // Simple genre classification based on BPM and energy
    let genre = classify_genre(bpm, energy);

    Ok(AudioAnalysis {
        bpm,
        has_voiceover,
        has_bgm,
        bgm_genre: genre,
        voiceover_volume_db: voiceover_vol,
        has_ducking,
        energy_level: energy,
    })
}

/// Parse a minimal WAV file (PCM 16-bit mono).
fn parse_wav(data: &[u8]) -> Result<(u32, Vec<f64>), AudioError> {
    if data.len() < 44 {
        return Err(AudioError::ParseError("WAV file too short".into()));
    }

    // Verify RIFF header
    if &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return Err(AudioError::ParseError("Not a valid WAV file".into()));
    }

    // Parse format chunk
    let sample_rate = u32::from_le_bytes([data[24], data[25], data[26], data[27]]);
    let channels = u16::from_le_bytes([data[22], data[23]]);
    let bits_per_sample = u16::from_le_bytes([data[34], data[35]]);

    if channels != 1 || bits_per_sample != 16 {
        return Err(AudioError::ParseError(format!(
            "Expected mono 16-bit WAV, got {} ch {} bits",
            channels, bits_per_sample
        )));
    }

    // Find data chunk (may not be at offset 44)
    let data_offset = find_data_chunk(data)?;
    let data_size = u32::from_le_bytes([
        data[data_offset - 4],
        data[data_offset - 3],
        data[data_offset - 2],
        data[data_offset - 1],
    ]) as usize;

    // Convert 16-bit PCM samples to f64 in [-1, 1]
    let sample_count = (data_size / 2).min((data.len() - data_offset) / 2);
    let samples: Vec<f64> = data[data_offset..data_offset + sample_count * 2]
        .chunks_exact(2)
        .map(|chunk| {
            let val = i16::from_le_bytes([chunk[0], chunk[1]]);
            val as f64 / 32768.0
        })
        .collect();

    Ok((sample_rate, samples))
}

/// Find the "data" chunk in a WAV file.
fn find_data_chunk(data: &[u8]) -> Result<usize, AudioError> {
    let mut offset = 12;
    while offset + 8 <= data.len() {
        let chunk_id = &data[offset..offset + 4];
        let chunk_size = u32::from_le_bytes([
            data[offset + 4],
            data[offset + 5],
            data[offset + 6],
            data[offset + 7],
        ]) as usize;

        if chunk_id == b"data" {
            return Ok(offset + 8);
        }

        offset += 8 + chunk_size;
    }

    Err(AudioError::ParseError("WAV data chunk not found".into()))
}

/// Detect BPM using autocorrelation.
fn detect_bpm(samples: &[f64], sample_rate: u32) -> Option<f64> {
    if samples.len() < sample_rate as usize * 2 {
        // Need at least 2 seconds of audio
        return None;
    }

    // Compute onset strength envelope (simplified: energy in 10ms windows)
    let window_size = (sample_rate as f64 * 0.01) as usize; // 10ms
    let hop = window_size / 2;
    let num_windows = (samples.len() - window_size) / hop;

    let mut envelope: Vec<f64> = Vec::with_capacity(num_windows);
    for i in 0..num_windows {
        let start = i * hop;
        let end = start + window_size;
        let energy: f64 = samples[start..end].iter().map(|s| s * s).sum();
        envelope.push(energy.sqrt());
    }

    // Take derivative of envelope (onset detection)
    let mut onsets: Vec<f64> = Vec::with_capacity(envelope.len() - 1);
    for i in 1..envelope.len() {
        let diff = envelope[i] - envelope[i - 1];
        onsets.push(diff.max(0.0)); // Only positive onsets
    }

    // Autocorrelation for BPM detection
    let min_lag = (60.0 / 200.0 * (sample_rate as f64 / hop as f64)) as usize; // 200 BPM
    let max_lag = (60.0 / 50.0 * (sample_rate as f64 / hop as f64)) as usize;  // 50 BPM
    let max_lag = max_lag.min(onsets.len() / 2);

    if min_lag >= max_lag || max_lag == 0 {
        return None;
    }

    let mut best_lag = min_lag;
    let mut best_corr = 0.0f64;

    for lag in min_lag..max_lag {
        let mut corr = 0.0f64;
        let n = onsets.len() - lag;
        for i in 0..n {
            corr += onsets[i] * onsets[i + lag];
        }
        corr /= n as f64;

        if corr > best_corr {
            best_corr = corr;
            best_lag = lag;
        }
    }

    let bpm = 60.0 / (best_lag as f64 * hop as f64 / sample_rate as f64);
    Some(bpm.clamp(40.0, 220.0))
}

/// Detect whether the audio contains voiceover, BGM, or both.
///
/// Voiceover has distinct spectral characteristics (formants, pitch range)
/// compared to music. Simplified approach: analyze energy variation.
fn detect_audio_content(
    samples: &[f64],
    sample_rate: u32,
) -> (bool, bool, Option<f64>, bool) {
    let window_10ms = (sample_rate as f64 * 0.01) as usize;
    let n_windows = samples.len() / window_10ms;

    if n_windows < 100 {
        return (false, false, None, false);
    }

    // Compute short-term energy per window
    let mut energies: Vec<f64> = Vec::with_capacity(n_windows);
    for i in 0..n_windows {
        let start = i * window_10ms;
        let end = (start + window_10ms).min(samples.len());
        let e: f64 = samples[start..end].iter().map(|s| s * s).sum::<f64>() / (end - start) as f64;
        energies.push(e.sqrt());
    }

    if energies.is_empty() {
        return (false, false, None, false);
    }

    let mean_energy = energies.iter().sum::<f64>() / energies.len() as f64;
    let max_energy = energies.iter().cloned().fold(0.0f64, f64::max);

    // Voiceover: energy is concentrated in bursts with silence gaps
    // BGM: energy is more continuous
    let high_energy_ratio = energies.iter()
        .filter(|&&e| e > mean_energy * 1.5)
        .count() as f64 / energies.len() as f64;

    let has_voiceover = high_energy_ratio > 0.05 && high_energy_ratio < 0.40;
    let has_bgm = mean_energy > 0.001 && (high_energy_ratio > 0.40 || mean_energy > 0.005);

    // Detect ducking: BGM energy dips when voiceover is active
    let mut has_ducking = false;
    if has_voiceover && has_bgm {
        let mut dip_count = 0u32;
        for i in 1..energies.len() - 1 {
            if energies[i] < energies[i - 1] * 0.7 && energies[i] < energies[i + 1] * 0.7 {
                dip_count += 1;
            }
        }
        has_ducking = dip_count > n_windows as u32 / 20;
    }

    // Voiceover to BGM volume ratio (simplified)
    let voiceover_vol = if has_voiceover && has_bgm {
        let peak = energies.iter().cloned().fold(0.0f64, f64::max);
        let avg = mean_energy;
        Some(20.0 * (peak / avg.max(1e-10)).log10())
    } else {
        None
    };

    (has_voiceover, has_bgm, voiceover_vol, has_ducking)
}

/// Classify music genre from BPM and energy.
fn classify_genre(bpm: Option<f64>, energy: f64) -> Vec<String> {
    let mut genres = Vec::new();

    let bpm = bpm.unwrap_or(100.0);

    if bpm < 60.0 {
        genres.push("ambient".into());
    }
    if bpm >= 60.0 && bpm < 90.0 {
        genres.push("lofi".into());
        genres.push("jazz_hop".into());
    }
    if bpm >= 90.0 && bpm < 120.0 {
        genres.push("indie_pop".into());
        genres.push("acoustic".into());
    }
    if bpm >= 120.0 && bpm < 140.0 {
        genres.push("pop".into());
        genres.push("electronic".into());
    }
    if bpm >= 140.0 {
        genres.push("rock".into());
        genres.push("synthwave".into());
    }

    if energy > 0.3 {
        genres.push("high_energy".into());
    } else if energy < 0.05 {
        genres.push("minimal".into());
    }

    genres
}

/// Compute RMS energy of audio samples.
fn compute_rms_energy(samples: &[f64]) -> f64 {
    if samples.is_empty() { return 0.0; }
    let sum_sq: f64 = samples.iter().map(|s| s * s).sum();
    (sum_sq / samples.len() as f64).sqrt()
}

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("Audio extraction failed: {0}")]
    ExtractionFailed(String),

    #[error("I/O error: {0}")]
    Io(String),

    #[error("WAV parse error: {0}")]
    ParseError(String),
}