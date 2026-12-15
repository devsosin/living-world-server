//! 포획 몬스터 종별 능력치 성장표 (design/26, 수치는 가설).

use serde::{Deserialize, Serialize};

use crate::stats::Stats;

/// 레벨당 증가분의 배수: `per_level_x10` 은 레벨당 증가분의 10배 정수다.
const GROWTH_SCALE: u32 = 10;

/// 종의 성장표. 포획 직후(1레벨) 능력치는 `base` 다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeciesGrowth {
    /// 1레벨 능력치.
    pub base: Stats,
    /// 레벨당 증가분 × 10.
    pub per_level_x10: Stats,
}

impl SpeciesGrowth {
    /// 레벨 `level`(1 미만은 1) 의 능력치: `기본 + floor(성장 × (레벨 − 1) ÷ 10)`.
    pub fn stats_at(&self, level: u32) -> Stats {
        let steps = level.max(1) - 1;
        let gain = |per_level: u32| per_level.saturating_mul(steps) / GROWTH_SCALE;
        let (base, growth) = (self.base, self.per_level_x10);
        Stats {
            max_hp: base.max_hp.saturating_add(gain(growth.max_hp)),
            max_mp: base.max_mp.saturating_add(gain(growth.max_mp)),
            attack: base.attack.saturating_add(gain(growth.attack)),
            defense: base.defense.saturating_add(gain(growth.defense)),
            accuracy: base.accuracy.saturating_add(gain(growth.accuracy)),
            evasion: base.evasion.saturating_add(gain(growth.evasion)),
        }
    }
}
