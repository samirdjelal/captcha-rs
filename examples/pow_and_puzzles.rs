use captcha_rs::prelude::*;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secret = SecretKey::new("my-production-secret");
    let store = InMemoryReplayStore::new(10_000);

    // 1. Next-gen KDF Proof-of-Work v2 via unified CaptchaService (0-KDF verify!)
    println!("--- 1. KDF Proof-of-Work v2 (Unified CaptchaService) ---");
    let kdf_service = captcha_service! {
        engine: pow_engine!(Pbkdf2Sha256, cost: 500, max_counter: 25),
        secret: secret.clone(),
        ttl_secs: 120,
        replay_store: store.clone(),
    };
    let kdf_issued = kdf_service.issue()?;
    let kdf_sol = kdf_issued.challenge.solve().expect("solve KDF PoW");
    kdf_service.verify(kdf_issued.token(), &kdf_sol)?;
    println!(
        "KDF PoW v2 verified (counter={}, key={}...)",
        kdf_sol.counter,
        &kdf_sol.derived_key[..16]
    );
    assert_eq!(
        kdf_service.verify(kdf_issued.token(), &kdf_sol),
        Err(VerifyError::Replayed)
    );

    // 1b. Self-signed KDF PoW v2 JSON wire format (Base64 payload)
    let signed_v2 = pow_engine!(Pbkdf2Sha256, cost: 500, max_counter: 25)
        .issue_signed(&secret, Duration::from_secs(120))?;
    let sol_v2 = signed_v2.solve().expect("solve signed KDF PoW");
    let payload_b64 = signed_v2.into_payload(sol_v2).to_base64()?;
    KdfPowEngine::verify_base64(&secret, &payload_b64, Duration::ZERO, Some(&store))?;
    println!("Self-signed KDF PoW v2 Base64 payload verified!");

    // 1c. Legacy Proof-of-Work v1 via CaptchaService
    let pow_service = captcha_service!(
        engine: PowEngine::new(5_000),
        secret: secret.clone(),
        ttl_secs: 120,
        replay_store: store.clone(),
    );
    let pow_issued = pow_service.issue()?;
    let nonce = pow_issued.challenge.solve().expect("solve PoW v1");
    pow_service.verify(pow_issued.token(), nonce)?;
    println!("Legacy PoW v1 solved at nonce={nonce} and verified!");

    // 2. Interactive Slider Jigsaw Puzzle via unified CaptchaService
    println!("\n--- 2. Interactive Slider Jigsaw Puzzle ---");
    let slider_service = captcha_service! {
        engine: slider_engine!(size: (300, 150), tolerance: 6, decoys: 1, dark_mode: true),
        secret: secret.clone(),
        consume_on_attempt: true,
        replay_store: store.clone(),
    };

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
    let rotate_service = captcha_service! {
        engine: rotate_engine!(size: 180, tolerance_deg: 12, dark_mode: true),
        secret: secret,
        consume_on_attempt: true,
        replay_store: store,
    };

    let rotate_issued = rotate_service.issue()?;
    let target_deg = rotate_issued.challenge.expected_angle_deg();
    rotate_service.verify(rotate_issued.token(), target_deg as i32)?;
    println!(
        "Rotate target={target_deg}deg (+/-{}deg) verified!",
        rotate_issued.challenge.tolerance_deg()
    );

    Ok(())
}
