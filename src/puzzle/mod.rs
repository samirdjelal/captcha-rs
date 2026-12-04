//! Interactive visual puzzles: [`SliderEngine`] (jigsaw cutout) and [`RotateEngine`]
//! (circular rotate-to-upright).
//!
//! Both engines work standalone via `.generate()` and plug directly into
//! [`crate::token::CaptchaService`] for domain-separated signing and replay protection.

pub mod rotate;
pub mod slider;

pub use rotate::{RotateBuilder, RotateChallenge, RotateEngine, RotateSecret};
pub use slider::{SliderBuilder, SliderChallenge, SliderEngine, SliderSecret};
