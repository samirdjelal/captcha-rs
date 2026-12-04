//! Error types returned across `captcha-rs`.

use std::fmt;

/// Errors that can occur during CAPTCHA generation, font loading, or encoding.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptchaError {
    /// Provided font bytes could not be parsed as a valid TrueType/OpenType font.
    InvalidFont(String),
    /// A font pool was constructed with zero fonts.
    EmptyFontPool,
    /// Encoding an image, token, SVG, or WAV payload failed.
    Encoding(String),
    /// An I/O error occurred (e.g., saving output to disk).
    Io(String),
    /// The requested output format is not enabled via Cargo features.
    UnsupportedFormat(&'static str),
    /// A caller supplied an invalid parameter.
    InvalidParameter(&'static str),
    /// The system clock returned a timestamp prior to the Unix epoch.
    ClockError,
}

impl fmt::Display for CaptchaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFont(msg) => write!(f, "invalid font data: {msg}"),
            Self::EmptyFontPool => write!(f, "font pool must contain at least one font"),
            Self::Encoding(msg) => write!(f, "encoding failed: {msg}"),
            Self::Io(msg) => write!(f, "I/O error: {msg}"),
            Self::UnsupportedFormat(name) => {
                write!(f, "output format '{name}' is not enabled in Cargo features")
            }
            Self::InvalidParameter(msg) => write!(f, "invalid parameter: {msg}"),
            Self::ClockError => write!(f, "system clock is before UNIX_EPOCH"),
        }
    }
}

impl std::error::Error for CaptchaError {}

impl From<std::io::Error> for CaptchaError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

/// Errors returned during CAPTCHA, Proof-of-Work, or interactive puzzle verification.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyError {
    /// The token could not be parsed or decoded.
    InvalidToken,
    /// The cryptographic signature or MAC did not match.
    InvalidSignature,
    /// The token was issued for a different CAPTCHA engine domain.
    DomainMismatch,
    /// The challenge has passed its expiration timestamp.
    Expired,
    /// The challenge token was already consumed (replay detected).
    Replayed,
    /// The provided solution did not match the expected answer or tolerance.
    WrongSolution,
    /// The payload inside the token was structurally invalid.
    MalformedPayload,
    /// The system clock returned a timestamp prior to the Unix epoch.
    ClockError,
    /// The configured replay store failed (e.g., capacity exhausted or backend unavailable).
    ReplayStoreError(String),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidToken => write!(f, "invalid token"),
            Self::InvalidSignature => write!(f, "invalid signature"),
            Self::DomainMismatch => write!(f, "token belongs to a different challenge engine"),
            Self::Expired => write!(f, "challenge expired"),
            Self::Replayed => write!(f, "challenge token already used"),
            Self::WrongSolution => write!(f, "incorrect solution"),
            Self::MalformedPayload => write!(f, "malformed token payload"),
            Self::ClockError => write!(f, "system clock is before UNIX_EPOCH"),
            Self::ReplayStoreError(msg) => write!(f, "replay store error: {msg}"),
        }
    }
}

impl std::error::Error for VerifyError {}
