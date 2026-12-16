//! 자동 발견 탐색 게이지 (design/29 6.4~6.6, D-073 C): 시간 경과로 체인별 게이지가 오르고, 2·4·6 에서 결과가 나온다.
//! 순수 함수다 — 시각·위치·깊이는 모두 인자라 같은 입력이면 같은 결과다. 틱 비용은 체인 수와 무관하다
//! (체인 색인에서 반경 안 칸만 본다).

use std::collections::HashMap;

use living_world_domain::character::{Exploration, TrailProgress};
use living_world_domain::ids::TrailId;
use living_world_domain::map::{Bearing, MapPoint};
use living_world_domain::world::{Dungeon, Trail};

use crate::encounter::DepthTier;
use crate::trail::constants::{
    GAUGE_BEARING, GAUGE_EXPOSE, GAUGE_PER_TICK, GAUGE_SCOUT_BONUS, GAUGE_SCOUT_MASTERY,
    GAUGE_TICK_MAX, GAUGE_VAGUE, REQUIRED_TRACKING_BANDS, REQUIRED_TRACKING_TOP,
    TRACE_DEPTH_FACTOR, TRAIL_CELL_KM,
};
use crate::trail::investigate::scouting_radius_factor;

/// 틱 사이에 캐릭터가 하던 일. 걷기·정지·휴식만 게이지를 올린다 (달리는 동안은 흔적을 놓친다, D-005 와 같은 방향).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    Walking,
    Standing,
    Resting,
    Running,
    Battle,
    Dungeon,
}

impl Activity {
    /// 이 활동이 게이지를 올리는가.
    pub fn accrues(self) -> bool {
        matches!(
            self,
            Activity::Walking | Activity::Standing | Activity::Resting
        )
    }
}

/// 게이지가 닿은 단계의 결과.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExploreStep {
    /// 게이지 2: 방향 없는 막연한 느낌.
    Vague,
    /// 게이지 4: 체인 첫 지점의 방위.
    Bearing(Bearing),
    /// 게이지 6: 첫 지점이 `nearby` 의 흔적으로 드러난다.
    Exposed,
}

/// 틱 결과 한 건 (체인, 단계).
#[derive(Debug, Clone, PartialEq)]
pub struct ExploreEvent {
    pub trail: TrailId,
    pub step: ExploreStep,
}

/// 틱 입력.
#[derive(Debug, Clone, Copy)]
pub struct TickInput {
    pub activity: Activity,
    pub depth: DepthTier,
    /// 정찰 숙련 (발견 전이면 `None`).
    pub scouting: Option<u32>,
    /// 추적 숙련 (발견 전이면 `None`, 0 과 같다). 체인의 필요 숙련에 모자라면 그 체인은 무시한다 (D-100).
    pub tracking: Option<u32>,
    pub position: MapPoint,
    /// 지형·시간대로 정한 유효 지각 반경 `R` (정찰 보정 전, km).
    pub base_radius_km: f64,
}

/// 체인 첫 지점을 칸으로 색인한다. 체인 데이터가 바뀌면 다시 만든다.
#[derive(Debug, Clone, Default)]
pub struct TrailIndex {
    cells: HashMap<(i64, i64), Vec<usize>>,
    /// 체인 번호별 필요 추적 숙련 (색인을 만들 때 한 번 계산해 틱마다 값만 읽는다).
    required: Vec<u32>,
}

impl TrailIndex {
    pub fn new(trails: &[Trail], dungeons: &[Dungeon]) -> TrailIndex {
        let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, trail) in trails.iter().enumerate() {
            if let Some(first) = trail.waypoints.first() {
                cells.entry(cell_of(*first)).or_default().push(index);
            }
        }
        TrailIndex {
            cells,
            required: trails
                .iter()
                .map(|trail| required_tracking(trail, dungeons))
                .collect(),
        }
    }

    /// 체인 번호의 필요 추적 숙련 (없는 번호는 0).
    pub fn required(&self, number: usize) -> u32 {
        self.required.get(number).copied().unwrap_or(0)
    }

    /// `point` 에서 `radius_km` 안일 수 있는 체인 번호 (칸 단위로 거른 후보, 번호 순).
    pub fn near(&self, point: MapPoint, radius_km: f64) -> Vec<usize> {
        let (cx, cy) = cell_of(point);
        let reach = (radius_km / TRAIL_CELL_KM).ceil() as i64;
        let mut found = Vec::new();
        for x in (cx - reach)..=(cx + reach) {
            for y in (cy - reach)..=(cy + reach) {
                if let Some(list) = self.cells.get(&(x, y)) {
                    found.extend_from_slice(list);
                }
            }
        }
        found.sort_unstable();
        found
    }
}

/// 체인의 필요 추적 숙련: 명시 값이 우선이고, 없으면 연결된 던전 권장 레벨 구간 (던전이 없으면 0).
fn required_tracking(trail: &Trail, dungeons: &[Dungeon]) -> u32 {
    if let Some(explicit) = trail.min_tracking {
        return explicit;
    }
    let Some(level) = dungeons
        .iter()
        .find(|dungeon| dungeon.entrance == trail.hidden_location)
        .map(|dungeon| dungeon.recommended_level)
    else {
        return 0;
    };
    REQUIRED_TRACKING_BANDS
        .iter()
        .find(|(max_level, _)| level <= *max_level)
        .map_or(REQUIRED_TRACKING_TOP, |(_, mastery)| *mastery)
}

fn cell_of(point: MapPoint) -> (i64, i64) {
    (
        (point.x / TRAIL_CELL_KM).floor() as i64,
        (point.y / TRAIL_CELL_KM).floor() as i64,
    )
}

/// 틱 한 번의 게이지 증가: 깊이별 값에 정찰 숙련 3 이상이면 +1, 한 틱 최대 +3.
pub fn gauge_increment(depth: DepthTier, scouting: Option<u32>) -> u32 {
    let bonus = if scouting.is_some_and(|level| level >= GAUGE_SCOUT_MASTERY) {
        GAUGE_SCOUT_BONUS
    } else {
        0
    };
    (GAUGE_PER_TICK[depth.index() as usize] + bonus).min(GAUGE_TICK_MAX)
}

/// 흔적 지각 반경 (km): 지각 `R` × 깊이 배수 × 정찰 숙련 배율 (D-073 C, D-098).
pub fn trace_radius_km(base_radius_km: f64, depth: DepthTier, scouting: Option<u32>) -> f64 {
    base_radius_km * TRACE_DEPTH_FACTOR[depth.index() as usize] * scouting_radius_factor(scouting)
}

/// 게임 10분 틱 하나: 활동이 게이지를 올리는 것이고 체인 첫 지점이 흔적 지각 반경 안일 때만 체인별로 올린다
/// (반경 밖에서는 오르지도 줄지도 않는다). 닿은 단계마다 결과를 돌려준다 (한 틱에 여러 단계를 넘으면 차례로).
/// 이미 드러났거나 조사를 시작한 체인은 건너뛴다. 게이지 6 이 되면 체인은 드러난 것으로 기록되고 게이지는 0 으로 돌아간다.
pub fn explore_tick(
    exploration: &mut Exploration,
    trails: &[Trail],
    index: &TrailIndex,
    progress: &[TrailProgress],
    input: &TickInput,
) -> Vec<ExploreEvent> {
    if !input.activity.accrues() {
        return Vec::new();
    }
    let radius = trace_radius_km(input.base_radius_km, input.depth, input.scouting);
    let step = gauge_increment(input.depth, input.scouting);
    let tracked = input.tracking.unwrap_or(0);
    let mut events = Vec::new();
    for number in index.near(input.position, radius) {
        let Some(trail) = trails.get(number) else {
            continue;
        };
        let Some(first) = trail.waypoints.first().copied() else {
            continue;
        };
        if index.required(number) > tracked
            || first.distance(input.position) > radius
            || started(progress, &trail.id)
        {
            continue;
        }
        let entry = exploration.entry_mut(&trail.id);
        if entry.exposed {
            continue;
        }
        let before = entry.gauge;
        entry.gauge = (before + step).min(GAUGE_EXPOSE);
        let after = entry.gauge;
        if before < GAUGE_VAGUE && after >= GAUGE_VAGUE {
            events.push(ExploreEvent {
                trail: trail.id.clone(),
                step: ExploreStep::Vague,
            });
        }
        if before < GAUGE_BEARING && after >= GAUGE_BEARING {
            events.push(ExploreEvent {
                trail: trail.id.clone(),
                step: ExploreStep::Bearing(Bearing::between(input.position, first)),
            });
        }
        if after >= GAUGE_EXPOSE {
            entry.gauge = 0;
            entry.exposed = true;
            events.push(ExploreEvent {
                trail: trail.id.clone(),
                step: ExploreStep::Exposed,
            });
        }
    }
    events
}

/// 지금 유효한 힌트 하나: 게이지 2 이상인 미노출 체인 중 가장 가까운 것 (첫 지점이 흔적 지각 반경 안일 때만, 추적 숙련이 모자란 체인은 제외, D-100).
/// `(단계 1·2, 단계 2 의 방위)`. 건드린 체인만 훑으므로 체인 전체를 보지 않는다.
pub fn current_hint(
    exploration: &Exploration,
    trails: &[Trail],
    index: &TrailIndex,
    progress: &[TrailProgress],
    position: MapPoint,
    radius_km: f64,
    tracking: Option<u32>,
) -> Option<(u8, Option<Bearing>)> {
    exploration
        .chains
        .iter()
        .filter(|chain| !chain.exposed && chain.gauge >= GAUGE_VAGUE)
        .filter(|chain| !started(progress, &chain.trail))
        .filter_map(|chain| {
            let number = trails.iter().position(|trail| trail.id == chain.trail)?;
            if index.required(number) > tracking.unwrap_or(0) {
                return None;
            }
            let first = trails[number].waypoints.first().copied()?;
            let distance = first.distance(position);
            (distance <= radius_km).then_some((distance, chain.gauge, first))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, gauge, first)| {
            if gauge >= GAUGE_BEARING {
                (2, Some(Bearing::between(position, first)))
            } else {
                (1, None)
            }
        })
}

/// 조사를 시작한 체인인가 (단서가 1 이상이면 이미 드러난 것으로 본다, D-098 옛 저장본 호환).
pub fn started(progress: &[TrailProgress], trail: &TrailId) -> bool {
    progress.iter().any(|p| &p.trail == trail && p.clues > 0)
}

#[cfg(test)]
mod tests;
