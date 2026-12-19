//! 전투 결과의 월드 반영: 보상은 전투 ID 당 한 번, 패배 처리, 도주, 포획 편입·보류·자동 방생.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::{LocationId, MonsterSpeciesId};
use living_world_domain::time::Position;
use living_world_domain::unit::{Tactic, Unit, UnitKind, UnitStatus};
use living_world_protocol::StateChangeCause;
use living_world_protocol::{BattleEndInfo, BattleResult, Encounter, EventBody, EventSeq};
use living_world_rules::battle::{BattleCommand, Tick, Vec2, replay};

use crate::battle::BattleReport;
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::outcome::apply;

const ENEMY_BASE: u64 = 1_000_000;

/// 조우 상대(`species`)를 세워 둔 월드. 시험이 결과를 가늠할 수 있게 상대 체력을 줄이고 포획률을 올린다.
pub(super) fn world(species: &str) -> WorldState {
    let mut state = builtin_state().unwrap();
    for def in &mut state.catalog.species {
        def.stats.max_hp = 20;
        def.base_capture_rate = 0.95;
        def.capture_resistance = 0.0;
        // 이 헬퍼를 쓰는 시험은 경험치·보상 정산이 목적이라 적 스킬은 끈다 (스킬은 `enemy_skills` 시험이 본다).
        def.skills.clear();
        def.leader_skills.clear();
    }
    // 개체 변이 정의가 없는 카탈로그는 모두 일반 개체다 (정산 시험이 수치를 가늠할 수 있게, 변이는 `variants` 시험이 본다).
    state.catalog.variant_titles.clear();
    state.catalog.variant_traits.clear();
    meet(&mut state, species, ENEMY_BASE + 1);
    state
}

fn meet(state: &mut WorldState, species: &str, id: u64) {
    state.encounter = Some(Encounter {
        id: EntityId(id),
        species: MonsterSpeciesId::new(species),
        name: species.to_owned(),
        tameable: true,
        count: 1,
        depth: 0,
        level: 1,
    });
}

/// 전투를 헤드리스로 끝까지 돌려 기록을 만든다 (`log` 는 `(틱, 명령)`).
pub(super) fn fight(state: &mut WorldState, log: &[(Tick, BattleCommand)]) -> BattleReport {
    let request = prepare(state).unwrap();
    let (battle, ticks) = replay(request.setup, log).unwrap();
    let last = ticks.last().unwrap();
    let end = BattleEndInfo::from_tick(battle.battle_id, last, battle.tamed()).unwrap();
    // 전투가 끝났으니 개체 잠금도 풀린다 (같은 상태로 다음 전투를 만들 수 있다).
    state.locks.remove_battle(battle.battle_id.0);
    BattleReport { end, state: battle }
}

/// 첫 틱부터 계속 테이밍을 시도하는 입력 (사거리 밖이면 거부되고, 성공하면 대상이 사라져 거부된다).
pub(super) fn tame_log(target: u64) -> Vec<(Tick, BattleCommand)> {
    (1..=60)
        .map(|tick| {
            let target = EntityId(target);
            (tick, BattleCommand::Tame { target })
        })
        .collect()
}

/// 부대가 먼저 쓰러뜨리지 못하게 상대를 단단하게 만든다 (테이밍 시험).
/// 야생 종의 HP 를 400 으로 만들어 전투가 길어지게 하고, 포획 유닛이 종 `stats` 를 그대로 잇는 옛 경로(스탯 시트 없음)를 쓰게 한다.
pub(super) fn sturdy(state: &mut WorldState) {
    for def in &mut state.catalog.species {
        def.stats.max_hp = 400;
        def.base_stats = None;
        def.growth_milli = None;
    }
}

pub(super) fn soldier(id: u64) -> Unit {
    Unit {
        id: EntityId(id),
        name: format!("병사{id}"),
        kind: UnitKind::Soldier,
        stats: Attributes {
            max_hp: 30,
            max_mp: 0,
            attack: 4,
            defense: 2,
            accuracy: 5,
            evasion: 2,
        },
        hp: 30,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

#[test]
fn victory_pays_the_bounty_once_per_battle() {
    let mut state = world("orc_scout");
    let (exp, gold) = (state.character.exp, state.character.gold);
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    apply(&mut state, &report);
    assert_eq!(state.character.exp, exp + 30);
    assert_eq!(state.character.gold, gold + 15);
    assert!(state.encounter.is_none());
    // 같은 전투를 다시 반영해도 보상은 한 번뿐이다.
    apply(&mut state, &report);
    assert_eq!(state.character.exp, exp + 30);
    assert_eq!(state.character.gold, gold + 15);
}

#[test]
fn defeat_evacuates_recovers_some_hp_and_loses_exp_without_losing_a_level() {
    let mut state = world("orc_scout");
    state.army.try_add(soldier(501)).unwrap();
    state.character.hp = 1;
    state.tactic = Tactic::Attack;
    state.character.exp = 460;
    state.character.position = Position::AtNode {
        location: LocationId::new("north_forest"),
    };
    let level = state.character.level;
    let report = fight(&mut state, &[]);
    assert!(
        matches!(report.end.result, BattleResult::Defeat { .. }),
        "{:?}",
        report.end
    );
    apply(&mut state, &report);
    assert_eq!(
        state.character.position,
        Position::AtNode {
            location: state.home.clone()
        }
    );
    assert_eq!(state.character.hp, 29, "최대 HP 98 의 30% (버림)");
    assert_eq!(
        state.character.exp, 450,
        "감소는 현재 레벨 시작 경험치에서 멈춘다"
    );
    assert_eq!(state.character.level, level);
    assert!(
        state
            .army
            .units()
            .iter()
            .all(|u| u.status == UnitStatus::Injured)
    );
}

#[test]
fn fleeing_keeps_the_place_and_pays_nothing() {
    let mut state = world("orc_scout");
    state.character.position = Position::AtNode {
        location: LocationId::new("north_forest"),
    };
    let before = state.character.clone();
    let run = [(
        1,
        BattleCommand::MoveUnit {
            to: Vec2::new(0.0, 8.0),
        },
    )];
    let report = fight(&mut state, &run);
    assert_eq!(report.end.result, BattleResult::Fled);
    apply(&mut state, &report);
    assert_eq!(state.character.position, before.position);
    assert_eq!(
        (state.character.exp, state.character.gold),
        (before.exp, before.gold)
    );
    assert!(state.encounter.is_none());
}

#[test]
fn a_tamed_monster_joins_the_army_once_even_if_the_result_is_applied_twice() {
    let mut state = world("wolf");
    let report = fight(&mut state, &tame_log(ENEMY_BASE + 1));
    assert_eq!(report.end.tamed.len(), 1, "{:?}", report.end);
    apply(&mut state, &report);
    apply(&mut state, &report);
    assert_eq!(state.army.used_slots(), 1);
    assert!(state.army.contains(EntityId(ENEMY_BASE + 1)));
    let events = state.events.since(EventSeq(0));
    let enlisted = events
        .iter()
        .filter(|e| matches!(e.body, EventBody::UnitEnlisted { .. }))
        .count();
    assert_eq!(enlisted, 1);
}

#[test]
fn with_a_full_army_tamed_monsters_wait_and_the_fourth_pushes_out_the_oldest() {
    let mut state = world("wolf");
    sturdy(&mut state);
    for id in 501..=508 {
        state.army.try_add(soldier(id)).unwrap();
    }
    for round in 1..=4 {
        let id = ENEMY_BASE + round;
        meet(&mut state, "wolf", id);
        let report = fight(&mut state, &tame_log(id));
        assert_eq!(report.end.tamed.len(), 1, "{round}: {:?}", report.end);
        apply(&mut state, &report);
    }
    assert_eq!(state.army.used_slots(), 8);
    let waiting: Vec<u64> = state.pending.units().iter().map(|u| u.id.0).collect();
    assert_eq!(waiting, [ENEMY_BASE + 2, ENEMY_BASE + 3, ENEMY_BASE + 4]);
    let causes: Vec<_> = state
        .events
        .since(EventSeq(0))
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::StateChanged { cause } => Some(cause),
            _ => None,
        })
        .collect();
    assert_eq!(
        causes.last(),
        Some(&StateChangeCause::PendingAutoReleased {
            unit_id: EntityId(ENEMY_BASE + 1)
        })
    );
    let held = causes
        .iter()
        .filter(|c| matches!(c, StateChangeCause::TamedPending { .. }))
        .count();
    assert_eq!(
        held, 4,
        "네 마리 모두 보류로 들어가고 가장 오래된 한 마리가 밀려난다"
    );
}

#[test]
fn a_won_battle_in_the_event_region_counts_once_as_a_hunt() {
    use living_world_domain::time::GameTime;

    use super::fixture::START;
    use crate::world::faction::{TICK_SECONDS, tick};
    use crate::world::usecase::battle::conclude;

    let mut state = world("orc_scout");
    state.character.position = Position::AtNode {
        location: LocationId::new("marsh_hamlet"),
    };
    let now = GameTime(START + TICK_SECONDS);
    // 첫 틱이 남부 늪지에 몬스터 급증 사건을 연다.
    tick(&mut state, now);
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    conclude(&mut state, now, report.end.clone(), |s| apply(s, &report));
    let surge = state
        .politics
        .events
        .iter()
        .find(|e| e.template.0 == "monster_surge")
        .unwrap();
    assert_eq!(surge.contributed_by(state.character.id), 1);
    assert_eq!(surge.progress, 40);
}

#[test]
fn a_won_battle_elsewhere_does_not_touch_events() {
    use living_world_domain::time::GameTime;

    use super::fixture::START;
    use crate::world::faction::{TICK_SECONDS, tick};
    use crate::world::usecase::battle::conclude;

    let mut state = world("orc_scout");
    let now = GameTime(START + TICK_SECONDS);
    tick(&mut state, now);
    let report = fight(&mut state, &[]);
    conclude(&mut state, now, report.end.clone(), |s| apply(s, &report));
    assert!(
        state
            .politics
            .events
            .iter()
            .all(|e| e.progress == 0 || e.contributions.iter().all(|c| c.contributor.0 == 0))
    );
}

/// 공동 전투의 경험치는 멤버 수로 나눈다 (D-053·D-055 배수): 같은 승리도 나누는 인원이 많으면 한 몫이 줄고,
/// 참가하지 못한 멤버가 인원에 들어도 남은 사람의 몫은 늘지 않는다 (D-189).
#[test]
fn a_joint_victory_splits_experience_by_the_party_size() {
    use living_world_protocol::PartyEndInfo;
    use living_world_rules::growth::party_xp_share;

    let paid = |sharers: Option<u32>| {
        let mut state = world("orc_scout");
        let mut report = fight(&mut state, &[]);
        let BattleResult::Victory { experience, .. } = report.end.result else {
            panic!("승리여야 한다");
        };
        report.end.party = sharers.map(|sharers| PartyEndInfo {
            sharers,
            contributions: Vec::new(),
            my_reward: None,
        });
        let before = state.character.exp;
        apply(&mut state, &report);
        (u64::from(experience), state.character.exp - before)
    };
    let (total, alone) = paid(None);
    assert_eq!(alone, party_xp_share(total, 1));
    let (_, of_two) = paid(Some(2));
    assert_eq!(of_two, party_xp_share(total, 2));
    assert!(of_two < alone);
    let (_, of_three) = paid(Some(3));
    assert_eq!(of_three, party_xp_share(total, 3));
}
