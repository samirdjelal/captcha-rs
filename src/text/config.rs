//! Configuration types, presets, challenge modes, and DoS limits for text CAPTCHAs.

use crate::text::color::{Palette, Theme};
use crate::text::font::FontPool;
use rand::{Rng, RngCore};

/// Default alphanumeric alphabet excluding visually ambiguous glyphs (`0/O/o/1/I/i/L/l`).
pub const BASIC_CHAR: [char; 54] = [
    '2', '3', '4', '5', '6', '7', '8', '9', 'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'J', 'K', 'M',
    'N', 'P', 'Q', 'R', 'S', 'T', 'U', 'V', 'W', 'X', 'Y', 'Z', 'a', 'b', 'c', 'd', 'e', 'f', 'g',
    'h', 'j', 'k', 'm', 'n', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z',
];

/// Numeric digits `0..=9`.
pub const NUMERIC_CHAR: [char; 10] = ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'];

/// Maximum allowed CAPTCHA text length (DoS clamp).
pub const MAX_LENGTH: usize = 32;
/// Minimum allowed image width in pixels.
pub const MIN_WIDTH: u32 = 30;
/// Maximum allowed image width in pixels (DoS clamp).
pub const MAX_WIDTH: u32 = 2000;
/// Minimum allowed image height in pixels.
pub const MIN_HEIGHT: u32 = 20;
/// Maximum allowed image height in pixels (DoS clamp).
pub const MAX_HEIGHT: u32 = 2000;

/// Tuned difficulty presets for [`crate::text::TextEngine`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Difficulty {
    /// Ultra-fast upright layout with light interference (ideal for tests and extreme throughput).
    Minimal,
    /// Low-friction human-friendly preset: 4 chars, gentle rotation/skew, light wave.
    Easy,
    /// Recommended general-purpose default: 5 chars, 3-font pool, rotation, skew, ghost grid, wave.
    #[default]
    Medium,
    /// High-security preset: 6 chars, drop shadows, translucent dots, stronger transforms & wave.
    Hard,
    /// Maximum visual deterrence: 7 overlapping chars, dense grid, heavy curves, dots, and noise.
    Extreme,
}

/// Content generation mode for [`crate::text::TextEngine`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ChallengeMode {
    /// Random alphanumeric string from the configured alphabet (default).
    #[default]
    Alphanumeric,
    /// Random numeric digits (`0`–`9`).
    Numeric,
    /// Human-friendly arithmetic prompt (renders `"8+11=?"`, verifies `"19"`).
    Math,
}

/// Per-character anti-OCR geometric transformation settings.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GlyphTransform {
    /// Maximum random rotation per character in degrees (`0.0..=60.0`).
    pub max_rotation_deg: f32,
    /// Maximum random horizontal shear factor per character (`0.0..=0.6`).
    pub max_skew: f32,
    /// Fractional random scale jitter per character (`0.0..=0.45`, e.g. `0.15` = ±15%).
    pub scale_jitter: f32,
    /// Maximum random horizontal offset jitter in pixels (`0..=30`).
    pub offset_jitter_x: i32,
    /// Maximum random vertical offset jitter in pixels (`0..=30`).
    pub offset_jitter_y: i32,
    /// Horizontal overlap pull in pixels (`-20..=20`; positive pulls characters closer).
    pub overlap: i32,
}

impl GlyphTransform {
    /// Returns `true` when all geometric transforms are disabled (enabling the fast upright path).
    #[inline]
    pub fn is_identity(&self) -> bool {
        self.max_rotation_deg == 0.0
            && self.max_skew == 0.0
            && self.scale_jitter == 0.0
            && self.offset_jitter_x == 0
            && self.offset_jitter_y == 0
            && self.overlap == 0
    }
}

/// Internal immutable configuration snapshot shared by `TextEngine` and lazy `TextChallenge`.
#[derive(Debug, Clone)]
pub(crate) struct TextConfig {
    pub fixed_text: Option<String>,
    pub length: usize,
    pub characters: Vec<char>,
    pub width: u32,
    pub height: u32,
    pub theme: Theme,
    pub custom_palette: Option<Palette>,
    pub complexity: u32,
    pub drop_shadow: bool,
    pub interference_lines: usize,
    pub interference_ellipses: usize,
    pub distortion: u32,
    pub mode: ChallengeMode,
    pub fonts: FontPool,
    pub transform: GlyphTransform,
    pub grid_spacing: u32,
    pub dots: usize,
    pub case_sensitive: bool,
    pub seed: Option<u64>,
}

impl TextConfig {
    pub(crate) fn resolved_palette(&self) -> Palette {
        match &self.custom_palette {
            Some(p) => p.clone(),
            None => self.theme.palette(),
        }
    }

    pub(crate) fn is_dark(&self) -> bool {
        match &self.custom_palette {
            Some(p) => p.is_dark(),
            None => self.theme.is_dark(),
        }
    }

    /// Generates `(answer, prompt)` for this configuration.
    pub(crate) fn generate_text(&self, rng: &mut dyn RngCore) -> (String, String) {
        if let Some(ref explicit) = self.fixed_text
            && !explicit.is_empty()
        {
            return (explicit.clone(), explicit.clone());
        }

        match self.mode {
            ChallengeMode::Alphanumeric => {
                let chars: &[char] = if self.characters.is_empty() {
                    &BASIC_CHAR
                } else {
                    &self.characters
                };
                let mut text = String::with_capacity(self.length);
                for _ in 0..self.length {
                    text.push(chars[rng.random_range(0..chars.len())]);
                }
                (text.clone(), text)
            }
            ChallengeMode::Numeric => {
                let mut text = String::with_capacity(self.length);
                for _ in 0..self.length {
                    text.push(NUMERIC_CHAR[rng.random_range(0..NUMERIC_CHAR.len())]);
                }
                (text.clone(), text)
            }
            ChallengeMode::Math => match rng.random_range(0..3u8) {
                0 => {
                    let a: u32 = rng.random_range(2..=19);
                    let b: u32 = rng.random_range(1..=15);
                    ((a + b).to_string(), format!("{a}+{b}=?"))
                }
                1 => {
                    let a: u32 = rng.random_range(6..=25);
                    let b: u32 = rng.random_range(1..=a);
                    ((a - b).to_string(), format!("{a}-{b}=?"))
                }
                _ => {
                    let a: u32 = rng.random_range(2..=9);
                    let b: u32 = rng.random_range(2..=9);
                    ((a * b).to_string(), format!("{a}x{b}=?"))
                }
            },
        }
    }
}
