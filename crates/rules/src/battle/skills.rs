//! 전투 능력(스킬·테이밍) 표와 재사용 대기. 수치는 `constants.rs` 의 가설 값이다.

use living_world_domain::stats::Stats;

use super::config::BattleConfig;
use super::constants::{
    FIREBALL_COOLDOWN_TICKS, FIREBALL_MP_COST, FIREBALL_POWER_PERCENT, GUARD_COOLDOWN_TICKS,
    MIN_DAMAGE, TAME_COOLDOWN_TICKS,
};

/// 재사용 대기가 있는 전투 능력. 일반 공격은 간격(`attack_interval_ticks`)으로 따로 센다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ability {
    Fireball,
    Guard,
    /// 테이밍 시도. 스킬 버튼이 아니라 `Tame` 명령으로만 쓴다.
    Tame,
}

impl Ability {
    pub const ALL: [Ability; 3] = [Ability::Fireball, Ability::Guard, Ability::Tame];

    /// 프레임과 입력에 쓰는 문자열 ID.
    pub fn id(self) -> &'static str {
        match self {
            Ability::Fireball => "fireball",
            Ability::Guard => "guard",
            Ability::Tame => "tame",
        }
    }

    /// `UseSkill` 입력의 스킬 ID. 테이밍은 스킬이 아니므로 받지 않는다.
    pub fn parse_skill(id: &str) -> Option<Ability> {
        [Ability::Fireball, Ability::Guard]
            .into_iter()
            .find(|a| a.id() == id)
    }

    pub fn spec(self, config: &BattleConfig) -> AbilitySpec {
        match self {
            Ability::Fireball => AbilitySpec {
                mp_cost: FIREBALL_MP_COST,
                cooldown_ticks: FIREBALL_COOLDOWN_TICKS,
                range: Some(config.fireball_range),
            },
            Ability::Guard => AbilitySpec {
                mp_cost: 0,
                cooldown_ticks: GUARD_COOLDOWN_TICKS,
                range: None,
            },
            Ability::Tame => AbilitySpec {
                mp_cost: 0,
                cooldown_ticks: TAME_COOLDOWN_TICKS,
                range: Some(config.taming_range),
            },
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// 능력 한 개의 비용과 조건.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AbilitySpec {
    pub mp_cost: u32,
    pub cooldown_ticks: u32,
    /// 대상까지 거리 상한. 자기에게 쓰는 능력은 `None`.
    pub range: Option<f64>,
}

/// 남은 재사용 대기 한 건 (프레임 `cd` 용).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbilityCooldown {
    pub ability: Ability,
    pub ticks: u32,
}

/// 유닛 하나의 능력별 남은 재사용 대기(틱).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cooldowns([u32; Ability::ALL.len()]);

impl Cooldowns {
    pub fn remaining(&self, ability: Ability) -> u32 {
        self.0[ability.index()]
    }

    pub fn start(&mut self, ability: Ability, ticks: u32) {
        self.0[ability.index()] = ticks;
    }

    pub(super) fn tick_down(&mut self) {
        self.0 = self.0.map(|t| t.saturating_sub(1));
    }

    /// 대기 중인 것만, `Ability::ALL` 순서로.
    pub fn active(&self) -> Vec<AbilityCooldown> {
        Ability::ALL
            .into_iter()
            .map(|ability| AbilityCooldown {
                ability,
                ticks: self.remaining(ability),
            })
            .filter(|c| c.ticks > 0)
            .collect()
    }
}

/// 화염구 피해: `max(최소 피해, 공격 × 위력% − 방어)`. 반드시 맞고 난수를 쓰지 않는다.
pub fn fireball_damage(attacker: &Stats, defender: &Stats) -> u32 {
    let power = u64::from(attacker.attack) * FIREBALL_POWER_PERCENT / 100;
    let raw = power.saturating_sub(u64::from(defender.defense));
    u32::try_from(raw).unwrap_or(u32::MAX).max(MIN_DAMAGE)
}
