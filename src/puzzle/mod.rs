//! Interactive visual puzzles: [`SliderEngine`] (jigsaw cutout) and [`RotateEngine`]
//! (circular rotate-to-upright).
//!
//! Both engines work standalone via `.generate()` and plug directly into
//! [`crate::token::CaptchaService`] for domain-separated signing and replay protection.

pub mod rotate;
pub mod slider;

pub use rotate::{RotateBuilder, RotateChallenge, RotateEngine, RotateSecret};
pub use slider::{SliderBuilder, SliderChallenge, SliderEngine, SliderSecret};

use crate::core::secret::SecretKey;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

/// Encrypts or decrypts an 8-byte puzzle secret using a per-token one-time keystream
/// derived from `(domain, key, jti)`. Combined with the outer token MAC, this provides
/// encrypt-then-MAC confidentiality so targets cannot be extracted by Base64-decoding tokens.
pub(crate) fn mask_sealed_8(
    domain: &[u8],
    key: &SecretKey,
    jti: &[u8; 16],
    mut bytes: [u8; 8],
) -> [u8; 8] {
    let mut kdf = Sha256::new();
    kdf.update(domain);
    kdf.update(key.as_bytes());
    let derived = kdf.finalize();

    let mut mac = Hmac::<Sha256>::new_from_slice(&derived).expect("HMAC accepts any key length");
    mac.update(jti);
    let pad = mac.finalize().into_bytes();

    for (b, p) in bytes.iter_mut().zip(pad.iter()) {
        *b ^= *p;
    }
    bytes
}
