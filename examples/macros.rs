use captcha_rs::prelude::*;
use std::time::Duration;

const BRAND_DARK: Palette = palette! {
    bg: "#0f172a",
    gradient: "#1e293b",
    fg: ["#38bdf8", "#a78bfa", "#34d399", "#fbbf24"],
    shadow: "#020617",
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. One-line macro (defaults to Difficulty::Medium + modern Theme::Light/Dark)
    let quick = captcha!(Medium, dark_mode: true);
    println!("Quick Medium CAPTCHA: {}", quick.answer());

    // 2. Reusable declarative engine with custom palette, math mode, and filters
    let engine = text_engine! {
        preset: Hard,
        size: (220, 75),
        palette: BRAND_DARK,
        mode: ChallengeMode::Math,
        filters: [GhostGrid::new(14), Elastic::default()],
    };

    // 3. Issue via unified CaptchaService (pure-Rust HMAC tokens + replay protection)
    let service = CaptchaService::new(engine, SecretKey::new("super-secret-key"))
        .ttl(Duration::from_secs(120))
        .replay_store(InMemoryReplayStore::new(10_000));

    let issued = service.issue()?;
    println!(
        "Math CAPTCHA prompt='{}', answer='{}'",
        issued.challenge.prompt(),
        issued.challenge.answer()
    );

    // 4. Zero-rasterization SVG and WAV audio from the exact same challenge
    let svg = issued.challenge.to_svg();
    let wav = issued.challenge.to_wav();
    println!("SVG: {} bytes | WAV: {} bytes", svg.len(), wav.len());

    // 5. Verify once; block replay
    let ans = issued.challenge.answer().to_owned();
    service.verify(issued.token(), &ans)?;
    println!("First verification: OK");
    assert_eq!(
        service.verify(issued.token(), &ans),
        Err(VerifyError::Replayed)
    );
    println!("Replay attempt: Err(VerifyError::Replayed)");

    Ok(())
}
