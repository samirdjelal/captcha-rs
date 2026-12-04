//! Invisible Proof-of-Work engine with unified [`Engine`] integration, KDF Proof-of-Work v2
//! ([`KdfPowEngine`]), and legacy SHA Proof-of-Work ([`PowEngine`]).
//!
//! Can be used in two modes:
//! 1. **Unified [`crate::token::CaptchaService`]**: `CaptchaService::new(KdfPowEngine::default(), secret)`
//!    issues `(KdfChallenge, token)` and verifies `service.verify(token, &solution)` with replay protection.
//! 2. **Self-signed wire format**: [`KdfPowEngine::issue_signed`] / [`KdfPowEngine::verify_base64`]
//!    (and [`PowEngine::issue_altcha`] / [`PowEngine::verify_altcha_base64`] for legacy v1 widgets).

pub mod kdf;
pub mod v2;

pub use kdf::{CounterMode, KdfAlgorithm};
pub use v2::{
    EffortMode, KdfChallenge, KdfParameters, KdfPayload, KdfPowBuilder, KdfPowEngine, KdfPowSecret,
    KdfSolution,
};

use crate::core::Engine;
use crate::core::replay::{AsyncReplayStore, ReplayStore, now_unix_secs};
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use hmac::{Hmac, Mac};
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::time::Duration;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;
type HmacSha384 = Hmac<Sha384>;
type HmacSha512 = Hmac<Sha512>;

const MAX_POW_NUMBER: u64 = 10_000_000;

/// Hash algorithm used by [`PowEngine`] and ALTCHA challenges.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PowAlgorithm {
    /// SHA-256 (default; fastest and universally supported by `<altcha-widget>`).
    #[default]
    #[serde(rename = "SHA-256")]
    Sha256,
    /// SHA-384.
    #[serde(rename = "SHA-384")]
    Sha384,
    /// SHA-512.
    #[serde(rename = "SHA-512")]
    Sha512,
}

impl PowAlgorithm {
    /// Returns the canonical ALTCHA algorithm identifier string (`"SHA-256"`, `"SHA-384"`, `"SHA-512"`).
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sha256 => "SHA-256",
            Self::Sha384 => "SHA-384",
            Self::Sha512 => "SHA-512",
        }
    }

    /// Parses a canonical ALTCHA algorithm identifier string.
    pub fn parse_str(s: &str) -> Option<Self> {
        match s {
            "SHA-256" => Some(Self::Sha256),
            "SHA-384" => Some(Self::Sha384),
            "SHA-512" => Some(Self::Sha512),
            _ => None,
        }
    }

    #[inline]
    const fn tag(self) -> u8 {
        match self {
            Self::Sha256 => 1,
            Self::Sha384 => 2,
            Self::Sha512 => 3,
        }
    }

    #[inline]
    const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(Self::Sha256),
            2 => Some(Self::Sha384),
            3 => Some(Self::Sha512),
            _ => None,
        }
    }

    #[inline]
    const fn digest_len(self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }
}

/// Reusable, `Clone + Send + Sync` Proof-of-Work CAPTCHA engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowEngine {
    max_number: u64,
    algorithm: PowAlgorithm,
}

impl Default for PowEngine {
    fn default() -> Self {
        Self::new(50_000)
    }
}

impl PowEngine {
    /// Creates a new [`PowEngine`] with SHA-256 and search space `0..=max_number`
    /// (clamped to `10..=10_000_000`).
    pub fn new(max_number: u64) -> Self {
        Self {
            max_number: max_number.clamp(10, MAX_POW_NUMBER),
            algorithm: PowAlgorithm::Sha256,
        }
    }

    /// Configures the hash algorithm (`SHA-256`, `SHA-384`, or `SHA-512`).
    #[must_use]
    pub const fn with_algorithm(mut self, algorithm: PowAlgorithm) -> Self {
        self.algorithm = algorithm;
        self
    }

    /// Returns the configured upper search bound.
    #[inline]
    pub const fn max_number(&self) -> u64 {
        self.max_number
    }

    /// Returns the configured hash algorithm.
    #[inline]
    pub const fn algorithm(&self) -> PowAlgorithm {
        self.algorithm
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
        let digest = hash_challenge_raw(self.algorithm, &salt, secret_number);
        let challenge_hex = hex_encode(&digest);

        let challenge = PowChallenge {
            algorithm: self.algorithm.as_str().to_owned(),
            challenge: challenge_hex,
            max_number: self.max_number,
            salt: salt.clone(),
        };
        let secret = PowSecret {
            algorithm: self.algorithm,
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
        self.issue_altcha_at(secret, now, ttl)
    }

    /// Generates an ALTCHA wire-format signed [`AltchaChallenge`] using an explicit Unix timestamp
    /// (`now_unix`), avoiding `SystemTime::now()` for `wasm32-unknown-unknown` and deterministic tests.
    pub fn issue_altcha_at(
        &self,
        secret: &SecretKey,
        now_unix: u64,
        ttl: Duration,
    ) -> Result<AltchaChallenge, CaptchaError> {
        let exp = now_unix.saturating_add(ttl.as_secs());

        let mut salt_bytes = [0u8; 12];
        rand::rng().fill_bytes(&mut salt_bytes);
        let salt = format!("{}?expires={exp}", hex_encode(&salt_bytes));

        let secret_number: u64 = rand::rng().random_range(0..=self.max_number);
        let digest = hash_challenge_raw(self.algorithm, &salt, secret_number);
        let challenge = hex_encode(&digest);
        let signature = sign_altcha(self.algorithm, secret.as_bytes(), &challenge);

        Ok(AltchaChallenge {
            algorithm: self.algorithm.as_str().to_owned(),
            challenge,
            maxnumber: self.max_number,
            salt,
            signature,
        })
    }

    /// Synchronously verifies an [`AltchaSolution`] (signature, expiry, PoW proof, and optional replay store).
    pub fn verify_altcha(
        secret: &SecretKey,
        solution: &AltchaSolution,
        leeway: Duration,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let now = now_unix_secs()?;
        Self::verify_altcha_at(secret, solution, leeway, now, replay_store)
    }

    /// Synchronously verifies an [`AltchaSolution`] using an explicit Unix timestamp (`now_unix`).
    pub fn verify_altcha_at(
        secret: &SecretKey,
        solution: &AltchaSolution,
        leeway: Duration,
        now_unix: u64,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let exp = validate_altcha_core(secret, solution, leeway, now_unix)?;
        if let Some(store) = replay_store {
            let key = format!("altcha:{}", solution.challenge);
            let effective_exp = exp.saturating_add(leeway.as_secs());
            match store.try_consume_at(&key, effective_exp, now_unix) {
                Ok(true) => {}
                Ok(false) => return Err(VerifyError::Replayed),
                Err(msg) => return Err(VerifyError::ReplayStoreError(msg)),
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
        let now = now_unix_secs()?;
        Self::verify_altcha_base64_at(secret, encoded, leeway, now, replay_store)
    }

    /// Synchronously verifies a Base64-encoded `<altcha-widget>` payload at an explicit Unix timestamp.
    pub fn verify_altcha_base64_at(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        now_unix: u64,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let solution = AltchaSolution::from_base64(encoded)?;
        Self::verify_altcha_at(secret, &solution, leeway, now_unix, replay_store)
    }

    /// Asynchronously verifies a Base64-encoded `<altcha-widget>` payload with an [`AsyncReplayStore`].
    pub async fn verify_altcha_base64_async(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        store: &(impl AsyncReplayStore + ?Sized),
    ) -> Result<(), VerifyError> {
        let now = now_unix_secs()?;
        Self::verify_altcha_base64_at_async(secret, encoded, leeway, now, store).await
    }

    /// Asynchronously verifies a Base64-encoded `<altcha-widget>` payload at an explicit Unix timestamp.
    pub async fn verify_altcha_base64_at_async(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        now_unix: u64,
        store: &(impl AsyncReplayStore + ?Sized),
    ) -> Result<(), VerifyError> {
        let solution = AltchaSolution::from_base64(encoded)?;
        let exp = validate_altcha_core(secret, &solution, leeway, now_unix)?;
        let key = format!("altcha:{}", solution.challenge);
        let effective_exp = exp.saturating_add(leeway.as_secs());
        match store
            .try_consume_at_async(&key, effective_exp, now_unix)
            .await
        {
            Ok(true) => Ok(()),
            Ok(false) => Err(VerifyError::Replayed),
            Err(msg) => Err(VerifyError::ReplayStoreError(msg)),
        }
    }

    /// Verifies an ALTCHA form-fields integrity hash by joining `fields` with `"\n"`,
    /// hashing with `algorithm`, and comparing against `expected_hash_hex` in constant time.
    pub fn verify_fields_hash(
        fields: &[&str],
        expected_hash_hex: &str,
        algorithm: PowAlgorithm,
    ) -> Result<(), VerifyError> {
        let joined = fields.join("\n");
        let digest = hash_bytes(algorithm, joined.as_bytes());
        let computed = hex_encode(&digest);
        let expected_lower = expected_hash_hex.trim().to_ascii_lowercase();
        if bool::from(computed.as_bytes().ct_eq(expected_lower.as_bytes())) {
            Ok(())
        } else {
            Err(VerifyError::WrongSolution)
        }
    }
}

/// Public Proof-of-Work challenge issued by [`PowEngine`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PowChallenge {
    /// Hash algorithm identifier (`"SHA-256"`, `"SHA-384"`, or `"SHA-512"`).
    pub algorithm: String,
    /// Hex-encoded `HASH(salt + secret_number)`.
    pub challenge: String,
    /// Upper bound for client search space.
    pub max_number: u64,
    /// Random hex salt string.
    pub salt: String,
}

impl PowChallenge {
    /// Brute-force solves this challenge locally with zero per-iteration heap allocations
    /// (useful in tests and native Rust clients).
    pub fn solve(&self) -> Option<u64> {
        let alg = PowAlgorithm::parse_str(&self.algorithm)?;
        let target = hex_decode(&self.challenge)?;
        if target.len() != alg.digest_len() {
            return None;
        }
        let limit = self.max_number.min(MAX_POW_NUMBER);
        (0..=limit)
            .find(|&n| hash_challenge_buf(alg, &self.salt, n).as_slice() == target.as_slice())
    }
}

/// Verification secret sealed inside a [`crate::token::CaptchaService`] token for [`PowEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowSecret {
    /// Hash algorithm used to generate `challenge_digest`.
    pub algorithm: PowAlgorithm,
    /// Random hex salt used to compute the challenge digest.
    pub salt: String,
    /// Raw challenge digest bytes (32 bytes for SHA-256, 48 for SHA-384, 64 for SHA-512).
    pub challenge_digest: Vec<u8>,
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
        let mut out = Vec::with_capacity(1 + secret.challenge_digest.len() + salt_bytes.len());
        out.push(secret.algorithm.tag());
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
        let (&tag, rest) = sealed.split_first().ok_or(VerifyError::MalformedPayload)?;
        let alg = PowAlgorithm::from_tag(tag).ok_or(VerifyError::MalformedPayload)?;
        let dlen = alg.digest_len();
        if rest.len() <= dlen {
            return Err(VerifyError::MalformedPayload);
        }
        let expected_digest = &rest[..dlen];
        let salt = std::str::from_utf8(&rest[dlen..]).map_err(|_| VerifyError::MalformedPayload)?;
        let computed = hash_challenge_raw(alg, salt, nonce);
        if bool::from(computed.as_slice().ct_eq(expected_digest)) {
            Ok(())
        } else {
            Err(VerifyError::WrongSolution)
        }
    }
}

/// ALTCHA wire-format signed challenge JSON payload (`<altcha-widget>` compatible).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AltchaChallenge {
    /// Hash algorithm (`"SHA-256"`, `"SHA-384"`, or `"SHA-512"`).
    pub algorithm: String,
    /// Hex-encoded `HASH(salt + secret_number)`.
    pub challenge: String,
    /// Upper search bound (`maxnumber` per ALTCHA spec).
    pub maxnumber: u64,
    /// Random hex salt carrying `?expires=<unix>`.
    pub salt: String,
    /// Hex-encoded `HMAC(secret, challenge)`.
    pub signature: String,
}

impl AltchaChallenge {
    /// Brute-force solves this ALTCHA challenge locally with zero per-iteration heap allocations
    /// (useful for tests & native clients).
    pub fn solve(&self) -> Option<AltchaSolution> {
        let alg = PowAlgorithm::parse_str(&self.algorithm)?;
        let target = hex_decode(&self.challenge)?;
        if target.len() != alg.digest_len() {
            return None;
        }
        let limit = self.maxnumber.min(MAX_POW_NUMBER);
        (0..=limit)
            .find(|&n| hash_challenge_buf(alg, &self.salt, n).as_slice() == target.as_slice())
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
    /// Hash algorithm (`"SHA-256"`, `"SHA-384"`, or `"SHA-512"`).
    pub algorithm: String,
    /// Challenge hex digest.
    pub challenge: String,
    /// Discovered nonce satisfying `HASH(salt + number) == challenge`.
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
    now_unix: u64,
) -> Result<u64, VerifyError> {
    let alg = PowAlgorithm::parse_str(&solution.algorithm).ok_or(VerifyError::MalformedPayload)?;

    let expected_sig = sign_altcha(alg, secret.as_bytes(), &solution.challenge);
    if !bool::from(solution.signature.as_bytes().ct_eq(expected_sig.as_bytes())) {
        return Err(VerifyError::InvalidSignature);
    }

    let exp = parse_salt_expiry(&solution.salt).ok_or(VerifyError::MalformedPayload)?;
    if now_unix > exp.saturating_add(leeway.as_secs()) {
        return Err(VerifyError::Expired);
    }

    let computed = hex_encode(&hash_challenge_raw(alg, &solution.salt, solution.number));
    if !bool::from(computed.as_bytes().ct_eq(solution.challenge.as_bytes())) {
        return Err(VerifyError::WrongSolution);
    }

    Ok(exp)
}

/// Formats `n` as ASCII decimal into a stack buffer with zero heap allocations.
#[inline]
fn format_u64_stack(mut n: u64, buf: &mut [u8; 20]) -> &[u8] {
    if n == 0 {
        buf[19] = b'0';
        return &buf[19..];
    }
    let mut i = 20;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    &buf[i..]
}

/// Stack-allocated hash digest buffer (zero heap allocations inside PoW loops).
struct DigestBuf {
    bytes: [u8; 64],
    len: usize,
}

impl DigestBuf {
    #[inline]
    fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.len]
    }

    #[inline]
    fn to_vec(&self) -> Vec<u8> {
        self.as_slice().to_vec()
    }
}

fn hash_challenge_buf(alg: PowAlgorithm, salt: &str, number: u64) -> DigestBuf {
    let mut num_buf = [0u8; 20];
    let num_bytes = format_u64_stack(number, &mut num_buf);
    let mut bytes = [0u8; 64];
    let len = match alg {
        PowAlgorithm::Sha256 => {
            let mut h = Sha256::new();
            h.update(salt.as_bytes());
            h.update(num_bytes);
            let d = h.finalize();
            bytes[..32].copy_from_slice(&d);
            32
        }
        PowAlgorithm::Sha384 => {
            let mut h = Sha384::new();
            h.update(salt.as_bytes());
            h.update(num_bytes);
            let d = h.finalize();
            bytes[..48].copy_from_slice(&d);
            48
        }
        PowAlgorithm::Sha512 => {
            let mut h = Sha512::new();
            h.update(salt.as_bytes());
            h.update(num_bytes);
            let d = h.finalize();
            bytes[..64].copy_from_slice(&d);
            64
        }
    };
    DigestBuf { bytes, len }
}

fn hash_challenge_raw(alg: PowAlgorithm, salt: &str, number: u64) -> Vec<u8> {
    hash_challenge_buf(alg, salt, number).to_vec()
}

fn hash_bytes(alg: PowAlgorithm, data: &[u8]) -> Vec<u8> {
    match alg {
        PowAlgorithm::Sha256 => Sha256::digest(data).to_vec(),
        PowAlgorithm::Sha384 => Sha384::digest(data).to_vec(),
        PowAlgorithm::Sha512 => Sha512::digest(data).to_vec(),
    }
}

fn sign_altcha(alg: PowAlgorithm, secret: &[u8], challenge: &str) -> String {
    match alg {
        PowAlgorithm::Sha256 => {
            let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
            mac.update(challenge.as_bytes());
            hex_encode(&mac.finalize().into_bytes())
        }
        PowAlgorithm::Sha384 => {
            let mut mac = HmacSha384::new_from_slice(secret).expect("HMAC accepts any key length");
            mac.update(challenge.as_bytes());
            hex_encode(&mac.finalize().into_bytes())
        }
        PowAlgorithm::Sha512 => {
            let mut mac = HmacSha512::new_from_slice(secret).expect("HMAC accepts any key length");
            mac.update(challenge.as_bytes());
            hex_encode(&mac.finalize().into_bytes())
        }
    }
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

pub(crate) fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub(crate) fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    let (pairs, rem) = hex.as_bytes().as_chunks::<2>();
    if !rem.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(pairs.len());
    for &[hi_b, lo_b] in pairs {
        let hi = hex_nibble(hi_b)?;
        let lo = hex_nibble(lo_b)?;
        out.push((hi << 4) | lo);
    }
    Some(out)
}

#[inline]
pub(crate) fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
