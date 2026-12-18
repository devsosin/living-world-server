//! 가입 정원과 스위치 (D-184): `WORLD_MAX_PLAYERS` 와 `WORLD_SIGNUP_OPEN`. 새 캐릭터를 명부에 더하기 전에만 본다.
//! 저장본을 되살리는 길(`WorldState::admit`)은 정원을 보지 않으므로, 정원을 줄여도 이미 있는 캐릭터는 남는다.

use living_world_domain::ids::AccountId;
use living_world_protocol::{ErrorCode, StateVersion};

use super::{Personal, Roster};
use crate::world::errors::WorldError;
use crate::world::types::WorldState;

/// `WORLD_MAX_PLAYERS` 의 기본값 (가설).
pub const DEFAULT_MAX_PLAYERS: u32 = 50;

/// 가입 정책. 시작 조립이 설정에서 읽어 명부에 둔다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignupPolicy {
    /// 가입 스위치 (꺼지면 새 캐릭터를 받지 않는다).
    pub open: bool,
    /// 월드가 가질 수 있는 캐릭터 수 (소유 없는 캐릭터도 센다).
    pub max_players: u32,
}

impl Default for SignupPolicy {
    fn default() -> SignupPolicy {
        SignupPolicy {
            open: true,
            max_players: DEFAULT_MAX_PLAYERS,
        }
    }
}

/// 새 캐릭터를 받지 못하는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignupError {
    Closed,
    Full,
}

impl SignupError {
    /// HTTP 거절로 바꾼다 (최신 `state_version` 을 함께 준다).
    pub fn rejection(self, version: StateVersion) -> WorldError {
        match self {
            SignupError::Closed => WorldError::rejected(
                ErrorCode::SignupClosed,
                "지금은 가입을 받지 않는다",
                version,
            ),
            SignupError::Full => {
                WorldError::rejected(ErrorCode::WorldFull, "월드 정원이 찼다", version)
            }
        }
    }
}

impl Roster {
    pub fn signup(&self) -> SignupPolicy {
        self.signup
    }

    pub fn set_signup(&mut self, policy: SignupPolicy) {
        self.signup = policy;
    }

    /// 캐릭터 한 명을 더 받을 수 있는가.
    ///
    /// # Errors
    /// 스위치가 꺼졌으면 `Closed`, 정원이 찼으면 `Full`.
    pub fn check_signup(&self) -> Result<(), SignupError> {
        if !self.signup.open {
            return Err(SignupError::Closed);
        }
        let count = u32::try_from(self.owners.len()).unwrap_or(u32::MAX);
        if count >= self.signup.max_players {
            return Err(SignupError::Full);
        }
        Ok(())
    }
}

impl WorldState {
    /// 가입으로 새 캐릭터를 더한다: 스위치·정원을 본 뒤 `admit` 한다. 번호가 이미 있으면 `Ok(false)`.
    ///
    /// # Errors
    /// 가입이 닫혔거나 정원이 찼을 때.
    pub fn admit_new(
        &mut self,
        personal: Personal,
        owner: Option<AccountId>,
    ) -> Result<bool, SignupError> {
        self.roster.check_signup()?;
        Ok(self.admit(personal, owner))
    }
}
