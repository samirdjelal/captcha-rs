//! Ergonomic zero-overhead declarative macros (`macro_rules!`).

/// Declaratively builds a reusable [`crate::text::TextEngine`].
///
/// # Example
/// ```rust
/// use captcha_rs::prelude::*;
///
/// let engine = text_engine! {
///     preset: Hard,
///     dark_mode: true,
///     mode: ChallengeMode::Math,
///     filters: [GhostGrid::new(14), Elastic::default()],
/// };
/// let challenge = engine.generate();
/// assert!(challenge.prompt().ends_with("=?"));
/// ```
#[cfg(feature = "text")]
#[macro_export]
macro_rules! text_engine {
    () => {
        $crate::text::TextEngine::medium()
    };

    (Minimal $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Minimal);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (Easy $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Easy);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (Medium $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Medium);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (Hard $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Hard);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (Extreme $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Extreme);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};

    (preset: Minimal $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Minimal);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (preset: Easy $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Easy);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (preset: Medium $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Medium);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (preset: Hard $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Hard);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (preset: Extreme $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($crate::text::Difficulty::Extreme);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};
    (preset: $diff:expr $(, $($rest:tt)*)?) => {{
        let __b = $crate::text::TextEngine::preset($diff);
        $crate::__captcha_apply!(__b $(, $($rest)*)?).build()
    }};

    ($($rest:tt)+) => {{
        let __b = $crate::text::TextEngine::builder();
        $crate::__captcha_apply!(__b, $($rest)+).build()
    }};
}

/// Declaratively generates a one-shot lazy [`crate::text::TextChallenge`].
///
/// Defaults to [`crate::text::Difficulty::Medium`] with modern slate-gradient theming.
///
/// # Examples
/// ```rust
/// use captcha_rs::prelude::*;
///
/// let c1 = captcha!();
/// let c2 = captcha!(Hard, dark_mode: true, length: 6);
/// let c3 = captcha! {
///     preset: Medium,
///     size: (220, 75),
///     theme: Theme::Dark,
///     mode: ChallengeMode::Math,
///     seed: 42,
///     filters: [GhostGrid::new(14), Wave::default()],
/// };
/// assert_eq!(c1.answer().len(), 5);
/// assert_eq!(c2.answer().len(), 6);
/// assert!(c3.prompt().ends_with("=?"));
/// ```
#[cfg(feature = "text")]
#[macro_export]
macro_rules! captcha {
    ($($tt:tt)*) => {
        $crate::text_engine!($($tt)*).generate()
    };
}

#[doc(hidden)]
#[cfg(feature = "text")]
#[macro_export]
macro_rules! __captcha_apply {
    ($b:expr $(,)?) => { $b };

    ($b:expr, size: ($w:expr, $h:expr) $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.size($w, $h) $(, $($rest)*)?)
    };
    ($b:expr, text: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.text($val) $(, $($rest)*)?)
    };
    ($b:expr, length: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.length($val) $(, $($rest)*)?)
    };
    ($b:expr, chars: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.chars($val) $(, $($rest)*)?)
    };
    ($b:expr, width: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.width($val) $(, $($rest)*)?)
    };
    ($b:expr, height: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.height($val) $(, $($rest)*)?)
    };
    ($b:expr, dark_mode: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.dark_mode($val) $(, $($rest)*)?)
    };
    ($b:expr, theme: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.theme($val) $(, $($rest)*)?)
    };
    ($b:expr, palette: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.palette($val) $(, $($rest)*)?)
    };
    ($b:expr, mode: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.mode($val) $(, $($rest)*)?)
    };
    ($b:expr, complexity: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.complexity($val) $(, $($rest)*)?)
    };
    ($b:expr, drop_shadow: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.drop_shadow($val) $(, $($rest)*)?)
    };
    ($b:expr, interference_lines: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.interference_lines($val) $(, $($rest)*)?)
    };
    ($b:expr, interference_ellipses: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.interference_ellipses($val) $(, $($rest)*)?)
    };
    ($b:expr, distortion: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.distortion($val) $(, $($rest)*)?)
    };
    ($b:expr, rotation: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.char_rotation($val) $(, $($rest)*)?)
    };
    ($b:expr, skew: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.char_skew($val) $(, $($rest)*)?)
    };
    ($b:expr, scale_jitter: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.char_scale_jitter($val) $(, $($rest)*)?)
    };
    ($b:expr, offset_jitter: ($x:expr, $y:expr) $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.char_offset_jitter($x, $y) $(, $($rest)*)?)
    };
    ($b:expr, overlap: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.char_overlap($val) $(, $($rest)*)?)
    };
    ($b:expr, grid: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.grid($val) $(, $($rest)*)?)
    };
    ($b:expr, dots: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.dots($val) $(, $($rest)*)?)
    };
    ($b:expr, multi_font: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.multi_font($val) $(, $($rest)*)?)
    };
    ($b:expr, fonts: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.fonts($val) $(, $($rest)*)?)
    };
    ($b:expr, case_sensitive: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.case_sensitive($val) $(, $($rest)*)?)
    };
    ($b:expr, seed: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.seed($val) $(, $($rest)*)?)
    };
    ($b:expr, filters: [$($f:expr),* $(,)?] $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.filters($crate::filters![$($f),*]) $(, $($rest)*)?)
    };
}

/// Builds a heterogeneous `Vec<Box<dyn Filter>>` without repetitive `Box::new(...)` boilerplate.
///
/// # Example
/// ```rust
/// use captcha_rs::prelude::*;
///
/// let chain = filters![GhostGrid::new(14), Wave::default(), Dots::new(25)];
/// assert_eq!(chain.len(), 3);
/// ```
#[cfg(feature = "text")]
#[macro_export]
macro_rules! filters {
    ($($filter:expr),* $(,)?) => {{
        let __v: ::std::vec::Vec<::std::boxed::Box<dyn $crate::text::filter::Filter>> =
            ::std::vec![$(::std::boxed::Box::new($filter)),*];
        __v
    }};
}

/// Constructs a compile-time validated [`crate::text::Palette`] from hex color strings.
///
/// # Example
/// ```rust
/// use captcha_rs::prelude::*;
///
/// const BRAND_DARK: Palette = palette! {
///     bg: "#0f172a",
///     gradient: "#1e293b",
///     fg: ["#38bdf8", "#a78bfa", "#34d399"],
///     shadow: "#020617",
/// };
/// assert_eq!(BRAND_DARK.foreground.len(), 3);
/// ```
#[cfg(feature = "text")]
#[macro_export]
macro_rules! palette {
    (
        bg: $bg:expr,
        fg: [$($fg:expr),+ $(,)?],
        shadow: $shadow:expr $(,)?
    ) => {{
        const __FG: &[$crate::text::Color] = &[$($crate::text::Color::from_hex($fg)),+];
        $crate::text::Palette::from_static(
            $crate::text::Color::from_hex($bg),
            __FG,
            $crate::text::Color::from_hex($shadow),
        )
    }};
    (
        bg: $bg:expr,
        gradient: $end:expr,
        fg: [$($fg:expr),+ $(,)?],
        shadow: $shadow:expr $(,)?
    ) => {{
        const __FG: &[$crate::text::Color] = &[$($crate::text::Color::from_hex($fg)),+];
        $crate::text::Palette::from_static(
            $crate::text::Color::from_hex($bg),
            __FG,
            $crate::text::Color::from_hex($shadow),
        )
        .with_gradient($crate::text::Color::from_hex($end))
    }};
}

/// Constructs a [`crate::text::FontPool`] from one or more TTF/OTF byte slices.
///
/// # Example
/// ```rust,no_run
/// use captcha_rs::font_pool;
///
/// let pool = font_pool![
///     include_bytes!("../fonts/LiberationSans-Bold.ttf"),
///     include_bytes!("../fonts/LiberationMono-Bold.ttf"),
/// ].expect("valid fonts");
/// ```
#[cfg(feature = "text")]
#[macro_export]
macro_rules! font_pool {
    ($($bytes:expr),+ $(,)?) => {{
        $crate::text::FontPool::from_bytes_list::<_, &[u8]>([$($bytes.as_slice()),+])
    }};
}
