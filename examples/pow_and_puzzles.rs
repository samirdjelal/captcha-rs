use captcha_rs::prelude::*;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secret = SecretKey::new("my-production-secret");
    let store = InMemoryReplayStore::new(10_000);

    // 1. Invisible Proof-of-Work via unified CaptchaService
    println!("--- 1. Proof-of-Work (Unified CaptchaService) ---");
    let pow_service = CaptchaService::new(PowEngine::new(5_000), secret.clone())
        .ttl(Duration::from_secs(120))
        .replay_store(store.clone());
    let pow_issued = pow_service.issue()?;
    let nonce = pow_issued.challenge.solve().expect("solve PoW");
    pow_service.verify(pow_issued.token(), nonce)?;
    println!("PoW solved at nonce={nonce} and verified!");
    assert_eq!(
        pow_service.verify(pow_issued.token(), nonce),
        Err(VerifyError::Replayed)
    );

    // 1b. ALTCHA drop-in widget wire format
    let altcha = PowEngine::new(5_000).issue_altcha(&secret, Duration::from_secs(120))?;
    let sol = altcha.solve().expect("solve ALTCHA");
    let payload_b64 = sol.to_base64()?;
    PowEngine::verify_altcha_base64(&secret, &payload_b64, Duration::ZERO, Some(&store))?;
    println!("ALTCHA payload verified (number={})!", sol.number);

    // 2. Interactive Slider Jigsaw Puzzle via unified CaptchaService
    println!("\n--- 2. Interactive Slider Jigsaw Puzzle ---");
    let slider_service = CaptchaService::new(
        SliderEngine::builder()
            .size(300, 150)
            .tolerance(6)
            .dark_mode(true)
            .build(),
        secret.clone(),
    )
    .replay_store(store.clone());

    let slider_issued = slider_service.issue()?;
    let target_x = slider_issued.challenge.expected_x();
    slider_service.verify(slider_issued.token(), target_x as i32 + 3)?;
    println!(
        "Slider target x={target_x}, y={}, verified within +/-{}px!",
        slider_issued.challenge.y(),
        slider_issued.challenge.tolerance()
    );

    // 3. Interactive Rotate-to-Upright Puzzle via unified CaptchaService
    println!("\n--- 3. Interactive Rotate-to-Upright Puzzle ---");
    let rotate_service = CaptchaService::new(
        RotateEngine::builder()
            .size(180)
            .tolerance_deg(12)
            .dark_mode(true)
            .build(),
        secret,
    )
    .replay_store(store);

    let rotate_issued = rotate_service.issue()?;
    let target_deg = rotate_issued.challenge.expected_angle_deg();
    rotate_service.verify(rotate_issued.token(), target_deg as i32)?;
    println!(
        "Rotate target={target_deg}deg (+/-{}deg) verified!",
        rotate_issued.challenge.tolerance_deg()
    );

    Ok(())
}
