//! 요청을 보낸 쪽이 어느 캐릭터를 만질 수 있는가: 소유 검사. 로그인 방식은 모른다 (`AccountId` 이음새: 게스트 계정은 `auth` 모듈, D-182 A).

use living_world_domain::ids::AccountId;
use living_world_protocol::{ErrorCode, StateVersion};

use super::Roster;
use crate::world::errors::WorldError;

/// 요청자. 세션 해석(`SessionResolver`)이 정한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller {
    /// 세션 없음: 계정 도입 전의 단일 플레이어 계약. 소유 없는 캐릭터만 만질 수 있다.
    Legacy,
    /// 계정의 세션. 그 계정이 소유한 캐릭터만 만질 수 있다.
    Account(AccountId),
}

/// 캐릭터를 정하지 못한 이유.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessError {
    /// 다른 계정의 캐릭터이거나 명부에 없다 (있는지 없는지 알려 주지 않는다).
    Forbidden,
    /// 번호를 주지 않았는데 이 요청자에게 맞는 캐릭터가 없다.
    NoCharacter,
}

impl AccessError {
    /// HTTP 거절로 바꾼다 (최신 `state_version` 을 함께 준다).
    pub fn rejection(&self, version: StateVersion) -> WorldError {
        match self {
            AccessError::Forbidden => WorldError::rejected(
                ErrorCode::Forbidden,
                "이 캐릭터를 다룰 권한이 없다",
                version,
            ),
            AccessError::NoCharacter => {
                WorldError::rejected(ErrorCode::TargetNotFound, "캐릭터가 없다", version)
            }
        }
    }
}

impl Roster {
    /// 요청자가 만질 캐릭터를 정한다. `requested` 가 있으면 그 캐릭터가 요청자의 것이어야 하고, 없으면 요청자의 첫 캐릭터다
    /// (세션 없음은 소유 없는 가장 오래된 캐릭터: 단일 플레이어 계약 그대로).
    ///
    /// # Errors
    /// 다른 사람의 캐릭터면 `Forbidden`, 요청자에게 캐릭터가 없으면 `NoCharacter`.
    pub fn resolve(&self, caller: &Caller, requested: Option<u64>) -> Result<u64, AccessError> {
        let owned = |id: u64| match (caller, self.owners.get(&id)) {
            (Caller::Legacy, Some(None)) => true,
            (Caller::Account(account), Some(Some(owner))) => owner == account,
            _ => false,
        };
        match requested {
            Some(id) if owned(id) => Ok(id),
            Some(_) => Err(AccessError::Forbidden),
            None => self
                .owners
                .keys()
                .copied()
                .find(|&id| owned(id))
                .ok_or(AccessError::NoCharacter),
        }
    }
}
