//! PHASE 0 비전투 행동 ID.

use serde::{Deserialize, Serialize};

/// 행동 ID. 조회 전용 `inspect` 는 읽기라 포함하지 않는다. 전투 입력은 server#17 에서 더한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionId {
    /// `target_id` = 장소(`LocationId`).
    MoveToLocation,
    /// 대상 없음. 출발 지점으로 돌아간다.
    CancelMove,
    /// `target_id` = 조우 중인 유닛(포획·고용 대상)의 개체 ID(문자열).
    EnlistUnit,
    /// `target_id` = 부대 유닛의 개체 ID(문자열).
    ReleaseUnit,
    /// `target_id` = `attack` | `balanced` | `retreat`.
    SetTactic,
    /// 대상 없음. 휴식하며 HP·MP 를 회복한다.
    Rest,
}
