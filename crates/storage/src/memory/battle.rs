//! 메모리 전투 기록 저장소 (시험·개발용).

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;

use crate::error::StorageError;
use crate::model::{BattleRecord, BattleRecordMeta, RetentionLimits};
use crate::port::BattleRecordStore;

/// `(world_id, battle_id)` 로 찾는 기록 표.
#[derive(Debug, Default)]
pub struct MemoryBattleRecords {
    records: Mutex<BTreeMap<(String, u64), BattleRecord>>,
}

impl MemoryBattleRecords {
    pub fn new() -> MemoryBattleRecords {
        MemoryBattleRecords::default()
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<(String, u64), BattleRecord>> {
        self.records
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[async_trait]
impl BattleRecordStore for MemoryBattleRecords {
    async fn save_battle_record(
        &self,
        world_id: &str,
        record: &BattleRecord,
        limits: RetentionLimits,
    ) -> Result<u32, StorageError> {
        let mut records = self.lock();
        let mut stored = record.clone();
        stored.meta.size_bytes = stored.payload.len() as u64;
        records.insert((world_id.to_owned(), record.meta.battle_id), stored);
        let character = record.meta.character_id;
        let mut removed = 0;
        for (highlight, keep) in [(false, limits.normal), (true, limits.protected)] {
            // 키가 전투 ID 순이라 앞쪽이 오래된 기록이다.
            let mine: Vec<(String, u64)> = records
                .iter()
                .filter(|((world, _), r)| {
                    world == world_id
                        && r.meta.character_id == character
                        && r.meta.highlight == highlight
                })
                .map(|(key, _)| key.clone())
                .collect();
            let excess = mine.len().saturating_sub(keep as usize);
            for key in mine.into_iter().take(excess) {
                records.remove(&key);
                removed += 1;
            }
        }
        Ok(removed)
    }

    async fn list_battle_records(
        &self,
        world_id: &str,
        character_id: u64,
        before: Option<u64>,
        limit: u32,
    ) -> Result<Vec<BattleRecordMeta>, StorageError> {
        Ok(self
            .lock()
            .iter()
            .rev()
            .filter(|((world, id), r)| {
                world == world_id
                    && r.meta.character_id == character_id
                    && before.is_none_or(|before| *id < before)
            })
            .take(limit as usize)
            .map(|(_, r)| r.meta.clone())
            .collect())
    }

    async fn battle_record(
        &self,
        world_id: &str,
        battle_id: u64,
    ) -> Result<Option<(BattleRecordMeta, Vec<u8>)>, StorageError> {
        Ok(self
            .lock()
            .get(&(world_id.to_owned(), battle_id))
            .map(|r| (r.meta.clone(), r.payload.clone())))
    }

    async fn battle_seed_log(
        &self,
        world_id: &str,
        battle_id: u64,
    ) -> Result<Option<Vec<u8>>, StorageError> {
        Ok(self
            .lock()
            .get(&(world_id.to_owned(), battle_id))
            .map(|r| r.seed_log.clone()))
    }

    async fn prune_battle_records(&self, cutoff_ms: i64) -> Result<u64, StorageError> {
        let mut records = self.lock();
        let before = records.len();
        records.retain(|_, r| r.meta.ended_at_ms >= cutoff_ms);
        Ok((before - records.len()) as u64)
    }

    async fn delete_character_battle_records(
        &self,
        world_id: &str,
        character_id: u64,
    ) -> Result<u64, StorageError> {
        let mut records = self.lock();
        let before = records.len();
        records.retain(|(world, _), r| !(world == world_id && r.meta.character_id == character_id));
        Ok((before - records.len()) as u64)
    }
}
