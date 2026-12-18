//! 파티 거절 사유. 괄호는 계약의 오류 코드 (design/15)이고 거절되면 상태는 바뀌지 않는다.

use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PartyError {
    /// 이미 파티에 속해 있다 (`ALREADY_IN_PARTY`).
    #[error("이미 파티에 속해 있다")]
    AlreadyInParty,
    /// 파티에 속해 있지 않다 (`INVALID_ACTION`).
    #[error("파티에 속해 있지 않다")]
    NotInParty,
    /// 정원(멤버 + 유효한 초대)이 찼다 (`PARTY_FULL`).
    #[error("파티 정원이 찼다")]
    PartyFull,
    /// 파티장만 할 수 있다 (`NOT_PARTY_LEADER`).
    #[error("파티장만 할 수 있다")]
    NotPartyLeader,
    /// 초대가 없거나 내 것이 아니다 (`INVALID_ACTION`).
    #[error("받은 초대가 아니다")]
    InviteNotFound,
    /// 초대가 만료됐다 (`INVITE_EXPIRED`).
    #[error("초대가 만료됐다")]
    InviteExpired,
    /// 이미 같은 사람에게 보낸 유효한 초대가 있다 (`INVALID_ACTION`).
    #[error("이미 초대했다")]
    AlreadyInvited,
    /// 자기 자신에게는 할 수 없다 (`INVALID_ACTION`).
    #[error("자기 자신은 대상이 될 수 없다")]
    SelfTarget,
    /// 대상이 우리 파티의 멤버가 아니다 (`INVALID_ACTION`).
    #[error("파티 멤버가 아니다")]
    NotAMember,
}
