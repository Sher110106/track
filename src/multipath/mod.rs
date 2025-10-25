use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;

/// Multi-path routing manager
pub struct MultiPathRouter {
    paths: Arc<RwLock<HashMap<String, NetworkPath>>>,
    strategy: Arc<RwLock<RoutingStrategy>>,
    stats: Arc<RwLock<MultiPathStats>>,
}

/// Network path configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPath {
    pub id: String,
    pub name: String,
    pub local_addr: Option<SocketAddr>,
    pub remote_addr: SocketAddr,
    pub enabled: bool,
    pub priority: u8,
    
    // Runtime stats
    pub rtt_ms: Option<u64>,
    pub chunks_sent: u64,
    pub bytes_sent: u64,
    #[serde(skip)]
    pub last_used: Option<Instant>,
    pub failures: u64,
}

/// Routing strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoutingStrategy {
    /// Round-robin between active paths
    RoundRobin,
    /// Send on path with lowest RTT
    LowestLatency,
    /// Send on path with highest bandwidth
    HighestBandwidth,
    /// Load balance based on current usage
    LoadBalance,
    /// Use all paths simultaneously
    Concurrent,
}

/// Multi-path statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiPathStats {
    pub total_paths: usize,
    pub active_paths: usize,
    pub total_chunks_sent: u64,
    pub total_bytes_sent: u64,
    pub aggregate_bandwidth_bps: u64,
}

/// Path selection result
#[derive(Debug, Clone)]
pub struct PathSelection {
    pub path_id: String,
    pub path: NetworkPath,
}

impl MultiPathRouter {
    /// Create a new multi-path router
    pub fn new() -> Self {
        Self {
            paths: Arc::new(RwLock::new(HashMap::new())),
            strategy: Arc::new(RwLock::new(RoutingStrategy::RoundRobin)),
            stats: Arc::new(RwLock::new(MultiPathStats {
                total_paths: 0,
                active_paths: 0,
                total_chunks_sent: 0,
                total_bytes_sent: 0,
                aggregate_bandwidth_bps: 0,
            })),
        }
    }

    /// Add a new network path
    pub async fn add_path(&self, path: NetworkPath) -> Result<(), String> {
        let mut paths = self.paths.write().await;
        
        if paths.contains_key(&path.id) {
            return Err(format!("Path '{}' already exists", path.id));
        }

        paths.insert(path.id.clone(), path);
        drop(paths); // Release lock before calling update_stats
        
        // Update stats
        self.update_stats().await;
        
        Ok(())
    }

    /// Remove a network path
    pub async fn remove_path(&self, path_id: &str) -> Result<(), String> {
        let mut paths = self.paths.write().await;
        
        if paths.remove(path_id).is_none() {
            return Err(format!("Path '{}' not found", path_id));
        }

        // Update stats
        drop(paths);
        self.update_stats().await;
        
        Ok(())
    }

    /// Enable a path
    pub async fn enable_path(&self, path_id: &str) -> Result<(), String> {
        let mut paths = self.paths.write().await;
        
        let path = paths
            .get_mut(path_id)
            .ok_or_else(|| format!("Path '{}' not found", path_id))?;
        
        path.enabled = true;
        
        drop(paths);
        self.update_stats().await;
        
        Ok(())
    }

    /// Disable a path
    pub async fn disable_path(&self, path_id: &str) -> Result<(), String> {
        let mut paths = self.paths.write().await;
        
        let path = paths
            .get_mut(path_id)
            .ok_or_else(|| format!("Path '{}' not found", path_id))?;
        
        path.enabled = false;
        
        drop(paths);
        self.update_stats().await;
        
        Ok(())
    }

    /// Get all paths
    pub async fn list_paths(&self) -> Vec<NetworkPath> {
        let paths = self.paths.read().await;
        paths.values().cloned().collect()
    }

    /// Get a specific path
    pub async fn get_path(&self, path_id: &str) -> Option<NetworkPath> {
        let paths = self.paths.read().await;
        paths.get(path_id).cloned()
    }

    /// Set routing strategy
    pub async fn set_strategy(&self, strategy: RoutingStrategy) {
        let mut current = self.strategy.write().await;
        *current = strategy;
    }

    /// Get current routing strategy
    pub async fn get_strategy(&self) -> RoutingStrategy {
        self.strategy.read().await.clone()
    }

    /// Select next path for chunk transmission
    pub async fn select_path(&self) -> Option<PathSelection> {
        let paths = self.paths.read().await;
        let strategy = self.strategy.read().await;

        let active_paths: Vec<_> = paths
            .values()
            .filter(|p| p.enabled)
            .cloned()
            .collect();

        if active_paths.is_empty() {
            return None;
        }

        let selected = match *strategy {
            RoutingStrategy::RoundRobin => self.select_round_robin(&active_paths),
            RoutingStrategy::LowestLatency => self.select_lowest_latency(&active_paths),
            RoutingStrategy::HighestBandwidth => self.select_highest_bandwidth(&active_paths),
            RoutingStrategy::LoadBalance => self.select_load_balance(&active_paths),
            RoutingStrategy::Concurrent => self.select_concurrent(&active_paths),
        };

        selected.map(|path| PathSelection {
            path_id: path.id.clone(),
            path,
        })
    }

    /// Record chunk sent on a path
    pub async fn record_chunk_sent(&self, path_id: &str, bytes: u64) {
        let mut paths = self.paths.write().await;
        
        if let Some(path) = paths.get_mut(path_id) {
            path.chunks_sent += 1;
            path.bytes_sent += bytes;
            path.last_used = Some(Instant::now());
        }

        drop(paths);
        self.update_stats().await;
    }

    /// Update path RTT
    pub async fn update_rtt(&self, path_id: &str, rtt_ms: u64) {
        let mut paths = self.paths.write().await;
        
        if let Some(path) = paths.get_mut(path_id) {
            path.rtt_ms = Some(rtt_ms);
        }
    }

    /// Record path failure
    pub async fn record_failure(&self, path_id: &str) {
        let mut paths = self.paths.write().await;
        
        if let Some(path) = paths.get_mut(path_id) {
            path.failures += 1;
        }
    }

    /// Get statistics
    pub async fn get_stats(&self) -> MultiPathStats {
        self.stats.read().await.clone()
    }

    /// Update statistics
    async fn update_stats(&self) {
        let paths = self.paths.read().await;
        let mut stats = self.stats.write().await;

        stats.total_paths = paths.len();
        stats.active_paths = paths.values().filter(|p| p.enabled).count();
        stats.total_chunks_sent = paths.values().map(|p| p.chunks_sent).sum();
        stats.total_bytes_sent = paths.values().map(|p| p.bytes_sent).sum();

        // Calculate aggregate bandwidth (simplified)
        stats.aggregate_bandwidth_bps = paths
            .values()
            .filter(|p| p.enabled)
            .map(|p| {
                // Estimate bandwidth based on recent sends
                if let Some(last_used) = p.last_used {
                    let elapsed = last_used.elapsed().as_secs_f64();
                    if elapsed > 0.0 && elapsed < 5.0 {
                        // Active in last 5 seconds
                        (p.bytes_sent as f64 * 8.0 / elapsed) as u64
                    } else {
                        0
                    }
                } else {
                    0
                }
            })
            .sum();
    }

    // Selection strategies
    fn select_round_robin(&self, paths: &[NetworkPath]) -> Option<NetworkPath> {
        // Simple: select path with least chunks sent
        paths
            .iter()
            .min_by_key(|p| p.chunks_sent)
            .cloned()
    }

    fn select_lowest_latency(&self, paths: &[NetworkPath]) -> Option<NetworkPath> {
        paths
            .iter()
            .filter(|p| p.rtt_ms.is_some())
            .min_by_key(|p| p.rtt_ms.unwrap())
            .cloned()
            .or_else(|| paths.first().cloned())
    }

    fn select_highest_bandwidth(&self, paths: &[NetworkPath]) -> Option<NetworkPath> {
        // Select path with highest bytes_sent (rough bandwidth estimate)
        paths
            .iter()
            .max_by_key(|p| {
                if let Some(last_used) = p.last_used {
                    let elapsed = last_used.elapsed().as_secs_f64();
                    if elapsed > 0.0 {
                        (p.bytes_sent as f64 / elapsed) as u64
                    } else {
                        0
                    }
                } else {
                    0
                }
            })
            .cloned()
            .or_else(|| paths.first().cloned())
    }

    fn select_load_balance(&self, paths: &[NetworkPath]) -> Option<NetworkPath> {
        // Select path with lowest current load
        paths
            .iter()
            .min_by_key(|p| p.bytes_sent)
            .cloned()
    }

    fn select_concurrent(&self, paths: &[NetworkPath]) -> Option<NetworkPath> {
        // For concurrent, just return first path
        // Real implementation would return all paths
        paths.first().cloned()
    }
}

impl Default for MultiPathRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkPath {
    /// Create a new network path
    pub fn new(id: String, name: String, remote_addr: SocketAddr) -> Self {
        Self {
            id,
            name,
            local_addr: None,
            remote_addr,
            enabled: true,
            priority: 100,
            rtt_ms: None,
            chunks_sent: 0,
            bytes_sent: 0,
            last_used: None,
            failures: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_router_creation() {
        let router = MultiPathRouter::new();
        let paths = router.list_paths().await;
        assert_eq!(paths.len(), 0);
    }

    #[tokio::test]
    async fn test_add_path() {
        let router = MultiPathRouter::new();
        
        let path = NetworkPath::new(
            "path1".to_string(),
            "WiFi".to_string(),
            "192.168.1.1:5001".parse().unwrap(),
        );

        router.add_path(path).await.unwrap();
        
        let paths = router.list_paths().await;
        assert_eq!(paths.len(), 1);
        assert_eq!(paths[0].id, "path1");
    }

    #[tokio::test]
    async fn test_remove_path() {
        let router = MultiPathRouter::new();
        
        let path = NetworkPath::new(
            "path1".to_string(),
            "WiFi".to_string(),
            "192.168.1.1:5001".parse().unwrap(),
        );

        router.add_path(path).await.unwrap();
        router.remove_path("path1").await.unwrap();
        
        let paths = router.list_paths().await;
        assert_eq!(paths.len(), 0);
    }

    #[tokio::test]
    async fn test_enable_disable_path() {
        let router = MultiPathRouter::new();
        
        let path = NetworkPath::new(
            "path1".to_string(),
            "WiFi".to_string(),
            "192.168.1.1:5001".parse().unwrap(),
        );

        router.add_path(path).await.unwrap();
        router.disable_path("path1").await.unwrap();
        
        let path = router.get_path("path1").await.unwrap();
        assert!(!path.enabled);

        router.enable_path("path1").await.unwrap();
        let path = router.get_path("path1").await.unwrap();
        assert!(path.enabled);
    }

    #[tokio::test]
    async fn test_path_selection() {
        let router = MultiPathRouter::new();
        
        router.add_path(NetworkPath::new(
            "path1".to_string(),
            "WiFi".to_string(),
            "192.168.1.1:5001".parse().unwrap(),
        )).await.unwrap();

        router.add_path(NetworkPath::new(
            "path2".to_string(),
            "Ethernet".to_string(),
            "192.168.1.1:5002".parse().unwrap(),
        )).await.unwrap();

        let selection = router.select_path().await;
        assert!(selection.is_some());
    }

    #[tokio::test]
    async fn test_routing_strategies() {
        let router = MultiPathRouter::new();
        
        router.set_strategy(RoutingStrategy::LowestLatency).await;
        assert!(matches!(
            router.get_strategy().await,
            RoutingStrategy::LowestLatency
        ));

        router.set_strategy(RoutingStrategy::RoundRobin).await;
        assert!(matches!(
            router.get_strategy().await,
            RoutingStrategy::RoundRobin
        ));
    }
}
