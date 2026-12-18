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
    /// 이미 진행 중인 공동 이동 준비 확인이 있다 (`INVALID_ACTION`).
    #[error("이미 진행 중인 파티 이동이 있다")]
    MoveInProgress,
    /// 함께 갈 사람이 없다: 같은 자리의 접속 중인 파티원이 파티장 말고 없다 (`INVALID_ACTION`).
    #[error("함께 갈 수 있는 파티원이 없다")]
    NoOneToGo,
    /// 그 준비 확인이 없거나 이미 끝났다 (`TARGET_NOT_FOUND`).
    #[error("준비 확인이 이미 끝났다")]
    MoveNotFound,
    /// 이 준비 확인에 답할 수 없는 멤버다: 제안 때 같은 자리의 접속 중인 사람이 아니었다 (`INVALID_ACTION`).
    #[error("이 이동에 함께할 수 없는 자리다")]
    NotEligible,
}
