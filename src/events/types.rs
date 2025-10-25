use crate::chunk::Priority;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum TransferEvent {
    TransferStarted {
        session_id: String,
        file_name: String,
        file_size: u64,
        priority: Priority,
    },

    ChunkTransferred {
        session_id: String,
        chunk_number: u32,
        total_chunks: u32,
        bytes_transferred: u64,
    },

    TransferProgress {
        session_id: String,
        progress_percent: f32,
        speed_mbps: f32,
    },

    TransferCompleted {
        session_id: String,
        duration_sec: f32,
        average_speed_mbps: f32,
    },

    TransferFailed {
        session_id: String,
        error: String,
    },

    TransferPaused {
        session_id: String,
    },

    TransferResumed {
        session_id: String,
    },
}
