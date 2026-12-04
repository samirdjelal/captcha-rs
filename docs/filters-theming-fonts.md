# Filters, Theming & Fonts

Customize every visual layer of `TextEngine`: brand palettes, gradients, font pools, per-character geometric transforms, and composable post-processing filters.

---

## Themes, Colors & Custom Palettes

`Theme::Light` and `Theme::Dark` use modern cool-slate and slate-navy diagonal gradients with high-contrast foreground inks. You can build custom palettes at compile time with `palette!` or at runtime with `Palette::new` / builder setters.

```rust
use captcha_rs::prelude::*;

// Compile-time validated hex palette (invalid hex fails at compile time!)
const BRAND_DARK: Palette = palette! {
    bg: "#0f172a",
    gradient: "#1e293b",
    fg: ["#38bdf8", "#a78bfa", "#34d399", "#fbbf24"],
    shadow: "#020617",
};

// Runtime-safe hex parsing
assert_eq!(Color::try_from_hex("#38bdf8"), Some(Color::rgb(56, 189, 248)));
assert_eq!(Color::try_from_hex("#fff"), Some(Color::rgb(255, 255, 255)));
assert_eq!(Color::try_from_hex("not-a-color"), None);

let engine = TextEngine::preset(Difficulty::Medium)
    .palette(BRAND_DARK)
    .drop_shadow(true)
    .build();

let challenge = engine.generate();
assert!(challenge.is_dark());
```

Quick builder overrides without constructing a full `Palette`:

```rust
use captcha_rs::prelude::*;

let engine = TextEngine::builder()
    .background_gradient(Color::from_hex("#1e1b4b"), Color::from_hex("#312e81"))
    .text_colors(vec![Color::from_hex("#fbbf24"), Color::from_hex("#38bdf8")])
    .shadow_color(Color::from_hex("#0f0d2e"))
    .drop_shadow(true)
    .build();

assert!(engine.generate().is_dark());
```

---

## Fonts & Multi-Font Pools

`captcha-rs` embeds three **SIL OFL-1.1** fonts (`Liberation Sans Bold`, `Liberation Serif Bold`, `Liberation Mono Bold`) cached via `OnceLock`. When multiple fonts are loaded in a `FontPool`, the renderer randomly picks a font **per character** to defeat template-matching OCR.

- `.multi_font(true)` *(default on Medium/Hard/Extreme)*: uses all 3 bundled OFL fonts.
- `.multi_font(false)`: uses `Liberation Sans Bold` only.
- `.font(bytes)` / `.font_arc(font)` / `.fonts(pool)`: supply your own TTF/OTF fonts.

```rust
use captcha_rs::prelude::*;

let pool = font_pool![
    include_bytes!("../fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../fonts/LiberationMono-Bold.ttf"),
]
.expect("valid TTF bytes");

let engine = TextEngine::builder()
    .fonts(pool)
    .build();

assert_eq!(engine.generate().answer().len(), 5);
```

---

## Per-Character Anti-OCR Transforms

Fine-tune geometric character transforms directly on `TextEngineBuilder` (all values are clamped to DoS-safe bounds):

| Method | Bounds | Effect |
| :--- | :--- | :--- |
| `.char_rotation(deg)` | `0.0..=60.0` | Random per-character rotation (`±deg`) |
| `.char_skew(shear)` | `0.0..=0.6` | Random horizontal shear per character |
| `.char_scale_jitter(ratio)` | `0.0..=0.45` | Random font-size variation (`±ratio`) |
| `.char_offset_jitter(x, y)` | `0..=30` px | Breaks fixed baseline and horizontal stride |
| `.char_overlap(px)` | `-20..=20` px | Pulls adjacent glyphs closer to defeat segmentation |

Setting all five to `0` activates the ultra-fast upright glyph path (used by `Difficulty::Minimal`).

---

## Composable Filter Pipeline

Attach built-in filters or write your own by implementing `Filter` (or wrapping a closure with `FnFilter`). Up to 32 custom filters can be chained per engine.

### Built-in Filters

| Filter | Description |
| :--- | :--- |
| `Wave::new(amplitude, frequency)` | Bilinear sinusoidal warp with 1D trig LUTs |
| `Elastic::new(strength, frequency)` | Dual-harmonic organic bilinear warp |
| `GhostGrid::new(spacing)` | Semi-transparent background/foreground grid mesh |
| `Dots::new(count)` | Anti-aliased translucent circular noise dots |
| `BezierLines::new(count)` | Anti-aliased cubic Bézier curves with configurable `.thickness()` and `.opacity()` |
| `Ellipses::new(count)` | Anti-aliased translucent distraction rings |
| `GaussianNoise::new(mean, stddev)` | Additive Gaussian pixel noise |
| `SaltAndPepper::new(rate)` | Impulse salt-and-pepper noise |

### Writing Custom Filters

```rust
use captcha_rs::prelude::*;
use image::RgbImage;
use rand::RngCore;

struct InvertBorder;

impl Filter for InvertBorder {
    fn apply(&self, image: &mut RgbImage, _rng: &mut dyn RngCore) {
        let (w, h) = image.dimensions();
        for x in 0..w {
            for y in [0, h.saturating_sub(1)] {
                let p = image.get_pixel_mut(x, y);
                p.0 = [255 - p.0[0], 255 - p.0[1], 255 - p.0[2]];
            }
        }
    }
}

let engine = TextEngine::preset(Difficulty::Easy)
    .filter(InvertBorder)
    .filters(filters![
        GhostGrid::new(14).opacity(0.25),
        Elastic::new(2.0, 0.05),
        FnFilter(|img, _rng| {
            let _ = img.dimensions();
        }),
    ])
    .build();

let img = engine.generate().into_image();
assert_eq!(img.width(), 160);
```
