//! 조사 조건·단서 기록·힌트.

use living_world_domain::character::TrailProgress;
use living_world_domain::ids::TrailId;
use living_world_domain::map::{Bearing, MapPoint};
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_domain::world::{TRAIL_WAYPOINTS, Trail};

use super::constants::{
    CLUES_NEEDED, CLUES_NEEDED_TRACKING, HINT_STEP_KM, HINT_STEP_MIN_KM, HINT_STEP_PER_LEVEL_KM,
    INVESTIGATE_GAP_MINUTES, INVESTIGATE_RANGE_KM, SCOUTING_RADIUS_MAX_FACTOR,
    SCOUTING_RADIUS_PER_LEVEL, TRACKING_MASTERY_FEWER_CLUES,
};

/// 체인 흔적을 조사할 수 없는 이유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum InvestigateError {
    /// 이 지점이 지금 차례가 아니다 (이미 조사했거나 앞 지점을 아직 안 봤다).
    #[error("지금 조사할 수 있는 흔적이 아니다")]
    NotNext,
    /// 이미 필요한 단서를 모았다.
    #[error("이 흔적은 이미 끝까지 따라갔다")]
    Completed,
    #[error("흔적에 더 가까이 가야 한다")]
    TooFar,
    /// 같은 체인의 직전 조사로부터 간격이 모자란다.
    #[error("방금 조사를 마쳤다. 잠시 뒤에 다시 살필 수 있다")]
    TooSoon { ready_at: GameTime },
}

/// 정찰 숙련이 지각 반경에 곱하는 배율: `1 + 0.1 × 숙련` (최대 1.5). 발견 전이면 1.
pub fn scouting_radius_factor(mastery: Option<u32>) -> f64 {
    let level = f64::from(mastery.unwrap_or(0));
    (1.0 + SCOUTING_RADIUS_PER_LEVEL * level).min(SCOUTING_RADIUS_MAX_FACTOR)
}

/// 장소가 드러나는 데 필요한 단서: 기본 3, 추적 숙련 3 이상이면 2.
pub fn clues_needed(tracking: Option<u32>) -> u32 {
    if tracking.is_some_and(|level| level >= TRACKING_MASTERY_FEWER_CLUES) {
        CLUES_NEEDED_TRACKING
    } else {
        CLUES_NEEDED
    }
}

/// `index` 번(0 부터) 지점을 `at` 에서 지금 조사할 수 있는가. 지점은 순서대로, 한 번씩만 센다.
///
/// # Errors
/// 차례가 아님·이미 완주·너무 멂·간격 부족.
pub fn check_investigate(
    trail: &Trail,
    progress: Option<&TrailProgress>,
    index: usize,
    at: MapPoint,
    now: GameTime,
    tracking: Option<u32>,
) -> Result<(), InvestigateError> {
    let clues = progress.map_or(0, |p| p.clues);
    if clues >= clues_needed(tracking) || clues as usize >= TRAIL_WAYPOINTS {
        return Err(InvestigateError::Completed);
    }
    let waypoint = trail.waypoints.get(index).copied();
    let Some(waypoint) = waypoint.filter(|_| index == clues as usize) else {
        return Err(InvestigateError::NotNext);
    };
    if at.distance(waypoint) > INVESTIGATE_RANGE_KM {
        return Err(InvestigateError::TooFar);
    }
    if let Some(last) = progress.map(|p| p.last_investigated_at) {
        let ready_at = GameTime(last.0 + INVESTIGATE_GAP_MINUTES * SECONDS_PER_MINUTE);
        if now < ready_at {
            return Err(InvestigateError::TooSoon { ready_at });
        }
    }
    Ok(())
}

/// 단서 하나를 기록하고 새 단서 수를 돌려준다 (체인 진행이 없으면 새로 만든다).
pub fn record_clue(progress: &mut Vec<TrailProgress>, trail: &TrailId, now: GameTime) -> u32 {
    if let Some(entry) = progress.iter_mut().find(|p| &p.trail == trail) {
        entry.clues += 1;
        entry.last_investigated_at = now;
        return entry.clues;
    }
    progress.push(TrailProgress {
        trail: trail.clone(),
        clues: 1,
        last_investigated_at: now,
    });
    1
}

/// 다음 지점의 방위와 거리 힌트. 거리는 추적 숙련이 높을수록 잘게 반올림한다 (0 이 되지 않는다).
pub fn next_hint(from: MapPoint, next: MapPoint, tracking: Option<u32>) -> (Bearing, f64) {
    let step = (HINT_STEP_KM - HINT_STEP_PER_LEVEL_KM * f64::from(tracking.unwrap_or(0)))
        .max(HINT_STEP_MIN_KM);
    let distance = ((from.distance(next) / step).round() * step).max(step);
    (Bearing::between(from, next), distance)
}
