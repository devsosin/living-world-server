//! 캐릭터의 던전 런(진행 상태)과 클리어 쿨다운 (design/22, D-030: 한 캐릭터는 동시에 한 런만 가진다).

use serde::{Deserialize, Serialize};

use crate::ids::{DungeonId, RoomId, SkillId};
use crate::item::ItemStack;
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
    /// 런 동안 받은 경험치·골드·아이템 합과 입장 때의 스킬 숙련 (클리어·패배 요약 D-070, 옛 저장본은 비어 있다).
    #[serde(default)]
    pub exp_gained: u64,
    #[serde(default)]
    pub gold_gained: u64,
    #[serde(default)]
    pub items_gained: Vec<ItemStack>,
    #[serde(default)]
    pub mastery_at_entry: Vec<(SkillId, u32)>,
    /// 도주·무승부로 전투가 닫힌 뒤 같은 방에 다시 맞설 수 있게 되는 게임 시각 (안전 시간, D-101). 옛 저장본은 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retry_after: Option<GameTime>,
    pub status: RunStatus,
}

/// 던전 클리어 쿨다운: 이 시각 전에는 같은 던전에 다시 들어갈 수 없다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonCooldown {
    pub dungeon: DungeonId,
    pub until: GameTime,
}

/// 던전별 보스 처치 횟수 (캐릭터별, 서버 내부: 클라이언트에는 보내지 않는다). 보스 방 승리 정산이 +1 한다 (D-093).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BossKills {
    pub dungeon: DungeonId,
    pub count: u32,
}
