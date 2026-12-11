//! 플레이어 캐릭터: 자원·성장·스킬·인벤토리.

use serde::{Deserialize, Serialize};

use crate::EntityId;
use crate::constants::{ADVENTURER_BASE_STATS, ADVENTURER_GROWTH_PER_LEVEL, EXP_STEP, MAX_LEVEL};
use crate::ids::SkillId;
use crate::item::Inventory;
use crate::stats::Stats;
use crate::time::Position;

/// 직업. PHASE 0 은 기본 직업 1종만 쓴다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Adventurer,
}

impl Job {
    /// 레벨에 해당하는 능력치 (기본값 + 레벨당 증가량).
    pub fn stats_at(self, level: u32) -> Stats {
        match self {
            Job::Adventurer => {
                ADVENTURER_BASE_STATS.grown(ADVENTURER_GROWTH_PER_LEVEL, level.saturating_sub(1))
            }
        }
    }
}

/// 스킬 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillKind {
    /// 전투 중 MP 를 써서 쓰는 스킬.
    Active { mp_cost: u32 },
    /// 항상 적용되는 스킬.
    Passive,
}

/// 스킬 정의. 지정한 레벨에 도달하면 해금된다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub id: SkillId,
    pub name: String,
    pub kind: SkillKind,
    pub unlock_level: u32,
}

/// 경험치를 얻은 결과.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpGain {
    pub levels_gained: u32,
    pub unlocked_skills: Vec<SkillId>,
}

/// 플레이어 캐릭터.
///
/// `level`·`exp`·`stats` 는 서로 맞물려 있으므로 `gain_exp`/`lose_exp` 로만 바꾼다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: EntityId,
    pub name: String,
    pub job: Job,
    pub level: u32,
    /// 누적 경험치.
    pub exp: u64,
    pub hp: u32,
    pub mp: u32,
    pub stats: Stats,
    pub gold: u32,
    pub food: u32,
    /// 조련(테이밍) 스킬 수치. 포획 성공률 식의 `조련 스킬` 항이다.
    pub taming: u32,
    pub position: Position,
    pub skills: Vec<SkillId>,
    pub inventory: Inventory,
}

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

/// 레벨 `level` 의 시작 경험치.
pub fn exp_for_level(level: u32) -> u64 {
    let steps = u64::from(level.saturating_sub(1));
    EXP_STEP * steps * steps
}

/// 누적 경험치가 가리키는 레벨 (`MAX_LEVEL` 상한).
pub fn level_for_exp(exp: u64) -> u32 {
    let mut level = 1;
    while level < MAX_LEVEL && exp >= exp_for_level(level + 1) {
        level += 1;
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::LocationId;

    fn hero(level: u32) -> Character {
        Character {
            id: EntityId(1),
            name: "hero".to_string(),
            job: Job::Adventurer,
            level,
            exp: exp_for_level(level),
            hp: 10,
            mp: 5,
            stats: Job::Adventurer.stats_at(level),
            gold: 0,
            food: 0,
            taming: 0,
            position: Position::AtNode {
                location: LocationId::new("gate"),
            },
            skills: Vec::new(),
            inventory: Inventory::default(),
        }
    }

    fn catalog() -> Vec<Skill> {
        vec![
            Skill {
                id: SkillId::new("fireball"),
                name: "화염구".to_string(),
                kind: SkillKind::Active { mp_cost: 12 },
                unlock_level: 3,
            },
            Skill {
                id: SkillId::new("later"),
                name: "후반 스킬".to_string(),
                kind: SkillKind::Passive,
                unlock_level: 8,
            },
        ]
    }

    #[test]
    fn level_follows_exp_thresholds_and_caps() {
        assert_eq!(level_for_exp(0), 1);
        assert_eq!(level_for_exp(exp_for_level(2) - 1), 1);
        assert_eq!(level_for_exp(exp_for_level(2)), 2);
        assert_eq!(level_for_exp(u64::MAX), MAX_LEVEL);
    }

    #[test]
    fn gaining_exp_levels_up_grows_stats_and_unlocks_skills() {
        let mut character = hero(2);
        let before = character.stats;
        let gain = character.gain_exp(exp_for_level(3) - character.exp, &catalog());
        assert_eq!(character.level, 3);
        assert_eq!(gain.levels_gained, 1);
        assert_eq!(gain.unlocked_skills, [SkillId::new("fireball")]);
        assert_eq!(
            character.stats.max_hp,
            before.max_hp + ADVENTURER_GROWTH_PER_LEVEL.max_hp
        );
        assert_eq!((character.hp, character.mp), (10, 5), "현재 HP/MP 는 유지");
    }

    #[test]
    fn gaining_exp_can_skip_several_levels_and_unlock_once() {
        let mut character = hero(1);
        let gain = character.gain_exp(exp_for_level(9), &catalog());
        assert_eq!((character.level, gain.levels_gained), (9, 8));
        assert_eq!(character.skills.len(), 2);
        let again = character.gain_exp(1, &catalog());
        assert_eq!(again, ExpGain::default());
    }

    #[test]
    fn losing_exp_never_drops_below_current_level_start() {
        let mut character = hero(4);
        character.exp = exp_for_level(4) + 30;
        character.lose_exp(1_000);
        assert_eq!(character.exp, exp_for_level(4));
        assert_eq!(character.level, 4);
    }

    #[test]
    fn losing_exp_above_the_floor_subtracts_exactly() {
        let mut character = hero(4);
        character.exp = exp_for_level(4) + 30;
        character.lose_exp(10);
        assert_eq!(character.exp, exp_for_level(4) + 20);
    }
}
