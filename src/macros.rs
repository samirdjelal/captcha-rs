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
    ($b:expr, theme: Light $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.theme($crate::text::Theme::Light) $(, $($rest)*)?)
    };
    ($b:expr, theme: Dark $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.theme($crate::text::Theme::Dark) $(, $($rest)*)?)
    };
    ($b:expr, theme: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.theme($val) $(, $($rest)*)?)
    };
    ($b:expr, palette: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.palette($val) $(, $($rest)*)?)
    };
    ($b:expr, mode: Alphanumeric $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.mode($crate::text::ChallengeMode::Alphanumeric) $(, $($rest)*)?)
    };
    ($b:expr, mode: Numeric $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.mode($crate::text::ChallengeMode::Numeric) $(, $($rest)*)?)
    };
    ($b:expr, mode: Math $(, $($rest:tt)*)?) => {
        $crate::__captcha_apply!($b.mode($crate::text::ChallengeMode::Math) $(, $($rest)*)?)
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

/// Declaratively builds a thread-safe [`crate::token::CaptchaService`] with replay protection,
/// secret rotation, TTL, and optional codec overrides.
///
/// # Examples
/// ```rust
/// #[cfg(feature = "text")]
/// {
///     use captcha_rs::prelude::*;
///
///     let service = captcha_service! {
///         engine: text_engine!(Medium, dark_mode: true),
///         secret: "server-secret",
///         ttl_secs: 300,
///         consume_on_attempt: false,
///         replay_capacity: 50_000,
///     };
///
///     let issued = service.issue().unwrap();
///     let answer = issued.challenge.answer().to_owned();
///     assert!(service.verify(issued.token(), &answer).is_ok());
///     assert_eq!(service.verify(issued.token(), &answer), Err(VerifyError::Replayed));
/// }
/// ```
#[cfg(feature = "token")]
#[cfg_attr(docsrs, doc(cfg(feature = "token")))]
#[macro_export]
macro_rules! captcha_service {
    (
        engine: $engine:expr,
        secret: $secret:expr,
        codec: $codec:expr $(, $($rest:tt)*)?
    ) => {{
        let __svc = $crate::token::CaptchaService::with_codec($engine, $secret, $codec);
        $crate::__captcha_service_apply!(__svc $(, $($rest)*)?)
    }};

    (
        engine: $engine:expr,
        secret: $secret:expr $(, $($rest:tt)*)?
    ) => {{
        let __svc = $crate::token::CaptchaService::new($engine, $secret);
        $crate::__captcha_service_apply!(__svc $(, $($rest)*)?)
    }};

    ($engine:expr, $secret:expr $(,)?) => {
        $crate::token::CaptchaService::new($engine, $secret)
    };
}

#[doc(hidden)]
#[cfg(feature = "token")]
#[macro_export]
macro_rules! __captcha_service_apply {
    ($svc:expr $(,)?) => { $svc };

    ($svc:expr, ttl: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!($svc.ttl($val) $(, $($rest)*)?)
    };
    ($svc:expr, ttl_secs: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!(
            $svc.ttl(::std::time::Duration::from_secs($val)) $(, $($rest)*)?
        )
    };
    ($svc:expr, leeway: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!($svc.leeway($val) $(, $($rest)*)?)
    };
    ($svc:expr, leeway_secs: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!(
            $svc.leeway(::std::time::Duration::from_secs($val)) $(, $($rest)*)?
        )
    };
    ($svc:expr, consume_on_attempt: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!($svc.consume_on_attempt($val) $(, $($rest)*)?)
    };
    ($svc:expr, fallback_secret: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!($svc.fallback_secret($val) $(, $($rest)*)?)
    };
    ($svc:expr, fallback_secrets: [$($s:expr),* $(,)?] $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!(
            $svc.fallback_secrets([$($crate::core::SecretKey::new($s)),*]) $(, $($rest)*)?
        )
    };
    ($svc:expr, replay_capacity: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!(
            $svc.replay_store($crate::core::InMemoryReplayStore::new($val)) $(, $($rest)*)?
        )
    };
    ($svc:expr, replay_store: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!($svc.replay_store($val) $(, $($rest)*)?)
    };
    ($svc:expr, shared_replay_store: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__captcha_service_apply!($svc.shared_replay_store($val) $(, $($rest)*)?)
    };
}

/// Declaratively builds a reusable [`crate::pow::KdfPowEngine`] for next-generation KDF Proof-of-Work.
///
/// # Examples
/// ```rust
/// use captcha_rs::prelude::*;
///
/// let default_pow = pow_engine!();
/// let fast = pow_engine!(Pbkdf2Sha256, cost: 200, max_counter: 20);
/// let prob = pow_engine!(Probabilistic, prefix: "0", cost: 100);
///
/// let ch = fast.generate().unwrap();
/// let sol = ch.solve().expect("solution found");
/// assert_eq!(default_pow.algorithm(), KdfAlgorithm::Pbkdf2Sha256);
/// assert!(prob.generate().is_ok());
/// assert_eq!(sol.derived_key.len(), 64);
/// ```
#[cfg(feature = "pow")]
#[cfg_attr(docsrs, doc(cfg(feature = "pow")))]
#[macro_export]
macro_rules! pow_engine {
    () => {
        $crate::pow::KdfPowEngine::default()
    };

    (Pbkdf2Sha256 $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Pbkdf2Sha256);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Pbkdf2Sha384 $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Pbkdf2Sha384);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Pbkdf2Sha512 $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Pbkdf2Sha512);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Sha256 $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Sha256);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Sha384 $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Sha384);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Sha512 $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Sha512);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Argon2id $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Argon2id);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Scrypt $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder()
            .algorithm($crate::pow::KdfAlgorithm::Scrypt);
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};
    (Probabilistic $(, $($rest:tt)*)?) => {{
        let __b = $crate::pow::KdfPowEngine::builder().probabilistic("00");
        $crate::__pow_engine_apply!(__b $(, $($rest)*)?).build()
    }};

    ($($rest:tt)+) => {{
        let __b = $crate::pow::KdfPowEngine::builder();
        $crate::__pow_engine_apply!(__b, $($rest)+).build()
    }};
}

#[doc(hidden)]
#[cfg(feature = "pow")]
#[macro_export]
macro_rules! __pow_engine_apply {
    ($b:expr $(,)?) => { $b };

    ($b:expr, algorithm: Pbkdf2Sha256 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Pbkdf2Sha256) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: Pbkdf2Sha384 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Pbkdf2Sha384) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: Pbkdf2Sha512 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Pbkdf2Sha512) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: Sha256 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Sha256) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: Sha384 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Sha384) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: Sha512 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Sha512) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: Argon2id $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Argon2id) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: Scrypt $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.algorithm($crate::pow::KdfAlgorithm::Scrypt) $(, $($rest)*)?
        )
    };
    ($b:expr, algorithm: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.algorithm($val) $(, $($rest)*)?)
    };
    ($b:expr, cost: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.cost($val) $(, $($rest)*)?)
    };
    ($b:expr, memory_kib: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.memory_cost($val) $(, $($rest)*)?)
    };
    ($b:expr, memory_cost: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.memory_cost($val) $(, $($rest)*)?)
    };
    ($b:expr, parallelism: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.parallelism($val) $(, $($rest)*)?)
    };
    ($b:expr, key_length: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.key_length($val) $(, $($rest)*)?)
    };
    ($b:expr, key_prefix_bytes: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.key_prefix_bytes($val) $(, $($rest)*)?)
    };
    ($b:expr, max_counter: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.max_counter($val) $(, $($rest)*)?)
    };
    ($b:expr, counter_range: ($min:expr, $max:expr) $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.deterministic_range($min, $max) $(, $($rest)*)?)
    };
    ($b:expr, prefix: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.probabilistic($val) $(, $($rest)*)?)
    };
    ($b:expr, probabilistic: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.probabilistic($val) $(, $($rest)*)?)
    };
    ($b:expr, counter_mode: Uint32 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.counter_mode($crate::pow::CounterMode::Uint32) $(, $($rest)*)?
        )
    };
    ($b:expr, counter_mode: String $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.counter_mode($crate::pow::CounterMode::String) $(, $($rest)*)?
        )
    };
    ($b:expr, counter_mode: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.counter_mode($val) $(, $($rest)*)?)
    };
    ($b:expr, hmac_algorithm: Sha256 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.hmac_algorithm($crate::pow::PowAlgorithm::Sha256) $(, $($rest)*)?
        )
    };
    ($b:expr, hmac_algorithm: Sha384 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.hmac_algorithm($crate::pow::PowAlgorithm::Sha384) $(, $($rest)*)?
        )
    };
    ($b:expr, hmac_algorithm: Sha512 $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!(
            $b.hmac_algorithm($crate::pow::PowAlgorithm::Sha512) $(, $($rest)*)?
        )
    };
    ($b:expr, hmac_algorithm: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__pow_engine_apply!($b.hmac_algorithm($val) $(, $($rest)*)?)
    };
}

/// Declaratively builds a reusable [`crate::puzzle::SliderEngine`].
///
/// # Example
/// ```rust
/// use captcha_rs::prelude::*;
///
/// let engine = slider_engine! {
///     size: (300, 150),
///     piece_size: 44,
///     tolerance: 6,
///     decoys: 1,
///     dark_mode: true,
///     seed: 42,
/// };
/// let challenge = engine.generate();
/// assert_eq!(challenge.background().width(), 300);
/// ```
#[cfg(feature = "puzzle")]
#[cfg_attr(docsrs, doc(cfg(feature = "puzzle")))]
#[macro_export]
macro_rules! slider_engine {
    () => {
        $crate::puzzle::SliderEngine::default()
    };

    ($($rest:tt)+) => {{
        let __b = $crate::puzzle::SliderEngine::builder();
        $crate::__slider_engine_apply!(__b, $($rest)+).build()
    }};
}

#[doc(hidden)]
#[cfg(feature = "puzzle")]
#[macro_export]
macro_rules! __slider_engine_apply {
    ($b:expr $(,)?) => { $b };

    ($b:expr, size: ($w:expr, $h:expr) $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.size($w, $h) $(, $($rest)*)?)
    };
    ($b:expr, width: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.width($val) $(, $($rest)*)?)
    };
    ($b:expr, height: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.height($val) $(, $($rest)*)?)
    };
    ($b:expr, piece_size: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.piece_size($val) $(, $($rest)*)?)
    };
    ($b:expr, tolerance: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.tolerance($val) $(, $($rest)*)?)
    };
    ($b:expr, decoys: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.decoys($val) $(, $($rest)*)?)
    };
    ($b:expr, dark_mode: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.dark_mode($val) $(, $($rest)*)?)
    };
    ($b:expr, background: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.background($val) $(, $($rest)*)?)
    };
    ($b:expr, backgrounds: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.backgrounds($val) $(, $($rest)*)?)
    };
    ($b:expr, seed: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__slider_engine_apply!($b.seed($val) $(, $($rest)*)?)
    };
}

/// Declaratively builds a reusable [`crate::puzzle::RotateEngine`].
///
/// # Example
/// ```rust
/// use captcha_rs::prelude::*;
///
/// let engine = rotate_engine! {
///     size: 180,
///     tolerance_deg: 12,
///     dark_mode: true,
///     seed: 7,
/// };
/// let challenge = engine.generate();
/// assert_eq!(challenge.image().width(), 180);
/// ```
#[cfg(feature = "puzzle")]
#[cfg_attr(docsrs, doc(cfg(feature = "puzzle")))]
#[macro_export]
macro_rules! rotate_engine {
    () => {
        $crate::puzzle::RotateEngine::default()
    };

    ($($rest:tt)+) => {{
        let __b = $crate::puzzle::RotateEngine::builder();
        $crate::__rotate_engine_apply!(__b, $($rest)+).build()
    }};
}

#[doc(hidden)]
#[cfg(feature = "puzzle")]
#[macro_export]
macro_rules! __rotate_engine_apply {
    ($b:expr $(,)?) => { $b };

    ($b:expr, size: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__rotate_engine_apply!($b.size($val) $(, $($rest)*)?)
    };
    ($b:expr, tolerance_deg: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__rotate_engine_apply!($b.tolerance_deg($val) $(, $($rest)*)?)
    };
    ($b:expr, dark_mode: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__rotate_engine_apply!($b.dark_mode($val) $(, $($rest)*)?)
    };
    ($b:expr, image: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__rotate_engine_apply!($b.image($val) $(, $($rest)*)?)
    };
    ($b:expr, images: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__rotate_engine_apply!($b.images($val) $(, $($rest)*)?)
    };
    ($b:expr, seed: $val:expr $(, $($rest:tt)*)?) => {
        $crate::__rotate_engine_apply!($b.seed($val) $(, $($rest)*)?)
    };
}
