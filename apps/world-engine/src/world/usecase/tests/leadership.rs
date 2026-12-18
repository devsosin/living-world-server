//! 통솔 (design/34 H-2, D-162): 전투 뒤 갱신, 접속·중복 방지, 종류별 효과 입력, 스냅샷 단계 (값은 나가지 않는다).

use living_world_domain::EntityId;
use living_world_domain::character::Character;
use living_world_domain::unit::{Tactic, Unit, UnitKind, UnitUpkeep};
use living_world_protocol::{BattleResult, EventBody, EventSeq};

use super::monsters::wolf;
use super::outcome::{fight, soldier, world};
use crate::world::repository::ClientSignal;
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot::army_view;
use living_world_domain::time::GameTime;

fn mercenary(id: u64) -> Unit {
    let mut unit = soldier(id);
    unit.kind = UnitKind::Mercenary;
    unit.upkeep = UnitUpkeep {
        morale: Some(80),
        wage: None,
        hired_at: Some(0),
    };
    unit
}

/// 용병 `count` 명을 데리고 조우 앞에 선 월드.
fn with_mercs(count: u64) -> WorldState {
    let mut state = world("orc_scout");
    for id in 0..count {
        state.army.try_add(mercenary(500 + id)).unwrap();
    }
    state.tactic = Tactic::Attack;
    state
}

fn tier_events(state: &WorldState) -> Vec<(u8, u8)> {
    state
        .events
        .since(EventSeq(0))
        .iter()
        .filter_map(|event| match event.body {
            EventBody::LeadershipTierChanged { tier, previous } => Some((tier, previous)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_won_battle_with_the_army_raises_the_value_once() {
    let mut state = with_mercs(4);
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    apply(&mut state, &report);
    let after = state.character.leadership.value;
    assert!(after > 0.0 && after <= 1.5, "{after}");
    assert_eq!(state.character.leadership.recent.len(), 1);
    // 같은 전투를 다시 반영해도 한 번만 센다.
    apply(&mut state, &report);
    assert_eq!(state.character.leadership.value, after);
}

#[test]
fn a_fight_without_the_army_does_not_count() {
    let mut state = world("orc_scout");
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert_eq!(state.character.leadership.value, 0.0);
    assert!(state.character.leadership.recent.is_empty());
}

#[tokio::test]
async fn a_battle_ended_while_offline_leaves_the_value_alone() {
    let mut state = with_mercs(4);
    let report = fight(&mut state, &[]);
    let clock = super::fixture::fixture().clock.clone();
    state.signal = ClientSignal::tracked(clock);
    assert!(!state.signal.connected());
    apply(&mut state, &report);
    assert_eq!(state.character.leadership.value, 0.0);
    assert_eq!(state.character.leadership.last_battle, 0);
}

#[test]
fn crossing_a_tier_boundary_by_two_emits_one_event() {
    let mut state = with_mercs(4);
    state.character.leadership.value = 21.9;
    state.character.leadership.day = 0;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert!(state.character.leadership.value >= 22.0);
    assert_eq!(state.character.leadership.tier, 1);
    assert_eq!(tier_events(&state), vec![(1, 0)]);
}

#[test]
fn effects_reach_only_the_army_units_by_kind_and_scale_with_the_value() {
    let mut state = with_mercs(3);
    let mut pet = wolf(&state);
    pet.stats.attack = 100;
    state.army.try_add(pet).unwrap();
    for unit in ["500", "501", "502"].map(|id| id.parse::<u64>().unwrap()) {
        state.army.get_mut(EntityId(unit)).unwrap().stats.attack = 100;
    }
    state.character.leadership.value = 100.0;
    let cap = state.army.capacity();
    let setup = prepare(&mut state).unwrap().setup;
    let stats = |id: u64| {
        setup
            .participants
            .iter()
            .find(|p| p.id.0 == id)
            .unwrap()
            .stats
    };
    // s = 4 ÷ cap, 용병 +6%, 포획 몬스터 +12% (λ = 1).
    let s = 4.0 / cap as f64;
    let merc = 100 + (60.0 * s) as u32 / 10;
    let pet_attack = 100 + (120.0 * s) as u32 / 10;
    assert_eq!(stats(500).attack, merc);
    assert_eq!(stats(601).attack, pet_attack);
    let flee = |id: u64| {
        setup
            .unit_leadership_flee
            .iter()
            .find(|(unit, _)| unit.0 == id)
            .map(|(_, scale)| *scale)
            .unwrap()
    };
    assert!((flee(500) - (1.3 - 0.6 * s)).abs() < 1e-9);
    assert!((flee(601) - (1.3 - 0.8 * s)).abs() < 1e-9);
    assert!(
        !setup
            .unit_leadership_flee
            .iter()
            .any(|(id, _)| id.0 == state.character.id.0)
    );
}

#[test]
fn zero_leadership_is_the_easy_flee_start_and_gives_no_power() {
    let mut state = with_mercs(2);
    let before = state.army.get(EntityId(500)).unwrap().stats.attack;
    let setup = prepare(&mut state).unwrap().setup;
    let merc = setup.participants.iter().find(|p| p.id.0 == 500).unwrap();
    assert_eq!(merc.stats.attack, before);
    assert!(
        setup
            .unit_leadership_flee
            .iter()
            .all(|(_, scale)| (scale - 1.3).abs() < 1e-9)
    );
}

#[test]
fn the_snapshot_carries_the_tier_only_never_the_value() {
    let mut state = with_mercs(1);
    state.character.leadership.value = 77.123_456;
    state.character.leadership.tier = 3;
    let view = army_view(&state, GameTime(0));
    assert_eq!(view.leadership_tier, 3);
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("77.12"), "{json}");
    let events = serde_json::to_string(&state.events.since(EventSeq(0))).unwrap();
    assert!(!events.contains("77.12"));
}

#[test]
fn the_state_survives_a_save_and_load_and_old_saves_start_at_zero() {
    let mut state = with_mercs(1);
    state.character.leadership.value = 12.5;
    state.character.leadership.recent = vec![1, 2];
    let json = serde_json::to_string(&state.character).unwrap();
    let loaded: Character = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.leadership, state.character.leadership);
    let fresh = with_mercs(1);
    let json = serde_json::to_string(&fresh.character).unwrap();
    assert!(!json.contains("leadership"), "기본값은 저장에서 생략");
    let loaded: Character = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.leadership.value, 0.0);
}
