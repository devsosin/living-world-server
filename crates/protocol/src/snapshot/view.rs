//! 스냅샷 본문.

use living_world_domain::character::Character;
use living_world_domain::map::GameMap;
use living_world_domain::unit::{Army, PendingTamed, Tactic};
use serde::{Deserialize, Serialize};

use super::clock::WorldClock;
use super::encounter::Encounter;
use super::movement::Movement;
use super::nearby::NearbyView;
use crate::action::ActionId;
use crate::pause::PausedMove;
use crate::rest::RestView;
use crate::version::{EventSeq, StateVersion};
use crate::world::WorldView;

/// 이 플레이어가 보는 확정 상태 전체.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// 이 스냅샷에 반영된 마지막 이벤트 순번. 이후 `seq` 부터 이어 받는다.
    pub seq: EventSeq,
    pub state_version: StateVersion,
    pub clock: WorldClock,
    pub map: GameMap,
    pub character: Character,
    pub army: Army,
    /// 슬롯이 없어 편입을 기다리는 포획 개체. 없으면 빈 목록.
    #[serde(default)]
    pub pending_tamed: PendingTamed,
    pub tactic: Tactic,
    /// 이동 중이 아니면 `null` (경로 위에서 멈춰 있어도 `null` — `character.position` 의
    /// `stopped_on_route` 로 알 수 있다).
    pub movement: Option<Movement>,
    /// 조우 중이 아니면 `null`.
    pub encounter: Option<Encounter>,
    /// 지금 요청할 수 있는 행동.
    pub available_actions: Vec<ActionId>,
    /// PHASE 1 세계 소식. 없으면 생략(PHASE 0 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<WorldView>,
    /// PHASE 1 주변 상황. 없으면 생략(주변 모델이 없는 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearby: Option<NearbyView>,
    /// 쉬는 중이면 휴식 상태 (HP·MP 가 늘어나는 중, 예상 완료 시각). 아니면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<RestView>,
    /// 전투 뒤 멈춰 선택을 기다리는 이동. 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_move: Option<PausedMove>,
}
