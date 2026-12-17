//! 직업: 레벨당 자동 성장 표 하나를 정한다 (스킬은 잠그지 않는다, D-039). 표는 `growth` 가 시드에서 읽는다.

use serde::{Deserialize, Serialize};

use crate::attributes::Attributes;
use crate::stats::derive;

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
    /// 전직 직업: 부모(고른 기본 직업)의 성장 표를 이어받는다 (`Character::stat_totals`).
    Merchant,
    /// 이벤트 직업 (design/21): 경비 대장 브란의 이벤트를 마친 뒤 전직한다. 부모(고른 기본 직업)의 표를 이어받는다.
    Sentinel,
}

impl Job {
    /// 직업 표만으로 나오는 능력치 (배분·수련 0, 장비·무기 없음). 전직 직업은 모험가 표다.
    pub fn stats_at(self, level: u32) -> Attributes {
        derive(self.growth().at_level(level), None)
    }

    /// 기본 직업(`choose_class` 의 후보)인가.
    pub fn is_basic(self) -> bool {
        matches!(self, Job::Warrior | Job::Mage | Job::Scout | Job::Ranger)
    }

    /// 전직 직업(고른 기본 직업의 표를 이어받는다)인가.
    pub fn is_advanced(self) -> bool {
        matches!(self, Job::Merchant | Job::Sentinel)
    }
}
