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

    /// Authenticates, domain-checks, expiration-checks, and decodes a token.
    fn decode(
        &self,
        key: &SecretKey,
        expected_domain: &str,
        token: &str,
        leeway_secs: u64,
    ) -> Result<TokenPayload, VerifyError>;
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
    codec: Arc<C>,
    ttl: Duration,
    leeway: Duration,
    replay_store: Option<Arc<dyn ReplayStore>>,
}

impl<E, C> Clone for CaptchaService<E, C> {
    fn clone(&self) -> Self {
        Self {
            engine: Arc::clone(&self.engine),
            secret: self.secret.clone(),
            codec: Arc::clone(&self.codec),
            ttl: self.ttl,
            leeway: self.leeway,
            replay_store: self.replay_store.clone(),
        }
    }
}

impl<E, C> std::fmt::Debug for CaptchaService<E, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptchaService")
            .field("secret", &self.secret)
            .field("ttl", &self.ttl)
            .field("leeway", &self.leeway)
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
            codec: Arc::new(codec),
            ttl: Duration::from_secs(300),
            leeway: Duration::ZERO,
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
        let (challenge, secret_payload) = self.engine.create()?;
        let now = now_unix_secs().map_err(|_| CaptchaError::ClockError)?;
        let exp = now.saturating_add(ttl.as_secs());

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

    /// Synchronously verifies `response` against `token`.
    ///
    /// Checks cryptographic signature, engine domain, expiration, answer/tolerance,
    /// and (when configured) burns the token's `jti` in the attached [`ReplayStore`].
    pub fn verify(&self, token: &str, response: E::Response<'_>) -> Result<(), VerifyError> {
        let payload = self
            .codec
            .decode(&self.secret, E::DOMAIN, token, self.leeway.as_secs())?;

        self.engine
            .verify_sealed(&payload.sealed, response, &self.secret, &payload.jti)?;

        if let Some(store) = &self.replay_store {
            let jti_key = format!("{}:{}", E::DOMAIN, URL_SAFE_NO_PAD.encode(payload.jti));
            if !store.consume(&jti_key, payload.exp) {
                return Err(VerifyError::Replayed);
            }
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
        let payload = self
            .codec
            .decode(&self.secret, E::DOMAIN, token, self.leeway.as_secs())?;

        self.engine
            .verify_sealed(&payload.sealed, response, &self.secret, &payload.jti)?;

        let jti_key = format!("{}:{}", E::DOMAIN, URL_SAFE_NO_PAD.encode(payload.jti));
        if !store.consume_async(&jti_key, payload.exp).await {
            return Err(VerifyError::Replayed);
        }

        Ok(())
    }
}
