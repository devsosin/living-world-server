//! 포획 몬스터 정산: 승리 경험치 분배·레벨 상한·레벨 업·스킬 해금·유대감, 전투 시작 정보.

use living_world_domain::EntityId;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Tactic, Unit, UnitGrowth, UnitKind, UnitStatus};
use living_world_protocol::{BattleStartInfo, BondReason, EventBody, EventSeq};
use living_world_rules::battle::start_battle;

use super::outcome::{fight, world};
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot::army_view;

const WOLF: u64 = 601;

pub(super) fn wolf(state: &WorldState) -> Unit {
    let species = state
        .catalog
        .species(&MonsterSpeciesId::new("wolf"))
        .unwrap();
    Unit {
        id: EntityId(WOLF),
        name: "늑대".into(),
        kind: UnitKind::CapturedMonster {
            species: species.id.clone(),
        },
        stats: species.stats,
        hp: species.stats.max_hp,
        status: UnitStatus::Ready,
        growth: UnitGrowth::fresh(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

/// 상대 경험치를 정한 월드에 포획 늑대 하나를 부대에 넣는다.
pub(super) fn with_wolf(reward: u64) -> WorldState {
    let mut state = world("orc_scout");
    state
        .catalog
        .species
        .iter_mut()
        .for_each(|def| def.exp_reward = reward);
    state.character.exp = 0;
    state.character.level = 1;
    let mut unit = wolf(&state);
    // 경험치 분배 시험이다: 아군 늑대가 도주 규칙(D-158)에 걸리기 전에 쓰러지지 않게 HP 를 넉넉히 둔다.
    unit.stats.max_hp *= 5;
    unit.hp = unit.stats.max_hp;
    state.army.try_add(unit).unwrap();
    state
}

fn kinds(state: &WorldState) -> Vec<&'static str> {
    state
        .events
        .since(EventSeq(0))
        .iter()
        .filter_map(|event| match &event.body {
            EventBody::UnitXpGained { .. } => Some("xp"),
            EventBody::UnitLevelUp { .. } => Some("level_up"),
            EventBody::UnitSkillUnlocked { .. } => Some("skill"),
            EventBody::BondChanged { .. } => Some("bond"),
            _ => None,
        })
        .collect()
}

#[test]
fn victory_gives_each_surviving_monster_half_the_xp_and_levels_it_up_in_order() {
    // 총 1460 × 파티 배수 62%(n=2) = 905 를 플레이어와 늑대 1마리가 나눈다(D-053·D-055): 플레이어 452(4레벨) → 몬스터 몫 226(50%, 버림 차이 포함) → 3레벨, 상한 4.
    let mut state = with_wolf(1460);
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let unit = state.army.get(EntityId(WOLF)).unwrap();
    assert_eq!(state.character.level, 4);
    assert_eq!((unit.growth.xp, unit.growth.level), (Some(226), Some(3)));
    assert_eq!(unit.growth.skills, vec!["pack_hunt".to_owned()]);
    assert_eq!(unit.growth.bond, Some(22));
    assert!(unit.hp > 0 && unit.stats.max_hp > 20);
    assert_eq!(kinds(&state), ["xp", "level_up", "skill", "bond"]);
    let reasons: Vec<_> = state
        .events
        .since(EventSeq(0))
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::BondChanged { reason, delta, .. } => Some((*reason, *delta)),
            _ => None,
        })
        .collect();
    assert_eq!(reasons, [(BondReason::BattleWon, 2)]);
}

#[test]
fn the_same_battle_is_settled_once() {
    let mut state = with_wolf(1460);
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let after_first = state.army.get(EntityId(WOLF)).unwrap().clone();
    let events = kinds(&state);
    apply(&mut state, &report);
    assert_eq!(
        state.army.get(EntityId(WOLF)).unwrap().growth,
        after_first.growth
    );
    assert_eq!(kinds(&state), events);
}

#[test]
fn xp_above_the_player_level_cap_is_dropped_and_reported() {
    let mut state = with_wolf(30);
    let mut unit = state.army.get(EntityId(WOLF)).unwrap().clone();
    unit.growth.xp = Some(49);
    state.army = {
        let mut army = state.army.clone();
        army.get_mut(EntityId(WOLF)).unwrap().growth = unit.growth.clone();
        army
    };
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    // 플레이어 30 경험치(1레벨) → 몫 15, 1레벨 상한은 49.
    let unit = state.army.get(EntityId(WOLF)).unwrap();
    assert_eq!(
        (unit.growth.xp, unit.growth.level_or_default()),
        (Some(49), 1)
    );
    let capped = state.events.since(EventSeq(0)).iter().any(|e| {
        matches!(
            e.body,
            EventBody::UnitXpGained {
                capped: true,
                amount: 0,
                ..
            }
        )
    });
    assert!(capped);
}

#[test]
fn mercenaries_and_a_lost_battle_get_no_monster_xp() {
    let mut state = with_wolf(450);
    state.character.hp = 1;
    state.tactic = Tactic::Attack;
    for def in &mut state.catalog.species {
        def.stats.max_hp = 4000;
        def.stats.attack = 200;
    }
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let unit = state.army.get(EntityId(WOLF)).unwrap();
    assert_eq!(unit.growth.xp_or_default(), 0);
    assert!(!kinds(&state).contains(&"xp"));
}

#[test]
fn battle_start_info_carries_unit_level_and_unlocked_skills() {
    let mut state = with_wolf(30);
    {
        let unit = state.army.get_mut(EntityId(WOLF)).unwrap();
        unit.growth.level = Some(3);
        unit.growth.skills = vec!["pack_hunt".to_owned()];
    }
    let request = prepare(&mut state).unwrap();
    let battle = start_battle(request.setup).unwrap();
    let info = BattleStartInfo::from(&battle);
    let unit = info.units.iter().find(|u| u.id == EntityId(WOLF)).unwrap();
    assert_eq!(unit.level, Some(3));
    assert_eq!(unit.skills.len(), 1);
    assert_eq!(unit.skills[0].id, "pack_hunt");
    // 포획 몬스터가 아닌 참가자에는 없다.
    let player = info.units.iter().find(|u| u.is_player).unwrap();
    assert_eq!((player.level, player.skills.is_empty()), (None, true));
}

#[test]
fn the_snapshot_reports_the_level_cap_for_monsters() {
    let state = with_wolf(30);
    let view = army_view(&state, GameTime(0));
    assert_eq!(view.units[0].level_cap, Some(1));
}
