#![cfg(feature = "text")]

use captcha_rs::TextEngine;

#[test]
fn test_dos_length_and_dimensions() {
    let challenge = TextEngine::builder()
        .length(100_000_000)
        .width(100_000)
        .height(100_000)
        .interference_lines(100_000)
        .interference_ellipses(100_000)
        .dots(100_000)
        .distortion(100_000)
        .char_rotation(9999.0)
        .char_skew(999.0)
        .generate();

    assert_eq!(challenge.answer().len(), 32);
    assert_eq!(challenge.width(), 2000);
    assert_eq!(challenge.height(), 2000);
}
