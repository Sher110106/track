use reqwest;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::fs::File;
use tokio::io::AsyncReadExt;

use crate::simulator::NetworkSimulator;

/// Comparison engine for testing ChunkStream vs HTTP
pub struct ComparisonEngine {
    simulator: Arc<NetworkSimulator>,
    chunkstream_url: String,
    http_server_url: String,
}

/// Result of a comparison test
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonResult {
    pub test_name: String,
    pub file_size_bytes: u64,
    pub packet_loss_percent: f32,
    pub latency_ms: u64,
    
    // ChunkStream results
    pub chunkstream_success: bool,
    pub chunkstream_duration_sec: f32,
    pub chunkstream_error: Option<String>,
    
    // HTTP results
    pub http_success: bool,
    pub http_duration_sec: f32,
    pub http_error: Option<String>,
    
    // Comparison
    pub winner: String,
}

/// Comparison test configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonConfig {
    pub file_path: PathBuf,
    pub packet_loss_percent: f32,
    pub latency_ms: u64,
    pub timeout_sec: u64,
}

impl ComparisonEngine {
    /// Create a new comparison engine
    pub fn new(
        simulator: Arc<NetworkSimulator>,
        chunkstream_url: String,
        http_server_url: String,
    ) -> Self {
        Self {
            simulator,
            chunkstream_url,
            http_server_url,
        }
    }

    /// Run a comparison test
    pub async fn run_comparison(&self, config: ComparisonConfig) -> Result<ComparisonResult, String> {
        let file_size = tokio::fs::metadata(&config.file_path)
            .await
            .map_err(|e| format!("Failed to get file metadata: {}", e))?
            .len();

        // Apply network conditions
        self.simulator
            .set_conditions(crate::simulator::NetworkConditions {
                packet_loss_percent: config.packet_loss_percent,
                latency_ms: config.latency_ms,
                enabled: true,
            })
            .await;

        // Test ChunkStream Pro
        let (cs_success, cs_duration, cs_error) = self
            .test_chunkstream(&config.file_path, config.timeout_sec)
            .await;

        // Test HTTP
        let (http_success, http_duration, http_error) = self
            .test_http(&config.file_path, config.timeout_sec)
            .await;

        // Reset simulator
        self.simulator.reset().await;

        // Determine winner
        let winner = if cs_success && !http_success {
            "ChunkStream Pro".to_string()
        } else if http_success && !cs_success {
            "HTTP".to_string()
        } else if cs_success && http_success {
            if cs_duration < http_duration {
                "ChunkStream Pro (faster)".to_string()
            } else {
                "HTTP (faster)".to_string()
            }
        } else {
            "Both failed".to_string()
        };

        Ok(ComparisonResult {
            test_name: format!(
                "{}% loss, {}ms latency",
                config.packet_loss_percent, config.latency_ms
            ),
            file_size_bytes: file_size,
            packet_loss_percent: config.packet_loss_percent,
            latency_ms: config.latency_ms,
            chunkstream_success: cs_success,
            chunkstream_duration_sec: cs_duration,
            chunkstream_error: cs_error,
            http_success,
            http_duration_sec: http_duration,
            http_error,
            winner,
        })
    }

    /// Test ChunkStream Pro transfer
    async fn test_chunkstream(
        &self,
        file_path: &PathBuf,
        timeout_sec: u64,
    ) -> (bool, f32, Option<String>) {
        let start = Instant::now();

        // Read file
        let mut file = match File::open(file_path).await {
            Ok(f) => f,
            Err(e) => return (false, 0.0, Some(format!("Failed to open file: {}", e))),
        };

        let mut contents = Vec::new();
        if let Err(e) = file.read_to_end(&mut contents).await {
            return (false, 0.0, Some(format!("Failed to read file: {}", e)));
        }

        // Upload via ChunkStream API
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_sec))
            .build()
            .unwrap();

        let form = match reqwest::multipart::Form::new()
            .text("priority", "Normal")
            .text("receiver_addr", "127.0.0.1:5001")
            .part(
                "file",
                reqwest::multipart::Part::bytes(contents)
                    .file_name(
                        file_path
                            .file_name()
                            .unwrap()
                            .to_string_lossy()
                            .to_string(),
                    )
                    .mime_str("application/octet-stream")
                    .unwrap(),
            ) {
            form => form,
        };

        let result = client
            .post(format!("{}/api/v1/upload", self.chunkstream_url))
            .multipart(form)
            .send()
            .await;

        let duration = start.elapsed().as_secs_f32();

        match result {
            Ok(resp) if resp.status().is_success() => (true, duration, None),
            Ok(resp) => (
                false,
                duration,
                Some(format!("HTTP {}: {}", resp.status(), resp.text().await.unwrap_or_default())),
            ),
            Err(e) => (false, duration, Some(format!("Request failed: {}", e))),
        }
    }

    /// Test HTTP transfer (simulated by uploading to a simple HTTP endpoint)
    async fn test_http(
        &self,
        file_path: &PathBuf,
        timeout_sec: u64,
    ) -> (bool, f32, Option<String>) {
        let start = Instant::now();

        // Read file
        let mut file = match File::open(file_path).await {
            Ok(f) => f,
            Err(e) => return (false, 0.0, Some(format!("Failed to open file: {}", e))),
        };

        let mut contents = Vec::new();
        if let Err(e) = file.read_to_end(&mut contents).await {
            return (false, 0.0, Some(format!("Failed to read file: {}", e)));
        }

        // Simulate HTTP upload (basic POST without erasure coding)
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(timeout_sec))
            .build()
            .unwrap();

        let result = client
            .post(format!("{}/upload", self.http_server_url))
            .body(contents)
            .send()
            .await;

        let duration = start.elapsed().as_secs_f32();

        match result {
            Ok(resp) if resp.status().is_success() => (true, duration, None),
            Ok(resp) => (
                false,
                duration,
                Some(format!("HTTP {}", resp.status())),
            ),
            Err(e) => {
                // Check if it's a timeout
                if e.is_timeout() {
                    (false, duration, Some("Timeout".to_string()))
                } else {
                    (false, duration, Some(format!("Connection error: {}", e)))
                }
            }
        }
    }

    /// Run pre-configured comparison scenarios
    pub async fn run_scenario_comparison(
        &self,
        file_path: PathBuf,
        scenario_name: &str,
    ) -> Result<ComparisonResult, String> {
        let scenarios = crate::simulator::NetworkSimulator::get_scenarios();
        
        let scenario = scenarios
            .iter()
            .find(|s| s.name == scenario_name)
            .ok_or_else(|| format!("Scenario '{}' not found", scenario_name))?;

        let config = ComparisonConfig {
            file_path,
            packet_loss_percent: scenario.packet_loss_percent,
            latency_ms: scenario.latency_ms,
            timeout_sec: 60,
        };

        self.run_comparison(config).await
    }

    /// Format comparison result for display
    pub fn format_result(result: &ComparisonResult) -> String {
        let mut output = String::new();
        
        output.push_str(&format!("\n⚖️  Comparison Results ({})\n", result.test_name));
        output.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
        output.push_str(&format!("File Size:      {:.2} MB\n", result.file_size_bytes as f64 / 1_048_576.0));
        output.push_str(&format!("Packet Loss:    {}%\n", result.packet_loss_percent));
        output.push_str(&format!("Latency:        {}ms\n", result.latency_ms));
        output.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n\n");
        
        output.push_str("Method              Success    Duration\n");
        output.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
        
        // ChunkStream
        output.push_str("ChunkStream Pro     ");
        if result.chunkstream_success {
            output.push_str(&format!("✅         {:.1}s\n", result.chunkstream_duration_sec));
        } else {
            output.push_str(&format!("❌         {:.1}s\n", result.chunkstream_duration_sec));
        }
        
        // HTTP
        output.push_str("HTTP Download       ");
        if result.http_success {
            output.push_str(&format!("✅         {:.1}s\n", result.http_duration_sec));
        } else {
            output.push_str(&format!("❌         {:.1}s\n", result.http_duration_sec));
        }
        
        output.push_str("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━\n");
        output.push_str(&format!("Winner: {} 🏆\n\n", result.winner));
        
        // Show errors if any
        if let Some(err) = &result.chunkstream_error {
            output.push_str(&format!("ChunkStream error: {}\n", err));
        }
        if let Some(err) = &result.http_error {
            output.push_str(&format!("HTTP error: {}\n", err));
        }
        
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_comparison_engine_creation() {
        let sim = Arc::new(NetworkSimulator::new());
        let engine = ComparisonEngine::new(
            sim,
            "http://localhost:3000".to_string(),
            "http://localhost:8080".to_string(),
        );
        
        assert_eq!(engine.chunkstream_url, "http://localhost:3000");
        assert_eq!(engine.http_server_url, "http://localhost:8080");
    }

    #[tokio::test]
    async fn test_format_result() {
        let result = ComparisonResult {
            test_name: "30% loss, 200ms latency".to_string(),
            file_size_bytes: 10485760, // 10 MB
            packet_loss_percent: 30.0,
            latency_ms: 200,
            chunkstream_success: true,
            chunkstream_duration_sec: 45.2,
            chunkstream_error: None,
            http_success: false,
            http_duration_sec: 30.0,
            http_error: Some("Timeout".to_string()),
            winner: "ChunkStream Pro".to_string(),
        };

        let formatted = ComparisonEngine::format_result(&result);
        
        assert!(formatted.contains("ChunkStream Pro"));
        assert!(formatted.contains("45.2s"));
        assert!(formatted.contains("30.0s"));
        assert!(formatted.contains("Winner: ChunkStream Pro"));
    }
}
