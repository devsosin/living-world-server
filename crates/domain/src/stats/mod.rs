//! 캐릭터·유닛·몬스터가 공유하는 전투 능력치.

use serde::{Deserialize, Serialize};

/// 능력치 묶음. 명중·회피는 확률 보정 점수다 (식은 `rules` 가 쓴다).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub max_hp: u32,
    pub max_mp: u32,
    pub attack: u32,
    pub defense: u32,
    pub accuracy: u32,
    pub evasion: u32,
}

impl Stats {
    /// `self + growth * times`.
    pub fn grown(self, growth: Stats, times: u32) -> Stats {
        Stats {
            max_hp: self.max_hp + growth.max_hp * times,
            max_mp: self.max_mp + growth.max_mp * times,
            attack: self.attack + growth.attack * times,
            defense: self.defense + growth.defense * times,
            accuracy: self.accuracy + growth.accuracy * times,
            evasion: self.evasion + growth.evasion * times,
        }
    }
}
