//! 파티 공동 이동 (D-187): 멤버마다 혼자 간다면의 계획을 짜 두고, 가장 느린 멤버의 경로·시간표를 모두가 따른다.
//! 스태미나만 각자의 값이라 한 멤버가 바닥나 걷기로 내려가면 파티 시간표가 곧 그 멤버를 따른다.
//! 같은 시간표를 쓰는 멤버끼리는 조우 판정을 한 번만 굴린다 (`Travel::same_course`).

use std::cmp::Reverse;

use living_world_domain::character::Character;
use living_world_domain::map::{GameMap, MapPoint};
use living_world_domain::time::GameTime;

use super::errors::MoveError;
use super::locate::resting_point;
use super::pathing::MovementMode;
use super::plan::plan_free_move;
use super::travel::Travel;
use crate::stamina::run_drain_percent;
use crate::state::Engagement;

/// 파티가 함께 가는 계획.
#[derive(Debug, Clone, PartialEq)]
pub struct PartyPlan {
    /// 파티를 늦추는 멤버의 순번 (입력 순서).
    pub slowest: usize,
    /// 멤버별 이동 (입력 순서): 경로·시간표는 같고 스태미나만 각자의 값이다.
    pub travels: Vec<Travel>,
}

/// 혼자 갈 때의 계획들 중 가장 느린 것의 순번 (도착이 가장 늦은 것, 같으면 앞 순번). 비었으면 `None`.
pub fn slowest(solo: &[Travel]) -> Option<usize> {
    solo.iter()
        .enumerate()
        .max_by_key(|&(index, travel)| (travel.total_seconds(), Reverse(index)))
        .map(|(index, _)| index)
}

impl Travel {
    /// 같은 경로를 같은 출발 시각·같은 시간표로 가는가 (스태미나 값은 보지 않는다). 파티 공동 이동의 짝을 알아보는 기준이다.
    pub fn same_course(&self, other: &Travel) -> bool {
        self.departed_at == other.departed_at
            && self.kind == other.kind
            && self.path == other.path
            && self.mode_changes == other.mode_changes
    }

    /// 이 멤버가 혼자 같은 경로를 처음 수단으로 갔다면의 계획 (스태미나가 바닥나는 전환은 자기 값으로 다시 센다).
    /// 공동 이동에서 누가 파티를 늦추는지 다시 찾는 데 쓴다.
    pub fn solo(&self) -> Travel {
        Travel {
            mode_changes: Vec::new(),
            ..self.clone()
        }
        .with_exhaustion_planned()
    }

    /// `member` 가 이 경로를 혼자 간다면의 계획.
    fn for_member(&self, member: &Character) -> Travel {
        Travel {
            start_stamina: Some(member.stamina_or_full()),
            run_drain_percent: run_drain_percent(member),
            ..self.clone()
        }
        .solo()
    }

    /// 평균 속도 (km/h): 경로 길이를 전체 소요 시간으로 나눈다. 이동 시간이 0 이면 0.
    pub fn average_speed_kmh(&self) -> f64 {
        let seconds = self.total_seconds();
        if seconds == 0 {
            return 0.0;
        }
        self.path.total_distance_km() / (seconds as f64 / 3_600.0)
    }
}

/// 같은 자리에 선 멤버들이 `target` 으로 함께 가는 계획을 만든다. 길찾기는 한 번이고, 멤버마다 자기 스태미나로
/// 시간표를 짠 뒤 가장 느린 멤버의 것을 모두가 따른다. 각 `Character` 의 스태미나는 `now` 의 값이어야 한다.
///
/// # Errors
/// 멤버가 없거나 자리가 서로 다르면 `InconsistentPosition`, 그 밖에는 `plan_free_move` 와 같다.
pub fn plan_party_move(
    map: &GameMap,
    members: &[Character],
    target: MapPoint,
    mode: MovementMode,
    now: GameTime,
) -> Result<PartyPlan, MoveError> {
    let first = members.first().ok_or(MoveError::InconsistentPosition)?;
    let start = resting_point(map, &first.position).ok_or(MoveError::InconsistentPosition)?;
    for member in members {
        if resting_point(map, &member.position) != Some(start) {
            return Err(MoveError::InconsistentPosition);
        }
    }
    let base = plan_free_move(map, first, Engagement::Free, target, mode, now)?;
    let solo = members
        .iter()
        .map(|member| base.for_member(member))
        .collect();
    Ok(join(solo))
}

/// 가장 느린 멤버의 경로·시간표를 모두가 따르게 한다 (`solo` 는 비어 있지 않다).
fn join(solo: Vec<Travel>) -> PartyPlan {
    let slowest = slowest(&solo).unwrap_or_default();
    let shared = solo[slowest].clone();
    let travels = solo
        .into_iter()
        .map(|own| Travel {
            start_stamina: own.start_stamina,
            run_drain_percent: own.run_drain_percent,
            ..shared.clone()
        })
        .collect();
    PartyPlan { slowest, travels }
}
