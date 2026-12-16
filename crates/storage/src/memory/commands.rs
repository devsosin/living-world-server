//! 메모리 명령 큐: PostgreSQL 구현과 같은 규칙(멱등 키·lease·시도 횟수)을 지키는 시험·단일 프로세스용.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard};

use async_trait::async_trait;
use serde_json::Value;

use super::MemoryStorage;
use crate::commands::{ClaimedCommand, CommandState, MAX_ATTEMPTS, NewCommand, Submitted};
use crate::error::StorageError;
use crate::port::CommandQueue;

/// 메모리 명령 큐 상태.
#[derive(Debug, Default)]
pub(super) struct MemoryCommands {
    rows: BTreeMap<u64, Row>,
    last_id: u64,
}

#[derive(Debug)]
struct Row {
    world_id: String,
    kind: String,
    payload: Value,
    idempotency_key: String,
    state: CommandState,
    attempts: u32,
    leased_by: Option<String>,
    lease_until_ms: u64,
    finished_ms: Option<u64>,
}

impl Row {
    /// 지금 집을 수 있나: 대기 중이거나 lease 가 만료됐다.
    fn claimable(&self, now_ms: u64) -> bool {
        match self.state {
            CommandState::Queued => true,
            CommandState::Leased => self.lease_until_ms <= now_ms,
            CommandState::Done | CommandState::Failed => false,
        }
    }
}

impl MemoryStorage {
    fn commands(&self) -> MutexGuard<'_, MemoryCommands> {
        lock(&self.commands)
    }
}

fn lock(commands: &Mutex<MemoryCommands>) -> MutexGuard<'_, MemoryCommands> {
    commands
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[async_trait]
impl CommandQueue for MemoryStorage {
    async fn submit(&self, command: NewCommand, _now_ms: u64) -> Result<Submitted, StorageError> {
        let mut queue = self.commands();
        if let Some((id, _)) = queue.rows.iter().find(|(_, row)| {
            row.world_id == command.world_id && row.idempotency_key == command.idempotency_key
        }) {
            return Ok(Submitted::Duplicate(*id));
        }
        queue.last_id += 1;
        let id = queue.last_id;
        queue.rows.insert(
            id,
            Row {
                world_id: command.world_id,
                kind: command.kind,
                payload: command.payload,
                idempotency_key: command.idempotency_key,
                state: CommandState::Queued,
                attempts: 0,
                leased_by: None,
                lease_until_ms: 0,
                finished_ms: None,
            },
        );
        Ok(Submitted::Queued(id))
    }

    async fn claim(
        &self,
        world_id: &str,
        consumer: &str,
        lease_ms: u64,
        now_ms: u64,
    ) -> Result<Option<ClaimedCommand>, StorageError> {
        let mut queue = self.commands();
        for row in queue.rows.values_mut() {
            if row.world_id == world_id && row.claimable(now_ms) && row.attempts >= MAX_ATTEMPTS {
                row.state = CommandState::Failed;
                row.finished_ms = Some(now_ms);
            }
        }
        let Some((id, row)) = queue
            .rows
            .iter_mut()
            .find(|(_, row)| row.world_id == world_id && row.claimable(now_ms))
        else {
            return Ok(None);
        };
        row.state = CommandState::Leased;
        row.attempts += 1;
        row.leased_by = Some(consumer.to_owned());
        row.lease_until_ms = now_ms.saturating_add(lease_ms);
        Ok(Some(ClaimedCommand {
            id: *id,
            kind: row.kind.clone(),
            payload: row.payload.clone(),
            idempotency_key: row.idempotency_key.clone(),
            attempts: row.attempts,
        }))
    }

    async fn heartbeat(
        &self,
        id: u64,
        consumer: &str,
        lease_ms: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError> {
        let mut queue = self.commands();
        let Some(row) = queue.rows.get_mut(&id) else {
            return Ok(false);
        };
        if row.state != CommandState::Leased || row.leased_by.as_deref() != Some(consumer) {
            return Ok(false);
        }
        row.lease_until_ms = now_ms.saturating_add(lease_ms);
        Ok(true)
    }

    async fn complete(
        &self,
        id: u64,
        consumer: &str,
        failed: bool,
        _outcome: Value,
        now_ms: u64,
    ) -> Result<bool, StorageError> {
        let mut queue = self.commands();
        let Some(row) = queue.rows.get_mut(&id) else {
            return Ok(false);
        };
        if row.state != CommandState::Leased || row.leased_by.as_deref() != Some(consumer) {
            return Ok(false);
        }
        row.state = if failed {
            CommandState::Failed
        } else {
            CommandState::Done
        };
        row.finished_ms = Some(now_ms);
        Ok(true)
    }

    async fn state(&self, id: u64) -> Result<Option<CommandState>, StorageError> {
        Ok(self.commands().rows.get(&id).map(|row| row.state))
    }

    async fn purge_finished(&self, finished_before_ms: u64) -> Result<u64, StorageError> {
        let mut queue = self.commands();
        let before = queue.rows.len();
        queue.rows.retain(|_, row| {
            row.finished_ms
                .is_none_or(|finished| finished >= finished_before_ms)
        });
        Ok(u64::try_from(before - queue.rows.len()).unwrap_or(u64::MAX))
    }
}
