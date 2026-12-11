//! 스킬 적용: 입력이 없을 때, 화염구·방패 방어·재사용 대기·프레임 cd·테이밍 접점.

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;
use crate::random::SeededRandom;

const PLAYER: EntityId = EntityId(1);
const FOE: EntityId = EntityId(2);

fn close_duel() -> BattleState {
    let mut p = duel(stats(200, 10, 0), stats(200, 10, 0));
    p[1].tame = Some(tameable());
    let mut state = start_battle(BattleSetup::new(BattleId(1), 9, p)).unwrap();
    state.units[0].position = Vec2::new(6.0, 8.0);
    state.units[1].position = Vec2::new(10.0, 8.0);
    state
}

fn fireball() -> (u32, BattleCommand) {
    let cast = BattleCommand::UseSkill {
        skill: Ability::Fireball,
        target: Some(FOE),
    };
    (1, cast)
}

#[test]
fn without_input_no_skill_is_used_and_battle_ends_within_the_cap() {
    let (state, ticks) = run(BattleSetup::new(
        BattleId(1),
        4,
        duel(stats(300, 6, 10), stats(300, 6, 10)),
    ));
    assert!(state.tick <= constants::MAX_TICKS);
    assert!(state.is_finished());
    let skill_used = ticks
        .iter()
        .flat_map(|t| &t.events)
        .any(|e| matches!(e, BattleEvent::SkillUsed { .. }));
    assert!(!skill_used);
    assert!(state.units.iter().all(|u| u.mp == u.stats.max_mp));
    assert!(
        ticks
            .iter()
            .all(|t| t.units.iter().all(|u| u.cooldowns.is_empty()))
    );
}

#[test]
fn fireball_costs_mp_deals_damage_and_starts_the_cooldown() {
    let mut state = close_duel();
    let (tick, cast) = fireball();
    let result = step(&mut state, &[(tick, cast)]).unwrap();
    let expected = fireball_damage(&state.units[0].stats, &state.units[1].stats);
    assert_eq!(expected, 15 - 2);
    assert_eq!(state.units[1].hp, 200 - expected);
    assert_eq!(state.units[0].mp, 30 - constants::FIREBALL_MP_COST);
    let used = BattleEvent::SkillUsed {
        unit: PLAYER,
        skill: Ability::Fireball,
        target: Some(FOE),
        damage: expected,
    };
    assert!(result.events.contains(&used));
    let cd = result.units[0].cooldowns.clone();
    assert_eq!(cd.len(), 1);
    assert_eq!(cd[0].ability, Ability::Fireball);
    assert_eq!(cd[0].ticks, constants::FIREBALL_COOLDOWN_TICKS - 1);
}

#[test]
fn fireball_is_ready_again_after_its_cooldown() {
    let mut state = close_duel();
    let (tick, cast) = fireball();
    step(&mut state, &[(tick, cast)]).unwrap();
    state.units[0].mp = state.units[0].stats.max_mp;
    let wait = constants::FIREBALL_COOLDOWN_TICKS - 2;
    for _ in 0..wait {
        step(&mut state, &[]).unwrap();
        assert!(validate_command(&state, PLAYER, &cast).is_err());
    }
    step(&mut state, &[]).unwrap();
    assert!(validate_command(&state, PLAYER, &cast).is_ok());
}

#[test]
fn a_skill_uses_the_action_slot_so_no_basic_attack_that_tick() {
    let mut state = close_duel();
    state.units[0].position = Vec2::new(9.0, 8.0);
    let (tick, cast) = fireball();
    let result = step(&mut state, &[(tick, cast)]).unwrap();
    let attacked = result
        .events
        .iter()
        .any(|e| matches!(e, BattleEvent::Attacked { attacker, .. } if *attacker == PLAYER));
    assert!(!attacked);
}

#[test]
fn guard_raises_defense_for_its_duration() {
    let mut state = close_duel();
    let guard = BattleCommand::UseSkill {
        skill: Ability::Guard,
        target: None,
    };
    step(&mut state, &[(1, guard)]).unwrap();
    assert_eq!(state.units[0].mp, 30);
    let guarded = state.units[0].effective_stats().defense;
    assert_eq!(
        guarded,
        state.units[0].stats.defense + constants::GUARD_DEFENSE_BONUS
    );
    for _ in 0..constants::GUARD_DURATION_TICKS {
        step(&mut state, &[]).unwrap();
    }
    assert_eq!(state.units[0].effective_stats(), state.units[0].stats);
    assert!(state.units[0].cooldowns.remaining(Ability::Guard) > 0);
}

#[test]
fn a_fireball_that_kills_reports_the_defeat() {
    let mut state = close_duel();
    state.units[1].hp = 5;
    let (tick, cast) = fireball();
    let result = step(&mut state, &[(tick, cast)]).unwrap();
    assert!(result.events.contains(&BattleEvent::Defeated { unit: FOE }));
    assert!(matches!(result.outcome, Some(BattleOutcome::Victory(_))));
}

#[test]
fn a_failed_tame_pays_the_cooldown_and_the_battle_goes_on() {
    let mut state = close_duel();
    state.rng = SeededRandom::new(seed_for(0.3, false));
    state.units[1].position = Vec2::new(7.5, 8.0);
    let tame = BattleCommand::Tame { target: FOE };
    let result = step(&mut state, &[(1, tame)]).unwrap();
    let attempted = BattleEvent::TameAttempted {
        unit: PLAYER,
        target: FOE,
        success: false,
    };
    assert!(result.events.contains(&attempted));
    assert_eq!(state.units[0].mp, 30);
    assert_eq!(
        state.units[1].hp, 200,
        "the action slot is spent, no basic attack"
    );
    assert!(
        result.units[0]
            .cooldowns
            .iter()
            .any(|c| c.ability == Ability::Tame)
    );
    assert!(result.outcome.is_none() && state.tamed().is_empty());
    let again = step(&mut state, &[(2, tame)]).unwrap();
    assert_eq!(again.rejected, vec![(tame, CommandError::OnCooldown)]);
}
