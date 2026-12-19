//! 메모리 계정·세션 장부 (PostgreSQL 어댑터와 같은 규칙).

use std::collections::HashMap;

use async_trait::async_trait;
use living_world_domain::ids::AccountId;

use super::MemoryStorage;
use crate::accounts::{NewAccount, NewSession, RecoveryRecord, SessionRecord, TokenHash};
use crate::error::StorageError;
use crate::port::AccountStore;

/// 계정(복구 코드)과 세션 표.
#[derive(Debug, Default)]
pub(super) struct MemoryAccounts {
    /// 복구 코드 앞부분 → 계정과 해시.
    recoveries: HashMap<String, RecoveryRecord>,
    sessions: HashMap<TokenHash, SessionRecord>,
}

impl MemoryAccounts {
    fn insert_session(&mut self, account: &AccountId, session: &NewSession, now_ms: u64) {
        self.sessions.insert(
            session.token_hash,
            SessionRecord {
                account: account.clone(),
                last_used_ms: now_ms,
                expires_at_ms: session.expires_at_ms,
            },
        );
    }
}

#[async_trait]
impl AccountStore for MemoryStorage {
    async fn create_account(&self, new: &NewAccount, now_ms: u64) -> Result<(), StorageError> {
        let mut accounts = self.lock_accounts();
        if accounts.recoveries.contains_key(&new.recovery_lookup) {
            return Err(StorageError::Database("복구 코드 앞부분이 겹친다".into()));
        }
        accounts.recoveries.insert(
            new.recovery_lookup.clone(),
            RecoveryRecord {
                account: new.id.clone(),
                hash: new.recovery_hash.clone(),
            },
        );
        accounts.insert_session(&new.id, &new.session, now_ms);
        Ok(())
    }

    async fn recovery_of(&self, lookup: &str) -> Result<Option<RecoveryRecord>, StorageError> {
        Ok(self.lock_accounts().recoveries.get(lookup).cloned())
    }

    async fn open_session(
        &self,
        account: &AccountId,
        session: &NewSession,
        now_ms: u64,
    ) -> Result<(), StorageError> {
        let mut accounts = self.lock_accounts();
        accounts
            .sessions
            .retain(|_, record| record.expires_at_ms > now_ms);
        accounts.insert_session(account, session, now_ms);
        Ok(())
    }

    async fn session(
        &self,
        token_hash: &TokenHash,
        now_ms: u64,
    ) -> Result<Option<SessionRecord>, StorageError> {
        Ok(self
            .lock_accounts()
            .sessions
            .get(token_hash)
            .filter(|record| record.expires_at_ms > now_ms)
            .cloned())
    }

    async fn extend_session(
        &self,
        token_hash: &TokenHash,
        now_ms: u64,
        expires_at_ms: u64,
    ) -> Result<(), StorageError> {
        if let Some(record) = self.lock_accounts().sessions.get_mut(token_hash) {
            record.last_used_ms = now_ms;
            record.expires_at_ms = expires_at_ms;
        }
        Ok(())
    }

    async fn close_session(&self, token_hash: &TokenHash) -> Result<bool, StorageError> {
        Ok(self.lock_accounts().sessions.remove(token_hash).is_some())
    }
}
