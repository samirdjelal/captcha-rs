//! Visual text & math CAPTCHA engine with lazy `OnceLock` rasterization, SVG, and WAV audio.

pub mod color;
pub mod config;
pub mod filter;
pub mod font;
pub(crate) mod render;

pub use color::{Color, Palette, Theme};
pub use config::{BASIC_CHAR, ChallengeMode, Difficulty, GlyphTransform, NUMERIC_CHAR};
pub use filter::Filter;
pub use font::FontPool;
#[cfg(feature = "audio")]
pub use render::audio::{AudioVoice, FormantVoice};

use crate::core::Engine;
use crate::core::format::{ImageFormat, encode_data_uri, encode_dynamic_image};
#[cfg(feature = "token")]
use crate::core::secret::SecretKey;
use crate::error::CaptchaError;
#[cfg(feature = "token")]
use crate::error::VerifyError;
use crate::rng::CaptchaRng;
use crate::text::config::{MAX_HEIGHT, MAX_LENGTH, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH, TextConfig};
use crate::text::render::raster::render_raster;
use ab_glyph::FontArc;
use image::DynamicImage;
use rand::Rng;
use std::path::Path;
use std::sync::{Arc, OnceLock};

#[cfg(feature = "token")]
const TEXT_SEAL_DOMAIN: &[u8] = b"captcha-rs:engine:text-seal:v1\0";

/// Reusable, immutable, `Clone + Send + Sync` visual text & math CAPTCHA engine.
///
/// Defaults to [`Difficulty::Medium`] with [`Theme::Light`] (modern slate gradient).
/// Works standalone via [`TextEngine::generate`] or inside [`crate::token::CaptchaService`].
#[derive(Clone)]
pub struct TextEngine {
    config: Arc<TextConfig>,
    filters: Arc<[Box<dyn Filter>]>,
}

impl std::fmt::Debug for TextEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextEngine")
            .field("width", &self.config.width)
            .field("height", &self.config.height)
            .field("mode", &self.config.mode)
            .field("fonts", &self.config.fonts.len())
            .field("case_sensitive", &self.config.case_sensitive)
            .field("custom_filters", &self.filters.len())
            .finish()
    }
}

impl Default for TextEngine {
    fn default() -> Self {
        Self::medium()
    }
}

impl TextEngine {
    /// Starts configuring a [`TextEngine`] with [`Difficulty::Medium`] secure defaults.
    pub fn builder() -> TextEngineBuilder {
        TextEngineBuilder::preset(Difficulty::Medium)
    }

    /// Starts configuring a [`TextEngine`] from a specific [`Difficulty`] preset.
    pub fn preset(difficulty: Difficulty) -> TextEngineBuilder {
        TextEngineBuilder::preset(difficulty)
    }

    /// Shorthand for an ultra-fast [`Difficulty::Minimal`] engine.
    pub fn minimal() -> Self {
        Self::preset(Difficulty::Minimal).build()
    }

    /// Shorthand for a [`Difficulty::Easy`] engine.
    pub fn easy() -> Self {
        Self::preset(Difficulty::Easy).build()
    }

    /// Shorthand for a [`Difficulty::Medium`] engine (default).
    pub fn medium() -> Self {
        Self::preset(Difficulty::Medium).build()
    }

    /// Shorthand for a [`Difficulty::Hard`] engine.
    pub fn hard() -> Self {
        Self::preset(Difficulty::Hard).build()
    }

    /// Shorthand for a [`Difficulty::Extreme`] engine.
    pub fn extreme() -> Self {
        Self::preset(Difficulty::Extreme).build()
    }

    /// Generates a new lazy [`TextChallenge`] (takes `< 1 µs`; raster pixels render on demand).
    pub fn generate(&self) -> TextChallenge {
        let mut rng = CaptchaRng::from_seed(self.config.seed);
        let (answer, prompt) = self.config.generate_text(&mut rng);
        let render_seed: u64 = rng.random();
        TextChallenge {
            answer,
            prompt,
            render_seed,
            config: Arc::clone(&self.config),
            filters: Arc::clone(&self.filters),
            raster_cache: OnceLock::new(),
        }
    }

    /// Generates a deterministic [`TextChallenge`] using an explicit per-call PRNG seed.
    pub fn generate_with_seed(&self, seed: u64) -> TextChallenge {
        let mut rng = CaptchaRng::from_seed(Some(seed));
        let (answer, prompt) = self.config.generate_text(&mut rng);
        // Derive an independent render seed from the generator RNG stream
        let render_seed: u64 = rng.random();
        TextChallenge {
            answer,
            prompt,
            render_seed,
            config: Arc::clone(&self.config),
            filters: Arc::clone(&self.filters),
            raster_cache: OnceLock::new(),
        }
    }
}

/// Verification secret produced by [`TextEngine::create`] and sealed inside stateless tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSecret {
    /// Expected answer string.
    pub answer: String,
}

impl Engine for TextEngine {
    const DOMAIN: &'static str = "text-v1";
    type Challenge = TextChallenge;
    type Secret = TextSecret;
    type Response<'a> = &'a str;

    fn create(&self) -> Result<(Self::Challenge, Self::Secret), CaptchaError> {
        let mut rng = CaptchaRng::from_seed(self.config.seed);
        let (answer, prompt) = self.config.generate_text(&mut rng);
        let render_seed: u64 = rng.random();

        let challenge = TextChallenge {
            answer: answer.clone(),
            prompt,
            render_seed,
            config: Arc::clone(&self.config),
            filters: Arc::clone(&self.filters),
            raster_cache: OnceLock::new(),
        };
        Ok((challenge, TextSecret { answer }))
    }

    #[cfg(feature = "token")]
    fn seal(&self, secret: &Self::Secret, key: &SecretKey, jti: &[u8; 16]) -> Vec<u8> {
        let normalized = normalize_answer(&secret.answer, self.config.case_sensitive);
        compute_text_mac(key.as_bytes(), jti, &normalized).to_vec()
    }

    #[cfg(feature = "token")]
    fn verify_sealed(
        &self,
        sealed: &[u8],
        response: Self::Response<'_>,
        key: &SecretKey,
        jti: &[u8; 16],
    ) -> Result<(), VerifyError> {
        use subtle::ConstantTimeEq;
        if sealed.len() != 32 {
            return Err(VerifyError::MalformedPayload);
        }
        let normalized = normalize_answer(response, self.config.case_sensitive);
        let expected = compute_text_mac(key.as_bytes(), jti, &normalized);
        if bool::from(sealed.ct_eq(&expected)) {
            Ok(())
        } else {
            Err(VerifyError::WrongSolution)
        }
    }
}

#[cfg(feature = "token")]
fn normalize_answer(input: &str, case_sensitive: bool) -> String {
    let trimmed = input.trim();
    if case_sensitive {
        trimmed.to_owned()
    } else {
        trimmed.to_lowercase()
    }
}

#[cfg(feature = "token")]
fn compute_text_mac(secret: &[u8], jti: &[u8; 16], normalized: &str) -> [u8; 32] {
    use hmac::{Hmac, Mac};
    use sha2::{Digest, Sha256};

    let mut kdf = Sha256::new();
    kdf.update(TEXT_SEAL_DOMAIN);
    kdf.update(secret);
    let key = kdf.finalize();

    let mut mac = Hmac::<Sha256>::new_from_slice(&key).expect("HMAC accepts any key length");
    mac.update(jti);
    mac.update(b":");
    mac.update(normalized.as_bytes());
    mac.finalize().into_bytes().into()
}

/// Fluent builder for constructing a reusable [`TextEngine`].
///
/// Every parameter is automatically clamped to DoS-safe bounds.
pub struct TextEngineBuilder {
    config: TextConfig,
    filters: Vec<Box<dyn Filter>>,
}

impl Default for TextEngineBuilder {
    fn default() -> Self {
        Self::preset(Difficulty::Medium)
    }
}

impl TextEngineBuilder {
    /// Creates a builder pre-configured for the specified [`Difficulty`] preset.
    pub fn preset(difficulty: Difficulty) -> Self {
        let base = Self {
            config: TextConfig {
                fixed_text: None,
                length: 5,
                characters: BASIC_CHAR.to_vec(),
                width: 190,
                height: 64,
                theme: Theme::Light,
                custom_palette: None,
                complexity: 2,
                drop_shadow: false,
                interference_lines: 3,
                interference_ellipses: 2,
                distortion: 2,
                mode: ChallengeMode::Alphanumeric,
                fonts: FontPool::builtin_multi(),
                transform: GlyphTransform::default(),
                grid_spacing: 0,
                dots: 0,
                case_sensitive: false,
                seed: None,
            },
            filters: Vec::new(),
        };

        match difficulty {
            Difficulty::Minimal => base
                .length(5)
                .size(130, 40)
                .multi_font(false)
                .distortion(0)
                .complexity(1)
                .interference_lines(2)
                .interference_ellipses(1),
            Difficulty::Easy => base
                .length(4)
                .size(160, 56)
                .multi_font(false)
                .char_rotation(10.0)
                .char_skew(0.10)
                .char_offset_jitter(2, 3)
                .distortion(1)
                .complexity(1)
                .interference_lines(2)
                .interference_ellipses(1),
            Difficulty::Medium => base
                .length(5)
                .size(190, 64)
                .multi_font(true)
                .char_rotation(18.0)
                .char_skew(0.18)
                .char_scale_jitter(0.14)
                .char_offset_jitter(3, 4)
                .char_overlap(2)
                .grid(16)
                .distortion(2)
                .complexity(2)
                .interference_lines(3)
                .interference_ellipses(2),
            Difficulty::Hard => base
                .length(6)
                .size(230, 78)
                .multi_font(true)
                .char_rotation(24.0)
                .char_skew(0.24)
                .char_scale_jitter(0.18)
                .char_offset_jitter(4, 5)
                .char_overlap(3)
                .drop_shadow(true)
                .grid(14)
                .dots(35)
                .distortion(3)
                .complexity(3)
                .interference_lines(4)
                .interference_ellipses(3),
            Difficulty::Extreme => base
                .length(7)
                .size(270, 90)
                .multi_font(true)
                .char_rotation(30.0)
                .char_skew(0.30)
                .char_scale_jitter(0.22)
                .char_offset_jitter(5, 6)
                .char_overlap(5)
                .drop_shadow(true)
                .grid(11)
                .dots(60)
                .distortion(4)
                .complexity(4)
                .interference_lines(6)
                .interference_ellipses(4),
        }
    }

    /// Sets an explicit text string (clamped to 32 characters; useful for tests/demos).
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        let s: String = text.into().chars().take(MAX_LENGTH).collect();
        self.config.fixed_text = Some(s);
        self
    }

    /// Sets the number of generated characters (`1..=32`).
    #[must_use]
    pub fn length(mut self, length: usize) -> Self {
        self.config.length = length.clamp(1, MAX_LENGTH);
        self
    }

    /// Sets a custom character alphabet for random generation.
    #[must_use]
    pub fn chars(mut self, chars: Vec<char>) -> Self {
        self.config.characters = chars;
        self
    }

    /// Sets image dimensions in pixels (`width`: `30..=2000`, `height`: `20..=2000`).
    #[must_use]
    pub fn size(self, width: u32, height: u32) -> Self {
        self.width(width).height(height)
    }

    /// Sets image width in pixels (`30..=2000`).
    #[must_use]
    pub fn width(mut self, width: u32) -> Self {
        self.config.width = width.clamp(MIN_WIDTH, MAX_WIDTH);
        self
    }

    /// Sets image height in pixels (`20..=2000`).
    #[must_use]
    pub fn height(mut self, height: u32) -> Self {
        self.config.height = height.clamp(MIN_HEIGHT, MAX_HEIGHT);
        self
    }

    /// Sets the challenge mode (`Alphanumeric`, `Numeric`, or `Math`).
    #[must_use]
    pub fn mode(mut self, mode: ChallengeMode) -> Self {
        self.config.mode = mode;
        self
    }

    /// Shorthand for [`Theme::Dark`] (`true`) / [`Theme::Light`] (`false`).
    #[must_use]
    pub fn dark_mode(mut self, dark: bool) -> Self {
        self.config.theme = if dark { Theme::Dark } else { Theme::Light };
        self.config.custom_palette = None;
        self
    }

    /// Sets the visual [`Theme`].
    #[must_use]
    pub fn theme(mut self, theme: Theme) -> Self {
        self.config.theme = theme;
        self.config.custom_palette = None;
        self
    }

    /// Sets a custom [`Palette`].
    #[must_use]
    pub fn palette(mut self, palette: Palette) -> Self {
        self.config.custom_palette = Some(palette);
        self
    }

    /// Overrides the background color on the active palette.
    #[must_use]
    pub fn background_color(mut self, color: impl Into<Color>) -> Self {
        let mut p = self.config.resolved_palette();
        p.background = color.into();
        p.background_gradient_end = None;
        self.config.custom_palette = Some(p);
        self
    }

    /// Sets a diagonal background gradient from `start` to `end`.
    #[must_use]
    pub fn background_gradient(mut self, start: impl Into<Color>, end: impl Into<Color>) -> Self {
        let mut p = self.config.resolved_palette();
        p.background = start.into();
        p.background_gradient_end = Some(end.into());
        self.config.custom_palette = Some(p);
        self
    }

    /// Overrides the foreground character/stroke colors.
    #[must_use]
    pub fn text_colors(mut self, colors: Vec<Color>) -> Self {
        if !colors.is_empty() {
            let mut p = self.config.resolved_palette();
            p.foreground = std::borrow::Cow::Owned(colors);
            self.config.custom_palette = Some(p);
        }
        self
    }

    /// Overrides the drop-shadow color.
    #[must_use]
    pub fn shadow_color(mut self, color: impl Into<Color>) -> Self {
        let mut p = self.config.resolved_palette();
        p.shadow = color.into();
        self.config.custom_palette = Some(p);
        self
    }

    /// Sets noise complexity (`1..=10`; `1` disables Gaussian/salt-and-pepper noise).
    #[must_use]
    pub fn complexity(mut self, complexity: u32) -> Self {
        self.config.complexity = complexity.clamp(1, 10);
        self
    }

    /// Enables or disables contrast-aware character drop shadows.
    #[must_use]
    pub fn drop_shadow(mut self, enabled: bool) -> Self {
        self.config.drop_shadow = enabled;
        self
    }

    /// Sets the number of anti-aliased cubic Bézier interference lines (`0..=100`).
    #[must_use]
    pub fn interference_lines(mut self, count: usize) -> Self {
        self.config.interference_lines = count.min(100);
        self
    }

    /// Sets the number of anti-aliased distraction ellipses (`0..=100`).
    #[must_use]
    pub fn interference_ellipses(mut self, count: usize) -> Self {
        self.config.interference_ellipses = count.min(100);
        self
    }

    /// Sets wavy distortion level (`0..=100`; `0` disables wave warp).
    #[must_use]
    pub fn distortion(mut self, level: u32) -> Self {
        self.config.distortion = level.min(100);
        self
    }

    /// Loads a single custom font from raw TTF/OTF bytes.
    pub fn font(mut self, bytes: impl Into<Vec<u8>>) -> Result<Self, CaptchaError> {
        self.config.fonts = FontPool::from_bytes(bytes)?;
        Ok(self)
    }

    /// Sets a single pre-parsed [`ab_glyph::FontArc`].
    #[must_use]
    pub fn font_arc(mut self, font: FontArc) -> Self {
        if let Ok(pool) = FontPool::from_fonts(vec![font]) {
            self.config.fonts = pool;
        }
        self
    }

    /// Sets a custom [`FontPool`] sampled randomly per character.
    #[must_use]
    pub fn fonts(mut self, pool: FontPool) -> Self {
        self.config.fonts = pool;
        self
    }

    /// Toggles the built-in 3-font OFL pool (Sans, Serif, Mono) vs single Sans font.
    #[must_use]
    pub fn multi_font(mut self, enabled: bool) -> Self {
        self.config.fonts = if enabled {
            FontPool::builtin_multi()
        } else {
            FontPool::default_sans()
        };
        self
    }

    /// Sets maximum random per-character rotation in degrees (`0.0..=60.0`).
    #[must_use]
    pub fn char_rotation(mut self, max_deg: f32) -> Self {
        self.config.transform.max_rotation_deg = max_deg.clamp(0.0, 60.0);
        self
    }

    /// Sets maximum random per-character horizontal shear/skew (`0.0..=0.6`).
    #[must_use]
    pub fn char_skew(mut self, max_shear: f32) -> Self {
        self.config.transform.max_skew = max_shear.clamp(0.0, 0.6);
        self
    }

    /// Sets random per-character scale jitter ratio (`0.0..=0.45`).
    #[must_use]
    pub fn char_scale_jitter(mut self, ratio: f32) -> Self {
        self.config.transform.scale_jitter = ratio.clamp(0.0, 0.45);
        self
    }

    /// Sets maximum random per-character `(x, y)` offset jitter in pixels (`0..=30`).
    #[must_use]
    pub fn char_offset_jitter(mut self, x: i32, y: i32) -> Self {
        self.config.transform.offset_jitter_x = x.clamp(0, 30);
        self.config.transform.offset_jitter_y = y.clamp(0, 30);
        self
    }

    /// Sets horizontal character overlap pull in pixels (`-20..=20`).
    #[must_use]
    pub fn char_overlap(mut self, px: i32) -> Self {
        self.config.transform.overlap = px.clamp(-20, 20);
        self
    }

    /// Sets ghost grid line spacing (`0` disables, otherwise clamped to `4..=200`).
    #[must_use]
    pub fn grid(mut self, spacing: u32) -> Self {
        self.config.grid_spacing = if spacing == 0 {
            0
        } else {
            spacing.clamp(4, 200)
        };
        self
    }

    /// Sets the number of anti-aliased noise dots (`0..=500`).
    #[must_use]
    pub fn dots(mut self, count: usize) -> Self {
        self.config.dots = count.min(500);
        self
    }

    /// Sets whether answer verification is case-sensitive (default `false`).
    #[must_use]
    pub fn case_sensitive(mut self, case_sensitive: bool) -> Self {
        self.config.case_sensitive = case_sensitive;
        self
    }

    /// Appends a custom [`Filter`] to the post-processing pipeline (max 32 filters).
    #[must_use]
    pub fn filter(mut self, filter: impl Filter + 'static) -> Self {
        if self.filters.len() < 32 {
            self.filters.push(Box::new(filter));
        }
        self
    }

    /// Appends multiple boxed [`Filter`] instances (e.g., from [`crate::filters!`]).
    #[must_use]
    pub fn filters(mut self, filters: Vec<Box<dyn Filter>>) -> Self {
        for f in filters {
            if self.filters.len() >= 32 {
                break;
            }
            self.filters.push(f);
        }
        self
    }

    /// Sets a deterministic PRNG seed for reproducible output in tests.
    #[must_use]
    pub fn seed(mut self, seed: u64) -> Self {
        self.config.seed = Some(seed);
        self
    }

    /// Finalizes this builder into an immutable, reusable [`TextEngine`].
    #[must_use]
    pub fn build(self) -> TextEngine {
        TextEngine {
            config: Arc::new(self.config),
            filters: Arc::from(self.filters),
        }
    }

    /// Convenience shortcut to build a one-shot [`TextChallenge`] directly.
    #[must_use]
    pub fn generate(self) -> TextChallenge {
        self.build().generate()
    }
}

/// A generated visual text or math CAPTCHA with lazy cached raster rendering.
///
/// Raster pixels are only computed on first call to [`TextChallenge::to_image`],
/// [`TextChallenge::to_bytes`], or [`TextChallenge::to_data_uri`] and cached in a
/// thread-safe [`OnceLock`]. Calling [`TextChallenge::to_svg`] or [`TextChallenge::to_wav`]
/// pays **zero** pixel rasterization cost.
#[derive(Clone)]
pub struct TextChallenge {
    answer: String,
    prompt: String,
    render_seed: u64,
    config: Arc<TextConfig>,
    filters: Arc<[Box<dyn Filter>]>,
    raster_cache: OnceLock<DynamicImage>,
}

impl std::fmt::Debug for TextChallenge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextChallenge")
            .field("answer", &self.answer)
            .field("prompt", &self.prompt)
            .field("width", &self.config.width)
            .field("height", &self.config.height)
            .field("dark_mode", &self.config.is_dark())
            .field("raster_cached", &self.raster_cache.get().is_some())
            .finish()
    }
}

impl TextChallenge {
    /// Returns the expected verification answer (e.g. `"k7X9m"`, or `"19"` in `ChallengeMode::Math`).
    #[inline]
    pub fn answer(&self) -> &str {
        &self.answer
    }

    /// Returns the human-visible prompt rendered inside the CAPTCHA (e.g. `"8+11=?"` in Math mode).
    #[inline]
    pub fn prompt(&self) -> &str {
        &self.prompt
    }

    /// Returns the configured image width in pixels.
    #[inline]
    pub fn width(&self) -> u32 {
        self.config.width
    }

    /// Returns the configured image height in pixels.
    #[inline]
    pub fn height(&self) -> u32 {
        self.config.height
    }

    /// Returns `true` when rendered using a dark palette.
    #[inline]
    pub fn is_dark(&self) -> bool {
        self.config.is_dark()
    }

    /// Returns `true` if `input` matches [`TextChallenge::answer`] (respecting `case_sensitive`).
    pub fn matches(&self, input: &str) -> bool {
        let trimmed = input.trim();
        if self.config.case_sensitive {
            self.answer == trimmed
        } else {
            self.answer.eq_ignore_ascii_case(trimmed)
        }
    }

    /// Lazily rasterizes (once) and returns a reference to the rendered [`DynamicImage`].
    pub fn to_image(&self) -> &DynamicImage {
        self.raster_cache.get_or_init(|| {
            let mut rng = CaptchaRng::from_seed(Some(self.render_seed));
            let img = render_raster(&self.config, &self.prompt, &self.filters, &mut rng);
            DynamicImage::ImageRgb8(img)
        })
    }

    /// Consumes this challenge and returns the rasterized [`DynamicImage`].
    pub fn into_image(self) -> DynamicImage {
        if let Some(img) = self.raster_cache.into_inner() {
            img
        } else {
            let mut rng = CaptchaRng::from_seed(Some(self.render_seed));
            let img = render_raster(&self.config, &self.prompt, &self.filters, &mut rng);
            DynamicImage::ImageRgb8(img)
        }
    }

    /// Lazily rasterizes and encodes the challenge into raw image bytes.
    pub fn to_bytes(&self, format: ImageFormat) -> Result<Vec<u8>, CaptchaError> {
        encode_dynamic_image(self.to_image(), format)
    }

    /// Lazily rasterizes and encodes the challenge into a Base64 Data URI (`data:<mime>;base64,...`).
    pub fn to_data_uri(&self, format: ImageFormat) -> Result<String, CaptchaError> {
        encode_data_uri(self.to_image(), format)
    }

    /// Encodes as JPEG bytes (`quality` clamped to `1..=99`).
    #[cfg(feature = "jpeg")]
    pub fn to_jpeg_bytes(&self, quality: u8) -> Result<Vec<u8>, CaptchaError> {
        self.to_bytes(ImageFormat::jpeg(quality))
    }

    /// Encodes as a JPEG Base64 Data URI (`quality` clamped to `1..=99`).
    #[cfg(feature = "jpeg")]
    pub fn to_jpeg_data_uri(&self, quality: u8) -> Result<String, CaptchaError> {
        self.to_data_uri(ImageFormat::jpeg(quality))
    }

    /// Encodes as lossless PNG bytes.
    #[cfg(feature = "png")]
    pub fn to_png_bytes(&self) -> Result<Vec<u8>, CaptchaError> {
        self.to_bytes(ImageFormat::Png)
    }

    /// Encodes as a PNG Base64 Data URI.
    #[cfg(feature = "png")]
    pub fn to_png_data_uri(&self) -> Result<String, CaptchaError> {
        self.to_data_uri(ImageFormat::Png)
    }

    /// Encodes as WebP bytes.
    #[cfg(feature = "webp")]
    pub fn to_webp_bytes(&self) -> Result<Vec<u8>, CaptchaError> {
        self.to_bytes(ImageFormat::Webp)
    }

    /// Encodes as a WebP Base64 Data URI.
    #[cfg(feature = "webp")]
    pub fn to_webp_data_uri(&self) -> Result<String, CaptchaError> {
        self.to_data_uri(ImageFormat::Webp)
    }

    /// Renders a pure-Rust vector `<svg>` representation without triggering rasterization.
    #[cfg(feature = "svg")]
    pub fn to_svg(&self) -> String {
        let mut rng = CaptchaRng::from_seed(Some(self.render_seed));
        render::svg::render_svg(&self.config, &self.prompt, &mut rng)
    }

    /// Encodes the vector SVG representation as a Base64 Data URI (`data:image/svg+xml;base64,...`).
    #[cfg(feature = "svg")]
    pub fn to_svg_data_uri(&self) -> String {
        use base64::Engine as _;
        let svg = self.to_svg();
        format!(
            "data:image/svg+xml;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(svg.as_bytes())
        )
    }

    /// Synthesizes a 16 kHz mono 16-bit PCM WAV audio clip using the built-in [`FormantVoice`]
    /// without triggering rasterization.
    #[cfg(feature = "audio")]
    pub fn to_wav(&self) -> Vec<u8> {
        self.to_wav_with(&FormantVoice)
    }

    /// Synthesizes a WAV audio clip using a custom [`AudioVoice`] implementation (e.g.,
    /// pre-recorded human voice snippets) without triggering rasterization.
    #[cfg(feature = "audio")]
    pub fn to_wav_with(&self, voice: &dyn AudioVoice) -> Vec<u8> {
        let mut rng = CaptchaRng::from_seed(Some(self.render_seed));
        let mut spoken = self.prompt.replace(['=', '?'], "");
        if self.config.mode == ChallengeMode::Math {
            spoken = spoken.replace('x', "×");
        }
        voice.synthesize(&spoken, &mut rng)
    }

    /// Encodes the WAV audio clip as a Base64 Data URI (`data:audio/wav;base64,...`).
    #[cfg(feature = "audio")]
    pub fn to_audio_data_uri(&self) -> String {
        self.to_audio_data_uri_with(&FormantVoice)
    }

    /// Encodes the WAV audio clip synthesized by `voice` as a Base64 Data URI.
    #[cfg(feature = "audio")]
    pub fn to_audio_data_uri_with(&self, voice: &dyn AudioVoice) -> String {
        use base64::Engine as _;
        let wav = self.to_wav_with(voice);
        format!(
            "data:audio/wav;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(wav)
        )
    }

    /// Saves the challenge to `path`, inferring format from `.jpg`/`.jpeg`, `.png`, `.webp`,
    /// `.svg`, or `.wav`.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), CaptchaError> {
        let path = path.as_ref();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();

        let bytes = match ext.as_str() {
            "jpg" | "jpeg" => self.to_bytes(ImageFormat::jpeg_default())?,
            "png" => self.to_bytes(ImageFormat::Png)?,
            "webp" => self.to_bytes(ImageFormat::Webp)?,
            #[cfg(feature = "svg")]
            "svg" => self.to_svg().into_bytes(),
            #[cfg(not(feature = "svg"))]
            "svg" => return Err(CaptchaError::UnsupportedFormat("svg")),
            #[cfg(feature = "audio")]
            "wav" => self.to_wav(),
            #[cfg(not(feature = "audio"))]
            "wav" => return Err(CaptchaError::UnsupportedFormat("audio")),
            _ => return Err(CaptchaError::InvalidParameter("unsupported file extension")),
        };

        std::fs::write(path, bytes)?;
        Ok(())
    }
}
