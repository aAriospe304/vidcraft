# Changelog

All notable changes to this project are documented here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) · SemVer.

## [0.3.1] – 2026-12-29

### Cloud speech: 天翼 AI (TeleAI / 星辰语音)

* `ai.asr.provider = "teleai"` — native `POST /aipaas/voice/v1/asr/short`: audio is
  normalised to 16 kHz mono, base64'd, and the sentence timestamps become SRT cues.
  Returns **simplified** Chinese with punctuation (whisper tends to hand back
  traditional), which is usually what a Chinese creator wants.
* `ai.tts.provider = "teleai"` — one-shot WebSocket (`xingTtsStreaming`), PCM frames
  reassembled into a WAV; async task API kept as a fallback.
* `ai.tts.app_id` / `ai.asr.app_id` — sent as `X-APP-ID`, as the platform requires.
* Config values accept `env:NAME` / `$NAME`, so keys never live in the file:
  `api_key = "env:TELEAI_API_KEY"`.
* `generate --asr-api` forces the cloud endpoint for `--transcribe`.

### Beat sync

* A cue longer than the beat-aligned shot cap is now **split at beats** (subtitle
  stays on screen) instead of producing one long shot: a 6 s narration line used to
  become a single 6 s shot and lost the beat entirely.
* Video length follows the narration (`ffprobe` of the voiceover), not a padded
  `--duration`, and long-cue splits are counted in the "on beat" tally.

## [0.3.0] – 2026-12-29

Everything that was still marked "not implemented" is now either implemented or
honestly bounded with a working fallback.

### Added
- **Offline speech recognition** — `vidcraft transcribe` (and `generate --transcribe`) now runs
  FFmpeg's built-in `whisper` filter against a local `ggml-*.bin` model first: no key, no network.
  Model discovery order: `VIDCRAFT_WHISPER_MODEL` → `~/.vidcraft/models` → `D:/Tools/models/whisper`
  → `./models` (largest model wins). Overlapping whisper segments are clamped and known
  hallucination lines ("字幕…", "thanks for watching") are dropped. `--api` still forces the
  Whisper-compatible HTTP path.
- **Text → narrated video** — `vidcraft say "文案"` speaks with TTS (Edge over WebSocket, or the
  offline Windows SAPI voice as fallback) and `generate --tts "文案"` turns a script into a narrated,
  subtitled, beat-synced video with no microphone: TTS → SRT (local whisper) → cue-driven cuts → burn.
- **Subtitle track** — `EditPlan.subtitles` keeps every cue even when several fall inside one shot;
  cue starts become cut points (N cues → N shots), snapped to the nearest beat when music is present.
- **3D LUT** — `vidcraft lut -s style.style -o style.cube [--size 33]` bakes the style's grade into a
  `.cube`; `generate --lut file.cube` applies it instead of the measured grade (lut3d).
- **Hardware encode** — `generate --gpu` uses NVENC (h264/hevc/av1) with `-preset p5 -rc vbr`.
- **Transitions** — `generate --transition <name>` accepts any FFmpeg `xfade` pattern
  (wipeleft, circleopen, pixelize, radial, smoothup…), overriding the style-driven dissolve ratio.
- **Real camera-motion analysis** — block matching between sampled frames replaces the guessed
  distribution: static / pan / handheld shares plus jitter, written into `camera.movement_distribution`
  with confidence 0.80.
- **Overlay-text region detection** — temporal clustering of horizontal edge bands finds subtitles and
  titles (position + height + presence) and fills `typography` (position, density, font size range).
  Region detection, not OCR: enough to reproduce the look, documented as such.
- **Stereo source separation** — `vidcraft separate mix.mp3` writes `<name>.vocals.wav` (centre) and
  `<name>.instrumental.wav` (side), the karaoke method: good for ducking and rough beds, explicitly
  not a neural separator.
- **Market server: auth + counters** — `vidcraft market serve --token …` requires a bearer token for
  uploads (401 otherwise), downloads increment per-style counters persisted in `stats.json`, and the
  listings report real numbers instead of the old placeholder `1`.

### Fixed
- Edge TTS was 404 (Microsoft retired the HTTP endpoint) — reimplemented over `wss://` with the
  `Sec-MS-GEC` token, browser handshake headers, and a SAPI fallback so narration never dies offline.
- `TtsProvider::default()` disagreed with the serde default and reported "tts not configured".
- `vidcraft transcribe` panicked (nested tokio runtime) — the helper is async now.
- Subtitle-driven plans collapsed to 2 shots (VAD merging + min-shot pruning) — cue boundaries are used
  directly, with a 0.2 s stub guard and a trailing-sliver merge.
- `cutlist` ignored `--captions-file`; report lines could claim more "on beat" cuts than boundaries.

## [0.2.0] – 2026-12-28

### Added
- **Subtitle pipeline** — `--captions-file subs.srt` uses the cue times as cut boundaries (snapped to
  the beat grid when music is present) and burns the text as bottom-anchored subtitles; `--transcribe`
  runs a Whisper-compatible `/audio/transcriptions` call to *create* that `.srt` first; standalone
  `vidcraft transcribe take.wav -o take.srt --lang zh` for the same job without rendering.
  New `vidcraft-beat::srt` module parses/writes SubRip (`HH:MM:SS,mmm` and `.mmm`, multi-line cues,
  optional index) with round-trip tests.
- **Self-hosted style market** — `vidcraft market serve --dir market-styles --port 7766` implements
  `GET /api/v1/styles`, `GET /api/v1/styles/{id}`, `POST /api/v1/styles` plus a read-only landing page,
  so the existing `market search|download|upload` client finally has a server to talk to.
  `market --server <url>` selects the endpoint. Docs: `docs/market.md`.
- Subtitle rendering in the animation layer (`ElementType::Subtitle`, bottom anchor, black box) and
  per-cue `duration_sec` on `AnimationCue`, so a subtitle holds exactly its phrase window.

### Fixed
- Presets shipped placeholder copy ("标题" / "日期" / "地点" / "剪辑") that rendered as literal text —
  now substituted with the video's subject / today's date, duplicates dropped.
- All preset text elements stacked at the same y (they overlapped); they are now staggered into a
  readable caption block, and emoji the bundled font cannot draw are stripped instead of showing as □.
- `market` / AI clients routed `127.0.0.1` through the Windows system proxy and got 502s — loopback
  base URLs now bypass the proxy automatically.
- `AnimationCue` gained `duration_sec`, so cue windows are explicit rather than hard-coded 2.5 s.

## [Unreleased]

## [0.1.0] – 2026-12-28

First public release.

### Added
- **Beat sync + voiceover editing (卡点)** — new `vidcraft-beat` crate: offline tempo/beat-grid
  detection, voice-activity phrase detection, and a tunable edit planner (`Beats` / `Voice` /
  `Hybrid`). Cuts land on beats, captions follow spoken phrases, animation cues snap to the grid,
  and the music is side-chain ducked under the creator's voiceover.
  CLI: `vidcraft beats`, `vidcraft cutlist`, `generate --bgm --voiceover --beats-per-cut --snap --line --cut-list`.
  Style: optional `rhythm.beat_sync` block. Web UI + `POST /api/generate` accept the same fields and
  return the plan. Docs: `docs/beat-sync.md`.
- `.style` style profile (12 dimensions, 5–50 KB JSON) with schema docs.
- Style extraction: cut detection (HSV histogram), color analysis (k-means + temperature),
  composition, audio (BPM autocorrelation, voiceover/BGM heuristics), optional LLM fusion.
- 64 blogger types in 9 categories, each with a default preset (`styles/`).
- 29 animation preset packs mapped to all 64 blogger types; 9 easing functions.
- Generation pipeline: storyboard (LLM or offline fallback) → materials → animation timeline
  → grade/trim/transition/overlay → export, with a similarity-based review loop (≤3 rounds).
- Mass production: template extraction, keyword→animation triggers, batch fill.
- Style mixing (`vidcraft mix`), 6 export targets (Douyin/Bilibili/Xiaohongshu/WeChat/YouTube/Instagram).
- AI gateway: OpenAI-compatible chat, Anthropic, DeepSeek, Edge TTS, image generation.
- WASM plugin system with wasmtime sandbox (fuel metering, 64 MB memory cap, zero imports).
- Local Web UI (`vidcraft serve`) with zh/en toggle; Tauri v2 desktop app in `desktop/`.
- CLI: `extract`, `generate`, `batch`, `presets`, `mix`, `serve`, `market`, `plugin`.

### Fixed
- Material curator round-robin (every shot previously got the first material).
- Animation cue timestamps are now offset by cumulative shot duration.
- Clips are normalized and trimmed/looped to storyboard shot durations.
- Crossfade transitions keep audio in sync (`acrossfade`, video = audio length).
- drawtext on Windows without fontconfig (auto font detection).
- Blogger type count inconsistency (54 → 64) across code, docs and tests.

### Security
- Plugins cannot access the filesystem or network (no imports provided).

### Demo
- `docs/demo.gif` in the README is a real run: reference clip → `.style` → generated clip.
  Reproduction steps and the exact prompts live in `tests/fixtures/demo/README.md`.

### CI / release notes
- `vidcraft-windows-x64.zip` and `vidcraft-linux-x64.tar.gz` are attached to the release,
  together with the demo video and the `demo.style` used in the README.
- macOS binaries are **not** published for this release: the arm64 `macos-14` build failed
  and the runner pool on this account is unreliable. `cargo build` is expected to work on
  macOS — if it does not, please open an issue.
- CI covers `ubuntu-latest` + `windows-latest` on every push; macOS moved to a separate
  weekly workflow (`.github/workflows/macos.yml`) so a scarce macOS runner can no longer
  hold the main CI run open.
