//! 캐릭터별 흔적 체인 진행 (D-031: 발견 기록은 캐릭터별).

use serde::{Deserialize, Serialize};

use crate::ids::TrailId;
use crate::time::GameTime;

/// 체인 하나의 진행: 조사한 지점 수(=단서)와 마지막 조사 시각.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrailProgress {
    pub trail: TrailId,
    /// 순서대로 조사한 지점 수. 다음 조사 대상은 이 번호의 지점이다 (같은 지점은 한 번만 센다).
    pub clues: u32,
    pub last_investigated_at: GameTime,
}
