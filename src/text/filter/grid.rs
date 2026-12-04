use super::Filter;
use crate::text::color::{Color, Palette};
use image::RgbImage;
use rand::{Rng, RngCore};

/// Subtle ghost grid mesh that disrupts OCR line segmentation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GhostGrid {
    /// Grid spacing in pixels (`4..=200`).
    pub spacing: u32,
    /// Optional explicit grid color (otherwise derived from background luminance).
    pub color: Option<Color>,
    /// Blend opacity (`0.05..=1.0`).
    pub opacity: f32,
}

impl GhostGrid {
    /// Creates a new [`GhostGrid`] filter with the given pixel spacing.
    pub fn new(spacing: u32) -> Self {
        Self {
            spacing: spacing.clamp(4, 200),
            color: None,
            opacity: 0.25,
        }
    }

    /// Sets an explicit grid line color.
    #[must_use]
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.color = Some(color.into());
        self
    }

    /// Sets the blend opacity (`0.05..=1.0`).
    #[must_use]
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.05, 1.0);
        self
    }
}

impl Default for GhostGrid {
    fn default() -> Self {
        Self::new(14)
    }
}

impl Filter for GhostGrid {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        let width = image.width();
        let height = image.height();
        if width < 8 || height < 8 || self.spacing < 4 {
            return;
        }

        let phase_x = rng.random_range(0..self.spacing);
        let phase_y = rng.random_range(0..self.spacing);

        let line_color = self.color.unwrap_or_else(|| {
            let corner = image.get_pixel(0, 0).0;
            let luma = (corner[0] as u16 + corner[1] as u16 + corner[2] as u16) / 3;
            if luma < 128 {
                Color([150, 160, 180])
            } else {
                Color([110, 125, 145])
            }
        });

        let alpha = self.opacity;
        let inv = 1.0 - alpha;

        let mut x = phase_x;
        while x < width {
            for y in 0..height {
                let p = image.get_pixel_mut(x, y);
                p.0[0] = (p.0[0] as f32 * inv + line_color.0[0] as f32 * alpha) as u8;
                p.0[1] = (p.0[1] as f32 * inv + line_color.0[1] as f32 * alpha) as u8;
                p.0[2] = (p.0[2] as f32 * inv + line_color.0[2] as f32 * alpha) as u8;
            }
            x = x.saturating_add(self.spacing);
        }

        let mut y = phase_y;
        while y < height {
            for x in 0..width {
                let p = image.get_pixel_mut(x, y);
                p.0[0] = (p.0[0] as f32 * inv + line_color.0[0] as f32 * alpha) as u8;
                p.0[1] = (p.0[1] as f32 * inv + line_color.0[1] as f32 * alpha) as u8;
                p.0[2] = (p.0[2] as f32 * inv + line_color.0[2] as f32 * alpha) as u8;
            }
            y = y.saturating_add(self.spacing);
        }
    }
}

/// Anti-aliased translucent circular noise dots filter.
#[derive(Debug, Clone)]
pub struct Dots {
    /// Number of dots to scatter (`0..=500`).
    pub count: usize,
    /// Maximum dot radius in pixels (`1..=6`).
    pub max_radius: i32,
    /// Palette used to sample dot colors.
    pub palette: Palette,
}

impl Dots {
    /// Creates a new [`Dots`] filter with the given dot count.
    pub fn new(count: usize) -> Self {
        Self {
            count: count.min(500),
            max_radius: 2,
            palette: Palette::light(),
        }
    }

    /// Sets the maximum dot radius in pixels (`1..=6`).
    #[must_use]
    pub fn max_radius(mut self, radius: i32) -> Self {
        self.max_radius = radius.clamp(1, 6);
        self
    }

    /// Sets the palette used to sample dot colors.
    #[must_use]
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = palette;
        self
    }
}

impl Default for Dots {
    fn default() -> Self {
        Self::new(30)
    }
}

impl Filter for Dots {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        let width = image.width() as i32;
        let height = image.height() as i32;
        if width < 4 || height < 4 || self.count == 0 {
            return;
        }

        for _ in 0..self.count {
            let cx = rng.random_range(0..width) as f32;
            let cy = rng.random_range(0..height) as f32;
            let r = rng.random_range(0.9_f32..=(self.max_radius as f32));
            let color = self.palette.pick_foreground(rng);
            let opacity = rng.random_range(0.35_f32..=0.70);

            let pad = (r.ceil() as i32) + 1;
            let cxi = cx as i32;
            let cyi = cy as i32;

            for dy in -pad..=pad {
                let py = cyi + dy;
                if py < 0 || py >= height {
                    continue;
                }
                for dx in -pad..=pad {
                    let px = cxi + dx;
                    if px < 0 || px >= width {
                        continue;
                    }
                    let dist = ((px as f32 - cx).powi(2) + (py as f32 - cy).powi(2)).sqrt();
                    let cov = (r + 0.5 - dist).clamp(0.0, 1.0);
                    if cov > 0.01 {
                        let a = cov * opacity;
                        let inv = 1.0 - a;
                        let p = image.get_pixel_mut(px as u32, py as u32);
                        p.0[0] = (p.0[0] as f32 * inv + color.0[0] as f32 * a).round() as u8;
                        p.0[1] = (p.0[1] as f32 * inv + color.0[1] as f32 * a).round() as u8;
                        p.0[2] = (p.0[2] as f32 * inv + color.0[2] as f32 * a).round() as u8;
                    }
                }
            }
        }
    }
}
