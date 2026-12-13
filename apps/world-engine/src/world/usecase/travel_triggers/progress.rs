//! 이동 진행(절반·남은 약 1/4) 서술.

use living_world_domain::time::GameTime;
use living_world_protocol::NarrationTrigger;
use living_world_rules::movement::Travel;

use super::{Line, Mark, Moment, base, choose, words};
use crate::world::constants::{PROGRESS_MIN_TOTAL_KM, PROGRESS_STEPS};

/// 절반을 넘었을 때와 남은 길이 약 1/4 일 때 (이동당 최대 2회, 짧은 이동은 말하지 않는다).
pub(super) fn progress(m: &Moment<'_>) -> Option<Line> {
    let done = m.state.travel_log.walk.progress_lines;
    let total = m.travel.path.total_distance_km();
    if done >= PROGRESS_STEPS || total < PROGRESS_MIN_TOTAL_KM {
        return None;
    }
    let remaining = remaining_km(m.travel, m.at);
    let quarter = remaining <= total / 4.0;
    if !quarter && (done > 0 || remaining > total / 2.0) {
        return None;
    }
    let rounded = ((remaining * 2.0).round() / 2.0).max(0.5);
    let variant = choose(m, NarrationTrigger::Progress, u64::from(quarter));
    let mut narration = base(
        NarrationTrigger::Progress,
        words::progress(!quarter, &format_km(rounded), variant),
    );
    narration.remaining_km = Some(rounded);
    Some(Line {
        narration,
        mark: Mark::Progress(if quarter { PROGRESS_STEPS } else { 1 }),
        variant,
    })
}

/// 경로를 따라 남은 거리 (km).
fn remaining_km(travel: &Travel, at: GameTime) -> f64 {
    let sample = travel.sample(at);
    let path = &travel.path;
    let Some(next) = path.points.get(sample.segment + 1) else {
        return 0.0;
    };
    let rest: f64 = path
        .segments
        .iter()
        .skip(sample.segment + 1)
        .map(|segment| segment.distance_km)
        .sum();
    sample.point.distance(*next) + rest
}

/// 4.0 → "4", 2.5 → "2.5".
fn format_km(km: f64) -> String {
    if (km - km.round()).abs() < 1e-9 {
        format!("{}", km.round() as u64)
    } else {
        format!("{km:.1}")
    }
}
