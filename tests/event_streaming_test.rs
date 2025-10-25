use chunkstream_pro::chunk::Priority;
use chunkstream_pro::events::{EventBroadcaster, TransferEvent};
use std::sync::Arc;
use tokio::time::{sleep, Duration};

#[tokio::test]
async fn test_event_broadcaster_basic() {
    let broadcaster = Arc::new(EventBroadcaster::new(100, 1000));

    // Test broadcasting
    broadcaster.broadcast(TransferEvent::TransferStarted {
        session_id: "test-session-1".to_string(),
        file_name: "test.bin".to_string(),
        file_size: 1024,
        priority: Priority::Normal,
    });

    broadcaster.broadcast(TransferEvent::TransferProgress {
        session_id: "test-session-1".to_string(),
        progress_percent: 50.0,
        speed_mbps: 10.0,
    });

    broadcaster.broadcast(TransferEvent::TransferCompleted {
        session_id: "test-session-1".to_string(),
        duration_sec: 5.0,
        average_speed_mbps: 15.0,
    });

    // Test history
    let history = broadcaster.get_history(None);
    assert_eq!(history.len(), 3);

    // Most recent should be TransferCompleted
    match &history[0] {
        TransferEvent::TransferCompleted { session_id, .. } => {
            assert_eq!(session_id, "test-session-1");
        }
        _ => panic!("Expected TransferCompleted event"),
    }
}

#[tokio::test]
async fn test_event_broadcaster_subscription() {
    let broadcaster = Arc::new(EventBroadcaster::new(100, 1000));
    let mut rx = broadcaster.subscribe();

    // Spawn a task that broadcasts events
    let broadcaster_clone = broadcaster.clone();
    tokio::spawn(async move {
        sleep(Duration::from_millis(50)).await;
        broadcaster_clone.broadcast(TransferEvent::TransferStarted {
            session_id: "test-session-2".to_string(),
            file_name: "test2.bin".to_string(),
            file_size: 2048,
            priority: Priority::High,
        });
    });

    // Receive the event
    let event = tokio::time::timeout(Duration::from_secs(1), rx.recv())
        .await
        .expect("Timeout waiting for event")
        .expect("Failed to receive event");

    match event {
        TransferEvent::TransferStarted { session_id, .. } => {
            assert_eq!(session_id, "test-session-2");
        }
        _ => panic!("Expected TransferStarted event"),
    }
}

#[tokio::test]
async fn test_event_broadcaster_history_limit() {
    let broadcaster = Arc::new(EventBroadcaster::new(100, 5));

    // Broadcast 10 events
    for i in 0..10 {
        broadcaster.broadcast(TransferEvent::TransferProgress {
            session_id: format!("session-{}", i),
            progress_percent: (i * 10) as f32,
            speed_mbps: 1.0,
        });
    }

    // Should only keep last 5
    let history = broadcaster.get_history(None);
    assert_eq!(history.len(), 5);

    // Check it's the most recent 5 (in reverse order)
    match &history[0] {
        TransferEvent::TransferProgress { session_id, .. } => {
            assert_eq!(session_id, "session-9");
        }
        _ => panic!("Expected last event"),
    }

    match &history[4] {
        TransferEvent::TransferProgress { session_id, .. } => {
            assert_eq!(session_id, "session-5");
        }
        _ => panic!("Expected fifth-last event"),
    }
}

#[tokio::test]
async fn test_event_broadcaster_multiple_subscribers() {
    let broadcaster = Arc::new(EventBroadcaster::new(100, 1000));

    let mut rx1 = broadcaster.subscribe();
    let mut rx2 = broadcaster.subscribe();
    let mut rx3 = broadcaster.subscribe();

    broadcaster.broadcast(TransferEvent::TransferStarted {
        session_id: "multi-test".to_string(),
        file_name: "multi.bin".to_string(),
        file_size: 4096,
        priority: Priority::Critical,
    });

    // All subscribers should receive the event
    let event1 = rx1.recv().await.expect("rx1 failed to receive");
    let event2 = rx2.recv().await.expect("rx2 failed to receive");
    let event3 = rx3.recv().await.expect("rx3 failed to receive");

    // All should be the same event
    match (&event1, &event2, &event3) {
        (
            TransferEvent::TransferStarted { session_id: s1, .. },
            TransferEvent::TransferStarted { session_id: s2, .. },
            TransferEvent::TransferStarted { session_id: s3, .. },
        ) => {
            assert_eq!(s1, "multi-test");
            assert_eq!(s2, "multi-test");
            assert_eq!(s3, "multi-test");
        }
        _ => panic!("Expected all subscribers to receive TransferStarted"),
    }
}

#[tokio::test]
async fn test_all_event_types() {
    let broadcaster = Arc::new(EventBroadcaster::new(100, 1000));

    // Test all event types
    broadcaster.broadcast(TransferEvent::TransferStarted {
        session_id: "all-events".to_string(),
        file_name: "test.bin".to_string(),
        file_size: 1000,
        priority: Priority::Normal,
    });

    broadcaster.broadcast(TransferEvent::ChunkTransferred {
        session_id: "all-events".to_string(),
        chunk_number: 1,
        total_chunks: 10,
        bytes_transferred: 100,
    });

    broadcaster.broadcast(TransferEvent::TransferProgress {
        session_id: "all-events".to_string(),
        progress_percent: 25.0,
        speed_mbps: 5.0,
    });

    broadcaster.broadcast(TransferEvent::TransferPaused {
        session_id: "all-events".to_string(),
    });

    broadcaster.broadcast(TransferEvent::TransferResumed {
        session_id: "all-events".to_string(),
    });

    broadcaster.broadcast(TransferEvent::TransferCompleted {
        session_id: "all-events".to_string(),
        duration_sec: 10.0,
        average_speed_mbps: 8.0,
    });

    broadcaster.broadcast(TransferEvent::TransferFailed {
        session_id: "failed-transfer".to_string(),
        error: "Test error".to_string(),
    });

    let history = broadcaster.get_history(None);
    assert_eq!(history.len(), 7);
}
