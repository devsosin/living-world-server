//! 장비를 반영한 능력치 (design/20 "효과 계산").

use super::types::Character;
use crate::attributes::Attributes;
use crate::item::Item;

/// 무기 숙련 보정 자리 (D-038: 단계당 공격·명중 +3%, 버림). 숙련 규칙(SRV-89)이 값을 채운다.
/// 기본값은 보정 없음이다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProficiencyBonus {
    /// 공격에 더할 퍼센트.
    pub attack_percent: u32,
    /// 명중에 더할 퍼센트.
    pub accuracy_percent: u32,
}

impl ProficiencyBonus {
    /// 공격·명중에 보정을 적용한다 (`값 + 값 * 퍼센트 / 100`, 소수점 버림).
    pub fn apply(self, stats: Attributes) -> Attributes {
        Attributes {
            attack: stats.attack + stats.attack * self.attack_percent / 100,
            accuracy: stats.accuracy + stats.accuracy * self.accuracy_percent / 100,
            ..stats
        }
    }
}

impl Character {
    /// `job.stats_at(level) + Σ 착용 장비 bonus` 에 숙련 보정을 얹은 능력치. 같은 입력이면 같은 값이다.
    /// 카탈로그에 없는 아이템 ID 는 무시한다 (데이터 검증이 막는다).
    pub fn effective_stats(&self, catalog: &[Item], proficiency: ProficiencyBonus) -> Attributes {
        let base = self.base_stats(self.level);
        let with_gear = self
            .equipment
            .worn()
            .filter_map(|id| catalog.iter().find(|item| &item.id == id))
            .fold(base, |sum, item| sum.plus(item.bonus.stats()));
        proficiency.apply(with_gear)
    }

    /// 현재 HP·MP 를 새 최대치로 깎는다 (장비 변경으로 최대치가 줄었을 때).
    pub fn clamp_to(&mut self, effective: Attributes) {
        self.hp = self.hp.min(effective.max_hp);
        self.mp = self.mp.min(effective.max_mp);
    }
}

impl Character {
    /// 그 레벨의 직업 능력치 (장비 전). 전직 직업은 고른 기본 직업의 곡선을 쓴다.
    pub fn base_stats(&self, level: u32) -> Attributes {
        match (self.job, self.class_base) {
            (job, Some(base)) if job.is_advanced() => base.stats_at(level),
            (job, _) => job.stats_at(level),
        }
    }
}
