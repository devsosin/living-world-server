//! 캐릭터·유닛·몬스터가 공유하는 전투 능력치(파생값, design/33 D-121).
//!
//! 용어: **스탯**은 캐릭터가 가진 기본값(후속 `BaseStats`), **능력치**(`Attributes`)는 스탯에서
//! 식으로 나오는 파생값이다.

mod breakdown;

use serde::{Deserialize, Serialize};

pub use breakdown::{
    AttributeChange, AttributeEntry, AttributeId, AttributePart, PartSource, StatEntry,
};

/// 능력치 묶음. 명중·회피는 확률 보정 점수다 (식은 `rules` 가 쓴다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attributes {
    pub max_hp: u32,
    pub max_mp: u32,
    pub attack: u32,
    pub defense: u32,
    pub accuracy: u32,
    pub evasion: u32,
}

impl Attributes {
    /// 전부 0.
    pub const ZERO: Attributes = Attributes {
        max_hp: 0,
        max_mp: 0,
        attack: 0,
        defense: 0,
        accuracy: 0,
        evasion: 0,
    };

    /// 항목별 합 (오버플로는 포화).
    pub fn plus(self, other: Attributes) -> Attributes {
        Attributes {
            max_hp: self.max_hp.saturating_add(other.max_hp),
            max_mp: self.max_mp.saturating_add(other.max_mp),
            attack: self.attack.saturating_add(other.attack),
            defense: self.defense.saturating_add(other.defense),
            accuracy: self.accuracy.saturating_add(other.accuracy),
            evasion: self.evasion.saturating_add(other.evasion),
        }
    }
}

impl Attributes {
    /// `self + growth * times`.
    pub fn grown(self, growth: Attributes, times: u32) -> Attributes {
        Attributes {
            max_hp: self.max_hp + growth.max_hp * times,
            max_mp: self.max_mp + growth.max_mp * times,
            attack: self.attack + growth.attack * times,
            defense: self.defense + growth.defense * times,
            accuracy: self.accuracy + growth.accuracy * times,
            evasion: self.evasion + growth.evasion * times,
        }
    }
}

impl Default for Attributes {
    fn default() -> Attributes {
        Attributes::ZERO
    }
}
