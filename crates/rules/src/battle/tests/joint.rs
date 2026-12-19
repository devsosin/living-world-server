//! 공동 전투 (D-188): 플레이어 캐릭터가 여럿인 한 전투. 명령은 낸 캐릭터에게만 가고, 자동 조종·도주·종료 판정은 캐릭터마다다.
//! 플레이어가 하나인 전투는 옛 동작 그대로여야 한다 (그쪽 시험은 다른 파일이 지킨다).

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;

use super::fixtures::*;
use crate::actions::battle_options_for;
use crate::battle::*;

const A: EntityId = EntityId(1);
const B: EntityId = EntityId(2);
const A_WOLF: EntityId = EntityId(3);
const B_WOLF: EntityId = EntityId(4);
const FOE: EntityId = EntityId(10);

fn setup(foe: Attributes) -> BattleSetup {
    let hero = stats(400, 12, 30);
    let wolf = stats(120, 6, 10);
    let mut setup = BattleSetup::new(
        BattleId(9),
        21,
        vec![
            participant(1, Side::Allied, true, hero),
            participant(3, Side::Allied, false, wolf),
            participant(2, Side::Allied, true, hero),
            participant(4, Side::Allied, false, wolf),
            participant(10, Side::Hostile, false, foe),
        ],
    );
    setup.unit_owners = vec![(A_WOLF, A), (B_WOLF, B)];
    setup
}

fn unit(state: &BattleState, id: EntityId) -> &Combatant {
    state.units.iter().find(|u| u.id == id).unwrap()
}

#[test]
fn units_are_owned_by_the_player_who_brought_them() {
    let state = start_battle(setup(stats(300, 8, 10))).unwrap();
    assert_eq!(unit(&state, A).owner, Some(A));
    assert_eq!(unit(&state, B).owner, Some(B));
    assert_eq!(unit(&state, A_WOLF).owner, Some(A));
    assert_eq!(unit(&state, B_WOLF).owner, Some(B));
    assert_eq!(unit(&state, FOE).owner, None);
}

#[test]
fn unlisted_allies_belong_to_the_first_player() {
    let mut setup = setup(stats(300, 8, 10));
    setup.unit_owners.clear();
    let state = start_battle(setup).unwrap();
    assert_eq!(unit(&state, B_WOLF).owner, Some(A));
}

#[test]
fn a_command_moves_only_the_player_who_sent_it() {
    let mut state = start_battle(setup(stats(300, 8, 10))).unwrap();
    let to = Vec2::new(20.0, 3.0);
    let log = [LoggedCommand::by(B, 1, BattleCommand::MoveUnit { to })];
    let tick = step_logged(&mut state, &log).unwrap();
    assert!(tick.rejected.is_empty());
    assert_eq!(unit(&state, B).move_target, Some(to));
    assert_eq!(unit(&state, A).move_target, None);
    assert_eq!(state.command_log(), &log);
}

#[test]
fn a_command_from_a_unit_that_is_not_a_player_is_rejected() {
    let mut state = start_battle(setup(stats(300, 8, 10))).unwrap();
    let log = [LoggedCommand::by(A_WOLF, 1, BattleCommand::ResumeAuto)];
    let tick = step_logged(&mut state, &log).unwrap();
    assert_eq!(
        tick.rejected,
        vec![(BattleCommand::ResumeAuto, CommandError::NotPlayerUnit)]
    );
    assert!(state.command_log().is_empty());
}

#[test]
fn autopilot_is_per_player() {
    let mut state = start_battle(setup(stats(2_000, 4, 5))).unwrap();
    // 적 앞으로 데려다 놓고 B 만 자동 조종을 켠다: B 만 스킬을 쓴다.
    let foe_at = unit(&state, FOE).position;
    for id in [A, B] {
        state
            .units
            .iter_mut()
            .find(|u| u.id == id)
            .unwrap()
            .position = Vec2::new(foe_at.x - 4.0, foe_at.y);
    }
    let on = BattleCommand::Autopilot { on: true };
    let first = step_logged(&mut state, &[LoggedCommand::by(B, 1, on)]).unwrap();
    assert!(unit(&state, B).autopilot);
    assert!(!unit(&state, A).autopilot);
    let casters: Vec<EntityId> = first
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::SkillUsed { unit, .. } => Some(*unit),
            _ => None,
        })
        .collect();
    assert_eq!(casters, vec![B]);
}

#[test]
fn the_joint_log_replays_to_the_same_battle() {
    let to = Vec2::new(18.0, 9.0);
    let log = vec![
        LoggedCommand::by(A, 3, BattleCommand::MoveUnit { to }),
        LoggedCommand::by(B, 4, BattleCommand::Autopilot { on: true }),
        LoggedCommand::by(B, 9, BattleCommand::ResumeAuto),
    ];
    let (first, ticks) = replay_logged(setup(stats(500, 9, 12)), &log).unwrap();
    let (again, again_ticks) =
        replay_logged(setup(stats(500, 9, 12)), first.command_log()).unwrap();
    assert_eq!(ticks, again_ticks);
    assert_eq!(first.units, again.units);
    assert_eq!(first.outcome, again.outcome);
}

#[test]
fn the_battle_goes_on_while_one_player_is_down() {
    let mut state = start_battle(setup(stats(5_000, 1, 0))).unwrap();
    state.units.iter_mut().find(|u| u.id == A).unwrap().hp = 0;
    let tick = step_logged(&mut state, &[]).unwrap();
    assert!(tick.outcome.is_none());
}

#[test]
fn it_is_a_defeat_when_every_player_is_down() {
    let mut state = start_battle(setup(stats(5_000, 1, 0))).unwrap();
    for id in [A, B] {
        state.units.iter_mut().find(|u| u.id == id).unwrap().hp = 0;
    }
    let tick = step_logged(&mut state, &[]).unwrap();
    assert!(matches!(tick.outcome, Some(BattleOutcome::Defeat(_))));
}

#[test]
fn it_is_a_victory_when_the_foes_are_gone() {
    let mut state = start_battle(setup(stats(5, 1, 0))).unwrap();
    state.units.iter_mut().find(|u| u.id == FOE).unwrap().hp = 0;
    let tick = step_logged(&mut state, &[]).unwrap();
    assert!(matches!(tick.outcome, Some(BattleOutcome::Victory(_))));
}

/// 도주 구역 안으로 `id` 를 옮긴다.
fn put_in_flee_zone(state: &mut BattleState, id: EntityId) {
    let unit = state.units.iter_mut().find(|u| u.id == id).unwrap();
    unit.position = Vec2::new(0.2, unit.position.y);
}

#[test]
fn a_player_in_the_flee_zone_leaves_with_their_units_and_the_others_fight_on() {
    let mut state = start_battle(setup(stats(5_000, 1, 0))).unwrap();
    put_in_flee_zone(&mut state, B);
    let tick = step_logged(&mut state, &[]).unwrap();
    assert!(tick.outcome.is_none());
    assert!(unit(&state, B).is_withdrawn());
    assert!(unit(&state, B_WOLF).is_withdrawn());
    assert!(!unit(&state, A).is_withdrawn());
    assert!(!unit(&state, A_WOLF).is_withdrawn());
    let left: Vec<EntityId> = tick
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::Withdrew { unit } => Some(*unit),
            _ => None,
        })
        .collect();
    assert_eq!(left, vec![B, B_WOLF]);
}

#[test]
fn it_is_a_flight_when_every_remaining_player_has_left() {
    let mut state = start_battle(setup(stats(5_000, 1, 0))).unwrap();
    put_in_flee_zone(&mut state, A);
    put_in_flee_zone(&mut state, B);
    let tick = step_logged(&mut state, &[]).unwrap();
    assert_eq!(tick.outcome, Some(BattleOutcome::Fled));
    assert!(
        tick.records
            .iter()
            .filter(|r| r.side == Side::Allied)
            .all(|r| r.withdrawn)
    );
}

#[test]
fn a_single_player_battle_still_ends_in_flight_without_withdrawing_anyone() {
    let hero = stats(400, 12, 30);
    let foe = stats(5_000, 1, 0);
    let mut state = start_battle(BattleSetup::new(BattleId(1), 3, duel(hero, foe))).unwrap();
    put_in_flee_zone(&mut state, A);
    let tick = step_logged(&mut state, &[]).unwrap();
    assert_eq!(tick.outcome, Some(BattleOutcome::Fled));
    assert!(!unit(&state, A).is_withdrawn());
}

#[test]
fn each_player_gets_their_own_options() {
    let state = start_battle(setup(stats(300, 8, 10))).unwrap();
    let first = battle_options_for(&state, A);
    let second = battle_options_for(&state, B);
    assert!(!first.is_empty());
    assert_eq!(first.len(), second.len());
    assert!(battle_options_for(&state, A_WOLF).is_empty());
}

#[test]
fn logged_commands_keep_the_old_wire_shape_for_a_single_player() {
    let command = BattleCommand::ResumeAuto;
    let solo = serde_json::to_value(LoggedCommand::solo(4, command)).unwrap();
    assert_eq!(solo, serde_json::json!([4, "ResumeAuto"]));
    let by = serde_json::to_value(LoggedCommand::by(B, 4, command)).unwrap();
    assert_eq!(by, serde_json::json!([4, "ResumeAuto", 2]));
    // 옛 기록의 `(틱, 명령)` 쌍은 낸 사람 없이 읽힌다.
    let old: LoggedCommand = serde_json::from_value(solo).unwrap();
    assert_eq!(old, LoggedCommand::solo(4, command));
    let new: LoggedCommand = serde_json::from_value(by).unwrap();
    assert_eq!(new, LoggedCommand::by(B, 4, command));
}

#[test]
fn each_member_gets_their_own_drop_roll_and_the_rest_fall_back_to_the_default() {
    use living_world_domain::ids::ItemId;

    let bounty = Bounty {
        drops: vec![ItemId::new("herb")],
        member_drops: vec![(B, vec![ItemId::new("fang")])],
        ..Bounty::default()
    };
    assert_eq!(bounty.drops_for(B), [ItemId::new("fang")]);
    assert_eq!(bounty.drops_for(A), [ItemId::new("herb")]);
}
