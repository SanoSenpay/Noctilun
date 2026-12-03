use crate::safety::jitter::GaussianJitter;
use std::time::Duration;

/// Human typing speed simulation modeling biological cognitive latency,
/// typing velocity based on Characters Per Minute (CPM), and template paste acceleration.
#[derive(Clone)]
pub struct TypingSimulator {
    jitter: GaussianJitter,
    cpm: u32,
}

impl Default for TypingSimulator {
    fn default() -> Self {
        Self::new(300)
    }
}

impl TypingSimulator {
    pub fn new(cpm: u32) -> Self {
        Self {
            jitter: GaussianJitter::new(),
            cpm: cpm.max(60),
        }
    }

    pub fn with_jitter(jitter: GaussianJitter, cpm: u32) -> Self {
        Self {
            jitter,
            cpm: cpm.max(60),
        }
    }

    /// Calculates deterministic base delay in milliseconds before jitter is applied.
    pub fn calculate_base_delay_ms(&self, text: &str) -> f64 {
        let char_count = text.chars().count() as f64;

        // Base cognitive reaction time (reading/comprehension)
        let cognitive_base_ms = 800.0;

        // Character typing delay based on configured CPM (at 300 CPM = 200 ms/char)
        let char_ms = 60_000.0 / (self.cpm as f64);

        // For touch typing on short replies vs clipboard paste on long digital goods/keys:
        let typing_time_ms = if char_count <= 50.0 {
            char_count * (char_ms * 0.3)
        } else {
            (50.0 * (char_ms * 0.3)) + ((char_count - 50.0) * 15.0)
        };

        (cognitive_base_ms + typing_time_ms).clamp(1000.0, 5000.0)
    }

    /// Calculates simulated delay with Gaussian jitter applied.
    pub async fn calculate_typing_delay(&self, text: &str) -> Duration {
        let base_ms = self.calculate_base_delay_ms(text);
        let base_duration = Duration::from_millis(base_ms as u64);
        self.jitter.apply_jitter(base_duration).await
    }

    pub fn cpm(&self) -> u32 {
        self.cpm
    }
}
