use chunkstream_pro::api::comparison::create_router as create_comparison_router;
use chunkstream_pro::api::create_api_server_with_events;
use chunkstream_pro::api::multipath::create_router as create_multipath_router;
use chunkstream_pro::api::simulator::create_router as create_simulator_router;
use chunkstream_pro::chunk::ChunkManager;
use chunkstream_pro::comparison::ComparisonEngine;
use chunkstream_pro::coordinator::TransferCoordinator;
use chunkstream_pro::events::EventBroadcaster;
use chunkstream_pro::integrity::IntegrityVerifier;
use chunkstream_pro::multipath::MultiPathRouter;
use chunkstream_pro::network::{ConnectionConfig, QuicTransport};
use chunkstream_pro::priority::PriorityQueue;
use chunkstream_pro::session::SessionStore;
use chunkstream_pro::simulator::NetworkSimulator;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    // Initialize crypto provider for rustls/quinn
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    println!("\n╔══════════════════════════════════════════════════════════════════╗");
    println!("║          ChunkStream Pro - File Transfer Server                 ║");
    println!("╚══════════════════════════════════════════════════════════════════╝\n");

    println!("🚀 Initializing system components...\n");

    // Initialize Chunk Manager
    // 512KB chunks with 50 data + 10 parity = supports up to 25MB files
    println!("📦 Chunk Manager: 512KB chunks, 50 data + 10 parity shards");
    let chunk_manager =
        ChunkManager::new(512 * 1024, 50, 10).expect("Failed to create chunk manager");

    // Initialize Integrity Verifier
    println!("🔒 Integrity Verifier: BLAKE3 hashing");
    let verifier = IntegrityVerifier;

    // Initialize QUIC Transport
    println!("🌐 Network Engine: QUIC transport with TLS 1.3");
    let config = ConnectionConfig::default();
    let transport = QuicTransport::new(config)
        .await
        .expect("Failed to create QUIC transport");

    // Initialize Priority Queue
    println!("⚡ Priority Queue: 1M capacity, 3-level system");
    let queue = PriorityQueue::new(1_000_000);

    // Initialize Session Store
    println!("💾 Session Store: In-memory SQLite database");
    let session_store = SessionStore::new_in_memory()
        .await
        .expect("Failed to create session store");

    // Create Event Broadcaster
    println!("📡 Event Broadcaster: Real-time event streaming");
    let event_broadcaster = Arc::new(EventBroadcaster::new(1000, 10000));

    // Create Network Simulator
    println!("🌐 Network Simulator: Packet loss & latency simulation");
    let simulator = Arc::new(NetworkSimulator::new());

    // Create Comparison Engine
    println!("⚖️  Comparison Engine: ChunkStream vs HTTP testing");
    let comparison_engine = Arc::new(ComparisonEngine::new(
        simulator.clone(),
        "http://localhost:3000".to_string(),
        "http://localhost:8080".to_string(),
    ));

    // Create Multi-path Router
    println!("🔀 Multi-path Router: Multiple network paths support");
    let multipath_router = Arc::new(MultiPathRouter::new());

    // Create Transfer Coordinator
    println!("🎯 Transfer Coordinator: Orchestrating all modules");
    let coordinator = TransferCoordinator::new(chunk_manager, verifier, transport, queue, session_store)
        .with_event_broadcaster(event_broadcaster.clone())
        .with_simulator(simulator.clone())
        .with_multipath(multipath_router.clone());

    // Create API server
    println!("🌐 API Layer: REST + WebSocket endpoints");
    let mut app = create_api_server_with_events(coordinator, Some(event_broadcaster));
    
    // Add simulator routes
    let simulator_router = create_simulator_router(simulator);
    app = app.nest("/api/simulator", simulator_router);
    
    // Add comparison routes
    let comparison_router = create_comparison_router(comparison_engine);
    app = app.nest("/api/comparison", comparison_router);
    
    // Add multipath routes
    let multipath_router_api = create_multipath_router(multipath_router);
    app = app.nest("/api/multipath", multipath_router_api);

    // Bind server
    println!("\n📡 Starting server...");
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("Failed to bind to port 3000");

    println!("\n✅ ChunkStream Pro Server is running!\n");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("📍 Server Address:  http://localhost:3000");
    println!("🏥 Health Check:    http://localhost:3000/health");
    println!("📡 REST API:        http://localhost:3000/api/v1/transfers");
    println!("🔌 WebSocket:       ws://localhost:3000/ws");
    println!("📊 Event Stream:    ws://localhost:3000/ws/events");
    println!("🌐 Network Sim:     http://localhost:3000/api/simulator");
    println!("⚖️  Comparison:     http://localhost:3000/api/comparison");
    println!("🔀 Multi-path:      http://localhost:3000/api/multipath");
    println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
    println!("\n📚 API Endpoints:");
    println!("   POST   /api/v1/transfers              - Start new transfer");
    println!("   GET    /api/v1/transfers              - List all transfers");
    println!("   GET    /api/v1/transfers/:id          - Get transfer state");
    println!("   GET    /api/v1/transfers/:id/progress - Get transfer progress");
    println!("   POST   /api/v1/transfers/:id/pause    - Pause transfer");
    println!("   POST   /api/v1/transfers/:id/resume   - Resume transfer");
    println!("   POST   /api/v1/transfers/:id/cancel   - Cancel transfer");
    println!("\n🎮 Network Simulator:");
    println!("   GET    /api/simulator/conditions       - Get current conditions");
    println!("   POST   /api/simulator/conditions       - Update conditions");
    println!("   GET    /api/simulator/scenarios        - List scenarios");
    println!("   POST   /api/simulator/scenarios/apply  - Apply scenario");
    println!("   POST   /api/simulator/enable           - Enable simulator");
    println!("   POST   /api/simulator/disable          - Disable simulator");
    println!("   POST   /api/simulator/reset            - Reset to defaults");
    println!("\n⚖️  Comparison Engine:");
    println!("   POST   /api/comparison/run             - Run custom comparison");
    println!("   POST   /api/comparison/scenario        - Run scenario comparison");
    println!("   GET    /api/comparison/scenarios       - List scenarios");
    println!("\n🔀 Multi-path Routing:");
    println!("   GET    /api/multipath/paths            - List all paths");
    println!("   POST   /api/multipath/paths            - Add new path");
    println!("   DELETE /api/multipath/paths/:id        - Remove path");
    println!("   POST   /api/multipath/paths/:id/enable - Enable path");
    println!("   GET    /api/multipath/stats            - Get statistics");
    println!("\n💡 Frontend: Open http://localhost:3001 in your browser");
    println!("   (Make sure to start the React app: cd frontend && npm start)");
    println!("\n🛑 Press Ctrl+C to stop the server\n");

    // Start serving
    axum::serve(listener, app).await.expect("Server error");
}
