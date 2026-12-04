use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{Ordering, compiler_fence};

/// Internal owned byte buffer wiped on drop using safe Rust barriers.
struct SecretBytes(Box<[u8]>);

impl Drop for SecretBytes {
    fn drop(&mut self) {
        for byte in &mut self.0 {
            *byte = 0;
        }
        std::hint::black_box(&self.0);
        compiler_fence(Ordering::SeqCst);
    }
}

/// A cheaply cloneable secret key wrapper that redacts its bytes in [`fmt::Debug`]
/// and wipes its backing buffer when the last clone is dropped.
#[derive(Clone)]
pub struct SecretKey(Arc<SecretBytes>);

impl SecretKey {
    /// Creates a new [`SecretKey`] from any byte-slice-like input.
    pub fn new(bytes: impl AsRef<[u8]>) -> Self {
        Self(Arc::new(SecretBytes(bytes.as_ref().into())))
    }

    /// Exposes the raw secret key bytes.
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0.0
    }

    /// Returns the length of this secret key in bytes.
    #[inline]
    pub fn len(&self) -> usize {
        self.0.0.len()
    }

    /// Returns `true` if this secret key has zero length.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.0.is_empty()
    }
}

impl fmt::Debug for SecretKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretKey([REDACTED])")
    }
}

impl From<&str> for SecretKey {
    fn from(s: &str) -> Self {
        Self::new(s.as_bytes())
    }
}

impl From<String> for SecretKey {
    fn from(s: String) -> Self {
        Self::new(s.as_bytes())
    }
}

impl From<&[u8]> for SecretKey {
    fn from(b: &[u8]) -> Self {
        Self::new(b)
    }
}

impl From<Vec<u8>> for SecretKey {
    fn from(b: Vec<u8>) -> Self {
        Self(Arc::new(SecretBytes(b.into_boxed_slice())))
    }
}
