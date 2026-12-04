# `captcha-rs` AI Agent & Developer Quick Reference

Single-file high-density contract for writing accurate, idiomatic `captcha-rs` code without guessing imports, Cargo feature flags, or security patterns.

---

## 1. Cargo Features & Imports

Default features: `default = ["text", "jpeg", "svg", "token"]` (100% pure Rust, zero C/`-sys`/`ring`, WASM-ready, `#![forbid(unsafe_code)]`).

| Feature | Implies | Unlocks |
| :--- | :--- | :--- |
| `text` *(default)* | `rand`, `base64`, `image`, `imageproc`, `ab_glyph` | `TextEngine`, `TextEngineBuilder`, `TextChallenge`, `Difficulty`, `ChallengeMode`, `Theme`, `Palette`, `Color`, `FontPool`, `Filter`s, macros |
| `jpeg` *(default)* | `image/jpeg` | `ImageFormat::Jpeg { quality }`, `to_jpeg_bytes`, `to_jpeg_data_uri` |
| `svg` *(default)* | `text` | `TextChallenge::to_svg`, `to_svg_data_uri` (zero rasterization) |
| `token` *(default)* | `rand`, `base64`, `sha2`, `hmac`, `subtle` | `CaptchaService`, `HmacTokenCodec`, `TokenCodec`, `IssuedChallenge` |
| `png` | `image/png` | `ImageFormat::Png`, `to_png_bytes`, `to_png_data_uri` |
| `webp` | `image/webp` | `ImageFormat::Webp`, `to_webp_bytes`, `to_webp_data_uri` |
| `audio` | `text` | `TextChallenge::to_wav`, `to_audio_data_uri` (zero rasterization) |
| `jwt` | `token`, `jsonwebtoken`, `serde` | `JwtTokenCodec` (pulls in `ring` -> requires C compiler on native targets; avoid on `wasm32`) |
| `pow` | `token`, `serde`, `serde_json` | `PowEngine`, `PowChallenge`, `AltchaChallenge`, `AltchaSolution` (zero graphics crates when `default-features = false`) |
| `puzzle` | `rand`, `base64`, `image`, `token` | `SliderEngine`, `SliderChallenge`, `RotateEngine`, `RotateChallenge` |
| `serde` | `dep:serde` | `Serialize`/`Deserialize` on `ImageFormat`, `Difficulty`, `ChallengeMode`, `Color`, `GlyphTransform` |
| `full` | all above | Everything |

Preferred import:

```rust
use captcha_rs::prelude::*;
```

---

## 2. Core Types & Exact Signatures

### Unified Service (`feature = "token"`)

```rust,ignore
// All engines implement `Engine: Send + Sync` with a unique `const DOMAIN: &'static str`.
// Tokens are domain-bound: submitting a Slider token to a Text service returns `Err(VerifyError::DomainMismatch)`.

CaptchaService::new(engine: E, secret: impl Into<SecretKey>) -> CaptchaService<E, HmacTokenCodec>
CaptchaService::with_codec(engine: E, secret: impl Into<SecretKey>, codec: C) -> CaptchaService<E, C>

// Builder methods (all #[must_use], Clone + Send + Sync):
.ttl(Duration)                                    // default: 300s
.leeway(Duration)                                 // default: 0s (strict)
.fallback_secret(impl Into<SecretKey>)            // zero-downtime key rotation (max 8)
.fallback_secrets(impl IntoIterator<Item = K>)
.consume_on_attempt(bool)                         // burn jti on first attempt (recommended for Slider/Rotate/Math)
.replay_store(impl ReplayStore + 'static)         // e.g., InMemoryReplayStore::new(100_000)
.shared_replay_store(Arc<dyn ReplayStore>)

// Operations:
.engine() -> &E
.issue() -> Result<IssuedChallenge<E::Challenge>, CaptchaError>
.issue_with_ttl(Duration) -> Result<IssuedChallenge<E::Challenge>, CaptchaError>
.issue_at(now_unix: u64, ttl: Duration) -> Result<IssuedChallenge<E::Challenge>, CaptchaError> // WASM-safe clock
.verify(token: &str, response: E::Response<'_>) -> Result<(), VerifyError>
.verify_at(token: &str, response: E::Response<'_>, now_unix: u64) -> Result<(), VerifyError>
.verify_async(token: &str, response: E::Response<'_>, store: &(impl AsyncReplayStore + ?Sized)) -> Future<Output = Result<(), VerifyError>>
.verify_at_async(token: &str, response: E::Response<'_>, now_unix: u64, store: &(impl AsyncReplayStore + ?Sized)) -> Future<Output = Result<(), VerifyError>>
```

`IssuedChallenge<Ch>`: fields `pub challenge: Ch`, `pub token: String`, `pub expires_at: u64`; methods `.token() -> &str`, `.into_parts() -> (Ch, String)`.

### Replay Stores & Secret Key (always available)

```rust,ignore
SecretKey::new(impl AsRef<[u8]>) // Clone, zeroed on drop, Debug prints "SecretKey([REDACTED])"; From<&str|String|&[u8]|Vec<u8>>

pub trait ReplayStore: Send + Sync {
    fn consume(&self, token_id: &str, expires_at_unix: u64) -> bool; // true = first use, false = replay
    fn try_consume(&self, token_id: &str, expires_at_unix: u64) -> Result<bool, String>; // default delegates to consume
    fn try_consume_at(&self, token_id: &str, expires_at_unix: u64, now_unix: u64) -> Result<bool, String>;
}
pub trait AsyncReplayStore: Send + Sync {
    fn consume_async<'a>(&'a self, token_id: &'a str, expires_at_unix: u64) -> ReplayFuture<'a>;
    fn try_consume_async<'a>(&'a self, token_id: &'a str, expires_at_unix: u64) -> ReplayResultFuture<'a>;
    fn try_consume_at_async<'a>(&'a self, token_id: &'a str, expires_at_unix: u64, now_unix: u64) -> ReplayResultFuture<'a>;
}

InMemoryReplayStore::new(max_entries: usize) // O(log n) min-heap expiry, fail-closed capacity, implements BOTH ReplayStore and AsyncReplayStore
```

### Errors (`#[non_exhaustive]`)

- `CaptchaError`: `InvalidFont(String)`, `EmptyFontPool`, `Encoding(String)`, `Io(String)`, `UnsupportedFormat(&'static str)`, `InvalidParameter(&'static str)`, `ClockError`.
- `VerifyError`: `InvalidToken`, `InvalidSignature`, `DomainMismatch`, `Expired`, `Replayed`, `WrongSolution`, `MalformedPayload`, `ClockError`, `ReplayStoreError(String)`.

### Text & Math Engine (`feature = "text"`)

```rust,ignore
// Constructors (all Clone + Send + Sync; default = Difficulty::Medium):
TextEngine::default() | TextEngine::minimal() | TextEngine::easy() | TextEngine::medium() | TextEngine::hard() | TextEngine::extreme()
TextEngine::builder() -> TextEngineBuilder
TextEngine::preset(Difficulty) -> TextEngineBuilder

// TextEngine methods:
.generate() -> TextChallenge               // infallible, < 1 us (lazy!)
.generate_with_seed(u64) -> TextChallenge  // deterministic

// Engine::Response<'a> = &'a str (trimmed; case-insensitive unless `.case_sensitive(true)`)
```

`TextChallenge` methods (lazy `OnceLock` raster cache):
- Metadata: `.answer() -> &str`, `.prompt() -> &str`, `.width() -> u32`, `.height() -> u32`, `.is_dark() -> bool`, `.matches(&str) -> bool`
- Zero-raster outputs: `.to_svg() -> String` (`svg`, baked transforms + shuffled DOM), `.to_svg_data_uri() -> String` (`svg`), `.to_wav() -> Vec<u8>` (`audio`), `.to_wav_with(&dyn AudioVoice) -> Vec<u8>` (`audio`), `.to_audio_data_uri() -> String` (`audio`), `.to_audio_data_uri_with(&dyn AudioVoice) -> String` (`audio`)
- Lazy raster outputs: `.to_image() -> &DynamicImage`, `.into_image() -> DynamicImage`, `.to_bytes(ImageFormat) -> Result<Vec<u8>, CaptchaError>`, `.to_data_uri(ImageFormat) -> Result<String, CaptchaError>`, `.to_jpeg_bytes(u8)`, `.to_jpeg_data_uri(u8)`, `.to_png_bytes()`, `.to_png_data_uri()`, `.to_webp_bytes()`, `.to_webp_data_uri()`, `.save(impl AsRef<Path>) -> Result<(), CaptchaError>`

`ImageFormat`: `ImageFormat::Jpeg { quality: u8 }` (or `ImageFormat::jpeg(80)`, `ImageFormat::jpeg_default()`), `ImageFormat::Png`, `ImageFormat::Webp`.

### Proof-of-Work Engine (`feature = "pow"`)

```rust,ignore
PowEngine::new(max_number: u64).with_algorithm(PowAlgorithm::Sha256 | Sha384 | Sha512) // clamped 10..=10_000_000; Default = 50_000
// Unified mode: Engine::Response<'a> = u64 (nonce); PowChallenge::solve() -> Option<u64>
// ALTCHA drop-in mode (plus timestamp-explicit `*_at` variants for WASM):
engine.issue_altcha(&secret, ttl) -> Result<AltchaChallenge, CaptchaError>
AltchaChallenge::solve() -> Option<AltchaSolution>
AltchaSolution::from_base64(&str) -> Result<Self, VerifyError>
AltchaSolution::to_base64(&self) -> Result<String, CaptchaError>
PowEngine::verify_altcha(&secret, &solution, leeway, Option<&dyn ReplayStore>) -> Result<(), VerifyError>
PowEngine::verify_altcha_base64(&secret, encoded, leeway, Option<&dyn ReplayStore>) -> Result<(), VerifyError>
PowEngine::verify_altcha_base64_async(&secret, encoded, leeway, &async_store).await -> Result<(), VerifyError>
PowEngine::verify_fields_hash(&[&str], expected_hex, PowAlgorithm) -> Result<(), VerifyError>
```

### Interactive Puzzles (`feature = "puzzle"`)

```rust,ignore
// SliderEngine (Engine::Response<'a> = i32 submitted_x; encrypted sealed target; randomized jigsaw edges):
SliderEngine::builder().size(300, 150).piece_size(44).tolerance(6).decoys(1).backgrounds(pool).dark_mode(true).build()
// SliderChallenge: .background(), .piece(), .y(), .expected_x() [SERVER ONLY!], .tolerance(),
//                  .background_bytes(fmt), .background_data_uri(fmt), .piece_bytes(fmt), .piece_data_uri(fmt)

// RotateEngine (Engine::Response<'a> = i32 submitted_angle_deg; encrypted sealed target; 360-deg wraparound aware):
RotateEngine::builder().size(180).tolerance_deg(12).images(pool).dark_mode(true).build()
// RotateChallenge: .image(), .expected_angle_deg() [SERVER ONLY!], .tolerance_deg(),
//                  .to_bytes(fmt), .to_data_uri(fmt)
```

---

## 3. Canonical Minimal Patterns

### Pattern A: Production Text/SVG Service (Sync or Async)

```rust
use captcha_rs::prelude::*;
use std::time::Duration;

let service = CaptchaService::new(TextEngine::medium(), SecretKey::new("32-byte-secret-from-env"))
    .ttl(Duration::from_secs(300))
    .replay_store(InMemoryReplayStore::new(100_000));

// Issue (never send `issued.challenge.answer()` to client!)
let issued = service.issue().unwrap();
let svg = issued.challenge.to_svg();
let token = issued.token();

// Verify
assert!(svg.starts_with("<svg "));
let answer = issued.challenge.answer().to_owned();
service.verify(token, &answer).unwrap();
```

### Pattern B: Declarative Macros (`feature = "text"`)

```rust
use captcha_rs::prelude::*;

const CUSTOM: Palette = palette! {
    bg: "#0f172a",
    gradient: "#1e293b",
    fg: ["#38bdf8", "#a78bfa", "#34d399"],
    shadow: "#020617",
};

let engine = text_engine! {
    preset: Hard,
    size: (220, 75),
    palette: CUSTOM,
    mode: ChallengeMode::Math,
    filters: [GhostGrid::new(14), Elastic::default()],
};
let challenge = engine.generate();
assert!(challenge.prompt().ends_with("=?"));
```

### Pattern C: Slider & Rotate Puzzles via `CaptchaService` (`feature = "puzzle"`)

```rust
#[cfg(all(feature = "puzzle", feature = "png"))]
{
    use captcha_rs::prelude::*;

    let secret = SecretKey::new("server-secret");
    let store = InMemoryReplayStore::new(50_000);
    let svc = CaptchaService::new(
        SliderEngine::builder().size(300, 150).tolerance(6).dark_mode(true).build(),
        secret,
    )
    .replay_store(store);

    let issued = svc.issue().unwrap();
    let _bg = issued.challenge.background_data_uri(ImageFormat::Png).unwrap();
    let _piece = issued.challenge.piece_data_uri(ImageFormat::Png).unwrap();
    let _y = issued.challenge.y();
    let target_x = issued.challenge.expected_x() as i32; // never send to client!
    svc.verify(issued.token(), target_x).unwrap();
}
```

---

## 4. Critical Anti-Patterns (Avoid These!)

1. **NEVER leak answers to the client**: Do not serialize `TextChallenge::answer()`, `SliderChallenge::expected_x()`, or `RotateChallenge::expected_angle_deg()` in HTTP responses. Only send the rendered media (`to_svg()`, `to_jpeg_data_uri(80)`, `background_data_uri(...)`, `piece_data_uri(...)`, `y()`) and `issued.token()`.
2. **NEVER rebuild `TextEngine` or `CaptchaService` per HTTP request**: Construct once at startup and share via `.clone()` (cheap `Arc` clones) across Axum `State` / Actix `Data`.
3. **NEVER omit replay protection in production**: Always attach `.replay_store(InMemoryReplayStore::new(...))` for single-node apps or pass an `AsyncReplayStore` (e.g., Redis `SET NX EX`) to `.verify_async(...)` for multi-node deployments.
4. **NEVER send `ImageFormat::Jpeg` for transparent puzzle pieces**: `SliderChallenge::piece()` and `RotateChallenge::image()` have alpha transparency — encode them with `ImageFormat::Png` or `ImageFormat::Webp`, not JPEG.
5. **NEVER enable `jwt` on `wasm32` targets**: `jwt` pulls in `jsonwebtoken`/`ring` (C/asm). Use the default pure-Rust `HmacTokenCodec` for WASM and edge runtimes.
6. **NEVER confuse `prompt()` and `answer()` in `ChallengeMode::Math`**: `prompt()` is `"8+11=?"`, while `answer()` is `"19"`. Verify against user input matching `answer()`.
7. **NEVER use legacy `v0.5` types**: `CaptchaBuilder`, `Captcha`, `as_token`, `as_tuple`, and `captcha_rs::verify` were removed in v1. Always use `TextEngine` / `CaptchaService`.
