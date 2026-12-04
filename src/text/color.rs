//! Color, [`Palette`], and [`Theme`] primitives with compile-time hex parsing.

use image::Rgb;
use std::borrow::Cow;

const LIGHT_FG: &[Color] = &[
    Color::from_hex("#1d4ed8"), // Cobalt blue
    Color::from_hex("#be123c"), // Crimson rose
    Color::from_hex("#0f766e"), // Deep teal
    Color::from_hex("#7c3aed"), // Vivid violet
    Color::from_hex("#c2410c"), // Burnt orange
];

const DARK_FG: &[Color] = &[
    Color::from_hex("#38bdf8"), // Sky cyan
    Color::from_hex("#a78bfa"), // Soft violet
    Color::from_hex("#34d399"), // Emerald mint
    Color::from_hex("#fbbf24"), // Warm amber
    Color::from_hex("#fb7185"), // Coral pink
];

/// An RGB color value supporting compile-time hex parsing (`Color::from_hex("#38bdf8")`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Color(pub [u8; 3]);

impl Color {
    /// Creates a [`Color`] from RGB channels.
    #[inline]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b])
    }

    /// Parses `#RRGGBB`, `RRGGBB`, `#RGB`, or `RGB` at compile time or runtime.
    pub const fn try_from_hex(hex: &str) -> Option<Self> {
        let bytes = hex.as_bytes();
        let bytes = if !bytes.is_empty() && bytes[0] == b'#' {
            bytes.split_at(1).1
        } else {
            bytes
        };

        match bytes.len() {
            3 => {
                let (Some(r), Some(g), Some(b)) = (
                    hex_nibble(bytes[0]),
                    hex_nibble(bytes[1]),
                    hex_nibble(bytes[2]),
                ) else {
                    return None;
                };
                Some(Self([(r << 4) | r, (g << 4) | g, (b << 4) | b]))
            }
            6 => {
                let (Some(r1), Some(r2), Some(g1), Some(g2), Some(b1), Some(b2)) = (
                    hex_nibble(bytes[0]),
                    hex_nibble(bytes[1]),
                    hex_nibble(bytes[2]),
                    hex_nibble(bytes[3]),
                    hex_nibble(bytes[4]),
                    hex_nibble(bytes[5]),
                ) else {
                    return None;
                };
                Some(Self([(r1 << 4) | r2, (g1 << 4) | g2, (b1 << 4) | b2]))
            }
            _ => None,
        }
    }

    /// Parses `#RRGGBB`, `RRGGBB`, `#RGB`, or `RGB`, panicking on invalid syntax.
    ///
    /// Designed for `const` definitions and [`crate::palette!`]; use [`Color::try_from_hex`]
    /// for untrusted runtime input.
    pub const fn from_hex(hex: &str) -> Self {
        match Self::try_from_hex(hex) {
            Some(c) => c,
            None => panic!("invalid hex color string (expected #RGB or #RRGGBB)"),
        }
    }

    /// Converts to [`image::Rgb<u8>`].
    #[inline]
    pub const fn to_rgb(self) -> Rgb<u8> {
        Rgb(self.0)
    }

    /// Formats as lowercase `#rrggbb`.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }

    /// Linearly interpolates between `self` and `other` by `t` in `0.0..=1.0`.
    #[inline]
    pub fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let inv = 1.0 - t;
        Self([
            (self.0[0] as f32 * inv + other.0[0] as f32 * t).round() as u8,
            (self.0[1] as f32 * inv + other.0[1] as f32 * t).round() as u8,
            (self.0[2] as f32 * inv + other.0[2] as f32 * t).round() as u8,
        ])
    }
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

impl From<[u8; 3]> for Color {
    #[inline]
    fn from(rgb: [u8; 3]) -> Self {
        Self(rgb)
    }
}

impl From<(u8, u8, u8)> for Color {
    #[inline]
    fn from((r, g, b): (u8, u8, u8)) -> Self {
        Self([r, g, b])
    }
}

impl From<Rgb<u8>> for Color {
    #[inline]
    fn from(rgb: Rgb<u8>) -> Self {
        Self(rgb.0)
    }
}

impl From<Color> for [u8; 3] {
    #[inline]
    fn from(c: Color) -> Self {
        c.0
    }
}

impl From<Color> for Rgb<u8> {
    #[inline]
    fn from(c: Color) -> Self {
        Rgb(c.0)
    }
}

/// Complete visual color palette for text CAPTCHA rendering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    /// Solid background color (or gradient start color when `background_gradient_end` is set).
    pub background: Color,
    /// Optional diagonal gradient end color.
    pub background_gradient_end: Option<Color>,
    /// Pool of foreground colors sampled for glyphs and interference strokes.
    pub foreground: Cow<'static, [Color]>,
    /// Drop shadow color used when `drop_shadow` is enabled.
    pub shadow: Color,
}

impl Palette {
    /// Modern light palette: subtle cool-slate gradient with WCAG-friendly vibrant inks.
    pub const fn light() -> Self {
        Self {
            background: Color::from_hex("#f8fafc"),
            background_gradient_end: Some(Color::from_hex("#e2e8f0")),
            foreground: Cow::Borrowed(LIGHT_FG),
            shadow: Color::from_hex("#94a3b8"),
        }
    }

    /// Modern dark palette: deep slate-navy gradient with luminous accessible inks.
    pub const fn dark() -> Self {
        Self {
            background: Color::from_hex("#0f172a"),
            background_gradient_end: Some(Color::from_hex("#1e293b")),
            foreground: Cow::Borrowed(DARK_FG),
            shadow: Color::from_hex("#020617"),
        }
    }

    /// Creates a custom palette from static slices in a `const` context.
    pub const fn from_static(
        background: Color,
        foreground: &'static [Color],
        shadow: Color,
    ) -> Self {
        Self {
            background,
            background_gradient_end: None,
            foreground: Cow::Borrowed(foreground),
            shadow,
        }
    }

    /// Creates a custom palette from owned runtime colors.
    pub fn new(background: impl Into<Color>, foreground: Vec<Color>) -> Self {
        let bg = background.into();
        let is_dark = (bg.0[0] as u16 + bg.0[1] as u16 + bg.0[2] as u16) < 384;
        let fg = if foreground.is_empty() {
            Cow::Borrowed(if is_dark { DARK_FG } else { LIGHT_FG })
        } else {
            Cow::Owned(foreground)
        };
        Self {
            background: bg,
            background_gradient_end: None,
            foreground: fg,
            shadow: if is_dark {
                Color::from_hex("#020617")
            } else {
                Color::from_hex("#94a3b8")
            },
        }
    }

    /// Sets the drop shadow color.
    #[must_use]
    pub const fn with_shadow(mut self, shadow: Color) -> Self {
        self.shadow = shadow;
        self
    }

    /// Sets a smooth diagonal background gradient end color.
    #[must_use]
    pub const fn with_gradient(mut self, end: Color) -> Self {
        self.background_gradient_end = Some(end);
        self
    }

    /// Picks a random foreground color from the palette.
    pub fn pick_foreground(&self, rng: &mut dyn rand::RngCore) -> Color {
        use rand::Rng;
        if self.foreground.is_empty() {
            return LIGHT_FG[0];
        }
        let idx = rng.random_range(0..self.foreground.len());
        self.foreground[idx]
    }

    /// Returns `true` when the background luminance is dark.
    #[inline]
    pub const fn is_dark(&self) -> bool {
        let c = self.background.0;
        (c[0] as u16 + c[1] as u16 + c[2] as u16) < 384
    }
}

/// Visual theme for text CAPTCHA rendering.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Theme {
    /// Modern cool-slate light gradient with crisp high-contrast inks (default).
    #[default]
    Light,
    /// Modern deep slate-navy dark gradient with luminous accessible inks.
    Dark,
    /// Caller-supplied custom [`Palette`].
    Custom(Palette),
}

impl Theme {
    /// Resolves this theme into a concrete [`Palette`].
    pub fn palette(&self) -> Palette {
        match self {
            Self::Light => Palette::light(),
            Self::Dark => Palette::dark(),
            Self::Custom(p) => p.clone(),
        }
    }

    /// Returns `true` when this theme uses a dark background.
    #[inline]
    pub fn is_dark(&self) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::Custom(p) => p.is_dark(),
        }
    }
}
