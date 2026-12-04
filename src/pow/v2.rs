//! Next-generation Key-Derivation-Function (KDF) Proof-of-Work v2 engine.
//!
//! Supports both:
//! 1. **Deterministic mode (default)**: server samples a counter once at challenge creation,
//!    derives a prefix + keyed HMAC (`keySignature`), and verifies client submissions in
//!    constant time with **0 KDF calls on the server**.
//! 2. **Probabilistic mode**: server issues challenges in **0 KDF calls** and client brute-forces
//!    until the derived key begins with `keyPrefix`; server verifies in 1 KDF call.
//!
//! Integrates seamlessly into [`crate::token::CaptchaService`] (`DOMAIN = "pow-v2"`) via [`Engine`] AND
//! supports standalone self-signed wire-format payloads ([`KdfChallenge`] / [`KdfPayload`]).

use crate::core::Engine;
use crate::core::replay::{AsyncReplayStore, ReplayStore, now_unix_secs};
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
#[cfg(feature = "pow-argon2")]
use crate::pow::kdf::{
    ARGON2_MAX_COST, ARGON2_MAX_MEMORY_KIB, ARGON2_MAX_PARALLELISM, ARGON2_MIN_COST,
    ARGON2_MIN_MEMORY_KIB, ARGON2_MIN_PARALLELISM,
};
use crate::pow::kdf::{
    CounterMode, KdfAlgorithm, MAX_DETERMINISTIC_COUNTER, MAX_KEY_LENGTH, MIN_KEY_LENGTH,
    PBKDF2_MAX_COST, SHA_MAX_COST, derive_key, validate_kdf_params, write_password_buf,
};
#[cfg(feature = "pow-scrypt")]
use crate::pow::kdf::{
    SCRYPT_MAX_COST, SCRYPT_MAX_P, SCRYPT_MAX_R, SCRYPT_MIN_COST, SCRYPT_MIN_P, SCRYPT_MIN_R,
};
use crate::pow::{PowAlgorithm, hex_decode, hex_encode, hex_nibble};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use hmac::{Hmac, Mac};
use rand::{Rng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha384, Sha512};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Duration;
use subtle::ConstantTimeEq;

const KEY_SIG_SUBKEY_DOMAIN: &[u8] = b"captcha-rs:pow-v2:key-sig:v1\0";
const POW2_SEAL_DOMAIN: &[u8] = b"captcha-rs:engine:pow-v2-seal:v1\0";
const DEFAULT_SOLVE_MAX_COUNTER: u32 = MAX_DETERMINISTIC_COUNTER;
const MAX_HEX_FIELD_LEN: usize = 256;

type HmacSha256 = Hmac<Sha256>;
type HmacSha384 = Hmac<Sha384>;
type HmacSha512 = Hmac<Sha512>;

/// Proof-of-Work challenge search strategy for [`KdfPowEngine`].
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffortMode {
    /// Server picks a random counter in `min_counter..=max_counter`, derives `key_prefix_bytes`
    /// once during issuance, and verifies submissions via constant-time HMAC (0-KDF verify).
    Deterministic {
        /// Inclusive lower bound for the sampled secret counter.
        min_counter: u32,
        /// Inclusive upper bound for the sampled secret counter.
        max_counter: u32,
        /// Byte length of the derived-key prefix embedded in challenge parameters.
        key_prefix_bytes: usize,
    },
    /// Server embeds a target hex prefix (`key_prefix`) in 0 KDF calls; client brute-forces
    /// counters until the derived key starts with that prefix (1-KDF verify on server).
    Probabilistic {
        /// Lowercase hex prefix that the derived key must start with.
        key_prefix: String,
    },
}

impl Default for EffortMode {
    fn default() -> Self {
        Self::Deterministic {
            min_counter: 1,
            max_counter: 500,
            key_prefix_bytes: 16,
        }
    }
}

/// Wire-format parameters describing a KDF Proof-of-Work v2 challenge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfParameters {
    /// Canonical KDF identifier (e.g., `"PBKDF2/SHA-256"`, `"SHA-256"`, `"ARGON2ID"`, `"SCRYPT"`).
    pub algorithm: String,
    /// Hex-encoded random 16-byte nonce combined with the solver's counter.
    pub nonce: String,
    /// Hex-encoded random 16-byte KDF salt.
    pub salt: String,
    /// Algorithm-specific work factor (iterations for PBKDF2/SHA, time cost for Argon2id, `N` for Scrypt).
    pub cost: u32,
    /// Derived output key length in bytes (`16..=64`, default `32`).
    pub key_length: usize,
    /// Lowercase hex prefix that the derived key must start with.
    pub key_prefix: String,
    /// Optional hex HMAC over raw derived key bytes enabling 0-KDF deterministic verification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_signature: Option<String>,
    /// Optional memory cost (`KiB` for Argon2id, block size `r` for Scrypt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_cost: Option<u32>,
    /// Optional parallelism lane count (Argon2id / Scrypt).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallelism: Option<u32>,
    /// Optional Unix expiration timestamp in seconds (`0` means no expiration).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
    /// Optional arbitrary sorted metadata bound into the challenge signature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<BTreeMap<String, serde_json::Value>>,
}

/// Wire-format KDF Proof-of-Work v2 challenge delivered to clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfChallenge {
    /// Challenge KDF parameters covered by `signature` when signed.
    pub parameters: KdfParameters,
    /// Optional hex HMAC signature over canonical sorted-key JSON of [`Self::parameters`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

impl KdfChallenge {
    /// Brute-force solves this challenge locally using default options
    /// (`start = 0`, `step = 1`, `max_counter = 1_000_000`, [`CounterMode::Uint32`]).
    ///
    /// Useful for tests and native Rust clients.
    pub fn solve(&self) -> Option<KdfSolution> {
        self.solve_with_limit(DEFAULT_SOLVE_MAX_COUNTER)
    }

    /// Brute-force solves this challenge locally up to `max_counter` (clamped to `1_000_000`)
    /// using [`CounterMode::Uint32`].
    pub fn solve_with_limit(&self, max_counter: u32) -> Option<KdfSolution> {
        self.solve_with_options(0, 1, max_counter, CounterMode::Uint32)
    }

    /// Brute-force solves this challenge locally with explicit start, step, safety cap, and counter encoding.
    pub fn solve_with_options(
        &self,
        start: u32,
        step: u32,
        max_counter: u32,
        counter_mode: CounterMode,
    ) -> Option<KdfSolution> {
        if step == 0 || !is_valid_hex_prefix(&self.parameters.key_prefix) {
            return None;
        }
        let alg = KdfAlgorithm::parse_str(&self.parameters.algorithm)?;
        if self.parameters.nonce.len() > MAX_HEX_FIELD_LEN
            || self.parameters.salt.len() > MAX_HEX_FIELD_LEN
        {
            return None;
        }
        let nonce_bytes = hex_decode(&self.parameters.nonce)?;
        let salt_bytes = hex_decode(&self.parameters.salt)?;
        if nonce_bytes.is_empty()
            || salt_bytes.is_empty()
            || self.parameters.key_prefix.len() > self.parameters.key_length.saturating_mul(2)
        {
            return None;
        }
        validate_kdf_params(
            alg,
            self.parameters.cost,
            self.parameters.memory_cost,
            self.parameters.parallelism,
            self.parameters.key_length,
        )
        .ok()?;

        let limit = max_counter.min(MAX_DETERMINISTIC_COUNTER);
        if start > limit {
            return None;
        }

        let mut password_buf = Vec::with_capacity(nonce_bytes.len() + 12);
        let mut counter = start;
        loop {
            write_password_buf(&nonce_bytes, counter, counter_mode, &mut password_buf);
            let derived = derive_key(
                alg,
                &salt_bytes,
                &password_buf,
                self.parameters.cost,
                self.parameters.memory_cost,
                self.parameters.parallelism,
                self.parameters.key_length,
            )
            .ok()?;

            if hex_starts_with(&derived, &self.parameters.key_prefix) {
                return Some(KdfSolution {
                    counter,
                    derived_key: hex_encode(&derived),
                    time: None,
                });
            }

            match counter.checked_add(step) {
                Some(next) if next <= limit => counter = next,
                _ => return None,
            }
        }
    }

    /// Combines this challenge and a discovered [`KdfSolution`] into a serializable [`KdfPayload`].
    #[inline]
    pub fn into_payload(self, solution: KdfSolution) -> KdfPayload {
        KdfPayload {
            challenge: self,
            solution,
        }
    }
}

/// Wire-format client solution submitted for a [`KdfChallenge`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfSolution {
    /// Counter value whose derived key matched `parameters.key_prefix`.
    pub counter: u32,
    /// Hex-encoded derived key bytes.
    pub derived_key: String,
    /// Optional client-reported solve duration in milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<f64>,
}

/// Combined wire-format challenge + solution payload submitted by clients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfPayload {
    /// Original signed challenge.
    pub challenge: KdfChallenge,
    /// Discovered client solution.
    pub solution: KdfSolution,
}

impl KdfPayload {
    /// Decodes a Base64-encoded JSON KDF PoW v2 submission payload.
    pub fn from_base64(encoded: &str) -> Result<Self, VerifyError> {
        let bytes = BASE64_STD
            .decode(encoded.trim())
            .map_err(|_| VerifyError::InvalidToken)?;
        serde_json::from_slice(&bytes).map_err(|_| VerifyError::MalformedPayload)
    }

    /// Encodes this payload as Base64 JSON for form or API submission.
    pub fn to_base64(&self) -> Result<String, CaptchaError> {
        let json = serde_json::to_vec(self).map_err(|e| CaptchaError::Encoding(e.to_string()))?;
        Ok(BASE64_STD.encode(json))
    }
}

/// Verification secret sealed inside a [`crate::token::CaptchaService`] token for [`KdfPowEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KdfPowSecret {
    /// Deterministic fast-path secret holding only the derived key bytes.
    Deterministic {
        /// Raw derived key produced during challenge creation.
        derived_key: Vec<u8>,
    },
    /// Probabilistic verification state holding challenge parameters for single-call KDF verification.
    Probabilistic {
        /// KDF algorithm used.
        algorithm: KdfAlgorithm,
        /// Counter encoding used when building the password buffer.
        counter_mode: CounterMode,
        /// Expected derived key length in bytes.
        key_length: usize,
        /// Work factor / iterations.
        cost: u32,
        /// Optional memory cost.
        memory_cost: Option<u32>,
        /// Optional parallelism.
        parallelism: Option<u32>,
        /// Random 16-byte nonce.
        nonce_bytes: [u8; 16],
        /// Random 16-byte salt.
        salt_bytes: [u8; 16],
        /// Required lowercase hex prefix.
        key_prefix: String,
    },
}

/// Reusable, `Clone + Send + Sync` next-generation KDF Proof-of-Work CAPTCHA engine.
///
/// Defaults to [`EffortMode::Deterministic`] with [`KdfAlgorithm::Pbkdf2Sha256`] (`cost = 5_000`,
/// `max_counter = 500`, `key_length = 32`, `key_prefix_bytes = 16`), giving sub-second client
/// work and **0-KDF constant-time server verification**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KdfPowEngine {
    algorithm: KdfAlgorithm,
    cost: u32,
    memory_cost: Option<u32>,
    parallelism: Option<u32>,
    key_length: usize,
    effort_mode: EffortMode,
    counter_mode: CounterMode,
    hmac_algorithm: PowAlgorithm,
}

impl Default for KdfPowEngine {
    fn default() -> Self {
        Self::builder().build()
    }
}

impl KdfPowEngine {
    /// Starts configuring a [`KdfPowEngine`] via [`KdfPowBuilder`].
    pub fn builder() -> KdfPowBuilder {
        KdfPowBuilder::default()
    }

    /// Creates a deterministic KDF PoW v2 engine with 0-KDF constant-time server verification.
    pub fn deterministic(algorithm: KdfAlgorithm, cost: u32, max_counter: u32) -> Self {
        Self::builder()
            .algorithm(algorithm)
            .cost(cost)
            .max_counter(max_counter)
            .build()
    }

    /// Creates a probabilistic KDF PoW v2 engine with 0-KDF challenge issuance.
    pub fn probabilistic(
        algorithm: KdfAlgorithm,
        cost: u32,
        key_prefix: impl Into<String>,
    ) -> Self {
        Self::builder()
            .algorithm(algorithm)
            .cost(cost)
            .probabilistic(key_prefix)
            .build()
    }

    /// Returns the configured KDF algorithm.
    #[inline]
    pub const fn algorithm(&self) -> KdfAlgorithm {
        self.algorithm
    }

    /// Returns the configured KDF work factor.
    #[inline]
    pub const fn cost(&self) -> u32 {
        self.cost
    }

    /// Returns the configured memory cost (`KiB` for Argon2id, `r` for Scrypt), if applicable.
    #[inline]
    pub const fn memory_cost(&self) -> Option<u32> {
        self.memory_cost
    }

    /// Returns the configured parallelism lane count, if applicable.
    #[inline]
    pub const fn parallelism(&self) -> Option<u32> {
        self.parallelism
    }

    /// Returns the configured derived key length in bytes.
    #[inline]
    pub const fn key_length(&self) -> usize {
        self.key_length
    }

    /// Returns the configured [`EffortMode`] (deterministic vs probabilistic).
    #[inline]
    pub const fn effort_mode(&self) -> &EffortMode {
        &self.effort_mode
    }

    /// Returns the configured [`CounterMode`] (`uint32` or `string`).
    #[inline]
    pub const fn counter_mode(&self) -> CounterMode {
        self.counter_mode
    }

    /// Returns the HMAC digest algorithm used for standalone signed challenges.
    #[inline]
    pub const fn hmac_algorithm(&self) -> PowAlgorithm {
        self.hmac_algorithm
    }

    /// Generates an unsigned standalone [`KdfChallenge`].
    pub fn generate(&self) -> Result<KdfChallenge, CaptchaError> {
        self.create_internal(None, None).map(|(c, _)| c)
    }

    /// Generates a self-signed [`KdfChallenge`] bound to `secret` and expiring after `ttl`.
    ///
    /// In deterministic mode, automatically derives a domain-separated `keySignature` key from
    /// `secret` so verification runs in **0 KDF calls**.
    pub fn issue_signed(
        &self,
        secret: &SecretKey,
        ttl: Duration,
    ) -> Result<KdfChallenge, CaptchaError> {
        let now = now_unix_secs().map_err(|_| CaptchaError::ClockError)?;
        self.issue_signed_at(secret, now, ttl)
    }

    /// Generates a self-signed [`KdfChallenge`] using an explicit Unix timestamp (`now_unix`),
    /// avoiding `SystemTime::now()` on `wasm32-unknown-unknown` and in deterministic tests.
    pub fn issue_signed_at(
        &self,
        secret: &SecretKey,
        now_unix: u64,
        ttl: Duration,
    ) -> Result<KdfChallenge, CaptchaError> {
        self.issue_signed_with_options(secret, None, now_unix, ttl, None)
    }

    /// Generates a self-signed [`KdfChallenge`] with optional dedicated key-signature secret and
    /// arbitrary canonical-JSON metadata (`data`).
    pub fn issue_signed_with_options(
        &self,
        secret: &SecretKey,
        key_secret: Option<&SecretKey>,
        now_unix: u64,
        ttl: Duration,
        data: Option<BTreeMap<String, serde_json::Value>>,
    ) -> Result<KdfChallenge, CaptchaError> {
        if secret.is_empty() {
            return Err(CaptchaError::InvalidParameter(
                "signature secret must not be empty",
            ));
        }
        if let Some(ks) = key_secret
            && ks.is_empty()
        {
            return Err(CaptchaError::InvalidParameter(
                "key signature secret must not be empty",
            ));
        }

        let expires_at = if ttl.is_zero() {
            None
        } else {
            Some(now_unix.saturating_add(ttl.as_secs()))
        };

        let (mut challenge, internal_secret) = self.create_internal(expires_at, data)?;

        if let KdfPowSecret::Deterministic { derived_key } = &internal_secret {
            let derived_key_secret = resolve_key_signature_secret(secret, key_secret);
            challenge.parameters.key_signature = Some(sign_hmac_hex(
                self.hmac_algorithm,
                &derived_key_secret,
                derived_key,
            )?);
        }

        let canonical = canonical_json_parameters(&challenge.parameters)?;
        challenge.signature = Some(sign_hmac_hex(
            self.hmac_algorithm,
            secret.as_bytes(),
            canonical.as_bytes(),
        )?);

        Ok(challenge)
    }

    /// Synchronously verifies a [`KdfPayload`] (signature, expiration, PoW proof, and optional replay store).
    pub fn verify_payload(
        secret: &SecretKey,
        payload: &KdfPayload,
        leeway: Duration,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let now = now_unix_secs()?;
        Self::verify_payload_at(secret, payload, leeway, now, replay_store)
    }

    /// Synchronously verifies a [`KdfPayload`] using an explicit Unix timestamp (`now_unix`).
    pub fn verify_payload_at(
        secret: &SecretKey,
        payload: &KdfPayload,
        leeway: Duration,
        now_unix: u64,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        Self::verify_payload_with_options(
            secret,
            None,
            PowAlgorithm::Sha256,
            CounterMode::Uint32,
            payload,
            leeway,
            now_unix,
            replay_store,
        )
    }

    /// Synchronously verifies a [`KdfPayload`] with explicit optional key-signature secret,
    /// HMAC algorithm, and counter encoding mode.
    #[allow(clippy::too_many_arguments)]
    pub fn verify_payload_with_options(
        secret: &SecretKey,
        key_secret: Option<&SecretKey>,
        hmac_algorithm: PowAlgorithm,
        counter_mode: CounterMode,
        payload: &KdfPayload,
        leeway: Duration,
        now_unix: u64,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let exp = validate_v2_payload_core(
            secret,
            key_secret,
            hmac_algorithm,
            counter_mode,
            payload,
            leeway,
            now_unix,
        )?;
        if let Some(store) = replay_store {
            let key = format!("pow-v2:{}", payload.challenge.parameters.nonce);
            let effective_exp = exp.saturating_add(leeway.as_secs());
            match store.try_consume_at(&key, effective_exp, now_unix) {
                Ok(true) => {}
                Ok(false) => return Err(VerifyError::Replayed),
                Err(msg) => return Err(VerifyError::ReplayStoreError(msg)),
            }
        }
        Ok(())
    }

    /// Synchronously verifies a Base64-encoded JSON [`KdfPayload`].
    pub fn verify_base64(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let now = now_unix_secs()?;
        Self::verify_base64_at(secret, encoded, leeway, now, replay_store)
    }

    /// Synchronously verifies a Base64-encoded JSON [`KdfPayload`] at an explicit Unix timestamp.
    pub fn verify_base64_at(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        now_unix: u64,
        replay_store: Option<&dyn ReplayStore>,
    ) -> Result<(), VerifyError> {
        let payload = KdfPayload::from_base64(encoded)?;
        Self::verify_payload_at(secret, &payload, leeway, now_unix, replay_store)
    }

    /// Asynchronously verifies a Base64-encoded JSON [`KdfPayload`] against an [`AsyncReplayStore`].
    pub async fn verify_base64_async(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        store: &(impl AsyncReplayStore + ?Sized),
    ) -> Result<(), VerifyError> {
        let now = now_unix_secs()?;
        Self::verify_base64_at_async(secret, encoded, leeway, now, store).await
    }

    /// Asynchronously verifies a Base64-encoded JSON [`KdfPayload`] at an explicit Unix timestamp.
    pub async fn verify_base64_at_async(
        secret: &SecretKey,
        encoded: &str,
        leeway: Duration,
        now_unix: u64,
        store: &(impl AsyncReplayStore + ?Sized),
    ) -> Result<(), VerifyError> {
        let payload = KdfPayload::from_base64(encoded)?;
        let exp = validate_v2_payload_core(
            secret,
            None,
            PowAlgorithm::Sha256,
            CounterMode::Uint32,
            &payload,
            leeway,
            now_unix,
        )?;
        let key = format!("pow-v2:{}", payload.challenge.parameters.nonce);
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

    fn create_internal(
        &self,
        expires_at: Option<u64>,
        data: Option<BTreeMap<String, serde_json::Value>>,
    ) -> Result<(KdfChallenge, KdfPowSecret), CaptchaError> {
        let mut nonce_bytes = [0u8; 16];
        let mut salt_bytes = [0u8; 16];
        let mut rng = rand::rng();
        rng.fill_bytes(&mut nonce_bytes);
        rng.fill_bytes(&mut salt_bytes);

        let nonce = hex_encode(&nonce_bytes);
        let salt = hex_encode(&salt_bytes);

        let (key_prefix, secret) = match &self.effort_mode {
            EffortMode::Deterministic {
                min_counter,
                max_counter,
                key_prefix_bytes,
            } => {
                let target_counter = if min_counter == max_counter {
                    *min_counter
                } else {
                    rng.random_range(*min_counter..=*max_counter)
                };
                let mut password_buf = Vec::with_capacity(28);
                write_password_buf(
                    &nonce_bytes,
                    target_counter,
                    self.counter_mode,
                    &mut password_buf,
                );
                let derived = derive_key(
                    self.algorithm,
                    &salt_bytes,
                    &password_buf,
                    self.cost,
                    self.memory_cost,
                    self.parallelism,
                    self.key_length,
                )?;
                let prefix_len = (*key_prefix_bytes).clamp(1, self.key_length / 2);
                let prefix_hex = hex_encode(&derived[..prefix_len]);
                (
                    prefix_hex,
                    KdfPowSecret::Deterministic {
                        derived_key: derived,
                    },
                )
            }
            EffortMode::Probabilistic { key_prefix } => (
                key_prefix.clone(),
                KdfPowSecret::Probabilistic {
                    algorithm: self.algorithm,
                    counter_mode: self.counter_mode,
                    key_length: self.key_length,
                    cost: self.cost,
                    memory_cost: self.memory_cost,
                    parallelism: self.parallelism,
                    nonce_bytes,
                    salt_bytes,
                    key_prefix: key_prefix.clone(),
                },
            ),
        };

        let challenge = KdfChallenge {
            parameters: KdfParameters {
                algorithm: self.algorithm.as_str().to_owned(),
                nonce,
                salt,
                cost: self.cost,
                key_length: self.key_length,
                key_prefix,
                key_signature: None,
                memory_cost: self.memory_cost,
                parallelism: self.parallelism,
                expires_at,
                data,
            },
            signature: None,
        };

        Ok((challenge, secret))
    }
}

/// Builder for [`KdfPowEngine`] with automatic parameter validation and DoS clamping.
#[derive(Debug, Clone)]
pub struct KdfPowBuilder {
    algorithm: KdfAlgorithm,
    cost: Option<u32>,
    memory_cost: Option<u32>,
    parallelism: Option<u32>,
    key_length: usize,
    deterministic_min: u32,
    deterministic_max: Option<u32>,
    key_prefix_bytes: Option<usize>,
    probabilistic_prefix: Option<String>,
    counter_mode: CounterMode,
    hmac_algorithm: PowAlgorithm,
}

impl Default for KdfPowBuilder {
    fn default() -> Self {
        Self {
            algorithm: KdfAlgorithm::Pbkdf2Sha256,
            cost: None,
            memory_cost: None,
            parallelism: None,
            key_length: 32,
            deterministic_min: 1,
            deterministic_max: None,
            key_prefix_bytes: None,
            probabilistic_prefix: None,
            counter_mode: CounterMode::Uint32,
            hmac_algorithm: PowAlgorithm::Sha256,
        }
    }
}

impl KdfPowBuilder {
    /// Selects the key derivation function algorithm.
    #[must_use]
    pub fn algorithm(mut self, algorithm: KdfAlgorithm) -> Self {
        self.algorithm = algorithm;
        self
    }

    /// Sets the algorithm-specific work factor (iterations for PBKDF2/SHA, time cost for
    /// Argon2id, or `N` power of 2 for Scrypt; DoS-clamped on [`Self::build`]).
    #[must_use]
    pub fn cost(mut self, cost: u32) -> Self {
        self.cost = Some(cost);
        self
    }

    /// Sets the memory cost (`KiB` for Argon2id `1024..=65_536`, or block size `r` for Scrypt `1..=16`).
    #[must_use]
    pub fn memory_cost(mut self, memory_cost: u32) -> Self {
        self.memory_cost = Some(memory_cost);
        self
    }

    /// Sets the parallelism lane count for Argon2id / Scrypt (`1..=4`).
    #[must_use]
    pub fn parallelism(mut self, parallelism: u32) -> Self {
        self.parallelism = Some(parallelism);
        self
    }

    /// Sets derived key length in bytes (`16..=64`, further capped by the algorithm's output width).
    #[must_use]
    pub fn key_length(mut self, bytes: usize) -> Self {
        self.key_length = bytes;
        self
    }

    /// Switches to deterministic mode (if probabilistic) and sets how many raw derived-key bytes
    /// are embedded as `key_prefix` (clamped `1..=(key_length / 2)`).
    #[must_use]
    pub fn key_prefix_bytes(mut self, bytes: usize) -> Self {
        self.probabilistic_prefix = None;
        self.key_prefix_bytes = Some(bytes);
        self
    }

    /// Switches to deterministic mode and sets the upper counter bound (`1..=1_000_000`).
    #[must_use]
    pub fn max_counter(mut self, max_counter: u32) -> Self {
        self.probabilistic_prefix = None;
        self.deterministic_max = Some(max_counter);
        self
    }

    /// Switches to deterministic mode and sets the random counter search range (`0..=1_000_000`).
    #[must_use]
    pub fn deterministic_range(mut self, min_counter: u32, max_counter: u32) -> Self {
        self.probabilistic_prefix = None;
        self.deterministic_min = min_counter;
        self.deterministic_max = Some(max_counter);
        self
    }

    /// Switches to probabilistic mode with a required derived-key hex prefix (e.g., `"00"` or `"0"`).
    #[must_use]
    pub fn probabilistic(mut self, key_prefix: impl Into<String>) -> Self {
        self.probabilistic_prefix = Some(key_prefix.into());
        self
    }

    /// Sets how counters are encoded after `nonce` (`uint32` big-endian by default).
    #[must_use]
    pub fn counter_mode(mut self, mode: CounterMode) -> Self {
        self.counter_mode = mode;
        self
    }

    /// Sets the HMAC digest algorithm used by standalone signed challenges (`SHA-256` default).
    #[must_use]
    pub fn hmac_algorithm(mut self, alg: PowAlgorithm) -> Self {
        self.hmac_algorithm = alg;
        self
    }

    /// Finalizes a reusable, DoS-clamped [`KdfPowEngine`].
    #[must_use]
    pub fn build(self) -> KdfPowEngine {
        let alg = self.algorithm;
        let key_length = self
            .key_length
            .clamp(MIN_KEY_LENGTH, alg.max_key_length().min(MAX_KEY_LENGTH));

        let raw_cost = self.cost.unwrap_or_else(|| alg.default_cost());
        let (cost, memory_cost, parallelism) = match alg {
            KdfAlgorithm::Pbkdf2Sha256
            | KdfAlgorithm::Pbkdf2Sha384
            | KdfAlgorithm::Pbkdf2Sha512 => (raw_cost.clamp(1, PBKDF2_MAX_COST), None, None),
            KdfAlgorithm::Sha256 | KdfAlgorithm::Sha384 | KdfAlgorithm::Sha512 => {
                (raw_cost.clamp(1, SHA_MAX_COST), None, None)
            }
            #[cfg(feature = "pow-argon2")]
            KdfAlgorithm::Argon2id => {
                let c = raw_cost.clamp(ARGON2_MIN_COST, ARGON2_MAX_COST);
                let p = self
                    .parallelism
                    .or_else(|| alg.default_parallelism())
                    .unwrap_or(1)
                    .clamp(ARGON2_MIN_PARALLELISM, ARGON2_MAX_PARALLELISM);
                let m = self
                    .memory_cost
                    .or_else(|| alg.default_memory_cost())
                    .unwrap_or(16_384)
                    .clamp(ARGON2_MIN_MEMORY_KIB.max(p * 8), ARGON2_MAX_MEMORY_KIB);
                (c, Some(m), Some(p))
            }
            #[cfg(feature = "pow-scrypt")]
            KdfAlgorithm::Scrypt => {
                let bounded = raw_cost.clamp(SCRYPT_MIN_COST, SCRYPT_MAX_COST);
                let pow2 = bounded
                    .next_power_of_two()
                    .clamp(SCRYPT_MIN_COST, SCRYPT_MAX_COST);
                let r = self
                    .memory_cost
                    .or_else(|| alg.default_memory_cost())
                    .unwrap_or(8)
                    .clamp(SCRYPT_MIN_R, SCRYPT_MAX_R);
                let p = self
                    .parallelism
                    .or_else(|| alg.default_parallelism())
                    .unwrap_or(1)
                    .clamp(SCRYPT_MIN_P, SCRYPT_MAX_P);
                (pow2, Some(r), Some(p))
            }
        };

        let effort_mode = if let Some(raw_prefix) = self.probabilistic_prefix {
            EffortMode::Probabilistic {
                key_prefix: sanitize_hex_prefix(&raw_prefix, key_length * 2),
            }
        } else {
            let max_c = self
                .deterministic_max
                .unwrap_or_else(|| alg.default_max_counter())
                .clamp(1, MAX_DETERMINISTIC_COUNTER);
            let min_c = self.deterministic_min.min(max_c);
            let prefix_bytes = self
                .key_prefix_bytes
                .unwrap_or(key_length / 2)
                .clamp(1, key_length / 2);
            EffortMode::Deterministic {
                min_counter: min_c,
                max_counter: max_c,
                key_prefix_bytes: prefix_bytes,
            }
        };

        KdfPowEngine {
            algorithm: alg,
            cost,
            memory_cost,
            parallelism,
            key_length,
            effort_mode,
            counter_mode: self.counter_mode,
            hmac_algorithm: self.hmac_algorithm,
        }
    }
}

impl Engine for KdfPowEngine {
    const DOMAIN: &'static str = "pow-v2";
    type Challenge = KdfChallenge;
    type Secret = KdfPowSecret;
    type Response<'a> = &'a KdfSolution;

    fn create(&self) -> Result<(Self::Challenge, Self::Secret), CaptchaError> {
        self.create_internal(None, None)
    }

    fn seal(&self, secret: &Self::Secret, key: &SecretKey, jti: &[u8; 16]) -> Vec<u8> {
        match secret {
            KdfPowSecret::Deterministic { derived_key } => {
                let seal_key = derive_engine_seal_key(key);
                let Ok(mut mac) = HmacSha256::new_from_slice(&seal_key) else {
                    return Vec::new();
                };
                mac.update(jti);
                mac.update(derived_key);
                let tag = mac.finalize().into_bytes();
                let mut out = Vec::with_capacity(33);
                out.push(1u8);
                out.extend_from_slice(&tag);
                out
            }
            KdfPowSecret::Probabilistic {
                algorithm,
                counter_mode,
                key_length,
                cost,
                memory_cost,
                parallelism,
                nonce_bytes,
                salt_bytes,
                key_prefix,
            } => {
                let prefix_bytes = key_prefix.as_bytes();
                let mut out = Vec::with_capacity(48 + prefix_bytes.len());
                out.push(2u8);
                out.push(algorithm.tag());
                out.push(counter_mode.tag());
                out.push(*key_length as u8);
                out.extend_from_slice(&cost.to_be_bytes());
                out.extend_from_slice(&memory_cost.unwrap_or(0).to_be_bytes());
                out.extend_from_slice(&parallelism.unwrap_or(0).to_be_bytes());
                out.extend_from_slice(nonce_bytes);
                out.extend_from_slice(salt_bytes);
                out.extend_from_slice(prefix_bytes);
                out
            }
        }
    }

    fn verify_sealed(
        &self,
        sealed: &[u8],
        solution: Self::Response<'_>,
        key: &SecretKey,
        jti: &[u8; 16],
    ) -> Result<(), VerifyError> {
        let (&mode_tag, rest) = sealed.split_first().ok_or(VerifyError::MalformedPayload)?;
        match mode_tag {
            1 => {
                if rest.len() != 32 {
                    return Err(VerifyError::MalformedPayload);
                }
                let raw_solution =
                    hex_decode(&solution.derived_key).ok_or(VerifyError::WrongSolution)?;
                let seal_key = derive_engine_seal_key(key);
                let mut mac = HmacSha256::new_from_slice(&seal_key)
                    .map_err(|_| VerifyError::MalformedPayload)?;
                mac.update(jti);
                mac.update(&raw_solution);
                let computed = mac.finalize().into_bytes();
                if bool::from(computed.as_slice().ct_eq(rest)) {
                    Ok(())
                } else {
                    Err(VerifyError::WrongSolution)
                }
            }
            2 => {
                // Header: alg(1) + counter_mode(1) + key_len(1) + cost(4) + mem(4) + par(4) + nonce(16) + salt(16) = 47 bytes
                if rest.len() <= 47 {
                    return Err(VerifyError::MalformedPayload);
                }
                let alg = KdfAlgorithm::from_tag(rest[0]).ok_or(VerifyError::MalformedPayload)?;
                let mode = CounterMode::from_tag(rest[1]).ok_or(VerifyError::MalformedPayload)?;
                let key_length = usize::from(rest[2]);
                let cost = u32::from_be_bytes([rest[3], rest[4], rest[5], rest[6]]);
                let mem_raw = u32::from_be_bytes([rest[7], rest[8], rest[9], rest[10]]);
                let par_raw = u32::from_be_bytes([rest[11], rest[12], rest[13], rest[14]]);
                let memory_cost = (mem_raw != 0).then_some(mem_raw);
                let parallelism = (par_raw != 0).then_some(par_raw);
                let nonce_bytes = &rest[15..31];
                let salt_bytes = &rest[31..47];
                let key_prefix =
                    std::str::from_utf8(&rest[47..]).map_err(|_| VerifyError::MalformedPayload)?;

                validate_kdf_params(alg, cost, memory_cost, parallelism, key_length)
                    .map_err(|_| VerifyError::MalformedPayload)?;
                if !is_valid_hex_prefix(key_prefix) || key_prefix.len() > key_length * 2 {
                    return Err(VerifyError::MalformedPayload);
                }

                let raw_solution =
                    hex_decode(&solution.derived_key).ok_or(VerifyError::WrongSolution)?;
                if raw_solution.len() != key_length || !hex_starts_with(&raw_solution, key_prefix) {
                    return Err(VerifyError::WrongSolution);
                }

                let mut password_buf = Vec::with_capacity(nonce_bytes.len() + 12);
                write_password_buf(nonce_bytes, solution.counter, mode, &mut password_buf);
                let derived = derive_key(
                    alg,
                    salt_bytes,
                    &password_buf,
                    cost,
                    memory_cost,
                    parallelism,
                    key_length,
                )
                .map_err(|_| VerifyError::MalformedPayload)?;

                if bool::from(derived.as_slice().ct_eq(&raw_solution)) {
                    Ok(())
                } else {
                    Err(VerifyError::WrongSolution)
                }
            }
            _ => Err(VerifyError::MalformedPayload),
        }
    }
}

fn validate_v2_payload_core(
    secret: &SecretKey,
    key_secret: Option<&SecretKey>,
    hmac_algorithm: PowAlgorithm,
    counter_mode: CounterMode,
    payload: &KdfPayload,
    leeway: Duration,
    now_unix: u64,
) -> Result<u64, VerifyError> {
    if secret.is_empty() {
        return Err(VerifyError::InvalidSignature);
    }
    if let Some(ks) = key_secret
        && ks.is_empty()
    {
        return Err(VerifyError::InvalidSignature);
    }

    let params = &payload.challenge.parameters;
    let sig_hex = payload
        .challenge
        .signature
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or(VerifyError::InvalidSignature)?;

    let canonical = canonical_json_parameters(params).map_err(|_| VerifyError::MalformedPayload)?;
    let expected_sig = sign_hmac_hex(hmac_algorithm, secret.as_bytes(), canonical.as_bytes())
        .map_err(|_| VerifyError::InvalidSignature)?;
    let normalized_sig = sig_hex.trim().to_ascii_lowercase();
    if !bool::from(normalized_sig.as_bytes().ct_eq(expected_sig.as_bytes())) {
        return Err(VerifyError::InvalidSignature);
    }

    let replay_exp = match params.expires_at {
        Some(exp) if exp > 0 => {
            if now_unix > exp.saturating_add(leeway.as_secs()) {
                return Err(VerifyError::Expired);
            }
            exp
        }
        _ => now_unix.saturating_add(3600),
    };

    if !(MIN_KEY_LENGTH..=MAX_KEY_LENGTH).contains(&params.key_length)
        || !is_valid_hex_prefix(&params.key_prefix)
        || params.key_prefix.len() > params.key_length * 2
        || params.nonce.is_empty()
        || params.nonce.len() > MAX_HEX_FIELD_LEN
    {
        return Err(VerifyError::MalformedPayload);
    }

    let solution_key =
        hex_decode(&payload.solution.derived_key).ok_or(VerifyError::WrongSolution)?;
    if solution_key.len() != params.key_length
        || !hex_starts_with(&solution_key, &params.key_prefix)
    {
        return Err(VerifyError::WrongSolution);
    }

    if let Some(ks) = params.key_signature.as_deref() {
        if ks.is_empty() {
            return Err(VerifyError::MalformedPayload);
        }
        let derived_key_secret = resolve_key_signature_secret(secret, key_secret);
        let expected_ks = sign_hmac_hex(hmac_algorithm, &derived_key_secret, &solution_key)
            .map_err(|_| VerifyError::MalformedPayload)?;
        let normalized_ks = ks.trim().to_ascii_lowercase();
        if bool::from(normalized_ks.as_bytes().ct_eq(expected_ks.as_bytes())) {
            return Ok(replay_exp);
        }
        return Err(VerifyError::WrongSolution);
    }

    let alg = KdfAlgorithm::parse_str(&params.algorithm).ok_or(VerifyError::MalformedPayload)?;
    if params.salt.is_empty() || params.salt.len() > MAX_HEX_FIELD_LEN {
        return Err(VerifyError::MalformedPayload);
    }
    let nonce_bytes = hex_decode(&params.nonce).ok_or(VerifyError::MalformedPayload)?;
    let salt_bytes = hex_decode(&params.salt).ok_or(VerifyError::MalformedPayload)?;
    if nonce_bytes.is_empty() || salt_bytes.is_empty() {
        return Err(VerifyError::MalformedPayload);
    }
    validate_kdf_params(
        alg,
        params.cost,
        params.memory_cost,
        params.parallelism,
        params.key_length,
    )
    .map_err(|_| VerifyError::MalformedPayload)?;

    let mut password_buf = Vec::with_capacity(nonce_bytes.len() + 12);
    write_password_buf(
        &nonce_bytes,
        payload.solution.counter,
        counter_mode,
        &mut password_buf,
    );
    let derived = derive_key(
        alg,
        &salt_bytes,
        &password_buf,
        params.cost,
        params.memory_cost,
        params.parallelism,
        params.key_length,
    )
    .map_err(|_| VerifyError::MalformedPayload)?;

    if bool::from(derived.as_slice().ct_eq(&solution_key)) {
        Ok(replay_exp)
    } else {
        Err(VerifyError::WrongSolution)
    }
}

fn derive_engine_seal_key(key: &SecretKey) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(POW2_SEAL_DOMAIN);
    h.update(key.as_bytes());
    h.finalize().into()
}

fn resolve_key_signature_secret(secret: &SecretKey, explicit: Option<&SecretKey>) -> Vec<u8> {
    if let Some(ks) = explicit {
        return ks.as_bytes().to_vec();
    }
    let mut h = Sha256::new();
    h.update(KEY_SIG_SUBKEY_DOMAIN);
    h.update(secret.as_bytes());
    h.finalize().to_vec()
}

fn sign_hmac_hex(alg: PowAlgorithm, secret: &[u8], msg: &[u8]) -> Result<String, CaptchaError> {
    match alg {
        PowAlgorithm::Sha256 => {
            let mut mac = HmacSha256::new_from_slice(secret)
                .map_err(|_| CaptchaError::InvalidParameter("invalid HMAC key"))?;
            mac.update(msg);
            Ok(hex_encode(&mac.finalize().into_bytes()))
        }
        PowAlgorithm::Sha384 => {
            let mut mac = HmacSha384::new_from_slice(secret)
                .map_err(|_| CaptchaError::InvalidParameter("invalid HMAC key"))?;
            mac.update(msg);
            Ok(hex_encode(&mac.finalize().into_bytes()))
        }
        PowAlgorithm::Sha512 => {
            let mut mac = HmacSha512::new_from_slice(secret)
                .map_err(|_| CaptchaError::InvalidParameter("invalid HMAC key"))?;
            mac.update(msg);
            Ok(hex_encode(&mac.finalize().into_bytes()))
        }
    }
}

fn sanitize_hex_prefix(raw: &str, max_hex_chars: usize) -> String {
    let mut out = String::new();
    for &b in raw.trim().as_bytes() {
        if let Some(n) = hex_nibble(b) {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            out.push(HEX[usize::from(n)] as char);
            if out.len() >= max_hex_chars {
                break;
            }
        }
    }
    if out.is_empty() { "00".to_owned() } else { out }
}

#[inline]
fn is_valid_hex_prefix(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| hex_nibble(b).is_some())
}

#[inline]
fn hex_starts_with(raw: &[u8], prefix_hex: &str) -> bool {
    let bytes = prefix_hex.as_bytes();
    if bytes.is_empty() || bytes.len() > raw.len().saturating_mul(2) {
        return false;
    }
    let (pairs, rem) = bytes.as_chunks::<2>();
    for (i, &[hi_b, lo_b]) in pairs.iter().enumerate() {
        let Some(hi) = hex_nibble(hi_b) else {
            return false;
        };
        let Some(lo) = hex_nibble(lo_b) else {
            return false;
        };
        if raw[i] != ((hi << 4) | lo) {
            return false;
        }
    }
    if let Some(&last) = rem.first() {
        let Some(nibble) = hex_nibble(last) else {
            return false;
        };
        if (raw[pairs.len()] >> 4) != nibble {
            return false;
        }
    }
    true
}

/// Serializes `KdfParameters` into compact, recursively key-sorted canonical JSON matching
/// standard JS `JSON.stringify(sortKeys(x))` property ordering semantics.
pub(crate) fn canonical_json_parameters(params: &KdfParameters) -> Result<String, CaptchaError> {
    let val = serde_json::to_value(params).map_err(|e| CaptchaError::Encoding(e.to_string()))?;
    let mut out = String::with_capacity(256);
    write_canonical_value(&val, &mut out, false)?;
    Ok(out)
}

fn write_canonical_value(
    val: &serde_json::Value,
    out: &mut String,
    inside_array: bool,
) -> Result<(), CaptchaError> {
    match val {
        serde_json::Value::Null => out.push_str("null"),
        serde_json::Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        serde_json::Value::Number(n) => {
            if let Some(u) = n.as_u64() {
                let _ = write!(out, "{u}");
            } else if let Some(i) = n.as_i64() {
                let _ = write!(out, "{i}");
            } else if let Some(f) = n.as_f64() {
                if f.is_finite() && f.fract() == 0.0 && f.abs() < (i64::MAX as f64) {
                    let _ = write!(out, "{}", f as i64);
                } else {
                    let s = serde_json::to_string(n)
                        .map_err(|e| CaptchaError::Encoding(e.to_string()))?;
                    out.push_str(&s);
                }
            } else {
                out.push_str("null");
            }
        }
        serde_json::Value::String(s) => {
            let escaped =
                serde_json::to_string(s).map_err(|e| CaptchaError::Encoding(e.to_string()))?;
            out.push_str(&escaped);
        }
        serde_json::Value::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical_value(item, out, true)?;
            }
            out.push(']');
        }
        serde_json::Value::Object(map) => {
            out.push('{');
            if inside_array {
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    let key_json = serde_json::to_string(k)
                        .map_err(|e| CaptchaError::Encoding(e.to_string()))?;
                    out.push_str(&key_json);
                    out.push(':');
                    write_canonical_value(v, out, false)?;
                }
            } else {
                let mut entries: Vec<(&String, &serde_json::Value)> = map.iter().collect();
                entries.sort_by(|(a, _), (b, _)| cmp_canonical_keys(a, b));
                for (i, (k, v)) in entries.into_iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    let key_json = serde_json::to_string(k)
                        .map_err(|e| CaptchaError::Encoding(e.to_string()))?;
                    out.push_str(&key_json);
                    out.push(':');
                    write_canonical_value(v, out, false)?;
                }
            }
            out.push('}');
        }
    }
    Ok(())
}

/// Canonical object property key ordering: JS array-index integer keys ascending numerically first,
/// followed by all remaining string keys ordered by UTF-16 code units.
fn cmp_canonical_keys(a: &str, b: &str) -> std::cmp::Ordering {
    match (parse_array_index(a), parse_array_index(b)) {
        (Some(ia), Some(ib)) => ia.cmp(&ib),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.encode_utf16().cmp(b.encode_utf16()),
    }
}

fn parse_array_index(s: &str) -> Option<u32> {
    if s == "0" {
        return Some(0);
    }
    if s.is_empty() || s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let val: u64 = s.parse().ok()?;
    if val < u64::from(u32::MAX) {
        Some(val as u32)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_json_sorts_keys_recursively_and_keeps_array_order() {
        let mut inner = BTreeMap::new();
        inner.insert("b".to_owned(), serde_json::json!(1));
        inner.insert("10".to_owned(), serde_json::json!(2));
        inner.insert("2".to_owned(), serde_json::json!(3));
        inner.insert("a".to_owned(), serde_json::json!(null));

        let mut data = BTreeMap::new();
        data.insert(
            "z".to_owned(),
            serde_json::Value::Object(serde_json::Map::from_iter(inner)),
        );
        data.insert("arr".to_owned(), serde_json::json!([{"k2": 2, "k1": 1}]));

        let params = KdfParameters {
            algorithm: "PBKDF2/SHA-256".to_owned(),
            nonce: "aa".repeat(16),
            salt: "bb".repeat(16),
            cost: 10,
            key_length: 32,
            key_prefix: "00".to_owned(),
            key_signature: None,
            memory_cost: None,
            parallelism: None,
            expires_at: Some(1_700_000_000),
            data: Some(data),
        };

        let json = canonical_json_parameters(&params).unwrap();
        let pos_2 = json.find("\"2\":3").unwrap();
        let pos_10 = json.find("\"10\":2").unwrap();
        let pos_a = json.find("\"a\":null").unwrap();
        let pos_b = json.find("\"b\":1").unwrap();
        assert!(pos_2 < pos_10 && pos_10 < pos_a && pos_a < pos_b);
    }

    #[test]
    fn builder_clamps_extreme_dos_inputs() {
        let engine = KdfPowEngine::builder()
            .algorithm(KdfAlgorithm::Pbkdf2Sha256)
            .cost(999_999_999)
            .key_length(999)
            .key_prefix_bytes(99)
            .deterministic_range(2_000_000, 9_999_999)
            .build();
        assert_eq!(engine.cost(), PBKDF2_MAX_COST);
        assert_eq!(engine.key_length(), MAX_KEY_LENGTH);
        assert_eq!(
            *engine.effort_mode(),
            EffortMode::Deterministic {
                min_counter: MAX_DETERMINISTIC_COUNTER,
                max_counter: MAX_DETERMINISTIC_COUNTER,
                key_prefix_bytes: MAX_KEY_LENGTH / 2,
            }
        );

        let sha_capped = KdfPowEngine::builder()
            .algorithm(KdfAlgorithm::Sha256)
            .key_length(64)
            .build();
        assert_eq!(sha_capped.key_length(), 32);
    }
}
