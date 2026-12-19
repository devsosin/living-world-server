//! 명령 검증과 직접 이동.

use living_world_domain::EntityId;

use super::fixtures::*;
use crate::battle::*;

const PLAYER: EntityId = EntityId(1);
const FOE: EntityId = EntityId(2);
const SQUAD: EntityId = EntityId(3);

/// 플레이어(1), 적(2, 포획 가능), 부대 유닛(3). 적은 멀리 있어 자동 공격이 닿지 않는다.
fn battle() -> BattleState {
    let strong = stats(500, 10, 20);
    let mut p = duel(strong, strong);
    p[1].tame = Some(tameable());
    p.push(participant(3, Side::Allied, false, strong));
    start_battle(BattleSetup::new(BattleId(1), 7, p)).unwrap()
}

/// 적(2)을 플레이어와 같은 높이에서 `distance` 만큼 오른쪽에 놓는다.
fn place_foe(state: &mut BattleState, distance: f64) {
    let player = state.units[0].position;
    state.units[1].position = Vec2::new(player.x + distance, player.y);
}

fn fireball(target: Option<EntityId>) -> BattleCommand {
    BattleCommand::UseSkill {
        skill: Ability::Fireball,
        target,
    }
}

fn check(state: &BattleState, command: BattleCommand) -> Result<Accepted, CommandError> {
    validate_command(state, PLAYER, &command)
}

#[test]
fn only_the_player_character_can_be_commanded() {
    let state = battle();
    for actor in [FOE, SQUAD, EntityId(99)] {
        let result = validate_command(&state, actor, &BattleCommand::ResumeAuto);
        assert_eq!(result, Err(CommandError::NotPlayerUnit));
    }
    assert_eq!(check(&state, BattleCommand::ResumeAuto), Ok(Accepted::Auto));
}

#[test]
fn commands_are_rejected_after_the_battle_ends() {
    let weak = stats(5, 1, 0);
    let setup = BattleSetup::new(BattleId(1), 1, duel(stats(200, 100, 100), weak));
    let (state, _) = run(setup);
    assert_eq!(
        check(&state, BattleCommand::ResumeAuto),
        Err(CommandError::BattleEnded)
    );
}

#[test]
fn skill_targets_must_be_living_enemies() {
    let mut state = battle();
    place_foe(&mut state, 3.0);
    assert!(check(&state, fireball(Some(FOE))).is_ok());
    for bad in [None, Some(SQUAD), Some(PLAYER), Some(EntityId(99))] {
        assert_eq!(
            check(&state, fireball(bad)),
            Err(CommandError::InvalidTarget)
        );
    }
    state.units[1].hp = 0;
    assert_eq!(
        check(&state, fireball(Some(FOE))),
        Err(CommandError::InvalidTarget)
    );
    let guard_on_foe = BattleCommand::UseSkill {
        skill: Ability::Guard,
        target: Some(FOE),
    };
    assert_eq!(
        check(&state, guard_on_foe),
        Err(CommandError::InvalidTarget)
    );
    let tame_as_skill = BattleCommand::UseSkill {
        skill: Ability::Tame,
        target: Some(FOE),
    };
    assert_eq!(
        check(&state, tame_as_skill),
        Err(CommandError::InvalidSkill)
    );
}

#[test]
fn fireball_needs_range_mp_and_no_cooldown() {
    let mut state = battle();
    assert_eq!(
        check(&state, fireball(Some(FOE))),
        Err(CommandError::OutOfRange)
    );
    place_foe(&mut state, 5.0);
    assert!(check(&state, fireball(Some(FOE))).is_ok());
    state.units[0].mp = constants::FIREBALL_MP_COST - 1;
    assert_eq!(
        check(&state, fireball(Some(FOE))),
        Err(CommandError::NotEnoughMp)
    );
    state.units[0].cooldowns.start(Ability::Fireball, 3);
    assert_eq!(
        check(&state, fireball(Some(FOE))),
        Err(CommandError::OnCooldown)
    );
}

#[test]
fn taming_needs_a_tameable_foe_within_range_and_no_cooldown() {
    let mut state = battle();
    let tame = BattleCommand::Tame { target: FOE };
    assert_eq!(check(&state, tame), Err(CommandError::OutOfRange));
    place_foe(&mut state, 1.5);
    assert_eq!(check(&state, tame), Ok(Accepted::Tame { target: FOE }));
    state.units[0].cooldowns.start(Ability::Tame, 1);
    assert_eq!(check(&state, tame), Err(CommandError::OnCooldown));
    state.units[0].cooldowns = Cooldowns::default();
    state.units[1].tame = None;
    assert_eq!(check(&state, tame), Err(CommandError::NotTameable));
    let on_squad = BattleCommand::Tame { target: SQUAD };
    assert_eq!(check(&state, on_squad), Err(CommandError::InvalidTarget));
}

#[test]
fn move_targets_outside_the_map_are_clamped() {
    let state = battle();
    let outside = BattleCommand::MoveUnit {
        to: Vec2::new(-5.0, 99.0),
    };
    let expected = Vec2::new(0.0, state.config.map_height);
    assert_eq!(check(&state, outside), Ok(Accepted::Move(expected)));
    let nan = BattleCommand::MoveUnit {
        to: Vec2::new(f64::NAN, 1.0),
    };
    assert_eq!(check(&state, nan), Err(CommandError::InvalidTarget));
}

#[test]
fn rejected_commands_are_reported_not_logged() {
    let mut state = battle();
    let bad = fireball(Some(FOE));
    let log = [(1, bad), (1, BattleCommand::ResumeAuto)];
    let result = step(&mut state, &log).unwrap();
    assert_eq!(result.rejected, vec![(bad, CommandError::OutOfRange)]);
    assert_eq!(
        state.command_log(),
        &[LoggedCommand::solo(1, BattleCommand::ResumeAuto)]
    );
}

#[test]
fn move_input_replaces_auto_movement_until_arrival() {
    let mut state = battle();
    let start = state.units[0].position;
    let to = Vec2::new(start.x, start.y + 3.0);
    step(&mut state, &[(1, BattleCommand::MoveUnit { to })]).unwrap();
    let step_len = state.config.step_distance();
    // 자동이라면 적(오른쪽)으로 가지만, 입력은 위쪽 목표로 간다.
    assert_eq!(state.units[0].position.x, start.x);
    assert!((state.units[0].position.y - start.y - step_len).abs() < 1e-9);
    for _ in 0..4 {
        step(&mut state, &[]).unwrap();
    }
    assert!(state.units[0].position.distance(to) < 1e-9);
    assert_eq!(state.units[0].move_target, None);
    // 도착 뒤에는 자동으로 돌아와 적에게 다가간다.
    step(&mut state, &[]).unwrap();
    assert!(state.units[0].position.x > start.x);
}

#[test]
fn resume_auto_cancels_a_move_input() {
    let mut state = battle();
    let far = Vec2::new(3.0, 0.5);
    step(&mut state, &[(1, BattleCommand::MoveUnit { to: far })]).unwrap();
    assert!(state.units[0].move_target.is_some());
    step(&mut state, &[(2, BattleCommand::ResumeAuto)]).unwrap();
    assert_eq!(state.units[0].move_target, None);
}

#[test]
fn moving_to_the_edge_flees() {
    let mut state = battle();
    let edge = Vec2::new(0.0, 8.0);
    let log = [(1, BattleCommand::MoveUnit { to: edge })];
    while !state.is_finished() {
        step(&mut state, &log).unwrap();
    }
    assert_eq!(state.outcome, Some(BattleOutcome::Fled));
}

#[test]
fn player_still_attacks_while_a_move_input_is_active() {
    let mut state = battle();
    place_foe(&mut state, 1.0);
    let to = Vec2::new(3.0, 0.5);
    let result = step(&mut state, &[(1, BattleCommand::MoveUnit { to })]).unwrap();
    let attacked = result
        .events
        .iter()
        .any(|e| matches!(e, BattleEvent::Attacked { attacker, .. } if *attacker == PLAYER));
    assert!(attacked);
}

#[test]
fn same_seed_and_command_log_replay_identically() {
    let log = [
        (
            3,
            BattleCommand::MoveUnit {
                to: Vec2::new(10.0, 4.0),
            },
        ),
        (
            20,
            BattleCommand::UseSkill {
                skill: Ability::Guard,
                target: None,
            },
        ),
        (30, BattleCommand::ResumeAuto),
        (40, fireball(Some(FOE))),
    ];
    let mk = |seed| {
        let strong = stats(300, 8, 20);
        BattleSetup::new(BattleId(1), seed, duel(strong, strong))
    };
    let (a, ticks_a) = replay(mk(5), &log).unwrap();
    let (b, ticks_b) = replay(mk(5), &log).unwrap();
    assert_eq!(ticks_a, ticks_b);
    assert_eq!(a.command_log(), b.command_log());
    assert_eq!(a.units, b.units);
    // 재생은 기록된 로그만으로도 같다.
    let (c, ticks_c) = replay_logged(mk(5), a.command_log()).unwrap();
    assert_eq!(ticks_a, ticks_c);
    assert_eq!(a.units, c.units);
}

#[test]
fn taming_range_boundary_is_two_units() {
    let mut state = battle();
    let tame = BattleCommand::Tame { target: FOE };
    place_foe(&mut state, constants::TAMING_RANGE);
    assert_eq!(check(&state, tame), Ok(Accepted::Tame { target: FOE }));
    place_foe(&mut state, constants::TAMING_RANGE + 0.01);
    assert_eq!(check(&state, tame), Err(CommandError::OutOfRange));
}
