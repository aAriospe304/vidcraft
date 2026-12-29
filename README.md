# VidCraft

<p align="center">
  <img src="docs/logo.svg" alt="VidCraft" width="120"/>
</p>

<h3 align="center">Extract a video's style DNA. Generate new videos in that style — from one sentence.</h3>

<p align="center">
  <b>English</b> · <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <a href="https://github.com/aAriospe304/vidcraft/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/aAriospe304/vidcraft/actions/workflows/ci.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-Apache--2.0-blue.svg"></a>
  <a href="https://github.com/aAriospe304/vidcraft/releases"><img alt="Release" src="https://img.shields.io/github/v/release/aAriospe304/vidcraft?color=6c4cff"></a>
  <a href="https://github.com/aAriospe304/vidcraft/stargazers"><img alt="Stars" src="https://img.shields.io/github/stars/aAriospe304/vidcraft?style=social"></a>
  <img alt="Rust" src="https://img.shields.io/badge/rust-1.88%2B-orange">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey">
</p>

<p align="center">
  <img src="docs/demo.gif" alt="VidCraft demo: reference video → .style → generated video in the same style" width="400"/>
</p>

<p align="center">
  <sub>Real run: reference clip → extracted <code>.style</code> (6.8 s, offline) → your flat/cool footage out of the tool,
  regraded and captioned in the reference's style (<b>98.4%</b> style similarity, 1 review round).
  <a href="tests/fixtures/demo/README.md">how this demo was generated</a> ·
  <a href="https://github.com/aAriospe304/vidcraft/releases/download/v0.1.0/demo-vidcraft-1080x1920.mp4">12 s demo video (mp4)</a></sub>
</p>

<p align="center">
  <img src="docs/demo-beat.gif" alt="VidCraft beat sync demo: cuts land on the music's beat grid" width="300"/>
</p>

<p align="center">
  <sub>Beat sync (卡点): 120 BPM detected from the music, cuts every 2 beats — <b>5/5 cut points on the beat</b>,
  the cyan bar flashes on each beat. <a href="docs/beat-sync.md">how it works</a></sub>
</p>

**VidCraft** is an open-source, offline-first video style engine written in Rust.
Feed it any reference video and it extracts a portable `.style` file (a 5–50 KB JSON
style profile: rhythm, color, camera, transitions, typography, audio, composition,
template structure, blogger type, mood, branding, platform). Then give it one sentence
and it plans a storyboard, curates materials, builds an animation timeline, grades,
composites and exports a new video in the same style.

- 📝 **Subtitles that follow the voice** — burn a `.srt` you already have (fully offline: its cue
  times become the cut points, snapped to the beat when music is present), or let `--transcribe`
  run Whisper-compatible speech recognition first and write the `.srt` for you.
- ☁️ **Chinese cloud speech** — 天翼 AI (TeleAI / 星辰语音) as a first-class provider for both
  directions: `ai.asr.provider = "teleai"` turns audio into **simplified** Chinese subtitles with
  sentence timestamps, `ai.tts.provider = "teleai"` synthesises the voiceover over a WebSocket.
  Works with the local/offline paths below; keys can be referenced as `env:NAME`.
- 🎙 **Narration + subtitles with no microphone and no key** — `vidcraft say "script"` speaks a
  voiceover (Edge TTS over WebSocket, offline Windows SAPI as fallback), and `transcribe` reads it back
  with a **local whisper model through FFmpeg** (no network, no API key) to produce `.srt` subtitles.
  One command turns text into a narrated, subtitled, beat-synced video: `generate --tts "…" --transcribe`.
- 🧪 **Measured, not guessed** — camera motion comes from block matching between sampled frames
  (static / pan / handheld shares), overlay text from temporal edge-band clustering (position, height,
  presence). Optional LLM enrichment still layers on top.
- 🎨 **Grade portability** — `vidcraft lut` bakes a style's colour grade into a standard `.cube`
  3D LUT for Resolve/Premiere/OBS; `generate --lut` applies it. `--gpu` encodes with NVENC,
  `--transition` picks any FFmpeg xfade pattern.
- 🔊 **Rough source separation** — `vidcraft separate mix.mp3` writes centre (vocals) and side
  (instrumental) stems for ducking or a quick karaoke bed (explicitly not a neural separator).
- 🥁 **Beat sync + your own voiceover** (卡点) — feed footage, your recorded voiceover and a music
  track: VidCraft detects the tempo/beat grid, cuts the picture **on the beat**, snaps caption
  windows to your spoken phrases, ducks the music under the voice and pulses animations on
  downbeats. Tune it with `--beats-per-cut` / `--snap` / `--duration`, or preview the cut plan
  with `vidcraft cutlist` before rendering. See [`docs/beat-sync.md`](docs/beat-sync.md).
- 🎬 **Style extraction** — FFmpeg + Rust CV/DSP analysis (cuts, color, composition, BPM, voiceover/BGM). Optional LLM enrichment for mood & blogger type.
- ✍️ **One-sentence generation** — LLM storyboard planning with an offline template fallback, so it still runs without any API key.
- 🧬 **64 blogger types** — 9 categories (daily vlog → news flash), each with a default style preset and an animation pack. All 64 presets ship in [`styles/`](styles).
- 🎞 **29 animation preset packs** — text, data widgets, stickers, progress bars, transitions, with keyframe easing (bounce/elastic/spring/cubic-bezier).
- 🏭 **Mass production** — extract a template structure from a video, fill it from a text list, batch-render.
- 🧩 **Style mixing** — combine the color of one `.style` with the rhythm of another.
- 🏪 **Style market** — `vidcraft market serve` turns a folder of `.style` files into a searchable
  market (`/api/v1/styles`), and `vidcraft market search|download|upload --server …` is the client.
  No external service, no account. See [`docs/market.md`](docs/market.md).
- 🔌 **WASM plugins** — custom analyzers/animation/transitions/exporters running in a wasmtime sandbox (fuel-metered, 64 MB memory cap, zero imports).
- 🖥 **Web UI + desktop** — `vidcraft serve` gives a local browser UI; `desktop/` wraps the same UI in a Tauri v2 native window.
- 📤 **6 export targets** — Douyin, Bilibili, Xiaohongshu, WeChat Video, YouTube, Instagram (resolution/codec/bitrate presets).

---

## Quick start

**Prebuilt binaries:** [Releases](https://github.com/aAriospe304/vidcraft/releases) (Windows x64, Linux x64; macOS builds from source).

**Requirements:** Rust 1.88+, FFmpeg 6+ (`ffmpeg`/`ffprobe` on `PATH`).

```bash
git clone https://github.com/aAriospe304/vidcraft.git
cd vidcraft
cargo build --release

# 1. Extract a style from any reference video
./target/release/vidcraft extract reference.mp4 -o my_style.style

# 2. Generate a new video — one sentence + your footage
./target/release/vidcraft generate "A rainy night walk in Chengdu" \
    -s my_style.style -o out.mp4 \
    --materials clip1.mp4 clip2.mp4 --platform douyin --duration 15

# 3. Mass-produce from a template style
./target/release/vidcraft batch -s template.style -t texts.txt -o batch_out/

# 4. Browse the 64 built-in presets / mix two styles
./target/release/vidcraft presets --out styles/
./target/release/vidcraft mix base.style donor.style --fields color,transitions -o mixed.style

# 5. Local Web UI (opens http://127.0.0.1:7765)
./target/release/vidcraft serve

# 6. WASM plugin (sandboxed)
./target/release/vidcraft plugin install plugins/example-text-suffix/text-suffix.wat
./target/release/vidcraft plugin run text-suffix '{"hello":1}'   # → {"hello":1} [wasm]
```

<p align="center">
  <img src="docs/terminal.png" alt="vidcraft CLI" width="760"/>
</p>

### Desktop app (Tauri v2)

```bash
cd desktop/src-tauri
cargo run --release     # native window, local server starts automatically on :7765
```

### Web UI

<p align="center">
  <img src="docs/webui.png" alt="VidCraft Web UI" width="720"/>
</p>

`vidcraft serve` starts a local-only server (127.0.0.1) — extract a style, generate a video,
browse the 64 built-in presets from the browser. Same UI inside the Tauri desktop app.

### AI keys (optional)

Everything video-related is local. LLM storyboard planning / LLM style enrichment needs a key:

```bash
mkdir -p ~/.vidcraft
cp config.example.toml ~/.vidcraft/config.toml   # fill in OpenAI / Claude / DeepSeek / image keys
```

See [CONFIG.md](CONFIG.md). **No API keys are bundled, and no keys are required to run the offline pipeline.**

---

## How it works

<p align="center">
  <img src="docs/demo.png" alt="VidCraft pipeline diagram" width="760"/>
</p>

```mermaid
flowchart LR
    V[Reference video] --> S[Style extraction<br/>cuts · color · composition · audio]
    S --> P[.style profile]
    T[One sentence] --> SB[Storyboard planner<br/>LLM or offline fallback]
    SB --> M[Material curator<br/>user clips / AI images / placeholders]
    P --> A[Animation timeline<br/>presets + easing]
    M --> C[Composer<br/>grade · trim · transitions · overlay]
    A --> C
    C --> R[Quality review<br/>style similarity, ≤3 rework rounds]
    R --> O[Export<br/>Douyin / Bilibili / YouTube ...]
```

Crates: `core` (types, 64 blogger types, config) · `style` (extraction) · `content`
(storyboard, materials) · `animation` (timeline, easing, presets) · `composer`
(grade/trim/xfade/overlay/export) · `template` (mass production) · `market`
(client) · `plugins` (wasmtime sandbox) · `ai-gateway` (OpenAI/Claude/DeepSeek/Edge
TTS) · `pipeline` (orchestrator) · `cli` (CLI + web server).

### The `.style` file

A small, portable, human-readable JSON profile — share it, version it, diff it, ship it
in a PR:

```json
{
  "style_name": "Immersive cooking · warm kitchen",
  "rhythm":       { "avg_shot_duration_sec": 3.5, "rhythm_pattern": "Narrative", "cut_frequency_per_min": 18.0 },
  "color":        { "temperature": "Warm", "temperature_value": 0.6, "saturation": 0.58, "contrast": 0.5 },
  "transitions":  { "distribution": { "cut": 0.7, "dissolve": 0.3 }, "average_duration_sec": 0.4 },
  "typography":   { "style_category": "Minimal", "entrance_animation": "slide" },
  "audio":        { "bgm": { "present": false }, "ambient_level": 1.0 },
  "template":     { "is_template_based": true, "confidence": 0.7 },
  "blogger_type": { "primary": "C1ImmersiveCooking", "confidence": 0.92 }
}
```

Full schema: [docs/style-spec.md](docs/style-spec.md).

---

## Offline vs online

| Capability | Offline | Needs API key |
|---|:--:|:--:|
| Video decode / encode / trim (FFmpeg) | ✅ | |
| Cut detection · color · composition · audio (BPM, voiceover, BGM) | ✅ | |
| Animation overlay · grading · transitions · export | ✅ | |
| Template extraction · batch fill · style mixing | ✅ | |
| Storyboard planning (template fallback vs LLM) | ✅ fallback | ✅ richer |
| Mood / blogger-type inference | | ✅ |
| AI image generation for missing shots | placeholder | ✅ |
| TTS (Edge TTS is free) | ✅ Edge TTS | ✅ others |
| Style marketplace (client ships; server TBD) | | 🚧 TBD |

---

## 64 blogger types

| Category | Types | Examples |
|---|---:|---|
| A · Daily life | 8 | daily vlog, solo living, commute, pet daily |
| B · Scenery & travel | 8 | drone landscape, city walk, island slow life |
| C · Life skills | 8 | immersive cooking, DIY, coffee/tea, fitness |
| D · Creative visual | 6 | timelapse, slow motion, miniatures, light art |
| E · Zero-expression | 5 | white noise, POV commute, cloud study |
| F · Niche vertical | 8 | vintage restoration, construction, farm work |
| G · Emerging platform | 6 | stream highlights, game scenery, marble runs |
| H · Unthemed random | 4 | random fragments, long-term records |
| I · Mass-production templates | 11 | gossip, sports score, finance ticker, product review |

Each type has a default `.style` (see [`styles/`](styles)) and an animation pack
(`crates/vidcraft-animation/src/presets.rs`).

---

## WASM plugins

Plugins are plain core-wasm modules (no WASI, no imports) executed in a wasmtime
sandbox: 10M fuel per call, 64 MB memory cap, no filesystem or network access.

```
exports: memory · vidcraft_alloc(i32)->i32 · vidcraft_process(i32,i32)->i64
```

Install a `.wat` (compiled automatically) or `.wasm`, then run it:

```bash
vidcraft plugin install plugins/example-text-suffix/text-suffix.wat
vidcraft plugin run text-suffix '{"foo":1}'
```

See [docs/plugin-sdk.md](docs/plugin-sdk.md).

---

## Comparison

| | VidCraft | CapCut templates | Runway / Gen-3 | FFmpeg scripts |
|---|---|---|---|---|
| Learns style from **your** reference video | ✅ | ❌ fixed templates | ❌ prompt-only | ❌ |
| Portable, diffable style format | ✅ `.style` | ❌ | ❌ | ❌ |
| Fully offline pipeline | ✅ | partial | ❌ cloud | ✅ |
| One-sentence → edited video | ✅ | manual | ✅ (raw gen) | ❌ |
| Mass production from templates | ✅ | limited | ❌ | manual |
| Plugin sandbox | ✅ wasmtime | ❌ | ❌ | ❌ |
| Open source | ✅ Apache-2.0 | ❌ | ❌ | ✅ |

---

## Roadmap

- [x] Core types · 64 blogger types · `.style` schema
- [x] Style extraction (cuts, color, composition, audio) + optional LLM fusion
- [x] Generation: storyboard → materials → animation → compose → review loop
- [x] Mass production (template extraction + batch fill) · style market client · style mixing
- [x] wasmtime plugin sandbox
- [x] Web UI (`vidcraft serve`) · Tauri v2 desktop · zh/en UI
- [x] CI (Windows/macOS/Linux) · release binaries
- [ ] Deeper offline analysis: camera movement (optical flow), OCR typography, branding
- [ ] Hosted style market server (TBD) · mobile builds · full i18n

---

## Contributing

Issues and PRs are welcome — see [CONTRIBUTING.md](CONTRIBUTING.md) and
[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md). Good first issues are labelled
[`good first issue`](https://github.com/aAriospe304/vidcraft/labels/good%20first%20issue).
Security reports: see [SECURITY.md](SECURITY.md).

If VidCraft is useful to you, a ⭐ helps others find it.

---

## License

Apache License 2.0 © VidCraft Contributors. See [LICENSE](LICENSE).

<p align="center">
  <a href="https://star-history.com/#aAriospe304/vidcraft&Date">
    <img alt="Star history" src="https://api.star-history.com/svg?repos=aAriospe304/vidcraft&type=Date" width="600">
  </a>
</p>