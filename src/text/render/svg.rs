use crate::text::config::TextConfig;
use ab_glyph::{Font, OutlineCurve};
use rand::{Rng, RngCore};
use std::fmt::Write;

/// Pure-Rust vector `<svg>` renderer built directly from `ab_glyph` glyph outlines.
pub(crate) fn render_svg(config: &TextConfig, display_text: &str, rng: &mut dyn RngCore) -> String {
    let palette = config.resolved_palette();
    let w = config.width;
    let h = config.height;
    let mut svg = String::with_capacity(4096);

    let _ = write!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" role="img" aria-label="CAPTCHA">"#
    );

    match palette.background_gradient_end {
        None => {
            let _ = write!(
                svg,
                r#"<rect width="{w}" height="{h}" fill="{}"/>"#,
                palette.background.to_hex()
            );
        }
        Some(end) => {
            let _ = write!(
                svg,
                r#"<defs><linearGradient id="bg" x1="0%" y1="0%" x2="100%" y2="100%"><stop offset="0%" stop-color="{}"/><stop offset="100%" stop-color="{}"/></linearGradient></defs><rect width="{w}" height="{h}" fill="url(#bg)"/>"#,
                palette.background.to_hex(),
                end.to_hex()
            );
        }
    }

    if config.grid_spacing >= 4 {
        let grid_color = if config.is_dark() {
            "#96a0b4"
        } else {
            "#6e7d91"
        };
        let phase_x = rng.random_range(0..config.grid_spacing);
        let phase_y = rng.random_range(0..config.grid_spacing);
        let mut grid_path = String::new();
        let mut x = phase_x;
        while x < w {
            let _ = write!(grid_path, "M{x} 0V{h}");
            x = x.saturating_add(config.grid_spacing);
        }
        let mut y = phase_y;
        while y < h {
            let _ = write!(grid_path, "M0 {y}H{w}");
            y = y.saturating_add(config.grid_spacing);
        }
        let _ = write!(
            svg,
            r#"<path d="{grid_path}" stroke="{grid_color}" stroke-opacity="0.24" stroke-width="1" fill="none"/>"#
        );
    }

    let chars: Vec<char> = display_text.chars().collect();
    if !chars.is_empty() {
        let count = chars.len();
        let margin_x = (w as f32 * 0.06).max(4.0);
        let usable_w = (w as f32 - 2.0 * margin_x).max(8.0);
        let base_stride = usable_w / count as f32;
        let effective_stride =
            (base_stride - config.transform.overlap as f32).max(base_stride * 0.45);
        let total_span = effective_stride * (count.saturating_sub(1)) as f32 + base_stride;
        let start_x = ((w as f32 - total_span) * 0.5).max(margin_x);
        let base_scale = (h as f32 * 0.70).min(base_stride * 1.30).clamp(14.0, 180.0);

        let wave_jitter = (config.distortion as f32 * 0.35).min(4.0);
        let shadow_hex = palette.shadow.to_hex();

        for (i, &ch) in chars.iter().enumerate() {
            let font = config.fonts.pick(rng);
            let color_hex = palette.pick_foreground(rng).to_hex();
            let glyph_id = font.glyph_id(ch);
            let Some(outline) = font.outline(glyph_id) else {
                continue;
            };

            let jitter_scale = if config.transform.scale_jitter > 0.0 {
                1.0 + rng
                    .random_range(-config.transform.scale_jitter..=config.transform.scale_jitter)
            } else {
                1.0
            };
            let px_scale = (base_scale * jitter_scale).clamp(12.0, 220.0);
            let upem = font.units_per_em().unwrap_or(1000.0);
            let factor = px_scale / upem;

            let rot_deg = if config.transform.max_rotation_deg > 0.0 {
                rng.random_range(
                    -config.transform.max_rotation_deg..=config.transform.max_rotation_deg,
                )
            } else {
                0.0
            };
            let skew_deg = if config.transform.max_skew > 0.0 {
                rng.random_range(-config.transform.max_skew..=config.transform.max_skew)
                    .atan()
                    .to_degrees()
            } else {
                0.0
            };
            let jx = if config.transform.offset_jitter_x > 0 {
                rng.random_range(
                    -config.transform.offset_jitter_x..=config.transform.offset_jitter_x,
                ) as f32
            } else {
                0.0
            };
            let jy = if config.transform.offset_jitter_y > 0 {
                rng.random_range(
                    -config.transform.offset_jitter_y..=config.transform.offset_jitter_y,
                ) as f32
            } else {
                0.0
            };

            let b = outline.bounds;
            let cx_local = (b.min.x + b.max.x) * 0.5 * factor;
            let cy_local = (b.min.y + b.max.y) * 0.5 * factor;

            let path_d = build_outline_path(
                &outline.curves,
                factor,
                cx_local,
                cy_local,
                wave_jitter,
                rng,
            );
            let tx = start_x + (i as f32) * effective_stride + base_stride * 0.5 + jx;
            let ty = (h as f32) * 0.5 + jy;

            if config.drop_shadow {
                let _ = write!(
                    svg,
                    r#"<path d="{path_d}" fill="{shadow_hex}" transform="translate({:.1},{:.1}) rotate({:.1}) skewX({:.1})"/>"#,
                    tx + 2.0,
                    ty + 2.0,
                    rot_deg,
                    skew_deg
                );
            }

            let _ = write!(
                svg,
                r#"<path d="{path_d}" fill="{color_hex}" transform="translate({:.1},{:.1}) rotate({:.1}) skewX({:.1})"/>"#,
                tx, ty, rot_deg, skew_deg
            );
        }
    }

    for _ in 0..config.interference_lines {
        let color_hex = palette.pick_foreground(rng).to_hex();
        let x1 = 4.0_f32;
        let y1 = rng.random_range(4.0..=(h as f32 * 0.5).max(5.0));
        let x2 = w.saturating_sub(4) as f32;
        let y2 = rng.random_range(
            (h as f32 * 0.5).min(h as f32 - 4.0).max(1.0)..=(h.saturating_sub(4).max(2)) as f32,
        );
        let cx1 = rng.random_range((w as f32 * 0.2)..=(w as f32 * 0.8).max(w as f32 * 0.21));
        let cy1 = rng.random_range(2.0..=(h.saturating_sub(2).max(3)) as f32);
        let cx2 = rng.random_range((w as f32 * 0.2)..=(w as f32 * 0.8).max(w as f32 * 0.21));
        let cy2 = rng.random_range(2.0..=(h.saturating_sub(2).max(3)) as f32);
        let sw = rng.random_range(1.1_f32..=2.2);

        let _ = write!(
            svg,
            r#"<path d="M{x1:.1} {y1:.1}C{cx1:.1} {cy1:.1} {cx2:.1} {cy2:.1} {x2:.1} {y2:.1}" stroke="{color_hex}" stroke-width="{sw:.1}" stroke-opacity="0.75" fill="none"/>"#
        );
    }

    for _ in 0..config.interference_ellipses {
        let color_hex = palette.pick_foreground(rng).to_hex();
        let cx = rng.random_range(10..=w.saturating_sub(10).max(10));
        let cy = rng.random_range(8..=h.saturating_sub(8).max(8));
        let rx = rng.random_range(8..=16);
        let ry = rng.random_range(8..=16);
        let _ = write!(
            svg,
            r#"<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" stroke="{color_hex}" stroke-width="1.2" stroke-opacity="0.55" fill="none"/>"#
        );
    }

    for _ in 0..config.dots {
        let color_hex = palette.pick_foreground(rng).to_hex();
        let cx = rng.random_range(0..w);
        let cy = rng.random_range(0..h);
        let r = rng.random_range(1.0_f32..=2.2);
        let _ = write!(
            svg,
            r#"<circle cx="{cx}" cy="{cy}" r="{r:.1}" fill="{color_hex}" fill-opacity="0.55"/>"#
        );
    }

    svg.push_str("</svg>");
    svg
}

fn build_outline_path(
    curves: &[OutlineCurve],
    factor: f32,
    cx: f32,
    cy: f32,
    jitter: f32,
    rng: &mut dyn RngCore,
) -> String {
    let mut d = String::with_capacity(curves.len() * 24);
    let mut last_end: Option<(f32, f32)> = None;

    let map_pt = |p: ab_glyph::Point, rng: &mut dyn RngCore| -> (f32, f32) {
        let jx = if jitter > 0.0 {
            rng.random_range(-jitter..=jitter) * 0.25
        } else {
            0.0
        };
        let jy = if jitter > 0.0 {
            rng.random_range(-jitter..=jitter) * 0.25
        } else {
            0.0
        };
        (p.x * factor - cx + jx, -(p.y * factor - cy) + jy)
    };

    for curve in curves {
        match *curve {
            OutlineCurve::Line(p0, p1) => {
                let s = map_pt(p0, rng);
                let e = map_pt(p1, rng);
                if last_end.is_none_or(|(lx, ly)| (lx - s.0).abs() > 0.2 || (ly - s.1).abs() > 0.2)
                {
                    let _ = write!(d, "M{:.1} {:.1}", s.0, s.1);
                }
                let _ = write!(d, "L{:.1} {:.1}", e.0, e.1);
                last_end = Some(e);
            }
            OutlineCurve::Quad(p0, p1, p2) => {
                let s = map_pt(p0, rng);
                let c = map_pt(p1, rng);
                let e = map_pt(p2, rng);
                if last_end.is_none_or(|(lx, ly)| (lx - s.0).abs() > 0.2 || (ly - s.1).abs() > 0.2)
                {
                    let _ = write!(d, "M{:.1} {:.1}", s.0, s.1);
                }
                let _ = write!(d, "Q{:.1} {:.1} {:.1} {:.1}", c.0, c.1, e.0, e.1);
                last_end = Some(e);
            }
            OutlineCurve::Cubic(p0, p1, p2, p3) => {
                let s = map_pt(p0, rng);
                let c1 = map_pt(p1, rng);
                let c2 = map_pt(p2, rng);
                let e = map_pt(p3, rng);
                if last_end.is_none_or(|(lx, ly)| (lx - s.0).abs() > 0.2 || (ly - s.1).abs() > 0.2)
                {
                    let _ = write!(d, "M{:.1} {:.1}", s.0, s.1);
                }
                let _ = write!(
                    d,
                    "C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
                    c1.0, c1.1, c2.0, c2.1, e.0, e.1
                );
                last_end = Some(e);
            }
        }
    }
    if !d.is_empty() {
        d.push('Z');
    }
    d
}
