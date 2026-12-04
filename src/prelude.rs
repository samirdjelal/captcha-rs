//! Convenient glob import for everyday `captcha-rs` usage.
//!
//! ```rust
//! use captcha_rs::prelude::*;
//!
//! let challenge = captcha!(Medium, dark_mode: true);
//! assert_eq!(challenge.answer().len(), 5);
//! ```

pub use crate::core::{
    AsyncReplayStore, Engine, ImageFormat, InMemoryReplayStore, ReplayResultFuture, ReplayStore,
    SecretKey,
};
pub use crate::error::{CaptchaError, VerifyError};

#[cfg(feature = "token")]
pub use crate::token::{CaptchaService, HmacTokenCodec, IssuedChallenge, TokenCodec};

#[cfg(feature = "jwt")]
pub use crate::token::JwtTokenCodec;

#[cfg(feature = "text")]
pub use crate::text::{
    ChallengeMode, Color, Difficulty, FontPool, GlyphTransform, Palette, TextChallenge, TextEngine,
    TextEngineBuilder, TextSecret, Theme,
    filter::{
        BezierLines, Dots, Elastic, Ellipses, Filter, FnFilter, GaussianNoise, GhostGrid,
        SaltAndPepper, Wave,
    },
};

#[cfg(feature = "audio")]
pub use crate::text::{AudioVoice, FormantVoice};

#[cfg(feature = "text")]
pub use crate::{captcha, filters, font_pool, palette, text_engine};

#[cfg(feature = "pow")]
pub use crate::pow::{
    AltchaChallenge, AltchaSolution, PowAlgorithm, PowChallenge, PowEngine, PowSecret,
};

#[cfg(feature = "puzzle")]
pub use crate::puzzle::{
    RotateBuilder, RotateChallenge, RotateEngine, RotateSecret, SliderBuilder, SliderChallenge,
    SliderEngine, SliderSecret,
};
