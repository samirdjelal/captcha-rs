<div align="center">

[![captcha-rs banner](images/banner.png)](https://github.com/samirdjelal/captcha-rs)

<h1>captcha-rs</h1>

<p>
  <strong>Fast, modular, zero-<code>unsafe</code> CAPTCHA engine for Rust.</strong><br />
  Visual text &amp; math CAPTCHAs, lazy zero-raster SVG, WAV audio, pure-Rust replay-protected tokens, ALTCHA Proof-of-Work, and interactive puzzles — unified under one clean API.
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

## Highlights

- **Unified `Engine` + `CaptchaService`** — One thread-safe `Clone + Send + Sync` service issues domain-separated signed tokens and verifies responses across `TextEngine`, `PowEngine`, `SliderEngine`, `RotateEngine`, or your own custom `Engine` — while every engine also works standalone.
- **Lazy `OnceLock` Rendering** — `TextChallenge` generates in `< 1 µs` and rasterizes pixels only on first image access. Vector `<svg>` and `WAV` audio pay **zero** rasterization cost (`~90 µs` full issue + SVG).
- **Strong Anti-OCR & Modern Visuals** — Per-character affine rotation, shear/skew, scale/baseline jitter, controlled overlap, bilinear wave & elastic warps, warped ghost grids, anti-aliased Bézier strokes, and 5 `Difficulty` presets (`Minimal`, `Easy`, `Medium` default, `Hard`, `Extreme`).
- **Modern Themes & Open Fonts** — Slate-gradient `Theme::Light` and `Theme::Dark` out of the box, compile-time validated `palette!` hex macro, contrast-aware drop shadows, plus 3 bundled SIL OFL-1.1 Liberation fonts (`Sans`, `Serif`, `Mono`) and custom `FontPool` / `font_pool!`.
- **Every Output Format + Accessibility** — `JPEG` (`ImageFormat::Jpeg { quality }`), `PNG`, `WebP`, zero-dep pure-Rust vector `SVG` from font outlines, and pure-Rust 16 kHz mono PCM `WAV` audio bound to the exact same token.
- **Pure-Rust Crypto & Sync/Async Replay Protection** — Default zero-`ring`, WASM-ready `HmacTokenCodec` with domain separation (prevents cross-engine token confusion), per-token 128-bit `jti` salt, `leeway = 0`, constant-time compare, redacted `SecretKey`, pluggable `TokenCodec` (optional `JwtTokenCodec`), and both sync `ReplayStore` + zero-dep `AsyncReplayStore` (`InMemoryReplayStore` implements both).
- **Next-Gen Challenges** — Opt-in SHA-256 Proof-of-Work (`PowEngine` + `<altcha-widget>` drop-in compatibility, compiling with **zero graphics crates** when used alone) and interactive `SliderEngine` jigsaw & `RotateEngine` circular puzzles.
- **Idiomatic & Safe Rust 2024** — `#![forbid(unsafe_code)]`, `#![warn(missing_docs)]`, typed `#[non_exhaustive]` errors (`CaptchaError`, `VerifyError`), DoS-clamped inputs, deterministic `.seed(u64)`, and zero-proc-macro macros (`captcha!`, `text_engine!`, `palette!`, `filters!`, `font_pool!`).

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

## Installation

```bash
# Default: text + jpeg + svg + pure-Rust HMAC tokens (fast build, zero `ring`)
cargo add captcha-rs

# Everything enabled (PNG, WebP, Audio, JWT, PoW, Interactive Puzzles, Serde):
cargo add captcha-rs --features full

# PoW-only with zero graphics crates:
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

## Quick Start

### 1. Issue & Verify with `CaptchaService` (Production Default)

```rust
use captcha_rs::prelude::*;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Share across Axum State / Actix Data / Rocket managed state (Clone + Send + Sync)
    let service = CaptchaService::new(TextEngine::medium(), SecretKey::new("server-secret"))
        .ttl(Duration::from_secs(300))
        .replay_store(InMemoryReplayStore::new(100_000));

    // Issue a lazy challenge + pure-Rust HMAC-SHA256 token
    let issued = service.issue()?;
    let svg = issued.challenge.to_svg();                       // zero rasterization
    let jpeg_uri = issued.challenge.to_jpeg_data_uri(80)?;     // lazily rasterized & cached
    println!("svg={}B | jpeg={}... | token={}", svg.len(), &jpeg_uri[..32], issued.token());

    // Sync verification (use `service.verify_async(token, &input, &redis_store).await` for async Redis/SQL)
    let answer = issued.challenge.answer().to_owned();
    service.verify(issued.token(), &answer)?;
    assert_eq!(service.verify(issued.token(), &answer), Err(VerifyError::Replayed));
    Ok(())
}
```

### 2. One-Line Macros & Standalone Engines

```rust
use captcha_rs::prelude::*;

let quick = captcha!(Medium, dark_mode: true);           // lazy TextChallenge
let engine = text_engine!(Hard, mode: ChallengeMode::Math, dark_mode: true);
let math = engine.generate();
println!("prompt={} | answer={}", math.prompt(), math.answer());
```

---

## Advanced Usage

### Custom Palettes, Composable Filters, Fonts & Outputs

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

let jpeg = challenge.to_bytes(ImageFormat::jpeg(80))?;
// let png  = challenge.to_png_bytes()?;       // feature: png
// let webp = challenge.to_webp_bytes()?;      // feature: webp
// let wav  = challenge.to_wav();              // feature: audio
// challenge.save("captcha.svg")?;
```

### Proof-of-Work (`pow`), Interactive Puzzles (`puzzle`) & Optional JWT (`jwt`)

```rust
use captcha_rs::prelude::*;
use std::time::Duration;

let secret = SecretKey::new("server-secret");
let store = InMemoryReplayStore::new(50_000);

// 1. Unified PoW service (or use `PowEngine::issue_altcha` / `verify_altcha_base64` for <altcha-widget>)
let pow_svc = CaptchaService::new(PowEngine::new(50_000), secret.clone()).replay_store(store.clone());
let pow = pow_svc.issue()?;
pow_svc.verify(pow.token(), pow.challenge.solve().unwrap())?;

// 2. Interactive Slider Jigsaw Puzzle (same CaptchaService API!)
let slider_svc = CaptchaService::new(
    SliderEngine::builder().size(300, 150).tolerance(6).dark_mode(true).build(),
    secret.clone(),
).replay_store(store.clone());
let slider = slider_svc.issue()?;
slider_svc.verify(slider.token(), slider.challenge.expected_x() as i32)?;

// 3. Interactive Rotate-to-Upright Puzzle (360° wraparound aware)
let rotate_svc = CaptchaService::new(
    RotateEngine::builder().size(180).tolerance_deg(12).dark_mode(true).build(),
    secret.clone(),
).replay_store(store);
let rotate = rotate_svc.issue()?;
rotate_svc.verify(rotate.token(), rotate.challenge.expected_angle_deg() as i32)?;

// 4. Optional RFC 7519 JWT codec (feature: jwt)
// let jwt_svc = CaptchaService::with_codec(TextEngine::medium(), secret, JwtTokenCodec::new());
```

---

## Cargo Features

| Feature | Default | Capabilities Unlocked |
| :--- | :---: | :--- |
| `text` | Yes | `TextEngine`, `TextChallenge` (lazy `OnceLock`), presets, themes, filters, 3 SIL OFL-1.1 fonts, macros |
| `jpeg` | Yes | `ImageFormat::Jpeg { quality }`, `to_jpeg_bytes`, `to_jpeg_data_uri` |
| `svg` | Yes | Zero-dep pure-Rust vector `<svg>` from font outlines (zero pixel rasterization) |
| `token` | Yes | `CaptchaService`, pure-Rust zero-`ring` `HmacTokenCodec`, `TokenCodec`, sync/async replay protection |
| `png` | No | Lossless PNG encoding (`ImageFormat::Png`, `to_png_bytes`, `to_png_data_uri`) |
| `webp` | No | WebP encoding (`ImageFormat::Webp`, `to_webp_bytes`, `to_webp_data_uri`) |
| `audio` | No | Zero-dep pure-Rust 16 kHz mono 16-bit PCM `WAV` formant audio (`to_wav`, `to_audio_data_uri`) |
| `jwt` | No | Optional RFC 7519 HS256 `JwtTokenCodec` (`jsonwebtoken`) |
| `pow` | No | `PowEngine` + `<altcha-widget>` compatible `AltchaChallenge` / `AltchaSolution` (zero graphics crates) |
| `puzzle` | No | `SliderEngine` jigsaw cutouts & `RotateEngine` circular puzzles |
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
- **[Text, Math, SVG & Audio](docs/text-and-media.md)** — presets, modes, lazy `OnceLock` rendering, formats
- **[Filters, Theming & Fonts](docs/filters-theming-fonts.md)** — palettes, SIL OFL fonts, per-char transforms, custom filters
- **[Stateless Verification](docs/stateless-verification.md)** — `CaptchaService`, HMAC/JWT codecs, sync & async replay stores
- **[Proof-of-Work & Puzzles](docs/pow-and-puzzles.md)** — `PowEngine`, `<altcha-widget>`, `SliderEngine`, `RotateEngine`
- **[Declarative Macros](docs/macros.md)** — `captcha!`, `text_engine!`, `palette!`, `filters!`, `font_pool!`
- **[Web & Client Recipes](docs/web-integration.md)** — Axum, Actix-web, Redis `AsyncReplayStore`, HTML/JS snippets
- **[Architecture & Security](docs/architecture-and-security.md)** — custom `Engine`s, crypto model, DoS bounds, performance
- **[Migration Guide (v0.5 -> v1)](docs/migration.md)** — breaking changes & upgrade mappings
- **For AI Agents**: [`llms.txt`](llms.txt) & **[AI Quick Reference](docs/ai-reference.md)**

---

## License

Licensed under the [MIT License](LICENSE). Bundled fonts (`Liberation Sans/Serif/Mono Bold`) are licensed under the [SIL Open Font License 1.1](fonts/OFL-1.1.txt).

Unless explicitly stated otherwise, any contribution intentionally submitted for inclusion in `captcha-rs` shall be licensed under the MIT License without additional terms or conditions.
