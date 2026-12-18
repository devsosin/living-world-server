//! 파티 계약 (design/12 "파티", design/15 PHASE 4 초안): 스냅샷 `party`·`party_invites` 와 파티 이벤트의 본문.
//! 시각은 실시간 밀리초(Unix epoch)다: 초대 만료·접속 끊김은 게임 시계가 아니라 사람의 시간이다.

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

/// 파티 멤버 한 명. 파티원끼리는 정확한 값을 본다 (위치·HP 는 공동 이동 이슈가 더한다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyMemberView {
    /// 캐릭터 참조 (개체 ID).
    pub character_ref: EntityId,
    pub name: String,
    /// 접속 중이면 `true`. 끊긴 멤버는 파티에 남지만 "오프라인" 으로 보이고 파티 이동·전투에서 빠진다.
    pub online: bool,
}

/// 내가 속한 파티. `members` 는 가입 순서이고 파티장도 그 안에 있다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyView {
    pub id: u64,
    /// 파티장의 캐릭터 참조.
    pub leader: EntityId,
    pub members: Vec<PartyMemberView>,
}

/// 내가 받은 유효한 초대.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyInviteView {
    pub invite_id: u64,
    pub from: EntityId,
    pub from_name: String,
    /// 이 실시간(Unix ms)에 만료된다.
    pub expires_at_ms: u64,
}

/// 초대가 더는 유효하지 않은 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InviteEnd {
    Expired,
    Declined,
    /// 파티가 해산됐거나 다른 파티에 들어가 닿지 못하게 됐다.
    Cancelled,
}

#[cfg(test)]
mod tests;
