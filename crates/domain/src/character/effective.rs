//! 장비를 반영한 능력치 (design/20 "효과 계산").

use super::growth::JobGrowth;
use super::types::Character;
use crate::attributes::Attributes;
use crate::item::{Item, WeaponType};
use crate::stats::{BaseStats, derive};

/// 무기 숙련·단련 보정 자리 (D-038: 단계당 공격·명중 +3%, 버림. design/33 단련의 HP·MP 퍼센트와 방어 평면). `rules::passive` 가 값을 채운다.
/// 기본값은 보정 없음이다.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProficiencyBonus {
    /// 공격에 더할 퍼센트.
    pub attack_percent: u32,
    /// 명중에 더할 퍼센트.
    pub accuracy_percent: u32,
    /// 최대 HP 에 더할 퍼센트 (맷집 단련).
    pub max_hp_percent: u32,
    /// 최대 MP 에 더할 퍼센트 (지팡이 숙련).
    pub max_mp_percent: u32,
    /// 방어에 더할 평면 값 (맷집·검 숙련).
    pub defense_flat: u32,
}

impl ProficiencyBonus {
    /// 보정을 적용한다: 방어는 평면 가산, 나머지는 `값 + 값 * 퍼센트 / 100` (소수점 버림).
    pub fn apply(self, stats: Attributes) -> Attributes {
        Attributes {
            attack: stats.attack + stats.attack * self.attack_percent / 100,
            accuracy: stats.accuracy + stats.accuracy * self.accuracy_percent / 100,
            max_hp: stats.max_hp + stats.max_hp * self.max_hp_percent / 100,
            max_mp: stats.max_mp + stats.max_mp * self.max_mp_percent / 100,
            defense: stats.defense + self.defense_flat,
            ..stats
        }
    }
}

impl Character {
    /// `식(스탯 합계, 무기 계열) + Σ 착용 장비 bonus` 에 숙련 보정을 얹은 능력치. 같은 입력이면 같은 값이다.
    /// 카탈로그에 없는 아이템 ID 는 무시한다 (데이터 검증이 막는다).
    pub fn effective_stats(&self, catalog: &[Item], proficiency: ProficiencyBonus) -> Attributes {
        self.effective_stats_as(catalog, proficiency, self.weapon_type(catalog))
    }

    /// `effective_stats` 인데 공격력 식의 무기 계열만 `formula_weapon` 으로 바꾼 값. 장비 가산·숙련 보정은 그대로다
    /// (스킬의 `scales_as`: 장착 무기와 상관없이 스킬 계열의 주 스탯 식을 쓴다, design/33).
    pub fn effective_stats_as(
        &self,
        catalog: &[Item],
        proficiency: ProficiencyBonus,
        formula_weapon: Option<WeaponType>,
    ) -> Attributes {
        let base = derive(self.stat_totals(self.level), formula_weapon);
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
    /// 그 레벨의 스탯 합계 = 직업 기본 + 자동 성장 + 배분 + 수련 + 숨은 단련 (design/33 "계산 순서" 1, design/35 D-154 A). 전직 직업은
    /// 고른 기본 직업의 표를 쓰고, 직업이 바뀌어도 배분·수련 포인트는 그대로 남는다.
    pub fn stat_totals(&self, level: u32) -> BaseStats {
        self.growth_table()
            .at_level(level)
            .plus(self.allocated)
            .plus(self.trained)
            .plus(self.hidden_bonus())
    }

    /// 지금 쓰는 직업 성장 표 (전직 직업은 고른 기본 직업의 표).
    pub fn growth_table(&self) -> JobGrowth {
        match (self.job, self.class_base) {
            (job, Some(base)) if job.is_advanced() => base.growth(),
            (job, _) => job.growth(),
        }
    }

    /// 그 레벨의 능력치 (장비·무기 전, 맨손 식). `stats` 캐시를 채우는 값이다.
    pub fn base_stats(&self, level: u32) -> Attributes {
        derive(self.stat_totals(level), None)
    }

    /// 장착한 무기의 계열 (없으면 `None`).
    pub fn weapon_type(&self, catalog: &[Item]) -> Option<WeaponType> {
        self.equipment
            .weapon
            .as_ref()
            .and_then(|id| catalog.iter().find(|item| &item.id == id))
            .and_then(|item| item.weapon_type)
    }
}
