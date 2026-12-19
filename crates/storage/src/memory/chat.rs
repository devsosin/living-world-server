//! 메모리 채팅 장부 (PostgreSQL 어댑터와 같은 규칙).

use async_trait::async_trait;
use living_world_domain::ids::AccountId;
use serde_json::json;

use super::MemoryStorage;
use crate::chat::{
    CHAT_MUTE_ACTION, CHAT_UNMUTE_ACTION, ChatBlock, ChatMute, ChatReport, NewChatReport,
};
use crate::error::StorageError;
use crate::model::AuditEntry;
use crate::port::ChatStore;

/// 월드별 채팅 기록 (잠금 하나 아래).
#[derive(Debug, Default)]
pub(super) struct MemoryChat {
    blocks: Vec<(String, ChatBlock)>,
    reports: Vec<(String, ChatReport)>,
    mutes: Vec<(String, ChatMute)>,
}

impl MemoryStorage {
    fn audit_chat(
        &self,
        world_id: &str,
        now_ms: u64,
        action: &str,
        subject: u64,
        detail: serde_json::Value,
    ) {
        let mut audit = self.lock_audit();
        let id = u64::try_from(audit.len()).unwrap_or(u64::MAX) + 1;
        audit.push((
            world_id.to_owned(),
            AuditEntry {
                id,
                at_ms: now_ms,
                action: action.to_owned(),
                subject: subject.to_string(),
                detail,
            },
        ));
    }
}

#[async_trait]
impl ChatStore for MemoryStorage {
    async fn chat_blocks(&self, world_id: &str) -> Result<Vec<ChatBlock>, StorageError> {
        Ok(self
            .lock_chat()
            .blocks
            .iter()
            .filter(|(world, _)| world == world_id)
            .map(|(_, block)| block.clone())
            .collect())
    }

    async fn add_chat_block(
        &self,
        world_id: &str,
        account: &AccountId,
        blocked: u64,
        _now_ms: u64,
    ) -> Result<bool, StorageError> {
        let mut chat = self.lock_chat();
        let exists = chat.blocks.iter().any(|(world, block)| {
            world == world_id && &block.account == account && block.blocked == blocked
        });
        if !exists {
            chat.blocks.push((
                world_id.to_owned(),
                ChatBlock {
                    account: account.clone(),
                    blocked,
                },
            ));
        }
        Ok(!exists)
    }

    async fn remove_chat_block(
        &self,
        world_id: &str,
        account: &AccountId,
        blocked: u64,
    ) -> Result<bool, StorageError> {
        let mut chat = self.lock_chat();
        let before = chat.blocks.len();
        chat.blocks.retain(|(world, block)| {
            !(world == world_id && &block.account == account && block.blocked == blocked)
        });
        Ok(chat.blocks.len() != before)
    }

    async fn add_chat_report(
        &self,
        world_id: &str,
        report: NewChatReport,
        now_ms: u64,
    ) -> Result<u64, StorageError> {
        let mut chat = self.lock_chat();
        if let Some((_, found)) = chat.reports.iter().find(|(world, found)| {
            world == world_id
                && found.report.reporter_character == report.reporter_character
                && found.report.message_id == report.message_id
        }) {
            return Ok(found.id);
        }
        let id = u64::try_from(chat.reports.len()).unwrap_or(u64::MAX) + 1;
        chat.reports.push((
            world_id.to_owned(),
            ChatReport {
                id,
                at_ms: now_ms,
                report,
            },
        ));
        Ok(id)
    }

    async fn chat_reports(
        &self,
        world_id: &str,
        limit: u32,
    ) -> Result<Vec<ChatReport>, StorageError> {
        Ok(self
            .lock_chat()
            .reports
            .iter()
            .rev()
            .filter(|(world, _)| world == world_id)
            .take(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(|(_, report)| report.clone())
            .collect())
    }

    async fn chat_mutes(&self, world_id: &str) -> Result<Vec<ChatMute>, StorageError> {
        let mut mutes: Vec<ChatMute> = self
            .lock_chat()
            .mutes
            .iter()
            .filter(|(world, _)| world == world_id)
            .map(|(_, mute)| mute.clone())
            .collect();
        mutes.sort_by_key(|mute| mute.character_id);
        Ok(mutes)
    }

    async fn set_chat_mute(
        &self,
        world_id: &str,
        mute: &ChatMute,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        let mut chat = self.lock_chat();
        chat.mutes.retain(|(world, found)| {
            !(world == world_id && found.character_id == mute.character_id)
        });
        chat.mutes.push((world_id.to_owned(), mute.clone()));
        drop(chat);
        self.audit_chat(
            world_id,
            now_ms,
            CHAT_MUTE_ACTION,
            mute.character_id,
            json!({
                "kind": mute.kind.as_str(),
                "reason": mute.reason,
                "until_ms": mute.until_ms,
            }),
        );
        Ok(())
    }

    async fn clear_chat_mute(
        &self,
        world_id: &str,
        character_id: u64,
        now_ms: u64,
    ) -> Result<bool, StorageError> {
        let mut chat = self.lock_chat();
        let before = chat.mutes.len();
        chat.mutes
            .retain(|(world, found)| !(world == world_id && found.character_id == character_id));
        let removed = chat.mutes.len() != before;
        drop(chat);
        self.audit_chat(
            world_id,
            now_ms,
            CHAT_UNMUTE_ACTION,
            character_id,
            json!({ "removed": removed }),
        );
        Ok(removed)
    }
}
