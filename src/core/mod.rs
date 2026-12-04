//! Core abstractions shared across all CAPTCHA engines, token codecs, and replay stores.

/// Raster output format definitions and shared encoding helpers.
pub mod format;
/// Synchronous and asynchronous single-use replay protection stores.
pub mod replay;
/// Redacted secret key wrapper.
pub mod secret;

pub use format::ImageFormat;
pub use replay::{
    AsyncReplayStore, InMemoryReplayStore, ReplayFuture, ReplayResultFuture, ReplayStore,
};
pub use secret::SecretKey;

use crate::error::CaptchaError;
#[cfg(feature = "token")]
use crate::error::VerifyError;

/// Unified trait implemented by every CAPTCHA engine (`TextEngine`, `PowEngine`,
/// `SliderEngine`, `RotateEngine`, or custom caller engines).
///
/// Every built-in engine works standalone via its inherent `.generate()` method, **and**
/// plugs directly into [`crate::token::CaptchaService`] for domain-separated signing,
/// expiration enforcement, and single-use replay protection.
pub trait Engine: Send + Sync {
    /// Unique domain tag embedded into signed tokens so tokens issued by one engine
    /// (e.g., `"slider-v1"`) can never be replayed against another (e.g., `"text-v1"`).
    const DOMAIN: &'static str;

    /// Public challenge payload delivered to the client (image, SVG, audio, puzzle, or PoW).
    type Challenge;

    /// Verification metadata produced alongside the challenge and sealed inside a token.
    type Secret;

    /// Client-submitted response type validated during verification (e.g. `&str`, `i32`, `u64`).
    type Response<'a>;

    /// Generates a fresh `(Challenge, Secret)` pair.
    fn create(&self) -> Result<(Self::Challenge, Self::Secret), CaptchaError>;

    /// Seals `secret` into a compact, domain-bound byte payload protected by `(key, jti)`.
    ///
    /// # Security Invariant
    /// Token codecs authenticate `sealed` with an outer MAC/signature but encode the payload
    /// in Base64URL without outer encryption. Engines carrying confidential targets (text
    /// answers, puzzle coordinates, rotation angles, etc.) **MUST** either HMAC/hash the
    /// secret or encrypt it with a keystream derived from `(key, jti)` here so plaintext
    /// answers can never be read by decoding the token.
    #[cfg(feature = "token")]
    fn seal(&self, secret: &Self::Secret, key: &SecretKey, jti: &[u8; 16]) -> Vec<u8>;

    /// Verifies `response` against the sealed bytes decoded from a previously authenticated token.
    #[cfg(feature = "token")]
    fn verify_sealed(
        &self,
        sealed: &[u8],
        response: Self::Response<'_>,
        key: &SecretKey,
        jti: &[u8; 16],
    ) -> Result<(), VerifyError>;
}
