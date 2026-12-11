//! 행동 후보와 입력 상태 타입.

use living_world_domain::character::Character;
use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::GameMap;
use living_world_domain::time::GameTime;
use living_world_domain::unit::Army;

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
    /// 이동 중 취소 (`cancel_move`).
    CancelMove,
    /// 시간을 쓰지 않는 열람.
    View(InfoView),
}

/// 후보 생성 입력. 모두 엔진이 가진 현재 상태의 읽기 전용 참조다.
#[derive(Debug, Clone, Copy)]
pub struct ActionContext<'a> {
    pub map: &'a GameMap,
    pub character: &'a Character,
    pub army: &'a Army,
    pub engagement: Engagement,
    pub now: GameTime,
}
