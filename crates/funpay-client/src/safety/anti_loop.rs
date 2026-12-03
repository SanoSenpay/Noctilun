use crate::safety::SafetyError;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

#[derive(Debug, Clone)]
pub struct MessageRecord {
    pub text_hash: u64,
    pub timestamp: Instant,
}

#[derive(Debug, Clone)]
pub struct ChatConversationState {
    pub consecutive_outgoing_count: u32,
    pub last_incoming_timestamp: Option<Instant>,
    pub recent_outgoing: VecDeque<MessageRecord>,
}

/// Multi-layer defensive message suppressor preventing bot ping-pong cascading loops.
pub struct AntiLoopSuppressor {
    window_duration: Duration,
    max_duplicates_in_window: usize,
    max_consecutive_replies: u32,
    chats: Mutex<HashMap<String, ChatConversationState>>,
}

impl Default for AntiLoopSuppressor {
    fn default() -> Self {
        Self::new(60, 2, 3)
    }
}

impl AntiLoopSuppressor {
    pub fn new(window_secs: u64, max_duplicates: usize, max_consecutive: u32) -> Self {
        Self {
            window_duration: Duration::from_secs(window_secs),
            max_duplicates_in_window: max_duplicates,
            max_consecutive_replies: max_consecutive,
            chats: Mutex::new(HashMap::new()),
        }
    }

    /// Computes normalized hash ignoring case, punctuation, whitespace, and emojis.
    pub fn hash_message(text: &str) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let normalized: String = text
            .chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(|c| c.to_lowercase())
            .collect();
        normalized.hash(&mut hasher);
        hasher.finish()
    }

    /// Records an incoming buyer message, resetting the consecutive outgoing counter.
    pub async fn record_incoming(&self, chat_id: &str) {
        let mut lock = self.chats.lock().await;
        let entry = lock.entry(chat_id.to_string()).or_insert_with(|| ChatConversationState {
            consecutive_outgoing_count: 0,
            last_incoming_timestamp: None,
            recent_outgoing: VecDeque::new(),
        });
        entry.consecutive_outgoing_count = 0;
        entry.last_incoming_timestamp = Some(Instant::now());
    }

    /// Validates whether an outgoing message is permitted by anti-loop policies.
    pub async fn check_outgoing(&self, chat_id: &str, text: &str) -> Result<(), SafetyError> {
        let now = Instant::now();
        let hash = Self::hash_message(text);
        let mut lock = self.chats.lock().await;

        let entry = lock.entry(chat_id.to_string()).or_insert_with(|| ChatConversationState {
            consecutive_outgoing_count: 0,
            last_incoming_timestamp: None,
            recent_outgoing: VecDeque::new(),
        });

        // 1. Purge expired records outside sliding window
        while let Some(front) = entry.recent_outgoing.front() {
            if let Some(elapsed) = now.checked_duration_since(front.timestamp) {
                if elapsed > self.window_duration {
                    entry.recent_outgoing.pop_front();
                    continue;
                }
            }
            break;
        }

        // 2. Layer 1: Check duplicate occurrences in sliding window
        let duplicate_count = entry
            .recent_outgoing
            .iter()
            .filter(|m| m.text_hash == hash)
            .count();

        if duplicate_count >= self.max_duplicates_in_window {
            return Err(SafetyError::DuplicateMessageSuppressed {
                chat_id: chat_id.to_string(),
                occurrences: duplicate_count,
                window_secs: self.window_duration.as_secs(),
            });
        }

        // 3. Layer 2: Check consecutive outgoing turn limit without human/buyer response
        if entry.consecutive_outgoing_count >= self.max_consecutive_replies {
            return Err(SafetyError::MaxConsecutiveRepliesExceeded {
                chat_id: chat_id.to_string(),
                consecutive_count: entry.consecutive_outgoing_count,
            });
        }

        Ok(())
    }

    /// Records a successfully dispatched outgoing message.
    pub async fn record_outgoing(&self, chat_id: &str, text: &str) {
        let now = Instant::now();
        let hash = Self::hash_message(text);
        let mut lock = self.chats.lock().await;

        let entry = lock.entry(chat_id.to_string()).or_insert_with(|| ChatConversationState {
            consecutive_outgoing_count: 0,
            last_incoming_timestamp: None,
            recent_outgoing: VecDeque::new(),
        });

        entry.consecutive_outgoing_count += 1;
        entry.recent_outgoing.push_back(MessageRecord {
            text_hash: hash,
            timestamp: now,
        });
    }

    /// Manually resets chat conversation state (e.g. from UI reset action).
    pub async fn reset_chat(&self, chat_id: &str) {
        let mut lock = self.chats.lock().await;
        lock.remove(chat_id);
    }

    /// Diagnostics helper returning (consecutive_outgoing_count, recent_outgoing_count).
    pub async fn get_stats(&self, chat_id: &str) -> Option<(u32, usize)> {
        let lock = self.chats.lock().await;
        lock.get(chat_id).map(|s| (s.consecutive_outgoing_count, s.recent_outgoing.len()))
    }
}
