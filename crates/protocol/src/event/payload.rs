//! 이벤트 본문: `kind` 와 `payload` 가 한 열거형으로 묶인다.

use living_world_domain::EntityId;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::time::{GameTime, Position};
use living_world_domain::unit::{Tactic, Unit};
use serde::{Deserialize, Serialize};

use crate::battle::{BattleEndInfo, BattleStartInfo};
use crate::snapshot::Encounter;

/// `{"kind": "...", "payload": {...}}` 로 직렬화된다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum EventBody {
    MoveStarted {
        route: RouteId,
        from: LocationId,
        to: LocationId,
        started_at_seconds: GameTime,
        arrives_at_seconds: GameTime,
    },
    MoveCompleted {
        location: LocationId,
    },
    /// 이동을 취소해 경로 위에서 멈췄다. `position` 은 멈춘 지점(`stopped_on_route`).
    MoveCancelled {
        position: Position,
    },
    /// 조우 시작. 이동 중 조우면 `position` 에 멈춘 지점(`stopped_on_route`)이 온다 (도착 때 조우면 생략).
    EncounterStarted {
        encounter: Encounter,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<Position>,
    },
    UnitEnlisted {
        unit: Unit,
    },
    /// 위의 종류에 속하지 않는 상태 변경.
    StateChanged {
        cause: StateChangeCause,
    },
    /// 전투 시작. 이후 프레임은 이벤트가 아니다 (`BattleMessage`).
    BattleStarted(BattleStartInfo),
    BattleEnded(BattleEndInfo),
}

/// `StateChanged` 의 원인.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StateChangeCause {
    Rested {
        hp: u32,
        mp: u32,
    },
    UnitReleased {
        unit_id: EntityId,
    },
    /// 전투에서 포획했지만 부대가 가득 차 편입하지 못하고 보류됐다 (방생·교체 선택 대기).
    TamedPending {
        unit_id: EntityId,
    },
    TacticSet {
        tactic: Tactic,
    },
}
