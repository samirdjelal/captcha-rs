//! Interactive Rotate-to-Upright circular puzzle engine.

use crate::core::Engine;
use crate::core::format::{ImageFormat, encode_data_uri, encode_dynamic_image};
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
use crate::puzzle::slider::generate_scene;
use crate::rng::CaptchaRng;
use image::{DynamicImage, ImageBuffer, Rgb, RgbImage, Rgba, RgbaImage};
use rand::{Rng, RngCore};
use std::sync::Arc;

/// Reusable, `Clone + Send + Sync` interactive rotate-to-upright CAPTCHA engine.
#[derive(Debug, Clone)]
pub struct RotateEngine {
    size: u32,
    tolerance_deg: u32,
    dark_mode: bool,
    source_image: Option<Arc<DynamicImage>>,
    seed: Option<u64>,
}

impl Default for RotateEngine {
    fn default() -> Self {
        Self::builder().build()
    }
}

impl RotateEngine {
    /// Starts configuring a [`RotateEngine`].
    pub fn builder() -> RotateBuilder {
        RotateBuilder::default()
    }

    /// Generates a standalone [`RotateChallenge`].
    pub fn generate(&self) -> RotateChallenge {
        self.generate_pair().0
    }
}

/// Builder for [`RotateEngine`].
#[derive(Debug, Clone)]
pub struct RotateBuilder {
    size: u32,
    tolerance_deg: u32,
    dark_mode: bool,
    source_image: Option<Arc<DynamicImage>>,
    seed: Option<u64>,
}

impl Default for RotateBuilder {
    fn default() -> Self {
        Self {
            size: 180,
            tolerance_deg: 12,
            dark_mode: false,
            source_image: None,
            seed: None,
        }
    }
}

impl RotateBuilder {
    /// Sets circular image diameter in pixels (`80..=600`).
    #[must_use]
    pub fn size(mut self, size: u32) -> Self {
        self.size = size.clamp(80, 600);
        self
    }

    /// Sets angular acceptance tolerance in degrees (`2..=45`).
    #[must_use]
    pub fn tolerance_deg(mut self, deg: u32) -> Self {
        self.tolerance_deg = deg.clamp(2, 45);
        self
    }

    /// Enables dark-themed procedural arrow scene generation.
    #[must_use]
    pub fn dark_mode(mut self, dark: bool) -> Self {
        self.dark_mode = dark;
        self
    }

    /// Supplies a custom upright source image to crop and rotate.
    #[must_use]
    pub fn image(mut self, image: DynamicImage) -> Self {
        self.source_image = Some(Arc::new(image));
        self
    }

    /// Sets a deterministic PRNG seed for reproducible tests.
    #[must_use]
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = Some(seed);
        self
    }

    /// Builds a reusable [`RotateEngine`].
    #[must_use]
    pub fn build(self) -> RotateEngine {
        RotateEngine {
            size: self.size,
            tolerance_deg: self.tolerance_deg,
            dark_mode: self.dark_mode,
            source_image: self.source_image,
            seed: self.seed,
        }
    }

    /// Convenience shortcut to generate a one-shot [`RotateChallenge`].
    #[must_use]
    pub fn generate(self) -> RotateChallenge {
        self.build().generate()
    }
}

/// Generated circular rotate-to-upright puzzle challenge.
#[derive(Debug, Clone)]
pub struct RotateChallenge {
    image: DynamicImage,
    expected_angle_deg: u32,
    tolerance_deg: u32,
}

impl RotateChallenge {
    /// Returns the rotated circular RGBA image.
    #[inline]
    pub fn image(&self) -> &DynamicImage {
        &self.image
    }

    /// Returns the clockwise degrees (`0..360`) required to restore upright orientation
    /// (keep server-side; do NOT send to clients).
    #[inline]
    pub const fn expected_angle_deg(&self) -> u32 {
        self.expected_angle_deg
    }

    /// Returns the accepted angular tolerance in degrees.
    #[inline]
    pub const fn tolerance_deg(&self) -> u32 {
        self.tolerance_deg
    }

    /// Encodes the circular puzzle image into raw bytes.
    pub fn to_bytes(&self, format: ImageFormat) -> Result<Vec<u8>, CaptchaError> {
        encode_dynamic_image(&self.image, format)
    }

    /// Encodes the circular puzzle image as a Base64 Data URI.
    pub fn to_data_uri(&self, format: ImageFormat) -> Result<String, CaptchaError> {
        encode_data_uri(&self.image, format)
    }
}

/// Verification secret sealed inside a token for [`RotateEngine`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RotateSecret {
    /// Expected clockwise rotation angle in degrees (`0..360`).
    pub expected_angle_deg: i32,
    /// Accepted angular tolerance in degrees.
    pub tolerance_deg: u32,
}

impl RotateEngine {
    fn generate_pair(&self) -> (RotateChallenge, RotateSecret) {
        let mut rng = CaptchaRng::from_seed(self.seed);
        let size = self.size;

        let upright = match &self.source_image {
            Some(img) => img
                .resize_exact(size, size, image::imageops::FilterType::Triangle)
                .to_rgb8(),
            None => generate_upright_arrow_scene(size, self.dark_mode, &mut rng),
        };

        let applied_rotation_deg: u32 = rng.random_range(35..=325);
        let expected_angle_deg = (360 - applied_rotation_deg) % 360;
        let rotated = rotate_circular_crop(&upright, applied_rotation_deg as f32);

        let challenge = RotateChallenge {
            image: DynamicImage::ImageRgba8(rotated),
            expected_angle_deg,
            tolerance_deg: self.tolerance_deg,
        };
        let secret = RotateSecret {
            expected_angle_deg: expected_angle_deg as i32,
            tolerance_deg: self.tolerance_deg,
        };
        (challenge, secret)
    }
}

impl Engine for RotateEngine {
    const DOMAIN: &'static str = "rotate-v1";
    type Challenge = RotateChallenge;
    type Secret = RotateSecret;
    type Response<'a> = i32;

    fn create(&self) -> Result<(Self::Challenge, Self::Secret), CaptchaError> {
        Ok(self.generate_pair())
    }

    fn seal(&self, secret: &Self::Secret, _key: &SecretKey, _jti: &[u8; 16]) -> Vec<u8> {
        let mut out = Vec::with_capacity(8);
        out.extend_from_slice(&secret.expected_angle_deg.to_be_bytes());
        out.extend_from_slice(&secret.tolerance_deg.to_be_bytes());
        out
    }

    fn verify_sealed(
        &self,
        sealed: &[u8],
        submitted_angle_deg: Self::Response<'_>,
        _key: &SecretKey,
        _jti: &[u8; 16],
    ) -> Result<(), VerifyError> {
        if sealed.len() != 8 {
            return Err(VerifyError::MalformedPayload);
        }
        let target = i32::from_be_bytes(sealed[0..4].try_into().unwrap());
        let tolerance = u32::from_be_bytes(sealed[4..8].try_into().unwrap());
        if angular_distance_deg(submitted_angle_deg, target) <= tolerance {
            Ok(())
        } else {
            Err(VerifyError::WrongSolution)
        }
    }
}

#[inline]
fn angular_distance_deg(a: i32, b: i32) -> u32 {
    let diff = (a - b).rem_euclid(360) as u32;
    diff.min(360 - diff)
}

fn generate_upright_arrow_scene(size: u32, dark_mode: bool, rng: &mut dyn RngCore) -> RgbImage {
    let mut img = generate_scene(size, size, dark_mode, rng);
    let fg = if dark_mode {
        Rgb([245, 248, 255])
    } else {
        Rgb([28, 38, 56])
    };
    let accent = if dark_mode {
        Rgb([251, 188, 5])
    } else {
        Rgb([214, 48, 50])
    };

    let s = size as f32;
    let cx = s * 0.5;

    for y in 0..size {
        let ny = y as f32 / s;
        for x in 0..size {
            let nx = (x as f32 - cx) / s;
            let in_head = (0.18..=0.48).contains(&ny) && nx.abs() <= (ny - 0.18) * 0.85;
            let in_shaft = ny > 0.48 && ny <= 0.80 && nx.abs() <= 0.10;
            let in_base = ny > 0.80 && ny <= 0.85 && nx.abs() <= 0.24;

            if in_head {
                img.put_pixel(x, y, accent);
            } else if in_shaft || in_base {
                img.put_pixel(x, y, fg);
            }
        }
    }
    img
}

fn rotate_circular_crop(src: &RgbImage, angle_deg: f32) -> RgbaImage {
    let size = src.width().min(src.height());
    let max_coord = (size - 1) as f32;
    let center = max_coord * 0.5;
    let radius = size as f32 * 0.5 - 1.5;
    let rad = angle_deg.to_radians();
    let cos_a = rad.cos();
    let sin_a = rad.sin();

    ImageBuffer::from_fn(size, size, |x, y| {
        let dx = x as f32 - center;
        let dy = y as f32 - center;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > radius + 1.0 {
            return Rgba([0, 0, 0, 0]);
        }

        let alpha = ((radius + 1.0 - dist).clamp(0.0, 1.0) * 255.0).round() as u8;
        let sx = (cos_a * dx + sin_a * dy + center).clamp(0.0, max_coord);
        let sy = (-sin_a * dx + cos_a * dy + center).clamp(0.0, max_coord);

        let x0 = sx.floor() as u32;
        let y0 = sy.floor() as u32;
        let x1 = (x0 + 1).min(size - 1);
        let y1 = (y0 + 1).min(size - 1);
        let fx = sx - x0 as f32;
        let fy = sy - y0 as f32;
        let w00 = (1.0 - fx) * (1.0 - fy);
        let w10 = fx * (1.0 - fy);
        let w01 = (1.0 - fx) * fy;
        let w11 = fx * fy;

        let p00 = src.get_pixel(x0, y0).0;
        let p10 = src.get_pixel(x1, y0).0;
        let p01 = src.get_pixel(x0, y1).0;
        let p11 = src.get_pixel(x1, y1).0;

        let r =
            (p00[0] as f32 * w00 + p10[0] as f32 * w10 + p01[0] as f32 * w01 + p11[0] as f32 * w11)
                .round() as u8;
        let g =
            (p00[1] as f32 * w00 + p10[1] as f32 * w10 + p01[1] as f32 * w01 + p11[1] as f32 * w11)
                .round() as u8;
        let b =
            (p00[2] as f32 * w00 + p10[2] as f32 * w10 + p01[2] as f32 * w01 + p11[2] as f32 * w11)
                .round() as u8;

        Rgba([r, g, b, alpha])
    })
}
