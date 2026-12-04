# `captcha-rs` Documentation

Welcome to the documentation for **`captcha-rs`** — a fast, modular, zero-`unsafe` CAPTCHA engine for Rust.

> **Using an AI coding assistant?** Point your agent to [`llms.txt`](../llms.txt) or [`docs/ai-reference.md`](ai-reference.md) for a compact, complete API contract with exact signatures, feature gates, and common pitfall checks.

---

## Documentation Map

| Guide | What You'll Learn |
| :--- | :--- |
| **[Getting Started](getting-started.md)** | Installation, requirements, Cargo feature selection, and issuing/verifying your first CAPTCHA |
| **[Text, Math, SVG & Audio](text-and-media.md)** | `TextEngine`, `Difficulty` presets, `ChallengeMode` (`Alphanumeric`, `Numeric`, `Math`), lazy `OnceLock` rendering, JPEG/PNG/WebP, zero-raster SVG, and WAV audio |
| **[Filters, Theming & Fonts](filters-theming-fonts.md)** | `Theme`, `Palette`, `Color`, custom `FontPool`, per-character anti-OCR transforms, built-in filters, and writing custom `Filter` implementations |
| **[Stateless Verification & Replay Stores](stateless-verification.md)** | `CaptchaService`, pure-Rust `HmacTokenCodec`, optional `JwtTokenCodec`, `TokenCodec`, sync `ReplayStore`, and distributed `AsyncReplayStore` |
| **[Proof-of-Work & Interactive Puzzles](pow-and-puzzles.md)** | Invisible KDF PoW v2 (`KdfPowEngine`: PBKDF2, SHA, Argon2id, Scrypt), legacy `PowEngine`, `SliderEngine`, `RotateEngine` |
| **[Declarative Macros](macros.md)** | Syntax reference for all 9 macros: `captcha_service!`, `text_engine!`, `captcha!`, `pow_engine!`, `slider_engine!`, `rotate_engine!`, `palette!`, `filters!`, `font_pool!` |
| **[Web Framework & Client Recipes](web-integration.md)** | Production copy-paste recipes for Axum, Actix-web, Redis `AsyncReplayStore`, and vanilla HTML/JS + WebCrypto PoW v2 |
| **[Architecture, Custom Engines & Security](architecture-and-security.md)** | Designing custom `Engine`s, cryptographic model, DoS clamping limits, and performance optimization |
| **[Migration Guide (v0.5 -> v1)](migration.md)** | Upgrading cleanly from legacy `v0.5.x` (`CaptchaBuilder` / `Captcha`) to the unified `v1` architecture |
| **[AI Agent Quick Reference](ai-reference.md)** | Single-file, high-density cheat sheet for LLMs and rapid developer lookup |
