//! 콘텐츠 예산 (SRV-69, design/09): World AI 가 연 사건이 게임 하루에 몇 건까지인가. 동시 사건 수·지역 점유·쿨다운은
//! `can_start` 가 따로 지키고, 이 예산은 AI 가 사건 밀도를 혼자 끌어올리지 못하게 하는 위쪽 상한이다.

use living_world_domain::time::GameTime;

use super::constants::{AI_EVENT_WINDOW_HOURS, MAX_AI_EVENTS_PER_WINDOW};

const SECONDS_PER_HOUR: u64 = 3600;

/// 지금 AI 가 사건을 하나 더 열 수 있는가. `started` 는 AI 가 연 사건의 시작 시각들이다.
pub fn ai_event_budget_left(started: &[GameTime], now: GameTime) -> bool {
    let window = AI_EVENT_WINDOW_HOURS * SECONDS_PER_HOUR;
    let recent = started
        .iter()
        .filter(|at| now.seconds_since(**at) < window)
        .count();
    recent < MAX_AI_EVENTS_PER_WINDOW
}

/// 창을 지난 기록을 버린다 (저장되는 목록이 끝없이 자라지 않게).
pub fn prune_ai_event_log(started: &mut Vec<GameTime>, now: GameTime) {
    let window = AI_EVENT_WINDOW_HOURS * SECONDS_PER_HOUR;
    started.retain(|at| now.seconds_since(*at) < window);
}
