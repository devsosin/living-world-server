//! 수련: 활동으로 스탯 +1 (design/33 "수련", D-129 A). 서버 내부 카운터이고 단계는 얻은 포인트 수(`Character::trained`)다.
//!
//! 진행은 스탯마다 하나의 막대다(여러 활동이 같은 막대를 다른 비율로 채운다). 단위와 임계 규칙은
//! `living_world_rules::training` 이 정하고, 여기는 값과 산술만 둔다.

use serde::{Deserialize, Serialize};

use crate::stats::StatId;

/// 스탯 하나의 수련 진행.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatTraining {
    /// 다음 +1 까지 채운 양 (`rules::training` 의 진행 단위).
    pub progress: u64,
    /// 마지막으로 +1 을 얻은 게임 날짜 (`게임 초 ÷ 86400`). 하루 +1 상한의 근거다.
    pub last_gain_day: Option<u64>,
}

/// 4 스탯의 수련 진행과 허수아비 요청 간격.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Training {
    pub strength: StatTraining,
    pub vitality: StatTraining,
    pub agility: StatTraining,
    pub intellect: StatTraining,
    /// 다음 허수아비 타격을 칠 수 있는 게임 초 (요청 한도, 서버 내부).
    #[serde(default)]
    pub dummy_ready_at: u64,
}

impl Training {
    pub fn get(&self, stat: StatId) -> StatTraining {
        match stat {
            StatId::Str => self.strength,
            StatId::Vit => self.vitality,
            StatId::Agi => self.agility,
            StatId::Int => self.intellect,
        }
    }

    pub fn get_mut(&mut self, stat: StatId) -> &mut StatTraining {
        match stat {
            StatId::Str => &mut self.strength,
            StatId::Vit => &mut self.vitality,
            StatId::Agi => &mut self.agility,
            StatId::Int => &mut self.intellect,
        }
    }
}
