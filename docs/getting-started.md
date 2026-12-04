# Getting Started

This guide walks through installing `captcha-rs`, picking the right Cargo features, and issuing and verifying your first replay-protected CAPTCHA.

---

## Requirements

- **Rust**: Edition 2024 (**Rust 1.88+**).
- **System dependencies**: **None** for default features (`text`, `jpeg`, `svg`, `token`) and all pure-Rust optional features (`png`, `webp`, `audio`, `pow`, `puzzle`). Zero C libraries, zero OpenSSL, zero system fonts required (3 SIL OFL-1.1 Liberation fonts are embedded).
- **Async runtime**: **None required.** Works identically in synchronous apps and any async runtime (Tokio, async-std, smol).
- **Note on `jwt` feature**: Only the opt-in `jwt` feature depends on `jsonwebtoken` (`ring`), which requires a C compiler on native targets. Stick to the default `HmacTokenCodec` for pure-Rust builds and `wasm32`.

---

## Installation

```bash
# Default: Text/Math + JPEG + zero-raster SVG + pure-Rust HMAC tokens
cargo add captcha-rs

# Enable everything (PNG, WebP, Audio WAV, JWT, PoW, Slider/Rotate puzzles, Serde)
cargo add captcha-rs --features full

# Invisible Proof-of-Work only (zero graphics crates compiled)
cargo add captcha-rs --no-default-features --features pow
```

Or in `Cargo.toml`:

```toml
[dependencies]
captcha-rs = "1"
```

---

## Your First CAPTCHA (Issue & Verify)

The recommended production pattern pairs an engine (such as `TextEngine::medium()`) with `CaptchaService` and a `ReplayStore`:

```rust
use captcha_rs::prelude::*;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Construct once at startup and clone cheaply across worker threads
    let service = CaptchaService::new(
        TextEngine::medium(),
        SecretKey::new("replace-with-32-byte-env-secret"),
    )
    .ttl(Duration::from_secs(300))
    .replay_store(InMemoryReplayStore::new(100_000));

    // 2. Issue a challenge (lazy: no pixels rasterized yet!)
    let issued = service.issue()?;

    // Choose the output format your frontend prefers:
    let svg = issued.challenge.to_svg();                      // zero pixel rasterization
    let jpeg_uri = issued.challenge.to_jpeg_data_uri(80)?;    // lazily rasterized & cached
    assert!(svg.starts_with("<svg "));
    assert!(jpeg_uri.starts_with("data:image/jpeg;base64,"));

    // Send `svg` (or `jpeg_uri`) and `issued.token()` to the client.
    // NEVER send `issued.challenge.answer()` to the client!

    // 3. Verify the user's submission on your POST endpoint
    let user_input = issued.challenge.answer().to_lowercase(); // case-insensitive by default
    service.verify(issued.token(), &user_input)?;

    // 4. Subsequent submissions of the same token are rejected as replays
    assert_eq!(
        service.verify(issued.token(), &user_input),
        Err(VerifyError::Replayed)
    );
    Ok(())
}
```

---

## Standalone Usage (Server-Side Sessions)

If you already manage session state (e.g., an encrypted session cookie or server-side store) and do not need stateless tokens, every engine works standalone without `CaptchaService`:

```rust
use captcha_rs::prelude::*;

let engine = TextEngine::preset(Difficulty::Medium)
    .dark_mode(true)
    .build();

let challenge = engine.generate();
// Store `challenge.answer()` in your session and send `challenge.to_svg()` or `challenge.to_jpeg_data_uri(80)`
assert!(challenge.matches(challenge.answer()));
```

---

## Choosing a Feature Profile

| Use Case | Recommended Cargo Features |
| :--- | :--- |
| Standard web app (SVG / JPEG + stateless auth) | *(default)* — `text`, `jpeg`, `svg`, `token` |
| Accessible visual + audio CAPTCHA | `default` + `audio` |
| Lossless PNG or WebP images | `default` + `png` or `webp` |
| Invisible frictionless bot defense (ALTCHA) | `default-features = false`, `features = ["pow"]` |
| Interactive slider / rotate puzzles | `default-features = false`, `features = ["puzzle", "png"]` |
| Progressive escalation (PoW + visual fallback) | `features = ["text", "svg", "audio", "pow", "token"]` |
| Existing JWT-based infrastructure | `default` + `jwt` |

---

## Next Steps

- Customize visuals and formats in **[Text, Math, SVG & Audio](text-and-media.md)**.
- Add custom themes, fonts, and filters in **[Filters, Theming & Fonts](filters-theming-fonts.md)**.
- Wire into Axum, Actix-web, and Redis in **[Web Framework & Client Recipes](web-integration.md)**.
