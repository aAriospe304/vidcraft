# Security Policy

## Supported versions

| Version | Supported |
|---|---|
| 0.1.x | ✅ |

## Reporting a vulnerability

Please **do not open a public issue**. Use GitHub's private vulnerability reporting:
**Security → Report a vulnerability** on this repository
(https://github.com/aAriospe304/vidcraft/security/advisories/new).

We aim to acknowledge within 72 hours and coordinate a fix + disclosure timeline with you.

## Threat model / surface

- VidCraft executes **FFmpeg** as a subprocess on user-provided media and writes files the
  user directs. Do not point it at untrusted paths with elevated privileges.
- **Plugins** run in a wasmtime sandbox: fuel metering (10M/call), 64 MB memory cap, and
  **zero imports** — no filesystem, network or process access.
- The AI gateway sends prompts (which may include your creative text) to the provider you
  configure. API keys live in `~/.vidcraft/config.toml` and are never logged.
- The style marketplace client talks to the configured endpoint over HTTP(S) and treats
  downloaded `.style` files as untrusted JSON (schema-validated).
