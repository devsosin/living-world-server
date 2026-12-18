//! 부대 일일 정산 (SRV-80): 게임 자정 예약, 따라잡기 재생, 체불·굶음·이탈, 전투 로스터와 전투 후 사기.

use living_world_domain::EntityId;
use living_world_domain::unit::{Tactic, Unit, UnitKind, UnitUpkeep};
use living_world_protocol::{BattleResult, EventBody, EventSeq, MoraleReason};

use super::fixture::{Fixture, fixture};
use super::outcome::{fight, soldier, world};
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::{prepare, side_stats};
use crate::world::usecase::outcome::apply;
use crate::world::usecase::snapshot;

/// 게임 하루를 넘기는 실제 시간 (6 배속).
const A_DAY_REAL_SECONDS: u64 = 14_400;

fn mercenary(id: u64, wage: u32, morale: u32) -> Unit {
    let mut unit = soldier(id);
    unit.kind = UnitKind::Mercenary;
    unit.upkeep = UnitUpkeep {
        morale: Some(morale),
        wage: Some(wage),
        hired_at: Some(0),
    };
    unit
}

async fn world_with(f: &Fixture, gold: u32, food: u32, units: Vec<Unit>) {
    f.store
        .run(move |state| {
            state.character.gold = gold;
            state.character.food = food;
            for unit in units {
                state.army.try_add(unit).unwrap();
            }
        })
        .await
        .unwrap();
}

async fn events(f: &Fixture) -> Vec<EventBody> {
    f.store
        .run(|state| {
            state
                .events
                .since(EventSeq(0))
                .into_iter()
                .map(|event| event.body)
                .collect()
        })
        .await
        .unwrap()
}

#[tokio::test]
async fn an_empty_army_settles_nothing() {
    let f = fixture();
    f.time.advance_seconds(A_DAY_REAL_SECONDS * 3);
    f.settle().await;
    assert!(!events(&f).await.iter().any(|body| matches!(
        body,
        EventBody::UpkeepSettled { .. } | EventBody::UnitMoraleChanged { .. }
    )));
}

#[tokio::test]
async fn one_midnight_pays_wages_and_food_and_raises_morale() {
    let f = fixture();
    world_with(&f, 100, 10, vec![mercenary(1, 10, 70)]).await;
    f.time.advance_seconds(A_DAY_REAL_SECONDS);
    f.settle().await;
    let (gold, food, morale) = f
        .store
        .run(|s| {
            (
                s.character.gold,
                s.character.food,
                s.army.get(EntityId(1)).unwrap().upkeep.morale,
            )
        })
        .await
        .unwrap();
    assert_eq!((gold, food, morale), (90, 9, Some(75)));
    let log = events(&f).await;
    assert!(log.iter().any(|body| matches!(
        body,
        EventBody::UpkeepSettled {
            wage_paid: 10,
            food_used: 1,
            ..
        }
    )));
    assert!(log.iter().any(|body| matches!(
        body,
        EventBody::UnitMoraleChanged {
            morale: 75,
            delta: 5,
            reason: MoraleReason::Upkeep,
            ..
        }
    )));
}

#[tokio::test]
async fn three_offline_days_replay_three_settlements_in_order() {
    let f = fixture();
    world_with(&f, 25, 100, vec![mercenary(1, 10, 70)]).await;
    f.time.advance_seconds(A_DAY_REAL_SECONDS * 3);
    f.settle().await;
    let paid: Vec<u32> = events(&f)
        .await
        .into_iter()
        .filter_map(|body| match body {
            EventBody::UpkeepSettled { wage_paid, .. } => Some(wage_paid),
            _ => None,
        })
        .collect();
    // 금화 25: 10, 10, 5 가 모자라 체불. 순서대로 재생되므로 셋째 날만 체불이다.
    assert_eq!(paid, vec![10, 10, 0]);
    let morale = f
        .store
        .run(|s| s.army.get(EntityId(1)).unwrap().upkeep.morale)
        .await
        .unwrap();
    assert_eq!(morale, Some(70 + 5 + 5 - 15));
}

#[tokio::test]
async fn unpaid_and_starving_units_desert_at_zero() {
    let f = fixture();
    world_with(&f, 0, 0, vec![mercenary(1, 10, 30)]).await;
    f.time.advance_seconds(A_DAY_REAL_SECONDS * 2);
    f.settle().await;
    let log = events(&f).await;
    assert!(log.iter().any(|body| matches!(
        body,
        EventBody::UnitMoraleChanged {
            morale: 5,
            delta: -25,
            reason: MoraleReason::Unpaid,
            ..
        }
    )));
    assert!(log.iter().any(|body| matches!(
        body,
        EventBody::UnitDeserted {
            unit_id: EntityId(1),
            ..
        }
    )));
    assert_eq!(f.store.run(|s| s.army.used_slots()).await.unwrap(), 0);
}

#[tokio::test]
async fn the_snapshot_previews_the_next_settlement() {
    let f = fixture();
    world_with(&f, 4, 0, vec![mercenary(1, 10, 70)]).await;
    let snap = snapshot(&f.store, f.clock.clone(), Default::default())
        .await
        .unwrap();
    let preview = snap.army.upkeep_preview.unwrap();
    assert_eq!((preview.wage_total, preview.food_needed), (10, 1));
    assert_eq!((preview.shortfall.wage, preview.shortfall.food), (6, 1));
    assert_eq!(snap.army.units[0].unit.upkeep.morale, Some(70));
}

fn with_army(state: &mut WorldState, units: Vec<Unit>) {
    for unit in units {
        state.army.try_add(unit).unwrap();
    }
    state.tactic = Tactic::Attack;
}

#[test]
fn low_morale_units_skip_the_battle_and_shaken_units_fight_weaker() {
    let mut state = world("orc_scout");
    let mut weak = mercenary(501, 0, 19);
    weak.upkeep.wage = None;
    let mut shaken = mercenary(502, 0, 50);
    shaken.upkeep.wage = None;
    let steady = mercenary(503, 0, 80);
    with_army(&mut state, vec![weak, shaken, steady]);
    let setup = prepare(&mut state).unwrap().setup;
    let ids: Vec<u64> = setup.participants.iter().map(|p| p.id.0).collect();
    assert!(!ids.contains(&501) && ids.contains(&502) && ids.contains(&503));
    let attack = |id: u64| {
        setup
            .participants
            .iter()
            .find(|p| p.id.0 == id)
            .unwrap()
            .stats
            .attack
    };
    assert_eq!((attack(502), attack(503)), (3, 4));
    // 마릿수 계산도 사기가 반영된 전력을 쓴다.
    assert_eq!(side_stats(&state).len(), 3);
}

#[test]
fn victory_raises_morale_for_participants_only() {
    let mut state = world("orc_scout");
    let mut steady = mercenary(503, 0, 80);
    steady.upkeep.wage = None;
    let mut resting = mercenary(504, 0, 10);
    resting.upkeep.wage = None;
    with_army(&mut state, vec![steady, resting]);
    let report = fight(&mut state, &[]);
    assert!(matches!(report.end.result, BattleResult::Victory { .. }));
    apply(&mut state, &report);
    let morale = |id| state.army.get(EntityId(id)).unwrap().upkeep.morale;
    assert_eq!(morale(503), Some(83));
    assert_eq!(morale(504), Some(10));
    assert!(state.events.since(EventSeq(0)).iter().any(|event| matches!(
        event.body,
        EventBody::UnitMoraleChanged {
            reason: MoraleReason::BattleWon,
            delta: 3,
            ..
        }
    )));
}
