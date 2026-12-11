//! 전투 시작 정보: `battle_started` 이벤트 본문이자 스냅샷의 정적 부분.

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

use super::id::{BattleId, BattleSide};

/// 전투 맵 크기 (단위, 좌표는 `0..=width`, `0..=height`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BattleMap {
    pub width: f64,
    pub height: f64,
}

/// 참가 유닛의 변하지 않는 정보.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattleUnitInfo {
    pub id: EntityId,
    pub side: BattleSide,
    /// 플레이어 캐릭터면 `true` (직접 입력 대상).
    pub is_player: bool,
    pub max_hp: u32,
    pub max_mp: u32,
}

/// `battle_started` 본문. 월드 이벤트라 `state_version` 이 오른다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleStartInfo {
    pub battle_id: BattleId,
    pub map: BattleMap,
    /// 틱 간격(ms). 클라이언트가 프레임 사이를 보간한다.
    pub tick_ms: u32,
    /// 틱 상한. 도달하면 전투가 끝난다.
    pub max_ticks: u32,
    pub units: Vec<BattleUnitInfo>,
}
