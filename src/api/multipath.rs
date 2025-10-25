use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::multipath::{MultiPathRouter, NetworkPath, RoutingStrategy};

/// API state for multipath endpoints
#[derive(Clone)]
pub struct MultiPathState {
    pub router: Arc<MultiPathRouter>,
}

/// Request to add a path
#[derive(Debug, Deserialize)]
pub struct AddPathRequest {
    pub id: String,
    pub name: String,
    pub remote_addr: String,
    pub priority: Option<u8>,
}

/// Request to set routing strategy
#[derive(Debug, Deserialize)]
pub struct SetStrategyRequest {
    pub strategy: RoutingStrategy,
}

/// Response with path information
#[derive(Debug, Serialize)]
pub struct PathResponse {
    pub id: String,
    pub name: String,
    pub remote_addr: String,
    pub enabled: bool,
    pub priority: u8,
    pub chunks_sent: u64,
    pub bytes_sent: u64,
    pub rtt_ms: Option<u64>,
}

/// Response with multiple paths
#[derive(Debug, Serialize)]
pub struct PathsResponse {
    pub paths: Vec<PathResponse>,
    pub total_paths: usize,
    pub active_paths: usize,
}

/// Response with statistics
#[derive(Debug, Serialize)]
pub struct StatsResponse {
    pub total_paths: usize,
    pub active_paths: usize,
    pub total_chunks_sent: u64,
    pub total_bytes_sent: u64,
    pub aggregate_bandwidth_bps: u64,
    pub aggregate_bandwidth_mbps: f64,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Success response
#[derive(Debug, Serialize)]
pub struct SuccessResponse {
    pub message: String,
}

/// Create router for multipath endpoints
pub fn create_router(router: Arc<MultiPathRouter>) -> Router {
    let state = MultiPathState { router };

    Router::new()
        .route("/paths", get(list_paths))
        .route("/paths", post(add_path))
        .route("/paths/:id", get(get_path))
        .route("/paths/:id", axum::routing::delete(remove_path))
        .route("/paths/:id/enable", post(enable_path))
        .route("/paths/:id/disable", post(disable_path))
        .route("/strategy", get(get_strategy))
        .route("/strategy", post(set_strategy))
        .route("/stats", get(get_stats))
        .with_state(state)
}

/// GET /api/multipath/paths - List all paths
async fn list_paths(
    State(state): State<MultiPathState>,
) -> Json<PathsResponse> {
    let paths = state.router.list_paths().await;
    let stats = state.router.get_stats().await;

    let path_responses: Vec<PathResponse> = paths
        .iter()
        .map(|p| PathResponse {
            id: p.id.clone(),
            name: p.name.clone(),
            remote_addr: p.remote_addr.to_string(),
            enabled: p.enabled,
            priority: p.priority,
            chunks_sent: p.chunks_sent,
            bytes_sent: p.bytes_sent,
            rtt_ms: p.rtt_ms,
        })
        .collect();

    Json(PathsResponse {
        paths: path_responses,
        total_paths: stats.total_paths,
        active_paths: stats.active_paths,
    })
}

/// POST /api/multipath/paths - Add a new path
async fn add_path(
    State(state): State<MultiPathState>,
    Json(request): Json<AddPathRequest>,
) -> Result<Json<SuccessResponse>, (StatusCode, Json<ErrorResponse>)> {
    let remote_addr = request
        .remote_addr
        .parse()
        .map_err(|_| {
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse {
                    error: "Invalid remote address".to_string(),
                }),
            )
        })?;

    let mut path = NetworkPath::new(request.id.clone(), request.name, remote_addr);
    
    if let Some(priority) = request.priority {
        path.priority = priority;
    }

    state
        .router
        .add_path(path)
        .await
        .map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(ErrorResponse { error: e }),
            )
        })?;

    Ok(Json(SuccessResponse {
        message: format!("Path '{}' added successfully", request.id),
    }))
}

/// GET /api/multipath/paths/:id - Get specific path
async fn get_path(
    State(state): State<MultiPathState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<PathResponse>, (StatusCode, Json<ErrorResponse>)> {
    let path = state
        .router
        .get_path(&id)
        .await
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse {
                    error: format!("Path '{}' not found", id),
                }),
            )
        })?;

    Ok(Json(PathResponse {
        id: path.id,
        name: path.name,
        remote_addr: path.remote_addr.to_string(),
        enabled: path.enabled,
        priority: path.priority,
        chunks_sent: path.chunks_sent,
        bytes_sent: path.bytes_sent,
        rtt_ms: path.rtt_ms,
    }))
}

/// DELETE /api/multipath/paths/:id - Remove a path
async fn remove_path(
    State(state): State<MultiPathState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<SuccessResponse>, (StatusCode, Json<ErrorResponse>)> {
    state
        .router
        .remove_path(&id)
        .await
        .map_err(|e| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse { error: e }),
            )
        })?;

    Ok(Json(SuccessResponse {
        message: format!("Path '{}' removed successfully", id),
    }))
}

/// POST /api/multipath/paths/:id/enable - Enable a path
async fn enable_path(
    State(state): State<MultiPathState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<SuccessResponse>, (StatusCode, Json<ErrorResponse>)> {
    state
        .router
        .enable_path(&id)
        .await
        .map_err(|e| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse { error: e }),
            )
        })?;

    Ok(Json(SuccessResponse {
        message: format!("Path '{}' enabled", id),
    }))
}

/// POST /api/multipath/paths/:id/disable - Disable a path
async fn disable_path(
    State(state): State<MultiPathState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<SuccessResponse>, (StatusCode, Json<ErrorResponse>)> {
    state
        .router
        .disable_path(&id)
        .await
        .map_err(|e| {
            (
                StatusCode::NOT_FOUND,
                Json(ErrorResponse { error: e }),
            )
        })?;

    Ok(Json(SuccessResponse {
        message: format!("Path '{}' disabled", id),
    }))
}

/// GET /api/multipath/strategy - Get current routing strategy
async fn get_strategy(
    State(state): State<MultiPathState>,
) -> Json<RoutingStrategy> {
    Json(state.router.get_strategy().await)
}

/// POST /api/multipath/strategy - Set routing strategy
async fn set_strategy(
    State(state): State<MultiPathState>,
    Json(request): Json<SetStrategyRequest>,
) -> Json<SuccessResponse> {
    state.router.set_strategy(request.strategy).await;

    Json(SuccessResponse {
        message: "Routing strategy updated".to_string(),
    })
}

/// GET /api/multipath/stats - Get statistics
async fn get_stats(
    State(state): State<MultiPathState>,
) -> Json<StatsResponse> {
    let stats = state.router.get_stats().await;

    Json(StatsResponse {
        total_paths: stats.total_paths,
        active_paths: stats.active_paths,
        total_chunks_sent: stats.total_chunks_sent,
        total_bytes_sent: stats.total_bytes_sent,
        aggregate_bandwidth_bps: stats.aggregate_bandwidth_bps,
        aggregate_bandwidth_mbps: stats.aggregate_bandwidth_bps as f64 / 1_000_000.0,
    })
}
