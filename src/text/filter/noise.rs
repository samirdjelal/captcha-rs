use super::Filter;
use image::RgbImage;
use imageproc::noise::{gaussian_noise_mut, salt_and_pepper_noise_mut};
use rand::{Rng, RngCore};

/// Additive Gaussian noise filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GaussianNoise {
    /// Distribution mean (`-100.0..=100.0`).
    pub mean: f64,
    /// Distribution standard deviation (`0.0..=100.0`).
    pub stddev: f64,
}

impl GaussianNoise {
    /// Creates a new [`GaussianNoise`] filter.
    pub fn new(mean: f64, stddev: f64) -> Self {
        Self {
            mean: mean.clamp(-100.0, 100.0),
            stddev: stddev.clamp(0.0, 100.0),
        }
    }
}

impl Default for GaussianNoise {
    fn default() -> Self {
        Self {
            mean: 2.0,
            stddev: 12.0,
        }
    }
}

impl Filter for GaussianNoise {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        if self.stddev <= 0.0 && self.mean == 0.0 {
            return;
        }
        gaussian_noise_mut(image, self.mean, self.stddev, rng.random::<u64>());
    }
}

/// Impulse salt-and-pepper noise filter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaltAndPepper {
    /// Fraction of pixels perturbed (`0.0..=0.5`).
    pub rate: f64,
}

impl SaltAndPepper {
    /// Creates a new [`SaltAndPepper`] filter.
    pub fn new(rate: f64) -> Self {
        Self {
            rate: rate.clamp(0.0, 0.5),
        }
    }
}

impl Default for SaltAndPepper {
    fn default() -> Self {
        Self { rate: 0.006 }
    }
}

impl Filter for SaltAndPepper {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        if self.rate <= 0.0 {
            return;
        }
        salt_and_pepper_noise_mut(image, self.rate, rng.random::<u64>());
    }
}
