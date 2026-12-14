//! PHASE 0 비전투 행동 ID.

use serde::{Deserialize, Serialize};

/// 행동 ID. 조회 전용 `inspect` 는 읽기라 포함하지 않는다. 전투 입력은 `BattleInput`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionId {
    /// `target_id` = 장소(`LocationId`).
    MoveToLocation,
    /// `target` = 목적지 좌표 `{x, y}`(0~100). 서버가 길찾기로 경로를 정한다. 도달 불가면 `UNREACHABLE`.
    MoveToPoint,
    /// 대상 없음. 그 자리에서 멈춘다 (노선 위면 `stopped_on_route`, 지점 이동이면 `at_point`).
    CancelMove,
    /// `target_id` = 보류 중인 포획 개체(`pending_tamed`)의 개체 ID(문자열). 부대가 가득 차면 `SQUAD_FULL`.
    EnlistUnit,
    /// `target_id` = 부대 유닛 또는 보류 중인 포획 개체의 개체 ID(문자열).
    ReleaseUnit,
    /// `target_id` = `attack` | `balanced` | `retreat`.
    SetTactic,
    /// `target_id` = 보류 중인 포획 개체, `replace_target_id` = 방생할 부대 유닛. 부대가 가득 찼을 때 교체한다.
    ReplaceUnit,
    /// 대상 없음. 휴식하며 HP·MP 를 회복한다.
    Rest,
    /// `target_id` = 사건 ID(`world.events[].id`), 선택 `kind`·`amount`. 사건이 활성이 아니면 `EVENT_NOT_ACTIVE`.
    ContributeEvent,
    /// `target_id` = 주변 항목 ID(`nearby.entries[].id`). 서버가 그 개체의 현재 위치로 길찾기해 이동을 시작한다(응답은 `move_to_point` 와 같다). 더는 보이지 않으면 `TARGET_NOT_FOUND`.
    ApproachNearby,
    /// `mode` = `walk` | `run`. 이동 중에만 쓴다(아니면 `INVALID_ACTION`). 경로를 다시 찾지 않고 남은 구간의 속도·도착 시각만 다시 계산한다.
    SetMoveMode,
    /// 대상 없음. 전투 뒤 멈춘 이동(`paused_move`)을 이어 간다. 멈춘 이동이 없으면 `INVALID_ACTION`. 응답은 `move_to_point` 와 같다.
    ResumeMove,
}
