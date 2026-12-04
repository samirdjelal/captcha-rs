# Proof-of-Work & Interactive Puzzles

Beyond traditional distorted text, `captcha-rs` provides invisible Key-Derivation-Function Proof-of-Work v2 (`pow`), optional memory-hard `Argon2id` / `Scrypt` KDFs (`pow-argon2`, `pow-scrypt`), legacy SHA Proof-of-Work, and interactive Slider & Rotate visual puzzles (`puzzle`) — all using the exact same `CaptchaService` and `ReplayStore` abstractions.

---

## 1. KDF Proof-of-Work v2 (`KdfPowEngine`, `feature = "pow"`)

`KdfPowEngine` powers invisible browser challenges without visual friction or third-party tracking. When enabled with `default-features = false, features = ["pow"]`, **zero graphics crates** are compiled.

### Two Effort Modes

1. **`EffortMode::Deterministic` (Default)**: Server samples a random `counter` once during issuance (`1 KDF`), embeds the derived `keyPrefix` plus an HMAC `keySignature` over raw derived bytes, and verifies submissions in **0 KDF calls on the server** using `subtle::ConstantTimeEq`.
2. **`EffortMode::Probabilistic`**: Server creates challenges in **0 KDF calls** with a configurable target prefix (e.g., `"00"`), the client searches counters until the derived key begins with `keyPrefix`, and the server verifies in `1 KDF`.

### Supported Algorithms

| `KdfAlgorithm` Variant | Canonical Wire Name | Feature Gate | Notes |
| :--- | :--- | :--- | :--- |
| `Pbkdf2Sha256` *(default)* | `"PBKDF2/SHA-256"` | `pow` | Recommended; hardware-accelerated in WebCrypto (`crypto.subtle`) |
| `Pbkdf2Sha384` / `Pbkdf2Sha512` | `"PBKDF2/SHA-384"`, `"PBKDF2/SHA-512"` | `pow` | Stronger PBKDF2-HMAC variants |
| `Sha256` / `Sha384` / `Sha512` | `"SHA-256"`, `"SHA-384"`, `"SHA-512"` | `pow` | Chained iterative digests (`cost` rounds) |
| `Argon2id` | `"ARGON2ID"` | `pow-argon2` | Pure-Rust RFC 9106 memory-hard KDF (`1024..=65_536` KiB) |
| `Scrypt` | `"SCRYPT"` | `pow-scrypt` | Pure-Rust memory-hard KDF (`cost = N` power of 2 in `1024..=65_536`) |

### Mode A: Unified `CaptchaService<KdfPowEngine>` (`DOMAIN = "pow-v2"`)

```rust
#[cfg(feature = "pow")]
{
    use captcha_rs::prelude::*;

    let service = captcha_service! {
        engine: pow_engine!(Pbkdf2Sha256, cost: 500, max_counter: 25),
        secret: "server-secret",
        ttl_secs: 120,
        replay_capacity: 50_000,
    };

    // Issue challenge + signed token (send `issued.challenge` and `issued.token()` to client)
    let issued = service.issue().unwrap();

    // Client searches counter with 4-byte big-endian Uint32 counter encoding
    let solution = issued.challenge.solve().expect("solution exists");

    // Server verifies in 0 KDF calls (deterministic HMAC seal) + single-use replay check
    service.verify(issued.token(), &solution).unwrap();
    assert_eq!(service.verify(issued.token(), &solution), Err(VerifyError::Replayed));
}
```

### Mode B: Self-Signed JSON Wire Format (Standalone / Stateless JS Clients)

When integrating directly with a vanilla JavaScript WebCrypto solver (see **[Web Framework & Client Recipes](web-integration.md)**) without wrapping in a separate outer token, use `issue_signed` and `verify_base64` / `verify_base64_async`:

```rust
#[cfg(feature = "pow")]
{
    use captcha_rs::prelude::*;
    use std::time::Duration;

    let secret = SecretKey::new("server-secret");
    let store = InMemoryReplayStore::new(50_000);
    let engine = pow_engine!(Pbkdf2Sha256, cost: 500, max_counter: 25);

    // 1. GET /challenge -> return `challenge` JSON directly (canonical-JSON HMAC signed)
    let challenge = engine.issue_signed(&secret, Duration::from_secs(120)).unwrap();

    // 2. Client submits Base64 JSON { challenge, solution }
    let solution = challenge.solve().expect("solution found");
    let payload_b64 = challenge.into_payload(solution).to_base64().unwrap();

    // 3. POST /submit -> constant-time verify (0 KDF calls in deterministic mode!) + replay burn
    KdfPowEngine::verify_base64(&secret, &payload_b64, Duration::ZERO, Some(&store)).unwrap();
    assert_eq!(
        KdfPowEngine::verify_base64(&secret, &payload_b64, Duration::ZERO, Some(&store)),
        Err(VerifyError::Replayed)
    );
}
```

### Memory-Hard KDF Example (`pow-argon2` / `pow-scrypt`)

```rust
#[cfg(feature = "pow-argon2")]
{
    use captcha_rs::prelude::*;

    let engine = pow_engine!(Argon2id, cost: 1, memory_kib: 1024, parallelism: 1, max_counter: 5);
    let ch = engine.generate().unwrap();
    let sol = ch.solve().unwrap();
    assert_eq!(ch.parameters.algorithm, "ARGON2ID");
    assert_eq!(sol.derived_key.len(), 64);
}
```

For WASM or deterministic testing, use `issue_signed_at`, `verify_payload_at`, `verify_base64_at`, and `verify_base64_at_async`. You can also switch counter encoding via `CounterMode::Uint32` (default) or `CounterMode::String`.

---

## 2. Legacy Proof-of-Work v1 (`PowEngine`, `feature = "pow"`)

`PowEngine` implements the legacy single-round SHA hash Proof-of-Work protocol (`SHA-256`, `SHA-384`, `SHA-512`) and remains supported across `1.x`:

```rust
#[cfg(feature = "pow")]
{
    use captcha_rs::prelude::*;
    use std::time::Duration;

    let secret = SecretKey::new("server-secret");
    let store = InMemoryReplayStore::new(50_000);

    let service = captcha_service!(engine: PowEngine::new(500), secret: secret.clone(), replay_store: store.clone());
    let issued = service.issue().unwrap();
    let nonce: u64 = issued.challenge.solve().expect("solution exists");
    service.verify(issued.token(), nonce).unwrap();

    // Standalone v1 wire format
    let ch = PowEngine::new(500).issue_altcha(&secret, Duration::from_secs(120)).unwrap();
    let b64 = ch.solve().unwrap().to_base64().unwrap();
    PowEngine::verify_altcha_base64(&secret, &b64, Duration::ZERO, Some(&store)).unwrap();
}
```

---

## 3. Interactive Slider Jigsaw Puzzle (`feature = "puzzle"`)

`SliderEngine` generates a bokeh geometric scene (or samples from your own custom `.backgrounds(vec![...])` image pool), cuts out a jigsaw piece with randomized tab/notch edges and an alpha channel, optionally stamps mismatched `.decoys(count)` recesses, and encrypts `(target_x, tolerance)` inside the token before outer HMAC signing.

> **Security Tip:** Always enable `.consume_on_attempt(true)` on `CaptchaService<SliderEngine>` (and `RotateEngine`) so a bot cannot probe multiple coordinates against the same token. Always encode `piece` with `ImageFormat::Png` or `ImageFormat::Webp` (not JPEG) to preserve alpha transparency.

```rust
#[cfg(all(feature = "puzzle", feature = "png"))]
{
    use captcha_rs::prelude::*;

    let engine = slider_engine! {
        size: (300, 150),
        piece_size: 44,
        tolerance: 6,
        decoys: 1,
        dark_mode: true,
    };

    let service = captcha_service! {
        engine: engine,
        secret: "server-secret",
        consume_on_attempt: true,
        replay_capacity: 50_000,
    };

    let issued = service.issue().unwrap();

    // Send ONLY these to the browser (NEVER send `expected_x()`!):
    let _bg_uri = issued.challenge.background_data_uri(ImageFormat::Png).unwrap();
    let _piece_uri = issued.challenge.piece_data_uri(ImageFormat::Png).unwrap();
    let _row_y = issued.challenge.y();
    let token = issued.token();

    // Verify submitted horizontal drop coordinate
    let submitted_x = issued.challenge.expected_x() as i32 + 3; // within +/-6px
    service.verify(token, submitted_x).unwrap();
}
```

---

## 4. Interactive Rotate-to-Upright Puzzle (`feature = "puzzle"`)

`RotateEngine` crops an anti-aliased circular disc (from a procedural upright pointer scene or a custom `.images(vec![...])` photo pool), rotates it with bilinear interpolation, encrypts `(expected_angle_deg, tolerance_deg)` inside the token, and verifies the user's clockwise rotation angle modulo 360° within `±tolerance_deg`.

```rust
#[cfg(all(feature = "puzzle", feature = "png"))]
{
    use captcha_rs::prelude::*;

    let service = captcha_service! {
        engine: rotate_engine!(size: 180, tolerance_deg: 12, dark_mode: true),
        secret: "server-secret",
        consume_on_attempt: true,
        replay_capacity: 50_000,
    };

    let issued = service.issue().unwrap();
    let _disc_uri = issued.challenge.to_data_uri(ImageFormat::Png).unwrap();

    // Wraparound modulo 360 is handled automatically (e.g. target + 365 deg is 5 deg away)
    let target = issued.challenge.expected_angle_deg() as i32;
    service.verify(issued.token(), target + 365).unwrap();
}
```

---

## 5. Progressive Escalation Pattern

Because all engines share the same `SecretKey` and `ReplayStore` — and `CaptchaService` enforces cross-engine `DomainMismatch` protection — you can run invisible KDF Proof-of-Work v2 for 99% of users and escalate suspicious or no-JS requests to visual/audio or puzzle challenges using one shared replay store:

```rust
#[cfg(all(feature = "text", feature = "pow", feature = "puzzle"))]
{
    use captcha_rs::prelude::*;

    let secret = SecretKey::new("shared-secret");
    let shared_store = InMemoryReplayStore::new(100_000);

    let pow_svc = captcha_service!(engine: pow_engine!(Pbkdf2Sha256, cost: 200, max_counter: 20), secret: secret.clone(), replay_store: shared_store.clone());
    let text_svc = captcha_service!(engine: text_engine!(Hard), secret: secret.clone(), replay_store: shared_store.clone());
    let slider_svc = captcha_service!(engine: slider_engine!(), secret: secret, consume_on_attempt: true, replay_store: shared_store);

    // A token issued by `pow_svc` can NEVER be replayed against `text_svc` or `slider_svc`
    let pow = pow_svc.issue().unwrap();
    assert_eq!(text_svc.verify(pow.token(), "anything"), Err(VerifyError::DomainMismatch));
    assert_eq!(slider_svc.verify(pow.token(), 0), Err(VerifyError::DomainMismatch));
}
```
