//! 지점의 조우 위험도와 조우 테이블: 도로 위는 경로 위험도, 도로 밖은 그 지점이 속한 지역 위험도
//! (지형별 가중 없음, design/04 "이동 중 조우"). 실효 위험도는 여기에 지역 가산(활성 적대 사건·불안정한 점령 직후)을 더한다.

use living_world_domain::ids::{EncounterTableId, RegionId};
use living_world_domain::map::{GameMap, MapPoint};

use super::constants::{MAX_DANGER, UNSTABLE_DANGER_BONUS, UNSTABLE_STABILITY};
use super::pathing::road_route_at;

/// 지역 하나의 위험도 가산: 엔진이 세력·사건 상태에서 계산해 넘긴다 (이 모듈은 상태를 모른다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DangerBonus {
    pub region: RegionId,
    pub bonus: u8,
}

/// 지점의 위험도 (0 안전 ~ 5). 도로 위면 그 경로의 위험도, 아니면 속한 지역의 위험도.
pub fn danger_at(map: &GameMap, point: MapPoint) -> u8 {
    if let Some(route) = road_route_at(map, point) {
        return route.danger;
    }
    map.region_at(point).map_or(0, |region| region.danger)
}

/// 기본 위험도에 가산을 더한 실효 위험도 (상한 `MAX_DANGER`).
pub fn effective_danger(base: u8, bonus: u8) -> u8 {
    base.saturating_add(bonus).min(MAX_DANGER)
}

/// 지점의 실효 위험도: `danger_at` + 그 지점이 속한 지역의 가산. 도로 위여도 지역 가산이 붙는다 (가설: 적대 사건은 길도 위협한다).
pub fn effective_danger_at(map: &GameMap, point: MapPoint, bonuses: &[DangerBonus]) -> u8 {
    let bonus = map.region_at(point).map_or(0, |region| {
        bonuses
            .iter()
            .filter(|entry| entry.region == region.id)
            .fold(0u8, |sum, entry| sum.saturating_add(entry.bonus))
    });
    effective_danger(danger_at(map, point), bonus)
}

/// 한 지역의 가산: 진행 중인 적대 사건의 위험 가산 합 + 안정도가 `UNSTABLE_STABILITY` 아래면 (점령 직후 등) 1.
pub fn region_bonus(event_risk: u8, stability: u8) -> u8 {
    let unstable = if stability < UNSTABLE_STABILITY {
        UNSTABLE_DANGER_BONUS
    } else {
        0
    };
    event_risk.saturating_add(unstable)
}

/// 지점에서 조우가 일어나면 쓸 테이블: 같은 지역에서 조우 테이블이 있는 가장 가까운 장소의 것,
/// 지역에 없으면 지도 전체에서 가장 가까운 것. 어디에도 없으면 `None`.
pub fn encounter_table_at(map: &GameMap, point: MapPoint) -> Option<EncounterTableId> {
    let region = map.region_at(point).map(|region| &region.id);
    let nearest = |same_region: bool| {
        map.locations
            .iter()
            .filter(|location| location.encounter_table.is_some())
            .filter(|location| !same_region || Some(&location.region) == region)
            .min_by(|a, b| point.distance(a.point).total_cmp(&point.distance(b.point)))
    };
    nearest(true)
        .or_else(|| nearest(false))
        .and_then(|location| location.encounter_table.clone())
}
