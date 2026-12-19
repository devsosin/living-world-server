//! 계정 서비스: 게스트 계정 만들기, 복구, 로그아웃, 세션 확인. 저장소·시계·시도 제한을 한 손잡이에 묶는다.
//! 토큰·복구 코드는 로그에 쓰지 않는다 (계정 ID 는 비밀이 아니라 남긴다).

use std::fmt::Display;
use std::sync::Arc;

use living_world_domain::ids::AccountId;
use living_world_protocol::{ErrorCode, GuestAccount, Secret, SessionGrant, StateVersion};
use living_world_storage::AccountStore;
use tokio::sync::Semaphore;
use tokio::task::spawn_blocking;

use super::client_ip::{ClientIp, ClientIpSource};
use super::constants::{
    GUEST_LIMIT, MAX_CONCURRENT_HASHES, RECOVER_LIMIT, SESSION_SLIDE_AFTER_MS, SESSION_TTL_MS,
};
use super::credentials::{ParsedCode, burn_verify, hash_token, issue_account, issue_session};
use super::limiter::RateLimiter;
use crate::clock::Clock;
use crate::world::WorldError;

/// 계정 서비스. 복제해도 같은 장부와 같은 시도 제한을 본다.
#[derive(Debug, Clone)]
pub struct Accounts {
    inner: Arc<Inner>,
}

impl Accounts {
    pub fn new(
        store: Arc<dyn AccountStore>,
        clock: Arc<dyn Clock>,
        ip_source: ClientIpSource,
    ) -> Accounts {
        Accounts {
            inner: Arc::new(Inner {
                store,
                clock,
                ip_source,
                guest_limiter: RateLimiter::new(GUEST_LIMIT),
                recover_limiter: RateLimiter::new(RECOVER_LIMIT),
                hashing: Semaphore::new(MAX_CONCURRENT_HASHES),
            }),
        }
    }

    pub(crate) fn client_ip_source(&self) -> ClientIpSource {
        self.inner.ip_source
    }

    /// 익명 계정과 복구 코드, 첫 세션을 만든다.
    ///
    /// # Errors
    /// 시도가 너무 잦으면 `RATE_LIMITED`, 저장소·난수 오류면 `Unavailable`.
    pub async fn create_guest(&self, ip: ClientIp) -> Result<GuestAccount, WorldError> {
        let now = self.now_ms();
        if !self.inner.guest_limiter.allow(ip.0, now) {
            return Err(rate_limited());
        }
        let issued = self
            .hashing(move || issue_account(now, SESSION_TTL_MS))
            .await?
            .map_err(|error| unavailable("게스트 계정 자격을 만들지 못했다", &error))?;
        self.inner
            .store
            .create_account(&issued.stored, now)
            .await
            .map_err(|error| unavailable("게스트 계정을 저장하지 못했다", &error))?;
        tracing::info!(account = %issued.stored.id.0, "게스트 계정을 만들었다");
        Ok(GuestAccount {
            account_id: issued.stored.id,
            session_token: issued.session_token,
            expires_at_ms: issued.stored.session.expires_at_ms,
            recovery_code: issued.recovery_code,
        })
    }

    /// 복구 코드로 같은 계정의 새 세션을 연다. 틀린 코드·없는 코드는 같은 응답이다.
    ///
    /// # Errors
    /// 시도가 너무 잦으면 `RATE_LIMITED`, 코드가 틀리면 `UNAUTHENTICATED`, 저장소 오류면 `Unavailable`.
    pub async fn recover(&self, ip: ClientIp, code: &Secret) -> Result<SessionGrant, WorldError> {
        let now = self.now_ms();
        if !self.inner.recover_limiter.allow(ip.0, now) {
            return Err(rate_limited());
        }
        let parsed = ParsedCode::parse(code.expose()).ok_or_else(unauthenticated)?;
        let record = self
            .inner
            .store
            .recovery_of(parsed.lookup())
            .await
            .map_err(|error| unavailable("복구 코드를 찾지 못했다", &error))?;
        // 열쇠가 없어도 같은 비용을 들여 계정이 있는지 시간으로 알아내지 못하게 한다.
        let account = self
            .hashing(move || match record {
                Some(record) => parsed.matches(&record.hash).then_some(record.account),
                None => {
                    burn_verify(&parsed);
                    None
                }
            })
            .await?
            .ok_or_else(unauthenticated)?;
        let session = issue_session(now, SESSION_TTL_MS)
            .map_err(|error| unavailable("세션을 만들지 못했다", &error))?;
        self.inner
            .store
            .open_session(&account, &session.stored, now)
            .await
            .map_err(|error| unavailable("세션을 저장하지 못했다", &error))?;
        tracing::info!(account = %account.0, "복구 코드로 새 세션을 열었다");
        Ok(SessionGrant {
            account_id: account,
            session_token: session.token,
            expires_at_ms: session.stored.expires_at_ms,
        })
    }

    /// 세션 토큰의 계정. 쓰는 동안 만료를 민다 (마지막 갱신에서 `SESSION_SLIDE_AFTER_MS` 가 지났을 때만 쓴다).
    ///
    /// # Errors
    /// 없거나 만료된 세션이면 `UNAUTHENTICATED`, 저장소 오류면 `Unavailable`.
    pub async fn authenticate(&self, token: &str) -> Result<AccountId, WorldError> {
        let now = self.now_ms();
        let hash = hash_token(token);
        let record = self
            .inner
            .store
            .session(&hash, now)
            .await
            .map_err(|error| unavailable("세션을 읽지 못했다", &error))?
            .ok_or_else(unauthenticated)?;
        if now.saturating_sub(record.last_used_ms) >= SESSION_SLIDE_AFTER_MS {
            // 갱신이 실패해도 요청은 이미 인증됐다: 다음 요청이 다시 시도한다.
            if let Err(error) = self
                .inner
                .store
                .extend_session(&hash, now, now.saturating_add(SESSION_TTL_MS))
                .await
            {
                tracing::warn!(%error, "세션 만료를 밀지 못했다");
            }
        }
        Ok(record.account)
    }

    /// 이 세션을 닫는다 (다른 기기의 세션은 그대로).
    ///
    /// # Errors
    /// 없는 세션이면 `UNAUTHENTICATED`, 저장소 오류면 `Unavailable`.
    pub async fn sign_out(&self, token: &str) -> Result<(), WorldError> {
        let closed = self
            .inner
            .store
            .close_session(&hash_token(token))
            .await
            .map_err(|error| unavailable("세션을 닫지 못했다", &error))?;
        closed.then_some(()).ok_or_else(unauthenticated)
    }

    fn now_ms(&self) -> u64 {
        self.inner.clock.now().server_time_ms
    }

    /// 느린 일(해시)을 동시 수 상한 안에서 블로킹 스레드로 돌린다.
    async fn hashing<T: Send + 'static>(
        &self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, WorldError> {
        let _permit = self
            .inner
            .hashing
            .acquire()
            .await
            .map_err(|error| unavailable("해시 자리를 얻지 못했다", &error))?;
        spawn_blocking(work)
            .await
            .map_err(|error| unavailable("해시 작업이 끝나지 않았다", &error))
    }
}

pub(super) fn unauthenticated() -> WorldError {
    WorldError::rejected(
        ErrorCode::Unauthenticated,
        "로그인이 필요하다",
        StateVersion(0),
    )
}

fn rate_limited() -> WorldError {
    WorldError::rejected(
        ErrorCode::RateLimited,
        "시도가 너무 잦다. 잠시 뒤에 다시 한다",
        StateVersion(0),
    )
}

fn unavailable(what: &str, error: &dyn Display) -> WorldError {
    tracing::error!(%error, "{what}");
    WorldError::Unavailable
}

#[derive(Debug)]
struct Inner {
    store: Arc<dyn AccountStore>,
    clock: Arc<dyn Clock>,
    ip_source: ClientIpSource,
    guest_limiter: RateLimiter,
    recover_limiter: RateLimiter,
    /// 동시에 도는 느린 해시 수 상한.
    hashing: Semaphore,
}

#[cfg(test)]
mod tests;
