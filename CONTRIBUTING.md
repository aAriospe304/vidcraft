# Contributing to VidCraft

Thanks for wanting to improve VidCraft! This project is Apache-2.0 and welcomes
contributions of all sizes — code, docs, `.style` presets, animation packs, translations,
bug reports.

## Quick start for contributors

```bash
git clone https://github.com/<your-username>/vidcraft.git
cd vidcraft
cargo build --workspace       # first build takes a few minutes (wasmtime + tauri-free)
cargo test --workspace
cargo run -p vidcraft-cli -- --help
```

Requirements: Rust 1.85+, FFmpeg 6+ with `ffmpeg` / `ffprobe` on `PATH`.

## Where things live

| Crate | Responsibility |
|---|---|
| `vidcraft-core` | shared types, 64 blogger types, `.style` schema, config |
| `vidcraft-style` | extraction: cuts, color, composition, audio, optional LLM fusion |
| `vidcraft-content` | storyboard planning, material curation |
| `vidcraft-animation` | keyframes, 9 easing functions, 29 animation presets |
| `vidcraft-composer` | normalize/trim, grading, xfade transitions, overlay, export |
| `vidcraft-template` | template extraction + batch fill |
| `vidcraft-market` | marketplace HTTP client |
| `vidcraft-plugins` | wasmtime plugin sandbox |
| `vidcraft-ai-gateway` | OpenAI / Claude / DeepSeek / Edge TTS |
| `vidcraft-pipeline` | end-to-end orchestrator (style → compose → review loop) |
| `vidcraft-cli` | CLI + local web server (`vidcraft serve`) |
| `desktop/` | Tauri v2 desktop wrapper |

## Coding standards

- `cargo fmt --all` before committing (CI enforces `--check`).
- `cargo clippy --workspace --all-targets` must stay clean (no new warnings).
- `cargo test --workspace` must pass; add a unit test for new logic where practical.
- Never log API keys; never commit them. Config lives in `~/.vidcraft/config.toml`.
- Keep the offline path working without any API key — new AI features must degrade gracefully.

## Commit style

[Conventional commits](https://www.conventionalcommits.org/): `feat:`, `fix:`, `docs:`,
`refactor:`, `perf:`, `test:`, `chore:`. One logical change per commit.

Example:

```
feat(style): detect camera movement via optical flow

Adds farneback flow sampling to vidcraft-style and fills camera.movement
in the extracted profile. Falls back to 0.5 confidence when FFmpeg lacks it.
```

## Adding a `.style` preset or animation pack

- Presets: `vidcraft presets --out styles/` regenerates all 64; commit only the changed ones.
- Animation packs: `crates/vidcraft-animation/src/presets.rs` — add a preset and map the
  blogger codes to it; the `test_all_64_types_map_to_preset` test guards coverage.

## Pull requests

- Describe the **why**, paste real command output for verification.
- CI runs on Windows, macOS and Linux; keep platform-specific code guarded (`cfg(windows)`).
- Small PRs get reviewed faster. Large features: open an issue first to align on design.

## Reporting bugs

Use the bug template and include the full stderr, the exact command, and your environment
(OS, Rust version, FFmpeg version). “It doesn’t work” without logs can’t be reproduced.
