# Architecture, Custom Engines & Security

This document explains `captcha-rs`'s internal layering, how to implement your own `Engine` plugged into `CaptchaService`, the cryptographic threat model, DoS limits, and performance tips.

---

## Module Architecture

```text
src/
├── core/     # Engine trait, SecretKey, ImageFormat, ReplayStore & AsyncReplayStore
├── token/    # TokenCodec trait, HmacTokenCodec (default), JwtTokenCodec (opt-in), CaptchaService
├── text/     # TextEngine, lazy TextChallenge, color/Palette, FontPool, filter/*, render/{raster,svg,audio}
├── pow/      # PowEngine (Engine impl + ALTCHA wire-format helpers)
├── puzzle/   # SliderEngine & RotateEngine (both implement Engine)
├── macros.rs # Zero-proc-macro declarative DSL (captcha!, text_engine!, palette!, filters!, font_pool!)
└── error.rs  # #[non_exhaustive] CaptchaError & VerifyError
```

Key design invariants:
- **`#![forbid(unsafe_code)]`** crate-wide.
- **Zero C dependencies by default**: Only the opt-in `jwt` feature pulls in `jsonwebtoken`/`ring`.
- **Feature isolation**: `--no-default-features` compiles with zero external dependencies; `--no-default-features --features pow` compiles with zero graphics crates.

---

## Implementing a Custom `Engine`

Any custom challenge type (e.g., trivia, emoji picker, custom click puzzle) automatically gets domain-separated signing, expiration, `HmacTokenCodec`/`JwtTokenCodec`, and sync/async replay protection by implementing `Engine`:

```rust
use captcha_rs::prelude::*;
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

struct PinEngine;

impl Engine for PinEngine {
    const DOMAIN: &'static str = "pin-v1";
    type Challenge = String; // prompt shown to user
    type Secret = String;    // expected PIN
    type Response<'a> = &'a str;

    fn create(&self) -> Result<(Self::Challenge, Self::Secret), CaptchaError> {
        Ok(("Enter the 4-digit code: 4242".into(), "4242".into()))
    }

    fn seal(&self, secret: &Self::Secret, key: &SecretKey, jti: &[u8; 16]) -> Vec<u8> {
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
        mac.update(Self::DOMAIN.as_bytes());
        mac.update(jti);
        mac.update(secret.as_bytes());
        mac.finalize().into_bytes().to_vec()
    }

    fn verify_sealed(
        &self,
        sealed: &[u8],
        response: Self::Response<'_>,
        key: &SecretKey,
        jti: &[u8; 16],
    ) -> Result<(), VerifyError> {
        let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).unwrap();
        mac.update(Self::DOMAIN.as_bytes());
        mac.update(jti);
        mac.update(response.trim().as_bytes());
        let expected = mac.finalize().into_bytes();
        if bool::from(sealed.ct_eq(&expected)) {
            Ok(())
        } else {
            Err(VerifyError::WrongSolution)
        }
    }
}

let service = CaptchaService::new(PinEngine, SecretKey::new("server-secret"))
    .replay_store(InMemoryReplayStore::new(1_000));

let issued = service.issue().unwrap();
assert_eq!(service.verify(issued.token(), "0000"), Err(VerifyError::WrongSolution));
assert_eq!(service.verify(issued.token(), "4242"), Ok(()));
assert_eq!(service.verify(issued.token(), "4242"), Err(VerifyError::Replayed));
```

---

## Security & Cryptographic Properties

| Property | Implementation |
| :--- | :--- |
| **Secret Isolation & Wiping** | `SecretKey` redacts bytes in `Debug`, wipes backing memory on drop, and derives separate SHA-256 domain keys for answer sealing, puzzle masking, outer token MAC, and JWT signing |
| **Confidential Sealed Targets** | `TextEngine` HMACs answers with per-token 128-bit `jti`; `SliderEngine` and `RotateEngine` encrypt `(target, tolerance)` with a per-token `(domain, key, jti)` keystream (encrypt-then-MAC) |
| **Cross-Engine Isolation** | `E::DOMAIN` is authenticated inside every token; submitting a `slider-v1` token to a `text-v1` service returns `VerifyError::DomainMismatch` |
| **Constant-Time Checks** | Outer MACs, answer digests, PoW proofs, and field hashes compare with `subtle::ConstantTimeEq` |
| **Strict Expiration & WASM Clocks** | Default `leeway = Duration::ZERO`; explicit `issue_at` / `verify_at` / `verify_at_async` avoid `SystemTime::now()` on `wasm32-unknown-unknown` |
| **Fail-Closed Replay Protection** | `ReplayStore` / `AsyncReplayStore` burn `"{DOMAIN}:{jti}"` (optionally on first attempt via `.consume_on_attempt(true)`); `InMemoryReplayStore` uses an `O(log n)` min-heap for TTL expiry and fails closed with `VerifyError::ReplayStoreError` instead of evicting live tokens |
| **Hardened Vector SVG** | `to_svg()` bakes rotation, skew, translation, and wave warps directly into `<path>` coordinates (no `transform` attributes), warps ghost grids, and shuffles DOM path order |
| **Zero-Downtime Key Rotation** | `CaptchaService::fallback_secret` / `fallback_secrets` allow verifying in-flight tokens signed with rotated keys (max 8 fallback keys) |
| **DoS Clamping** | Every visual/PoW/puzzle parameter is clamped before allocation |

### DoS Clamping Bounds

| Parameter | Clamped Range |
| :--- | :--- |
| `TextEngineBuilder::length` / `text` | `1..=32` chars |
| `TextEngineBuilder::width` / `height` | `30..=2000` / `20..=2000` px |
| `complexity` | `1..=10` |
| `distortion` / `interference_lines` / `interference_ellipses` | `0..=100` |
| `dots` | `0..=500` |
| `char_rotation` / `char_skew` / `char_scale_jitter` | `0..=60°` / `0..=0.6` / `0..=0.45` |
| `char_offset_jitter` / `char_overlap` | `0..=30` px / `-20..=20` px |
| Custom `filters` | max `32` per engine |
| `PowEngine::new(max_number)` | `10..=10_000_000` |
| `SliderBuilder` `width` / `height` / `piece_size` / `tolerance` / `decoys` | `120..=1200` / `80..=800` / `24..=120` / `1..=30` / `0..=3` |
| `SliderBuilder::backgrounds` / `RotateBuilder::images` | max `64` images per pool |
| `RotateBuilder` `size` / `tolerance_deg` | `80..=600` / `2..=45°` |
| `CaptchaService::fallback_secrets` | max `8` fallback keys |
| `InMemoryReplayStore::new(max_entries)` | minimum `16`, fail-closed when full of unexpired entries |

---

## Performance Guidance

1. **Prefer SVG when possible**: `TextChallenge::to_svg()` skips rasterization completely (~**82 µs** render / **~90 µs** full `CaptchaService::issue()` + SVG, >11,000 req/s on 1 core) and produces razor-sharp HiDPI graphics.
2. **Reuse `TextEngine` and `CaptchaService`**: Build once at startup and `.clone()` across handlers (backed by `Arc`).
3. **Choose the right preset**: `Difficulty::Medium` is the sweet spot (~2.89 ms end-to-end JPEG, ~90 µs SVG). Use `Difficulty::Minimal` (~444 µs raster) for high-volume tests or ultra-low-latency raster workloads.
4. **Offload heavy raster builds on async runtimes**: If serving thousands of concurrent `Hard`/`Extreme` raster JPEG/PNG requests per second on Tokio, wrap `to_jpeg_data_uri(...)` inside `tokio::task::spawn_blocking`.
