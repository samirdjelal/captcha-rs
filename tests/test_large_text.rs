#![cfg(feature = "text")]

use captcha_rs::TextEngine;

#[test]
fn test_large_text_is_clamped() {
    let large_text = "A".repeat(10_000_000);
    let challenge = TextEngine::builder().text(large_text).generate();
    assert_eq!(challenge.answer().len(), 32);
    let img = challenge.to_image();
    assert_eq!(img.width(), challenge.width());
}
