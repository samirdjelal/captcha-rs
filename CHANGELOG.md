# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## v1.1.0 (2026-12-04)

Native KDF Proof-of-Work v2 (`PBKDF2`, `SHA`, opt-in `Argon2id`/`Scrypt`), expanded declarative macros, AI agent skill/plugin packaging, and a streamlined macro-first README.

### Added

- **Native KDF Proof-of-Work v2 (`feature = "pow"`)**:
  - Added clean-room pure-Rust [`KdfPowEngine`], [`KdfPowBuilder`], [`KdfAlgorithm`], [`EffortMode`], [`CounterMode`], [`KdfParameters`], [`KdfChallenge`], [`KdfSolution`], [`KdfPayload`], and [`KdfPowSecret`] under `captcha_rs::pow`.
  - Built-in zero-extra-dependency `PBKDF2/SHA-256`, `PBKDF2/SHA-384`, `PBKDF2/SHA-512`, and iterative `SHA-256`, `SHA-384`, `SHA-512` implementations on top of `hmac` + `sha2`.
  - Added opt-in pure-Rust, WASM-ready memory-hard KDF Cargo features: `pow-argon2` (`KdfAlgorithm::Argon2id`) and `pow-scrypt` (`KdfAlgorithm::Scrypt`), both included in `full`.
  - Supports both **Deterministic mode** (default: 1 KDF at issue + `keySignature` HMAC = **0-KDF constant-time server verification**) and **Probabilistic mode** (0 KDF at issue + 1 KDF at verify).
  - Full integration with unified `CaptchaService` (`Engine::DOMAIN = "pow-v2"`) AND standalone self-signed canonical-JSON wire-format APIs (`issue_signed*`, `verify_payload*`, `verify_base64*`, `verify_base64*_async`) with strict DoS parameter clamping and WASM-safe explicit clock (`*_at`) variants.
- **Expanded Declarative Macros (`src/macros.rs`, re-exported in `prelude::*`)**:
  - Added `captcha_service!` (`feature = "token"`) for one-block `CaptchaService` configuration (`ttl_secs`, `leeway_secs`, `consume_on_attempt`, `fallback_secret`/`fallback_secrets`, `replay_capacity`/`replay_store`/`shared_replay_store`, optional `codec`).
  - Added `pow_engine!` (`feature = "pow"`), `slider_engine!` (`feature = "puzzle"`), and `rotate_engine!` (`feature = "puzzle"`).
  - Added `mode: Math | Numeric | Alphanumeric` and `theme: Light | Dark` shorthands to `text_engine!` and `captcha!`.
- **AI Agent Skill & Multi-Agent Plugin Manifests**:
  - Added `skills/captcha-rs/SKILL.md` alongside plugin & marketplace manifests (`plugin.json`, `.agents/plugins/marketplace.json`, `.claude-plugin/{plugin,marketplace}.json`, `.codex-plugin/plugin.json`, `.cursor-plugin/plugin.json`) supporting Antigravity (`agy plugin install`), Claude Code (`/plugin marketplace add` & `/plugin install`), Vercel `npx skills add`, Cursor, and OpenAI Codex.
- **Zero-Dependency Browser WebCrypto Solver Recipe**: Added a drop-in vanilla JS WebCrypto KDF PoW v2 solver and Axum endpoint recipe to `docs/web-integration.md`.

### Changed

- **Streamlined `README.md` & Guides**: Reorganized Quick Start around 5-line copy-paste macro snippets, added a Rust CAPTCHA crate comparison table highlighting `captcha-rs`'s strengths, and updated `docs/macros.md`, `docs/getting-started.md`, `docs/pow-and-puzzles.md`, `docs/architecture-and-security.md`, `docs/ai-reference.md`, `llms.txt`, and examples.

## v1.0.1 (2026-12-04)

Security hardening, WASM-safe explicit clock APIs, replay-store resilience, and multi-algorithm PoW / puzzle / SVG / audio upgrades.

### Security

- **Encrypted Puzzle Tokens (Encrypt-then-MAC)**: `SliderEngine` and `RotateEngine` now encrypt their sealed `(target, tolerance)` payloads with a per-token `(domain, key, jti)` keystream before outer MAC signing so Base64-decoding tokens never exposes target coordinates or angles.
- **Single-Attempt Brute-Force Protection**: Added `CaptchaService::consume_on_attempt(true)` to burn `jti` immediately after signature/domain/expiry validation (blocking multi-guess probing on low-entropy Slider, Rotate, and Math challenges).
- **Fail-Closed Replay Store & Leeway Window Fix**: Upgraded `InMemoryReplayStore` to an `O(log n)` min-heap for TTL expiration that fails closed with `VerifyError::ReplayStoreError` when capacity is filled by unexpired entries (preventing eviction-based replay). Retained replay guards through `exp + leeway` (`exp >= now`) so tokens cannot be replayed during their final valid second or leeway window.
- **Secret Memory Hygiene**: `SecretKey` now wipes its backing byte buffer on drop in pure safe Rust.
- **Hardened Vector SVG**: `to_svg()` now bakes rotation, skew, translation, and wave warps directly into `<path>` coordinates (removing plaintext `transform="..."` attributes), warps ghost grids with Bézier curves, interleaves matching-palette decoy slivers, and shuffles DOM path order.
- **Overflow-Safe Puzzle Verification**: Prevented `i32` subtraction overflows on extreme inputs (`i32::MIN` / `i32::MAX`) in `SliderEngine` and `RotateEngine`.

### Added

- **WASM-Safe Explicit Clock APIs**: Added `TokenCodec::decode_at`, `CaptchaService::{issue_at, verify_at, verify_at_async}`, `InMemoryReplayStore::{consume_at, purge_expired_at}`, `ReplayStore::try_consume_at`, `AsyncReplayStore::try_consume_at_async`, and `PowEngine::{issue_altcha_at, verify_altcha_at, verify_altcha_base64_at, verify_altcha_base64_at_async}` so `wasm32-unknown-unknown` targets and deterministic tests never call `SystemTime::now()`.
- **Zero-Downtime Secret Rotation**: Added `CaptchaService::fallback_secret` and `fallback_secrets` (up to 8 secondary verification keys).
- **Fallible Replay Store Trait Methods**: Added `ReplayStore::try_consume`, `AsyncReplayStore::try_consume_async`, `ReplayResultFuture`, and `VerifyError::ReplayStoreError(String)` to distinguish backend/capacity failures (HTTP 503) from genuine replays (HTTP 409).
- **Multi-Algorithm PoW & Form-Field Hashing**: Added `PowAlgorithm::{Sha256, Sha384, Sha512}`, `PowEngine::with_algorithm`, `PowEngine::verify_fields_hash`, and zero-allocation brute-force solving in `PowChallenge::solve` / `AltchaChallenge::solve`.
- **Hardened Interactive Puzzles**: Randomized jigsaw tab/notch edges per challenge in `SliderEngine`, added `.decoys(0..=3)` mismatched recesses, and added multi-image pools (`SliderBuilder::backgrounds`, `RotateBuilder::images`, max 64).
- **Pluggable Audio Voice & Pronunciation Fixes**: Added `AudioVoice` trait, `FormantVoice`, `TextChallenge::to_wav_with`, and `to_audio_data_uri_with`; added missing `'I'`, `'L'`, `'O'` phonemes and fixed Math mode multiplication (`'x'` -> `'×'` pronounced as `"times"`).

## v1.0.0 (2026-12-03)

Major clean-break architectural redesign establishing a unified, idiomatic, zero-`unsafe` Rust 2024 CAPTCHA platform.

### Breaking Changes

- **Unified Engine & Service Architecture**: Replaced `Captcha`, `CaptchaBuilder`, `as_token`, `as_tuple`, and `verify` with a clean layered module tree (`core`, `token`, `text`, `pow`, `puzzle`, `macros`) centered on the [`Engine`] trait and unified [`CaptchaService<E, C>`].
- **Lazy `TextChallenge` & `Result` API**: Encapsulated challenge state behind getter methods (`answer()`, `prompt()`, `width()`, `height()`, `is_dark()`, `to_image()`) with lazy `OnceLock` rasterization (zero pixel rendering for SVG/Audio) and typed `Result<_, CaptchaError>` / `Result<(), VerifyError>` everywhere.
- **Per-Format Encoding Options**: Removed `compression: u8` from builders in favor of `ImageFormat::Jpeg { quality }`, `ImageFormat::Png`, and `ImageFormat::Webp`.
- **Secure Modern Defaults**: `TextEngine::default()` and `TextEngine::builder()` now default to `Difficulty::Medium` with modern slate-gradient `Theme::Light`/`Theme::Dark` (use `Difficulty::Minimal` for ultra-fast upright layouts).
- **Pure-Rust Default Crypto & Balanced Features**: Default features are now `default = ["text", "jpeg", "svg", "token"]` with pure-Rust, zero-`ring`, WASM-ready `HmacTokenCodec` as default; RFC 7519 JWTs moved behind the opt-in `jwt` feature (`JwtTokenCodec`).

### Added

- **Unified `Engine` Trait & `CaptchaService<E, C>`**: Single reusable, `Clone + Send + Sync` service supporting `TextEngine`, `PowEngine`, `SliderEngine`, `RotateEngine`, and custom user engines with cross-engine `DomainMismatch` protection, configurable `ttl`/`leeway`, and pluggable `TokenCodec`.
- **Sync & Zero-Dep Async Replay Protection**: Added `ReplayStore`, zero-dependency `AsyncReplayStore` (`verify_async`), and bounded `InMemoryReplayStore` implementing both traits.
- **Anti-OCR Rendering & Visual Redesign**:
  - Per-character affine rotation, shear/skew, scale jitter, `(x, y)` jitter, controlled overlap, bilinear `Wave` & `Elastic` warps with 1D trig LUTs, warped `GhostGrid`, anti-aliased `BezierLines`, `Ellipses`, and translucent `Dots`.
  - Five tuned presets: `Difficulty::{Minimal, Easy, Medium, Hard, Extreme}` and `ChallengeMode::{Alphanumeric, Numeric, Math}`.
  - Composable `Filter` trait + `FnFilter` closure adapter + `GaussianNoise` / `SaltAndPepper`.
- **Open-Licensed Multi-Font Pool & Custom Themes**: Added `FontPool` backed by 3 bundled SIL OFL-1.1 Liberation fonts (`LiberationSans-Bold`, `LiberationSerif-Bold`, `LiberationMono-Bold`), plus `Color::from_hex`, `Palette` with diagonal gradients, and contrast-aware drop shadows.
- **Multi-Format & Accessible Outputs**: `JPEG`, `PNG`, `WebP`, zero-dep pure-Rust vector `SVG` (from `ab_glyph` outlines, `~90 µs` full issue + SVG), and zero-dep pure-Rust 16 kHz mono 16-bit PCM `WAV` formant audio.
- **Next-Gen Challenge Engines**:
  - `pow`: `PowEngine` (works both via `CaptchaService` and as a drop-in `<altcha-widget>` issuer/verifier) compiling with **zero graphics crates** when used standalone.
  - `puzzle`: Interactive `SliderEngine` jigsaw cutouts and `RotateEngine` circular rotation puzzles (bilinear anti-aliased rotation, 360° wraparound verification).
- **Zero-Proc-Macro Declarative Macros**: `captcha!`, `text_engine!`, `palette!`, `filters!`, and `font_pool!`.
- **Optional `serde` Feature**: `Serialize`/`Deserialize` on `ImageFormat`, `Difficulty`, `ChallengeMode`, `Color`, and `GlyphTransform`.
- **Full Crate Quality Guards**: `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, `docs.rs` feature badges, and zero-dependency `--no-default-features` compilation.

### Security

- Replaced proprietary `fonts/arial.ttf` with SIL OFL-1.1 Liberation fonts (`fonts/OFL-1.1.txt`).
- Domain-separated key derivation (`SHA-256(domain || secret)`), per-token 128-bit `jti` salt, constant-time comparisons (`subtle`), strict `leeway = 0`, redacted `SecretKey` debug formatting, and cross-engine token domain binding.

### Changed

- Disabled default features on `imageproc` (`default-features = false, features = ["text"]`) and made graphics/crypto crates optional, eliminating 60+ unnecessary transitive crates.
- Redesigned README, hero banner (`images/banner.png`), gallery assets, examples, and honest Criterion benchmarks (render-only vs. end-to-end issue + encode).

## v0.5.0 (2026-03-01)

### Added

- **Stateless Verification Feature**: New opt-in `stateless` feature using JWT and SHA-256 for serverless captcha validation.
- Added `Captcha::as_token` and `Captcha::as_tuple` to generate secure, time-bound verification tokens.
- Added `verify` function to validate solutions against tokens without server-side storage.
- New `stateless` example demonstrating the end-to-end verification flow.

## v0.4.2 (2026-03-01)

### Changed

- Optimized array character random selection for better performance.
- Avoided unnecessary image cloning in wavy distortion.

### Fixed

- Fixed Denial of Service vulnerability via unbounded parameters.
- Limited distortion level in `CaptchaBuilder`.
- Added edge case tests for small dimensions in interference drawing.

## v0.4.1 (2026-02-25)

### Added

- Support for passing a custom alphabet (`.chars()`) to generate the captcha text.
- Deferred text generation to `.build()` to allow flexible builder ordering.

## v0.4.0 (2026-02-25)

### Added

- Support for dark mode, visual enhancements, and captcha distortion.
- Added parameters to enhance captcha complexity and make it harder for bots to bypass.
- Example generator application to generate and save captcha images.
- Performance benchmarks using Criterion.

### Changed

- Refactored the library to implement a correct builder pattern.
- Cleaned the codebase and upgraded dependencies.
- Updated documentation to reflect the new features and benchmark results.

## v0.3.0 (2026-01-25)

### Added

- New edge-case tests.

### Changed

- Dependency upgrades and input-validation tweaks.
- Required Rust 2024 edition.
- Refactored font handling with `FontArc` and updated `rand`.

### Fixed

- Improved error handling.

## v0.2.11 (2024-09-08)

### Changed

- Randomized captcha noise generation.

## v0.2.10 (2023-06-01)

### Changed

- Disabled default features for the `image` crate to trim dependencies.

## v0.2.9 (2023-05-26)

### Added

- Adjustable JPEG compression rate.

### Fixed

- Compression setter behavior.

### Changed

- README updates.

## v0.2.7 (2023-03-13)

### Added

- Captcha complexity with noise.
- Custom text support.
- Exposed raw image output.

### Changed

- Switched default image output to JPEG.
- Noise only applies when complexity is above 1 for better performance.

### Fixed

- Test reliability improvements.

