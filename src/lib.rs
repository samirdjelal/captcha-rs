#![doc(html_root_url = "https://docs.rs/captcha-rs/latest")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(docsrs, feature(doc_cfg))]

//! Modern, fast, zero-`unsafe` CAPTCHA engine for Rust.
//!
//! `captcha-rs` provides a clean, unified architecture across visual text & math CAPTCHAs,
//! pure-Rust vector SVG, PCM WAV audio, KDF Proof-of-Work v2 (`PBKDF2`, `SHA`, `Argon2id`,
//! `Scrypt`), and interactive slider/rotate puzzles — all backed by a single domain-separated,
//! replay-protected [`CaptchaService`] and declarative macros (`captcha_service!`, `text_engine!`,
//! `captcha!`, `pow_engine!`, `slider_engine!`, `rotate_engine!`).
//!
//! # Quick Start
//! ```rust
//! #[cfg(all(feature = "text", feature = "jpeg", feature = "svg", feature = "token"))]
//! {
//!     use captcha_rs::prelude::*;
//!
//!     // 1. Create a reusable, thread-safe service in one declarative block
//!     let service = captcha_service! {
//!         engine: text_engine!(Medium, dark_mode: true),
//!         secret: "server-secret",
//!         ttl_secs: 300,
//!         replay_capacity: 100_000,
//!     };
//!
//!     // 2. Issue a lazy challenge + pure-Rust HMAC-SHA256 token
//!     let issued = service.issue().expect("issue challenge");
//!     let svg = issued.challenge.to_svg();                          // zero pixel rasterization
//!     let jpeg = issued.challenge.to_jpeg_data_uri(80).unwrap();    // lazily rasterized & cached
//!     assert!(svg.starts_with("<svg "));
//!     assert!(jpeg.starts_with("data:image/jpeg;base64,"));
//!
//!     // 3. Verify once (subsequent attempts return Err(VerifyError::Replayed))
//!     let answer = issued.challenge.answer().to_owned();
//!     assert!(service.verify(issued.token(), &answer).is_ok());
//!     assert_eq!(service.verify(issued.token(), &answer), Err(VerifyError::Replayed));
//! }
//! ```

pub mod core;
pub mod error;
pub mod macros;
pub mod prelude;
#[cfg(any(feature = "text", feature = "puzzle"))]
mod rng;

#[cfg(feature = "token")]
#[cfg_attr(docsrs, doc(cfg(feature = "token")))]
pub mod token;

#[cfg(feature = "text")]
#[cfg_attr(docsrs, doc(cfg(feature = "text")))]
pub mod text;

#[cfg(feature = "pow")]
#[cfg_attr(docsrs, doc(cfg(feature = "pow")))]
pub mod pow;

#[cfg(feature = "puzzle")]
#[cfg_attr(docsrs, doc(cfg(feature = "puzzle")))]
pub mod puzzle;

// ------------------------------------------------------------------
// Top-Level Re-Exports
// ------------------------------------------------------------------

pub use core::{
    AsyncReplayStore, Engine, ImageFormat, InMemoryReplayStore, ReplayFuture, ReplayResultFuture,
    ReplayStore, SecretKey,
};
pub use error::{CaptchaError, VerifyError};

#[cfg(feature = "token")]
pub use token::{CaptchaService, HmacTokenCodec, IssuedChallenge, TokenCodec, TokenPayload};

#[cfg(feature = "jwt")]
pub use token::JwtTokenCodec;

#[cfg(feature = "text")]
pub use text::{
    BASIC_CHAR, ChallengeMode, Color, Difficulty, Filter, FontPool, GlyphTransform, NUMERIC_CHAR,
    Palette, TextChallenge, TextEngine, TextEngineBuilder, TextSecret, Theme,
};

#[cfg(feature = "audio")]
pub use text::{AudioVoice, FormantVoice};

#[cfg(feature = "pow")]
pub use pow::{
    AltchaChallenge, AltchaSolution, CounterMode, EffortMode, KdfAlgorithm, KdfChallenge,
    KdfParameters, KdfPayload, KdfPowBuilder, KdfPowEngine, KdfPowSecret, KdfSolution,
    PowAlgorithm, PowChallenge, PowEngine, PowSecret,
};

#[cfg(feature = "puzzle")]
pub use puzzle::{
    RotateBuilder, RotateChallenge, RotateEngine, RotateSecret, SliderBuilder, SliderChallenge,
    SliderEngine, SliderSecret,
};

// Compile- and execute-test all Rust code blocks inside `docs/*.md` on `cargo test --all-features`.
#[cfg(all(doctest, feature = "full"))]
mod _docs_doctests {
    #[doc = include_str!("../docs/ai-reference.md")]
    pub struct AiReference;
    #[doc = include_str!("../docs/getting-started.md")]
    pub struct GettingStarted;
    #[doc = include_str!("../docs/text-and-media.md")]
    pub struct TextAndMedia;
    #[doc = include_str!("../docs/filters-theming-fonts.md")]
    pub struct FiltersThemingFonts;
    #[doc = include_str!("../docs/stateless-verification.md")]
    pub struct StatelessVerification;
    #[doc = include_str!("../docs/pow-and-puzzles.md")]
    pub struct PowAndPuzzles;
    #[doc = include_str!("../docs/macros.md")]
    pub struct Macros;
    #[doc = include_str!("../docs/web-integration.md")]
    pub struct WebIntegration;
    #[doc = include_str!("../docs/architecture-and-security.md")]
    pub struct ArchitectureAndSecurity;
    #[doc = include_str!("../docs/migration.md")]
    pub struct Migration;
}
