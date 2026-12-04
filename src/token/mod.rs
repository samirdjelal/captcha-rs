//! Stateless signed token codecs and unified [`CaptchaService`] orchestrator.

/// Default pure-Rust, zero-`ring`, WASM-ready HMAC-SHA256 token codec.
pub mod hmac;
/// Optional RFC 7519 HS256 JWT token codec.
#[cfg(feature = "jwt")]
pub mod jwt;

pub use hmac::HmacTokenCodec;
#[cfg(feature = "jwt")]
pub use jwt::JwtTokenCodec;

use crate::core::Engine;
use crate::core::replay::{AsyncReplayStore, ReplayStore, now_unix_secs};
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use std::sync::Arc;
use std::time::Duration;

/// Verified claims decoded from a signed CAPTCHA token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenPayload {
    /// Expiration timestamp in Unix seconds.
    pub exp: u64,
    /// Unique 128-bit token nonce (`jti`) used for salting and replay tracking.
    pub jti: [u8; 16],
    /// Engine-specific sealed verification bytes.
    pub sealed: Vec<u8>,
}

const MAX_FALLBACK_KEYS: usize = 8;

/// Pluggable wire codec for signing and verifying stateless CAPTCHA tokens.
///
/// Built-in implementations:
/// - [`HmacTokenCodec`] (default): pure Rust, zero `ring`, WASM-ready compact HMAC-SHA256.
/// - [`JwtTokenCodec`] (`jwt` feature): standard RFC 7519 HS256 JWT.
pub trait TokenCodec: Send + Sync {
    /// Encodes and authenticates a token payload.
    fn encode(
        &self,
        key: &SecretKey,
        domain: &str,
        exp: u64,
        jti: &[u8; 16],
        sealed: &[u8],
    ) -> Result<String, CaptchaError>;

    /// Authenticates, domain-checks, expiration-checks, and decodes a token using the system clock.
    fn decode(
        &self,
        key: &SecretKey,
        expected_domain: &str,
        token: &str,
        leeway_secs: u64,
    ) -> Result<TokenPayload, VerifyError>;

    /// Timestamp-explicit variant of [`TokenCodec::decode`] for deterministic tests and
    /// `wasm32-unknown-unknown` targets where `SystemTime::now()` is unavailable.
    ///
    /// Defaults to delegating to [`TokenCodec::decode`].
    fn decode_at(
        &self,
        key: &SecretKey,
        expected_domain: &str,
        token: &str,
        leeway_secs: u64,
        now_unix: u64,
    ) -> Result<TokenPayload, VerifyError> {
        let _ = now_unix;
        self.decode(key, expected_domain, token, leeway_secs)
    }
}

/// A freshly issued challenge paired with its signed stateless verification token.
#[derive(Debug, Clone)]
pub struct IssuedChallenge<Ch> {
    /// Public challenge to deliver to the client.
    pub challenge: Ch,
    /// Signed verification token to echo back on submission.
    pub token: String,
    /// Unix timestamp (seconds) at which this token expires.
    pub expires_at: u64,
}

impl<Ch> IssuedChallenge<Ch> {
    /// Returns the signed verification token string.
    #[inline]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Consumes this wrapper and returns `(challenge, token)`.
    #[inline]
    pub fn into_parts(self) -> (Ch, String) {
        (self.challenge, self.token)
    }
}

/// Unified, thread-safe CAPTCHA issuance and verification service.
///
/// Works identically with any [`Engine`] (`TextEngine`, `PowEngine`, `SliderEngine`,
/// `RotateEngine`, or custom engines) and any [`TokenCodec`] (defaulting to pure-Rust
/// [`HmacTokenCodec`]).
///
/// Cheaply cloneable (`Clone + Send + Sync`) for sharing via Axum `State`, Actix `Data`,
/// or Rocket managed state.
pub struct CaptchaService<E, C = HmacTokenCodec> {
    engine: Arc<E>,
    secret: SecretKey,
    fallback_keys: Arc<[SecretKey]>,
    codec: Arc<C>,
    ttl: Duration,
    leeway: Duration,
    consume_on_attempt: bool,
    replay_store: Option<Arc<dyn ReplayStore>>,
}

impl<E, C> Clone for CaptchaService<E, C> {
    fn clone(&self) -> Self {
        Self {
            engine: Arc::clone(&self.engine),
            secret: self.secret.clone(),
            fallback_keys: Arc::clone(&self.fallback_keys),
            codec: Arc::clone(&self.codec),
            ttl: self.ttl,
            leeway: self.leeway,
            consume_on_attempt: self.consume_on_attempt,
            replay_store: self.replay_store.clone(),
        }
    }
}

impl<E, C> std::fmt::Debug for CaptchaService<E, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptchaService")
            .field("secret", &self.secret)
            .field("fallback_keys", &self.fallback_keys.len())
            .field("ttl", &self.ttl)
            .field("leeway", &self.leeway)
            .field("consume_on_attempt", &self.consume_on_attempt)
            .field("has_replay_store", &self.replay_store.is_some())
            .finish()
    }
}

impl<E: Engine> CaptchaService<E, HmacTokenCodec> {
    /// Creates a new [`CaptchaService`] using the pure-Rust [`HmacTokenCodec`],
    /// a 5-minute default TTL, and strict `0s` expiration leeway.
    pub fn new(engine: E, secret: impl Into<SecretKey>) -> Self {
        Self::with_codec(engine, secret, HmacTokenCodec)
    }
}

impl<E: Engine, C: TokenCodec> CaptchaService<E, C> {
    /// Creates a new [`CaptchaService`] with a custom [`TokenCodec`] (e.g., [`JwtTokenCodec`]).
    pub fn with_codec(engine: E, secret: impl Into<SecretKey>, codec: C) -> Self {
        Self {
            engine: Arc::new(engine),
            secret: secret.into(),
            fallback_keys: Arc::from([]),
            codec: Arc::new(codec),
            ttl: Duration::from_secs(300),
            leeway: Duration::ZERO,
            consume_on_attempt: false,
            replay_store: None,
        }
    }

    /// Sets the default challenge lifetime (default `300s`).
    #[must_use]
    pub fn ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    /// Sets clock-skew expiration leeway (default `Duration::ZERO`).
    #[must_use]
    pub fn leeway(mut self, leeway: Duration) -> Self {
        self.leeway = leeway;
        self
    }

    /// Registers a secondary verification key for zero-downtime secret rotation (max 8 keys).
    ///
    /// New challenges are always signed with the primary key; verification tries the primary
    /// key first and falls back to registered secondary keys on [`VerifyError::InvalidSignature`].
    #[must_use]
    pub fn fallback_secret(mut self, secret: impl Into<SecretKey>) -> Self {
        let mut keys = self.fallback_keys.to_vec();
        if keys.len() < MAX_FALLBACK_KEYS {
            keys.push(secret.into());
        }
        self.fallback_keys = Arc::from(keys);
        self
    }

    /// Registers multiple secondary verification keys for zero-downtime secret rotation (max 8 keys).
    #[must_use]
    pub fn fallback_secrets<I, K>(mut self, secrets: I) -> Self
    where
        I: IntoIterator<Item = K>,
        K: Into<SecretKey>,
    {
        let mut keys = self.fallback_keys.to_vec();
        for s in secrets {
            if keys.len() >= MAX_FALLBACK_KEYS {
                break;
            }
            keys.push(s.into());
        }
        self.fallback_keys = Arc::from(keys);
        self
    }

    /// Controls whether tokens are burned in the replay store on the **first** verification
    /// attempt (even if the submitted solution is wrong).
    ///
    /// - `false` (default): burns the token only after `verify_sealed` succeeds (lets humans
    ///   retry typos on high-entropy text CAPTCHAs).
    /// - `true` (**strongly recommended** for low-entropy engines such as `SliderEngine`,
    ///   `RotateEngine`, and `ChallengeMode::Math`): burns `jti` immediately after verifying
    ///   signature, domain, and expiry so bots cannot brute-force multiple guesses against a
    ///   single token.
    #[must_use]
    pub fn consume_on_attempt(mut self, enabled: bool) -> Self {
        self.consume_on_attempt = enabled;
        self
    }

    /// Attaches a synchronous [`ReplayStore`] (such as [`crate::InMemoryReplayStore`]) to block replays.
    #[must_use]
    pub fn replay_store(mut self, store: impl ReplayStore + 'static) -> Self {
        self.replay_store = Some(Arc::new(store));
        self
    }

    /// Attaches an already-shared [`ReplayStore`].
    #[must_use]
    pub fn shared_replay_store(mut self, store: Arc<dyn ReplayStore>) -> Self {
        self.replay_store = Some(store);
        self
    }

    /// Returns a reference to the underlying [`Engine`].
    #[inline]
    pub fn engine(&self) -> &E {
        &self.engine
    }

    /// Issues a new challenge and signed token using the configured default TTL.
    pub fn issue(&self) -> Result<IssuedChallenge<E::Challenge>, CaptchaError> {
        self.issue_with_ttl(self.ttl)
    }

    /// Issues a new challenge and signed token with an explicit TTL override.
    pub fn issue_with_ttl(
        &self,
        ttl: Duration,
    ) -> Result<IssuedChallenge<E::Challenge>, CaptchaError> {
        let now = now_unix_secs().map_err(|_| CaptchaError::ClockError)?;
        self.issue_at(now, ttl)
    }

    /// Issues a new challenge and signed token using an explicit Unix timestamp (`now_unix`).
    ///
    /// Never touches `SystemTime::now()`, making it safe on `wasm32-unknown-unknown` targets
    /// and deterministic in unit tests.
    pub fn issue_at(
        &self,
        now_unix: u64,
        ttl: Duration,
    ) -> Result<IssuedChallenge<E::Challenge>, CaptchaError> {
        let (challenge, secret_payload) = self.engine.create()?;
        let exp = now_unix.saturating_add(ttl.as_secs());

        let mut jti = [0u8; 16];
        rand::rng().fill_bytes(&mut jti);

        let sealed = self.engine.seal(&secret_payload, &self.secret, &jti);
        let token = self
            .codec
            .encode(&self.secret, E::DOMAIN, exp, &jti, &sealed)?;

        Ok(IssuedChallenge {
            challenge,
            token,
            expires_at: exp,
        })
    }

    /// Decodes `token` using the primary key or any registered fallback key.
    fn decode_with_keyring(
        &self,
        token: &str,
        now_unix: u64,
    ) -> Result<(TokenPayload, &SecretKey), VerifyError> {
        let leeway_secs = self.leeway.as_secs();
        match self
            .codec
            .decode_at(&self.secret, E::DOMAIN, token, leeway_secs, now_unix)
        {
            Ok(payload) => Ok((payload, &self.secret)),
            Err(VerifyError::InvalidSignature) if !self.fallback_keys.is_empty() => {
                for key in self.fallback_keys.iter() {
                    match self
                        .codec
                        .decode_at(key, E::DOMAIN, token, leeway_secs, now_unix)
                    {
                        Ok(payload) => return Ok((payload, key)),
                        Err(VerifyError::InvalidSignature) => continue,
                        Err(other) => return Err(other),
                    }
                }
                Err(VerifyError::InvalidSignature)
            }
            Err(other) => Err(other),
        }
    }

    /// Synchronously verifies `response` against `token`.
    ///
    /// Checks cryptographic signature, engine domain, expiration, answer/tolerance,
    /// and (when configured) burns the token's `jti` in the attached [`ReplayStore`].
    pub fn verify(&self, token: &str, response: E::Response<'_>) -> Result<(), VerifyError> {
        let now = now_unix_secs()?;
        self.verify_at(token, response, now)
    }

    /// Synchronously verifies `response` against `token` using an explicit Unix timestamp
    /// (`now_unix`).
    ///
    /// Never touches `SystemTime::now()`, making it safe on `wasm32-unknown-unknown` targets
    /// and deterministic in unit tests.
    pub fn verify_at(
        &self,
        token: &str,
        response: E::Response<'_>,
        now_unix: u64,
    ) -> Result<(), VerifyError> {
        let (payload, matched_key) = self.decode_with_keyring(token, now_unix)?;

        let effective_exp = payload.exp.saturating_add(self.leeway.as_secs());

        if self.consume_on_attempt
            && let Some(store) = &self.replay_store
        {
            consume_sync::<E>(store.as_ref(), &payload.jti, effective_exp, now_unix)?;
        }

        self.engine
            .verify_sealed(&payload.sealed, response, matched_key, &payload.jti)?;

        if !self.consume_on_attempt
            && let Some(store) = &self.replay_store
        {
            consume_sync::<E>(store.as_ref(), &payload.jti, effective_exp, now_unix)?;
        }

        Ok(())
    }

    /// Asynchronously verifies `response` against `token` using a distributed [`AsyncReplayStore`]
    /// (e.g., Redis or PostgreSQL).
    pub async fn verify_async(
        &self,
        token: &str,
        response: E::Response<'_>,
        store: &(impl AsyncReplayStore + ?Sized),
    ) -> Result<(), VerifyError> {
        let now = now_unix_secs()?;
        self.verify_at_async(token, response, now, store).await
    }

    /// Asynchronously verifies `response` against `token` using an explicit Unix timestamp
    /// (`now_unix`) and a distributed [`AsyncReplayStore`].
    pub async fn verify_at_async(
        &self,
        token: &str,
        response: E::Response<'_>,
        now_unix: u64,
        store: &(impl AsyncReplayStore + ?Sized),
    ) -> Result<(), VerifyError> {
        let (payload, matched_key) = self.decode_with_keyring(token, now_unix)?;
        let effective_exp = payload.exp.saturating_add(self.leeway.as_secs());

        if self.consume_on_attempt {
            consume_async::<E>(store, &payload.jti, effective_exp, now_unix).await?;
        }

        self.engine
            .verify_sealed(&payload.sealed, response, matched_key, &payload.jti)?;

        if !self.consume_on_attempt {
            consume_async::<E>(store, &payload.jti, effective_exp, now_unix).await?;
        }

        Ok(())
    }
}

fn format_jti_key(domain: &str, jti: &[u8; 16]) -> String {
    format!("{domain}:{}", URL_SAFE_NO_PAD.encode(jti))
}

fn consume_sync<E: Engine>(
    store: &dyn ReplayStore,
    jti: &[u8; 16],
    effective_exp: u64,
    now_unix: u64,
) -> Result<(), VerifyError> {
    let jti_key = format_jti_key(E::DOMAIN, jti);
    match store.try_consume_at(&jti_key, effective_exp, now_unix) {
        Ok(true) => Ok(()),
        Ok(false) => Err(VerifyError::Replayed),
        Err(msg) => Err(VerifyError::ReplayStoreError(msg)),
    }
}

async fn consume_async<E: Engine>(
    store: &(impl AsyncReplayStore + ?Sized),
    jti: &[u8; 16],
    effective_exp: u64,
    now_unix: u64,
) -> Result<(), VerifyError> {
    let jti_key = format_jti_key(E::DOMAIN, jti);
    match store
        .try_consume_at_async(&jti_key, effective_exp, now_unix)
        .await
    {
        Ok(true) => Ok(()),
        Ok(false) => Err(VerifyError::Replayed),
        Err(msg) => Err(VerifyError::ReplayStoreError(msg)),
    }
}
