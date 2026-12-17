//! 숨은 단련치 (design/35 §2, D-154 A): 단계 한정 수련이 쌓는 서버 전용 점수. 스냅샷에는 거친 단계만 나가고 점수와 내역은 보이지 않는다.
//!
//! 점수는 기존 스탯 식에 더해진다: `HIDDEN_POINTS_PER_STAT` 점이 그 스탯 +1 이다 (가설, 1점 = 0.25, 40점 = +10, 소수는 버린다).
//! 환산 비율은 전투 입력(능력치)을 바꾸므로 시드가 아니라 코드 상수이고 규칙 버전 21 에 묶인다.

use serde::{Deserialize, Serialize};

use super::types::Character;
use crate::stats::{BaseStats, StatId};

/// 숨은 점수 몇 점이 스탯 +1 인가 (규칙 버전 21).
pub const HIDDEN_POINTS_PER_STAT: u32 = 4;

/// 단계 하나의 숨은 진행. 저장되며 옛 저장본에는 없다 (0 에서 시작).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HiddenProgress {
    /// 수련 단계 ID.
    pub stage: String,
    /// 점수가 합산되는 스탯 (단계가 정한다).
    pub stat: StatId,
    /// 지금까지 얻은 점수 (단계 상한까지, 영구).
    pub points: u32,
    /// 다음 1점까지 친 타격 수.
    pub hits: u32,
    /// `day_points` 가 센 게임 날짜.
    pub day: u64,
    /// 그날 얻은 점수 (일 상한의 근거).
    pub day_points: u32,
}

impl HiddenProgress {
    /// 이 단계가 스탯에 더하는 값.
    pub fn bonus(&self) -> u32 {
        self.points / HIDDEN_POINTS_PER_STAT
    }
}

impl Character {
    /// 숨은 점수가 기본 스탯에 더하는 값 (스탯 합계 `stat_totals` 에 들어간다).
    pub fn hidden_bonus(&self) -> BaseStats {
        self.hidden
            .iter()
            .fold(BaseStats::default(), |sum, progress| {
                sum.with_added(progress.stat, progress.bonus())
            })
    }

    /// 단계의 숨은 점수 (없으면 0).
    pub fn hidden_points(&self, stage: &str) -> u32 {
        self.hidden
            .iter()
            .find(|progress| progress.stage == stage)
            .map_or(0, |progress| progress.points)
    }
}
