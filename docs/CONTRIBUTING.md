# Contributing to VidCraft

We welcome contributions! VidCraft is an open-source project under Apache 2.0.

## Getting Started

1. Fork the repository
2. Clone your fork: `git clone https://github.com/YOUR_USERNAME/vidcraft.git`
3. Set up the dev environment:
   ```bash
   cd vidcraft
   cargo build
   python -m venv venv && source venv/bin/activate  # or venv\Scripts\activate on Windows
   ```
4. Create a branch: `git checkout -b feat/my-feature`

## Project Structure

See the [README](README.md#project-structure) for the crate layout.

Key crates:
- `vidcraft-core` — types, config, pipeline orchestration
- `vidcraft-style` — style extraction engine
- `vidcraft-content` — storyboard + material generation
- `vidcraft-animation` — animation rendering
- `vidcraft-composer` — post-production + export
- `vidcraft-template` — mass production engine
- `vidcraft-plugins` — WASM plugin system

## Development

```bash
# Check compilation
cargo check

# Run tests
cargo test

# Build release
cargo build --release

# Run the CLI
cargo run -- extract video.mp4
```

## Code Style

- Rust: follow standard conventions (`cargo fmt`, `cargo clippy`)
- Python: `ruff` for linting and formatting
- Documentation: Chinese or English, keep it clear

## Pull Requests

1. Keep PRs focused — one feature/fix per PR
2. Write clear commit messages
3. Add tests for new functionality
4. Update docs if needed

## Communication

- GitHub Issues for bugs and feature requests
- GitHub Discussions for questions and ideas