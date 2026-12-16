//! 메모리 ai-worker 상태 보고 저장소 (시험·개발용).

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use living_world_protocol::AiStatus;

use crate::error::StorageError;
use crate::port::AiWorkerStatusStore;

/// 월드별 마지막 보고.
#[derive(Debug, Default)]
pub struct MemoryAiWorkerStatus {
    rows: Mutex<BTreeMap<String, (u64, AiStatus)>>,
}

impl MemoryAiWorkerStatus {
    pub fn new() -> MemoryAiWorkerStatus {
        MemoryAiWorkerStatus::default()
    }
}

#[async_trait]
impl AiWorkerStatusStore for MemoryAiWorkerStatus {
    async fn put_ai_worker_status(
        &self,
        world_id: &str,
        at_ms: u64,
        status: &AiStatus,
    ) -> Result<(), StorageError> {
        self.rows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(world_id.to_owned(), (at_ms, status.clone()));
        Ok(())
    }

    async fn ai_worker_status(
        &self,
        world_id: &str,
    ) -> Result<Option<(u64, AiStatus)>, StorageError> {
        Ok(self
            .rows
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(world_id)
            .cloned())
    }
}
