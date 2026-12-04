use crate::core::replay::now_unix_secs;
use crate::core::secret::SecretKey;
use crate::error::{CaptchaError, VerifyError};
use crate::token::{TokenCodec, TokenPayload};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

const WIRE_PREFIX: &str = "v1";
const OUTER_KEY_DOMAIN: &[u8] = b"captcha-rs:token:hmac-outer:v1\0";
const MIN_BODY_LEN: usize = 8 + 16 + 2; // exp + jti + domain_len

/// Default pure-Rust, zero-`ring`, WASM-ready HMAC-SHA256 [`TokenCodec`].
///
/// Wire format:
/// `v1.<base64url(exp_u64_be || jti_16 || dom_len_u16_be || domain || sealed)>.<base64url(hmac_sha256)>`
#[derive(Debug, Clone, Copy, Default)]
pub struct HmacTokenCodec;

impl HmacTokenCodec {
    /// Creates a new [`HmacTokenCodec`].
    pub const fn new() -> Self {
        Self
    }
}

impl TokenCodec for HmacTokenCodec {
    fn encode(
        &self,
        key: &SecretKey,
        domain: &str,
        exp: u64,
        jti: &[u8; 16],
        sealed: &[u8],
    ) -> Result<String, CaptchaError> {
        let dom_bytes = domain.as_bytes();
        let dom_len = u16::try_from(dom_bytes.len())
            .map_err(|_| CaptchaError::InvalidParameter("engine domain exceeds 65535 bytes"))?;

        let mut body = Vec::with_capacity(MIN_BODY_LEN + dom_bytes.len() + sealed.len());
        body.extend_from_slice(&exp.to_be_bytes());
        body.extend_from_slice(jti);
        body.extend_from_slice(&dom_len.to_be_bytes());
        body.extend_from_slice(dom_bytes);
        body.extend_from_slice(sealed);

        let sig = compute_outer_mac(key.as_bytes(), &body);

        Ok(format!(
            "{WIRE_PREFIX}.{}.{}",
            URL_SAFE_NO_PAD.encode(&body),
            URL_SAFE_NO_PAD.encode(sig),
        ))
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
        let mut parts = token.split('.');
        let prefix = parts.next().ok_or(VerifyError::InvalidToken)?;
        let body_b64 = parts.next().ok_or(VerifyError::InvalidToken)?;
        let sig_b64 = parts.next().ok_or(VerifyError::InvalidToken)?;
        if prefix != WIRE_PREFIX || parts.next().is_some() {
            return Err(VerifyError::InvalidToken);
        }

        let body = URL_SAFE_NO_PAD
            .decode(body_b64)
            .map_err(|_| VerifyError::InvalidToken)?;
        let sig = URL_SAFE_NO_PAD
            .decode(sig_b64)
            .map_err(|_| VerifyError::InvalidToken)?;

        if body.len() < MIN_BODY_LEN || sig.len() != 32 {
            return Err(VerifyError::MalformedPayload);
        }

        // Authenticate outer MAC before inspecting claims
        let expected_sig = compute_outer_mac(key.as_bytes(), &body);
        if !bool::from(sig.as_slice().ct_eq(&expected_sig)) {
            return Err(VerifyError::InvalidSignature);
        }

        let exp = u64::from_be_bytes(body[0..8].try_into().unwrap());
        let jti: [u8; 16] = body[8..24].try_into().unwrap();
        let dom_len = u16::from_be_bytes(body[24..26].try_into().unwrap()) as usize;

        if body.len() < MIN_BODY_LEN + dom_len {
            return Err(VerifyError::MalformedPayload);
        }

        let dom_slice = &body[MIN_BODY_LEN..MIN_BODY_LEN + dom_len];
        let domain = std::str::from_utf8(dom_slice).map_err(|_| VerifyError::MalformedPayload)?;
        if domain != expected_domain {
            return Err(VerifyError::DomainMismatch);
        }

        if now_unix > exp.saturating_add(leeway_secs) {
            return Err(VerifyError::Expired);
        }

        let sealed = body[MIN_BODY_LEN + dom_len..].to_vec();
        Ok(TokenPayload { exp, jti, sealed })
    }
}

fn compute_outer_mac(secret: &[u8], body: &[u8]) -> [u8; 32] {
    let mut kdf = Sha256::new();
    kdf.update(OUTER_KEY_DOMAIN);
    kdf.update(secret);
    let derived = kdf.finalize();

    let mut mac = HmacSha256::new_from_slice(&derived).expect("HMAC accepts any key length");
    mac.update(body);
    mac.finalize().into_bytes().into()
}
