<div align="center">

[![captcha-rs banner](images/banner.png)](https://github.com/samirdjelal/captcha-rs)

<h1>captcha-rs</h1>

<p>
  <strong>Fast, modular, zero-<code>unsafe</code> CAPTCHA engine for Rust.</strong><br />
  Visual text &amp; math CAPTCHAs, lazy zero-raster SVG, WAV audio, pure-Rust replay-protected tokens, next-gen KDF Proof-of-Work v2, and interactive puzzles — unified under one clean API and 9 ergonomic macros.
</p>

<p>
  <a href="https://crates.io/crates/captcha-rs"><img src="https://img.shields.io/crates/v/captcha-rs.svg?style=flat-square" alt="crates.io" /></a>
  <a href="https://docs.rs/captcha-rs"><img src="https://img.shields.io/docsrs/captcha-rs?style=flat-square" alt="docs.rs" /></a>
  <a href="https://github.com/samirdjelal/captcha-rs/actions/workflows/test.yml"><img src="https://img.shields.io/github/actions/workflow/status/samirdjelal/captcha-rs/test.yml?style=flat-square&label=tests" alt="CI status" /></a>
  <a href="https://crates.io/crates/captcha-rs"><img src="https://img.shields.io/crates/d/captcha-rs?style=flat-square" alt="Downloads" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/crates/l/captcha-rs?style=flat-square" alt="MIT License" /></a>
</p>

</div>

---

## Installation

```bash
# Default: Text/Math + JPEG + zero-raster SVG + pure-Rust HMAC tokens & macros (zero C/`ring`)
cargo add captcha-rs

# Everything enabled (PNG, WebP, Audio WAV, JWT, PoW v2 + Argon2id/Scrypt, Slider/Rotate, Serde):
cargo add captcha-rs --features full

# Invisible KDF Proof-of-Work v2 only (zero graphics crates compiled):
cargo add captcha-rs --no-default-features --features pow
```

Or in `Cargo.toml`:

```toml
[dependencies]
captcha-rs = "1"
# captcha-rs = { version = "1", features = ["full"] }
# captcha-rs = { version = "1", default-features = false, features = ["pow"] }
```

---

## Quick Start (Copy-Paste Ready)

### 1. Production CAPTCHA Service in 5 Lines (`captcha_service!`)

```rust
use captcha_rs::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Share across Axum State / Actix Data / Rocket managed state (Clone + Send + Sync)
    let service = captcha_service! {
        engine: text_engine!(Medium, dark_mode: true),
        secret: "replace-with-env-secret",
        ttl_secs: 300,
        replay_capacity: 100_000,
    };

    // Issue: generates challenge + signed token with zero pixel rasterization
    let issued = service.issue()?;
    let svg = issued.challenge.to_svg();                       // ~90 µs end-to-end
    let jpeg_uri = issued.challenge.to_jpeg_data_uri(80)?;     // lazily rasterized & cached
    println!("svg={}B | jpeg={}... | token={}", svg.len(), &jpeg_uri[..32], issued.token());

    // Verify once (subsequent attempts automatically return Err(VerifyError::Replayed))
    let answer = issued.challenge.answer().to_owned();
    service.verify(issued.token(), &answer)?;
    assert_eq!(service.verify(issued.token(), &answer), Err(VerifyError::Replayed));
    Ok(())
}
```

### 2. Simple One-Line Macros for Every Challenge Type

No deep builder nesting required — configure visual text, math, KDF PoW v2, or interactive puzzles declaratively:

```rust
use captcha_rs::prelude::*;

// Visual & Math CAPTCHAs
let quick = captcha!(Medium, dark_mode: true);
let math = text_engine!(Hard, mode: Math, theme: Dark).generate();
println!("prompt={} | answer={}", math.prompt(), math.answer());

// Invisible KDF Proof-of-Work v2 (feature: pow) — 0-KDF constant-time server verification
let pow_svc = captcha_service! {
    engine: pow_engine!(), // PBKDF2/SHA-256 deterministic mode (or Argon2id / Scrypt / Probabilistic)
    secret: "replace-with-env-secret",
    ttl_secs: 120,
    replay_capacity: 50_000,
};

// Interactive Slider Jigsaw Puzzle (feature: puzzle) — encrypted target + decoys + attempt lock
let slider_svc = captcha_service! {
    engine: slider_engine!(size: (300, 150), tolerance: 6, decoys: 1, dark_mode: true),
    secret: "replace-with-env-secret",
    consume_on_attempt: true,
    replay_capacity: 50_000,
};

// Interactive Rotate-to-Upright Puzzle (feature: puzzle)
let rotate_svc = captcha_service! {
    engine: rotate_engine!(size: 180, tolerance_deg: 12, dark_mode: true),
    secret: "replace-with-env-secret",
    consume_on_attempt: true,
    replay_capacity: 50_000,
};
```

> All declarative macros expand to regular builders at compile time (zero proc-macros, zero extra compile overhead). See **[Declarative Macros](docs/macros.md)** for all keys and shorthands.

---

## Visual Gallery

### Difficulty Presets (`Theme::Light` & `Theme::Dark`)

| Preset | Light Mode | Dark Mode | Characteristics |
| :--- | :---: | :---: | :--- |
| **Easy** | ![Easy Light](images/preset-easy-light.png) | ![Easy Dark](images/preset-easy-dark.png) | 4 chars, gentle rotation & skew, clean AA curves |
| **Medium** *(default)* | ![Medium Light](images/preset-medium-light.png) | ![Medium Dark](images/preset-medium-dark.png) | 5 chars, 3-font pool, warped ghost grid, bilinear wave |
| **Hard** | ![Hard Light](images/preset-hard-light.png) | ![Hard Dark](images/preset-hard-dark.png) | 6 chars, drop shadows, translucent dots, stronger warp |
| **Extreme** | ![Extreme Light](images/preset-extreme-light.png) | ![Extreme Dark](images/preset-extreme-dark.png) | 7 overlapping chars, dense grid, heavy anti-OCR filters |

### Modes, Custom Palettes & Interactive Puzzles

| Math Mode (`8+11=?` -> `19`) | Custom `palette!` + `Elastic` | Slider Jigsaw (`puzzle`) | Rotate-to-Upright (`puzzle`) |
| :---: | :---: | :---: | :---: |
| ![Math Mode](images/mode-math.png) | ![Custom Palette](images/mode-custom-palette.png) | ![Slider Puzzle](images/puzzle-slider.png) | ![Rotate Puzzle](images/puzzle-rotate.png) |

---

## How `captcha-rs` Compares to Other Rust CAPTCHA Crates

| Capability | `captcha-rs` | `captcha` | `easy-captcha` | `ancaptcha` | `pow-captcha-rs` | `hcaptcha` / `cf-turnstile` |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: |
| **100% Self-Hosted & GDPR-Private** | **Yes** | Yes | Yes | Yes | Yes | No (external SaaS) |
| **Visual Text & Math Challenges** | **Yes (5 presets + Math)** | Text only | Text only | Text only | No | Hosted widget only |
| **Zero-Raster Pure-Rust SVG** | **Yes (~90 µs)** | No | No | No | No | N/A |
| **Pure-Rust PCM WAV Audio** | **Yes (16 kHz formant)** | No | No | No | No | Hosted widget only |
| **KDF PoW v2 (`PBKDF2`, `Argon2id`, `Scrypt`)** | **Yes (0-KDF verify)** | No | No | No | Basic SHA hash | Hosted widget only |
| **Interactive Puzzles (`Slider` & `Rotate`)** | **Yes (encrypted tokens)** | No | No | No | No | Hosted widget only |
| **Stateless Tokens, Replay Store & Key Rotation** | **Built-in (Sync & Async)** | Manual session | Manual session | Manual session | Basic | SaaS token verify |
| **Zero `unsafe` & WASM-Ready (`ring`-free)** | **Yes (`forbid(unsafe_code)`)** | Raster only | Raster only | Raster only | Partial | Network/TLS heavy |
| **Ergonomic Declarative Macros** | **9 macros (`prelude::*`)** | No | No | No | No | No |

### Why Choose `captcha-rs`?

1. **All-in-One Without Bloat**: One unified `CaptchaService` handles invisible KDF Proof-of-Work, visual text/math, audio, and slider/rotate puzzles — compile only what you use via isolated Cargo features (`default-features = false --features pow` pulls zero graphics crates).
2. **Fastest Pure-Rust Vector & Lazy Raster Pipeline**: `TextChallenge::generate()` runs in `< 1 µs`, vector SVG skips rasterization completely (~`90 µs` end-to-end issue + sign), and pixel rasterization is computed lazily on first JPEG/PNG/WebP access.
3. **Defense-in-Depth Cryptography**: Domain-separated tokens (`DomainMismatch` protection across engines), per-token encrypted slider/rotate targets, deterministic `keySignature` verification with **0 KDF calls on the server**, fail-closed `ReplayStore` + runtime-agnostic `AsyncReplayStore` (Redis/SQL ready), zero-downtime key rotation, DoS-clamped inputs, and explicit WASM clock APIs (`*_at`).
4. **Drop-In Simplicity**: Copy-paste `captcha_service!`, `text_engine!`, `pow_engine!`, `slider_engine!`, `rotate_engine!`, `palette!`, and **[Web Framework & Vanilla JS WebCrypto Recipes](docs/web-integration.md)** straight into Axum, Actix-web, or serverless handlers.

---

## Highlights & Advanced Capabilities

### Custom Themes, Filters, Fonts & Media Formats

```rust
use captcha_rs::prelude::*;

const BRAND_DARK: Palette = palette! {
    bg: "#0f172a",
    gradient: "#1e293b",
    fg: ["#38bdf8", "#a78bfa", "#34d399", "#fbbf24"],
    shadow: "#020617",
};

let challenge = captcha! {
    preset: Hard,
    size: (220, 75),
    palette: BRAND_DARK,
    rotation: 24.0,
    skew: 0.25,
    overlap: 3,
    seed: 42,
    filters: [
        GhostGrid::new(14),
        Elastic::new(2.0, 0.055),
        Dots::new(30),
        FnFilter(|_img, _rng| { /* custom filter */ }),
    ],
};

let svg  = challenge.to_svg();                   // vector SVG (zero rasterization)
let jpeg = challenge.to_bytes(ImageFormat::jpeg(80))?;
// let png  = challenge.to_png_bytes()?;         // feature: png
// let webp = challenge.to_webp_bytes()?;        // feature: webp
// let wav  = challenge.to_wav();                // feature: audio (16 kHz PCM WAV)
```

### KDF Proof-of-Work v2 Modes (`PBKDF2`, `SHA`, `Argon2id`, `Scrypt`)

```rust
use captcha_rs::prelude::*;
use std::time::Duration;

let secret = SecretKey::new("server-secret");
let store = InMemoryReplayStore::new(50_000);

// Configure PBKDF2/SHA-256, Argon2id (`pow-argon2`), Scrypt (`pow-scrypt`), or Probabilistic prefix mode
let pow = pow_engine!(Pbkdf2Sha256, cost: 5_000, max_counter: 500);

// Works either via unified CaptchaService...
let pow_svc = captcha_service!(engine: pow.clone(), secret: secret.clone(), replay_store: store.clone());
let issued = pow_svc.issue()?;
let sol = issued.challenge.solve().unwrap();
pow_svc.verify(issued.token(), &sol)?;

// ...or directly via standalone signed wire-format JSON payloads (for vanilla JS WebCrypto frontends)
let signed = pow.issue_signed(&secret, Duration::from_secs(120))?;
let payload_b64 = signed.clone().into_payload(signed.solve().unwrap()).to_base64()?;
KdfPowEngine::verify_base64(&secret, &payload_b64, Duration::ZERO, Some(&store))?;
```

---

## Cargo Features

| Feature | Default | Capabilities Unlocked |
| :--- | :---: | :--- |
| `text` | Yes | `TextEngine`, `TextChallenge` (lazy `OnceLock`), presets, themes, filters, 3 SIL OFL-1.1 fonts, macros |
| `jpeg` | Yes | `ImageFormat::Jpeg { quality }`, `to_jpeg_bytes`, `to_jpeg_data_uri` |
| `svg` | Yes | Zero-dep pure-Rust vector `<svg>` from font outlines (zero pixel rasterization) |
| `token` | Yes | `CaptchaService`, `captcha_service!`, pure-Rust zero-`ring` `HmacTokenCodec`, sync/async replay protection |
| `png` | No | Lossless PNG encoding (`ImageFormat::Png`, `to_png_bytes`, `to_png_data_uri`) |
| `webp` | No | WebP encoding (`ImageFormat::Webp`, `to_webp_bytes`, `to_webp_data_uri`) |
| `audio` | No | Zero-dep pure-Rust 16 kHz mono 16-bit PCM `WAV` formant audio (`to_wav`, `to_audio_data_uri`) |
| `jwt` | No | Optional RFC 7519 HS256 `JwtTokenCodec` (`jsonwebtoken`) |
| `pow` | No | `KdfPowEngine` (`PBKDF2/SHA-*`, iterative `SHA-*`, `pow_engine!`, 0-KDF verify) + legacy `PowEngine` (zero graphics crates) |
| `pow-argon2` | No | Pure-Rust `Argon2id` KDF support for `KdfPowEngine` (`pow` + `argon2`, WASM-ready) |
| `pow-scrypt` | No | Pure-Rust `Scrypt` KDF support for `KdfPowEngine` (`pow` + `scrypt`, WASM-ready) |
| `puzzle` | No | `SliderEngine` jigsaw cutouts, `RotateEngine` circular puzzles, `slider_engine!`, `rotate_engine!` |
| `serde` | No | `Serialize`/`Deserialize` on `ImageFormat`, `Difficulty`, `ChallengeMode`, `Color`, `GlyphTransform` |
| `full` | No | Enables all features above |

---

## Performance

Measured single-threaded with Criterion (`cargo bench --bench captcha_bench`):

| Benchmark | Time / Challenge | Throughput (1 core) | Pipeline |
| :--- | :---: | :---: | :--- |
| **Medium SVG (Render)** | `~82 µs` | `~12,200 /s` | Lazy zero-raster vector SVG (`190×64`, 5 chars, multi-font) |
| **Medium SVG (End-to-End)** | `~90 µs` | `~11,100 /s` | `CaptchaService::issue()` + HMAC token + vector SVG |
| **Minimal Raster (Render)** | `~444 µs` | `~2,250 /s` | `130×40`, 5 chars, AA curves & ellipse |
| **Minimal JPEG (End-to-End)** | `~819 µs` | `~1,220 /s` | Raster + JPEG encoding + Base64 Data URI |
| **Medium Raster (Render)** | `~2.23 ms` | `~450 /s` | `190×64`, multi-font affine, ghost grid, bilinear wave, AA curves |
| **Medium JPEG (End-to-End)** | `~2.89 ms` | `~345 /s` | `CaptchaService::issue()` + HMAC token + raster + JPEG Data URI |

---

## Examples & Development

```bash
cargo run --example stateless
cargo run --example macros --features "audio"
cargo run --example pow_and_puzzles --features "pow,puzzle,png"
cargo run --example generate --features "png,puzzle"   # regenerates images/
cargo test --all-features
```

---

## Documentation

Full guides and AI-agent references live in [`docs/`](docs/README.md):

- **[Getting Started](docs/getting-started.md)** — installation, requirements, feature selection, quick start
- **[Declarative Macros](docs/macros.md)** — `captcha_service!`, `text_engine!`, `captcha!`, `pow_engine!`, `slider_engine!`, `rotate_engine!`, `palette!`, `filters!`, `font_pool!`
- **[Text, Math, SVG & Audio](docs/text-and-media.md)** — presets, modes, lazy `OnceLock` rendering, formats
- **[Filters, Theming & Fonts](docs/filters-theming-fonts.md)** — palettes, SIL OFL fonts, per-char transforms, custom filters
- **[Stateless Verification](docs/stateless-verification.md)** — `CaptchaService`, HMAC/JWT codecs, sync & async replay stores
- **[Proof-of-Work & Puzzles](docs/pow-and-puzzles.md)** — `KdfPowEngine` (PoW v2), legacy `PowEngine`, `SliderEngine`, `RotateEngine`
- **[Web & Client Recipes](docs/web-integration.md)** — Axum, Actix-web, Redis `AsyncReplayStore`, vanilla HTML/JS + WebCrypto PoW v2 solver
- **[Architecture & Security](docs/architecture-and-security.md)** — custom `Engine`s, crypto model, DoS bounds, performance
- **[Migration Guide (v0.5 -> v1)](docs/migration.md)** — breaking changes & upgrade mappings
- **For AI Agents**: [`skills/captcha-rs/SKILL.md`](skills/captcha-rs/SKILL.md), [`llms.txt`](llms.txt), & **[AI Quick Reference](docs/ai-reference.md)**

---

## AI Agent Skill / Plugin Installation

Give your AI coding agent instant mastery of `captcha-rs` macros, KDF PoW v2, Axum/Actix recipes, and security rules by installing [`skills/captcha-rs/SKILL.md`](skills/captcha-rs/SKILL.md):

### Antigravity

```bash
agy plugin install https://github.com/samirdjelal/captcha-rs
```

### Claude Code

```bash
# Register the marketplace
/plugin marketplace add samirdjelal/captcha-rs

# Install the plugin
/plugin install captcha-rs@captcha-rs
```

### Vercel Skills CLI

```bash
npx skills add samirdjelal/captcha-rs --skill captcha-rs
```

### Cursor

```text
/add-plugin samirdjelal/captcha-rs
```

### OpenAI Codex

```bash
codex plugin marketplace add https://github.com/samirdjelal/captcha-rs
codex plugin add captcha-rs@captcha-rs
```

---

## License

Licensed under the [MIT License](LICENSE). Bundled fonts (`Liberation Sans/Serif/Mono Bold`) are licensed under the [SIL Open Font License 1.1](fonts/OFL-1.1.txt).

Unless explicitly stated otherwise, any contribution intentionally submitted for inclusion in `captcha-rs` shall be licensed under the MIT License without additional terms or conditions.
