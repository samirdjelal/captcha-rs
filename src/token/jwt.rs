use crate::core::replay::now_unix_secs;
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
use crate::token::{TokenCodec, TokenPayload};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const JWT_SIGNING_DOMAIN: &[u8] = b"captcha-rs:token:jwt-sign:v1\0";

#[derive(Debug, Serialize, Deserialize)]
struct JwtClaims {
    dom: String,
    exp: u64,
    jti: String,
    data: String,
}

/// Optional RFC 7519 HS256 JWT [`TokenCodec`] (enabled via the `jwt` Cargo feature).
///
/// Uses a domain-separated signing key derived from [`SecretKey`], strict configurable
/// expiration leeway (default `0`), and engine domain binding.
#[derive(Debug, Clone, Copy, Default)]
pub struct JwtTokenCodec;

impl JwtTokenCodec {
    /// Creates a new [`JwtTokenCodec`].
    pub const fn new() -> Self {
        Self
    }
}

impl TokenCodec for JwtTokenCodec {
    fn encode(
        &self,
        key: &SecretKey,
        domain: &str,
        exp: u64,
        jti: &[u8; 16],
        sealed: &[u8],
    ) -> Result<String, CaptchaError> {
        let signing_key = derive_jwt_key(key.as_bytes());
        let claims = JwtClaims {
            dom: domain.to_owned(),
            exp,
            jti: URL_SAFE_NO_PAD.encode(jti),
            data: URL_SAFE_NO_PAD.encode(sealed),
        };
        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(&signing_key),
        )
        .map_err(|e| CaptchaError::Encoding(e.to_string()))
    }

    fn decode(
        &self,
        key: &SecretKey,
        expected_domain: &str,
        token: &str,
        leeway_secs: u64,
    ) -> Result<TokenPayload, VerifyError> {
        let now = now_unix_secs()?;
        self.decode_at(key, expected_domain, token, leeway_secs, now)
    }

    fn decode_at(
        &self,
        key: &SecretKey,
        expected_domain: &str,
        token: &str,
        leeway_secs: u64,
        now_unix: u64,
    ) -> Result<TokenPayload, VerifyError> {
        let signing_key = derive_jwt_key(key.as_bytes());
        let mut validation = Validation::default();
        // Enforce exp deterministically against `now_unix` below
        validation.validate_exp = false;
        validation.leeway = 0;

        let token_data =
            decode::<JwtClaims>(token, &DecodingKey::from_secret(&signing_key), &validation)
                .map_err(|err| match err.kind() {
                    jsonwebtoken::errors::ErrorKind::InvalidSignature => {
                        VerifyError::InvalidSignature
                    }
                    _ => VerifyError::InvalidToken,
                })?;

        let claims = token_data.claims;
        if claims.dom != expected_domain {
            return Err(VerifyError::DomainMismatch);
        }

        if now_unix > claims.exp.saturating_add(leeway_secs) {
            return Err(VerifyError::Expired);
        }

        let jti_bytes = URL_SAFE_NO_PAD
            .decode(&claims.jti)
            .map_err(|_| VerifyError::MalformedPayload)?;
        let jti: [u8; 16] = jti_bytes
            .try_into()
            .map_err(|_| VerifyError::MalformedPayload)?;

        let sealed = URL_SAFE_NO_PAD
            .decode(&claims.data)
            .map_err(|_| VerifyError::MalformedPayload)?;

        Ok(TokenPayload {
            exp: claims.exp,
            jti,
            sealed,
        })
    }
}

fn derive_jwt_key(secret: &[u8]) -> [u8; 32] {
    let mut kdf = Sha256::new();
    kdf.update(JWT_SIGNING_DOMAIN);
    kdf.update(secret);
    kdf.finalize().into()
}
