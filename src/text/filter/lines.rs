use super::Filter;
use crate::text::color::{Color, Palette};
use image::{Rgb, RgbImage};
use rand::{Rng, RngCore};

/// Anti-aliased cubic Bézier interference line filter with translucent alpha blending.
#[derive(Debug, Clone)]
pub struct BezierLines {
    /// Number of curves to draw (`0..=100`).
    pub count: usize,
    /// Stroke thickness in pixels (`1..=5`).
    pub thickness: u8,
    /// Stroke opacity (`0.1..=1.0`, default `0.72`).
    pub opacity: f32,
    /// Palette used to sample curve colors.
    pub palette: Palette,
}

impl BezierLines {
    /// Creates a [`BezierLines`] filter using the default light palette.
    pub fn new(count: usize) -> Self {
        Self {
            count: count.min(100),
            thickness: 1,
            opacity: 0.72,
            palette: Palette::light(),
        }
    }

    /// Sets stroke thickness in pixels (`1..=5`).
    #[must_use]
    pub fn thickness(mut self, thickness: u8) -> Self {
        self.thickness = thickness.clamp(1, 5);
        self
    }

    /// Sets stroke opacity (`0.1..=1.0`).
    #[must_use]
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.1, 1.0);
        self
    }

    /// Sets the palette used to sample curve colors.
    #[must_use]
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = palette;
        self
    }
}

impl Default for BezierLines {
    fn default() -> Self {
        Self::new(3)
    }
}

impl Filter for BezierLines {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        let width = image.width();
        let height = image.height();
        if width <= 6 || height <= 6 || self.count == 0 {
            return;
        }

        let half_h = (height / 2).max(6);
        let max_y = height.saturating_sub(5).max(half_h);
        let q1 = (width / 4) as f32;
        let q3 = ((width / 4) * 3).max((width / 4) + 1) as f32;
        let radius = (self.thickness as f32 * 0.55).max(0.65);

        for _ in 0..self.count {
            let p0 = (4.0_f32, rand_f32(rng, 4.0, max_y as f32));
            let p3 = (
                width.saturating_sub(4) as f32,
                rand_f32(rng, 4.0, max_y as f32),
            );
            let p1 = (rand_f32(rng, q1, q3), rand_f32(rng, 2.0, max_y as f32));
            let p2 = (rand_f32(rng, q1, q3), rand_f32(rng, 2.0, max_y as f32));

            let color = self.palette.pick_foreground(rng);
            draw_aa_cubic_bezier(image, p0, p1, p2, p3, radius, self.opacity, color);
        }
    }
}

/// Anti-aliased translucent hollow ellipse distraction filter.
#[derive(Debug, Clone)]
pub struct Ellipses {
    /// Number of ellipses to draw (`0..=100`).
    pub count: usize,
    /// Stroke opacity (`0.1..=1.0`, default `0.50`).
    pub opacity: f32,
    /// Palette used to sample ellipse colors.
    pub palette: Palette,
}

impl Ellipses {
    /// Creates an [`Ellipses`] filter using the default light palette.
    pub fn new(count: usize) -> Self {
        Self {
            count: count.min(100),
            opacity: 0.50,
            palette: Palette::light(),
        }
    }

    /// Sets stroke opacity (`0.1..=1.0`).
    #[must_use]
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity.clamp(0.1, 1.0);
        self
    }

    /// Sets the palette used to sample ellipse colors.
    #[must_use]
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = palette;
        self
    }

    /// Configures a single fixed ellipse color.
    #[must_use]
    pub fn color(mut self, color: impl Into<Color>) -> Self {
        self.palette = Palette::new(self.palette.background, vec![color.into()]);
        self
    }
}

impl Default for Ellipses {
    fn default() -> Self {
        Self::new(2)
    }
}

impl Filter for Ellipses {
    fn apply(&self, image: &mut RgbImage, rng: &mut dyn RngCore) {
        let width = image.width();
        let height = image.height();
        if width <= 25 || height <= 15 || self.count == 0 {
            return;
        }
        let max_x = (width - 12) as i32;
        let max_y = (height - 8) as i32;

        for _ in 0..self.count {
            let rx = rng.random_range(10..=18) as f32;
            let ry = rng.random_range(9..=16) as f32;
            let cx = rng.random_range(12..=max_x) as f32;
            let cy = rng.random_range(8..=max_y) as f32;
            let color = self.palette.pick_foreground(rng);
            draw_aa_ellipse(image, cx, cy, rx, ry, 1.15, self.opacity, color);
        }
    }
}

#[inline]
fn blend_pixel(image: &mut RgbImage, x: i32, y: i32, color: Color, alpha: f32) {
    if x < 0 || y < 0 || x >= image.width() as i32 || y >= image.height() as i32 || alpha <= 0.004 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    let dst = image.get_pixel_mut(x as u32, y as u32);
    *dst = Rgb([
        (dst.0[0] as f32 * inv + color.0[0] as f32 * a).round() as u8,
        (dst.0[1] as f32 * inv + color.0[1] as f32 * a).round() as u8,
        (dst.0[2] as f32 * inv + color.0[2] as f32 * a).round() as u8,
    ]);
}

#[allow(clippy::too_many_arguments)]
fn draw_aa_cubic_bezier(
    image: &mut RgbImage,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    radius: f32,
    opacity: f32,
    color: Color,
) {
    let steps = ((image.width() + image.height()) as usize).clamp(48, 800);
    let mut prev = p0;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let tt = t * t;
        let uu = u * u;
        let x = uu * u * p0.0 + 3.0 * uu * t * p1.0 + 3.0 * u * tt * p2.0 + tt * t * p3.0;
        let y = uu * u * p0.1 + 3.0 * uu * t * p1.1 + 3.0 * u * tt * p2.1 + tt * t * p3.1;
        draw_aa_segment(image, prev, (x, y), radius, opacity, color);
        prev = (x, y);
    }
}

fn draw_aa_segment(
    image: &mut RgbImage,
    a: (f32, f32),
    b: (f32, f32),
    radius: f32,
    opacity: f32,
    color: Color,
) {
    let min_x = (a.0.min(b.0) - radius - 1.0).floor() as i32;
    let max_x = (a.0.max(b.0) + radius + 1.0).ceil() as i32;
    let min_y = (a.1.min(b.1) - radius - 1.0).floor() as i32;
    let max_y = (a.1.max(b.1) + radius + 1.0).ceil() as i32;

    let abx = b.0 - a.0;
    let aby = b.1 - a.1;
    let ab_len2 = (abx * abx + aby * aby).max(1e-6);

    for py in min_y..=max_y {
        for px in min_x..=max_x {
            let apx = px as f32 - a.0;
            let apy = py as f32 - a.1;
            let proj = ((apx * abx + apy * aby) / ab_len2).clamp(0.0, 1.0);
            let cx = a.0 + abx * proj;
            let cy = a.1 + aby * proj;
            let dist = ((px as f32 - cx).powi(2) + (py as f32 - cy).powi(2)).sqrt();
            let cov = (radius + 0.65 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(image, px, py, color, cov * opacity * 0.48);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_aa_ellipse(
    image: &mut RgbImage,
    cx: f32,
    cy: f32,
    rx: f32,
    ry: f32,
    stroke_w: f32,
    opacity: f32,
    color: Color,
) {
    let half_s = stroke_w * 0.5;
    let x0 = (cx - rx - stroke_w - 1.0).floor() as i32;
    let x1 = (cx + rx + stroke_w + 1.0).ceil() as i32;
    let y0 = (cy - ry - stroke_w - 1.0).floor() as i32;
    let y1 = (cy + ry + stroke_w + 1.0).ceil() as i32;

    for py in y0..=y1 {
        let dy = py as f32 - cy;
        for px in x0..=x1 {
            let dx = px as f32 - cx;
            let nx = dx / rx;
            let ny = dy / ry;
            let norm = (nx * nx + ny * ny).sqrt();
            if norm < 1e-4 {
                continue;
            }
            let grad = ((nx / rx).powi(2) + (ny / ry).powi(2)).sqrt();
            let dist = ((norm - 1.0) / grad).abs();
            let cov = (half_s + 0.7 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(image, px, py, color, cov * opacity);
            }
        }
    }
}

#[inline]
fn rand_f32(rng: &mut dyn RngCore, min: f32, max: f32) -> f32 {
    if max <= min {
        min
    } else {
        rng.random_range(min..=max)
    }
}
