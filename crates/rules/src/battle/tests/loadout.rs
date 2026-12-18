//! 발견한 스킬만 쓴다: 로드아웃, 숙련 보정, 스탯 요건, 전투 기록.

use living_world_domain::EntityId;
use living_world_domain::character::StatKind;
use living_world_domain::item::WeaponType;

use super::fixtures::*;
use crate::actions::{ActionOption, CombatAction, CombatOption, battle_options};
use crate::battle::*;
use crate::skill::RequirementUnmet;

const PLAYER: EntityId = EntityId(1);
const FOE: EntityId = EntityId(2);

fn grant(ability: Ability, mastery: u32) -> AbilityGrant {
    AbilityGrant {
        ability,
        mastery,
        unmet: None,
        attack: None,
        range_quarters: 0,
        requires_weapon: None,
    }
}

fn state_with(grants: Vec<AbilityGrant>) -> BattleState {
    let mut setup = BattleSetup::new(BattleId(1), 3, duel(stats(300, 10, 0), stats(300, 10, 0)));
    setup.loadout = Some(SkillLoadout { grants });
    let mut state = start_battle(setup).unwrap();
    state.units[0].position = Vec2::new(6.0, 8.0);
    state.units[1].position = Vec2::new(7.0, 8.0);
    state
}

fn cast(skill: Ability) -> BattleCommand {
    BattleCommand::UseSkill {
        skill,
        target: Some(FOE),
    }
}

#[test]
fn an_undiscovered_skill_is_rejected_like_an_unknown_one() {
    let state = state_with(vec![grant(Ability::Guard, 1)]);
    for skill in [Ability::Fireball, Ability::PowerStrike, Ability::AimedShot] {
        assert_eq!(
            validate_command(&state, PLAYER, &cast(skill)),
            Err(CommandError::InvalidSkill)
        );
    }
}

#[test]
fn a_discovered_skill_with_unmet_requirements_names_the_needed_stat() {
    let mut unmet = grant(Ability::PowerStrike, 1);
    unmet.unmet = Some(RequirementUnmet {
        stat: StatKind::Attack,
        required: 10,
        actual: 8,
    });
    let state = state_with(vec![unmet]);
    assert_eq!(
        validate_command(&state, PLAYER, &cast(Ability::PowerStrike)),
        Err(CommandError::RequirementNotMet {
            stat: StatKind::Attack,
            required: 10
        })
    );
    let message = CommandError::RequirementNotMet {
        stat: StatKind::Attack,
        required: 10,
    }
    .to_string();
    assert_eq!(message, "공격 10 이상이 필요하다");
}

#[test]
fn candidates_only_list_discovered_skills() {
    let state = state_with(vec![grant(Ability::AimedShot, 1)]);
    let options = battle_options(&state);
    let skills: Vec<&'static str> = options
        .iter()
        .filter_map(|option| match option {
            ActionOption::Combat(CombatOption {
                action: CombatAction::UseSkill { skill, .. },
                ..
            }) => Some(skill.id()),
            _ => None,
        })
        .collect();
    assert_eq!(skills, vec!["aimed_shot"]);
}

#[test]
fn higher_mastery_hits_harder_and_reaches_farther() {
    let damage_at = |mastery: u32| {
        let mut state = state_with(vec![grant(Ability::PowerStrike, mastery)]);
        step(&mut state, &[(1, cast(Ability::PowerStrike))]).unwrap();
        300 - state.units[1].hp
    };
    assert!(damage_at(5) > damage_at(1));
    let cfg = BattleConfig::default();
    assert!(Ability::AimedShot.spec_at(&cfg, 5).range > Ability::AimedShot.spec_at(&cfg, 1).range);
    assert_eq!(Ability::PowerStrike.power_percent(1), 160);
}

#[test]
fn strikes_and_hits_are_counted_for_discovery_and_proficiency() {
    let mut state = state_with(vec![grant(Ability::PowerStrike, 1)]);
    step(&mut state, &[(1, cast(Ability::PowerStrike))]).unwrap();
    let counters = state.units[0].counters;
    assert_eq!(
        (counters.skill_hits, counters.used(Ability::PowerStrike)),
        (1, 1)
    );
    assert_eq!(state.units[1].counters.hits_taken, 1);
    assert!(state.units[1].lowest_hp < 300);
}

#[test]
fn guard_defense_grows_with_mastery() {
    assert!(Ability::guard_defense(5) > Ability::guard_defense(1));
    let mut state = state_with(vec![grant(Ability::Guard, 5)]);
    let guard = BattleCommand::UseSkill {
        skill: Ability::Guard,
        target: None,
    };
    step(&mut state, &[(1, guard)]).unwrap();
    assert_eq!(
        state.units[0].effective_stats().defense,
        2 + Ability::guard_defense(5)
    );
}

#[test]
fn taming_is_always_allowed_and_counted() {
    let mut p = duel(stats(300, 10, 0), stats(300, 10, 0));
    p[1].tame = Some(tameable());
    let mut setup = BattleSetup::new(BattleId(1), 3, p);
    setup.loadout = Some(SkillLoadout::default());
    let mut state = start_battle(setup).unwrap();
    state.units[0].position = Vec2::new(6.0, 8.0);
    state.units[1].position = Vec2::new(7.0, 8.0);
    step(&mut state, &[(1, BattleCommand::Tame { target: FOE })]).unwrap();
    assert_eq!(state.units[0].counters.tame_attempts, 1);
}

#[test]
fn the_same_setup_and_commands_replay_identically_with_a_loadout() {
    let mut setup = BattleSetup::new(BattleId(1), 8, duel(stats(120, 12, 5), stats(120, 9, 5)));
    setup.loadout = Some(SkillLoadout {
        grants: vec![grant(Ability::PowerStrike, 3)],
    });
    let log = [(2, cast(Ability::PowerStrike))];
    let a = replay(setup.clone(), &log).unwrap();
    let b = replay(setup, &log).unwrap();
    assert_eq!(a.0.units, b.0.units);
}

/// 위력 고정(숙련 1)의 강타를 `attack` 입력과 규칙 버전별로 쏜 피해.
fn power_strike_damage(version: u32, attack: Option<u32>) -> u32 {
    let mut family = grant(Ability::PowerStrike, 1);
    family.attack = attack;
    let mut setup = BattleSetup::new(BattleId(1), 3, duel(stats(300, 10, 0), stats(300, 10, 0)));
    setup.config.rule_version = version;
    setup.loadout = Some(SkillLoadout {
        grants: vec![family],
    });
    let mut state = start_battle(setup).unwrap();
    state.units[0].position = Vec2::new(6.0, 8.0);
    state.units[1].position = Vec2::new(7.0, 8.0);
    step(&mut state, &[(1, cast(Ability::PowerStrike))]).unwrap();
    300 - state.units[1].hp
}

#[test]
fn a_skill_uses_its_family_attack_from_version_28() {
    let own = power_strike_damage(28, None);
    let family = power_strike_damage(28, Some(40));
    assert!(
        family > own,
        "계열 공격값 40 이 유닛 공격 10 보다 세다: {family} > {own}"
    );
    // 위력 160%: 40 × 1.6 − 방어 2 = 62.
    assert_eq!(family, 62);
}

#[test]
fn family_attack_is_ignored_before_version_28() {
    let own = power_strike_damage(27, None);
    assert_eq!(power_strike_damage(27, Some(40)), own);
    assert_eq!(power_strike_damage(28, None), own);
}

#[test]
fn a_loadout_recorded_before_28_still_reads_without_the_attack_field() {
    let json = r#"{"grants":[{"ability":"PowerStrike","mastery":2,"unmet":null}]}"#;
    let loadout: SkillLoadout = serde_json::from_str(json).unwrap();
    assert_eq!(loadout.grants[0].attack, None);
    assert_eq!(loadout.grants[0].requires_weapon, None);
}

#[test]
fn a_weapon_technique_without_its_weapon_is_refused_but_other_grants_are_not() {
    let mut strike = grant(Ability::PowerStrike, 1);
    strike.requires_weapon = Some(WeaponType::Sword);
    let state = state_with(vec![strike, grant(Ability::Fireball, 1)]);
    assert_eq!(
        state.units[0].mastery_of(Ability::PowerStrike),
        Err(CommandError::WeaponRequired {
            weapon: WeaponType::Sword
        })
    );
    assert_eq!(state.units[0].mastery_of(Ability::Fireball), Ok(1));
    // 후보로는 계속 보인다 (회색 처리용).
    assert!(state.units[0].knows(Ability::PowerStrike));
}

/// 조준 사격을 기본 사거리보다 0.5 먼 적에게 건다 (활 단련 사거리 보정 `quarters`, 규칙 버전별).
fn aimed_shot_at_half_unit_beyond(version: u32, quarters: u32) -> Result<Accepted, CommandError> {
    let mut bow = grant(Ability::AimedShot, 1);
    bow.range_quarters = quarters;
    let mut setup = BattleSetup::new(BattleId(1), 3, duel(stats(300, 10, 0), stats(300, 10, 0)));
    setup.config.rule_version = version;
    setup.loadout = Some(SkillLoadout { grants: vec![bow] });
    let mut state = start_battle(setup).unwrap();
    let range = Ability::AimedShot.spec_at(&state.config, 1).range.unwrap();
    state.units[0].position = Vec2::new(2.0, 8.0);
    state.units[1].position = Vec2::new(2.0 + range + 0.5, 8.0);
    validate_command(&state, PLAYER, &cast(Ability::AimedShot))
}

#[test]
fn bow_training_extends_the_aimed_shot_range_from_version_28() {
    assert_eq!(
        aimed_shot_at_half_unit_beyond(28, 0),
        Err(CommandError::OutOfRange)
    );
    assert!(aimed_shot_at_half_unit_beyond(28, 2).is_ok(), "+0.5 칸");
    assert_eq!(
        aimed_shot_at_half_unit_beyond(28, 1),
        Err(CommandError::OutOfRange),
        "+0.25 칸은 모자란다"
    );
    assert_eq!(
        aimed_shot_at_half_unit_beyond(27, 2),
        Err(CommandError::OutOfRange),
        "27 이하 기록은 보정을 읽지 않는다"
    );
}
