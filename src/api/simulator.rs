use axum::{
    extract::State,
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::simulator::{NetworkSimulator, Scenario};

/// API state for simulator endpoints
#[derive(Clone)]
pub struct SimulatorState {
    pub simulator: Arc<NetworkSimulator>,
}

/// Request to update network conditions
#[derive(Debug, Deserialize)]
pub struct UpdateConditionsRequest {
    pub packet_loss_percent: Option<f32>,
    pub latency_ms: Option<u64>,
    pub enabled: Option<bool>,
}

/// Response for conditions endpoint
#[derive(Debug, Serialize)]
pub struct ConditionsResponse {
    pub packet_loss_percent: f32,
    pub latency_ms: u64,
    pub enabled: bool,
}

/// Request to apply a scenario
#[derive(Debug, Deserialize)]
pub struct ApplyScenarioRequest {
    pub scenario: String,
}

/// Response for scenario operations
#[derive(Debug, Serialize)]
pub struct ScenarioResponse {
    pub message: String,
    pub scenario: String,
}

/// Error response
#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
}

/// Create router for simulator endpoints
pub fn create_router(simulator: Arc<NetworkSimulator>) -> Router {
    let state = SimulatorState { simulator };

    Router::new()
        .route("/conditions", get(get_conditions))
        .route("/conditions", post(update_conditions))
        .route("/scenarios", get(list_scenarios))
        .route("/scenarios/apply", post(apply_scenario))
        .route("/reset", post(reset_simulator))
        .route("/enable", post(enable_simulator))
        .route("/disable", post(disable_simulator))
        .with_state(state)
}

/// GET /api/simulator/conditions - Get current network conditions
async fn get_conditions(
    State(state): State<SimulatorState>,
) -> Result<Json<ConditionsResponse>, StatusCode> {
    let conditions = state.simulator.get_conditions().await;

    Ok(Json(ConditionsResponse {
        packet_loss_percent: conditions.packet_loss_percent,
        latency_ms: conditions.latency_ms,
        enabled: conditions.enabled,
    }))
}

/// POST /api/simulator/conditions - Update network conditions
async fn update_conditions(
    State(state): State<SimulatorState>,
    Json(request): Json<UpdateConditionsRequest>,
) -> Result<Json<ConditionsResponse>, StatusCode> {
    let mut current = state.simulator.get_conditions().await;

    // Update fields that were provided
    if let Some(loss) = request.packet_loss_percent {
        if loss < 0.0 || loss > 100.0 {
            return Err(StatusCode::BAD_REQUEST);
        }
        current.packet_loss_percent = loss;
    }

    if let Some(latency) = request.latency_ms {
        current.latency_ms = latency;
    }

    if let Some(enabled) = request.enabled {
        current.enabled = enabled;
    }

    state.simulator.set_conditions(current.clone()).await;

    Ok(Json(ConditionsResponse {
        packet_loss_percent: current.packet_loss_percent,
        latency_ms: current.latency_ms,
        enabled: current.enabled,
    }))
}

/// GET /api/simulator/scenarios - List available scenarios
async fn list_scenarios() -> Json<Vec<Scenario>> {
    Json(NetworkSimulator::get_scenarios())
}

/// POST /api/simulator/scenarios/apply - Apply a pre-configured scenario
async fn apply_scenario(
    State(state): State<SimulatorState>,
    Json(request): Json<ApplyScenarioRequest>,
) -> Result<Json<ScenarioResponse>, (StatusCode, Json<ErrorResponse>)> {
    match state.simulator.apply_scenario(&request.scenario).await {
        Ok(_) => Ok(Json(ScenarioResponse {
            message: format!("Scenario '{}' applied successfully", request.scenario),
            scenario: request.scenario,
        })),
        Err(e) => Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse { error: e }),
        )),
    }
}

/// POST /api/simulator/reset - Reset simulator to default (disabled)
async fn reset_simulator(
    State(state): State<SimulatorState>,
) -> Json<ConditionsResponse> {
    state.simulator.reset().await;
    let conditions = state.simulator.get_conditions().await;

    Json(ConditionsResponse {
        packet_loss_percent: conditions.packet_loss_percent,
        latency_ms: conditions.latency_ms,
        enabled: conditions.enabled,
    })
}

/// POST /api/simulator/enable - Enable simulator with current conditions
async fn enable_simulator(
    State(state): State<SimulatorState>,
) -> Json<ConditionsResponse> {
    state.simulator.set_enabled(true).await;
    let conditions = state.simulator.get_conditions().await;

    Json(ConditionsResponse {
        packet_loss_percent: conditions.packet_loss_percent,
        latency_ms: conditions.latency_ms,
        enabled: conditions.enabled,
    })
}

/// POST /api/simulator/disable - Disable simulator
async fn disable_simulator(
    State(state): State<SimulatorState>,
) -> Json<ConditionsResponse> {
    state.simulator.set_enabled(false).await;
    let conditions = state.simulator.get_conditions().await;

    Json(ConditionsResponse {
        packet_loss_percent: conditions.packet_loss_percent,
        latency_ms: conditions.latency_ms,
        enabled: conditions.enabled,
    })
}
