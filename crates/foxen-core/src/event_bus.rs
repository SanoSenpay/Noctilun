use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

/// Event envelope with monotonic sequential identifier.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SequencedEvent {
    pub seq: u64,
    pub topic: String,
    pub payload: serde_json::Value,
    pub timestamp_ms: u64,
}

/// Snapshot delta returned to UI when re-opening or recovering from disconnect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotDelta {
    pub current_seq: u64,
    pub events: Vec<SequencedEvent>,
    pub truncated: bool,
}

/// Event bus with sequential ordering and a fixed-capacity ring buffer.
#[derive(Clone)]
pub struct EventBus {
    state: Arc<Mutex<EventBusState>>,
    broadcaster: broadcast::Sender<SequencedEvent>,
}

struct EventBusState {
    next_seq: u64,
    capacity: usize,
    ring_buffer: VecDeque<SequencedEvent>,
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (broadcaster, _) = broadcast::channel(1024);
        Self {
            state: Arc::new(Mutex::new(EventBusState {
                next_seq: 1,
                capacity,
                ring_buffer: VecDeque::with_capacity(capacity),
            })),
            broadcaster,
        }
    }

    /// Emit an event with monotonic sequence number into the ring buffer and broadcast channel.
    pub fn emit(&self, topic: &str, payload: serde_json::Value) -> SequencedEvent {
        let mut state = self.state.lock().unwrap();
        let seq = state.next_seq;
        state.next_seq += 1;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let event = SequencedEvent {
            seq,
            topic: topic.to_string(),
            payload,
            timestamp_ms: now,
        };

        if state.ring_buffer.len() == state.capacity {
            state.ring_buffer.pop_front();
        }
        state.ring_buffer.push_back(event.clone());

        let _ = self.broadcaster.send(event.clone());
        event
    }

    /// Get delta of events that occurred since `since_seq`.
    pub fn get_snapshot(&self, since_seq: u64) -> SnapshotDelta {
        let state = self.state.lock().unwrap();
        let current_seq = state.next_seq - 1;

        if since_seq >= current_seq {
            return SnapshotDelta {
                current_seq,
                events: Vec::new(),
                truncated: false,
            };
        }

        let oldest_available_seq = state.ring_buffer.front().map(|e| e.seq).unwrap_or(1);
        let truncated = since_seq > 0 && since_seq < oldest_available_seq;

        let events = state
            .ring_buffer
            .iter()
            .filter(|e| e.seq > since_seq)
            .cloned()
            .collect();

        SnapshotDelta {
            current_seq,
            events,
            truncated,
        }
    }

    /// Subscribe to real-time events.
    pub fn subscribe(&self) -> broadcast::Receiver<SequencedEvent> {
        self.broadcaster.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_bus_sequential_numbering_and_snapshot() {
        let bus = EventBus::new(5);

        bus.emit("chat.message", serde_json::json!({ "id": 1 }));
        bus.emit("chat.message", serde_json::json!({ "id": 2 }));
        bus.emit("chat.message", serde_json::json!({ "id": 3 }));

        let delta = bus.get_snapshot(1);
        assert_eq!(delta.current_seq, 3);
        assert_eq!(delta.events.len(), 2);
        assert_eq!(delta.events[0].seq, 2);
        assert_eq!(delta.events[1].seq, 3);
        assert!(!delta.truncated);

        // Fill past ring buffer capacity
        bus.emit("chat.message", serde_json::json!({ "id": 4 }));
        bus.emit("chat.message", serde_json::json!({ "id": 5 }));
        bus.emit("chat.message", serde_json::json!({ "id": 6 }));
        bus.emit("chat.message", serde_json::json!({ "id": 7 }));

        let delta_old = bus.get_snapshot(1);
        assert_eq!(delta_old.current_seq, 7);
        assert!(delta_old.truncated);
        assert_eq!(delta_old.events.len(), 5);
        assert_eq!(delta_old.events[0].seq, 3);
    }
}
