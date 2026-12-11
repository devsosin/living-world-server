use living_world_domain::EntityId;
use living_world_domain::stats::Stats;
use living_world_domain::unit::Tactic;
use living_world_rules::battle as rules;

use crate::battle::*;

fn participant(id: u64, side: rules::Side, player: bool) -> rules::BattleParticipant {
    let stats = Stats {
        max_hp: 30,
        max_mp: 10,
        attack: 9,
        defense: 2,
        accuracy: 20,
        evasion: 0,
    };
    rules::BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats,
        hp: stats.max_hp,
        mp: stats.max_mp,
        tactic: Tactic::default(),
        tameable: false,
        bounty: rules::Bounty {
            experience: 5,
            gold: 3,
            drops: Vec::new(),
        },
    }
}

fn setup() -> rules::BattleSetup {
    rules::BattleSetup::new(
        rules::BattleId(7),
        11,
        vec![
            participant(1, rules::Side::Allied, true),
            participant(2, rules::Side::Hostile, false),
        ],
    )
}

#[test]
fn start_info_carries_static_data_from_state() {
    let state = rules::start_battle(setup()).unwrap();
    let info = BattleStartInfo::from(&state);
    assert_eq!(info.battle_id, BattleId(7));
    assert_eq!((info.map.width, info.map.height), (24.0, 16.0));
    assert_eq!((info.tick_ms, info.max_ticks), (200, 150));
    assert_eq!(info.units.len(), 2);
    assert!(info.units[0].is_player && info.units[0].side == BattleSide::Allied);
    assert_eq!(info.units[1].max_hp, 30);
}

#[test]
fn frames_follow_ticks_and_end_with_result() {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    let id = rules::BattleId(7);
    let mut previous: Option<&[rules::UnitFrame]> = None;
    let mut frames = Vec::new();
    for tick in &ticks {
        frames.push(BattleFrame::from_tick(id, tick, previous));
        previous = Some(&tick.units);
    }
    assert_eq!(frames[0].tick, 1);
    assert_eq!(
        frames[0].units[0].state,
        UnitState::Idle,
        "첫 틱은 비교 대상이 없다"
    );
    assert_eq!(frames[1].units[0].state, UnitState::Moving);
    assert!(frames.iter().any(|f| !f.events.is_empty()));
    let last = ticks.last().unwrap();
    let end = BattleEndInfo::from_tick(id, last).expect("끝난 틱");
    assert_eq!(end.tick, last.tick);
    assert_eq!(
        end.result,
        BattleResult::from(last.outcome.as_ref().unwrap())
    );
    assert!(BattleEndInfo::from_tick(id, &ticks[0]).is_none());
}

#[test]
fn positions_are_rounded_to_two_decimals() {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &ticks[1], Some(&ticks[0].units));
    for unit in &frame.units {
        for value in unit.pos {
            assert_eq!(value, (value * 100.0).round() / 100.0);
        }
    }
}

#[test]
fn snapshot_has_current_tick_and_no_events() {
    let mut state = rules::start_battle(setup()).unwrap();
    rules::step(&mut state, &[]).unwrap();
    let snapshot = BattleSnapshot::from(&state);
    assert_eq!(snapshot.frame.tick, 1);
    assert!(snapshot.frame.events.is_empty());
    assert_eq!(snapshot.start.units.len(), snapshot.frame.units.len());
}

#[test]
fn compact_frame_stays_small() {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &ticks[1], Some(&ticks[0].units));
    let bytes = serde_json::to_string(&BattleMessage::BattleFrame(frame)).unwrap();
    assert!(bytes.len() < 250, "2 유닛 프레임이 {} 바이트", bytes.len());
}

#[test]
fn skill_use_and_cooldowns_reach_the_frame() {
    let mut state = rules::start_battle(setup()).unwrap();
    let target = state.units[1].id;
    let cast = rules::BattleCommand::UseSkill {
        skill: rules::Ability::Fireball,
        target: Some(target),
    };
    state.units[0].mp = 30;
    state.units[0].position = rules::Vec2::new(5.0, 8.0);
    state.units[1].position = rules::Vec2::new(8.0, 8.0);
    let result = rules::step(&mut state, &[(1, cast)]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &result, None);
    assert_eq!(frame.units[0].state, UnitState::Casting);
    assert_eq!(
        frame.units[0].cd,
        vec![Cooldown {
            skill: "fireball".into(),
            ticks: rules::constants::FIREBALL_COOLDOWN_TICKS - 1,
        }]
    );
    assert!(frame.events.iter().any(|e| matches!(
        e,
        FrameEvent::SkillUsed { skill, .. } if skill == "fireball"
    )));
    let snapshot = BattleSnapshot::from(&state);
    assert_eq!(snapshot.frame.units[0].cd, frame.units[0].cd);
}

#[test]
fn tame_requests_are_not_framed_until_the_outcome_exists() {
    let event = rules::BattleEvent::TameRequested {
        unit: EntityId(1),
        target: EntityId(2),
    };
    assert_eq!(FrameEvent::from_rules(&event), None);
}
