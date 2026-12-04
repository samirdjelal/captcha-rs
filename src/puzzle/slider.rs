//! Interactive Slider Jigsaw puzzle engine.

use crate::core::Engine;
use crate::core::format::{ImageFormat, encode_data_uri, encode_dynamic_image};
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
use crate::puzzle::mask_sealed_8;
use crate::rng::CaptchaRng;
use image::{DynamicImage, ImageBuffer, Rgb, RgbImage, Rgba, RgbaImage};
use rand::{Rng, RngCore};
use std::sync::Arc;

const SLIDER_SEAL_DOMAIN: &[u8] = b"captcha-rs:engine:slider-seal:v1\0";
const MAX_BG_POOL: usize = 64;

/// Reusable, `Clone + Send + Sync` interactive slider jigsaw CAPTCHA engine.
#[derive(Debug, Clone)]
pub struct SliderEngine {
    width: u32,
    height: u32,
    piece_size: u32,
    tolerance: u32,
    decoys: usize,
    dark_mode: bool,
    backgrounds: Arc<[DynamicImage]>,
    seed: Option<u64>,
}

impl Default for SliderEngine {
    fn default() -> Self {
        Self::builder().build()
    }
}

impl SliderEngine {
    /// Starts configuring a [`SliderEngine`].
    pub fn builder() -> SliderBuilder {
        SliderBuilder::default()
    }

    /// Generates a standalone [`SliderChallenge`].
    pub fn generate(&self) -> SliderChallenge {
        self.generate_pair().0
    }
}

/// Builder for [`SliderEngine`].
#[derive(Debug, Clone)]
pub struct SliderBuilder {
    width: u32,
    height: u32,
    piece_size: u32,
    tolerance: u32,
    decoys: usize,
    dark_mode: bool,
    backgrounds: Vec<DynamicImage>,
    seed: Option<u64>,
}

impl Default for SliderBuilder {
    fn default() -> Self {
        Self {
            width: 300,
            height: 150,
            piece_size: 44,
            tolerance: 6,
            decoys: 0,
            dark_mode: false,
            backgrounds: Vec::new(),
            seed: None,
        }
    }
}

impl SliderBuilder {
    /// Sets canvas dimensions (`width`: `120..=1200`, `height`: `80..=800`).
    #[must_use]
    pub fn size(self, width: u32, height: u32) -> Self {
        self.width(width).height(height)
    }

    /// Sets canvas width in pixels (`120..=1200`).
    #[must_use]
    pub fn width(mut self, width: u32) -> Self {
        self.width = width.clamp(120, 1200);
        self
    }

    /// Sets canvas height in pixels (`80..=800`).
    #[must_use]
    pub fn height(mut self, height: u32) -> Self {
        self.height = height.clamp(80, 800);
        self
    }

    /// Sets the square body size of the jigsaw cutout (`24..=120`).
    #[must_use]
    pub fn piece_size(mut self, size: u32) -> Self {
        self.piece_size = size.clamp(24, 120);
        self
    }

    /// Sets the accepted horizontal drop tolerance in pixels (`1..=30`).
    #[must_use]
    pub fn tolerance(mut self, px: u32) -> Self {
        self.tolerance = px.clamp(1, 30);
        self
    }

    /// Sets the number of decoy recesses with mismatched jigsaw shapes (`0..=3`, default `0`)
    /// to deter naive darkness/bounding-box solvers.
    #[must_use]
    pub fn decoys(mut self, count: usize) -> Self {
        self.decoys = count.min(3);
        self
    }

    /// Enables dark-themed procedural bokeh scene generation.
    #[must_use]
    pub fn dark_mode(mut self, dark: bool) -> Self {
        self.dark_mode = dark;
        self
    }

    /// Supplies a single custom background image instead of generating a procedural scene.
    #[must_use]
    pub fn background(mut self, image: DynamicImage) -> Self {
        self.backgrounds = vec![image];
        self
    }

    /// Supplies a pool of custom background images sampled randomly per challenge (max 64).
    ///
    /// Using a pool of real photographs makes automated template-matching solvers dramatically
    /// harder compared to procedural bokeh scenes.
    #[must_use]
    pub fn backgrounds(mut self, images: Vec<DynamicImage>) -> Self {
        self.backgrounds = images.into_iter().take(MAX_BG_POOL).collect();
        self
    }

    /// Sets a deterministic PRNG seed for reproducible tests.
    #[must_use]
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Builds a reusable [`SliderEngine`].
    #[must_use]
    pub fn build(self) -> SliderEngine {
        SliderEngine {
            width: self.width,
            height: self.height,
            piece_size: self.piece_size,
            tolerance: self.tolerance,
            decoys: self.decoys,
            dark_mode: self.dark_mode,
            backgrounds: Arc::from(self.backgrounds),
            seed: self.seed,
        }
    }

    /// Convenience shortcut to generate a one-shot [`SliderChallenge`].
    #[must_use]
    pub fn generate(self) -> SliderChallenge {
        self.build().generate()
    }
}

/// Generated slider jigsaw puzzle challenge.
#[derive(Debug, Clone)]
pub struct SliderChallenge {
    background: DynamicImage,
    piece: DynamicImage,
    y: u32,
    expected_x: u32,
    tolerance: u32,
}

impl SliderChallenge {
    /// Returns the background image with the darkened jigsaw cutout recess.
    #[inline]
    pub fn background(&self) -> &DynamicImage {
        &self.background
    }

    /// Returns the transparent RGBA cutout piece to drag horizontally at row [`SliderChallenge::y`].
    #[inline]
    pub fn piece(&self) -> &DynamicImage {
        &self.piece
    }

    /// Returns the vertical offset (pixels from top) for placing the draggable piece.
    #[inline]
    pub const fn y(&self) -> u32 {
        self.y
    }

    /// Returns the expected horizontal drop offset (keep server-side; do NOT send to clients).
    #[inline]
    pub const fn expected_x(&self) -> u32 {
        self.expected_x
    }

    /// Returns the accepted horizontal tolerance in pixels.
    #[inline]
    pub const fn tolerance(&self) -> u32 {
        self.tolerance
    }

    /// Encodes the background image into raw bytes.
    pub fn background_bytes(&self, format: ImageFormat) -> Result<Vec<u8>, CaptchaError> {
        encode_dynamic_image(&self.background, format)
    }

    /// Encodes the background image as a Base64 Data URI.
    pub fn background_data_uri(&self, format: ImageFormat) -> Result<String, CaptchaError> {
        encode_data_uri(&self.background, format)
    }

    /// Encodes the transparent RGBA cutout piece into raw bytes (use [`ImageFormat::Png`] or [`ImageFormat::Webp`]).
    pub fn piece_bytes(&self, format: ImageFormat) -> Result<Vec<u8>, CaptchaError> {
        encode_dynamic_image(&self.piece, format)
    }

    /// Encodes the transparent RGBA cutout piece as a Base64 Data URI.
    pub fn piece_data_uri(&self, format: ImageFormat) -> Result<String, CaptchaError> {
        encode_data_uri(&self.piece, format)
    }
}

/// Verification secret sealed inside a token for [`SliderEngine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliderSecret {
    /// Expected horizontal offset in pixels.
    pub target_x: i32,
    /// Accepted tolerance in pixels.
    pub tolerance: u32,
}

impl SliderEngine {
    fn generate_pair(&self) -> (SliderChallenge, SliderSecret) {
        let mut rng = CaptchaRng::from_seed(self.seed);

        let mut bg = if self.backgrounds.is_empty() {
            generate_scene(self.width, self.height, self.dark_mode, &mut rng)
        } else {
            let idx = rng.random_range(0..self.backgrounds.len());
            self.backgrounds[idx]
                .resize_exact(
                    self.width,
                    self.height,
                    image::imageops::FilterType::Triangle,
                )
                .to_rgb8()
        };

        let tab_r = (self.piece_size / 5).max(5);
        let full_size = self.piece_size + tab_r * 2;
        let max_piece = full_size
            .min(self.width / 2)
            .min(self.height.saturating_sub(12));
        let body_size = max_piece.saturating_sub(tab_r * 2).max(16);
        let piece_w = body_size + tab_r * 2;
        let piece_h = body_size + tab_r * 2;

        let min_x = (self.width / 3).max(tab_r + 8);
        let max_x = self.width.saturating_sub(piece_w + 8).max(min_x);
        let min_y = 6u32;
        let max_y = self.height.saturating_sub(piece_h + 6).max(min_y);

        let target_x = rng.random_range(min_x..=max_x);
        let target_y = rng.random_range(min_y..=max_y);

        let mut piece: RgbaImage = ImageBuffer::from_pixel(piece_w, piece_h, Rgba([0, 0, 0, 0]));
        let edges = random_jigsaw_edges(&mut rng);
        let mask = build_jigsaw_mask(piece_w, piece_h, body_size, tab_r, edges);

        for py in 0..piece_h {
            for px in 0..piece_w {
                if !mask[(py * piece_w + px) as usize] {
                    continue;
                }
                let bx = target_x + px;
                let by = target_y + py;
                let src = *bg.get_pixel(bx, by);
                let is_border = is_mask_border(&mask, piece_w, piece_h, px, py);

                if is_border {
                    piece.put_pixel(px, py, Rgba([255, 255, 255, 235]));
                    bg.put_pixel(
                        bx,
                        by,
                        Rgb([
                            src.0[0].saturating_sub(90),
                            src.0[1].saturating_sub(90),
                            src.0[2].saturating_sub(90),
                        ]),
                    );
                } else {
                    piece.put_pixel(px, py, Rgba([src.0[0], src.0[1], src.0[2], 255]));
                    bg.put_pixel(
                        bx,
                        by,
                        Rgb([
                            (src.0[0] as u16 * 35 / 100) as u8,
                            (src.0[1] as u16 * 35 / 100) as u8,
                            (src.0[2] as u16 * 35 / 100) as u8,
                        ]),
                    );
                }
            }
        }

        // Optional decoy recesses with distinct jigsaw shapes placed away from the true target
        if self.decoys > 0 && self.width > piece_w + 16 {
            let decoy_min_x = 8u32;
            let decoy_max_x = self.width.saturating_sub(piece_w + 8).max(decoy_min_x);
            let mut placed_x = vec![target_x];
            for _ in 0..self.decoys {
                for _attempt in 0..12 {
                    let dx = rng.random_range(decoy_min_x..=decoy_max_x);
                    if placed_x
                        .iter()
                        .all(|&px| px.abs_diff(dx) >= piece_w.saturating_sub(tab_r))
                    {
                        let mut decoy_edges = random_jigsaw_edges(&mut rng);
                        if decoy_edges == edges {
                            decoy_edges[0] = decoy_edges[0].flip();
                        }
                        let decoy_mask =
                            build_jigsaw_mask(piece_w, piece_h, body_size, tab_r, decoy_edges);
                        let dy = rng.random_range(min_y..=max_y);
                        stamp_recess(&mut bg, &decoy_mask, piece_w, piece_h, dx, dy);
                        placed_x.push(dx);
                        break;
                    }
                }
            }
        }

        let challenge = SliderChallenge {
            background: DynamicImage::ImageRgb8(bg),
            piece: DynamicImage::ImageRgba8(piece),
            y: target_y,
            expected_x: target_x,
            tolerance: self.tolerance,
        };
        let secret = SliderSecret {
            target_x: target_x as i32,
            tolerance: self.tolerance,
        };
        (challenge, secret)
    }
}

impl Engine for SliderEngine {
    const DOMAIN: &'static str = "slider-v1";
    type Challenge = SliderChallenge;
    type Secret = SliderSecret;
    type Response<'a> = i32;

    fn create(&self) -> Result<(Self::Challenge, Self::Secret), CaptchaError> {
        Ok(self.generate_pair())
    }

    fn seal(&self, secret: &Self::Secret, key: &SecretKey, jti: &[u8; 16]) -> Vec<u8> {
        let mut plain = [0u8; 8];
        plain[0..4].copy_from_slice(&secret.target_x.to_be_bytes());
        plain[4..8].copy_from_slice(&secret.tolerance.to_be_bytes());
        mask_sealed_8(SLIDER_SEAL_DOMAIN, key, jti, plain).to_vec()
    }

    fn verify_sealed(
        &self,
        sealed: &[u8],
        submitted_x: Self::Response<'_>,
        key: &SecretKey,
        jti: &[u8; 16],
    ) -> Result<(), VerifyError> {
        let cipher: [u8; 8] = sealed
            .try_into()
            .map_err(|_| VerifyError::MalformedPayload)?;
        let plain = mask_sealed_8(SLIDER_SEAL_DOMAIN, key, jti, cipher);
        let target_x = i32::from_be_bytes(plain[0..4].try_into().unwrap());
        let tolerance = u32::from_be_bytes(plain[4..8].try_into().unwrap());
        if submitted_x.abs_diff(target_x) <= tolerance {
            Ok(())
        } else {
            Err(VerifyError::WrongSolution)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EdgeShape {
    Flat,
    Tab,
    Notch,
}

impl EdgeShape {
    fn flip(self) -> Self {
        match self {
            Self::Tab => Self::Notch,
            Self::Notch => Self::Tab,
            Self::Flat => Self::Tab,
        }
    }
}

/// Randomly picks `[top, right, bottom, left]` jigsaw edge shapes with at least 2 non-flat edges.
fn random_jigsaw_edges(rng: &mut dyn RngCore) -> [EdgeShape; 4] {
    let mut edges = [EdgeShape::Flat; 4];
    for e in &mut edges {
        *e = match rng.random_range(0..3u8) {
            0 => EdgeShape::Flat,
            1 => EdgeShape::Tab,
            _ => EdgeShape::Notch,
        };
    }
    let non_flat = edges.iter().filter(|&&e| e != EdgeShape::Flat).count();
    if non_flat < 2 {
        edges[0] = EdgeShape::Tab;
        edges[1] = EdgeShape::Notch;
    }
    edges
}

fn stamp_recess(bg: &mut RgbImage, mask: &[bool], pw: u32, ph: u32, ox: u32, oy: u32) {
    for py in 0..ph {
        for px in 0..pw {
            if !mask[(py * pw + px) as usize] {
                continue;
            }
            let bx = ox + px;
            let by = oy + py;
            if bx >= bg.width() || by >= bg.height() {
                continue;
            }
            let src = *bg.get_pixel(bx, by);
            if is_mask_border(mask, pw, ph, px, py) {
                bg.put_pixel(
                    bx,
                    by,
                    Rgb([
                        src.0[0].saturating_sub(75),
                        src.0[1].saturating_sub(75),
                        src.0[2].saturating_sub(75),
                    ]),
                );
            } else {
                bg.put_pixel(
                    bx,
                    by,
                    Rgb([
                        (src.0[0] as u16 * 42 / 100) as u8,
                        (src.0[1] as u16 * 42 / 100) as u8,
                        (src.0[2] as u16 * 42 / 100) as u8,
                    ]),
                );
            }
        }
    }
}

fn build_jigsaw_mask(w: u32, h: u32, body: u32, tab_r: u32, edges: [EdgeShape; 4]) -> Vec<bool> {
    let mut mask = vec![false; (w * h) as usize];
    let x0 = tab_r;
    let y0 = tab_r;
    let x1 = tab_r + body;
    let y1 = tab_r + body;

    let centers = [
        ((x0 + x1) as f32 * 0.5, y0 as f32), // top
        (x1 as f32, (y0 + y1) as f32 * 0.5), // right
        ((x0 + x1) as f32 * 0.5, y1 as f32), // bottom
        (x0 as f32, (y0 + y1) as f32 * 0.5), // left
    ];
    let r2 = (tab_r as f32) * (tab_r as f32);
    let notch_r2 = r2 * 0.85;

    for py in 0..h {
        let pyf = py as f32;
        for px in 0..w {
            let pxf = px as f32;
            let mut inside = px >= x0 && px < x1 && py >= y0 && py < y1;
            for (&shape, &(cx, cy)) in edges.iter().zip(centers.iter()) {
                match shape {
                    EdgeShape::Tab => {
                        if dist2(pxf, pyf, cx, cy) <= r2 {
                            inside = true;
                        }
                    }
                    EdgeShape::Notch => {
                        if dist2(pxf, pyf, cx, cy) <= notch_r2 {
                            inside = false;
                        }
                    }
                    EdgeShape::Flat => {}
                }
            }
            mask[(py * w + px) as usize] = inside;
        }
    }
    mask
}

#[inline]
fn dist2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let dx = ax - bx;
    let dy = ay - by;
    dx * dx + dy * dy
}

fn is_mask_border(mask: &[bool], w: u32, h: u32, x: u32, y: u32) -> bool {
    if x == 0 || y == 0 || x + 1 >= w || y + 1 >= h {
        return true;
    }
    !mask[(y * w + (x - 1)) as usize]
        || !mask[(y * w + (x + 1)) as usize]
        || !mask[((y - 1) * w + x) as usize]
        || !mask[((y + 1) * w + x) as usize]
}

#[inline]
fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> Rgb<u8> {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Rgb([
        (a[0] as f32 * inv + b[0] as f32 * t).round() as u8,
        (a[1] as f32 * inv + b[1] as f32 * t).round() as u8,
        (a[2] as f32 * inv + b[2] as f32 * t).round() as u8,
    ])
}

pub(crate) fn generate_scene(
    width: u32,
    height: u32,
    dark_mode: bool,
    rng: &mut dyn RngCore,
) -> RgbImage {
    let (c1, c2) = if dark_mode {
        (
            [
                rng.random_range(15..45),
                rng.random_range(20..50),
                rng.random_range(35..75),
            ],
            [
                rng.random_range(35..75),
                rng.random_range(20..55),
                rng.random_range(50..95),
            ],
        )
    } else {
        (
            [
                rng.random_range(170..230),
                rng.random_range(190..240),
                rng.random_range(210..250),
            ],
            [
                rng.random_range(140..210),
                rng.random_range(170..225),
                rng.random_range(195..245),
            ],
        )
    };

    let denom = ((width + height).max(1)) as f32;
    let mut img = ImageBuffer::from_fn(width, height, |x, y| {
        lerp_rgb(c1, c2, (x + y) as f32 / denom)
    });

    for _ in 0..18 {
        let cx = rng.random_range(0..width as i32);
        let cy = rng.random_range(0..height as i32);
        let r = rng.random_range(12..=(width.min(height) as i32 / 3).max(14));
        let r2 = r * r;
        let col = if dark_mode {
            [
                rng.random_range(70..220),
                rng.random_range(80..220),
                rng.random_range(90..235),
            ]
        } else {
            [
                rng.random_range(40..210),
                rng.random_range(40..200),
                rng.random_range(60..220),
            ]
        };
        let alpha = 0.28_f32;
        let inv = 1.0 - alpha;

        let y0 = (cy - r).max(0);
        let y1 = (cy + r).min(height as i32 - 1);
        let x0 = (cx - r).max(0);
        let x1 = (cx + r).min(width as i32 - 1);
        for py in y0..=y1 {
            let dy = py - cy;
            for px in x0..=x1 {
                let dx = px - cx;
                if dx * dx + dy * dy <= r2 {
                    let p = img.get_pixel_mut(px as u32, py as u32);
                    p.0[0] = (p.0[0] as f32 * inv + col[0] as f32 * alpha) as u8;
                    p.0[1] = (p.0[1] as f32 * inv + col[1] as f32 * alpha) as u8;
                    p.0[2] = (p.0[2] as f32 * inv + col[2] as f32 * alpha) as u8;
                }
            }
        }
    }

    img
}
