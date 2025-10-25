/// Demo: Event Streaming System
/// Shows how to use the EventBroadcaster for real-time updates
///
/// Run with: cargo run --example event_stream_demo

use chunkstream_pro::chunk::Priority;
use chunkstream_pro::events::{EventBroadcaster, TransferEvent};
use std::sync::Arc;
use tokio::time::{sleep, Duration};

#[tokio::main]
async fn main() {
    println!("\n╔══════════════════════════════════════════════════════════════╗");
    println!("║        ChunkStream Pro - Event Streaming Demo               ║");
    println!("╚══════════════════════════════════════════════════════════════╝\n");

    // Create event broadcaster
    let broadcaster = Arc::new(EventBroadcaster::new(100, 1000));
    println!("✅ Event Broadcaster created (capacity: 100, history: 1000)\n");

    // Create subscribers
    println!("📡 Creating subscribers...\n");
    let mut sub1 = broadcaster.subscribe();
    let mut sub2 = broadcaster.subscribe();

    // Spawn listener tasks
    let listener1 = tokio::spawn(async move {
        println!("[Subscriber 1] Waiting for events...");
        while let Ok(event) = sub1.recv().await {
            match &event {
                TransferEvent::TransferStarted { session_id, file_name, .. } => {
                    println!("[Subscriber 1] 🚀 Transfer started: {} ({})", session_id, file_name);
                }
                TransferEvent::ChunkTransferred { session_id, chunk_number, total_chunks, .. } => {
                    println!(
                        "[Subscriber 1] 📦 Chunk {}/{} transferred ({})",
                        chunk_number, total_chunks, session_id
                    );
                }
                TransferEvent::TransferProgress { session_id, progress_percent, speed_mbps } => {
                    println!(
                        "[Subscriber 1] 📊 Progress: {:.1}% @ {:.1} Mbps ({})",
                        progress_percent, speed_mbps, session_id
                    );
                }
                TransferEvent::TransferCompleted { session_id, duration_sec, average_speed_mbps } => {
                    println!(
                        "[Subscriber 1] ✅ Transfer completed: {} ({:.1}s, avg {:.1} Mbps)",
                        session_id, duration_sec, average_speed_mbps
                    );
                    break;
                }
                TransferEvent::TransferFailed { session_id, error } => {
                    println!("[Subscriber 1] ❌ Transfer failed: {} ({})", session_id, error);
                }
                _ => {}
            }
        }
    });

    let listener2 = tokio::spawn(async move {
        println!("[Subscriber 2] Waiting for events...");
        while let Ok(event) = sub2.recv().await {
            match &event {
                TransferEvent::TransferStarted { .. } => {
                    println!("[Subscriber 2] ✨ New transfer detected!");
                }
                TransferEvent::TransferProgress { progress_percent, .. } => {
                    if (*progress_percent as u32) % 25 == 0 {
                        println!("[Subscriber 2] 🎯 Milestone: {}% complete", *progress_percent as u32);
                    }
                }
                TransferEvent::TransferCompleted { .. } => {
                    println!("[Subscriber 2] 🎉 Transfer completed!");
                    break;
                }
                _ => {}
            }
        }
    });

    // Simulate a file transfer
    println!("\n🎬 Simulating file transfer...\n");
    sleep(Duration::from_millis(500)).await;

    // Start
    broadcaster.broadcast(TransferEvent::TransferStarted {
        session_id: "demo-123".to_string(),
        file_name: "large-file.bin".to_string(),
        file_size: 100 * 1024 * 1024, // 100MB
        priority: Priority::High,
    });

    sleep(Duration::from_millis(200)).await;

    // Chunks
    for i in 1..=10 {
        broadcaster.broadcast(TransferEvent::ChunkTransferred {
            session_id: "demo-123".to_string(),
            chunk_number: i,
            total_chunks: 10,
            bytes_transferred: 10 * 1024 * 1024,
        });
        sleep(Duration::from_millis(100)).await;
    }

    // Progress updates
    for p in (0..=100).step_by(25) {
        broadcaster.broadcast(TransferEvent::TransferProgress {
            session_id: "demo-123".to_string(),
            progress_percent: p as f32,
            speed_mbps: 50.0 + (p as f32 * 0.5),
        });
        sleep(Duration::from_millis(300)).await;
    }

    // Complete
    broadcaster.broadcast(TransferEvent::TransferCompleted {
        session_id: "demo-123".to_string(),
        duration_sec: 5.5,
        average_speed_mbps: 75.0,
    });

    // Wait for listeners
    listener1.await.unwrap();
    listener2.await.unwrap();

    // Show history
    println!("\n📜 Event History:");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    let history = broadcaster.get_history(Some(5));
    println!("Showing last {} events (most recent first):\n", history.len());
    for (i, event) in history.iter().enumerate() {
        print!("  {}. ", i + 1);
        match event {
            TransferEvent::TransferStarted { file_name, .. } => {
                println!("Transfer Started: {}", file_name);
            }
            TransferEvent::ChunkTransferred { chunk_number, total_chunks, .. } => {
                println!("Chunk Transferred: {}/{}", chunk_number, total_chunks);
            }
            TransferEvent::TransferProgress { progress_percent, .. } => {
                println!("Progress Update: {:.1}%", progress_percent);
            }
            TransferEvent::TransferCompleted { duration_sec, .. } => {
                println!("Transfer Completed: {:.1}s", duration_sec);
            }
            _ => println!("Other event"),
        }
    }

    println!("\n✅ Demo completed successfully!\n");
}
