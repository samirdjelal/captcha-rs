use super::Filter;
use image::{Rgb, RgbImage};
use rand::{Rng, RngCore};
use std::f32::consts::TAU;

#[inline]
fn sample_rgb_bilinear(src: &RgbImage, x: f32, y: f32) -> Rgb<u8> {
    let max_x = (src.width() - 1) as f32;
    let max_y = (src.height() - 1) as f32;
    let cx = x.clamp(0.0, max_x);
    let cy = y.clamp(0.0, max_y);

    let x0 = cx.floor() as u32;
    let y0 = cy.floor() as u32;
    let x1 = (x0 + 1).min(src.width() - 1);
    let y1 = (y0 + 1).min(src.height() - 1);

    let fx = cx - x0 as f32;
    let fy = cy - y0 as f32;
    let inv_fx = 1.0 - fx;
    let inv_fy = 1.0 - fy;

    let w00 = inv_fx * inv_fy;
    let w10 = fx * inv_fy;
    let w01 = inv_fx * fy;
    let w11 = fx * fy;

    let p00 = src.get_pixel(x0, y0).0;
    let p10 = src.get_pixel(x1, y0).0;
    let p01 = src.get_pixel(x0, y1).0;
    let p11 = src.get_pixel(x1, y1).0;

    Rgb([
        (p00[0] as f32 * w00 + p10[0] as f32 * w10 + p01[0] as f32 * w01 + p11[0] as f32 * w11)
            .round() as u8,
        (p00[1] as f32 * w00 + p10[1] as f32 * w10 + p01[1] as f32 * w01 + p11[1] as f32 * w11)
            .round() as u8,
        (p00[2] as f32 * w00 + p10[2] as f32 * w10 + p01[2] as f32 * w01 + p11[2] as f32 * w11)
            .round() as u8,
    ])
}

/// Sinusoidal wave displacement filter with 1D trig LUTs and smooth bilinear interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wave {
    /// Peak displacement in pixels (clamped to `0.0..=50.0`).
    pub amplitude: f32,
    /// Spatial frequency in radians per pixel (clamped to `0.001..=1.0`).
    pub frequency: f32,
}

impl Wave {
    /// Creates a new [`Wave`] filter with DoS-safe bounds.
    pub fn new(amplitude: f32, frequency: f32) -> Self {
        Self {
            amplitude: amplitude.clamp(0.0, 50.0),
            frequency: frequency.clamp(0.001, 1.0),
        }
    }

    /// Creates a [`Wave`] filter from a numeric distortion intensity (`0..=100`).
    pub fn from_level(level: u32, rng: &mut dyn RngCore) -> Self {
        let level = level.min(100);
        let amplitude = (level as f32) * 1.15;
        let frequency = 0.045 + (rng.random_range(0.0..0.025) * (level as f32).min(6.0));
        Self::new(amplitude, frequency)
    }
}

impl Default for Wave {
    fn default() -> Self {
        Self {
            amplitude: 2.6,
            frequency: 0.065,
        }
    }
}

impl Filter for Wave {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        if self.amplitude <= 0.0 || image.width() == 0 || image.height() == 0 {
            return;
        }

        let width = image.width() as usize;
        let height = image.height() as usize;
        let phase_x: f32 = rng.random_range(0.0..TAU);
        let phase_y: f32 = rng.random_range(0.0..TAU);

        let offset_x_lut: Vec<f32> = (0..height)
            .map(|y| self.amplitude * ((y as f32 * self.frequency) + phase_x).sin())
            .collect();
        let offset_y_lut: Vec<f32> = (0..width)
            .map(|x| self.amplitude * ((x as f32 * self.frequency) + phase_y).cos())
            .collect();

        let src = image.clone();

        for (y, &ox) in offset_x_lut.iter().enumerate() {
            let yf = y as f32;
            for (x, &oy) in offset_y_lut.iter().enumerate() {
                *image.get_pixel_mut(x as u32, y as u32) =
                    sample_rgb_bilinear(&src, x as f32 + ox, yf + oy);
            }
        }
    }
}

/// Dual-harmonic elastic warp filter with smooth bilinear interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elastic {
    /// Displacement strength in pixels (clamped to `0.0..=30.0`).
    pub strength: f32,
    /// Base spatial frequency (clamped to `0.005..=0.5`).
    pub frequency: f32,
}

impl Elastic {
    /// Creates a new [`Elastic`] distortion filter.
    pub fn new(strength: f32, frequency: f32) -> Self {
        Self {
            strength: strength.clamp(0.0, 30.0),
            frequency: frequency.clamp(0.005, 0.5),
        }
    }
}

impl Default for Elastic {
    fn default() -> Self {
        Self {
            strength: 2.2,
            frequency: 0.055,
        }
    }
}

impl Filter for Elastic {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        if self.strength <= 0.0 || image.width() == 0 || image.height() == 0 {
            return;
        }

        let width = image.width() as usize;
        let height = image.height() as usize;
        let p1: f32 = rng.random_range(0.0..TAU);
        let p2: f32 = rng.random_range(0.0..TAU);
        let f1 = self.frequency;
        let f2 = self.frequency * 1.73;

        let dx_y: Vec<f32> = (0..height)
            .map(|y| {
                let yf = y as f32;
                self.strength * (0.65 * (yf * f1 + p1).sin() + 0.35 * (yf * f2 + p2).cos())
            })
            .collect();
        let dy_x: Vec<f32> = (0..width)
            .map(|x| {
                let xf = x as f32;
                self.strength * (0.65 * (xf * f1 + p2).cos() + 0.35 * (xf * f2 + p1).sin())
            })
            .collect();

        let src = image.clone();

        for (y, &ox) in dx_y.iter().enumerate() {
            let yf = y as f32;
            for (x, &oy) in dy_x.iter().enumerate() {
                *image.get_pixel_mut(x as u32, y as u32) =
                    sample_rgb_bilinear(&src, x as f32 + ox, yf + oy);
            }
        }
    }
}
