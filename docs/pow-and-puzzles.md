# Proof-of-Work & Interactive Puzzles

Beyond traditional distorted text, `captcha-rs` provides invisible SHA-256 Proof-of-Work (`pow`) and interactive Slider & Rotate visual puzzles (`puzzle`) — all using the exact same `CaptchaService` and `ReplayStore` abstractions.

---

## 1. Invisible Proof-of-Work (`feature = "pow"`)

`PowEngine` generates a SHA-256 hash puzzle solved invisibly in the user's browser (zero visual friction, accessible, GDPR-friendly). When enabled with `default-features = false, features = ["pow"]`, **zero graphics crates** are compiled.

### Mode A: Unified `CaptchaService<PowEngine>`

```rust
#[cfg(feature = "pow")]
{
    use captcha_rs::prelude::*;
    use std::time::Duration;

    let service = CaptchaService::new(PowEngine::new(500), SecretKey::new("server-secret"))
        .ttl(Duration::from_secs(120))
        .replay_store(InMemoryReplayStore::new(50_000));

    // Issue challenge + signed token (send `issued.challenge` JSON and `issued.token()` to client)
    let issued = service.issue().unwrap();

    // Client searches 0..=max_number for SHA256(salt + nonce) == challenge
    let nonce: u64 = issued.challenge.solve().expect("solution exists");

    // Server verifies nonce + signature + expiry + single-use replay
    service.verify(issued.token(), nonce).unwrap();
    assert_eq!(service.verify(issued.token(), nonce), Err(VerifyError::Replayed));
}
```

### Mode B: Drop-in `<altcha-widget>` Compatibility

If you want a ready-made browser widget immediately, use `issue_altcha` and `verify_altcha_base64` (or `verify_altcha_base64_async`), which match the open-source ALTCHA JSON wire format verbatim:

```rust
#[cfg(feature = "pow")]
{
    use captcha_rs::prelude::*;
    use std::time::Duration;

    let secret = SecretKey::new("server-secret");
    let store = InMemoryReplayStore::new(50_000);

    // 1. GET /altcha-challenge -> return JSON of `challenge` directly to <altcha-widget>
    let challenge = PowEngine::new(500)
        .issue_altcha(&secret, Duration::from_secs(120))
        .unwrap();

    // 2. Client widget submits Base64 JSON payload in form field `altcha`
    let payload_b64 = challenge.solve().unwrap().to_base64().unwrap();

    // 3. POST /submit -> verify with single-use replay store
    PowEngine::verify_altcha_base64(&secret, &payload_b64, Duration::ZERO, Some(&store)).unwrap();
    assert_eq!(
        PowEngine::verify_altcha_base64(&secret, &payload_b64, Duration::ZERO, Some(&store)),
        Err(VerifyError::Replayed)
    );
}
```

**Tuning `max_number` & algorithms:** Typical browser values are `50_000`–`200_000` (~50–250 ms in Web Crypto / JS). Higher values slow down bot farms at the cost of slightly longer client solve time (clamped to `10..=10_000_000`). Use `.with_algorithm(PowAlgorithm::Sha384 | PowAlgorithm::Sha512)` for stronger hash variants and `PowEngine::verify_fields_hash` to verify ALTCHA form-field integrity digests.

---

## 2. Interactive Slider Jigsaw Puzzle (`feature = "puzzle"`)

`SliderEngine` generates a bokeh geometric scene (or samples from your own custom `.backgrounds(vec![...])` image pool), cuts out a jigsaw piece with randomized tab/notch edges and an alpha channel, optionally stamps mismatched `.decoys(count)` recesses, and encrypts `(target_x, tolerance)` inside the token before outer HMAC signing.

> **Security Tip:** Always enable `.consume_on_attempt(true)` on `CaptchaService<SliderEngine>` (and `RotateEngine`) so a bot cannot probe multiple coordinates against the same token. Always encode `piece` with `ImageFormat::Png` or `ImageFormat::Webp` (not JPEG) to preserve alpha transparency.

```rust
#[cfg(all(feature = "puzzle", feature = "png"))]
{
    use captcha_rs::prelude::*;

    let engine = SliderEngine::builder()
        .size(300, 150)
        .piece_size(44)
        .tolerance(6)
        .decoys(1)
        .dark_mode(true)
        .build();

    let service = CaptchaService::new(engine, SecretKey::new("server-secret"))
        .consume_on_attempt(true)
        .replay_store(InMemoryReplayStore::new(50_000));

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

## 3. Interactive Rotate-to-Upright Puzzle (`feature = "puzzle"`)

`RotateEngine` crops an anti-aliased circular disc (from a procedural upright pointer scene or a custom `.images(vec![...])` photo pool), rotates it with bilinear interpolation, encrypts `(expected_angle_deg, tolerance_deg)` inside the token, and verifies the user's clockwise rotation angle modulo 360° within `±tolerance_deg`.

```rust
#[cfg(all(feature = "puzzle", feature = "png"))]
{
    use captcha_rs::prelude::*;

    let engine = RotateEngine::builder()
        .size(180)
        .tolerance_deg(12)
        .dark_mode(true)
        .build();

    let service = CaptchaService::new(engine, SecretKey::new("server-secret"))
        .consume_on_attempt(true)
        .replay_store(InMemoryReplayStore::new(50_000));

    let issued = service.issue().unwrap();
    let _disc_uri = issued.challenge.to_data_uri(ImageFormat::Png).unwrap();

    // Wraparound modulo 360 is handled automatically (e.g. target + 365 deg is 5 deg away)
    let target = issued.challenge.expected_angle_deg() as i32;
    service.verify(issued.token(), target + 365).unwrap();
}
```

---

## 4. Progressive Escalation Pattern

Because all engines share the same `SecretKey` and `ReplayStore` — and `CaptchaService` enforces cross-engine `DomainMismatch` protection — you can run invisible PoW for 99% of users and escalate suspicious or no-JS requests to visual/audio or puzzle challenges using one shared replay store:

```rust
#[cfg(all(feature = "text", feature = "pow", feature = "puzzle"))]
{
    use captcha_rs::prelude::*;

    let secret = SecretKey::new("shared-secret");
    let shared_store = InMemoryReplayStore::new(100_000);

    let pow_svc = CaptchaService::new(PowEngine::new(500), secret.clone())
        .replay_store(shared_store.clone());
    let text_svc = CaptchaService::new(TextEngine::hard(), secret.clone())
        .replay_store(shared_store.clone());
    let slider_svc = CaptchaService::new(SliderEngine::default(), secret)
        .replay_store(shared_store);

    // A token issued by `pow_svc` can NEVER be replayed against `text_svc` or `slider_svc`
    let pow = pow_svc.issue().unwrap();
    assert_eq!(text_svc.verify(pow.token(), "anything"), Err(VerifyError::DomainMismatch));
    assert_eq!(slider_svc.verify(pow.token(), 0), Err(VerifyError::DomainMismatch));
}
```
