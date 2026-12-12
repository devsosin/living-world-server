//! 행동 후보와 입력 상태 타입.

use living_world_domain::EntityId;
use living_world_domain::character::Character;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::GameMap;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, PendingTamed};

use crate::battle::{Ability, BattleState, CommandError};
use crate::state::Engagement;

/// 즉시 열람하는 정보 화면 (시간을 쓰지 않는다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoView {
    Map,
    Inventory,
    Army,
    Log,
}

/// 플레이어에게 보일 수 있는 행동 후보 한 개.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionOption {
    /// 인접 장소로 이동 (`plan_move` 가 받아들이는 목적지).
    Move {
        route: RouteId,
        to: LocationId,
        duration_minutes: u32,
    },
    /// 지도 위 임의 지점으로 이동 (`move_to_point`). 좌표는 후보로 나열할 수 없으므로 일반 능력만
    /// 노출한다: 목적지는 요청 때 받고 서버가 길찾기·도달 가능 여부를 검증한다.
    MovePoint,
    /// 이동 중 취소 (`cancel_move`).
    CancelMove,
    /// 시간을 쓰지 않는 열람.
    View(InfoView),
    /// 부대 편입·방생·교체.
    Army(ArmyOption),
    /// 전투 중 입력 (실시간 틱 전투).
    Combat(CombatOption),
}

/// 전투 중 버튼 하나: 입력의 종류와 지금 켜져 있는지.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CombatOption {
    pub action: CombatAction,
    pub availability: Availability,
}

/// 전투 입력의 종류. 도주는 가장자리로의 `MoveUnit` 이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatAction {
    UseSkill {
        skill: Ability,
        target: Option<EntityId>,
    },
    Tame {
        target: EntityId,
    },
    /// 목표 지점은 입력 때 받는다.
    MoveUnit,
    SetAuto,
}

/// 버튼 활성 여부. 비활성이면 거부될 사유를 함께 준다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Enabled,
    Disabled(CommandError),
}

/// 후보 생성 입력. 모두 엔진이 가진 현재 상태의 읽기 전용 참조다.
#[derive(Debug, Clone, Copy)]
pub struct ActionContext<'a> {
    pub map: &'a GameMap,
    pub character: &'a Character,
    pub army: &'a Army,
    /// 슬롯이 없어 편입을 기다리는 포획 개체.
    pub pending: &'a PendingTamed,
    pub engagement: Engagement,
    /// 전투 중이면 진행 중인 전투 상태 (전투 후보의 근거).
    pub battle: Option<&'a BattleState>,
    pub now: GameTime,
}

/// 부대 관리 후보. 대상은 `EntityId` 이며 엔진이 `unit_enlisted`·`unit_released` 로 확정한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmyOption {
    /// 보류 개체를 부대에 편입 (자리가 있을 때만).
    EnlistPending { unit: EntityId },
    /// 보류 개체를 방생.
    ReleasePending { unit: EntityId },
    /// 부대 유닛을 방생하고 보류 개체를 그 자리에 편입 (부대가 가득 찼을 때만).
    Replace {
        pending: EntityId,
        release: EntityId,
    },
    /// 부대 유닛을 방생.
    ReleaseUnit { unit: EntityId },
}
