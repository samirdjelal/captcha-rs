//! Open-licensed embedded fonts and custom [`FontPool`] management.

use crate::error::CaptchaError;
use ab_glyph::FontArc;
use rand::{Rng, RngCore};
use std::sync::{Arc, OnceLock};

static SANS_FONT: OnceLock<FontArc> = OnceLock::new();
static SERIF_FONT: OnceLock<FontArc> = OnceLock::new();
static MONO_FONT: OnceLock<FontArc> = OnceLock::new();
static DEFAULT_POOL: OnceLock<FontPool> = OnceLock::new();
static MULTI_POOL: OnceLock<FontPool> = OnceLock::new();

/// Returns the default embedded SIL OFL-1.1 sans-serif font (`Liberation Sans Bold`).
pub fn default_font() -> FontArc {
    SANS_FONT
        .get_or_init(|| {
            FontArc::try_from_slice(include_bytes!("../../fonts/LiberationSans-Bold.ttf"))
                .expect("embedded LiberationSans-Bold.ttf is valid")
        })
        .clone()
}

fn serif_font() -> FontArc {
    SERIF_FONT
        .get_or_init(|| {
            FontArc::try_from_slice(include_bytes!("../../fonts/LiberationSerif-Bold.ttf"))
                .expect("embedded LiberationSerif-Bold.ttf is valid")
        })
        .clone()
}

fn mono_font() -> FontArc {
    MONO_FONT
        .get_or_init(|| {
            FontArc::try_from_slice(include_bytes!("../../fonts/LiberationMono-Bold.ttf"))
                .expect("embedded LiberationMono-Bold.ttf is valid")
        })
        .clone()
}

/// Cheaply cloneable, thread-safe pool of fonts sampled per character during rendering.
#[derive(Debug, Clone)]
pub struct FontPool {
    fonts: Arc<[FontArc]>,
}

impl FontPool {
    /// Returns a single-font pool with `Liberation Sans Bold` (SIL OFL-1.1).
    pub fn default_sans() -> Self {
        DEFAULT_POOL
            .get_or_init(|| Self {
                fonts: Arc::from([default_font()]),
            })
            .clone()
    }

    /// Returns a 3-font pool (`Liberation Sans Bold`, `Liberation Serif Bold`, `Liberation Mono Bold`).
    pub fn builtin_multi() -> Self {
        MULTI_POOL
            .get_or_init(|| Self {
                fonts: Arc::from([default_font(), serif_font(), mono_font()]),
            })
            .clone()
    }

    /// Creates a single-font pool from raw TTF/OTF bytes.
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Self, CaptchaError> {
        let font = FontArc::try_from_vec(bytes.into())
            .map_err(|e| CaptchaError::InvalidFont(e.to_string()))?;
        Ok(Self {
            fonts: Arc::from([font]),
        })
    }

    /// Creates a multi-font pool from an iterator of raw TTF/OTF byte buffers.
    pub fn from_bytes_list<I, B>(list: I) -> Result<Self, CaptchaError>
    where
        I: IntoIterator<Item = B>,
        B: Into<Vec<u8>>,
    {
        let mut fonts = Vec::new();
        for item in list {
            let font = FontArc::try_from_vec(item.into())
                .map_err(|e| CaptchaError::InvalidFont(e.to_string()))?;
            fonts.push(font);
        }
        Self::from_fonts(fonts)
    }

    /// Creates a pool from pre-parsed [`ab_glyph::FontArc`] instances.
    pub fn from_fonts(fonts: Vec<FontArc>) -> Result<Self, CaptchaError> {
        if fonts.is_empty() {
            return Err(CaptchaError::EmptyFontPool);
        }
        Ok(Self {
            fonts: Arc::from(fonts),
        })
    }

    /// Returns the number of fonts in this pool.
    #[inline]
    pub fn len(&self) -> usize {
        self.fonts.len()
    }

    /// Always returns `false` because a [`FontPool`] is guaranteed non-empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.fonts.is_empty()
    }

    /// Exposes the loaded font slice.
    #[inline]
    pub fn as_slice(&self) -> &[FontArc] {
        &self.fonts
    }

    /// Randomly picks a font from this pool.
    #[inline]
    pub fn pick(&self, rng: &mut dyn RngCore) -> &FontArc {
        if self.fonts.len() == 1 {
            return &self.fonts[0];
        }
        let idx = rng.random_range(0..self.fonts.len());
        &self.fonts[idx]
    }
}

impl Default for FontPool {
    fn default() -> Self {
        Self::builtin_multi()
    }
}
