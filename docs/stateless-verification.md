# Stateless Verification & Replay Stores

`CaptchaService<E, C>` (`feature = "token"`, enabled by default) provides unified, stateless, domain-separated token signing and verification across every `Engine`.

---

## How `CaptchaService` Works

1. **`issue()`** calls `engine.create()`, generates a random 128-bit `jti` nonce, seals the secret via `engine.seal(&secret, &key, &jti)`, and signs `(exp, jti, E::DOMAIN, sealed)` using the configured `TokenCodec`.
2. **`verify(token, response)`** authenticates the signature first (constant-time), verifies `E::DOMAIN` matches (returning `VerifyError::DomainMismatch` if a token from another engine is replayed), enforces `now <= exp + leeway`, delegates answer checking to `engine.verify_sealed(...)`, and finally burns `"{DOMAIN}:{jti}"` in the replay store.

> **Important:** Tokens are only burned in the replay store **after** signature, domain, expiry, and answer checks succeed — or you can track failed attempts separately via rate limiting.

---

## Pure-Rust Default Codec (`HmacTokenCodec`) vs. Optional JWT (`JwtTokenCodec`)

### Default: `HmacTokenCodec` (Recommended)
- **100% pure Rust** (`sha2` + `hmac` + `subtle`), zero C dependencies, zero `ring`, WASM-ready.
- Wire format: `v1.<base64url(exp_u64_be || jti_16 || dom_len_u16_be || domain || sealed)>.<base64url(hmac_sha256)>`.
- Uses domain-separated key derivation (`SHA-256("captcha-rs:token:hmac-outer:v1\0" || secret)`) so answer MAC keys and outer token signing keys are cryptographically independent.

### Optional: `JwtTokenCodec` (`feature = "jwt"`)
If your ecosystem expects standard RFC 7519 HS256 JWTs, pass `JwtTokenCodec::new()` to `CaptchaService::with_codec`:

```rust
#[cfg(feature = "jwt")]
{
    use captcha_rs::prelude::*;
    use std::time::Duration;

    let service = CaptchaService::with_codec(
        TextEngine::medium(),
        SecretKey::new("server-secret"),
        JwtTokenCodec::new(),
    )
    .ttl(Duration::from_secs(300))
    .replay_store(InMemoryReplayStore::new(50_000));

    let issued = service.issue().unwrap();
    let answer = issued.challenge.answer().to_owned();
    service.verify(issued.token(), &answer).unwrap();
}
```

### Custom `TokenCodec`
You can plug in any signing scheme (e.g., Ed25519, PASETO, KMS-backed keys) by implementing `TokenCodec`:

```rust
use captcha_rs::prelude::*;
use captcha_rs::TokenPayload;

struct CustomCodec;

impl TokenCodec for CustomCodec {
    fn encode(
        &self,
        key: &SecretKey,
        domain: &str,
        exp: u64,
        jti: &[u8; 16],
        sealed: &[u8],
    ) -> Result<String, CaptchaError> {
        HmacTokenCodec::new().encode(key, domain, exp, jti, sealed)
    }

    fn decode(
        &self,
        key: &SecretKey,
        expected_domain: &str,
        token: &str,
        leeway_secs: u64,
    ) -> Result<TokenPayload, VerifyError> {
        HmacTokenCodec::new().decode(key, expected_domain, token, leeway_secs)
    }
}

let service = CaptchaService::with_codec(TextEngine::easy(), "secret", CustomCodec);
let issued = service.issue().unwrap();
let ans = issued.challenge.answer().to_owned();
service.verify(issued.token(), &ans).unwrap();
```

---

## Single-Use Replay Protection (Sync & Async)

Without a replay store, a solved `(token, answer)` pair can be resubmitted until `exp` passes.

### Single-Instance Servers: `InMemoryReplayStore`
Bounded capacity (`max_entries`, minimum 16) with automatic TTL eviction so memory stays strictly capped under load:

```rust
use captcha_rs::prelude::*;

let store = InMemoryReplayStore::new(100_000);
let service = CaptchaService::new(TextEngine::medium(), "server-secret")
    .replay_store(store.clone());

let issued = service.issue().unwrap();
let answer = issued.challenge.answer().to_owned();
assert_eq!(service.verify(issued.token(), &answer), Ok(()));
assert_eq!(service.verify(issued.token(), &answer), Err(VerifyError::Replayed));
```

### Multi-Instance / Distributed Backends: `AsyncReplayStore`
Implement the single-method `AsyncReplayStore` trait (zero external runtime dependencies) and call `service.verify_async(token, response, &store).await`. See **[Web Framework & Client Recipes](web-integration.md)** for a complete Redis `SET NX EX` implementation.

---

## Handling `VerifyError` in HTTP APIs

Every verification failure maps cleanly to an HTTP status and user action:

| `VerifyError` | Recommended HTTP Status | Meaning / User Action |
| :--- | :---: | :--- |
| `WrongSolution` | `400 Bad Request` | Incorrect input; prompt user to retry or refresh |
| `Expired` | `400 Bad Request` / `410 Gone` | Challenge timed out; fetch a fresh challenge |
| `Replayed` | `409 Conflict` / `400 Bad Request` | Token already used; fetch a fresh challenge |
| `InvalidToken` | `400 Bad Request` | Malformed token string |
| `InvalidSignature` | `401 Unauthorized` / `400 Bad Request` | Tampered token or rotated secret mismatch |
| `DomainMismatch` | `400 Bad Request` | Token from a different engine (e.g., slider token sent to text route) |
| `MalformedPayload` | `400 Bad Request` | Corrupted token payload |
| `ClockError` | `500 Internal Server Error` | Server system clock misconfigured before Unix epoch |

---

## Clock Skew & Secret Hygiene

- **`SecretKey`**: Load from an environment variable or secret manager (`>= 32` random bytes). Its `Debug` impl always prints `SecretKey([REDACTED])` so secrets never leak in logs.
- **`leeway`**: Defaults to `Duration::ZERO` (strict). In multi-node clusters with slight NTP drift, set `.leeway(Duration::from_secs(5))`.
