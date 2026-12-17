//! 적 무리 (D-053): 부대 규모에 따른 마릿수, 마리별 참가자·드롭, 보상 합산과 경험치 균등 분할.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Tactic, UnitGrowth, UnitStatus};
use living_world_protocol::{BattleResult, Encounter};
use living_world_rules::attributes::combat_derived;
use living_world_rules::battle::Side;
use living_world_rules::encounter::{ABSOLUTE_GROUP_CAP, DepthTier, PackPick, power};

use super::monsters::wolf;
use super::outcome::{fight, soldier, world};
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::contact::{Place, spawn};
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
    wolves_at(state, roll, danger, DepthTier::Edge)
}

fn wolves_at(state: &mut WorldState, roll: f64, danger: u8, depth: DepthTier) -> Encounter {
    let place = Place { danger, depth };
    spawn(
        state,
        &MonsterSpeciesId::new("wolf"),
        place,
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
    assert_eq!(state.character.exp, exp + 60);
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
    // 총 120 × 파티 배수 87%(n=4) = 104 를 4 명이 나눈다: 26.
    assert_eq!(state.character.exp, exp + 26);
    // 몬스터 몫은 그 몫의 50%.
    let unit = state.army.get(EntityId(700)).unwrap();
    assert_eq!(unit.growth.xp, Some(13));
}

#[test]
fn a_solo_player_keeps_the_full_experience() {
    let mut state = world("orc_scout");
    state.army.try_add(soldier(501)).unwrap();
    let exp = state.character.exp;
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    assert_eq!(state.character.exp, exp + 30);
}

#[test]
fn deeper_places_bring_bigger_leveled_packs_with_a_leader() {
    let mut state = world("wolf");
    state.character.level = 6;
    army_of(&mut state, 3, 6);
    let edge = wolves_at(&mut state, 0.5, 2, DepthTier::Edge);
    let deep = wolves_at(&mut state, 0.5, 2, DepthTier::Deep);
    // 깊은 쪽은 마리가 강해 마릿수는 비슷해도 무리 전체 전력이 더 크다.
    let wolf = state
        .catalog
        .species(&MonsterSpeciesId::new("wolf"))
        .unwrap();
    let total =
        |encounter: &Encounter| u64::from(encounter.count) * power(wolf.stats_at(encounter.level));
    assert!(
        total(&deep) > total(&edge),
        "{} {}",
        total(&deep),
        total(&edge)
    );
    assert_eq!(
        (edge.level, deep.level, edge.depth, deep.depth),
        (1, 3, 0, 2)
    );
    assert!(
        deep.name.starts_with("우두머리가 이끄는 늑대"),
        "{}",
        deep.name
    );
    assert!(!edge.name.contains("우두머리"));
}

#[test]
fn the_foe_level_never_passes_the_player_level() {
    let mut state = world("wolf");
    state.character.level = 2;
    army_of(&mut state, 8, 2);
    let core = wolves_at(&mut state, 0.5, 4, DepthTier::Core);
    assert_eq!(core.level, 2);
}

#[test]
fn a_solo_weak_player_stays_at_one_foe_even_in_the_core() {
    let mut state = builtin_state().unwrap();
    state.character.level = 1;
    let core = wolves_at(&mut state, 0.5, 5, DepthTier::Core);
    assert_eq!((core.count, core.level), (1, 1));
}

#[test]
fn leaders_are_stronger_and_every_foe_pays_the_tier_reward() {
    let mut state = world("wolf");
    state.character.level = 6;
    army_of(&mut state, 8, 6);
    let mut deep = wolves_at(&mut state, 0.5, 2, DepthTier::Deep);
    deep.id = EntityId(1_000_001);
    state.encounter = Some(deep);
    let request = prepare(&mut state).unwrap();
    let foes: Vec<_> = request
        .setup
        .participants
        .iter()
        .filter(|p| p.side == Side::Hostile)
        .collect();
    // 깊음: 경험치·골드 ×150%, 우두머리는 거기에 ×200%.
    assert_eq!(foes[0].bounty.experience, 30 * 150 / 100 * 2);
    assert_eq!(foes[1].bounty.experience, 30 * 150 / 100);
    assert!(foes[0].stats.max_hp > foes[1].stats.max_hp);
    assert!(foes[0].stats.attack > foes[1].stats.attack);
}

#[test]
fn species_speed_reaches_foes_and_tamed_allies_and_the_player_gets_the_agility_speed() {
    // 적(오크 정찰병 90), 출전한 포획 늑대(120) 의 속도가 전투 시작 입력에 실리고 플레이어는 민첩 속도, 기준 속도는 비어 있다 (D-056).
    let mut state = world("orc_scout");
    army_of(&mut state, 1, 3);
    let request = prepare(&mut state).unwrap();
    let setup = &request.setup;
    let speed_of = |id: EntityId| {
        setup
            .unit_speeds
            .iter()
            .find(|(unit, _)| *unit == id)
            .map(|(_, percent)| *percent)
    };
    let foe = setup
        .participants
        .iter()
        .find(|p| p.side == Side::Hostile)
        .unwrap();
    assert_eq!(speed_of(foe.id), Some(90));
    assert_eq!(speed_of(EntityId(700)), Some(120));
    let player = setup
        .participants
        .iter()
        .find(|p| p.is_player_character)
        .unwrap();
    // 플레이어는 종 속도가 아니라 민첩에서 나온 속도를 싣는다 (D-138).
    let derived = combat_derived(&state.character, &state.catalog.items).move_speed_percent;
    assert_eq!(speed_of(player.id), Some(derived).filter(|p| *p != 100));
}
