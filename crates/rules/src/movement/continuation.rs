//! 전투 뒤 이동 계속 (SRV-62): 전투로 끊긴 이동을 이어 갈지, 그 자리에서 멈춰 고르게 할지 정한다.
//! 순수 규칙이다: 전투 결과와 HP 비율만 보고 정한다 (조우 규칙·쿨다운은 건드리지 않는다).

use living_world_domain::ids::{LocationId, RouteId};
use living_world_domain::map::MapPoint;
use serde::{Deserialize, Serialize};

use super::pathing::MovementMode;
use super::travel::{Travel, TravelKind};

/// 이어 가려면 전투 뒤 HP 가 최대 HP 의 이 비율(%) 이상이어야 한다 (미만이면 멈춘다).
pub const RESUME_MIN_HP_PERCENT: u32 = 30;

/// 전투가 끝난 모습 (이동 계속을 정하는 데 쓰는 만큼만).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Victory,
    Defeat,
    Fled,
    Draw,
}

/// 이동을 멈춰 선택지를 주는 까닭.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PauseReason {
    Defeat,
    Fled,
    Draw,
    /// 이겼지만 HP 가 최대의 30% 미만이다.
    LowHp,
}

/// 전투 뒤 결정.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterBattle {
    Resume,
    Pause(PauseReason),
}

/// 전투로 끊긴 이동을 다시 시작하는 데 필요한 것 (이동을 시작할 때 기록한다).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResumeMove {
    /// 최종 목적지 좌표 (노선 이동이면 도착 장소의 좌표).
    pub target: MapPoint,
    /// 목적지가 장소일 때 그 장소.
    pub destination: Option<LocationId>,
    /// 노선 이동이면 그 노선.
    pub route: Option<RouteId>,
    pub mode: MovementMode,
    /// 이동 명령의 `continue_after_battle` (생략하면 켬).
    pub continue_after_battle: bool,
    /// 멈춰 선택지를 기다리는 중이면 그 까닭.
    #[serde(default)]
    pub paused: Option<PauseReason>,
}

impl ResumeMove {
    /// 방금 시작한 이동에서 만든다.
    pub fn from_travel(travel: &Travel, continue_after_battle: bool) -> ResumeMove {
        let (destination, route) = match &travel.kind {
            TravelKind::Route { route, to, .. } => (Some(to.clone()), Some(route.clone())),
            TravelKind::Free => (None, None),
        };
        ResumeMove {
            target: travel.destination(),
            destination,
            route,
            mode: travel.mode_at(travel.departed_at),
            continue_after_battle,
            paused: None,
        }
    }
}

/// HP 가 최대의 `RESUME_MIN_HP_PERCENT`% 미만인가 (전투 뒤 이어 가기와 접촉 전 멈춤이 같은 기준을 쓴다).
pub fn is_low_hp(hp: u32, max_hp: u32) -> bool {
    u64::from(hp) * 100 < u64::from(max_hp) * u64::from(RESUME_MIN_HP_PERCENT)
}

/// 전투 뒤 이동을 이어 갈지: 이기고 HP 가 최대의 30% 이상이면 이어 가고, 그 밖에는 멈춘다.
pub fn after_battle(ending: Ending, hp: u32, max_hp: u32) -> AfterBattle {
    match ending {
        Ending::Defeat => AfterBattle::Pause(PauseReason::Defeat),
        Ending::Fled => AfterBattle::Pause(PauseReason::Fled),
        Ending::Draw => AfterBattle::Pause(PauseReason::Draw),
        Ending::Victory if is_low_hp(hp, max_hp) => AfterBattle::Pause(PauseReason::LowHp),
        Ending::Victory => AfterBattle::Resume,
    }
}
