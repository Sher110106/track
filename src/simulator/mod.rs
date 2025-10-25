use rand::Rng;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{sleep, Duration};

/// Network Simulator for testing transfer resilience
pub struct NetworkSimulator {
    conditions: Arc<RwLock<NetworkConditions>>,
}

/// Network conditions configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConditions {
    /// Percentage of packets to drop (0-100)
    pub packet_loss_percent: f32,
    /// Additional latency in milliseconds
    pub latency_ms: u64,
    /// Whether simulation is enabled
    pub enabled: bool,
}

/// Pre-configured network scenarios
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scenario {
    pub name: String,
    pub description: String,
    pub packet_loss_percent: f32,
    pub latency_ms: u64,
}

impl NetworkSimulator {
    /// Create a new network simulator
    pub fn new() -> Self {
        Self {
            conditions: Arc::new(RwLock::new(NetworkConditions {
                packet_loss_percent: 0.0,
                latency_ms: 0,
                enabled: false,
            })),
        }
    }

    /// Set network conditions
    pub async fn set_conditions(&self, conditions: NetworkConditions) {
        let mut current = self.conditions.write().await;
        *current = conditions;
    }

    /// Get current network conditions
    pub async fn get_conditions(&self) -> NetworkConditions {
        self.conditions.read().await.clone()
    }

    /// Enable or disable simulation
    pub async fn set_enabled(&self, enabled: bool) {
        let mut current = self.conditions.write().await;
        current.enabled = enabled;
    }

    /// Check if a packet should be dropped
    pub async fn should_drop_packet(&self) -> bool {
        let conditions = self.conditions.read().await;
        
        if !conditions.enabled || conditions.packet_loss_percent <= 0.0 {
            return false;
        }

        let mut rng = rand::thread_rng();
        let roll: f32 = rng.gen_range(0.0..100.0);
        
        roll < conditions.packet_loss_percent
    }

    /// Apply latency delay
    pub async fn apply_latency(&self) {
        let conditions = self.conditions.read().await;
        
        if !conditions.enabled || conditions.latency_ms == 0 {
            return;
        }

        sleep(Duration::from_millis(conditions.latency_ms)).await;
    }

    /// Simulate network conditions for a packet
    /// Returns true if packet should be processed, false if dropped
    pub async fn simulate(&self) -> bool {
        if self.should_drop_packet().await {
            return false;
        }

        self.apply_latency().await;
        true
    }

    /// Get pre-configured scenarios
    pub fn get_scenarios() -> Vec<Scenario> {
        vec![
            Scenario {
                name: "f1-telemetry".to_string(),
                description: "Formula 1 race car transmitting telemetry at 300+ km/h".to_string(),
                packet_loss_percent: 15.0,
                latency_ms: 50,
            },
            Scenario {
                name: "disaster-zone".to_string(),
                description: "Emergency response team in disaster area with poor connectivity".to_string(),
                packet_loss_percent: 30.0,
                latency_ms: 200,
            },
            Scenario {
                name: "mobile-clinic".to_string(),
                description: "Rural mobile medical clinic with satellite internet".to_string(),
                packet_loss_percent: 20.0,
                latency_ms: 150,
            },
        ]
    }

    /// Apply a pre-configured scenario
    pub async fn apply_scenario(&self, scenario_name: &str) -> Result<(), String> {
        let scenarios = Self::get_scenarios();
        
        let scenario = scenarios
            .iter()
            .find(|s| s.name == scenario_name)
            .ok_or_else(|| format!("Scenario '{}' not found", scenario_name))?;

        self.set_conditions(NetworkConditions {
            packet_loss_percent: scenario.packet_loss_percent,
            latency_ms: scenario.latency_ms,
            enabled: true,
        })
        .await;

        Ok(())
    }

    /// Reset to default (no simulation)
    pub async fn reset(&self) {
        self.set_conditions(NetworkConditions {
            packet_loss_percent: 0.0,
            latency_ms: 0,
            enabled: false,
        })
        .await;
    }

    /// Get simulation statistics
    pub async fn get_stats(&self) -> SimulatorStats {
        let conditions = self.conditions.read().await;
        
        SimulatorStats {
            enabled: conditions.enabled,
            packet_loss_percent: conditions.packet_loss_percent,
            latency_ms: conditions.latency_ms,
        }
    }
}

impl Default for NetworkSimulator {
    fn default() -> Self {
        Self::new()
    }
}

/// Simulator statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulatorStats {
    pub enabled: bool,
    pub packet_loss_percent: f32,
    pub latency_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_simulator_creation() {
        let sim = NetworkSimulator::new();
        let conditions = sim.get_conditions().await;
        
        assert!(!conditions.enabled);
        assert_eq!(conditions.packet_loss_percent, 0.0);
        assert_eq!(conditions.latency_ms, 0);
    }

    #[tokio::test]
    async fn test_set_conditions() {
        let sim = NetworkSimulator::new();
        
        sim.set_conditions(NetworkConditions {
            packet_loss_percent: 30.0,
            latency_ms: 100,
            enabled: true,
        })
        .await;

        let conditions = sim.get_conditions().await;
        assert!(conditions.enabled);
        assert_eq!(conditions.packet_loss_percent, 30.0);
        assert_eq!(conditions.latency_ms, 100);
    }

    #[tokio::test]
    async fn test_scenarios() {
        let scenarios = NetworkSimulator::get_scenarios();
        assert_eq!(scenarios.len(), 3);
        
        let f1 = scenarios.iter().find(|s| s.name == "f1-telemetry").unwrap();
        assert_eq!(f1.packet_loss_percent, 15.0);
        assert_eq!(f1.latency_ms, 50);
    }

    #[tokio::test]
    async fn test_apply_scenario() {
        let sim = NetworkSimulator::new();
        
        sim.apply_scenario("f1-telemetry").await.unwrap();
        
        let conditions = sim.get_conditions().await;
        assert!(conditions.enabled);
        assert_eq!(conditions.packet_loss_percent, 15.0);
        assert_eq!(conditions.latency_ms, 50);
    }

    #[tokio::test]
    async fn test_packet_drop() {
        let sim = NetworkSimulator::new();
        
        // With 0% loss, should never drop
        sim.set_conditions(NetworkConditions {
            packet_loss_percent: 0.0,
            latency_ms: 0,
            enabled: true,
        })
        .await;

        for _ in 0..10 {
            assert!(!sim.should_drop_packet().await);
        }

        // With 100% loss, should always drop
        sim.set_conditions(NetworkConditions {
            packet_loss_percent: 100.0,
            latency_ms: 0,
            enabled: true,
        })
        .await;

        for _ in 0..10 {
            assert!(sim.should_drop_packet().await);
        }
    }

    #[tokio::test]
    async fn test_disabled_simulator() {
        let sim = NetworkSimulator::new();
        
        sim.set_conditions(NetworkConditions {
            packet_loss_percent: 100.0,
            latency_ms: 1000,
            enabled: false,
        })
        .await;

        // Should not drop packets when disabled
        assert!(!sim.should_drop_packet().await);
        
        // Should not apply latency when disabled
        let start = std::time::Instant::now();
        sim.apply_latency().await;
        let elapsed = start.elapsed();
        
        assert!(elapsed.as_millis() < 10); // Should be instant
    }
}
