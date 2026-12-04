use crate::error::VerifyError;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Boxed `Send` future returned by [`AsyncReplayStore::consume_async`].
///
/// Requires zero async runtime or proc-macro dependencies.
pub type ReplayFuture<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

/// Fallible boxed `Send` future returned by [`AsyncReplayStore::try_consume_async`].
///
/// Distinguishes backend failures (`Err`) from genuine token replays (`Ok(false)`).
pub type ReplayResultFuture<'a> = Pin<Box<dyn Future<Output = Result<bool, String>> + Send + 'a>>;

/// Synchronous single-use replay protection store.
///
/// Implement this for embedded or local stores, or use the built-in [`InMemoryReplayStore`].
pub trait ReplayStore: Send + Sync {
    /// Atomically marks `token_id` as used until `expires_at_unix`.
    ///
    /// Returns `true` on first use (allowed) or `false` if already consumed (replay detected).
    fn consume(&self, token_id: &str, expires_at_unix: u64) -> bool;

    /// Fallible variant of [`ReplayStore::consume`] that distinguishes store/capacity errors
    /// (`Err`) from genuine replays (`Ok(false)`).
    ///
    /// Defaults to delegating to [`ReplayStore::consume`].
    fn try_consume(&self, token_id: &str, expires_at_unix: u64) -> Result<bool, String> {
        Ok(self.consume(token_id, expires_at_unix))
    }

    /// Timestamp-explicit variant of [`ReplayStore::try_consume`] for deterministic testing
    /// and `wasm32-unknown-unknown` targets where `SystemTime::now()` is unavailable.
    ///
    /// Defaults to delegating to [`ReplayStore::try_consume`].
    fn try_consume_at(
        &self,
        token_id: &str,
        expires_at_unix: u64,
        now_unix: u64,
    ) -> Result<bool, String> {
        let _ = now_unix;
        self.try_consume(token_id, expires_at_unix)
    }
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

    /// Fallible variant of [`AsyncReplayStore::consume_async`] that distinguishes backend
    /// outages (`Err`) from genuine token replays (`Ok(false)`).
    ///
    /// Override this in distributed backends (e.g., Redis/SQL) so outages surface as
    /// [`VerifyError::ReplayStoreError`] (HTTP 503) instead of [`VerifyError::Replayed`] (HTTP 409).
    fn try_consume_async<'a>(
        &'a self,
        token_id: &'a str,
        expires_at_unix: u64,
    ) -> ReplayResultFuture<'a> {
        let fut = self.consume_async(token_id, expires_at_unix);
        Box::pin(async move { Ok(fut.await) })
    }

    /// Timestamp-explicit variant of [`AsyncReplayStore::try_consume_async`] for deterministic
    /// testing and `wasm32-unknown-unknown` targets.
    ///
    /// Defaults to delegating to [`AsyncReplayStore::try_consume_async`].
    fn try_consume_at_async<'a>(
        &'a self,
        token_id: &'a str,
        expires_at_unix: u64,
        now_unix: u64,
    ) -> ReplayResultFuture<'a> {
        let _ = now_unix;
        self.try_consume_async(token_id, expires_at_unix)
    }
}

#[derive(Debug)]
struct StoreInner {
    entries: HashMap<String, u64>,
    expiry_heap: BinaryHeap<Reverse<(u64, String)>>,
}

impl StoreInner {
    fn new(initial_cap: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(initial_cap),
            expiry_heap: BinaryHeap::with_capacity(initial_cap),
        }
    }

    /// Removes all entries whose expiration timestamp is strictly `< now_unix` in amortized `O(k log n)`.
    fn purge_expired(&mut self, now_unix: u64) {
        while let Some(Reverse((exp, _))) = self.expiry_heap.peek() {
            if *exp >= now_unix {
                break;
            }
            if let Some(Reverse((exp, key))) = self.expiry_heap.pop()
                && self.entries.get(&key).copied() == Some(exp)
            {
                self.entries.remove(&key);
            }
        }
    }
}

/// Thread-safe, bounded in-memory replay store with `O(log n)` min-heap TTL eviction
/// and fail-closed capacity protection.
///
/// Unlike LRU/evicting caches, `InMemoryReplayStore` **never** evicts live, unexpired
/// token IDs when full (which would allow an attacker to un-burn used tokens under flood).
/// Instead, it purges all expired entries first and fails closed with
/// [`VerifyError::ReplayStoreError`] if live entries fill `max_entries`.
///
/// Cheaply cloneable via internal `Arc`. Implements both [`ReplayStore`] and [`AsyncReplayStore`].
#[derive(Debug, Clone)]
pub struct InMemoryReplayStore {
    inner: Arc<Mutex<StoreInner>>,
    max_entries: usize,
}

impl InMemoryReplayStore {
    /// Creates a store capped at `max_entries` live token IDs (minimum `16`) to prevent
    /// unbounded memory growth under traffic spikes.
    pub fn new(max_entries: usize) -> Self {
        let cap = max_entries.max(16);
        Self {
            inner: Arc::new(Mutex::new(StoreInner::new(cap.min(4096)))),
            max_entries: cap,
        }
    }

    /// Removes all entries whose expiration timestamp is strictly before the current system time.
    pub fn purge_expired(&self) {
        let Ok(now) = now_unix_secs() else {
            return;
        };
        self.purge_expired_at(now);
    }

    /// Removes all entries whose expiration timestamp is strictly before `now_unix`.
    ///
    /// Useful for deterministic tests and `wasm32-unknown-unknown` targets with an external clock.
    pub fn purge_expired_at(&self, now_unix: u64) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.purge_expired(now_unix);
        }
    }

    /// Atomically marks `token_id` as used until `expires_at_unix` relative to `now_unix`.
    ///
    /// Returns:
    /// - `Ok(true)` on first use (recorded)
    /// - `Ok(false)` if `token_id` was already consumed and has not expired (replay)
    /// - `Err(_)` if the store is full of unexpired entries (fail closed) or poisoned
    pub fn consume_at(
        &self,
        token_id: &str,
        expires_at_unix: u64,
        now_unix: u64,
    ) -> Result<bool, String> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| "in-memory replay store lock poisoned".to_owned())?;

        if let Some(&existing_exp) = guard.entries.get(token_id) {
            if existing_exp >= now_unix {
                return Ok(false);
            }
            // Existing entry is strictly expired; remove stale record before re-inserting.
            guard.entries.remove(token_id);
        }

        if guard.entries.len() >= self.max_entries {
            guard.purge_expired(now_unix);
            if guard.entries.len() >= self.max_entries {
                return Err(format!(
                    "in-memory replay store capacity ({}) exhausted by unexpired tokens",
                    self.max_entries
                ));
            }
        }

        let owned = token_id.to_owned();
        guard.entries.insert(owned.clone(), expires_at_unix);
        guard.expiry_heap.push(Reverse((expires_at_unix, owned)));
        Ok(true)
    }

    /// Returns the number of currently tracked token IDs.
    pub fn len(&self) -> usize {
        self.inner.lock().map(|m| m.entries.len()).unwrap_or(0)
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
        self.try_consume(token_id, expires_at_unix).unwrap_or(false)
    }

    fn try_consume(&self, token_id: &str, expires_at_unix: u64) -> Result<bool, String> {
        let now = now_unix_secs().map_err(|_| "system clock is before UNIX_EPOCH".to_owned())?;
        self.consume_at(token_id, expires_at_unix, now)
    }

    fn try_consume_at(
        &self,
        token_id: &str,
        expires_at_unix: u64,
        now_unix: u64,
    ) -> Result<bool, String> {
        self.consume_at(token_id, expires_at_unix, now_unix)
    }
}

impl AsyncReplayStore for InMemoryReplayStore {
    fn consume_async<'a>(&'a self, token_id: &'a str, expires_at_unix: u64) -> ReplayFuture<'a> {
        let ok = self.consume(token_id, expires_at_unix);
        Box::pin(async move { ok })
    }

    fn try_consume_async<'a>(
        &'a self,
        token_id: &'a str,
        expires_at_unix: u64,
    ) -> ReplayResultFuture<'a> {
        let res = self.try_consume(token_id, expires_at_unix);
        Box::pin(async move { res })
    }

    fn try_consume_at_async<'a>(
        &'a self,
        token_id: &'a str,
        expires_at_unix: u64,
        now_unix: u64,
    ) -> ReplayResultFuture<'a> {
        let res = self.consume_at(token_id, expires_at_unix, now_unix);
        Box::pin(async move { res })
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
