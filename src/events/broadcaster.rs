use super::types::TransferEvent;
use parking_lot::RwLock;
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::sync::broadcast;

/// EventBroadcaster handles real-time event distribution to subscribers
pub struct EventBroadcaster {
    tx: broadcast::Sender<TransferEvent>,
    history: Arc<RwLock<VecDeque<TransferEvent>>>,
    max_history: usize,
}

impl EventBroadcaster {
    /// Create a new EventBroadcaster
    ///
    /// # Arguments
    /// * `capacity` - Channel capacity for active subscribers
    /// * `max_history` - Maximum number of events to keep in history
    pub fn new(capacity: usize, max_history: usize) -> Self {
        let (tx, _) = broadcast::channel(capacity);

        Self {
            tx,
            history: Arc::new(RwLock::new(VecDeque::with_capacity(max_history))),
            max_history,
        }
    }

    /// Broadcast an event to all subscribers and store in history
    pub fn broadcast(&self, event: TransferEvent) {
        // Store in history
        {
            let mut history = self.history.write();
            history.push_back(event.clone());
            if history.len() > self.max_history {
                history.pop_front();
            }
        }

        // Broadcast to subscribers (ignore if no subscribers)
        let _ = self.tx.send(event);
    }

    /// Subscribe to receive events
    pub fn subscribe(&self) -> broadcast::Receiver<TransferEvent> {
        self.tx.subscribe()
    }

    /// Get event history (most recent first)
    pub fn get_history(&self, limit: Option<usize>) -> Vec<TransferEvent> {
        let history = self.history.read();
        let limit = limit.unwrap_or(history.len()).min(history.len());

        history.iter().rev().take(limit).cloned().collect()
    }

    /// Clear all event history
    pub fn clear_history(&self) {
        let mut history = self.history.write();
        history.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::Priority;

    #[test]
    fn test_broadcaster_creation() {
        let broadcaster = EventBroadcaster::new(100, 1000);
        let history = broadcaster.get_history(None);
        assert_eq!(history.len(), 0);
    }

    #[test]
    fn test_broadcast_and_history() {
        let broadcaster = EventBroadcaster::new(100, 1000);

        broadcaster.broadcast(TransferEvent::TransferStarted {
            session_id: "test-123".to_string(),
            file_name: "test.bin".to_string(),
            file_size: 1024,
            priority: Priority::Normal,
        });

        broadcaster.broadcast(TransferEvent::TransferProgress {
            session_id: "test-123".to_string(),
            progress_percent: 50.0,
            speed_mbps: 10.0,
        });

        let history = broadcaster.get_history(None);
        assert_eq!(history.len(), 2);
    }

    #[test]
    fn test_history_limit() {
        let broadcaster = EventBroadcaster::new(100, 5);

        // Add 10 events
        for i in 0..10 {
            broadcaster.broadcast(TransferEvent::TransferProgress {
                session_id: format!("test-{}", i),
                progress_percent: i as f32,
                speed_mbps: 1.0,
            });
        }

        // Should only keep 5 most recent
        let history = broadcaster.get_history(None);
        assert_eq!(history.len(), 5);
    }

    #[test]
    fn test_get_history_with_limit() {
        let broadcaster = EventBroadcaster::new(100, 100);

        for i in 0..10 {
            broadcaster.broadcast(TransferEvent::TransferProgress {
                session_id: format!("test-{}", i),
                progress_percent: i as f32,
                speed_mbps: 1.0,
            });
        }

        let history = broadcaster.get_history(Some(3));
        assert_eq!(history.len(), 3);
    }

    #[tokio::test]
    async fn test_subscribe_and_receive() {
        let broadcaster = EventBroadcaster::new(100, 1000);
        let mut rx = broadcaster.subscribe();

        broadcaster.broadcast(TransferEvent::TransferStarted {
            session_id: "test-456".to_string(),
            file_name: "test2.bin".to_string(),
            file_size: 2048,
            priority: Priority::High,
        });

        let event = rx.recv().await.unwrap();
        match event {
            TransferEvent::TransferStarted { session_id, .. } => {
                assert_eq!(session_id, "test-456");
            }
            _ => panic!("Expected TransferStarted event"),
        }
    }
}
