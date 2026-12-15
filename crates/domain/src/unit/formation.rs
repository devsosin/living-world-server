//! 전술 진형: 전투 전에 플레이어가 정한 유닛별 칸 (design/28, D-050·D-051).

use serde::{Deserialize, Serialize};

use crate::ids::EntityId;

/// 진형 칸 하나: `unit_id` 의 유닛을 `(col, row)` 칸에 놓는다.
///
/// 플레이어 캐릭터는 `character.id`, 부대 유닛은 `army.units[].id` 로 가리킨다 (D-085).
/// 열은 아군(왼쪽)에서 적(오른쪽)으로, 행은 위에서 아래로 0부터 센다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FormationCell {
    pub unit_id: EntityId,
    pub col: u32,
    pub row: u32,
}

/// 격자 위 한 칸의 위치 (허용 칸 목록에 쓴다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GridCell {
    pub col: u32,
    pub row: u32,
}
