//! 경험치 획득·상실과 스킬 해금.

use super::level::{exp_for_level, level_for_exp};
use super::skill::Skill;
use super::types::{Character, ExpGain};
use crate::ids::SkillId;

impl Character {
    /// 경험치를 얻고 레벨업·스킬 해금을 반영한다. 레벨업 시 최대치만 늘고 현재 HP/MP 는 그대로다.
    pub fn gain_exp(&mut self, amount: u64, catalog: &[Skill]) -> ExpGain {
        self.exp = self.exp.saturating_add(amount);
        let new_level = level_for_exp(self.exp);
        if new_level <= self.level {
            return ExpGain::default();
        }
        let levels_gained = new_level - self.level;
        self.level = new_level;
        self.stats = self.job.stats_at(new_level);
        let unlocked_skills = self.unlock_skills(catalog);
        ExpGain {
            levels_gained,
            unlocked_skills,
        }
    }

    /// 경험치를 잃는다. 현재 레벨의 시작 경험치 밑으로는 내려가지 않는다 (레벨 하락 없음, DOC-4).
    pub fn lose_exp(&mut self, amount: u64) {
        self.exp = self
            .exp
            .saturating_sub(amount)
            .max(exp_for_level(self.level));
    }

    /// 현재 레벨에서 풀리는 스킬 중 아직 없는 것을 추가하고 ID 를 돌려준다.
    pub fn unlock_skills(&mut self, catalog: &[Skill]) -> Vec<SkillId> {
        let mut unlocked = Vec::new();
        for skill in catalog {
            if skill.unlock_level <= self.level && !self.skills.contains(&skill.id) {
                self.skills.push(skill.id.clone());
                unlocked.push(skill.id.clone());
            }
        }
        unlocked
    }
}
