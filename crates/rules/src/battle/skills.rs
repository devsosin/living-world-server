//! 전투 능력(스킬·테이밍) 표와 재사용 대기. 수치는 `constants.rs` 의 가설 값이다.
//! 숙련 단계(1~5)는 위력·사거리를 키운다 (design/21 "숙련으로 배율·사거리 증가").

use living_world_domain::attributes::Attributes;

use super::attack::strike_at;
use super::config::BattleConfig;
use super::constants::{
    AIMED_SHOT_COOLDOWN_TICKS, AIMED_SHOT_MP_COST, AIMED_SHOT_POWER_PERCENT, AIMED_SHOT_RANGE,
    CHARGE_COOLDOWN_TICKS, CHARGE_POWER_PERCENT, CHARGE_TRIGGER_RANGE, FIREBALL_COOLDOWN_TICKS,
    FIREBALL_MP_COST, FIREBALL_POWER_PERCENT, GUARD_COOLDOWN_TICKS, GUARD_DEFENSE_BONUS,
    LEGACY_RULE_VERSION, MASTERY_POWER_PERCENT, MASTERY_RANGE_BONUS, PACK_HUNT_COOLDOWN_TICKS,
    PACK_HUNT_POWER_PERCENT, POWER_STRIKE_COOLDOWN_TICKS, POWER_STRIKE_MP_COST,
    POWER_STRIKE_POWER_PERCENT, TAME_COOLDOWN_TICKS,
};

/// 재사용 대기가 있는 전투 능력. 일반 공격은 간격(`attack_interval_ticks`)으로 따로 센다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Ability {
    Fireball,
    Guard,
    /// 테이밍 시도. 스킬 버튼이 아니라 `Tame` 명령으로만 쓴다.
    Tame,
    /// 강타: 근접 사거리의 강한 일격 (검 계열에서 발견).
    PowerStrike,
    /// 조준 사격: 먼 거리의 일격 (활 계열에서 발견).
    AimedShot,
    /// 늑대의 고유 스킬 무리 사냥 (자동 발동, 플레이어 입력으로는 쓸 수 없다).
    PackHunt,
    /// 숲멧돼지의 고유 스킬 돌진 (자동 발동).
    Charge,
}

impl Ability {
    pub const ALL: [Ability; 7] = [
        Ability::Fireball,
        Ability::Guard,
        Ability::Tame,
        Ability::PowerStrike,
        Ability::AimedShot,
        Ability::PackHunt,
        Ability::Charge,
    ];

    /// 프레임과 입력에 쓰는 문자열 ID.
    pub fn id(self) -> &'static str {
        match self {
            Ability::Fireball => "fireball",
            Ability::Guard => "guard",
            Ability::Tame => "tame",
            Ability::PowerStrike => "power_strike",
            Ability::AimedShot => "aimed_shot",
            Ability::PackHunt => "pack_hunt",
            Ability::Charge => "charge",
        }
    }

    /// `UseSkill` 입력의 스킬 ID. 테이밍은 스킬이 아니므로 받지 않는다.
    pub fn parse_skill(id: &str) -> Option<Ability> {
        Ability::ALL
            .into_iter()
            .filter(|ability| *ability != Ability::Tame && !ability.is_unit_skill())
            .find(|a| a.id() == id)
    }

    /// 종별 고유 스킬 ID(`pack_hunt`·`charge`)로 능력을 찾는다.
    pub fn parse_unit_skill(id: &str) -> Option<Ability> {
        Ability::ALL
            .into_iter()
            .filter(|ability| ability.is_unit_skill())
            .find(|a| a.id() == id)
    }

    /// 포획 몬스터의 자동 발동 고유 스킬인가.
    pub fn is_unit_skill(self) -> bool {
        matches!(self, Ability::PackHunt | Ability::Charge)
    }

    /// 피해를 주는 스킬(대상이 적 한 명)인가.
    pub fn is_strike(self) -> bool {
        matches!(
            self,
            Ability::Fireball | Ability::PowerStrike | Ability::AimedShot
        )
    }

    /// 숙련 1 기준 비용·조건.
    pub fn spec(self, config: &BattleConfig) -> AbilitySpec {
        self.spec_at(config, 1)
    }

    /// 숙련 단계(`mastery`, 1~5)를 반영한 비용·조건. 단계가 오르면 사거리가 늘어난다.
    pub fn spec_at(self, config: &BattleConfig, mastery: u32) -> AbilitySpec {
        let steps = f64::from(mastery.clamp(1, 5) - 1);
        let range_bonus = steps * MASTERY_RANGE_BONUS;
        match self {
            Ability::Fireball => AbilitySpec {
                mp_cost: FIREBALL_MP_COST,
                cooldown_ticks: FIREBALL_COOLDOWN_TICKS,
                range: Some(config.fireball_range + range_bonus),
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
            Ability::PowerStrike => AbilitySpec {
                mp_cost: POWER_STRIKE_MP_COST,
                cooldown_ticks: POWER_STRIKE_COOLDOWN_TICKS,
                range: Some(config.melee_range),
            },
            Ability::AimedShot => AbilitySpec {
                mp_cost: AIMED_SHOT_MP_COST,
                cooldown_ticks: AIMED_SHOT_COOLDOWN_TICKS,
                range: Some(AIMED_SHOT_RANGE + range_bonus),
            },
            Ability::PackHunt => AbilitySpec {
                mp_cost: 0,
                cooldown_ticks: PACK_HUNT_COOLDOWN_TICKS,
                range: Some(config.melee_range),
            },
            Ability::Charge => AbilitySpec {
                mp_cost: 0,
                cooldown_ticks: CHARGE_COOLDOWN_TICKS,
                range: Some(CHARGE_TRIGGER_RANGE),
            },
        }
    }

    /// 위력(공격력 대비 %): 기본 + 숙련 단계마다 가산. 피해 스킬만 뜻이 있다.
    pub fn power_percent(self, mastery: u32) -> u64 {
        let base = match self {
            Ability::Fireball => FIREBALL_POWER_PERCENT,
            Ability::PowerStrike => POWER_STRIKE_POWER_PERCENT,
            Ability::AimedShot => AIMED_SHOT_POWER_PERCENT,
            Ability::PackHunt => PACK_HUNT_POWER_PERCENT,
            Ability::Charge => CHARGE_POWER_PERCENT,
            Ability::Guard | Ability::Tame => 0,
        };
        base + u64::from(mastery.clamp(1, 5) - 1) * MASTERY_POWER_PERCENT
    }

    /// 방패 방어의 방어 가산: 숙련 단계마다 1 늘어난다.
    pub fn guard_defense(mastery: u32) -> u32 {
        GUARD_DEFENSE_BONUS + (mastery.clamp(1, 5) - 1)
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

/// 피해 스킬 공통 식: `max(최소 피해, 공격 × 위력% − 방어)`. 반드시 맞고 난수를 쓰지 않는다.
pub fn strike_damage(attacker: &Attributes, defender: &Attributes, power_percent: u64) -> u32 {
    strike_damage_at(LEGACY_RULE_VERSION, attacker, defender, power_percent)
}

/// 규칙 버전의 피해 스킬 식. 17 부터는 위력 반영 공격값의 20% 하한이 있다.
pub fn strike_damage_at(
    rule_version: u32,
    attacker: &Attributes,
    defender: &Attributes,
    power_percent: u64,
) -> u32 {
    let power = u64::from(attacker.attack) * power_percent / 100;
    strike_at(rule_version, power, defender.defense)
}

/// 화염구 피해 (숙련 1).
pub fn fireball_damage(attacker: &Attributes, defender: &Attributes) -> u32 {
    strike_damage(attacker, defender, FIREBALL_POWER_PERCENT)
}
