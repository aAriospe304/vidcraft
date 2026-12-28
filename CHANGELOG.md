# Changelog

All notable changes to this project are documented here.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) · SemVer.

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
