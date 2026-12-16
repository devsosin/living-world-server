//! 메모리 NPC 기억 저장소 (시험·개발용).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;

use crate::error::StorageError;
use crate::model::NpcMemoryRecord;
use crate::port::NpcMemoryStore;

/// `(월드, NPC)` 별 기억 표.
#[derive(Debug, Default)]
pub struct MemoryNpcMemory {
    rows: Mutex<BTreeMap<(String, String), NpcMemoryRecord>>,
}

impl MemoryNpcMemory {
    pub fn new() -> MemoryNpcMemory {
        MemoryNpcMemory::default()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<(String, String), NpcMemoryRecord>> {
        self.rows
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[async_trait]
impl NpcMemoryStore for MemoryNpcMemory {
    async fn save_npc_memories(
        &self,
        world_id: &str,
        records: &[NpcMemoryRecord],
    ) -> Result<(), StorageError> {
        let mut table = self.lock();
        for record in records {
            table.insert((world_id.to_owned(), record.npc_id.clone()), record.clone());
        }
        Ok(())
    }

    async fn npc_memories(&self, world_id: &str) -> Result<Vec<NpcMemoryRecord>, StorageError> {
        Ok(self
            .lock()
            .iter()
            .filter(|((world, _), _)| world == world_id)
            .map(|(_, record)| record.clone())
            .collect())
    }
}
