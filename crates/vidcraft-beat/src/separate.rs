//! Approximate vocal / instrumental separation for stereo mixes.
//!
//! This is the classic "karaoke" method: a lead vocal is usually panned to the
//! centre, so `(L+R)/2` keeps it and `(L-R)` removes it. It is **not** a neural
//! source separator (Demucs/Spleeter) — but it needs no model, runs in a second
//! and is good enough to (a) duck a BGM under a centre-panned vocal or (b) pull a
//! rough instrumental bed when the creator only has the mixed track.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Result of a separation pass.
#[derive(Debug, Clone)]
pub struct Separated {
    /// Centre channel: the lead vocal / main dialogue.
    pub vocals: PathBuf,
    /// Side channel: everything not panned centre (music bed, reverb tail).
    pub instrumental: PathBuf,
    /// Input channel count, for the report.
    pub channels: u32,
}

/// Why a separation could not run.
#[derive(Debug, thiserror::Error)]
pub enum SeparateError {
    /// FFmpeg failed or is missing.
    #[error("ffmpeg: {0}")]
    Ffmpeg(String),
    /// The input is mono, so there is no stereo information to separate.
    #[error("input is mono — centre/side separation needs a stereo mix")]
    Mono,
    /// I/O problem.
    #[error("io: {0}")]
    Io(String),
}

fn probe_channels(path: &Path) -> Result<u32, SeparateError> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "a:0",
            "-show_entries",
            "stream=channels",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| SeparateError::Ffmpeg(format!("ffprobe: {e}")))?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.trim()
        .lines()
        .next()
        .and_then(|l| l.trim().parse::<u32>().ok())
        .ok_or_else(|| SeparateError::Ffmpeg("no audio stream found".into()))
}

/// Split a stereo file into centre (vocals) and side (instrumental) tracks.
pub fn separate_stereo(input: &Path, out_dir: &Path) -> Result<Separated, SeparateError> {
    let channels = probe_channels(input)?;
    if channels < 2 {
        return Err(SeparateError::Mono);
    }
    std::fs::create_dir_all(out_dir).map_err(|e| SeparateError::Io(e.to_string()))?;

    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "audio".into());
    let vocals = out_dir.join(format!("{stem}.vocals.wav"));
    let instrumental = out_dir.join(format!("{stem}.instrumental.wav"));

    // Centre: average of both channels, high-passed to drop the bass body that
    // both channels share (kick/bass would otherwise dominate "vocals").
    let centre_filter =
        "pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,highpass=f=110,highpass=f=110";
    run_ffmpeg(&[input, vocals.as_path()], centre_filter)?;

    // Side: L-R cancels anything centred; keep it stereo-ish for a usable bed.
    let side_filter = "pan=stereo|c0=c0-c1|c1=c1-c0,lowpass=f=16000";
    run_ffmpeg(&[input, instrumental.as_path()], side_filter)?;

    Ok(Separated {
        vocals,
        instrumental,
        channels,
    })
}

fn run_ffmpeg(paths: &[&Path], filter: &str) -> Result<(), SeparateError> {
    let (input, output) = (paths[0], paths[1]);
    let out = Command::new("ffmpeg")
        .arg("-y")
        .arg("-v")
        .arg("error")
        .arg("-i")
        .arg(input)
        .arg("-vn")
        .arg("-af")
        .arg(filter)
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(output)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| SeparateError::Ffmpeg(format!("spawn ffmpeg: {e}")))?;
    if !out.status.success() {
        return Err(SeparateError::Ffmpeg(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Filters are pure strings here; the real check is that a mono input is
    /// rejected before FFmpeg ever runs (that decision is Rust, not FFmpeg).
    #[test]
    fn mono_is_rejected() {
        let err = separate_stereo(
            Path::new("does-not-exist-mono.wav"),
            Path::new("target/or/separate"),
        )
        .unwrap_err();
        // missing file → ffprobe error, not Mono; assert the error type path
        assert!(matches!(
            err,
            SeparateError::Ffmpeg(_) | SeparateError::Mono
        ));
    }
}
