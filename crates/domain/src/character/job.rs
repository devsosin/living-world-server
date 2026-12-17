//! 직업: 레벨당 능력치 성장 곡선 하나를 정한다 (스킬은 잠그지 않는다, D-039).

use serde::{Deserialize, Serialize};

use super::constants::{
    ADVENTURER_BASE_STATS, ADVENTURER_GROWTH_PER_LEVEL, MAGE_BASE_STATS, MAGE_GROWTH_PER_LEVEL,
    RANGER_BASE_STATS, RANGER_GROWTH_PER_LEVEL, SCOUT_BASE_STATS, SCOUT_GROWTH_PER_LEVEL,
    WARRIOR_BASE_STATS, WARRIOR_GROWTH_PER_LEVEL,
};
use crate::attributes::Attributes;

/// 직업 (design/21). 시작은 `Adventurer`, 요건을 채우면 기본 직업 하나를 고르고(`choose_class`),
/// 그 뒤 `Merchant` 같은 전직(`advance_class`)이 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Adventurer,
    Warrior,
    Mage,
    Scout,
    Ranger,
    /// 전직 직업: 부모(고른 기본 직업)의 성장 곡선을 이어받는다 (`Character::base_stats`).
    Merchant,
    /// 이벤트 직업 (design/21): 경비 대장 브란의 이벤트를 마친 뒤 전직한다. 부모(고른 기본 직업)의 곡선을 이어받는다.
    Sentinel,
}

impl Job {
    /// 레벨에 해당하는 능력치 (기본값 + 레벨당 증가량). 전직 직업은 곡선이 없어 모험가 곡선이다:
    /// 실제 곡선은 `Character::base_stats` 가 부모 직업으로 고른다.
    pub fn stats_at(self, level: u32) -> Attributes {
        let (base, growth) = match self {
            Job::Adventurer | Job::Merchant | Job::Sentinel => {
                (ADVENTURER_BASE_STATS, ADVENTURER_GROWTH_PER_LEVEL)
            }
            Job::Warrior => (WARRIOR_BASE_STATS, WARRIOR_GROWTH_PER_LEVEL),
            Job::Mage => (MAGE_BASE_STATS, MAGE_GROWTH_PER_LEVEL),
            Job::Scout => (SCOUT_BASE_STATS, SCOUT_GROWTH_PER_LEVEL),
            Job::Ranger => (RANGER_BASE_STATS, RANGER_GROWTH_PER_LEVEL),
        };
        base.grown(growth, level.saturating_sub(1))
    }

    /// 기본 직업(`choose_class` 의 후보)인가.
    pub fn is_basic(self) -> bool {
        matches!(self, Job::Warrior | Job::Mage | Job::Scout | Job::Ranger)
    }

    /// 전직 직업(고른 기본 직업의 곡선을 이어받는다)인가.
    pub fn is_advanced(self) -> bool {
        matches!(self, Job::Merchant | Job::Sentinel)
    }
}
