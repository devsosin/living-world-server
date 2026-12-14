//! 던전 런 상태와 입구 (D-030).

use living_world_domain::time::GameTime;
use serde::{Deserialize, Serialize};

use crate::ids::{DungeonId, RoomId};

/// 방 종류. `unknown` 은 `next_choices` 에서 종류가 아직 가려진 방(정찰 숙련 5 에서 보인다)이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    Combat,
    Treasure,
    Trap,
    Rest,
    Boss,
    Unknown,
}

/// 던전 런 상태. 스냅샷 `dungeon` 은 `active` 인 런만 담는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DungeonStatus {
    Active,
    Cleared,
    Failed,
    Abandoned,
}

/// 방 하나와 서버 템플릿 서술.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomView {
    pub id: RoomId,
    pub kind: RoomKind,
    pub text: String,
}

/// 다음 방 선택지.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomChoice {
    /// `choose_room` 의 `target_id`.
    pub room_id: RoomId,
    pub kind: RoomKind,
    pub label: String,
}

/// 방 해결 결과 (`dungeon_room_resolved.result`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomResult {
    /// 전투 승리.
    Won,
    /// 보물 방 정산.
    Looted,
    TrapDisarmed,
    TrapFailed,
    TrapIgnored,
    Rested,
}

/// 스냅샷 `dungeon`: 던전 중이 아니면 `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonView {
    pub dungeon_id: DungeonId,
    pub name: String,
    pub status: DungeonStatus,
    pub current_room: RoomView,
    pub next_choices: Vec<RoomChoice>,
    pub cleared_rooms: Vec<RoomId>,
    pub rest_used: bool,
}

/// 입구 위치에 있을 때 스냅샷 `dungeon_entrances[]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonEntrance {
    pub dungeon_id: DungeonId,
    pub name: String,
    pub recommended_level: u32,
    /// 클리어 쿨다운이 끝나는 게임 시각. 쿨다운이 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooldown_until_seconds: Option<GameTime>,
}
