# Declarative Macros

`captcha-rs` provides nine zero-proc-macro declarative macros (`macro_rules!`) covering services, visual/math CAPTCHAs, next-gen KDF Proof-of-Work v2, interactive puzzles, palettes, filters, and font pools. They add zero extra compile time and expand directly to standard builders.

All macros are re-exported in `captcha_rs::prelude::*` under their respective Cargo feature gates.

---

## `captcha_service!` (`feature = "token"`, enabled by default)

Constructs a thread-safe `CaptchaService` in one flat declarative block:

```rust
use captcha_rs::prelude::*;

// Production-ready service with TTL and fail-closed replay protection
let service = captcha_service! {
    engine: text_engine!(Medium, dark_mode: true),
    secret: "replace-with-env-secret",
    ttl_secs: 300,
    consume_on_attempt: false,
    replay_capacity: 50_000,
};

let issued = service.issue().unwrap();
let answer = issued.challenge.answer().to_owned();
service.verify(issued.token(), &answer).unwrap();
assert_eq!(service.verify(issued.token(), &answer), Err(VerifyError::Replayed));

// Minimal positional shorthand
let quick_svc = captcha_service!(TextEngine::easy(), "server-secret");
let _ = quick_svc.issue().unwrap();
```

### Supported Keys

| Key | Value Type | Maps To |
| :--- | :--- | :--- |
| `engine` *(first key)* | `impl Engine` | Passed to `CaptchaService::new` / `with_codec` |
| `secret` *(second key)* | `impl Into<SecretKey>` | Primary signing key |
| `codec` *(optional third key)* | `impl TokenCodec` | Uses `CaptchaService::with_codec(...)` (e.g., `JwtTokenCodec::new()`) |
| `ttl` / `ttl_secs` | `Duration` / `u64` | `.ttl(...)` |
| `leeway` / `leeway_secs` | `Duration` / `u64` | `.leeway(...)` |
| `consume_on_attempt` | `bool` | `.consume_on_attempt(...)` |
| `fallback_secret` | `impl Into<SecretKey>` | `.fallback_secret(...)` |
| `fallback_secrets` | `[secret1, secret2, ...]` | `.fallback_secrets([...])` |
| `replay_capacity` | `usize` | `.replay_store(InMemoryReplayStore::new(cap))` |
| `replay_store` | `impl ReplayStore` | `.replay_store(...)` |
| `shared_replay_store` | `Arc<dyn ReplayStore>` | `.shared_replay_store(...)` |

---

## `text_engine!` (`feature = "text"`, enabled by default)

Declaratively constructs a reusable, `Clone + Send + Sync` `TextEngine` (with shorthand `mode: Math | Numeric | Alphanumeric` and `theme: Light | Dark`):

```rust
use captcha_rs::prelude::*;

let e1 = text_engine!();
let e2 = text_engine!(Hard, dark_mode: true, length: 6);
let e3 = text_engine! {
    preset: Medium,
    size: (220, 75),
    theme: Dark,
    mode: Math,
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
| `mode` | `Alphanumeric \| Numeric \| Math \| ChallengeMode` | `.mode(m)` |
| `dark_mode` | `bool` | `.dark_mode(b)` |
| `theme` | `Light \| Dark \| Theme` | `.theme(t)` |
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

## `captcha!` (`feature = "text"`, enabled by default)

One-shot shorthand that expands to `text_engine!(...).generate()` and returns a lazy `TextChallenge`:

```rust
use captcha_rs::prelude::*;

let c1 = captcha!();
let c2 = captcha!(Easy, dark_mode: true);
let c3 = captcha! {
    preset: Hard,
    mode: Numeric,
    length: 6,
};

assert_eq!(c1.answer().len(), 5);
assert_eq!(c2.answer().len(), 4);
assert_eq!(c3.answer().len(), 6);
```

---

## `pow_engine!` (`feature = "pow"`)

Declaratively configures a `KdfPowEngine` for KDF Proof-of-Work v2:

```rust
#[cfg(feature = "pow")]
{
    use captcha_rs::prelude::*;

    // Default deterministic PBKDF2/SHA-256 (0-KDF constant-time server verification)
    let default_pow = pow_engine!();

    // Custom deterministic range & cost
    let custom_pow = pow_engine!(Pbkdf2Sha256, cost: 200, counter_range: (1, 20), key_prefix_bytes: 16);

    // Probabilistic mode (0-KDF challenge generation; client searches until derived key starts with "0")
    let prob_pow = pow_engine!(Probabilistic, prefix: "0", cost: 100);

    let ch = custom_pow.generate().unwrap();
    let sol = ch.solve().unwrap();
    assert_eq!(default_pow.algorithm(), KdfAlgorithm::Pbkdf2Sha256);
    assert!(prob_pow.generate().is_ok());
    assert_eq!(sol.derived_key.len(), 64);
}
```

### Supported Keys

| Key | Value Type | Maps To |
| :--- | :--- | :--- |
| *(first shorthand)* | `Pbkdf2Sha256 \| Pbkdf2Sha384 \| Pbkdf2Sha512 \| Sha256 \| Sha384 \| Sha512 \| Argon2id \| Scrypt \| Probabilistic` | Initial algorithm / mode |
| `algorithm` | Variant ident or `KdfAlgorithm` | `.algorithm(...)` |
| `cost` | `u32` | `.cost(c)` |
| `memory_kib` / `memory_cost` | `u32` | `.memory_cost(m)` |
| `parallelism` | `u32` | `.parallelism(p)` |
| `key_length` | `usize` | `.key_length(len)` |
| `key_prefix_bytes` | `usize` | `.key_prefix_bytes(n)` |
| `max_counter` | `u32` | `.max_counter(n)` |
| `counter_range` | `(u32, u32)` | `.deterministic_range(min, max)` |
| `prefix` / `probabilistic` | `impl Into<String>` | `.probabilistic(hex_prefix)` |
| `counter_mode` | `Uint32 \| String \| CounterMode` | `.counter_mode(...)` |
| `hmac_algorithm` | `Sha256 \| Sha384 \| Sha512 \| PowAlgorithm` | `.hmac_algorithm(...)` |

---

## `slider_engine!` & `rotate_engine!` (`feature = "puzzle"`)

Declaratively build interactive puzzle engines ready for `captcha_service!`:

```rust
#[cfg(feature = "puzzle")]
{
    use captcha_rs::prelude::*;

    let slider = slider_engine! {
        size: (300, 150),
        piece_size: 44,
        tolerance: 6,
        decoys: 1,
        dark_mode: true,
        seed: 42,
    };

    let rotate = rotate_engine! {
        size: 180,
        tolerance_deg: 12,
        dark_mode: true,
        seed: 7,
    };

    assert_eq!(slider.generate().background().width(), 300);
    assert_eq!(rotate.generate().image().width(), 180);
}
```

---

## `palette!`, `filters!` & `font_pool!` (`feature = "text"`)

```rust
use captcha_rs::prelude::*;

// Compile-time validated gradient palette
const GRADIENT: Palette = palette! {
    bg: "#0f172a",
    gradient: "#1e293b",
    fg: ["#38bdf8", "#a78bfa", "#34d399"],
    shadow: "#020617",
};

// Heterogeneous Vec<Box<dyn Filter>> without Box::new boilerplate
let chain = filters![GhostGrid::new(14), Wave::new(2.5, 0.06), Dots::new(30)];

// Embedded TrueType/OpenType font pool
let pool = font_pool![
    include_bytes!("../fonts/LiberationSans-Bold.ttf"),
    include_bytes!("../fonts/LiberationSerif-Bold.ttf"),
]
.expect("valid embedded fonts");

assert_eq!(GRADIENT.foreground.len(), 3);
assert_eq!(chain.len(), 3);
assert_eq!(pool.len(), 2);
```
