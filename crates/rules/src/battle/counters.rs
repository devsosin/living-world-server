//! 전투 한 판 동안 쌓는 사용·적중 기록: 스킬 발견·숙련·무기 숙련이 전투 끝에 읽는다.

use super::skills::Ability;

/// 유닛 하나의 전투 중 기록.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BattleCounters {
    /// 일반 공격이 적중한 횟수.
    pub attack_hits: u32,
    /// 피해 스킬이 적중한 횟수.
    pub skill_hits: u32,
    /// 받은 공격 횟수 (적중당 1).
    pub hits_taken: u32,
    /// 받은 일반 공격이 빗나간 횟수 (수련의 민첩이 읽는다).
    pub evades: u32,
    /// 스킬을 쓴 횟수 (`Ability::ALL` 순서, 효과가 있었던 사용만).
    pub uses: [u32; Ability::ALL.len()],
    /// 테이밍을 시도한 횟수.
    pub tame_attempts: u32,
}

impl BattleCounters {
    /// 그 능력을 쓴 횟수.
    pub fn used(&self, ability: Ability) -> u32 {
        self.uses[ability as usize]
    }

    pub(super) fn record_use(&mut self, ability: Ability) {
        self.uses[ability as usize] += 1;
    }
}
