//! Offline speech recognition through FFmpeg's built-in `whisper` filter.
//!
//! FFmpeg 8+ links whisper.cpp and can transcribe straight in the filter graph,
//! so subtitles work with **no API key and no network** — only a `ggml-*.bin`
//! model file. When no model is present the API path (Whisper-compatible
//! endpoint) is still available; this module is the offline half.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A local whisper.cpp model wired into FFmpeg.
#[derive(Debug, Clone)]
pub struct LocalAsr {
    /// Path to the `ggml-*.bin` model.
    pub model: PathBuf,
    /// Spoken language (`auto` detects).
    pub language: String,
    /// Use the GPU backend of whisper.cpp (faster, needs a CUDA build).
    pub use_gpu: bool,
}

/// Errors from the local ASR path.
#[derive(Debug, thiserror::Error)]
pub enum AsrError {
    /// No `ggml-*.bin` model could be found.
    #[error("no whisper model found — set VIDCRAFT_WHISPER_MODEL or put ggml-*.bin under {0}")]
    NoModel(String),
    /// FFmpeg failed (missing filter, bad model, ...).
    #[error("ffmpeg whisper: {0}")]
    Ffmpeg(String),
    /// The subtitle file was not produced.
    #[error("no transcript written to {0}")]
    NoOutput(String),
    /// I/O problem.
    #[error("io: {0}")]
    Io(String),
}

fn candidate_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(p) = std::env::var("VIDCRAFT_WHISPER_MODEL") {
        dirs.push(PathBuf::from(p));
    }
    if let Some(home) = dirs_directory() {
        dirs.push(home.join(".vidcraft").join("models"));
    }
    // Windows default used by this project's tooling
    dirs.push(PathBuf::from("D:/Tools/models/whisper"));
    dirs.push(PathBuf::from("models"));
    dirs
}

fn dirs_directory() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// Find a usable model: an explicit file, or the first `ggml-*.bin` in the
/// well-known directories (preferring the larger/more accurate models).
pub fn discover_model() -> Option<PathBuf> {
    for dir in candidate_dirs() {
        if dir.is_file()
            && dir
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("bin"))
        {
            return Some(dir);
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut found: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("bin"))
                    && p.file_name()
                        .map(|n| n.to_string_lossy().starts_with("ggml"))
                        .unwrap_or(false)
            })
            .collect();
        if !found.is_empty() {
            // base > small > tiny: prefer the biggest file present
            found.sort_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0));
            return found.pop();
        }
    }
    None
}

impl LocalAsr {
    /// Build a runner from a discovered model.
    pub fn discover(language: &str) -> Result<Self, AsrError> {
        let model = discover_model().ok_or_else(|| {
            AsrError::NoModel(
                "D:/Tools/models/whisper (or ~/.vidcraft/models); download ggml-base.bin from \
                 https://hf-mirror.com/ggerganov/whisper.cpp"
                    .into(),
            )
        })?;
        Ok(Self {
            model,
            language: language.to_string(),
            use_gpu: true,
        })
    }

    /// Transcribe `audio` into a SubRip file at `out_srt`.
    pub fn transcribe_to_srt(&self, audio: &Path, out_srt: &Path) -> Result<(), AsrError> {
        if !self.model.exists() {
            return Err(AsrError::NoModel(self.model.display().to_string()));
        }
        if let Some(parent) = out_srt.parent() {
            std::fs::create_dir_all(parent).map_err(|e| AsrError::Io(e.to_string()))?;
        }
        let _ = std::fs::remove_file(out_srt);

        let filter = format!(
            "whisper=model={}:language={}:format=srt:destination={}:use_gpu={}:queue=3",
            escape_filter_path(&self.model),
            self.language,
            escape_filter_path(out_srt),
            if self.use_gpu { "true" } else { "false" }
        );

        let out = Command::new("ffmpeg")
            .arg("-y")
            .arg("-v")
            .arg("error")
            .arg("-i")
            .arg(audio)
            .arg("-vn")
            .arg("-af")
            .arg(&filter)
            .arg("-f")
            .arg("null")
            .arg("-")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| AsrError::Ffmpeg(format!("spawn ffmpeg: {e}")))?;

        if !out.status.success() {
            return Err(AsrError::Ffmpeg(
                String::from_utf8_lossy(&out.stderr).trim().to_string(),
            ));
        }
        if !out_srt.exists() || std::fs::metadata(out_srt).map(|m| m.len()).unwrap_or(0) == 0 {
            return Err(AsrError::NoOutput(out_srt.display().to_string()));
        }

        // FFmpeg writes 0-based cue indices and its own rounding; re-normalise
        // through our own writer so downstream parsers (and humans) see a clean SRT.
        if let Ok(raw) = std::fs::read_to_string(out_srt) {
            let cues = sanitize_cues(crate::srt::parse_srt(&raw));
            if !cues.is_empty() {
                let _ = std::fs::write(out_srt, crate::srt::to_srt(&cues));
            }
        }
        Ok(())
    }
}

/// Whisper's classic artefacts on silence: credit lines, "thanks for watching",
/// subtitle-crew tags. They are always wrong in a generated video.
fn is_hallucination(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return true;
    }
    let lower = t.to_lowercase();
    const PATTERNS: [&str; 10] = [
        "字幕",
        "subtitles by",
        "字幕by",
        "amara.org",
        "thanks for watching",
        "请不吝点赞",
        "感谢观看",
        "订阅",
        "明镜与点点",
        "中文字幕",
    ];
    PATTERNS.iter().any(|p| lower.contains(p))
        || (t.starts_with('(') && t.ends_with(')') && t.chars().count() < 24)
}

/// Whisper emits overlapping segments (a queue of 3 windows). Overlaps collapse
/// the phrase list later, so clamp them here: each cue starts after the previous
/// cue ended, and a cue never runs into the next one.
pub fn sanitize_cues(mut cues: Vec<crate::srt::SubtitleCue>) -> Vec<crate::srt::SubtitleCue> {
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    let starts: Vec<f64> = cues.iter().map(|c| c.start).collect();
    let mut out: Vec<crate::srt::SubtitleCue> = Vec::with_capacity(cues.len());
    for (i, cue) in cues.into_iter().enumerate() {
        let start = match out.last() {
            Some(prev) => cue.start.max(prev.end + 0.01),
            None => cue.start,
        };
        let mut end = cue.end.max(start + 0.30);
        // clip against the next cue so windows never overlap
        if let Some(next_start) = starts.get(i + 1).copied() {
            end = end.min(next_start.max(start + 0.20));
        }
        if end <= start || is_hallucination(&cue.text) {
            continue;
        }
        out.push(crate::srt::SubtitleCue {
            start,
            end,
            text: cue.text,
        });
    }
    out
}

/// Filter option values need `\`, `:` and `,` escaped.
fn escape_filter_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .replace(':', "\\\\:")
        .replace(',', "\\,")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_colons_and_commas() {
        let escaped = escape_filter_path(Path::new("C:\\models\\ggml-base.bin"));
        assert_eq!(escaped, "C\\\\:/models/ggml-base.bin");
    }

    #[test]
    fn hallucinated_credits_are_dropped() {
        let cues = vec![
            crate::srt::SubtitleCue {
                start: 0.0,
                end: 1.0,
                text: "真台词".into(),
            },
            crate::srt::SubtitleCue {
                start: 1.0,
                end: 2.0,
                text: "(字幕:J Chong)".into(),
            },
            crate::srt::SubtitleCue {
                start: 2.0,
                end: 3.0,
                text: "Thanks for watching!".into(),
            },
        ];
        let fixed = sanitize_cues(cues);
        assert_eq!(fixed.len(), 1);
        assert_eq!(fixed[0].text, "真台词");
    }

    #[test]
    fn sanitize_removes_overlaps() {
        let cues = vec![
            crate::srt::SubtitleCue {
                start: 0.0,
                end: 2.24,
                text: "a".into(),
            },
            crate::srt::SubtitleCue {
                start: 2.97,
                end: 6.17,
                text: "b".into(),
            },
            crate::srt::SubtitleCue {
                start: 5.94,
                end: 6.98,
                text: "c".into(),
            },
        ];
        let fixed = sanitize_cues(cues);
        assert_eq!(fixed.len(), 3);
        for w in fixed.windows(2) {
            assert!(w[0].end <= w[1].start, "{:?}", fixed);
        }
    }

    #[test]
    fn discovery_reports_a_directory_when_missing() {
        // Does not assert success (a model may not be installed) — only that the
        // error names a place to put one.
        match LocalAsr::discover("zh") {
            Ok(asr) => assert!(asr.model.exists()),
            Err(e) => {
                let msg = e.to_string();
                assert!(msg.contains("ggml"), "{msg}");
            }
        }
    }
}
