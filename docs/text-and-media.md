# Text, Math, SVG & Audio CAPTCHAs

The `text` feature (enabled by default) provides `TextEngine`, `TextEngineBuilder`, and lazy `TextChallenge` with raster, pure-Rust SVG, and PCM WAV audio outputs.

---

## Difficulty Presets

`TextEngine` ships with five tuned presets. Every preset uses modern slate-gradient theming (`Theme::Light` by default; call `.dark_mode(true)` for `Theme::Dark`).

| Preset | Chars | Size | Key Characteristics |
| :--- | :---: | :---: | :--- |
| `Difficulty::Minimal` | 5 | `130×40` | Ultra-fast upright single-font path; ideal for tests and max throughput |
| `Difficulty::Easy` | 4 | `160×56` | Gentle rotation (±10°), light skew, subtle wave, 2 AA curves |
| `Difficulty::Medium` *(default)* | 5 | `190×64` | 3-font OFL pool, ±18° rotation, skew, overlap, ghost grid, bilinear wave |
| `Difficulty::Hard` | 6 | `230×78` | Drop shadows, 35 translucent dots, stronger warp & interference |
| `Difficulty::Extreme` | 7 | `270×90` | Heavy overlap, dense grid, 60 dots, 6 AA curves, noise |

```rust
use captcha_rs::prelude::*;

let easy = TextEngine::easy();
let medium = TextEngine::default(); // Difficulty::Medium
let hard_dark = TextEngine::preset(Difficulty::Hard)
    .dark_mode(true)
    .build();

assert_eq!(easy.generate().answer().len(), 4);
assert_eq!(medium.generate().answer().len(), 5);
assert_eq!(hard_dark.generate().answer().len(), 6);
```

---

## Challenge Modes

Choose between three built-in challenge modes via `.mode(ChallengeMode::...)`:

- `ChallengeMode::Alphanumeric` *(default)*: Samples from `BASIC_CHAR` (54 characters excluding ambiguous `0/O/o/1/I/i/L/l`), or a custom `.chars(vec![...])` alphabet.
- `ChallengeMode::Numeric`: Samples digits `0`–`9` (`NUMERIC_CHAR`).
- `ChallengeMode::Math`: Generates simple arithmetic expressions (`+`, `-`, `x`). `prompt()` holds `"8+11=?"` while `answer()` holds `"19"`.

```rust
use captcha_rs::prelude::*;

let math_engine = TextEngine::preset(Difficulty::Medium)
    .mode(ChallengeMode::Math)
    .size(220, 70)
    .build();

let challenge = math_engine.generate();
assert!(challenge.prompt().ends_with("=?"));
let _: i32 = challenge.answer().parse().expect("numeric answer");
```

You can also enforce case-sensitive verification on `TextEngineBuilder` with `.case_sensitive(true)` (default is case-insensitive, whitespace-trimmed).

---

## Lazy Rendering (`OnceLock` Cache)

`TextEngine::generate()` and `CaptchaService::issue()` execute in **< 1 µs** because they generate only the challenge text and a deterministic render seed:

- Calling `to_svg()`, `to_svg_data_uri()`, `to_wav()`, or `to_audio_data_uri()` **never rasterizes pixels**.
- Calling `to_image()`, `to_bytes(...)`, or `to_data_uri(...)` rasterizes the RGB buffer once and caches it inside a thread-safe `OnceLock<DynamicImage>` so subsequent calls reuse the cached pixels.

```rust
use captcha_rs::prelude::*;

let challenge = TextEngine::medium().generate();

// Pure-Rust vector SVG — zero pixel rasterization (~82 us)
let svg: String = challenge.to_svg();
let svg_uri: String = challenge.to_svg_data_uri();
assert!(svg.starts_with("<svg "));
assert!(svg_uri.starts_with("data:image/svg+xml;base64,"));

// Lazy raster encoding (JPEG quality 1..=99)
let jpeg_bytes: Vec<u8> = challenge.to_jpeg_bytes(80).unwrap();
let jpeg_uri: String = challenge.to_jpeg_data_uri(80).unwrap();
assert_eq!(&jpeg_bytes[..2], &[0xFF, 0xD8]);
assert!(jpeg_uri.starts_with("data:image/jpeg;base64,"));
```

---

## Raster Output Formats (`JPEG`, `PNG`, `WebP`) & Saving to Disk

Pass `ImageFormat` to `to_bytes(...)` or `to_data_uri(...)`, or use the format-specific convenience methods:

- `ImageFormat::Jpeg { quality }` / `ImageFormat::jpeg(80)` *(default feature: `jpeg`)*
- `ImageFormat::Png` *(feature: `png`)*
- `ImageFormat::Webp` *(feature: `webp`)*

```rust
use captcha_rs::prelude::*;

let challenge = TextEngine::easy().generate();

let jpg = challenge.to_bytes(ImageFormat::jpeg(85)).unwrap();
assert!(!jpg.is_empty());

#[cfg(feature = "png")]
{
    let png_uri = challenge.to_png_data_uri().unwrap();
    assert!(png_uri.starts_with("data:image/png;base64,"));
}

#[cfg(feature = "webp")]
{
    let webp_uri = challenge.to_webp_data_uri().unwrap();
    assert!(webp_uri.starts_with("data:image/webp;base64,"));
}
```

Use `challenge.save(path)` to write directly to disk; the output format is inferred from `.jpg`/`.jpeg`, `.png`, `.webp`, `.svg`, or `.wav`.

---

## Accessible WAV Audio Fallback (`feature = "audio"`)

Enable the `audio` feature to synthesize a self-contained **16 kHz mono 16-bit PCM WAV** clip with zero external audio dependencies.

- In `ChallengeMode::Math`, audio speaks the prompt (stripping `=` and `?`) without revealing the answer.
- Because audio and visual outputs are generated from the **same `TextChallenge`**, a user who switches from visual to audio verifies against the exact same `CaptchaService` token.

```rust
#[cfg(feature = "audio")]
{
    use captcha_rs::prelude::*;

    let challenge = TextEngine::medium().generate();
    let wav_bytes: Vec<u8> = challenge.to_wav();
    let audio_uri: String = challenge.to_audio_data_uri();

    assert_eq!(&wav_bytes[0..4], b"RIFF");
    assert_eq!(&wav_bytes[8..12], b"WAVE");
    assert!(audio_uri.starts_with("data:audio/wav;base64,"));
}
```

---

## Deterministic Output for Tests

Use `.seed(u64)` on `TextEngineBuilder` or `engine.generate_with_seed(u64)` for 100% reproducible text, raster pixels, SVG paths, and WAV samples in tests:

```rust
use captcha_rs::prelude::*;

let engine = TextEngine::hard();
let a = engine.generate_with_seed(12345);
let b = engine.generate_with_seed(12345);

assert_eq!(a.answer(), b.answer());
assert_eq!(a.to_image().as_bytes(), b.to_image().as_bytes());
```
