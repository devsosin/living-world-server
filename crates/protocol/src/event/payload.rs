//! 이벤트 본문: `kind` 와 `payload` 가 한 열거형으로 묶인다.

use living_world_domain::EntityId;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::MapPoint;
use living_world_domain::time::{GameTime, Position};
use living_world_domain::unit::{Tactic, Unit};
use serde::{Deserialize, Serialize};

use crate::battle::{BattleEndInfo, BattleStartInfo};
use crate::path::PathView;
use crate::snapshot::Encounter;

/// `{"kind": "...", "payload": {...}}` 로 직렬화된다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum EventBody {
    /// 이동 시작. 노선 이동은 `route`·`from`·`to`, 지점 이동은 서버가 계산한 `path` 를 담는다.
    MoveStarted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        route: Option<RouteId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<LocationId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<LocationId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<PathView>,
        started_at_seconds: GameTime,
        arrives_at_seconds: GameTime,
    },
    /// 도착. 장소에 닿으면 `location`, 임의 지점이면 `point`(목적지 좌표)가 온다.
    MoveCompleted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        location: Option<LocationId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        point: Option<MapPoint>,
    },
    /// 이동을 취소해 멈췄다. 노선 위면 `position`(`stopped_on_route`), 지점 이동이면 `point`(멈춘 좌표).
    MoveCancelled {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<Position>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        point: Option<MapPoint>,
    },
    /// 조우 시작. 이동 중 조우면 `position`(노선 위) 또는 `point`(지점 정지 좌표)에 멈춘 곳이 온다
    /// (도착 때 조우면 둘 다 생략).
    EncounterStarted {
        encounter: Encounter,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<Position>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        point: Option<MapPoint>,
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
    /// 보류 목록이 상한(3)을 넘어 가장 오래된 개체가 자동 방생됐다. 수동 방생(`UnitReleased`)과 별개다.
    PendingAutoReleased {
        unit_id: EntityId,
    },
    TacticSet {
        tactic: Tactic,
    },
}
