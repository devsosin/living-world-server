//! 캐릭터의 던전 런(진행 상태)과 클리어 쿨다운 (design/22, D-030: 한 캐릭터는 동시에 한 런만 가진다).

use serde::{Deserialize, Serialize};

use crate::ids::{DungeonId, RoomId};
use crate::time::GameTime;

/// 런 상태. 스냅샷은 `Active` 만 싣는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Active,
    Cleared,
    Failed,
    Abandoned,
}

/// 던전 런. 접속이 끊기거나 서버가 재시작돼도 이어진다 (`serde(default)` 로 옛 저장본도 열린다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonRun {
    pub dungeon: DungeonId,
    /// 방 구성·함정 난수를 재현하는 런 번호 (월드 시드와 함께 쓴다).
    pub run_id: u64,
    pub current_room: RoomId,
    /// 현재 방을 해결했는가 (해결해야 다음 방을 고를 수 있다).
    #[serde(default)]
    pub room_resolved: bool,
    /// 지나온(해결한) 방. 되돌아갈 수 없다.
    #[serde(default)]
    pub cleared_rooms: Vec<RoomId>,
    #[serde(default)]
    pub rest_used: bool,
    pub status: RunStatus,
}

/// 던전 클리어 쿨다운: 이 시각 전에는 같은 던전에 다시 들어갈 수 없다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonCooldown {
    pub dungeon: DungeonId,
    pub until: GameTime,
}
