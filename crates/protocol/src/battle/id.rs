//! 전투 ID와 진영.

use serde::{Deserialize, Serialize};

/// 전투 ID. 숫자 하나로 직렬화된다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BattleId(pub u64);

/// 진영. 프레임이 아니라 시작 정보·스냅샷에만 실린다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BattleSide {
    /// 플레이어 캐릭터와 부대.
    Allied,
    Hostile,
}
