use crate::text::color::{Color, Palette};
use crate::text::config::{GlyphTransform, TextConfig};
use crate::text::filter::{
    BezierLines, Dots, Ellipses, Filter, GaussianNoise, GhostGrid, SaltAndPepper, Wave,
};
use crate::text::font::FontPool;
use ab_glyph::{Font, PxScale, point};
use image::{ImageBuffer, Rgb, RgbImage};
use imageproc::drawing::draw_text_mut;
use rand::{Rng, RngCore};

const SCALE_SM: f32 = 35.0;
const SCALE_MD: f32 = 42.0;
const SCALE_LG: f32 = 50.0;

pub(crate) fn render_background(width: u32, height: u32, palette: &Palette) -> RgbImage {
    match palette.background_gradient_end {
        None => ImageBuffer::from_pixel(width, height, palette.background.to_rgb()),
        Some(end) => {
            let start = palette.background;
            let denom = ((width.saturating_sub(1) + height.saturating_sub(1)).max(1)) as f32;
            ImageBuffer::from_fn(width, height, |x, y| {
                start.lerp(end, (x + y) as f32 / denom).to_rgb()
            })
        }
    }
}

pub(crate) fn render_raster(
    config: &TextConfig,
    display_text: &str,
    custom_filters: &[Box<dyn Filter>],
    rng: &mut dyn RngCore,
) -> RgbImage {
    let palette = config.resolved_palette();
    let mut image = render_background(config.width, config.height, &palette);

    if config.grid_spacing >= 4 {
        GhostGrid::new(config.grid_spacing)
            .opacity(0.22)
            .apply(&mut image, rng);
    }

    render_glyphs(
        display_text,
        &mut image,
        &palette,
        &config.fonts,
        &config.transform,
        config.drop_shadow,
        rng,
    );

    if config.distortion > 0 {
        Wave::from_level(config.distortion, rng).apply(&mut image, rng);
    }

    if config.interference_lines > 0 {
        BezierLines::new(config.interference_lines)
            .palette(palette.clone())
            .apply(&mut image, rng);
    }

    if config.interference_ellipses > 0 {
        Ellipses::new(config.interference_ellipses)
            .palette(palette.clone())
            .apply(&mut image, rng);
    }

    if config.dots > 0 {
        Dots::new(config.dots)
            .palette(palette.clone())
            .apply(&mut image, rng);
    }

    if config.complexity > 1 {
        GaussianNoise::new(
            (config.complexity - 1) as f64,
            ((5 * config.complexity) - 5) as f64,
        )
        .apply(&mut image, rng);

        SaltAndPepper::new((0.002 * config.complexity as f64) - 0.002).apply(&mut image, rng);
    }

    for filter in custom_filters {
        filter.apply(&mut image, rng);
    }

    image
}

fn render_glyphs(
    text: &str,
    image: &mut RgbImage,
    palette: &Palette,
    fonts: &FontPool,
    transform: &GlyphTransform,
    drop_shadow: bool,
    rng: &mut dyn RngCore,
) {
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return;
    }

    let count = chars.len();
    let width = image.width();
    let height = image.height();

    if transform.is_identity() {
        let usable_width = width.saturating_sub(10);
        let stride = (usable_width / count as u32).max(1);
        let y = (height / 2).saturating_sub(15) as i32;
        let scale = match count {
            1..=3 => SCALE_LG,
            4..=5 => SCALE_MD,
            _ => SCALE_SM,
        };
        let shadow_rgb = palette.shadow.to_rgb();
        let mut char_buf = [0u8; 4];

        for (i, ch) in chars.iter().enumerate() {
            let s = ch.encode_utf8(&mut char_buf);
            let font = fonts.pick(rng);
            let color = palette.pick_foreground(rng).to_rgb();
            let x = 5 + (i as u32 * stride) as i32;

            if drop_shadow {
                draw_text_mut(image, shadow_rgb, x + 2, y + 2, scale, font, s);
            }
            draw_text_mut(image, color, x, y, scale, font, s);
        }
        return;
    }

    let margin_x = (width as f32 * 0.06).max(4.0);
    let usable_w = (width as f32 - 2.0 * margin_x).max(8.0);
    let base_stride = usable_w / count as f32;
    let effective_stride = (base_stride - transform.overlap as f32).max(base_stride * 0.45);
    let total_span = effective_stride * (count.saturating_sub(1)) as f32 + base_stride;
    let start_x = ((width as f32 - total_span) * 0.5).max(margin_x);

    let base_scale = (height as f32 * 0.72)
        .min(base_stride * 1.35)
        .clamp(14.0, 180.0);

    let mut mask: Vec<u8> = Vec::new();
    let shadow_color = palette.shadow;

    for (i, &ch) in chars.iter().enumerate() {
        let font = fonts.pick(rng);
        let color = palette.pick_foreground(rng);

        let jitter_scale = if transform.scale_jitter > 0.0 {
            1.0 + rng.random_range(-transform.scale_jitter..=transform.scale_jitter)
        } else {
            1.0
        };
        let scale = (base_scale * jitter_scale).clamp(12.0, 220.0);

        let angle_rad = if transform.max_rotation_deg > 0.0 {
            rng.random_range(-transform.max_rotation_deg..=transform.max_rotation_deg)
                .to_radians()
        } else {
            0.0
        };

        let skew = if transform.max_skew > 0.0 {
            rng.random_range(-transform.max_skew..=transform.max_skew)
        } else {
            0.0
        };

        let jx = if transform.offset_jitter_x > 0 {
            rng.random_range(-transform.offset_jitter_x..=transform.offset_jitter_x) as f32
        } else {
            0.0
        };
        let jy = if transform.offset_jitter_y > 0 {
            rng.random_range(-transform.offset_jitter_y..=transform.offset_jitter_y) as f32
        } else {
            0.0
        };

        let center_x = start_x + (i as f32) * effective_stride + base_stride * 0.5 + jx;
        let center_y = (height as f32) * 0.5 + jy;

        let glyph = font
            .glyph_id(ch)
            .with_scale_and_position(PxScale::from(scale), point(0.0, 0.0));
        let Some(outlined) = font.outline_glyph(glyph) else {
            continue;
        };

        let bounds = outlined.px_bounds();
        let gw = (bounds.width().ceil() as usize).max(1);
        let gh = (bounds.height().ceil() as usize).max(1);

        mask.clear();
        mask.resize(gw * gh, 0);
        outlined.draw(|gx, gy, cov| {
            let idx = (gy as usize) * gw + (gx as usize);
            if idx < mask.len() {
                mask[idx] = (cov.clamp(0.0, 1.0) * 255.0).round() as u8;
            }
        });

        if drop_shadow {
            blit_transformed_mask(
                image,
                &mask,
                gw,
                gh,
                center_x + 2.0,
                center_y + 2.0,
                angle_rad,
                skew,
                shadow_color,
            );
        }

        blit_transformed_mask(
            image, &mask, gw, gh, center_x, center_y, angle_rad, skew, color,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn blit_transformed_mask(
    image: &mut RgbImage,
    mask: &[u8],
    gw: usize,
    gh: usize,
    center_x: f32,
    center_y: f32,
    angle_rad: f32,
    skew: f32,
    color: Color,
) {
    let half_w = gw as f32 * 0.5;
    let half_h = gh as f32 * 0.5;
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();

    let m00 = cos_a;
    let m01 = cos_a * skew - sin_a;
    let m10 = sin_a;
    let m11 = sin_a * skew + cos_a;

    let corners = [
        (-half_w, -half_h),
        (half_w, -half_h),
        (-half_w, half_h),
        (half_w, half_h),
    ];
    let mut min_dx = f32::INFINITY;
    let mut max_dx = f32::NEG_INFINITY;
    let mut min_dy = f32::INFINITY;
    let mut max_dy = f32::NEG_INFINITY;

    for (cx, cy) in corners {
        let tx = m00 * cx + m01 * cy;
        let ty = m10 * cx + m11 * cy;
        min_dx = min_dx.min(tx);
        max_dx = max_dx.max(tx);
        min_dy = min_dy.min(ty);
        max_dy = max_dy.max(ty);
    }

    let img_w = image.width() as i32;
    let img_h = image.height() as i32;

    let x0 = ((center_x + min_dx).floor() as i32 - 1).clamp(0, img_w);
    let x1 = ((center_x + max_dx).ceil() as i32 + 1).clamp(0, img_w);
    let y0 = ((center_y + min_dy).floor() as i32 - 1).clamp(0, img_h);
    let y1 = ((center_y + max_dy).ceil() as i32 + 1).clamp(0, img_h);

    let inv00 = cos_a + skew * sin_a;
    let inv01 = sin_a - skew * cos_a;
    let inv10 = -sin_a;
    let inv11 = cos_a;

    let gwf = gw as f32;
    let ghf = gh as f32;
    let fg = color.0;

    for py in y0..y1 {
        let dy = py as f32 - center_y;
        for px in x0..x1 {
            let dx = px as f32 - center_x;
            let sx = inv00 * dx + inv01 * dy + half_w;
            let sy = inv10 * dx + inv11 * dy + half_h;

            if sx < -0.5 || sy < -0.5 || sx >= gwf + 0.5 || sy >= ghf + 0.5 {
                continue;
            }

            let alpha = sample_bilinear(mask, gw, gh, sx, sy);
            if alpha <= 0.004 {
                continue;
            }

            let dst = image.get_pixel_mut(px as u32, py as u32);
            let inv = 1.0 - alpha;
            *dst = Rgb([
                (dst.0[0] as f32 * inv + fg[0] as f32 * alpha).round() as u8,
                (dst.0[1] as f32 * inv + fg[1] as f32 * alpha).round() as u8,
                (dst.0[2] as f32 * inv + fg[2] as f32 * alpha).round() as u8,
            ]);
        }
    }
}

#[inline]
fn sample_bilinear(mask: &[u8], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let x0 = x.floor() as isize;
    let y0 = y.floor() as isize;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;

    let sample = |ix: isize, iy: isize| -> f32 {
        if ix < 0 || iy < 0 || ix >= w as isize || iy >= h as isize {
            0.0
        } else {
            mask[(iy as usize) * w + (ix as usize)] as f32 / 255.0
        }
    };

    let c00 = sample(x0, y0);
    let c10 = sample(x0 + 1, y0);
    let c01 = sample(x0, y0 + 1);
    let c11 = sample(x0 + 1, y0 + 1);

    let top = c00 + (c10 - c00) * fx;
    let bot = c01 + (c11 - c01) * fx;
    top + (bot - top) * fy
}
