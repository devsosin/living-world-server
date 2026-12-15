//! 적 무리 (D-053): 부대 규모에 따른 마릿수, 마리별 참가자·드롭, 보상 합산과 경험치 균등 분할.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Tactic, UnitGrowth, UnitStatus};
use living_world_protocol::{BattleResult, Encounter};
use living_world_rules::battle::Side;
use living_world_rules::encounter::{ABSOLUTE_GROUP_CAP, PackPick};

use super::monsters::wolf;
use super::outcome::{fight, soldier, world};
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::contact::spawn;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::outcome::apply;

/// 포획 늑대 `n` 마리가 든 부대를 가진 월드 (레벨 `level`).
fn army_of(state: &mut WorldState, n: u64, level: u32) {
    for i in 0..n {
        let mut unit = wolf(state);
        unit.id = EntityId(700 + i);
        let species = state
            .catalog
            .species(&MonsterSpeciesId::new("wolf"))
            .unwrap();
        unit.stats = species.stats_at(level);
        unit.hp = unit.stats.max_hp;
        unit.status = UnitStatus::Ready;
        unit.growth = UnitGrowth::fresh();
        state.army.try_add(unit).unwrap();
    }
}

fn wolf_count(state: &mut WorldState, roll: f64, danger: u8) -> Encounter {
    spawn(
        state,
        &MonsterSpeciesId::new("wolf"),
        danger,
        PackPick::Roll(roll),
    )
    .unwrap()
}

#[test]
fn a_solo_level_one_player_meets_a_single_wolf() {
    // `world` 는 시험용으로 적 체력을 줄이므로 실제 카탈로그 능력치를 쓴다.
    let mut state = builtin_state().unwrap();
    for roll in [0.0, 0.5, 0.99] {
        assert_eq!(wolf_count(&mut state, roll, 1).count, 1);
    }
}

#[test]
fn a_full_army_meets_a_big_pack_within_the_caps() {
    let mut state = world("wolf");
    state.character.level = 5;
    army_of(&mut state, 7, 5);
    let small = wolf_count(&mut state, 0.5, 1).count;
    let dangerous = wolf_count(&mut state, 0.5, 5).count;
    assert!(small >= 5, "{small}");
    assert!(
        dangerous >= small && dangerous <= ABSOLUTE_GROUP_CAP,
        "{dangerous}"
    );
}

#[test]
fn spawning_reserves_one_entity_number_per_foe() {
    let mut state = world("wolf");
    state.character.level = 5;
    army_of(&mut state, 7, 5);
    let before = state.last_entity;
    let encounter = wolf_count(&mut state, 0.5, 1);
    assert_eq!(encounter.id, EntityId(before + 1));
    assert_eq!(state.last_entity, before + u64::from(encounter.count));
    assert!(
        encounter
            .name
            .ends_with(&format!("{}마리", encounter.count))
    );
}

#[test]
fn the_battle_has_one_hostile_participant_per_foe_with_distinct_ids() {
    let mut state = world("orc_scout");
    state.encounter.as_mut().unwrap().count = 4;
    let request = prepare(&mut state).unwrap();
    let foes: Vec<_> = request
        .setup
        .participants
        .iter()
        .filter(|p| p.side == Side::Hostile)
        .collect();
    assert_eq!(foes.len(), 4);
    let ids: Vec<u64> = foes.iter().map(|p| p.id.0).collect();
    assert_eq!(ids, [1_000_001, 1_000_002, 1_000_003, 1_000_004]);
    assert!(
        foes.iter()
            .all(|p| p.bounty.experience == 60 && p.bounty.gold == 15)
    );
}

#[test]
fn defeating_a_group_pays_the_summed_gold_and_experience_to_a_solo_player() {
    let mut state = world("orc_scout");
    state.encounter.as_mut().unwrap().count = 2;
    let (exp, gold) = (state.character.exp, state.character.gold);
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    apply(&mut state, &report);
    assert_eq!(state.character.exp, exp + 120);
    assert_eq!(state.character.gold, gold + 30);
}

#[test]
fn experience_is_split_between_the_player_and_each_tamed_monster() {
    let mut state = world("orc_scout");
    state.encounter.as_mut().unwrap().count = 2;
    army_of(&mut state, 3, 1);
    // 후퇴 없이 끝까지 싸운다.
    state.tactic = Tactic::Attack;
    // 용병·병사는 경험치를 받지 않아 몫을 나누지 않는다.
    state.army.try_add(soldier(501)).unwrap();
    let exp = state.character.exp;
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    apply(&mut state, &report);
    // 총 120 을 플레이어와 늑대 3마리가 나눈다: 120 ÷ 4 = 30.
    assert_eq!(state.character.exp, exp + 30);
    // 몬스터 몫은 그 몫의 50%.
    let unit = state.army.get(EntityId(700)).unwrap();
    assert_eq!(unit.growth.xp, Some(15));
}

#[test]
fn a_solo_player_keeps_the_full_experience() {
    let mut state = world("orc_scout");
    state.army.try_add(soldier(501)).unwrap();
    let exp = state.character.exp;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert_eq!(state.character.exp, exp + 60);
}
