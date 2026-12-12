//! 이동 중 조우 판정 시각: 출발 + 10분 × k, 마지막 10분 미만 조각은 도착 시점에 한 번.

use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};

use super::constants::ENCOUNTER_INTERVAL_MINUTES;
use super::travel::Travel;

const INTERVAL_SECONDS: u64 = ENCOUNTER_INTERVAL_MINUTES as u64 * SECONDS_PER_MINUTE;

/// 조우 판정 한 번의 시각과 그 판정이 맡는 구간 길이.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checkpoint {
    /// 판정 게임 시각.
    pub at: GameTime,
    /// 출발 이후 흐른 게임 초.
    pub elapsed_seconds: u64,
    /// 이 판정이 맡는 구간 길이(게임 초). 한 주기(10분)면 확률 그대로, 짧으면 길이에 비례해 줄인다.
    pub piece_seconds: u64,
    /// 도착 시점의 마지막 판정인지 (이 판정이 도착 판정을 대신한다).
    pub is_final: bool,
}

/// `after` 보다 뒤에 오는 첫 판정 지점. 도착 이후거나 이동 시간이 0 이면 `None`.
/// 경로 위 정지 뒤 재개한 이동(가상 출발 시각)도 같은 식이라 이미 지난 판정을 다시 굴리지 않는다.
pub fn next_checkpoint(travel: &Travel, after: GameTime) -> Option<Checkpoint> {
    let total = travel.total_seconds();
    let elapsed = after.seconds_since(travel.departed_at);
    if total == 0 || elapsed >= total {
        return None;
    }
    let next = (elapsed / INTERVAL_SECONDS + 1) * INTERVAL_SECONDS;
    if next < total {
        return Some(Checkpoint {
            at: GameTime(travel.departed_at.0 + next),
            elapsed_seconds: next,
            piece_seconds: INTERVAL_SECONDS,
            is_final: false,
        });
    }
    Some(Checkpoint {
        at: travel.arrives_at(),
        elapsed_seconds: total,
        piece_seconds: total - (total - 1) / INTERVAL_SECONDS * INTERVAL_SECONDS,
        is_final: true,
    })
}

/// 도착 시점의 마지막 판정 (도착 작업이 굴린다). 이동 시간이 0 이면 `None`.
pub fn arrival_checkpoint(travel: &Travel) -> Option<Checkpoint> {
    next_checkpoint(travel, GameTime(travel.arrives_at().0.checked_sub(1)?))
}
