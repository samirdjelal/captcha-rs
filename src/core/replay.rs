use crate::error::VerifyError;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Boxed `Send` future returned by [`AsyncReplayStore::consume_async`].
///
/// Requires zero async runtime or proc-macro dependencies.
pub type ReplayFuture<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

/// Synchronous single-use replay protection store.
///
/// Implement this for embedded or local stores, or use the built-in [`InMemoryReplayStore`].
pub trait ReplayStore: Send + Sync {
    /// Atomically marks `token_id` as used until `expires_at_unix`.
    ///
    /// Returns `true` on first use (allowed) or `false` if already consumed (replay detected).
    fn consume(&self, token_id: &str, expires_at_unix: u64) -> bool;
}

/// Asynchronous single-use replay protection store for distributed backends (Redis, PostgreSQL, etc.).
///
/// [`InMemoryReplayStore`] also implements this trait so tests and single-node apps can share
/// async verification code paths seamlessly.
pub trait AsyncReplayStore: Send + Sync {
    /// Atomically marks `token_id` as used until `expires_at_unix`.
    ///
    /// Returns `true` on first use (allowed) or `false` if already consumed (replay detected).
    fn consume_async<'a>(&'a self, token_id: &'a str, expires_at_unix: u64) -> ReplayFuture<'a>;
}

/// Thread-safe, bounded in-memory replay store with automatic TTL eviction.
///
/// Cheaply cloneable via internal `Arc`. Implements both [`ReplayStore`] and [`AsyncReplayStore`].
#[derive(Debug, Clone)]
pub struct InMemoryReplayStore {
    inner: Arc<Mutex<HashMap<String, u64>>>,
    max_entries: usize,
}

impl InMemoryReplayStore {
    /// Creates a store capped at `max_entries` active token IDs (minimum `16`) to prevent
    /// unbounded memory growth under traffic spikes.
    pub fn new(max_entries: usize) -> Self {
        let cap = max_entries.max(16);
        Self {
            inner: Arc::new(Mutex::new(HashMap::with_capacity(cap.min(4096)))),
            max_entries: cap,
        }
    }

    /// Removes all entries whose expiration timestamp is in the past.
    pub fn purge_expired(&self) {
        let Ok(now) = now_unix_secs() else {
            return;
        };
        if let Ok(mut map) = self.inner.lock() {
            map.retain(|_, exp| *exp > now);
        }
    }

    /// Returns the number of currently tracked token IDs.
    pub fn len(&self) -> usize {
        self.inner.lock().map(|m| m.len()).unwrap_or(0)
    }

    /// Returns `true` when no token IDs are currently tracked.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for InMemoryReplayStore {
    fn default() -> Self {
        Self::new(100_000)
    }
}

impl ReplayStore for InMemoryReplayStore {
    fn consume(&self, token_id: &str, expires_at_unix: u64) -> bool {
        let now = now_unix_secs().unwrap_or(0);
        let Ok(mut map) = self.inner.lock() else {
            return false;
        };

        if let Some(&existing_exp) = map.get(token_id)
            && existing_exp > now
        {
            return false;
        }

        if map.len() >= self.max_entries {
            map.retain(|_, exp| *exp > now);
            if map.len() >= self.max_entries
                && let Some(oldest_key) = map
                    .iter()
                    .min_by_key(|(_, exp)| *exp)
                    .map(|(k, _)| k.clone())
            {
                map.remove(&oldest_key);
            }
        }

        map.insert(token_id.to_owned(), expires_at_unix);
        true
    }
}

impl AsyncReplayStore for InMemoryReplayStore {
    fn consume_async<'a>(&'a self, token_id: &'a str, expires_at_unix: u64) -> ReplayFuture<'a> {
        let ok = self.consume(token_id, expires_at_unix);
        Box::pin(async move { ok })
    }
}

/// Returns the current Unix timestamp in seconds without panicking.
#[inline]
pub(crate) fn now_unix_secs() -> Result<u64, VerifyError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| VerifyError::ClockError)
}
