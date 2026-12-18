//! 파티 계약 (design/12 "파티", design/15 PHASE 4 초안): 스냅샷 `party`·`party_invites` 와 파티 이벤트의 본문.
//! 시각은 실시간 밀리초(Unix epoch)다: 초대 만료·접속 끊김은 게임 시계가 아니라 사람의 시간이다.

use living_world_domain::EntityId;
use living_world_domain::map::MapPoint;
use serde::{Deserialize, Serialize};

use crate::path::MoveMode;

/// 파티 멤버 한 명 (스냅샷 `party.members`: 이름표·접속 여부만, 파티 구성 표시용).
///
/// `PartyPlayerView`(스냅샷 `players` 의 `visibility: party`)와 합치지 않는다: 이쪽은 파티 소속의 사실이고(파티장·접속 여부, 비접속 멤버도
/// 항상 있다), 저쪽은 시야 규칙으로 걸러지는 정확한 위치·HP 이다 (파티원이어도 `players` 에는 없을 수 있다). 와이어 모양이 달라
/// 합치면 두 스냅샷 필드의 계약이 함께 바뀐다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyMemberView {
    /// 캐릭터 참조 (개체 ID).
    pub character_ref: EntityId,
    pub name: String,
    /// 접속 중이면 `true`. 끊긴 멤버는 파티에 남지만 "오프라인" 으로 보이고 파티 이동·전투에서 빠진다.
    pub online: bool,
}

/// 내가 속한 파티. `members` 는 가입 순서이고 파티장도 그 안에 있다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyView {
    pub id: u64,
    /// 파티장의 캐릭터 참조.
    pub leader: EntityId,
    pub members: Vec<PartyMemberView>,
    /// 진행 중인 공동 이동 (D-187): 준비 확인 중이거나 함께 가는 중. 없으면 생략한다.
    #[serde(rename = "move", default, skip_serializing_if = "Option::is_none")]
    pub travel: Option<PartyMoveView>,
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

/// 공동 이동의 단계.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartyMoveState {
    /// 파티장이 제안했고 멤버가 실시간 30초 안에 준비 여부를 답하는 중.
    ReadyCheck,
    /// 준비한 멤버가 출발했다 (함께 가는 중).
    Departed,
}

/// 공동 이동 한 건 (스냅샷 `party.move`, 이벤트 `party_move_proposed`·`party_move_departed`). 단계마다 쓰는 필드가 다르다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyMoveView {
    /// 이동 번호. `party_ready`·`party_split` 의 `target_id` 로 쓴다. 출발하면 번호가 바뀐다 (`pm_` + 출발 게임 초).
    pub move_id: String,
    pub state: PartyMoveState,
    pub target: MapPoint,
    /// 목적지가 장소 좌표면 그 이름.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_name: Option<String>,
    pub proposed_by: EntityId,
    /// 제안한 이동 수단.
    pub mode: MoveMode,
    /// `ready_check` 만: 준비 확인이 끝나는 실시간(Unix ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deadline_ms: Option<u64>,
    /// `ready_check` 만: 준비한 멤버.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<Vec<EntityId>>,
    /// 파티 속도 (km/h, 평균): 가장 느린 멤버를 따른다.
    pub speed_kmh: f64,
    /// 파티를 늦추는 멤버.
    pub slowest: EntityId,
    /// `departed` 만: 함께 가는 멤버.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participants: Option<Vec<EntityId>>,
}

/// 공동 이동이 내 몫으로 끝난 이유 (`party_move_ended`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MoveEnd {
    /// 출발 없이 취소됐다 (제안자가 나갔거나 갈 사람이 없다).
    Cancelled,
    /// 내가 "따로 가기"로 빠졌다 (그 자리에 남는다).
    Split,
    /// 파티 조우로 멈췄다 (판정은 파티 단위로 한 번이다).
    Encounter,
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
