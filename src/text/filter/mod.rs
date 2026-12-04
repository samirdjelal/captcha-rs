//! Composable post-processing filters for visual text CAPTCHAs.

mod grid;
mod lines;
mod noise;
mod wave;

pub use grid::{Dots, GhostGrid};
pub use lines::{BezierLines, Ellipses};
pub use noise::{GaussianNoise, SaltAndPepper};
pub use wave::{Elastic, Wave};

use image::RgbImage;
use rand::RngCore;

/// A composable post-processing image filter applied during raster CAPTCHA rendering.
pub trait Filter: Send + Sync {
    /// Applies this filter in place to `image`.
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore);
}

/// Adapts any `Fn(&mut RgbImage, &mut dyn RngCore) + Send + Sync` closure into a [`Filter`].
pub struct FnFilter<F>(pub F)
where
    F: Fn(&mut RgbImage, &mut dyn RngCore) + Send + Sync;

impl<F> Filter for FnFilter<F>
where
    F: Fn(&mut RgbImage, &mut dyn RngCore) + Send + Sync,
{
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        (self.0)(image, rng);
    }
}
