//! 기본 스탯 4종과 능력치 식 (design/33, D-121·D-122).
//!
//! **스탯**(`BaseStats`)은 캐릭터가 가진 기본값이고, **능력치**(`Attributes`)는 스탯에서 식으로 나오는
//! 파생값이다. 식은 `derive` 한 곳에만 둔다(캐릭터가 레벨업·직업 변경 때 능력치 캐시를 채우므로
//! 도메인에 둔다). 구성 목록(`parts`)과 계산 순서는 `living_world_rules::attributes` 가 맡는다.

mod derive;

use serde::{Deserialize, Serialize};

pub use derive::{
    MAX_ATTACK_SPEED, MAX_CRIT_BASIS_POINTS, MAX_MOVE_SPEED, attack_speed_agi_part,
    attack_speed_mastery_part, attack_speed_percent, crit_basis_points, derive, main_stat,
    move_speed_percent, stamina_max,
};

/// 스탯 종류 목록 (표시·순회 순서: 힘/체력/민첩/지능).
pub const STAT_IDS: [StatId; 4] = [StatId::Str, StatId::Vit, StatId::Agi, StatId::Int];

/// 스탯 종류(4종). 감각은 두지 않는다 (D-122 B).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatId {
    /// 힘.
    Str,
    /// 체력.
    Vit,
    /// 민첩.
    Agi,
    /// 지능.
    Int,
}

/// 기본 스탯 4종의 값 묶음. 직업 표에서는 레벨당 성장(1/1000 단위)에도 쓴다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BaseStats {
    #[serde(rename = "str")]
    pub strength: u32,
    #[serde(rename = "vit")]
    pub vitality: u32,
    #[serde(rename = "agi")]
    pub agility: u32,
    #[serde(rename = "int")]
    pub intellect: u32,
}

impl BaseStats {
    /// 전부 0.
    pub const ZERO: BaseStats = BaseStats {
        strength: 0,
        vitality: 0,
        agility: 0,
        intellect: 0,
    };

    /// 한 스탯의 값.
    pub fn get(self, stat: StatId) -> u32 {
        match stat {
            StatId::Str => self.strength,
            StatId::Vit => self.vitality,
            StatId::Agi => self.agility,
            StatId::Int => self.intellect,
        }
    }

    /// 한 스탯에 `amount` 를 더한 값 (오버플로는 포화).
    pub fn with_added(self, stat: StatId, amount: u32) -> BaseStats {
        let mut next = self;
        let slot = match stat {
            StatId::Str => &mut next.strength,
            StatId::Vit => &mut next.vitality,
            StatId::Agi => &mut next.agility,
            StatId::Int => &mut next.intellect,
        };
        *slot = slot.saturating_add(amount);
        next
    }

    /// 항목별 합 (오버플로는 포화).
    pub fn plus(self, other: BaseStats) -> BaseStats {
        BaseStats {
            strength: self.strength.saturating_add(other.strength),
            vitality: self.vitality.saturating_add(other.vitality),
            agility: self.agility.saturating_add(other.agility),
            intellect: self.intellect.saturating_add(other.intellect),
        }
    }

    /// `self + floor(milli × times ÷ 1000)` (직업 자동 성장: `milli` 는 1/1000 단위).
    pub fn grown_milli(self, milli: BaseStats, times: u32) -> BaseStats {
        let step = |base: u32, per_level: u32| {
            let gained = u64::from(per_level) * u64::from(times) / 1000;
            base.saturating_add(u32::try_from(gained).unwrap_or(u32::MAX))
        };
        BaseStats {
            strength: step(self.strength, milli.strength),
            vitality: step(self.vitality, milli.vitality),
            agility: step(self.agility, milli.agility),
            intellect: step(self.intellect, milli.intellect),
        }
    }

    /// 전부 0 인가 (저장 생략용).
    pub fn is_zero(&self) -> bool {
        *self == BaseStats::ZERO
    }
}

#[cfg(test)]
mod tests;
