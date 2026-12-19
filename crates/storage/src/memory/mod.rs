//! 메모리 저장소: DB 없이 포트를 쓰는 시험·개발용 구현.

mod accounts;
mod ai_usage;
mod ai_worker_status;
mod battle;
mod catalog;
mod characters;
mod chat;
mod commands;
mod npc_memory;
mod ops;
mod review;

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use living_world_domain::ids::AccountId;
use living_world_protocol::{EventSeq, WorldEvent};

use crate::error::StorageError;
use crate::model::{AuditEntry, CharacterEvent, PersistedWorld};
use crate::ops::PauseState;
use crate::port::WorldStorage;

pub use ai_usage::MemoryAiUsage;
pub use ai_worker_status::MemoryAiWorkerStatus;
pub use battle::MemoryBattleRecords;
pub use npc_memory::MemoryNpcMemory;
pub use review::MemoryReviews;

/// 월드별 메모리 기록.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    worlds: Mutex<HashMap<String, Record>>,
    catalog: Mutex<catalog::MemoryCatalog>,
    commands: Mutex<commands::MemoryCommands>,
    owners: Mutex<HashMap<(String, u64), AccountId>>,
    audit: Mutex<Vec<(String, AuditEntry)>>,
    accounts: Mutex<accounts::MemoryAccounts>,
    chat: Mutex<chat::MemoryChat>,
    control: Mutex<HashMap<String, PauseState>>,
}

impl MemoryStorage {
    pub fn new() -> MemoryStorage {
        MemoryStorage::default()
    }

    fn lock_owners(&self) -> MutexGuard<'_, HashMap<(String, u64), AccountId>> {
        self.owners
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_chat(&self) -> MutexGuard<'_, chat::MemoryChat> {
        self.chat
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_control(&self) -> MutexGuard<'_, HashMap<String, PauseState>> {
        self.control
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_audit(&self) -> MutexGuard<'_, Vec<(String, AuditEntry)>> {
        self.audit
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_accounts(&self) -> MutexGuard<'_, accounts::MemoryAccounts> {
        self.accounts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Record>> {
        self.worlds
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[async_trait]
impl WorldStorage for MemoryStorage {
    async fn load(&self, world_id: &str) -> Result<Option<PersistedWorld>, StorageError> {
        Ok(self
            .lock()
            .get(world_id)
            .and_then(|record| record.snapshot.clone()))
    }

    async fn commit(
        &self,
        world_id: &str,
        events: &[CharacterEvent],
        world: &PersistedWorld,
    ) -> Result<(), StorageError> {
        let mut worlds = self.lock();
        let record = worlds.entry(world_id.to_owned()).or_default();
        for CharacterEvent {
            character_id,
            event,
        } in events
        {
            let key = (*character_id, event.seq.0);
            if let Entry::Vacant(slot) = record.events.entry(key) {
                slot.insert(event.clone());
                record.logged_at_us.insert(key, now_us());
            }
        }
        let mut owners = self.lock_owners();
        for character in &world.characters {
            if let Some(owner) = &character.owner {
                // 소유는 새 캐릭터를 처음 남길 때만 정해진다 (있는 소유는 바꾸지 않는다).
                owners
                    .entry((world_id.to_owned(), character.character_id))
                    .or_insert_with(|| owner.clone());
            }
        }
        record.snapshot = Some(world.clone());
        Ok(())
    }

    async fn events_after(
        &self,
        world_id: &str,
        character_id: u64,
        after: EventSeq,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError> {
        let worlds = self.lock();
        Ok(worlds.get(world_id).map_or_else(Vec::new, |record| {
            record
                .events
                .range((character_id, after.0 + 1)..=(character_id, u64::MAX))
                .take(limit as usize)
                .map(|(_, event)| event.clone())
                .collect()
        }))
    }

    async fn recent_events(
        &self,
        world_id: &str,
        character_id: u64,
        limit: u32,
    ) -> Result<Vec<WorldEvent>, StorageError> {
        let worlds = self.lock();
        let mut events: Vec<WorldEvent> = worlds.get(world_id).map_or_else(Vec::new, |record| {
            record
                .events
                .range((character_id, 0)..=(character_id, u64::MAX))
                .map(|(_, event)| event)
                .rev()
                .take(limit as usize)
                .cloned()
                .collect()
        });
        events.reverse();
        Ok(events)
    }
}

/// 지금 시각 (Unix 마이크로초).
fn now_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX)
        })
}

#[derive(Debug, Default)]
struct Record {
    /// `(캐릭터, 순번)` 순.
    events: BTreeMap<(u64, u64), WorldEvent>,
    /// 이벤트를 저장한 시각 (Unix 마이크로초, 같은 키).
    logged_at_us: BTreeMap<(u64, u64), u64>,
    snapshot: Option<PersistedWorld>,
}

#[cfg(test)]
mod tests;
