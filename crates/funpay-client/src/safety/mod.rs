pub mod anti_loop;
pub mod circuit;
pub mod jitter;
pub mod rate_limiter;
pub mod typing;
pub mod waf;

pub use anti_loop::AntiLoopSuppressor;
pub use circuit::{CircuitBreaker, CircuitState, CircuitStateSnapshot};
pub use jitter::GaussianJitter;
pub use rate_limiter::{ActionType, BucketConfig, TokenBucket, TokenBucketRateLimiter};
pub use typing::TypingSimulator;
pub use waf::{ChallengeType, WafInspector};

use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;

/// Safety error conditions emitted by FunPay guardrail engines.
#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum SafetyError {
    #[error("Circuit breaker is OPEN ({reason}). Operations suspended for {remaining_secs}s")]
    CircuitBreakerOpen {
        reason: String,
        remaining_secs: u64,
    },

    #[error("Duplicate message suppressed for chat {chat_id}: sent {occurrences} times within {window_secs}s window")]
    DuplicateMessageSuppressed {
        chat_id: String,
        occurrences: usize,
        window_secs: u64,
    },

    #[error("Max consecutive automated replies ({consecutive_count}) reached for chat {chat_id} without buyer response")]
    MaxConsecutiveRepliesExceeded {
        chat_id: String,
        consecutive_count: u32,
    },

    #[error("Rate limit exceeded for action {action:?}. Wait {wait_ms}ms")]
    RateLimitExceeded {
        action: ActionType,
        wait_ms: u64,
    },

    #[error("WAF or Captcha challenge detected: {0:?}")]
    WafChallengeDetected(ChallengeType),
}

/// Central configuration for all FunPay safety policies.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SafetyConfig {
    pub min_chat_delay_ms: u64,
    pub max_chat_jitter_ms: u64,
    pub human_typing_speed_cpm: u32,
    pub anti_loop_window_secs: u64,
    pub max_duplicate_messages: usize,
    pub max_consecutive_replies: u32,
    pub circuit_cooldown_secs: u64,
    pub circuit_failure_threshold: u32,
    pub enable_typing_delay: bool,
}

impl Default for SafetyConfig {
    fn default() -> Self {
        Self {
            min_chat_delay_ms: 1500,
            max_chat_jitter_ms: 500,
            human_typing_speed_cpm: 300,
            anti_loop_window_secs: 60,
            max_duplicate_messages: 2,
            max_consecutive_replies: 3,
            circuit_cooldown_secs: 180,
            circuit_failure_threshold: 5,
            enable_typing_delay: false,
        }
    }
}

impl SafetyConfig {
    /// Factory for test environments where zero network sleeps are desired.
    pub fn fast_test() -> Self {
        Self {
            min_chat_delay_ms: 0,
            max_chat_jitter_ms: 0,
            human_typing_speed_cpm: 300,
            anti_loop_window_secs: 60,
            max_duplicate_messages: 2,
            max_consecutive_replies: 3,
            circuit_cooldown_secs: 1,
            circuit_failure_threshold: 3,
            enable_typing_delay: false,
        }
    }
}

/// Unified FunPay Safety Guardrails engine coordinator.
#[derive(Clone)]
pub struct SafetyGuardrails {
    pub config: SafetyConfig,
    pub rate_limiter: Arc<TokenBucketRateLimiter>,
    pub jitter: Arc<GaussianJitter>,
    pub typing_sim: Arc<TypingSimulator>,
    pub anti_loop: Arc<AntiLoopSuppressor>,
    pub circuit_breaker: Arc<CircuitBreaker>,
}

impl Default for SafetyGuardrails {
    fn default() -> Self {
        Self::new(SafetyConfig::default())
    }
}

impl SafetyGuardrails {
    pub fn new(config: SafetyConfig) -> Self {
        let jitter = Arc::new(GaussianJitter::new());
        let typing_sim = Arc::new(TypingSimulator::with_jitter(
            (*jitter).clone(),
            config.human_typing_speed_cpm,
        ));
        let anti_loop = Arc::new(AntiLoopSuppressor::new(
            config.anti_loop_window_secs,
            config.max_duplicate_messages,
            config.max_consecutive_replies,
        ));
        let circuit_breaker = Arc::new(CircuitBreaker::new(
            config.circuit_cooldown_secs,
            config.circuit_failure_threshold,
        ));
        let rate_limiter = Arc::new(TokenBucketRateLimiter::new());

        Self {
            config,
            rate_limiter,
            jitter,
            typing_sim,
            anti_loop,
            circuit_breaker,
        }
    }

    /// Pre-flight gate check for outbound chat message.
    /// Returns the recommended typing delay duration if allowed.
    pub async fn pre_flight_chat(
        &self,
        account_key: &str,
        chat_id: &str,
        text: &str,
    ) -> Result<Duration, SafetyError> {
        // 1. Circuit Breaker Gate
        self.circuit_breaker.check_permission().await?;

        // 2. Anti-Loop Suppressor Gate
        self.anti_loop.check_outgoing(chat_id, text).await?;

        // 3. Token Bucket Rate Limiter Gate
        self.rate_limiter
            .acquire(account_key, ActionType::ChatMessage)
            .await;

        // 4. Calculate simulated typing delay
        if self.config.enable_typing_delay {
            let delay = self.typing_sim.calculate_typing_delay(text).await;
            Ok(delay)
        } else {
            Ok(Duration::ZERO)
        }
    }

    /// Access the circuit breaker instance.
    pub fn circuit_breaker(&self) -> &Arc<CircuitBreaker> {
        &self.circuit_breaker
    }

    /// Access the rate limiter instance.
    pub fn rate_limiter(&self) -> &Arc<TokenBucketRateLimiter> {
        &self.rate_limiter
    }

    /// Records an incoming buyer message, unlocking further automated turns in this chat.
    pub async fn record_chat_incoming(&self, chat_id: &str) {
        self.anti_loop.record_incoming(chat_id).await;
    }

    /// Records a successfully sent chat message across safety components.
    pub async fn record_chat_success(&self, chat_id: &str, text: &str) {
        self.circuit_breaker.record_success().await;
        self.anti_loop.record_outgoing(chat_id, text).await;
    }

    /// Evaluates response status and body, updating circuit breaker on errors or challenges.
    pub async fn handle_response_error(&self, status_code: u16, body: &str) -> Option<ChallengeType> {
        if let Some(challenge) = WafInspector::inspect_raw(status_code, body) {
            self.circuit_breaker
                .trip(format!("Platform challenge/block: {:?}", challenge))
                .await;
            Some(challenge)
        } else {
            self.circuit_breaker
                .record_failure(&format!("HTTP status {}", status_code))
                .await;
            None
        }
    }
}
