//! Invisible SHA-256 Proof-of-Work engine with unified [`Engine`] integration and
//! ALTCHA wire-format compatibility.
//!
//! Can be used in two modes:
//! 1. **Unified [`crate::token::CaptchaService`]**: `CaptchaService::new(PowEngine::new(50_000), secret)`
//!    issues `(PowChallenge, token)` and verifies `service.verify(token, nonce)` with replay protection.
//! 2. **ALTCHA drop-in widget**: [`PowEngine::issue_altcha`] / [`PowEngine::verify_altcha_base64`]
//!    interoperates directly with `<altcha-widget>`.

use crate::core::Engine;
use crate::core::replay::{AsyncReplayStore, ReplayStore, now_unix_secs};
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use hmac::{Hmac, Mac};
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::Duration;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

const MAX_POW_NUMBER: u64 = 10_000_000;

/// Reusable, `Clone + Send + Sync` SHA-256 Proof-of-Work CAPTCHA engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowEngine {
    max_number: u64,
}

impl Default for PowEngine {
    fn default() -> Self {
        Self::new(50_000)
    }
}

impl PowEngine {
    /// Creates a new [`PowEngine`] with search space `0..=max_number` (clamped to `10..=10_000_000`).
    pub fn new(max_number: u64) -> Self {
        Self {
            max_number: max_number.clamp(10, MAX_POW_NUMBER),
        }
    }

    /// Returns the configured upper search bound.
    #[inline]
    pub const fn max_number(&self) -> u64 {
        self.max_number
    }

    /// Generates a standalone [`PowChallenge`].
    pub fn generate(&self) -> PowChallenge {
        self.create_pair().0
    }

    fn create_pair(&self) -> (PowChallenge, PowSecret) {
        let mut salt_bytes = [0u8; 16];
        rand::rng().fill_bytes(&mut salt_bytes);
        let salt = hex_encode(&salt_bytes);

        let secret_number: u64 = rand::rng().random_range(0..=self.max_number);
        let digest = sha256_raw_challenge(&salt, secret_number);
        let challenge_hex = hex_encode(&digest);

        let challenge = PowChallenge {
            algorithm: "SHA-256".to_owned(),
            challenge: challenge_hex,
            max_number: self.max_number,
            salt: salt.clone(),
        };
        let secret = PowSecret {
            salt,
            challenge_digest: digest,
        };
        (challenge, secret)
    }

    /// Generates an ALTCHA wire-format signed [`AltchaChallenge`] directly usable by `<altcha-widget>`.
    pub fn issue_altcha(
        &self,
        secret: &SecretKey,
        ttl: Duration,
    ) -> Result<AltchaChallenge, CaptchaError> {
        let now = now_unix_secs().map_err(|_| CaptchaError::ClockError)?;
        let exp = now.saturating_add(ttl.as_secs());

        let mut salt_bytes = [0u8; 12];
        rand::rng().fill_bytes(&mut salt_bytes);
        let salt = format!("{}?expires={exp}", hex_encode(&salt_bytes));

        let secret_number: u64 = rand::rng().random_range(0..=self.max_number);
        let challenge = sha256_hex_challenge(&salt, secret_number);
        let signature = sign_altcha(secret.as_bytes(), &challenge);

        Ok(AltchaChallenge {
            algorithm: "SHA-256".to_owned(),
            challenge,
            maxnumber: self.max_number,
            salt,
            signature,
        })
    }

    /// Synchronously verifies an [`AltchaSolution`] (signature, expiry, SHA-256 proof, and optional replay store).
    pub fn verify_altcha(
        secret: &SecretKey,
        solution: &AltchaSolution,
        leeway: Duration,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let exp = validate_altcha_core(secret, solution, leeway)?;
        if let Some(store) = replay_store {
            let key = format!("altcha:{}", solution.challenge);
            if !store.consume(&key, exp) {
                return Err(VerifyError::Replayed);
            }
        }
        Ok(())
    }

    /// Synchronously verifies a Base64-encoded JSON payload produced by `<altcha-widget>`.
    pub fn verify_altcha_base64(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let solution = AltchaSolution::from_base64(encoded)?;
        Self::verify_altcha(secret, &solution, leeway, replay_store)
    }

    /// Asynchronously verifies a Base64-encoded `<altcha-widget>` payload with an [`AsyncReplayStore`].
    pub async fn verify_altcha_base64_async(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        store: &(impl AsyncReplayStore + ?Sized),
    ) -> Result<(), VerifyError> {
        let solution = AltchaSolution::from_base64(encoded)?;
        let exp = validate_altcha_core(secret, &solution, leeway)?;
        let key = format!("altcha:{}", solution.challenge);
        if !store.consume_async(&key, exp).await {
            return Err(VerifyError::Replayed);
        }
        Ok(())
    }
}

/// Public SHA-256 Proof-of-Work challenge issued by [`PowEngine`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowChallenge {
    /// Hash algorithm identifier (`"SHA-256"`).
    pub algorithm: String,
    /// Hex-encoded `SHA-256(salt + secret_number)`.
    pub challenge: String,
    /// Upper bound for client search space.
    pub max_number: u64,
    /// Random hex salt string.
    pub salt: String,
}

impl PowChallenge {
    /// Brute-force solves this challenge locally (useful in tests and native Rust clients).
    pub fn solve(&self) -> Option<u64> {
        if self.algorithm != "SHA-256" {
            return None;
        }
        let limit = self.max_number.min(MAX_POW_NUMBER);
        (0..=limit).find(|&n| sha256_hex_challenge(&self.salt, n) == self.challenge)
    }
}

/// Verification secret sealed inside a [`crate::token::CaptchaService`] token for [`PowEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowSecret {
    /// Random hex salt used to compute the challenge digest.
    pub salt: String,
    /// Raw 32-byte SHA-256 challenge digest.
    pub challenge_digest: [u8; 32],
}

impl Engine for PowEngine {
    const DOMAIN: &'static str = "pow-v1";
    type Challenge = PowChallenge;
    type Secret = PowSecret;
    type Response<'a> = u64;

    fn create(&self) -> Result<(Self::Challenge, Self::Secret), CaptchaError> {
        Ok(self.create_pair())
    }

    fn seal(&self, secret: &Self::Secret, _key: &SecretKey, _jti: &[u8; 16]) -> Vec<u8> {
        let salt_bytes = secret.salt.as_bytes();
        let mut out = Vec::with_capacity(32 + salt_bytes.len());
        out.extend_from_slice(&secret.challenge_digest);
        out.extend_from_slice(salt_bytes);
        out
    }

    fn verify_sealed(
        &self,
        sealed: &[u8],
        nonce: Self::Response<'_>,
        _key: &SecretKey,
        _jti: &[u8; 16],
    ) -> Result<(), VerifyError> {
        if sealed.len() < 33 {
            return Err(VerifyError::MalformedPayload);
        }
        let expected_digest = &sealed[0..32];
        let salt = std::str::from_utf8(&sealed[32..]).map_err(|_| VerifyError::MalformedPayload)?;
        let computed = sha256_raw_challenge(salt, nonce);
        if bool::from(computed.ct_eq(expected_digest)) {
            Ok(())
        } else {
            Err(VerifyError::WrongSolution)
        }
    }
}

/// ALTCHA wire-format signed challenge JSON payload (`<altcha-widget>` compatible).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltchaChallenge {
    /// Hash algorithm (`"SHA-256"`).
    pub algorithm: String,
    /// Hex-encoded `SHA-256(salt + secret_number)`.
    pub challenge: String,
    /// Upper search bound (`maxnumber` per ALTCHA spec).
    pub maxnumber: u64,
    /// Random hex salt carrying `?expires=<unix>`.
    pub salt: String,
    /// Hex-encoded `HMAC-SHA256(secret, challenge)`.
    pub signature: String,
}

impl AltchaChallenge {
    /// Brute-force solves this ALTCHA challenge locally (useful for tests & native clients).
    pub fn solve(&self) -> Option<AltchaSolution> {
        if self.algorithm != "SHA-256" {
            return None;
        }
        let limit = self.maxnumber.min(MAX_POW_NUMBER);
        (0..=limit)
            .find(|&n| sha256_hex_challenge(&self.salt, n) == self.challenge)
            .map(|number| AltchaSolution {
                algorithm: self.algorithm.clone(),
                challenge: self.challenge.clone(),
                number,
                salt: self.salt.clone(),
                signature: self.signature.clone(),
            })
    }
}

/// ALTCHA wire-format client solution JSON payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltchaSolution {
    /// Hash algorithm (`"SHA-256"`).
    pub algorithm: String,
    /// Challenge hex digest.
    pub challenge: String,
    /// Discovered nonce satisfying `SHA-256(salt + number) == challenge`.
    pub number: u64,
    /// Original challenge salt.
    pub salt: String,
    /// Original server HMAC signature.
    pub signature: String,
}

impl AltchaSolution {
    /// Decodes a Base64-encoded JSON payload produced by `<altcha-widget>`.
    pub fn from_base64(encoded: &str) -> Result<Self, VerifyError> {
        let bytes = BASE64_STD
            .decode(encoded.trim())
            .map_err(|_| VerifyError::InvalidToken)?;
        serde_json::from_slice(&bytes).map_err(|_| VerifyError::MalformedPayload)
    }

    /// Encodes this solution as Base64 JSON matching `<altcha-widget>`.
    pub fn to_base64(&self) -> Result<String, CaptchaError> {
        let json = serde_json::to_vec(self).map_err(|e| CaptchaError::Encoding(e.to_string()))?;
        Ok(BASE64_STD.encode(json))
    }
}

fn validate_altcha_core(
    secret: &SecretKey,
    solution: &AltchaSolution,
    leeway: Duration,
) -> Result<u64, VerifyError> {
    if solution.algorithm != "SHA-256" {
        return Err(VerifyError::MalformedPayload);
    }

    let expected_sig = sign_altcha(secret.as_bytes(), &solution.challenge);
    if !bool::from(solution.signature.as_bytes().ct_eq(expected_sig.as_bytes())) {
        return Err(VerifyError::InvalidSignature);
    }

    let exp = parse_salt_expiry(&solution.salt).ok_or(VerifyError::MalformedPayload)?;
    let now = now_unix_secs()?;
    if now > exp.saturating_add(leeway.as_secs()) {
        return Err(VerifyError::Expired);
    }

    let computed = sha256_hex_challenge(&solution.salt, solution.number);
    if !bool::from(computed.as_bytes().ct_eq(solution.challenge.as_bytes())) {
        return Err(VerifyError::WrongSolution);
    }

    Ok(exp)
}

fn sha256_raw_challenge(salt: &str, number: u64) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(salt.as_bytes());
    h.update(number.to_string().as_bytes());
    h.finalize().into()
}

fn sha256_hex_challenge(salt: &str, number: u64) -> String {
    hex_encode(&sha256_raw_challenge(salt, number))
}

fn sign_altcha(secret: &[u8], challenge: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(challenge.as_bytes());
    hex_encode(&mac.finalize().into_bytes())
}

fn parse_salt_expiry(salt: &str) -> Option<u64> {
    let query = salt.split_once('?')?.1;
    for pair in query.split('&') {
        if let Some(val) = pair.strip_prefix("expires=") {
            return val.parse::<u64>().ok();
        }
    }
    None
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
