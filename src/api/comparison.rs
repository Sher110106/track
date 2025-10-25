use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::comparison::{ComparisonConfig, ComparisonEngine, ComparisonResult};

/// API state for comparison endpoints
#[derive(Clone)]
pub struct ComparisonState {
    pub engine: Arc<ComparisonEngine>,
}

/// Request to run a comparison test
#[derive(Debug, Deserialize)]
pub struct RunComparisonRequest {
    pub file_path: String,
    pub packet_loss_percent: f32,
    pub latency_ms: u64,
    pub timeout_sec: Option<u64>,
}

/// Request to run a scenario comparison
#[derive(Debug, Deserialize)]
pub struct RunScenarioRequest {
    pub file_path: String,
    pub scenario: String,
}

/// Response for comparison operations
#[derive(Debug, Serialize)]
pub struct ComparisonResponse {
    pub result: ComparisonResult,
    pub formatted_output: String,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Create router for comparison endpoints
pub fn create_router(engine: Arc<ComparisonEngine>) -> Router {
    let state = ComparisonState { engine };

    Router::new()
        .route("/run", post(run_comparison))
        .route("/scenario", post(run_scenario_comparison))
        .route("/scenarios", get(list_scenarios))
        .with_state(state)
}

/// POST /api/comparison/run - Run a custom comparison test
async fn run_comparison(
    State(state): State<ComparisonState>,
    Json(request): Json<RunComparisonRequest>,
) -> Result<Json<ComparisonResponse>, (StatusCode, Json<ErrorResponse>)> {
    let config = ComparisonConfig {
        file_path: request.file_path.into(),
        packet_loss_percent: request.packet_loss_percent,
        latency_ms: request.latency_ms,
        timeout_sec: request.timeout_sec.unwrap_or(60),
    };

    match state.engine.run_comparison(config).await {
        Ok(result) => {
            let formatted = ComparisonEngine::format_result(&result);
            Ok(Json(ComparisonResponse {
                result,
                formatted_output: formatted,
            }))
        }
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse { error: e }),
        )),
    }
}

/// POST /api/comparison/scenario - Run a pre-configured scenario comparison
async fn run_scenario_comparison(
    State(state): State<ComparisonState>,
    Json(request): Json<RunScenarioRequest>,
) -> Result<Json<ComparisonResponse>, (StatusCode, Json<ErrorResponse>)> {
    match state
        .engine
        .run_scenario_comparison(request.file_path.into(), &request.scenario)
        .await
    {
        Ok(result) => {
            let formatted = ComparisonEngine::format_result(&result);
            Ok(Json(ComparisonResponse {
                result,
                formatted_output: formatted,
            }))
        }
        Err(e) => Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse { error: e }),
        )),
    }
}

/// GET /api/comparison/scenarios - List available scenarios
async fn list_scenarios() -> Json<Vec<crate::simulator::Scenario>> {
    Json(crate::simulator::NetworkSimulator::get_scenarios())
}
