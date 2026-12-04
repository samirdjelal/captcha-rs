//! Pure-Rust key derivation primitives for KDF Proof-of-Work v2 challenges.

use crate::error::CaptchaError;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha384, Sha512};

pub(crate) const MIN_KEY_LENGTH: usize = 16;
pub(crate) const MAX_KEY_LENGTH: usize = 64;

pub(crate) const PBKDF2_MAX_COST: u32 = 100_000;
pub(crate) const SHA_MAX_COST: u32 = 200_000;

#[cfg(feature = "pow-argon2")]
pub(crate) const ARGON2_MIN_COST: u32 = 1;
#[cfg(feature = "pow-argon2")]
pub(crate) const ARGON2_MAX_COST: u32 = 10;
#[cfg(feature = "pow-argon2")]
pub(crate) const ARGON2_MIN_MEMORY_KIB: u32 = 1_024;
#[cfg(feature = "pow-argon2")]
pub(crate) const ARGON2_MAX_MEMORY_KIB: u32 = 65_536;
#[cfg(feature = "pow-argon2")]
pub(crate) const ARGON2_MIN_PARALLELISM: u32 = 1;
#[cfg(feature = "pow-argon2")]
pub(crate) const ARGON2_MAX_PARALLELISM: u32 = 4;

#[cfg(feature = "pow-scrypt")]
pub(crate) const SCRYPT_MIN_COST: u32 = 1_024;
#[cfg(feature = "pow-scrypt")]
pub(crate) const SCRYPT_MAX_COST: u32 = 65_536;
#[cfg(feature = "pow-scrypt")]
pub(crate) const SCRYPT_MIN_R: u32 = 1;
#[cfg(feature = "pow-scrypt")]
pub(crate) const SCRYPT_MAX_R: u32 = 16;
#[cfg(feature = "pow-scrypt")]
pub(crate) const SCRYPT_MIN_P: u32 = 1;
#[cfg(feature = "pow-scrypt")]
pub(crate) const SCRYPT_MAX_P: u32 = 4;

pub(crate) const MAX_DETERMINISTIC_COUNTER: u32 = 1_000_000;

/// Key derivation function (KDF) algorithm supported by [`crate::pow::KdfPowEngine`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum KdfAlgorithm {
    /// PBKDF2-HMAC-SHA-256 (default; fast in browsers via WebCrypto and constant-time verify in deterministic mode).
    #[default]
    #[serde(rename = "PBKDF2/SHA-256")]
    Pbkdf2Sha256,
    /// PBKDF2-HMAC-SHA-384.
    #[serde(rename = "PBKDF2/SHA-384")]
    Pbkdf2Sha384,
    /// PBKDF2-HMAC-SHA-512.
    #[serde(rename = "PBKDF2/SHA-512")]
    Pbkdf2Sha512,
    /// Iterative SHA-256 (`cost` chained rounds).
    #[serde(rename = "SHA-256")]
    Sha256,
    /// Iterative SHA-384 (`cost` chained rounds).
    #[serde(rename = "SHA-384")]
    Sha384,
    /// Iterative SHA-512 (`cost` chained rounds).
    #[serde(rename = "SHA-512")]
    Sha512,
    /// Memory-hard Argon2id (`version 0x13`, opt-in `pow-argon2` Cargo feature).
    #[cfg(feature = "pow-argon2")]
    #[cfg_attr(docsrs, doc(cfg(feature = "pow-argon2")))]
    #[serde(rename = "ARGON2ID")]
    Argon2id,
    /// Memory-hard Scrypt (opt-in `pow-scrypt` Cargo feature).
    #[cfg(feature = "pow-scrypt")]
    #[cfg_attr(docsrs, doc(cfg(feature = "pow-scrypt")))]
    #[serde(rename = "SCRYPT")]
    Scrypt,
}

impl KdfAlgorithm {
    /// Returns the canonical wire-format KDF identifier string
    /// (e.g., `"PBKDF2/SHA-256"`, `"SHA-256"`, `"ARGON2ID"`, `"SCRYPT"`).
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pbkdf2Sha256 => "PBKDF2/SHA-256",
            Self::Pbkdf2Sha384 => "PBKDF2/SHA-384",
            Self::Pbkdf2Sha512 => "PBKDF2/SHA-512",
            Self::Sha256 => "SHA-256",
            Self::Sha384 => "SHA-384",
            Self::Sha512 => "SHA-512",
            #[cfg(feature = "pow-argon2")]
            Self::Argon2id => "ARGON2ID",
            #[cfg(feature = "pow-scrypt")]
            Self::Scrypt => "SCRYPT",
        }
    }

    /// Parses a canonical wire-format KDF identifier string.
    pub fn parse_str(s: &str) -> Option<Self> {
        match s {
            "PBKDF2/SHA-256" => Some(Self::Pbkdf2Sha256),
            "PBKDF2/SHA-384" => Some(Self::Pbkdf2Sha384),
            "PBKDF2/SHA-512" => Some(Self::Pbkdf2Sha512),
            "SHA-256" => Some(Self::Sha256),
            "SHA-384" => Some(Self::Sha384),
            "SHA-512" => Some(Self::Sha512),
            #[cfg(feature = "pow-argon2")]
            "ARGON2ID" => Some(Self::Argon2id),
            #[cfg(feature = "pow-scrypt")]
            "SCRYPT" => Some(Self::Scrypt),
            _ => None,
        }
    }

    /// Returns `true` if this algorithm is a memory-hard KDF (`ARGON2ID` or `SCRYPT`).
    #[inline]
    pub const fn is_memory_hard(self) -> bool {
        match self {
            Self::Pbkdf2Sha256
            | Self::Pbkdf2Sha384
            | Self::Pbkdf2Sha512
            | Self::Sha256
            | Self::Sha384
            | Self::Sha512 => false,
            #[cfg(feature = "pow-argon2")]
            Self::Argon2id => true,
            #[cfg(feature = "pow-scrypt")]
            Self::Scrypt => true,
        }
    }

    #[inline]
    pub(crate) const fn tag(self) -> u8 {
        match self {
            Self::Pbkdf2Sha256 => 1,
            Self::Pbkdf2Sha384 => 2,
            Self::Pbkdf2Sha512 => 3,
            Self::Sha256 => 4,
            Self::Sha384 => 5,
            Self::Sha512 => 6,
            #[cfg(feature = "pow-argon2")]
            Self::Argon2id => 7,
            #[cfg(feature = "pow-scrypt")]
            Self::Scrypt => 8,
        }
    }

    #[inline]
    pub(crate) const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(Self::Pbkdf2Sha256),
            2 => Some(Self::Pbkdf2Sha384),
            3 => Some(Self::Pbkdf2Sha512),
            4 => Some(Self::Sha256),
            5 => Some(Self::Sha384),
            6 => Some(Self::Sha512),
            #[cfg(feature = "pow-argon2")]
            7 => Some(Self::Argon2id),
            #[cfg(feature = "pow-scrypt")]
            8 => Some(Self::Scrypt),
            _ => None,
        }
    }

    #[inline]
    pub(crate) const fn max_key_length(self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Pbkdf2Sha256 | Self::Pbkdf2Sha384 | Self::Pbkdf2Sha512 | Self::Sha512 => 64,
            #[cfg(feature = "pow-argon2")]
            Self::Argon2id => 64,
            #[cfg(feature = "pow-scrypt")]
            Self::Scrypt => 64,
        }
    }

    #[inline]
    pub(crate) const fn default_cost(self) -> u32 {
        match self {
            Self::Pbkdf2Sha256
            | Self::Pbkdf2Sha384
            | Self::Pbkdf2Sha512
            | Self::Sha256
            | Self::Sha384
            | Self::Sha512 => 5_000,
            #[cfg(feature = "pow-argon2")]
            Self::Argon2id => 2,
            #[cfg(feature = "pow-scrypt")]
            Self::Scrypt => 16_384,
        }
    }

    #[inline]
    #[cfg_attr(
        not(any(feature = "pow-argon2", feature = "pow-scrypt")),
        allow(dead_code)
    )]
    pub(crate) const fn default_memory_cost(self) -> Option<u32> {
        match self {
            Self::Pbkdf2Sha256
            | Self::Pbkdf2Sha384
            | Self::Pbkdf2Sha512
            | Self::Sha256
            | Self::Sha384
            | Self::Sha512 => None,
            #[cfg(feature = "pow-argon2")]
            Self::Argon2id => Some(16_384),
            #[cfg(feature = "pow-scrypt")]
            Self::Scrypt => Some(8),
        }
    }

    #[inline]
    #[cfg_attr(
        not(any(feature = "pow-argon2", feature = "pow-scrypt")),
        allow(dead_code)
    )]
    pub(crate) const fn default_parallelism(self) -> Option<u32> {
        match self {
            Self::Pbkdf2Sha256
            | Self::Pbkdf2Sha384
            | Self::Pbkdf2Sha512
            | Self::Sha256
            | Self::Sha384
            | Self::Sha512 => None,
            #[cfg(feature = "pow-argon2")]
            Self::Argon2id => Some(1),
            #[cfg(feature = "pow-scrypt")]
            Self::Scrypt => Some(1),
        }
    }

    #[inline]
    pub(crate) const fn default_max_counter(self) -> u32 {
        if self.is_memory_hard() { 30 } else { 500 }
    }
}

/// Controls how the solver's `counter` value is encoded and appended to `nonce` bytes
/// before feeding the resulting password buffer into the KDF.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CounterMode {
    /// Appends the 4-byte big-endian unsigned integer representation of `counter`
    /// (`counter.to_be_bytes()`, default for KDF PoW v2).
    #[default]
    #[serde(rename = "uint32")]
    Uint32,
    /// Appends the ASCII decimal digits of `counter` (for UTF-8 counter compatibility).
    #[serde(rename = "string")]
    String,
}

impl CounterMode {
    #[inline]
    pub(crate) const fn tag(self) -> u8 {
        match self {
            Self::Uint32 => 1,
            Self::String => 2,
        }
    }

    #[inline]
    pub(crate) const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(Self::Uint32),
            2 => Some(Self::String),
            _ => None,
        }
    }
}

/// Formats `n` as ASCII decimal into a 10-byte stack buffer without heap allocation.
#[inline]
fn format_u32_stack(mut n: u32, buf: &mut [u8; 10]) -> &[u8] {
    if n == 0 {
        buf[9] = b'0';
        return &buf[9..];
    }
    let mut i = 10;
    while n > 0 {
        i -= 1;
        buf[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    &buf[i..]
}

/// Writes `nonce_bytes || encoded_counter` into `buf`, reusing its allocation.
#[inline]
pub(crate) fn write_password_buf(
    nonce_bytes: &[u8],
    counter: u32,
    mode: CounterMode,
    buf: &mut Vec<u8>,
) {
    buf.clear();
    buf.extend_from_slice(nonce_bytes);
    match mode {
        CounterMode::Uint32 => buf.extend_from_slice(&counter.to_be_bytes()),
        CounterMode::String => {
            let mut dec = [0u8; 10];
            buf.extend_from_slice(format_u32_stack(counter, &mut dec));
        }
    }
}

/// Validates KDF cost, memory cost, parallelism, and output length against DoS bounds.
pub(crate) fn validate_kdf_params(
    alg: KdfAlgorithm,
    cost: u32,
    memory_cost: Option<u32>,
    parallelism: Option<u32>,
    key_length: usize,
) -> Result<(), CaptchaError> {
    if !(MIN_KEY_LENGTH..=MAX_KEY_LENGTH).contains(&key_length) || key_length > alg.max_key_length()
    {
        return Err(CaptchaError::InvalidParameter(
            "KDF key_length out of supported bounds",
        ));
    }

    match alg {
        KdfAlgorithm::Pbkdf2Sha256 | KdfAlgorithm::Pbkdf2Sha384 | KdfAlgorithm::Pbkdf2Sha512 => {
            if !(1..=PBKDF2_MAX_COST).contains(&cost) {
                return Err(CaptchaError::InvalidParameter(
                    "PBKDF2 cost out of allowed bounds",
                ));
            }
        }
        KdfAlgorithm::Sha256 | KdfAlgorithm::Sha384 | KdfAlgorithm::Sha512 => {
            if !(1..=SHA_MAX_COST).contains(&cost) {
                return Err(CaptchaError::InvalidParameter(
                    "SHA cost out of allowed bounds",
                ));
            }
        }
        #[cfg(feature = "pow-argon2")]
        KdfAlgorithm::Argon2id => {
            if !(ARGON2_MIN_COST..=ARGON2_MAX_COST).contains(&cost) {
                return Err(CaptchaError::InvalidParameter(
                    "Argon2id time cost out of allowed bounds",
                ));
            }
            let m = memory_cost.unwrap_or(16_384);
            let p = parallelism.unwrap_or(1);
            if !(ARGON2_MIN_MEMORY_KIB..=ARGON2_MAX_MEMORY_KIB).contains(&m)
                || !(ARGON2_MIN_PARALLELISM..=ARGON2_MAX_PARALLELISM).contains(&p)
                || m < p * 8
            {
                return Err(CaptchaError::InvalidParameter(
                    "Argon2id memory or parallelism out of allowed bounds",
                ));
            }
        }
        #[cfg(feature = "pow-scrypt")]
        KdfAlgorithm::Scrypt => {
            if !(SCRYPT_MIN_COST..=SCRYPT_MAX_COST).contains(&cost) || !cost.is_power_of_two() {
                return Err(CaptchaError::InvalidParameter(
                    "Scrypt cost must be a power of 2 in 1024..=65536",
                ));
            }
            let r = memory_cost.unwrap_or(8);
            let p = parallelism.unwrap_or(1);
            if !(SCRYPT_MIN_R..=SCRYPT_MAX_R).contains(&r)
                || !(SCRYPT_MIN_P..=SCRYPT_MAX_P).contains(&p)
            {
                return Err(CaptchaError::InvalidParameter(
                    "Scrypt r or p parameter out of allowed bounds",
                ));
            }
        }
    }

    #[cfg(not(all(feature = "pow-argon2", feature = "pow-scrypt")))]
    let _ = (memory_cost, parallelism);

    Ok(())
}

/// Derives a raw key using the selected KDF algorithm after enforcing DoS bounds.
pub(crate) fn derive_key(
    alg: KdfAlgorithm,
    salt: &[u8],
    password: &[u8],
    cost: u32,
    memory_cost: Option<u32>,
    parallelism: Option<u32>,
    key_length: usize,
) -> Result<Vec<u8>, CaptchaError> {
    validate_kdf_params(alg, cost, memory_cost, parallelism, key_length)?;

    match alg {
        KdfAlgorithm::Pbkdf2Sha256 => pbkdf2_sha256(salt, password, cost, key_length),
        KdfAlgorithm::Pbkdf2Sha384 => pbkdf2_sha384(salt, password, cost, key_length),
        KdfAlgorithm::Pbkdf2Sha512 => pbkdf2_sha512(salt, password, cost, key_length),
        KdfAlgorithm::Sha256 => {
            let mut h = Sha256::new();
            h.update(salt);
            h.update(password);
            let mut digest = h.finalize();
            for _ in 1..cost {
                digest = Sha256::digest(digest);
            }
            Ok(digest[..key_length].to_vec())
        }
        KdfAlgorithm::Sha384 => {
            let mut h = Sha384::new();
            h.update(salt);
            h.update(password);
            let mut digest = h.finalize();
            for _ in 1..cost {
                digest = Sha384::digest(digest);
            }
            Ok(digest[..key_length].to_vec())
        }
        KdfAlgorithm::Sha512 => {
            let mut h = Sha512::new();
            h.update(salt);
            h.update(password);
            let mut digest = h.finalize();
            for _ in 1..cost {
                digest = Sha512::digest(digest);
            }
            Ok(digest[..key_length].to_vec())
        }
        #[cfg(feature = "pow-argon2")]
        KdfAlgorithm::Argon2id => {
            let m_cost = memory_cost.unwrap_or(16_384);
            let p_cost = parallelism.unwrap_or(1);
            let params = argon2::Params::new(m_cost, cost, p_cost, Some(key_length))
                .map_err(|_| CaptchaError::InvalidParameter("invalid Argon2id parameters"))?;
            let ctx =
                argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
            let mut out = vec![0u8; key_length];
            ctx.hash_password_into(password, salt, &mut out)
                .map_err(|_| CaptchaError::InvalidParameter("Argon2id derivation failed"))?;
            Ok(out)
        }
        #[cfg(feature = "pow-scrypt")]
        KdfAlgorithm::Scrypt => {
            let log_n = cost.trailing_zeros() as u8;
            let r = memory_cost.unwrap_or(8);
            let p = parallelism.unwrap_or(1);
            let params = scrypt::Params::new(log_n, r, p, key_length)
                .map_err(|_| CaptchaError::InvalidParameter("invalid Scrypt parameters"))?;
            let mut out = vec![0u8; key_length];
            scrypt::scrypt(password, salt, &params, &mut out)
                .map_err(|_| CaptchaError::InvalidParameter("Scrypt derivation failed"))?;
            Ok(out)
        }
    }
}

macro_rules! pbkdf2_impl {
    ($fn_name:ident, $hash:ty) => {
        fn $fn_name(
            salt: &[u8],
            password: &[u8],
            cost: u32,
            key_length: usize,
        ) -> Result<Vec<u8>, CaptchaError> {
            // Precomputes HMAC ipad/opad states once for the password across all rounds.
            let prf = Hmac::<$hash>::new_from_slice(password)
                .map_err(|_| CaptchaError::InvalidParameter("invalid HMAC password"))?;
            let mut out = Vec::with_capacity(key_length);
            let mut block_idx: u32 = 1;

            while out.len() < key_length {
                let mut mac = prf.clone();
                mac.update(salt);
                mac.update(&block_idx.to_be_bytes());
                let mut u = mac.finalize().into_bytes();
                let mut t = u;

                for _ in 1..cost {
                    let mut iter_mac = prf.clone();
                    iter_mac.update(&u);
                    u = iter_mac.finalize().into_bytes();
                    for (tb, ub) in t.iter_mut().zip(u.iter()) {
                        *tb ^= *ub;
                    }
                }

                let take = (key_length - out.len()).min(t.len());
                out.extend_from_slice(&t[..take]);
                block_idx = block_idx.saturating_add(1);
            }

            Ok(out)
        }
    };
}

pbkdf2_impl!(pbkdf2_sha256, Sha256);
pbkdf2_impl!(pbkdf2_sha384, Sha384);
pbkdf2_impl!(pbkdf2_sha512, Sha512);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pow::hex_encode;

    #[test]
    fn pbkdf2_hmac_sha256_rfc6070_known_vectors() {
        // Test vectors verified against PBKDF2-HMAC-SHA256 ("password", "salt", c=1 and c=2)
        let dk1 = derive_key(
            KdfAlgorithm::Pbkdf2Sha256,
            b"salt",
            b"password",
            1,
            None,
            None,
            32,
        )
        .unwrap();
        assert_eq!(
            hex_encode(&dk1),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );

        let dk2 = derive_key(
            KdfAlgorithm::Pbkdf2Sha256,
            b"salt",
            b"password",
            2,
            None,
            None,
            32,
        )
        .unwrap();
        assert_eq!(
            hex_encode(&dk2),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );

        // Multi-block key length (48 bytes > 32-byte SHA-256 block)
        let dk48 = derive_key(
            KdfAlgorithm::Pbkdf2Sha256,
            b"salt",
            b"password",
            1,
            None,
            None,
            48,
        )
        .unwrap();
        assert_eq!(dk48.len(), 48);
        assert_eq!(&dk48[..32], dk1.as_slice());
    }

    #[test]
    fn iterative_sha_derivation_and_dos_bounds() {
        let dk1 = derive_key(KdfAlgorithm::Sha256, b"s", b"p", 1, None, None, 16).unwrap();
        let expected_r1 = Sha256::digest(b"sp");
        assert_eq!(dk1.as_slice(), &expected_r1[..16]);

        let dk2 = derive_key(KdfAlgorithm::Sha256, b"s", b"p", 2, None, None, 32).unwrap();
        let expected_r2 = Sha256::digest(expected_r1);
        assert_eq!(dk2.as_slice(), expected_r2.as_slice());

        // Reject out-of-bounds costs and key lengths
        assert!(
            derive_key(KdfAlgorithm::Sha256, b"s", b"p", 1, None, None, 48).is_err(),
            "SHA-256 cannot output 48 bytes"
        );
        assert!(derive_key(KdfAlgorithm::Pbkdf2Sha256, b"s", b"p", 0, None, None, 32).is_err());
        assert!(
            derive_key(
                KdfAlgorithm::Pbkdf2Sha256,
                b"s",
                b"p",
                PBKDF2_MAX_COST + 1,
                None,
                None,
                32
            )
            .is_err()
        );
    }

    #[test]
    #[cfg(feature = "pow-argon2")]
    fn argon2id_derives_and_enforces_dos_bounds() {
        let dk = derive_key(
            KdfAlgorithm::Argon2id,
            b"0123456789abcdef",
            b"password",
            1,
            Some(1024),
            Some(1),
            32,
        )
        .unwrap();
        assert_eq!(dk.len(), 32);

        // Exceeding 64 MiB KiB or cost > 10 must be rejected
        assert!(
            derive_key(
                KdfAlgorithm::Argon2id,
                b"0123456789abcdef",
                b"password",
                1,
                Some(ARGON2_MAX_MEMORY_KIB + 1),
                Some(1),
                32,
            )
            .is_err()
        );
        assert!(
            derive_key(
                KdfAlgorithm::Argon2id,
                b"0123456789abcdef",
                b"password",
                ARGON2_MAX_COST + 1,
                Some(1024),
                Some(1),
                32,
            )
            .is_err()
        );
    }

    #[test]
    #[cfg(feature = "pow-scrypt")]
    fn scrypt_derives_and_enforces_dos_bounds() {
        let dk = derive_key(
            KdfAlgorithm::Scrypt,
            b"0123456789abcdef",
            b"password",
            1024,
            Some(1),
            Some(1),
            32,
        )
        .unwrap();
        assert_eq!(dk.len(), 32);

        // Non-power-of-two or excessive cost must be rejected
        assert!(
            derive_key(
                KdfAlgorithm::Scrypt,
                b"0123456789abcdef",
                b"password",
                1025,
                Some(1),
                Some(1),
                32,
            )
            .is_err()
        );
        assert!(
            derive_key(
                KdfAlgorithm::Scrypt,
                b"0123456789abcdef",
                b"password",
                SCRYPT_MAX_COST * 2,
                Some(1),
                Some(1),
                32,
            )
            .is_err()
        );
    }
}
