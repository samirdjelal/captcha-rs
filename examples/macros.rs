use captcha_rs::prelude::*;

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

    // 2. Declarative service + math engine with custom palette, theme shorthand, and filters
    let service = captcha_service! {
        engine: text_engine! {
            preset: Hard,
            size: (220, 75),
            palette: BRAND_DARK,
            mode: Math,
            filters: [GhostGrid::new(14), Elastic::default()],
        },
        secret: "super-secret-key",
        ttl_secs: 120,
        replay_capacity: 10_000,
    };

    let issued = service.issue()?;
    println!(
        "Math CAPTCHA prompt='{}', answer='{}'",
        issued.challenge.prompt(),
        issued.challenge.answer()
    );

    // 3. Zero-rasterization SVG and WAV audio from the exact same challenge
    let svg = issued.challenge.to_svg();
    let wav = issued.challenge.to_wav();
    println!("SVG: {} bytes | WAV: {} bytes", svg.len(), wav.len());

    // 4. Verify once; block replay
    let ans = issued.challenge.answer().to_owned();
    service.verify(issued.token(), &ans)?;
    println!("First verification: OK");
    assert_eq!(
        service.verify(issued.token(), &ans),
        Err(VerifyError::Replayed)
    );
    println!("Replay attempt: Err(VerifyError::Replayed)");

    // 5. Optional Proof-of-Work & Puzzle macros when enabled via Cargo features
    #[cfg(feature = "pow")]
    {
        let pow_svc = captcha_service!(
            engine: pow_engine!(Pbkdf2Sha256, cost: 200, max_counter: 20),
            secret: "super-secret-key",
            replay_capacity: 10_000,
        );
        let pow = pow_svc.issue()?;
        let sol = pow.challenge.solve().expect("solve KDF PoW");
        pow_svc.verify(pow.token(), &sol)?;
        println!("KDF PoW v2 macro verified at counter={}", sol.counter);
    }

    #[cfg(feature = "puzzle")]
    {
        let slider_svc = captcha_service!(
            engine: slider_engine!(size: (300, 150), tolerance: 6, decoys: 1, dark_mode: true),
            secret: "super-secret-key",
            consume_on_attempt: true,
            replay_capacity: 10_000,
        );
        let slider = slider_svc.issue()?;
        slider_svc.verify(slider.token(), slider.challenge.expected_x() as i32)?;
        println!("Slider macro verified!");
    }

    Ok(())
}
