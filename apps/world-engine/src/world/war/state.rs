//! 진행 중인 전쟁의 확정 상태. 월드 상태(`Politics`)가 들고 저장 문서에 함께 실린다.

use living_world_domain::ids::EventId;
use living_world_domain::time::GameTime;
use living_world_rules::war::WarState;
use serde::{Deserialize, Serialize};

use super::constants::WAR_PHASE_HOURS;

const SECONDS_PER_HOUR: u64 = 3600;

/// 전쟁 단계 간격 (게임 초).
pub const WAR_PHASE_SECONDS: u64 = WAR_PHASE_HOURS * SECONDS_PER_HOUR;

/// 사건 하나에 붙은 전쟁: 사건 ID, 전쟁 상태(`rules::war`), 다음 단계 만기.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveWar {
    pub event: EventId,
    pub war: WarState,
    /// 다음 단계를 해결할 게임 시각 (예약 작업의 만기와 같다).
    pub next_due: GameTime,
}
