//! 메모리 소유 장부: 캐릭터 존재는 저장된 스냅샷이 정하고, 소유만 따로 든다 (PostgreSQL 어댑터와 같은 규칙).

use async_trait::async_trait;
use living_world_domain::ids::AccountId;
use serde_json::json;

use super::MemoryStorage;
use crate::error::StorageError;
use crate::model::{AssignOutcome, AuditEntry, CLAIM_ACTION, CharacterOwnership};
use crate::port::{AdminAuditStore, CharacterRegistry};

#[async_trait]
impl CharacterRegistry for MemoryStorage {
    async fn characters(&self, world_id: &str) -> Result<Vec<CharacterOwnership>, StorageError> {
        let worlds = self.lock();
        let owners = self.lock_owners();
        let mut all: Vec<CharacterOwnership> = worlds
            .get(world_id)
            .and_then(|record| record.snapshot.as_ref())
            .map_or_else(Vec::new, |snapshot| {
                snapshot
                    .characters
                    .iter()
                    .map(|record| CharacterOwnership {
                        character_id: record.character_id,
                        owner: owners
                            .get(&(world_id.to_owned(), record.character_id))
                            .cloned(),
                    })
                    .collect()
            });
        all.sort_by_key(|entry| entry.character_id);
        Ok(all)
    }

    async fn owned_by(&self, world_id: &str, owner: &AccountId) -> Result<Vec<u64>, StorageError> {
        Ok(self
            .characters(world_id)
            .await?
            .into_iter()
            .filter(|entry| entry.owner.as_ref() == Some(owner))
            .map(|entry| entry.character_id)
            .collect())
    }

    async fn assign_owner(
        &self,
        world_id: &str,
        character_id: u64,
        owner: &AccountId,
    ) -> Result<AssignOutcome, StorageError> {
        let exists = self
            .characters(world_id)
            .await?
            .iter()
            .any(|entry| entry.character_id == character_id);
        if !exists {
            return Ok(AssignOutcome::NoSuchCharacter);
        }
        let mut owners = self.lock_owners();
        let key = (world_id.to_owned(), character_id);
        Ok(match owners.get(&key) {
            None => {
                owners.insert(key, owner.clone());
                AssignOutcome::Assigned
            }
            Some(existing) if existing == owner => AssignOutcome::AlreadyOwned,
            Some(_) => AssignOutcome::OwnedByOther,
        })
    }

    async fn claim_character(
        &self,
        world_id: &str,
        character_id: u64,
        owner: &AccountId,
        now_ms: u64,
    ) -> Result<AssignOutcome, StorageError> {
        let outcome = self.assign_owner(world_id, character_id, owner).await?;
        let mut audit = self.lock_audit();
        let id = u64::try_from(audit.len()).unwrap_or(u64::MAX) + 1;
        audit.push((
            world_id.to_owned(),
            AuditEntry {
                id,
                at_ms: now_ms,
                action: CLAIM_ACTION.to_owned(),
                subject: owner.0.clone(),
                detail: json!({ "character_id": character_id, "outcome": outcome.as_str() }),
            },
        ));
        Ok(outcome)
    }
}

#[async_trait]
impl AdminAuditStore for MemoryStorage {
    async fn audit_entries(
        &self,
        world_id: &str,
        limit: u32,
    ) -> Result<Vec<AuditEntry>, StorageError> {
        Ok(self
            .lock_audit()
            .iter()
            .rev()
            .filter(|(world, _)| world == world_id)
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|(_, entry)| entry.clone())
            .collect())
    }
}
