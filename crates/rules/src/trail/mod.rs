//! 흔적 조사와 체인 규칙 (design/22, D-031): 조사 조건, 단서 필요 수, 다음 지점 힌트, 체인 흔적의 주변 항목,
//! 정찰 숙련이 지각 반경에 곱하는 배율. 순수 계산이다 (시각·위치·진행은 모두 인자).

mod constants;
mod investigate;
mod signs;

pub use constants::{
    CLUES_NEEDED, CLUES_NEEDED_TRACKING, INVESTIGATE_GAP_MINUTES, INVESTIGATE_MINUTES,
    INVESTIGATE_RANGE_KM, TRACKING_MASTERY_FEWER_CLUES,
};
pub use investigate::{
    InvestigateError, check_investigate, clues_needed, next_hint, record_clue,
    scouting_radius_factor,
};
pub use signs::trail_signs;

#[cfg(test)]
mod tests;
