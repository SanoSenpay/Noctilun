use rand::{Rng, SeedableRng};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

/// Anti-ban Gaussian jitter engine utilizing Box-Muller normal distribution transform.
#[derive(Clone)]
pub struct GaussianJitter {
    rng: Arc<Mutex<rand::rngs::StdRng>>,
}

impl Default for GaussianJitter {
    fn default() -> Self {
        Self::new()
    }
}

impl GaussianJitter {
    pub fn new() -> Self {
        Self {
            rng: Arc::new(Mutex::new(rand::rngs::StdRng::from_entropy())),
        }
    }

    /// Creates a seeded jitter generator for deterministic testing.
    pub fn with_seed(seed: u64) -> Self {
        Self {
            rng: Arc::new(Mutex::new(rand::rngs::StdRng::seed_from_u64(seed))),
        }
    }

    /// Samples standard normal Z ~ N(0, 1) using Box-Muller transform.
    pub async fn sample_standard_normal(&self) -> f64 {
        let mut rng = self.rng.lock().await;
        let u1: f64 = rng.gen_range(1e-7..1.0);
        let u2: f64 = rng.gen_range(0.0..std::f64::consts::TAU);
        (-2.0 * u1.ln()).sqrt() * u2.cos()
    }

    /// Applies Gaussian jitter scaling (nominally ±20% to ±35%) to a base duration.
    /// Factor is clamped between [0.65, 1.35].
    pub async fn apply_jitter(&self, base: Duration) -> Duration {
        if base.is_zero() {
            return Duration::ZERO;
        }

        let z = self.sample_standard_normal().await;
        // 3-sigma spread = 35%
        let sigma = 0.35 / 3.0;
        let factor = (1.0 + z * sigma).clamp(0.65, 1.35);
        Duration::from_secs_f64(base.as_secs_f64() * factor)
    }

    /// Calculates a random jitter offset up to max_jitter_ms.
    pub async fn calculate_jitter_offset(&self, max_jitter_ms: u64) -> Duration {
        if max_jitter_ms == 0 {
            return Duration::ZERO;
        }
        let half_jitter = max_jitter_ms as f64 / 2.0;
        let z = self.sample_standard_normal().await;
        let offset = (half_jitter + z * (half_jitter / 3.0)).clamp(0.0, max_jitter_ms as f64);
        Duration::from_millis(offset as u64)
    }
}
