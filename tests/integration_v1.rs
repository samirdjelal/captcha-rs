use captcha_rs::prelude::*;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
use std::time::Duration;

/// Minimal zero-dependency single-poll executor for testing `AsyncReplayStore` & `verify_async`.
fn block_on<F: Future>(fut: F) -> F::Output {
    fn noop(_: *const ()) {}
    fn clone(p: *const ()) -> RawWaker {
        RawWaker::new(p, &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
    // Use standard Waker::noop() available since Rust 1.85 without unsafe
    let waker = Waker::noop();
    let _ = VTABLE;
    let mut cx = Context::from_waker(waker);
    let mut fut = Box::pin(fut);
    loop {
        if let Poll::Ready(out) = Pin::as_mut(&mut fut).poll(&mut cx) {
            return out;
        }
    }
}

#[test]
#[cfg(feature = "text")]
fn presets_and_lazy_raster_caching() {
    for (diff, expected_len) in [
        (Difficulty::Minimal, 5),
        (Difficulty::Easy, 4),
        (Difficulty::Medium, 5),
        (Difficulty::Hard, 6),
        (Difficulty::Extreme, 7),
    ] {
        let engine = TextEngine::preset(diff).dark_mode(true).build();
        let challenge = engine.generate();
        assert_eq!(challenge.answer().len(), expected_len);
        assert!(challenge.is_dark());
        assert!(challenge.matches(challenge.answer()));
        assert!(challenge.matches(&challenge.answer().to_lowercase()));

        // Verify lazy rasterization caches consistently across calls
        let p1 = challenge.to_image() as *const _;
        let p2 = challenge.to_image() as *const _;
        assert_eq!(p1, p2);
    }
}

#[test]
#[cfg(feature = "text")]
fn challenge_modes_numeric_and_math() {
    let num = TextEngine::builder()
        .mode(ChallengeMode::Numeric)
        .length(6)
        .generate();
    assert_eq!(num.answer().len(), 6);
    assert!(num.answer().chars().all(|c| c.is_ascii_digit()));

    let math = TextEngine::builder()
        .mode(ChallengeMode::Math)
        .seed(7)
        .generate();
    assert!(math.prompt().ends_with("=?"));
    let parsed: i32 = math.answer().parse().expect("numeric answer");
    assert!(parsed >= 0);
}

#[test]
#[cfg(feature = "text")]
fn deterministic_seed_and_multithreaded_engine() {
    let engine = TextEngine::preset(Difficulty::Hard).build();
    let a = engine.generate_with_seed(999);
    let b = engine.generate_with_seed(999);
    assert_eq!(a.answer(), b.answer());
    assert_eq!(a.to_image().as_bytes(), b.to_image().as_bytes());

    let handles: Vec<_> = (0..4)
        .map(|i| {
            let e = engine.clone();
            std::thread::spawn(move || {
                let c = e.generate_with_seed(100 + i);
                assert_eq!(c.answer().len(), 6);
                c.answer().to_owned()
            })
        })
        .collect();
    assert_eq!(handles.len(), 4);
    for h in handles {
        assert_eq!(h.join().unwrap().len(), 6);
    }
}

#[test]
#[cfg(feature = "text")]
fn macros_palettes_fonts_and_filters() {
    const NEON: Palette = palette! {
        bg: "#0f172a",
        gradient: "#1e293b",
        fg: ["#38bdf8", "#f472b6", "#facc15"],
        shadow: "#020617",
    };
    assert_eq!(NEON.background, Color::rgb(15, 23, 42));
    assert!(Color::try_from_hex("invalid").is_none());
    assert_eq!(Color::try_from_hex("#fff"), Some(Color::rgb(255, 255, 255)));

    assert!(FontPool::from_bytes(b"bad font".to_vec()).is_err());
    assert!(FontPool::from_fonts(vec![]).is_err());

    let pool = font_pool![
        include_bytes!("../fonts/LiberationSans-Bold.ttf"),
        include_bytes!("../fonts/LiberationSerif-Bold.ttf"),
        include_bytes!("../fonts/LiberationMono-Bold.ttf"),
    ]
    .expect("valid OFL fonts");
    assert_eq!(pool.len(), 3);

    let c = captcha! {
        preset: Hard,
        size: (210, 72),
        palette: NEON,
        fonts: pool,
        rotation: 22.0,
        skew: 0.22,
        overlap: 2,
        seed: 42,
        filters: [
            GhostGrid::new(14),
            Elastic::default(),
            FnFilter(|img, _| {
                assert_eq!(img.width(), 210);
            }),
        ],
    };
    assert_eq!(c.to_image().width(), 210);
    assert_eq!(c.to_image().height(), 72);
    assert!(c.is_dark());
}

#[test]
#[cfg(all(feature = "text", feature = "jpeg", feature = "png", feature = "webp"))]
fn multi_format_encoding() {
    let c = captcha!(Easy);

    let jpg = c.to_jpeg_bytes(80).expect("jpeg");
    assert_eq!(&jpg[..2], &[0xFF, 0xD8]);
    assert!(
        c.to_jpeg_data_uri(80)
            .unwrap()
            .starts_with("data:image/jpeg;base64,")
    );

    let png = c.to_png_bytes().expect("png");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert!(
        c.to_png_data_uri()
            .unwrap()
            .starts_with("data:image/png;base64,")
    );

    let webp = c.to_webp_bytes().expect("webp");
    assert_eq!(&webp[..4], b"RIFF");
    assert_eq!(&webp[8..12], b"WEBP");
    assert!(
        c.to_webp_data_uri()
            .unwrap()
            .starts_with("data:image/webp;base64,")
    );
}

#[test]
#[cfg(all(feature = "text", feature = "svg", feature = "audio"))]
fn svg_and_audio_do_not_trigger_rasterization() {
    let c = TextEngine::builder()
        .mode(ChallengeMode::Math)
        .seed(5)
        .generate();

    let svg = c.to_svg();
    assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
    assert!(svg.ends_with("</svg>"));
    assert!(
        c.to_svg_data_uri()
            .starts_with("data:image/svg+xml;base64,")
    );

    let wav = c.to_wav();
    assert!(wav.len() > 44);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert!(c.to_audio_data_uri().starts_with("data:audio/wav;base64,"));

    // Confirm raster cache remained untouched!
    assert!(format!("{c:?}").contains("raster_cached: false"));
}

#[test]
#[cfg(all(feature = "text", feature = "token"))]
fn unified_service_hmac_sync_async_expiry_and_case_sensitivity() {
    let secret = SecretKey::new("top-secret-key");
    assert_eq!(format!("{secret:?}"), "SecretKey([REDACTED])");

    let store = InMemoryReplayStore::new(100);
    let service = CaptchaService::new(TextEngine::builder().text("Same9").build(), secret.clone())
        .ttl(Duration::from_secs(120))
        .replay_store(store.clone());

    // Salted per-token jti guarantees two tokens for the same answer are distinct
    let i1 = service.issue().unwrap();
    let i2 = service.issue().unwrap();
    assert_ne!(i1.token(), i2.token());
    assert!(i1.token().starts_with("v1."));

    // Wrong answer, wrong key, correct answer, replay
    assert_eq!(
        service.verify(i1.token(), "wrong"),
        Err(VerifyError::WrongSolution)
    );
    let wrong_key_svc = CaptchaService::new(TextEngine::medium(), "different-secret");
    assert_eq!(
        wrong_key_svc.verify(i1.token(), "same9"),
        Err(VerifyError::InvalidSignature)
    );
    assert_eq!(service.verify(i1.token(), "  SAME9 "), Ok(()));
    assert_eq!(
        service.verify(i1.token(), "same9"),
        Err(VerifyError::Replayed)
    );

    // Async verification via AsyncReplayStore
    let async_store = InMemoryReplayStore::new(100);
    assert_eq!(
        block_on(service.verify_async(i2.token(), "same9", &async_store)),
        Ok(())
    );
    assert_eq!(
        block_on(service.verify_async(i2.token(), "same9", &async_store)),
        Err(VerifyError::Replayed)
    );

    // Strict leeway = 0 expiration
    let expired = service.issue_with_ttl(Duration::ZERO).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(
        service.verify(expired.token(), "same9"),
        Err(VerifyError::Expired)
    );

    // Case-sensitive engine rejects wrong casing
    let cs_svc = CaptchaService::new(
        TextEngine::builder()
            .text("AbCdE")
            .case_sensitive(true)
            .build(),
        secret,
    );
    let cs = cs_svc.issue().unwrap();
    assert_eq!(
        cs_svc.verify(cs.token(), "abcde"),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(cs_svc.verify(cs.token(), "AbCdE"), Ok(()));
}

#[test]
#[cfg(all(feature = "text", feature = "jwt"))]
fn optional_jwt_codec_works_identically() {
    let secret = SecretKey::new("jwt-secret");
    let store = InMemoryReplayStore::new(100);
    let service = CaptchaService::with_codec(TextEngine::easy(), secret, JwtTokenCodec::new())
        .replay_store(store);

    let issued = service.issue().unwrap();
    // Standard 3-part JWT structure
    assert_eq!(issued.token().split('.').count(), 3);
    let ans = issued.challenge.answer().to_owned();
    assert_eq!(service.verify(issued.token(), &ans), Ok(()));
    assert_eq!(
        service.verify(issued.token(), &ans),
        Err(VerifyError::Replayed)
    );
}

#[test]
#[cfg(all(feature = "text", feature = "pow", feature = "puzzle"))]
fn cross_engine_domain_separation_blocks_token_confusion() {
    let secret = SecretKey::new("shared-app-secret");
    let text_svc = CaptchaService::new(TextEngine::easy(), secret.clone());
    let slider_svc = CaptchaService::new(SliderEngine::default(), secret.clone());
    let rotate_svc = CaptchaService::new(RotateEngine::default(), secret.clone());
    let pow_svc = CaptchaService::new(PowEngine::new(200), secret);

    let slider_issued = slider_svc.issue().unwrap();
    let pow_issued = pow_svc.issue().unwrap();

    // Slider token cannot be submitted to Text, Rotate, or PoW services even with identical secret
    assert_eq!(
        text_svc.verify(slider_issued.token(), "anything"),
        Err(VerifyError::DomainMismatch)
    );
    assert_eq!(
        rotate_svc.verify(slider_issued.token(), 0),
        Err(VerifyError::DomainMismatch)
    );
    assert_eq!(
        pow_svc.verify(slider_issued.token(), 0),
        Err(VerifyError::DomainMismatch)
    );
    assert_eq!(
        slider_svc.verify(pow_issued.token(), 0),
        Err(VerifyError::DomainMismatch)
    );
}

#[test]
#[cfg(feature = "pow")]
fn pow_unified_and_altcha_sync_async() {
    let secret = SecretKey::new("pow-secret");
    let store = InMemoryReplayStore::new(100);

    // Unified CaptchaService<PowEngine>
    let svc = CaptchaService::new(PowEngine::new(500), secret.clone()).replay_store(store.clone());
    let issued = svc.issue().unwrap();
    let nonce = issued.challenge.solve().unwrap();
    assert_eq!(
        svc.verify(issued.token(), nonce.wrapping_add(1)),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(svc.verify(issued.token(), nonce), Ok(()));
    assert_eq!(
        svc.verify(issued.token(), nonce),
        Err(VerifyError::Replayed)
    );

    // ALTCHA wire format (sync + async)
    let altcha = PowEngine::new(500)
        .issue_altcha(&secret, Duration::from_secs(120))
        .unwrap();
    let sol = altcha.solve().unwrap();
    let b64 = sol.to_base64().unwrap();

    assert_eq!(
        PowEngine::verify_altcha_base64(&secret, &b64, Duration::ZERO, Some(&store)),
        Ok(())
    );
    assert_eq!(
        PowEngine::verify_altcha_base64(&secret, &b64, Duration::ZERO, Some(&store)),
        Err(VerifyError::Replayed)
    );

    let async_store = InMemoryReplayStore::new(100);
    assert_eq!(
        block_on(PowEngine::verify_altcha_base64_async(
            &secret,
            &b64,
            Duration::ZERO,
            &async_store
        )),
        Ok(())
    );
    assert_eq!(
        block_on(PowEngine::verify_altcha_base64_async(
            &secret,
            &b64,
            Duration::ZERO,
            &async_store
        )),
        Err(VerifyError::Replayed)
    );
}

#[test]
#[cfg(all(feature = "puzzle", feature = "png"))]
fn slider_and_rotate_engines_through_unified_service() {
    let secret = SecretKey::new("puzzle-secret");
    let store = InMemoryReplayStore::new(100);

    let slider_svc = CaptchaService::new(
        SliderEngine::builder()
            .size(300, 150)
            .tolerance(5)
            .seed(42)
            .build(),
        secret.clone(),
    )
    .replay_store(store.clone());

    let s = slider_svc.issue().unwrap();
    assert_eq!(s.challenge.background().width(), 300);
    assert!(
        s.challenge
            .piece_data_uri(ImageFormat::Png)
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    let tx = s.challenge.expected_x() as i32;
    assert_eq!(
        slider_svc.verify(s.token(), tx + 20),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(slider_svc.verify(s.token(), tx - 4), Ok(()));
    assert_eq!(slider_svc.verify(s.token(), tx), Err(VerifyError::Replayed));

    let rotate_svc = CaptchaService::new(
        RotateEngine::builder()
            .size(160)
            .tolerance_deg(10)
            .seed(99)
            .build(),
        secret,
    )
    .replay_store(store);

    let r = rotate_svc.issue().unwrap();
    assert_eq!(r.challenge.image().width(), 160);
    assert!(
        r.challenge
            .to_data_uri(ImageFormat::Png)
            .unwrap()
            .starts_with("data:image/png;base64,")
    );
    let deg = r.challenge.expected_angle_deg() as i32;
    assert_eq!(
        rotate_svc.verify(r.token(), deg + 180),
        Err(VerifyError::WrongSolution)
    );
    // Modular 360-degree wraparound within tolerance
    assert_eq!(rotate_svc.verify(r.token(), deg + 365), Ok(()));
    assert_eq!(
        rotate_svc.verify(r.token(), deg),
        Err(VerifyError::Replayed)
    );
}

#[test]
#[cfg(all(feature = "puzzle", feature = "token"))]
fn puzzle_tokens_encrypt_targets_and_handle_extreme_inputs() {
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    let secret = SecretKey::new("puzzle-enc-secret");
    let slider_svc = CaptchaService::new(
        SliderEngine::builder()
            .size(300, 150)
            .tolerance(6)
            .seed(7)
            .build(),
        secret.clone(),
    );
    let s1 = slider_svc.issue().unwrap();
    let s2 = slider_svc.issue().unwrap();

    // Two tokens for the same deterministic puzzle must have distinct ciphertexts
    assert_ne!(s1.token(), s2.token());

    // Base64-decoding the token body must NOT expose plaintext target_x || tolerance bytes
    let body_b64 = s1.token().split('.').nth(1).unwrap();
    let body = URL_SAFE_NO_PAD.decode(body_b64).unwrap();
    let mut plaintext_8 = [0u8; 8];
    plaintext_8[0..4].copy_from_slice(&(s1.challenge.expected_x() as i32).to_be_bytes());
    plaintext_8[4..8].copy_from_slice(&s1.challenge.tolerance().to_be_bytes());
    assert!(
        !body.windows(8).any(|w| w == plaintext_8),
        "slider token leaked plaintext target_x/tolerance bytes"
    );

    // Extreme i32 inputs must never overflow or panic
    assert_eq!(
        slider_svc.verify(s1.token(), i32::MIN),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(
        slider_svc.verify(s1.token(), i32::MAX),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(
        slider_svc.verify(s1.token(), s1.challenge.expected_x() as i32),
        Ok(())
    );

    let rotate_svc = CaptchaService::new(
        RotateEngine::builder()
            .size(160)
            .tolerance_deg(10)
            .seed(11)
            .build(),
        secret,
    );
    let r1 = rotate_svc.issue().unwrap();
    let r_body = URL_SAFE_NO_PAD
        .decode(r1.token().split('.').nth(1).unwrap())
        .unwrap();
    let mut r_plain = [0u8; 8];
    r_plain[0..4].copy_from_slice(&(r1.challenge.expected_angle_deg() as i32).to_be_bytes());
    r_plain[4..8].copy_from_slice(&r1.challenge.tolerance_deg().to_be_bytes());
    assert!(
        !r_body.windows(8).any(|w| w == r_plain),
        "rotate token leaked plaintext angle/tolerance bytes"
    );
    assert_eq!(
        rotate_svc.verify(r1.token(), i32::MIN),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(
        rotate_svc.verify(r1.token(), i32::MAX),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(
        rotate_svc.verify(r1.token(), r1.challenge.expected_angle_deg() as i32),
        Ok(())
    );
}

#[test]
#[cfg(all(feature = "puzzle", feature = "token"))]
fn consume_on_attempt_blocks_brute_force_probing() {
    let store = InMemoryReplayStore::new(100);
    let svc = CaptchaService::new(
        SliderEngine::builder()
            .size(300, 150)
            .tolerance(5)
            .seed(1)
            .build(),
        "brute-force-secret",
    )
    .consume_on_attempt(true)
    .replay_store(store.clone());

    let issued = svc.issue().unwrap();
    let target = issued.challenge.expected_x() as i32;

    // Unauthenticated garbage must NOT pollute the replay store
    assert_eq!(
        svc.verify("v1.AAAA.BBBB", target),
        Err(VerifyError::MalformedPayload)
    );
    assert_eq!(store.len(), 0);

    // First wrong guess burns the token immediately
    assert_eq!(
        svc.verify(issued.token(), target + 50),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(store.len(), 1);

    // Subsequent attempt — even with the exact right answer — is rejected as Replayed
    assert_eq!(
        svc.verify(issued.token(), target),
        Err(VerifyError::Replayed)
    );

    // Same behavior for async verification
    let async_store = InMemoryReplayStore::new(100);
    let issued2 = svc.issue().unwrap();
    let target2 = issued2.challenge.expected_x() as i32;
    assert_eq!(
        block_on(svc.verify_async(issued2.token(), target2 + 50, &async_store)),
        Err(VerifyError::WrongSolution)
    );
    assert_eq!(
        block_on(svc.verify_async(issued2.token(), target2, &async_store)),
        Err(VerifyError::Replayed)
    );
}

#[test]
#[cfg(all(feature = "text", feature = "token"))]
fn replay_store_fails_closed_without_evicting_unexpired_tokens() {
    // Minimum store capacity is 16
    let store = InMemoryReplayStore::new(16);
    let svc = CaptchaService::new(TextEngine::builder().text("TEST1").build(), "cap-secret")
        .replay_store(store.clone());

    let now = 1_700_000_000u64;
    let ttl = Duration::from_secs(60);

    // Fill all 16 slots with unexpired tokens
    let mut tokens = Vec::new();
    for _ in 0..16 {
        let issued = svc.issue_at(now, ttl).unwrap();
        assert_eq!(svc.verify_at(issued.token(), "TEST1", now), Ok(()));
        tokens.push(issued.token);
    }
    assert_eq!(store.len(), 16);

    // A 17th unexpired token must fail closed with ReplayStoreError (never evicting token[0])
    let overflow = svc.issue_at(now, ttl).unwrap();
    assert!(matches!(
        svc.verify_at(overflow.token(), "TEST1", now),
        Err(VerifyError::ReplayStoreError(_))
    ));

    // Original token[0] is STILL blocked as Replayed (cannot be un-burned by flooding!)
    assert_eq!(
        svc.verify_at(&tokens[0], "TEST1", now),
        Err(VerifyError::Replayed)
    );

    // Once time advances past the first batch's expiry, expired entries purge automatically
    let later = now + 61;
    let fresh = svc.issue_at(later, ttl).unwrap();
    assert_eq!(svc.verify_at(fresh.token(), "TEST1", later), Ok(()));
    assert_eq!(store.len(), 1);
}

#[test]
#[cfg(all(feature = "text", feature = "token"))]
fn deterministic_clock_and_secret_key_rotation() {
    let old_key = SecretKey::new("old-secret-v1");
    let new_key = SecretKey::new("new-secret-v2");

    let old_svc = CaptchaService::new(TextEngine::builder().text("ROT8A").build(), old_key.clone());
    let now = 1_800_000_000u64;
    let issued_old = old_svc.issue_at(now, Duration::from_secs(100)).unwrap();

    // Rotated service signs with new_key and accepts old_key as fallback
    let rotated_svc = CaptchaService::new(TextEngine::builder().text("ROT8A").build(), new_key)
        .fallback_secret(old_key)
        .leeway(Duration::from_secs(5))
        .replay_store(InMemoryReplayStore::new(100));

    // Exact expiry boundary & leeway checks without sleeping
    assert_eq!(
        rotated_svc.verify_at(issued_old.token(), "ROT8A", now + 106),
        Err(VerifyError::Expired)
    );
    assert_eq!(
        rotated_svc.verify_at(issued_old.token(), "ROT8A", now + 105),
        Ok(())
    );
    assert_eq!(
        rotated_svc.verify_at(issued_old.token(), "ROT8A", now + 105),
        Err(VerifyError::Replayed)
    );

    // New tokens verify with primary key
    let issued_new = rotated_svc.issue_at(now, Duration::from_secs(60)).unwrap();
    assert_eq!(
        rotated_svc.verify_at(issued_new.token(), "ROT8A", now + 60),
        Ok(())
    );

    // Unknown key still fails with InvalidSignature
    let rogue_svc = CaptchaService::new(TextEngine::builder().text("ROT8A").build(), "rogue-key");
    let rogue_token = rogue_svc.issue_at(now, Duration::from_secs(60)).unwrap();
    assert_eq!(
        rotated_svc.verify_at(rogue_token.token(), "ROT8A", now),
        Err(VerifyError::InvalidSignature)
    );
}

#[test]
#[cfg(all(feature = "text", feature = "jwt"))]
fn jwt_codec_respects_deterministic_clock() {
    let svc = CaptchaService::with_codec(
        TextEngine::builder().text("JWT99").build(),
        SecretKey::new("jwt-clock-secret"),
        JwtTokenCodec::new(),
    );
    let now = 1_900_000_000u64;
    let issued = svc.issue_at(now, Duration::from_secs(30)).unwrap();

    assert_eq!(svc.verify_at(issued.token(), "JWT99", now + 30), Ok(()));
    assert_eq!(
        svc.verify_at(issued.token(), "JWT99", now + 31),
        Err(VerifyError::Expired)
    );
}

#[test]
#[cfg(all(feature = "text", feature = "svg"))]
fn hardened_svg_bakes_transforms_and_warps_grid() {
    let c = TextEngine::preset(Difficulty::Hard)
        .drop_shadow(true)
        .seed(123)
        .generate();
    let svg = c.to_svg();

    assert!(svg.starts_with("<svg "));
    assert!(svg.ends_with("</svg>"));
    // No plaintext transform attributes leaking per-character position/rotation/skew
    assert!(
        !svg.contains("transform="),
        "SVG should bake affine/wave warps into path coordinates"
    );
    // Curved ghost grid uses quadratic Bézier commands
    assert!(svg.contains('Q'));
    // Raster cache still untouched
    assert!(format!("{c:?}").contains("raster_cached: false"));
}

#[test]
#[cfg(feature = "pow")]
fn pow_sha384_sha512_wasm_clock_and_fields_hash() {
    let secret = SecretKey::new("pow-multi-alg");
    let store = InMemoryReplayStore::new(100);
    let now = 1_750_000_000u64;

    for alg in [
        PowAlgorithm::Sha256,
        PowAlgorithm::Sha384,
        PowAlgorithm::Sha512,
    ] {
        let engine = PowEngine::new(300).with_algorithm(alg);
        assert_eq!(engine.algorithm(), alg);

        // Unified CaptchaService path
        let svc = CaptchaService::new(engine, secret.clone()).replay_store(store.clone());
        let issued = svc.issue_at(now, Duration::from_secs(60)).unwrap();
        assert_eq!(issued.challenge.algorithm, alg.as_str());
        let nonce = issued.challenge.solve().expect("solvable");
        assert_eq!(svc.verify_at(issued.token(), nonce, now + 10), Ok(()));
        assert_eq!(
            svc.verify_at(issued.token(), nonce, now + 10),
            Err(VerifyError::Replayed)
        );

        // ALTCHA wire format with explicit clock
        let altcha = engine
            .issue_altcha_at(&secret, now, Duration::from_secs(60))
            .unwrap();
        assert_eq!(altcha.algorithm, alg.as_str());
        let b64 = altcha.solve().unwrap().to_base64().unwrap();
        assert_eq!(
            PowEngine::verify_altcha_base64_at(
                &secret,
                &b64,
                Duration::ZERO,
                now + 61,
                Some(&store)
            ),
            Err(VerifyError::Expired)
        );
        assert_eq!(
            PowEngine::verify_altcha_base64_at(
                &secret,
                &b64,
                Duration::ZERO,
                now + 30,
                Some(&store)
            ),
            Ok(())
        );
        assert_eq!(
            PowEngine::verify_altcha_base64_at(
                &secret,
                &b64,
                Duration::ZERO,
                now + 30,
                Some(&store)
            ),
            Err(VerifyError::Replayed)
        );
    }

    // verify_fields_hash (SHA-256("alice\nhello"))
    let expected_sha256 = "03359cc35b46b68a9d67ada379419fa833abc903bd94ef863805ebf38418d8cf";
    assert_eq!(
        PowEngine::verify_fields_hash(&["alice", "hello"], expected_sha256, PowAlgorithm::Sha256),
        Ok(())
    );
    assert_eq!(
        PowEngine::verify_fields_hash(
            &["alice", "tampered"],
            expected_sha256,
            PowAlgorithm::Sha256
        ),
        Err(VerifyError::WrongSolution)
    );
}

#[test]
#[cfg(all(feature = "puzzle", feature = "png"))]
fn puzzle_decoys_and_image_pools() {
    use image::{DynamicImage, Rgb, RgbImage};

    let img1 = DynamicImage::ImageRgb8(RgbImage::from_pixel(120, 80, Rgb([40, 80, 120])));
    let img2 = DynamicImage::ImageRgb8(RgbImage::from_pixel(120, 80, Rgb([120, 80, 40])));

    let slider = SliderEngine::builder()
        .size(280, 140)
        .decoys(2)
        .backgrounds(vec![img1.clone(), img2.clone()])
        .seed(5)
        .generate();
    assert_eq!(slider.background().width(), 280);
    assert_eq!(slider.background().height(), 140);

    let rotate = RotateEngine::builder()
        .size(140)
        .images(vec![img1, img2])
        .seed(8)
        .generate();
    assert_eq!(rotate.image().width(), 140);
    assert_eq!(rotate.image().height(), 140);
}

#[test]
#[cfg(all(feature = "text", feature = "audio"))]
fn custom_audio_voice_and_missing_letters_and_math_times() {
    struct RecordingVoice;
    impl AudioVoice for RecordingVoice {
        fn synthesize(&self, spoken_text: &str, _rng: &mut dyn rand::RngCore) -> Vec<u8> {
            spoken_text.as_bytes().to_vec()
        }
    }

    // Custom chars containing previously omitted I, L, O synthesize cleanly
    let custom = TextEngine::builder().text("ILO").generate();
    let wav = custom.to_wav();
    assert!(wav.len() > 44);
    assert_eq!(&wav[0..4], b"RIFF");

    // Math multiplication renders "x" visually but passes "×" ("times") to AudioVoice
    let mut saw_mul = false;
    for seed in 0..30 {
        let math = TextEngine::builder()
            .mode(ChallengeMode::Math)
            .seed(seed)
            .generate();
        if math.prompt().contains('x') {
            let spoken = String::from_utf8(math.to_wav_with(&RecordingVoice)).unwrap();
            assert!(spoken.contains('×'), "expected × in spoken math: {spoken}");
            assert!(!spoken.contains('='));
            assert!(!spoken.contains('?'));
            assert!(
                math.to_audio_data_uri_with(&RecordingVoice)
                    .starts_with("data:audio/wav;base64,")
            );
            saw_mul = true;
            break;
        }
    }
    assert!(
        saw_mul,
        "expected at least one multiplication math challenge"
    );
}

#[test]
#[cfg(feature = "pow")]
fn kdf_pow_v2_unified_service_all_algorithms_and_modes() {
    let secret = SecretKey::new("kdf-v2-secret");
    let store = InMemoryReplayStore::new(200);
    let now = 1_850_000_000u64;

    // 1. Deterministic mode across all core PBKDF2 and iterative SHA algorithms
    for alg in [
        KdfAlgorithm::Pbkdf2Sha256,
        KdfAlgorithm::Pbkdf2Sha384,
        KdfAlgorithm::Pbkdf2Sha512,
        KdfAlgorithm::Sha256,
        KdfAlgorithm::Sha384,
        KdfAlgorithm::Sha512,
    ] {
        let engine = KdfPowEngine::builder()
            .algorithm(alg)
            .cost(50)
            .deterministic_range(1, 15)
            .key_prefix_bytes(16)
            .build();
        assert_eq!(engine.algorithm(), alg);

        let svc = captcha_service!(
            engine: engine,
            secret: secret.clone(),
            consume_on_attempt: false,
            replay_store: store.clone(),
        );
        let issued = svc.issue_at(now, Duration::from_secs(60)).unwrap();
        assert_eq!(issued.challenge.parameters.algorithm, alg.as_str());
        assert_eq!(issued.challenge.parameters.key_prefix.len(), 32);

        let mut sol = issued
            .challenge
            .solve()
            .expect("deterministic solution exists");

        // Tampered derived key rejected with WrongSolution
        let orig_key = sol.derived_key.clone();
        sol.derived_key = "00".repeat(32);
        assert_eq!(
            svc.verify_at(issued.token(), &sol, now + 5),
            Err(VerifyError::WrongSolution)
        );
        sol.derived_key = orig_key;

        // Valid solution verifies in 0 KDFs and burns replay token
        assert_eq!(svc.verify_at(issued.token(), &sol, now + 5), Ok(()));
        assert_eq!(
            svc.verify_at(issued.token(), &sol, now + 5),
            Err(VerifyError::Replayed)
        );
    }

    // 2. Probabilistic mode (0-KDF issuance + 1-KDF verification)
    let prob_engine = pow_engine!(Probabilistic, prefix: "0", cost: 40);
    let prob_svc = captcha_service!(
        engine: prob_engine,
        secret: secret.clone(),
        replay_store: store.clone(),
    );
    let prob_issued = prob_svc.issue_at(now, Duration::from_secs(60)).unwrap();
    let mut prob_sol = prob_issued
        .challenge
        .solve()
        .expect("probabilistic prefix '0' solves fast");
    assert!(prob_sol.derived_key.starts_with('0'));

    let mut wrong_prob = prob_sol.clone();
    wrong_prob.counter = wrong_prob.counter.wrapping_add(1);
    assert_eq!(
        prob_svc.verify_at(prob_issued.token(), &wrong_prob, now + 1),
        Err(VerifyError::WrongSolution)
    );
    wrong_prob.derived_key = "00".repeat(32);
    assert_eq!(
        prob_svc.verify_at(prob_issued.token(), &wrong_prob, now + 1),
        Err(VerifyError::WrongSolution)
    );

    prob_sol.time = Some(1.5);
    let async_store = InMemoryReplayStore::new(50);
    assert_eq!(
        block_on(prob_svc.verify_at_async(prob_issued.token(), &prob_sol, now + 1, &async_store)),
        Ok(())
    );
    assert_eq!(
        block_on(prob_svc.verify_at_async(prob_issued.token(), &prob_sol, now + 1, &async_store)),
        Err(VerifyError::Replayed)
    );

    // 3. Key rotation & consume_on_attempt on KdfPowEngine
    let old_key = SecretKey::new("old-pow-v2-key");
    let new_key = SecretKey::new("new-pow-v2-key");
    let old_svc = captcha_service!(
        engine: pow_engine!(Pbkdf2Sha256, cost: 20, max_counter: 10),
        secret: old_key.clone(),
    );
    let rotated_svc = captcha_service! {
        engine: pow_engine!(Pbkdf2Sha256, cost: 20, max_counter: 10),
        secret: new_key,
        fallback_secret: old_key,
        consume_on_attempt: true,
        replay_capacity: 50,
    };
    let issued_rot = old_svc.issue_at(now, Duration::from_secs(60)).unwrap();
    let mut bad_rot = issued_rot.challenge.solve().unwrap();
    bad_rot.derived_key = "ff".repeat(32);
    assert_eq!(
        rotated_svc.verify_at(issued_rot.token(), &bad_rot, now + 2),
        Err(VerifyError::WrongSolution)
    );
    // Single-attempt burn blocks even a later valid solution
    let good_rot = issued_rot.challenge.solve().unwrap();
    assert_eq!(
        rotated_svc.verify_at(issued_rot.token(), &good_rot, now + 2),
        Err(VerifyError::Replayed)
    );
}

#[test]
#[cfg(all(feature = "pow", feature = "text", feature = "puzzle"))]
fn kdf_pow_v2_domain_isolation() {
    let secret = SecretKey::new("shared-domain-secret");
    let v2_svc = captcha_service!(
        pow_engine!(Pbkdf2Sha256, cost: 20, max_counter: 10),
        secret.clone()
    );
    let v1_svc = captcha_service!(PowEngine::new(50), secret.clone());
    let text_svc = captcha_service!(text_engine!(Easy), secret.clone());
    let slider_svc = captcha_service!(slider_engine!(), secret);

    let v2_issued = v2_svc.issue().unwrap();
    let v1_issued = v1_svc.issue().unwrap();

    assert_eq!(
        v1_svc.verify(v2_issued.token(), 0),
        Err(VerifyError::DomainMismatch)
    );
    assert_eq!(
        text_svc.verify(v2_issued.token(), "abc"),
        Err(VerifyError::DomainMismatch)
    );
    assert_eq!(
        slider_svc.verify(v2_issued.token(), 0),
        Err(VerifyError::DomainMismatch)
    );
    let sol = v2_issued.challenge.solve().unwrap();
    assert_eq!(
        v2_svc.verify(v1_issued.token(), &sol),
        Err(VerifyError::DomainMismatch)
    );
}

#[test]
#[cfg(feature = "pow")]
fn kdf_pow_v2_signed_wire_format_tamper_expiry_and_counter_modes() {
    use std::collections::BTreeMap;

    let secret = SecretKey::new("standalone-pow-v2-secret");
    let key_secret = SecretKey::new("explicit-key-sig-secret");
    let store = InMemoryReplayStore::new(100);
    let now = 1_900_000_000u64;

    // Empty secret must fail cleanly on issue and verify
    let empty = SecretKey::new("");
    let engine = pow_engine!(Pbkdf2Sha256, cost: 30, max_counter: 10);
    assert!(matches!(
        engine.issue_signed_at(&empty, now, Duration::from_secs(60)),
        Err(CaptchaError::InvalidParameter(_))
    ));

    let mut data = BTreeMap::new();
    data.insert("10".to_owned(), serde_json::json!(true));
    data.insert("2".to_owned(), serde_json::json!("two"));
    data.insert("action".to_owned(), serde_json::json!("signup"));

    let ch = engine
        .issue_signed_with_options(
            &secret,
            Some(&key_secret),
            now,
            Duration::from_secs(60),
            Some(data),
        )
        .unwrap();
    assert!(ch.parameters.key_signature.is_some());
    assert!(ch.signature.is_some());

    let sol = ch.solve().expect("solution found");
    let payload = ch.clone().into_payload(sol.clone());

    assert_eq!(
        KdfPowEngine::verify_payload_at(&empty, &payload, Duration::ZERO, now, None),
        Err(VerifyError::InvalidSignature)
    );

    // Tampering with any parameter or canonical data invalidates outer HMAC
    for tamper_fn in [
        (|p: &mut KdfPayload| p.challenge.parameters.cost += 1) as fn(&mut KdfPayload),
        |p| p.challenge.parameters.nonce.replace_range(0..2, "ff"),
        |p| p.challenge.parameters.key_prefix = "00".to_owned(),
        |p| p.challenge.parameters.key_signature = Some("aa".repeat(32)),
        |p| p.challenge.parameters.expires_at = Some(1_999_999_999),
        |p| {
            if let Some(d) = p.challenge.parameters.data.as_mut() {
                d.insert("action".to_owned(), serde_json::json!("admin"));
            }
        },
    ] {
        let mut tampered = payload.clone();
        tamper_fn(&mut tampered);
        assert_eq!(
            KdfPowEngine::verify_payload_with_options(
                &secret,
                Some(&key_secret),
                PowAlgorithm::Sha256,
                CounterMode::Uint32,
                &tampered,
                Duration::ZERO,
                now + 5,
                None,
            ),
            Err(VerifyError::InvalidSignature)
        );
    }

    // Wrong explicit key_secret triggers WrongSolution with no fallback
    assert_eq!(
        KdfPowEngine::verify_payload_with_options(
            &secret,
            Some(&SecretKey::new("wrong-key-secret")),
            PowAlgorithm::Sha256,
            CounterMode::Uint32,
            &payload,
            Duration::ZERO,
            now + 5,
            None,
        ),
        Err(VerifyError::WrongSolution)
    );

    // Exact expiry boundary (now == exp OK, now == exp + 1 Expired)
    assert_eq!(
        KdfPowEngine::verify_payload_with_options(
            &secret,
            Some(&key_secret),
            PowAlgorithm::Sha256,
            CounterMode::Uint32,
            &payload,
            Duration::ZERO,
            now + 61,
            Some(&store),
        ),
        Err(VerifyError::Expired)
    );
    assert_eq!(
        KdfPowEngine::verify_payload_with_options(
            &secret,
            Some(&key_secret),
            PowAlgorithm::Sha256,
            CounterMode::Uint32,
            &payload,
            Duration::ZERO,
            now + 60,
            Some(&store),
        ),
        Ok(())
    );
    assert_eq!(
        KdfPowEngine::verify_payload_with_options(
            &secret,
            Some(&key_secret),
            PowAlgorithm::Sha256,
            CounterMode::Uint32,
            &payload,
            Duration::ZERO,
            now + 60,
            Some(&store),
        ),
        Err(VerifyError::Replayed)
    );

    // Single-secret Base64 sync + async roundtrip & CounterMode::String
    let single_ch = engine
        .issue_signed_at(&secret, now, Duration::from_secs(60))
        .unwrap();
    let single_sol = single_ch.solve().unwrap();
    let b64 = single_ch.into_payload(single_sol).to_base64().unwrap();
    assert_eq!(
        KdfPowEngine::verify_base64_at(&secret, &b64, Duration::ZERO, now + 10, Some(&store)),
        Ok(())
    );
    assert_eq!(
        KdfPowEngine::verify_base64_at(&secret, &b64, Duration::ZERO, now + 10, Some(&store)),
        Err(VerifyError::Replayed)
    );

    let async_store = InMemoryReplayStore::new(50);
    assert_eq!(
        block_on(KdfPowEngine::verify_base64_at_async(
            &secret,
            &b64,
            Duration::ZERO,
            now + 10,
            &async_store
        )),
        Ok(())
    );
    assert_eq!(
        block_on(KdfPowEngine::verify_base64_at_async(
            &secret,
            &b64,
            Duration::ZERO,
            now + 10,
            &async_store
        )),
        Err(VerifyError::Replayed)
    );

    // CounterMode::String probabilistic verification
    let str_engine = pow_engine!(Sha256, cost: 20, prefix: "0", counter_mode: String);
    let str_ch = str_engine
        .issue_signed_at(&secret, now, Duration::from_secs(60))
        .unwrap();
    let str_sol = str_ch
        .solve_with_options(0, 1, 5_000, CounterMode::String)
        .expect("solve string counter mode");
    let str_payload = str_ch.into_payload(str_sol);
    assert_eq!(
        KdfPowEngine::verify_payload_with_options(
            &secret,
            None,
            PowAlgorithm::Sha256,
            CounterMode::String,
            &str_payload,
            Duration::ZERO,
            now + 5,
            Some(&store),
        ),
        Ok(())
    );
}

#[test]
#[cfg(feature = "pow-argon2")]
fn kdf_pow_v2_argon2id_deterministic_probabilistic_and_clamped() {
    let secret = SecretKey::new("argon2id-secret");
    let store = InMemoryReplayStore::new(50);
    let now = 1_900_000_000u64;

    let engine = pow_engine!(Argon2id, cost: 1, memory_kib: 1024, parallelism: 1, max_counter: 5);
    let ch = engine
        .issue_signed_at(&secret, now, Duration::from_secs(120))
        .unwrap();
    assert_eq!(ch.parameters.algorithm, "ARGON2ID");
    assert_eq!(ch.parameters.memory_cost, Some(1024));
    let sol = ch.solve().unwrap();
    let b64 = ch.into_payload(sol).to_base64().unwrap();
    assert_eq!(
        KdfPowEngine::verify_base64_at(&secret, &b64, Duration::ZERO, now, Some(&store)),
        Ok(())
    );

    let clamped = pow_engine!(Argon2id, cost: 99, memory_kib: 999_999, parallelism: 16);
    assert_eq!(clamped.cost(), 10);
    assert_eq!(clamped.memory_cost(), Some(65_536));
    assert_eq!(clamped.parallelism(), Some(4));

    let prob = pow_engine!(Argon2id, cost: 1, memory_kib: 1024, prefix: "0");
    let svc = captcha_service!(engine: prob, secret: secret, replay_store: store);
    let issued = svc.issue_at(now, Duration::from_secs(60)).unwrap();
    let p_sol = issued.challenge.solve().unwrap();
    assert_eq!(svc.verify_at(issued.token(), &p_sol, now), Ok(()));
}

#[test]
#[cfg(feature = "pow-scrypt")]
fn kdf_pow_v2_scrypt_deterministic_and_power_of_two_clamping() {
    let secret = SecretKey::new("scrypt-secret");
    let store = InMemoryReplayStore::new(50);
    let now = 1_900_000_000u64;

    let engine = pow_engine!(Scrypt, cost: 1024, memory_cost: 1, parallelism: 1, max_counter: 5);
    let ch = engine
        .issue_signed_at(&secret, now, Duration::from_secs(120))
        .unwrap();
    assert_eq!(ch.parameters.algorithm, "SCRYPT");
    assert_eq!(ch.parameters.cost, 1024);
    let sol = ch.solve().unwrap();
    let b64 = ch.into_payload(sol).to_base64().unwrap();
    assert_eq!(
        KdfPowEngine::verify_base64_at(&secret, &b64, Duration::ZERO, now, Some(&store)),
        Ok(())
    );

    // Non-power-of-two rounds up and clamps safely
    let clamped = pow_engine!(Scrypt, cost: 1500, memory_cost: 99, parallelism: 9);
    assert_eq!(clamped.cost(), 2048);
    assert_eq!(clamped.memory_cost(), Some(16));
    assert_eq!(clamped.parallelism(), Some(4));

    let maxed = pow_engine!(Scrypt, cost: 999_999);
    assert_eq!(maxed.cost(), 65_536);
}

#[test]
#[cfg(all(
    feature = "text",
    feature = "puzzle",
    feature = "png",
    feature = "token"
))]
fn expanded_declarative_macros_cover_services_text_shorthands_and_puzzles() {
    let math = captcha!(Hard, mode: Math, theme: Dark, seed: 11);
    assert!(math.prompt().ends_with("=?"));
    assert!(math.is_dark());

    let numeric = text_engine!(Easy, mode: Numeric, theme: Light, length: 6).generate();
    assert_eq!(numeric.answer().len(), 6);
    assert!(!numeric.is_dark());
    assert!(numeric.answer().chars().all(|c| c.is_ascii_digit()));

    let shared_store = std::sync::Arc::new(InMemoryReplayStore::new(50));
    let svc = captcha_service! {
        engine: text_engine!(Medium, text: "M4CR0"),
        secret: "primary-secret",
        ttl_secs: 60,
        leeway_secs: 5,
        consume_on_attempt: true,
        fallback_secrets: ["old-a", "old-b"],
        shared_replay_store: shared_store,
    };
    let issued = svc.issue().unwrap();
    assert_eq!(svc.verify(issued.token(), "m4cr0"), Ok(()));
    assert_eq!(
        svc.verify(issued.token(), "m4cr0"),
        Err(VerifyError::Replayed)
    );

    let slider_svc = captcha_service!(
        engine: slider_engine!(size: (280, 140), tolerance: 6, decoys: 1, dark_mode: true, seed: 3),
        secret: "slider-macro-secret",
        consume_on_attempt: true,
        replay_capacity: 50,
    );
    let s = slider_svc.issue().unwrap();
    assert_eq!(s.challenge.background().width(), 280);
    let tx = s.challenge.expected_x() as i32;
    assert_eq!(slider_svc.verify(s.token(), tx), Ok(()));

    let rotate_svc = captcha_service!(
        engine: rotate_engine!(size: 160, tolerance_deg: 10, dark_mode: true, seed: 9),
        secret: "rotate-macro-secret",
        consume_on_attempt: true,
        replay_capacity: 50,
    );
    let r = rotate_svc.issue().unwrap();
    assert_eq!(r.challenge.image().width(), 160);
    let deg = r.challenge.expected_angle_deg() as i32;
    assert_eq!(rotate_svc.verify(r.token(), deg), Ok(()));

    #[cfg(feature = "jwt")]
    {
        let jwt_svc = captcha_service! {
            engine: text_engine!(Easy, text: "JWT01"),
            secret: "jwt-macro-secret",
            codec: JwtTokenCodec::new(),
            ttl_secs: 60,
            replay_capacity: 50,
        };
        let j = jwt_svc.issue().unwrap();
        assert_eq!(j.token().split('.').count(), 3);
        assert_eq!(jwt_svc.verify(j.token(), "JWT01"), Ok(()));
    }
}
