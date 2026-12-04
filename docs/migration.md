# Migration Guide (`v0.5` -> `v1`)

`v1` is a clean-break redesign that unifies visual text/math CAPTCHAs, Proof-of-Work, and interactive puzzles behind `Engine` and `CaptchaService`, makes raster rendering lazy, uses `Result` everywhere, and switches default stateless auth to pure-Rust HMAC-SHA256.

---

## Quick Mapping Table

| `v0.5.x` | `v1` Replacement |
| :--- | :--- |
| `CaptchaBuilder::new().length(5).build()` | `TextEngine::builder().length(5).generate()` *(or `captcha!(Medium)`)* |
| `CaptchaBuilder::new()` *(upright, un-distorted)* | `TextEngine::minimal()` *(or `TextEngine::medium()` for secure defaults)* |
| `captcha.text` | `challenge.answer()` *(and `challenge.prompt()` for Math mode)* |
| `captcha.image` | `challenge.to_image()` *(lazily rendered & cached)* |
| `captcha.dark_mode` | `challenge.is_dark()` |
| `.compression(40)` + `captcha.to_base64()` | `challenge.to_jpeg_data_uri(40)?` *(or `to_data_uri(ImageFormat::jpeg(40))?`)* |
| `features = ["stateless"]` | Enabled by default via `token` (`HmacTokenCodec`); enable `jwt` for `JwtTokenCodec` |
| `captcha.as_token(secret, 300)` | `service.issue()?.token` |
| `captcha.as_tuple(secret, 300)` | `let issued = service.issue()?; (issued.challenge.to_jpeg_data_uri(80)?, issued.token)` |
| `captcha_rs::verify(&token, &input, secret)` -> `Option<bool>` | `service.verify(&token, &input)` -> `Result<(), VerifyError>` |

---

## Before & After Examples

### 1. Basic Generation

**Before (`v0.5`):**
```rust,ignore
use captcha_rs::CaptchaBuilder;

let captcha = CaptchaBuilder::new()
    .length(5)
    .width(130)
    .height(40)
    .dark_mode(true)
    .compression(40)
    .build();

let text = captcha.text;
let img_uri = captcha.to_base64();
```

**After (`v1`):**
```rust
use captcha_rs::prelude::*;

let engine = TextEngine::preset(Difficulty::Medium)
    .dark_mode(true)
    .build();

let challenge = engine.generate();
let answer = challenge.answer();
let img_uri = challenge.to_jpeg_data_uri(80).unwrap();
assert_eq!(answer.len(), 5);
assert!(img_uri.starts_with("data:image/jpeg;base64,"));
```

### 2. Stateless Verification

**Before (`v0.5`):**
```rust,ignore
use captcha_rs::{CaptchaBuilder, verify};

let captcha = CaptchaBuilder::new().length(5).build();
let (img_uri, token) = captcha.as_tuple("secret", 300).unwrap();
let ok = verify(&token, &user_input, "secret").unwrap_or(false);
```

**After (`v1`):**
```rust
use captcha_rs::prelude::*;
use std::time::Duration;

let service = CaptchaService::new(TextEngine::medium(), SecretKey::new("secret"))
    .ttl(Duration::from_secs(300))
    .replay_store(InMemoryReplayStore::new(100_000));

let issued = service.issue().unwrap();
let img_uri = issued.challenge.to_jpeg_data_uri(80).unwrap();
let answer = issued.challenge.answer().to_owned();
assert!(img_uri.starts_with("data:image/jpeg;base64,"));

// Typed errors + single-use replay protection
service.verify(issued.token(), &answer).unwrap();
```

### 3. Keeping RFC 7519 JWT Tokens

If downstream systems require standard JWT tokens, enable `features = ["jwt"]` and construct `CaptchaService::with_codec(..., JwtTokenCodec::new())`. Note that `v0.5` unsalted JWT tokens are no longer accepted in `v1` — expire or rotate active sessions during upgrade.
