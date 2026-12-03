use crate::safety::SafetyError;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CircuitState {
    Closed,
    Open {
        tripped_at: Instant,
        cooldown: Duration,
        reason: String,
    },
    HalfOpen {
        previous_cooldown: Duration,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CircuitStateSnapshot {
    Closed,
    Open {
        reason: String,
        remaining_secs: u64,
    },
    HalfOpen,
}

/// Automated 3-state Circuit Breaker protecting FunPay sessions from bans.
pub struct CircuitBreaker {
    state: Mutex<CircuitState>,
    base_cooldown: Duration,
    failure_threshold: u32,
    consecutive_failures: Mutex<u32>,
}

impl Default for CircuitBreaker {
    fn default() -> Self {
        Self::new(180, 5)
    }
}

impl CircuitBreaker {
    pub fn new(base_cooldown_secs: u64, failure_threshold: u32) -> Self {
        Self {
            state: Mutex::new(CircuitState::Closed),
            base_cooldown: Duration::from_secs(base_cooldown_secs),
            failure_threshold,
            consecutive_failures: Mutex::new(0),
        }
    }

    /// Pre-flight gate check before executing any network request.
    pub async fn check_permission(&self) -> Result<(), SafetyError> {
        let mut state = self.state.lock().await;
        match &*state {
            CircuitState::Closed => Ok(()),
            CircuitState::Open {
                tripped_at,
                cooldown,
                reason,
            } => {
                let elapsed = tripped_at.elapsed();
                if elapsed >= *cooldown {
                    // Cooldown has elapsed: transition to Half-Open to permit 1 canary trial
                    *state = CircuitState::HalfOpen {
                        previous_cooldown: *cooldown,
                    };
                    Ok(())
                } else {
                    let remaining = *cooldown - elapsed;
                    Err(SafetyError::CircuitBreakerOpen {
                        reason: reason.clone(),
                        remaining_secs: remaining.as_secs().max(1),
                    })
                }
            }
            CircuitState::HalfOpen { .. } => {
                // In half-open state, allow canary trial request
                Ok(())
            }
        }
    }

    /// Records a successful request, restoring Closed state from HalfOpen and clearing failures.
    pub async fn record_success(&self) {
        let mut state = self.state.lock().await;
        let mut fails = self.consecutive_failures.lock().await;
        *fails = 0;
        if matches!(*state, CircuitState::HalfOpen { .. }) {
            *state = CircuitState::Closed;
        }
    }

    /// Immediately trips the circuit breaker into Open state.
    pub async fn trip(&self, reason: String) {
        let mut state = self.state.lock().await;
        let mut fails = self.consecutive_failures.lock().await;
        *fails = 0;

        let cooldown = match &*state {
            CircuitState::Open { cooldown, .. } => (*cooldown * 2).min(Duration::from_secs(3600)),
            CircuitState::HalfOpen { previous_cooldown } => {
                (*previous_cooldown * 2).min(Duration::from_secs(3600))
            }
            CircuitState::Closed => self.base_cooldown,
        };

        *state = CircuitState::Open {
            tripped_at: Instant::now(),
            cooldown,
            reason,
        };
    }

    /// Records a generic failure. If consecutive failures reach threshold, trips circuit breaker.
    pub async fn record_failure(&self, error_desc: &str) {
        let mut fails = self.consecutive_failures.lock().await;
        *fails += 1;
        if *fails >= self.failure_threshold {
            let reason = format!("Consecutive error threshold exceeded: {}", error_desc);
            drop(fails);
            self.trip(reason).await;
        }
    }

    /// Manually resets breaker to Closed state.
    pub async fn manual_reset(&self) {
        let mut state = self.state.lock().await;
        let mut fails = self.consecutive_failures.lock().await;
        *fails = 0;
        *state = CircuitState::Closed;
    }

    /// Returns a serializable snapshot of the current circuit breaker state.
    pub async fn snapshot(&self) -> CircuitStateSnapshot {
        let state = self.state.lock().await;
        match &*state {
            CircuitState::Closed => CircuitStateSnapshot::Closed,
            CircuitState::Open {
                tripped_at,
                cooldown,
                reason,
            } => {
                let elapsed = tripped_at.elapsed();
                let remaining_secs = if elapsed >= *cooldown {
                    0
                } else {
                    (*cooldown - elapsed).as_secs()
                };
                CircuitStateSnapshot::Open {
                    reason: reason.clone(),
                    remaining_secs,
                }
            }
            CircuitState::HalfOpen { .. } => CircuitStateSnapshot::HalfOpen,
        }
    }

    /// Returns the current active or previous cooldown duration if breaker has tripped.
    pub async fn current_cooldown(&self) -> Option<Duration> {
        let state = self.state.lock().await;
        match &*state {
            CircuitState::Open { cooldown, .. } => Some(*cooldown),
            CircuitState::HalfOpen { previous_cooldown } => Some(*previous_cooldown),
            CircuitState::Closed => None,
        }
    }
}
