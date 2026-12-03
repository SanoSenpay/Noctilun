use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ActionType {
    ChatMessage,
    ChatHistory,
    PollOrders,
    PollChats,
    RaiseLots,
    GeneralHttp,
}

#[derive(Debug, Clone)]
pub struct BucketConfig {
    pub capacity: f64,
    pub refill_rate_per_sec: f64,
    pub min_interval: Duration,
}

impl BucketConfig {
    pub fn for_action(action: ActionType) -> Self {
        match action {
            ActionType::ChatMessage => Self {
                capacity: 2.0,
                refill_rate_per_sec: 1.0 / 3.0,
                min_interval: Duration::from_millis(2000),
            },
            ActionType::ChatHistory => Self {
                capacity: 10.0,
                refill_rate_per_sec: 2.0,
                min_interval: Duration::from_millis(300),
            },
            ActionType::PollOrders => Self {
                capacity: 2.0,
                refill_rate_per_sec: 1.0 / 8.0,
                min_interval: Duration::from_millis(5000),
            },
            ActionType::PollChats => Self {
                capacity: 4.0,
                refill_rate_per_sec: 1.0 / 3.0,
                min_interval: Duration::from_millis(2000),
            },
            ActionType::RaiseLots => Self {
                capacity: 1.0,
                refill_rate_per_sec: 1.0 / 7200.0,
                min_interval: Duration::from_secs(7200),
            },
            ActionType::GeneralHttp => Self {
                capacity: 4.0,
                refill_rate_per_sec: 1.0 / 2.0,
                min_interval: Duration::from_millis(1000),
            },
        }
    }

    pub fn global() -> Self {
        Self {
            capacity: 10.0,
            refill_rate_per_sec: 4.0,
            min_interval: Duration::from_millis(200),
        }
    }
}

#[derive(Debug)]
pub struct TokenBucket {
    pub capacity: f64,
    pub tokens: f64,
    pub refill_rate_per_sec: f64,
    pub min_interval: Duration,
    pub last_refill: Instant,
    pub last_request: Option<Instant>,
}

impl TokenBucket {
    pub fn new(config: BucketConfig) -> Self {
        Self {
            capacity: config.capacity,
            tokens: config.capacity,
            refill_rate_per_sec: config.refill_rate_per_sec,
            min_interval: config.min_interval,
            last_refill: Instant::now(),
            last_request: None,
        }
    }

    /// Try to acquire 1 token. Returns Ok(()) on success, or Err(wait_duration).
    pub fn try_acquire(&mut self) -> Result<(), Duration> {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        self.last_refill = now;

        // Refill tokens
        self.tokens = (self.tokens + elapsed * self.refill_rate_per_sec).min(self.capacity);

        // Check minimum interval spacing
        if let Some(last_req) = self.last_request {
            if let Some(time_since) = now.checked_duration_since(last_req) {
                if time_since < self.min_interval {
                    let wait = self.min_interval - time_since;
                    return Err(wait);
                }
            }
        }

        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            self.last_request = Some(now);
            Ok(())
        } else {
            let missing = 1.0 - self.tokens;
            let wait_secs = if self.refill_rate_per_sec > 0.0 {
                missing / self.refill_rate_per_sec
            } else {
                1.0
            };
            Err(Duration::from_secs_f64(wait_secs))
        }
    }

    /// Returns the current number of available tokens after accounting for elapsed time.
    pub fn current_tokens(&mut self) -> f64 {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill).as_secs_f64();
        self.last_refill = now;
        self.tokens = (self.tokens + elapsed * self.refill_rate_per_sec).min(self.capacity);
        self.tokens
    }
}

/// Hierarchical rate limiter managing global and per-account action token buckets.
pub struct TokenBucketRateLimiter {
    global_bucket: Mutex<TokenBucket>,
    account_buckets: Mutex<HashMap<(String, ActionType), TokenBucket>>,
}

impl Default for TokenBucketRateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl TokenBucketRateLimiter {
    pub fn new() -> Self {
        Self {
            global_bucket: Mutex::new(TokenBucket::new(BucketConfig::global())),
            account_buckets: Mutex::new(HashMap::new()),
        }
    }

    /// Attempt to acquire 1 token across both global and per-account buckets without waiting.
    /// Returns Ok(()) on immediate acquisition, or Err(wait_duration) needed.
    pub async fn try_acquire(&self, account_key: &str, action: ActionType) -> Result<(), Duration> {
        let mut global = self.global_bucket.lock().await;
        let mut accounts = self.account_buckets.lock().await;
        let bucket = accounts
            .entry((account_key.to_string(), action))
            .or_insert_with(|| TokenBucket::new(BucketConfig::for_action(action)));

        // Check account bucket first
        let prev_last_request = bucket.last_request;
        let account_res = bucket.try_acquire();
        if let Err(wait) = account_res {
            return Err(wait);
        }

        // Now check global bucket
        match global.try_acquire() {
            Ok(()) => Ok(()),
            Err(wait) => {
                // Refund account token and restore previous last_request since global failed
                bucket.tokens = (bucket.tokens + 1.0).min(bucket.capacity);
                bucket.last_request = prev_last_request;
                Err(wait)
            }
        }
    }

    /// Fail-open acquisition for interactive user actions that will proceed immediately
    /// even if throttled. Consumes from the account bucket for accurate accounting
    /// and returns Err(wait) if either bucket would have delayed the call.
    pub async fn try_acquire_fail_open(&self, account_key: &str, action: ActionType) -> Result<(), Duration> {
        let mut global = self.global_bucket.lock().await;
        let mut accounts = self.account_buckets.lock().await;
        let bucket = accounts
            .entry((account_key.to_string(), action))
            .or_insert_with(|| TokenBucket::new(BucketConfig::for_action(action)));

        let account_res = bucket.try_acquire();
        if account_res.is_err() {
            bucket.tokens = (bucket.tokens - 1.0).max(0.0);
            bucket.last_request = Some(Instant::now());
        }
        let global_res = global.try_acquire();
        account_res.and(global_res)
    }

    /// Paces the caller by sleeping until both global and account tokens are acquired.
    /// Returns the total duration waited.
    pub async fn acquire(&self, account_key: &str, action: ActionType) -> Duration {
        let start = Instant::now();
        loop {
            match self.try_acquire(account_key, action).await {
                Ok(()) => break,
                Err(wait) => {
                    tokio::time::sleep(wait).await;
                }
            }
        }
        start.elapsed()
    }

    /// Get current token counts for diagnostics and MCP status endpoints.
    pub async fn get_available_tokens(&self, account_key: &str, action: ActionType) -> (f64, f64) {
        let mut global = self.global_bucket.lock().await;
        let mut accounts = self.account_buckets.lock().await;
        let global_tokens = global.current_tokens();
        let bucket = accounts
            .entry((account_key.to_string(), action))
            .or_insert_with(|| TokenBucket::new(BucketConfig::for_action(action)));
        let account_tokens = bucket.current_tokens();
        (global_tokens, account_tokens)
    }
}
