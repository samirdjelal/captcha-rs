# Declarative Macros

`captcha-rs` provides five zero-proc-macro declarative macros (`macro_rules!`) when the `text` feature is enabled. They add zero extra compile time and expand directly to standard builder calls.

All five are re-exported in `captcha_rs::prelude::*`.

---

## `text_engine!`

Declaratively constructs a reusable, `Clone + Send + Sync` `TextEngine`:

```rust
use captcha_rs::prelude::*;

// Default Difficulty::Medium
let e1 = text_engine!();

// Preset shorthand + inline overrides
let e2 = text_engine!(Hard, dark_mode: true, length: 6);

// Full declarative configuration block
let e3 = text_engine! {
    preset: Medium,
    size: (220, 75),
    theme: Theme::Dark,
    mode: ChallengeMode::Math,
    rotation: 20.0,
    skew: 0.22,
    scale_jitter: 0.15,
    offset_jitter: (3, 4),
    overlap: 2,
    grid: 14,
    dots: 25,
    drop_shadow: true,
    case_sensitive: false,
    seed: 42,
    filters: [GhostGrid::new(16), Elastic::default()],
};

assert_eq!(e1.generate().answer().len(), 5);
assert_eq!(e2.generate().answer().len(), 6);
assert!(e3.generate().prompt().ends_with("=?"));
```

### Supported Keys

| Key | Value Type | Maps To |
| :--- | :--- | :--- |
| `preset` *(first key)* | `Minimal \| Easy \| Medium \| Hard \| Extreme \| expr` | `TextEngine::preset(...)` |
| `size` | `(u32, u32)` | `.size(w, h)` |
| `width` / `height` | `u32` | `.width(w)` / `.height(h)` |
| `text` | `impl Into<String>` | `.text(s)` |
| `length` | `usize` | `.length(n)` |
| `chars` | `Vec<char>` | `.chars(v)` |
| `mode` | `ChallengeMode` | `.mode(m)` |
| `dark_mode` | `bool` | `.dark_mode(b)` |
| `theme` | `Theme` | `.theme(t)` |
| `palette` | `Palette` | `.palette(p)` |
| `complexity` | `u32` | `.complexity(c)` |
| `drop_shadow` | `bool` | `.drop_shadow(b)` |
| `interference_lines` | `usize` | `.interference_lines(n)` |
| `interference_ellipses` | `usize` | `.interference_ellipses(n)` |
| `distortion` | `u32` | `.distortion(n)` |
| `rotation` | `f32` | `.char_rotation(deg)` |
| `skew` | `f32` | `.char_skew(s)` |
| `scale_jitter` | `f32` | `.char_scale_jitter(r)` |
| `offset_jitter` | `(i32, i32)` | `.char_offset_jitter(x, y)` |
| `overlap` | `i32` | `.char_overlap(px)` |
| `grid` | `u32` | `.grid(spacing)` |
| `dots` | `usize` | `.dots(count)` |
| `multi_font` | `bool` | `.multi_font(b)` |
| `fonts` | `FontPool` | `.fonts(pool)` |
| `case_sensitive` | `bool` | `.case_sensitive(b)` |
| `seed` | `u64` | `.seed(s)` |
| `filters` | `[Filter, ...]` | `.filters(filters![...])` |

---

## `captcha!`

One-shot shorthand that expands to `text_engine!(...).generate()` and returns a lazy `TextChallenge`:

```rust
use captcha_rs::prelude::*;

let c1 = captcha!();
let c2 = captcha!(Easy, dark_mode: true);
let c3 = captcha! {
    preset: Hard,
    mode: ChallengeMode::Numeric,
    length: 6,
};

assert_eq!(c1.answer().len(), 5);
assert_eq!(c2.answer().len(), 4);
assert_eq!(c3.answer().len(), 6);
```

---

## `palette!`

Constructs a `const`-compatible `Palette` from hex color strings (`#RGB` or `#RRGGBB`). Malformed hex strings fail at **compile time**.

```rust
use captcha_rs::prelude::*;

// Solid background
const SOLID: Palette = palette! {
    bg: "#ffffff",
    fg: ["#1d4ed8", "#be123c", "#0f766e"],
    shadow: "#94a3b8",
};

// Diagonal gradient background
const GRADIENT: Palette = palette! {
    bg: "#0f172a",
    gradient: "#1e293b",
    fg: ["#38bdf8", "#a78bfa", "#34d399"],
    shadow: "#020617",
};

assert_eq!(SOLID.foreground.len(), 3);
assert!(GRADIENT.background_gradient_end.is_some());
```

---

## `filters!`

Creates a heterogeneous `Vec<Box<dyn Filter>>` without manual `Box::new(...)` wrapping:

```rust
use captcha_rs::prelude::*;

let chain = filters![
    GhostGrid::new(14),
    Wave::new(2.5, 0.06),
    Dots::new(30),
];
assert_eq!(chain.len(), 3);
```

---

## `font_pool!`

Builds a `Result<FontPool, CaptchaError>` from one or more TTF/OTF byte slices:

```rust
use captcha_rs::prelude::*;

let pool = font_pool![
    include_bytes!("../fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../fonts/LiberationSerif-Bold.ttf"),
]
.expect("valid embedded fonts");

assert_eq!(pool.len(), 2);
```
