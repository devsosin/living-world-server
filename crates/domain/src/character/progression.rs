//! 경험치 획득·상실과 스킬 이전.

use super::constants::POINTS_PER_LEVEL;
use super::dungeon_run::BossKills;
use super::learn::LearnCounter;
use super::level::{exp_for_level, level_for_exp};
use super::mastery::{MASTERY_THRESHOLDS, MAX_MASTERY, SkillProgress};
use super::types::{Character, ExpGain};
use crate::ids::{DungeonId, SkillId};
use crate::stats::StatId;

/// 스탯 배분 거절 사유.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocateError {
    /// 배분할 미배분 포인트가 모자라거나 수량이 0 이다 (`NO_UNSPENT_POINTS`).
    NoUnspentPoints,
}

/// 옛 `taming` 수치를 숙련 단계로 옮길 때의 조련 스킬 ID.
const TAMING_SKILL: &str = "taming";

impl Character {
    /// 경험치를 얻고 레벨업을 반영한다. 레벨업 시 최대치만 늘고 현재 HP/MP 는 그대로다.
    /// 스킬은 레벨로 풀리지 않는다(발견형, D-035).
    pub fn gain_exp(&mut self, amount: u64) -> ExpGain {
        self.exp = self.exp.saturating_add(amount);
        let new_level = level_for_exp(self.exp);
        if new_level <= self.level {
            return ExpGain::default();
        }
        let levels_gained = new_level - self.level;
        self.level = new_level;
        self.stats = self.base_stats(new_level);
        let points_gained = levels_gained.saturating_mul(POINTS_PER_LEVEL);
        self.unspent_points = self.unspent_points.saturating_add(points_gained);
        ExpGain {
            levels_gained,
            points_gained,
        }
    }

    /// 미배분 포인트 `amount` 개를 한 스탯에 확정한다 (되돌릴 수 없다). 능력치 캐시를 다시 채우고
    /// 현재 HP·MP 는 그대로 둔다 (최대치만 는다).
    ///
    /// # Errors
    /// `amount` 가 0 이거나 미배분 포인트보다 크면 `NoUnspentPoints`.
    pub fn allocate_stat(&mut self, stat: StatId, amount: u32) -> Result<(), AllocateError> {
        if amount == 0 || amount > self.unspent_points {
            return Err(AllocateError::NoUnspentPoints);
        }
        self.unspent_points -= amount;
        self.allocated = self.allocated.with_added(stat, amount);
        self.stats = self.base_stats(self.level);
        Ok(())
    }

    /// 경험치를 잃는다. 현재 레벨의 시작 경험치 밑으로는 내려가지 않는다 (레벨 하락 없음, DOC-4).
    pub fn lose_exp(&mut self, amount: u64) {
        self.exp = self
            .exp
            .saturating_sub(amount)
            .max(exp_for_level(self.level));
    }

    /// 그 NPC 이벤트를 이미 완료했는가.
    pub fn has_completed_event(&self, event: &str) -> bool {
        self.completed_events.iter().any(|done| done == event)
    }

    /// NPC 이벤트를 완료로 기록한다. 이미 완료했으면 `false`(바뀐 것 없음).
    pub fn complete_event(&mut self, event: &str) -> bool {
        if self.has_completed_event(event) {
            return false;
        }
        self.completed_events.push(event.to_owned());
        true
    }

    /// 이 스킬을 이미 발견했는가.
    pub fn has_skill(&self, skill: &SkillId) -> bool {
        self.skill_progress.iter().any(|p| &p.skill == skill)
    }

    /// 발견한 스킬의 숙련 단계.
    pub fn mastery_of(&self, skill: &SkillId) -> Option<u32> {
        self.skill_progress
            .iter()
            .find(|p| &p.skill == skill)
            .map(SkillProgress::mastery)
    }

    /// 그 던전 보스를 쓰러뜨린 횟수.
    pub fn boss_kills_of(&self, dungeon: &DungeonId) -> u32 {
        self.boss_kills
            .iter()
            .find(|entry| &entry.dungeon == dungeon)
            .map_or(0, |entry| entry.count)
    }

    /// 그 던전 보스 처치를 한 번 더 센다.
    pub fn record_boss_kill(&mut self, dungeon: &DungeonId) {
        match self
            .boss_kills
            .iter_mut()
            .find(|entry| &entry.dungeon == dungeon)
        {
            Some(entry) => entry.count = entry.count.saturating_add(1),
            None => self.boss_kills.push(BossKills {
                dungeon: dungeon.clone(),
                count: 1,
            }),
        }
    }

    /// 익힘 조건 카운터를 `by` 만큼 올리고 새 값을 돌려준다.
    pub fn bump_learn_counter(&mut self, skill: &SkillId, index: u32, by: u32) -> u32 {
        if let Some(counter) = self
            .learn_counters
            .iter_mut()
            .find(|c| &c.skill == skill && c.index == index)
        {
            counter.count = counter.count.saturating_add(by);
            return counter.count;
        }
        self.learn_counters.push(LearnCounter {
            skill: skill.clone(),
            index,
            count: by,
        });
        by
    }

    /// 스킬을 발견한 상태로 만든다(숙련 1). 이미 있으면 `false`.
    pub fn discover_skill(&mut self, skill: SkillId) -> bool {
        self.discover_with_counter(skill, 0)
    }

    fn discover_with_counter(&mut self, skill: SkillId, counter: u32) -> bool {
        if self.has_skill(&skill) {
            return false;
        }
        if !self.skills.contains(&skill) {
            self.skills.push(skill.clone());
        }
        self.skill_progress.push(SkillProgress { skill, counter });
        true
    }

    /// 옛 저장본 이전: `skills` 의 ID 를 발견된 숙련 1 로 옮기고, 옛 `taming` 수치(1 이상)는
    /// 조련 스킬 숙련으로 옮긴다(최대 5단계, 해당 단계의 최소 횟수). 이미 이전했으면 아무 일도 없다.
    pub fn migrate_skills(&mut self) {
        for skill in self.skills.clone() {
            if !self.has_skill(&skill) {
                let counter = self.legacy_taming_counter(&skill);
                self.discover_with_counter(skill, counter);
            }
        }
    }

    fn legacy_taming_counter(&self, skill: &SkillId) -> u32 {
        if skill.0 != TAMING_SKILL {
            return 0;
        }
        let level = self.taming.clamp(1, MAX_MASTERY);
        match level {
            1 => 0,
            n => MASTERY_THRESHOLDS[(n - 2) as usize],
        }
    }
}
