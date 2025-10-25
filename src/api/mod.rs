pub mod comparison;
mod error;
pub mod multipath;
mod rest;
pub mod simulator;
mod types;
mod websocket;

pub use error::{ApiError, ApiResult};
pub use rest::RestApi;
pub use types::*;
pub use websocket::{event_stream_handler, websocket_handler};

use crate::coordinator::TransferCoordinator;
use crate::events::EventBroadcaster;
use axum::{extract::DefaultBodyLimit, routing::get, Router};
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};

/// Create a complete API server with REST and WebSocket support
pub fn create_api_server(coordinator: TransferCoordinator) -> Router {
    create_api_server_with_events(coordinator, None)
}

/// Create API server with optional EventBroadcaster for event streaming
pub fn create_api_server_with_events(
    coordinator: TransferCoordinator,
    event_broadcaster: Option<Arc<EventBroadcaster>>,
) -> Router {
    let rest_api = RestApi::new(coordinator.clone());
    let coordinator_arc = Arc::new(coordinator);

    // Configure CORS to allow frontend requests
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let ws_router = Router::new()
        .route("/ws", get(websocket_handler))
        .with_state(coordinator_arc.clone());

    let mut app = Router::new()
        .merge(rest_api.router())
        .merge(ws_router);

    // Add event streaming endpoint if broadcaster is provided
    if let Some(broadcaster) = event_broadcaster {
        let event_router = Router::new()
            .route("/ws/events", get(event_stream_handler))
            .with_state(broadcaster);
        app = app.merge(event_router);
    }

    app.layer(DefaultBodyLimit::max(100 * 1024 * 1024)) // 100MB limit
        .layer(cors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ChunkManager;
    use crate::integrity::IntegrityVerifier;
    use crate::network::{ConnectionConfig, QuicTransport};
    use crate::priority::PriorityQueue;
    use crate::session::SessionStore;

    async fn create_test_coordinator() -> TransferCoordinator {
        let chunk_manager = ChunkManager::new(256 * 1024, 10, 3).unwrap();
        let verifier = IntegrityVerifier;
        let config = ConnectionConfig::default();
        let transport = QuicTransport::new(config).await.unwrap();
        let queue = PriorityQueue::new(1_000_000);
        let session_store = SessionStore::new_in_memory().await.unwrap();

        TransferCoordinator::new(chunk_manager, verifier, transport, queue, session_store)
    }

    #[tokio::test]
    async fn test_api_server_creation() {
        let coordinator = create_test_coordinator().await;
        let _app = create_api_server(coordinator);
        // If we reach here, server was created successfully
    }
}
