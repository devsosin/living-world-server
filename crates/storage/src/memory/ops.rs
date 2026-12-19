//! 메모리 운영 저장소: 감사 기록 조회, 이벤트 로그 탐색, 일시정지 상태 (PostgreSQL 어댑터와 같은 규칙).

use std::cmp::Reverse;

use async_trait::async_trait;
use serde_json::{Value, json, to_value};

use super::MemoryStorage;
use crate::error::StorageError;
use crate::model::AuditEntry;
use crate::ops::{
    AuditQuery, LogEntry, LogQuery, PauseState, WORLD_PAUSE_ACTION, WORLD_RESUME_ACTION,
};
use crate::port::{AdminAuditStore, OpsStore};

impl MemoryStorage {
    /// 감사 한 줄을 더한다 (ID 는 이어 붙는 번호).
    pub(super) fn push_audit(
        &self,
        world_id: &str,
        now_ms: u64,
        action: &str,
        subject: &str,
        detail: Value,
    ) {
        let mut audit = self.lock_audit();
        let id = u64::try_from(audit.len()).unwrap_or(u64::MAX) + 1;
        audit.push((
            world_id.to_owned(),
            AuditEntry {
                id,
                at_ms: now_ms,
                action: action.to_owned(),
                subject: subject.to_owned(),
                detail,
            },
        ));
    }
}

#[async_trait]
impl AdminAuditStore for MemoryStorage {
    async fn audit_page(
        &self,
        world_id: &str,
        query: &AuditQuery,
    ) -> Result<Vec<AuditEntry>, StorageError> {
        let character = query.character_id.map(|id| id.to_string());
        Ok(self
            .lock_audit()
            .iter()
            .rev()
            .filter(|(world, _)| world == world_id)
            .map(|(_, entry)| entry)
            .filter(|entry| query.before_id.is_none_or(|before| entry.id < before))
            .filter(|entry| query.action.as_ref().is_none_or(|a| a == &entry.action))
            .filter(|entry| {
                character.as_ref().is_none_or(|id| {
                    &entry.subject == id
                        || entry.detail.get("character_id").is_some_and(|value| {
                            value.as_u64().map(|n| n.to_string()).as_ref() == Some(id)
                        })
                })
            })
            .filter(|entry| query.from_ms.is_none_or(|from| entry.at_ms >= from))
            .filter(|entry| query.to_ms.is_none_or(|to| entry.at_ms < to))
            .take(usize::try_from(query.limit).unwrap_or(usize::MAX))
            .cloned()
            .collect())
    }

    async fn record_audit(
        &self,
        world_id: &str,
        now_ms: u64,
        action: &str,
        subject: &str,
        detail: &Value,
    ) -> Result<(), StorageError> {
        self.push_audit(world_id, now_ms, action, subject, detail.clone());
        Ok(())
    }
}

#[async_trait]
impl OpsStore for MemoryStorage {
    async fn event_log(
        &self,
        world_id: &str,
        query: &LogQuery,
    ) -> Result<Vec<LogEntry>, StorageError> {
        let worlds = self.lock();
        let Some(record) = worlds.get(world_id) else {
            return Ok(Vec::new());
        };
        let mut lines: Vec<LogEntry> = record
            .events
            .iter()
            .map(|(&(character_id, seq), event)| LogEntry {
                character_id,
                at_us: record
                    .logged_at_us
                    .get(&(character_id, seq))
                    .copied()
                    .unwrap_or(0),
                event: event.clone(),
            })
            .filter(|line| query.character_id.is_none_or(|id| id == line.character_id))
            .filter(|line| {
                query.kind.as_ref().is_none_or(|kind| {
                    to_value(&line.event.body)
                        .ok()
                        .and_then(|body| {
                            body.get("kind").and_then(Value::as_str).map(str::to_owned)
                        })
                        .as_ref()
                        == Some(kind)
                })
            })
            .filter(|line| query.from_ms.is_none_or(|from| line.at_us >= from * 1_000))
            .filter(|line| query.to_ms.is_none_or(|to| line.at_us < to * 1_000))
            .filter(|line| {
                query.before.is_none_or(|before| {
                    let key = line.cursor();
                    (key.at_us, key.character_id, key.seq)
                        < (before.at_us, before.character_id, before.seq)
                })
            })
            .collect();
        lines.sort_by_key(|line| {
            let key = line.cursor();
            Reverse((key.at_us, key.character_id, key.seq))
        });
        lines.truncate(usize::try_from(query.limit).unwrap_or(usize::MAX));
        Ok(lines)
    }

    async fn pause_state(&self, world_id: &str) -> Result<Option<PauseState>, StorageError> {
        Ok(self.lock_control().get(world_id).copied())
    }

    async fn set_paused(
        &self,
        world_id: &str,
        paused: bool,
        now_ms: u64,
        reason: Option<&str>,
    ) -> Result<bool, StorageError> {
        let mut control = self.lock_control();
        let current = control.get(world_id).is_some_and(|state| state.paused);
        if current == paused {
            return Ok(false);
        }
        control.insert(
            world_id.to_owned(),
            PauseState {
                paused,
                changed_at_ms: now_ms,
            },
        );
        let action = if paused {
            WORLD_PAUSE_ACTION
        } else {
            WORLD_RESUME_ACTION
        };
        self.push_audit(
            world_id,
            now_ms,
            action,
            world_id,
            json!({ "reason": reason }),
        );
        Ok(true)
    }
}
