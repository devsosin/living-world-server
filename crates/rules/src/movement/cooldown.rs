//! 전투 뒤 조우 쿨다운 (D-006): 전투가 끝난 시각부터 `ENCOUNTER_COOLDOWN_MINUTES` 게임분 동안은
//! 이동 중 조우 판정을 건너뛴다. 확률 규칙은 그대로이고, 시각은 모두 인자다.

use living_world_domain::time::GameTime;

use super::constants::ENCOUNTER_COOLDOWN_MINUTES;

/// 전투가 `ended_at` 에 끝났을 때 쿨다운이 풀리는 시각.
pub fn cooldown_until(ended_at: GameTime) -> GameTime {
    ended_at.plus_minutes(u64::from(ENCOUNTER_COOLDOWN_MINUTES))
}

/// `at` 의 조우 판정을 건너뛰어야 하는가 (쿨다운이 풀리는 시각 `until` 전까지).
pub fn in_cooldown(until: Option<GameTime>, at: GameTime) -> bool {
    until.is_some_and(|until| at < until)
}
