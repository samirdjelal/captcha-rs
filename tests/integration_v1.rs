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
