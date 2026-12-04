use captcha_rs::prelude::*;
use std::time::Duration;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secret = SecretKey::new("my-super-secret-key");
    let store = InMemoryReplayStore::new(100_000);

    // 1. Create a reusable, thread-safe service with pure-Rust HMAC-SHA256 tokens
    let service = CaptchaService::new(TextEngine::medium(), secret)
        .ttl(Duration::from_secs(300))
        .replay_store(store);

    println!("--- captcha-rs Stateless Verification ---");

    // 2. Issue challenge + signed token (lazy rendering: pixels render only when requested)
    let issued = service.issue()?;
    let jpeg_uri = issued.challenge.to_jpeg_data_uri(80)?;
    let answer = issued.challenge.answer().to_owned();

    println!("Prompt: {}", issued.challenge.prompt());
    println!("Answer: {answer}");
    println!("JPEG URI (truncated): {}...", &jpeg_uri[..50]);
    println!("Token: {}", issued.token());

    // 3. Wrong solution fails without burning the token
    assert_eq!(
        service.verify(issued.token(), "wrong123"),
        Err(VerifyError::WrongSolution)
    );
    println!("\nWrong solution rejected as expected.");

    // 4. Correct solution succeeds (case-insensitive by default) and burns the token
    service.verify(issued.token(), &answer.to_lowercase())?;
    println!("Correct solution verified!");

    // 5. Replaying the same solved token is blocked
    assert_eq!(
        service.verify(issued.token(), &answer),
        Err(VerifyError::Replayed)
    );
    println!("Replay attack blocked (Err(VerifyError::Replayed)).");

    Ok(())
}
