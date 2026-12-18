//! 정착지 주점 (SRV-99, design/24): 후보 목록과 `blocked`, 모집(계약금·슬롯·레벨), 해고, 멱등, 다음 정산의 급여.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::{LocationId, MonsterSpeciesId};
use living_world_domain::time::Position;
use living_world_domain::unit::{
    MercenaryPreset, Tavern, Unit, UnitGrowth, UnitKind, UnitStatus, UnitUpkeep,
};
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, EventSeq, RecruitBlock, Snapshot,
};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

/// 하루(게임 86400 초 = 실제 14400 초, 6 배속)를 넘기는 시간.
const A_DAY_REAL_SECONDS: u64 = 14_400;

fn preset(id: &str, name: &str, fee: u32, wage: u32, level: u32) -> MercenaryPreset {
    MercenaryPreset {
        id: id.into(),
        name: name.into(),
        stats: Attributes {
            max_hp: 80,
            max_mp: 0,
            attack: 6,
            defense: 8,
            accuracy: 4,
            evasion: 2,
        },
        wage,
        signing_fee: fee,
        required_level: level,
        job: None,
        rolled_job: false,
    }
}

/// 성문(시작 위치)에 주점이 있는 월드. 캐릭터는 레벨 4·금화 120 (시작 데이터).
async fn world() -> Fixture {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.catalog.taverns = vec![Tavern {
                id: "gate_tavern".into(),
                location: LocationId::new("gate"),
                candidates: vec![
                    preset("shield_soldier", "방패병", 60, 8, 2),
                    preset("raider", "약탈병", 80, 9, 4),
                    preset("elite_guard", "정예 호위", 90, 12, 9),
                ],
            }];
        })
        .await
        .unwrap();
    fx
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

async fn recruit(fx: &Fixture, candidate: &str, key: &str) -> Result<(), WorldError> {
    act(
        fx,
        request(ActionId::RecruitMercenary, Some(candidate), 0, key),
    )
    .await
}

async fn dismiss(fx: &Fixture, id: &str, key: &str) -> Result<(), WorldError> {
    act(fx, request(ActionId::DismissUnit, Some(id), 0, key)).await
}

async fn snap(fx: &Fixture) -> Snapshot {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
}

async fn gold(fx: &Fixture) -> u32 {
    fx.store.run(|state| state.character.gold).await.unwrap()
}

async fn units(fx: &Fixture) -> Vec<Unit> {
    fx.store
        .run(|state| state.army.units().to_vec())
        .await
        .unwrap()
}

async fn events(fx: &Fixture) -> Vec<EventBody> {
    fx.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.body)
        .collect()
}

#[tokio::test]
async fn the_snapshot_lists_candidates_with_the_server_verdict_only_at_a_tavern() {
    let fx = world().await;
    let at_gate = snap(&fx).await;
    let tavern = at_gate.tavern.expect("성문에 주점");
    assert_eq!(tavern.tavern_id.0, "gate_tavern");
    let blocked: Vec<_> = tavern.candidates.iter().map(|c| c.blocked).collect();
    // 레벨 4: 방패병·약탈병은 모집 가능, 레벨 9 요구는 막힌다.
    assert_eq!(blocked, [None, None, Some(RecruitBlock::LevelTooLow)]);
    assert!(
        at_gate
            .available_actions
            .contains(&ActionId::RecruitMercenary)
    );
    assert!(!at_gate.available_actions.contains(&ActionId::DismissUnit));

    fx.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: LocationId::new("merchant_post"),
            };
        })
        .await
        .unwrap();
    let away = snap(&fx).await;
    assert!(away.tavern.is_none());
    assert!(!away.available_actions.contains(&ActionId::RecruitMercenary));
}

#[tokio::test]
async fn recruiting_pays_the_fee_and_adds_a_ready_mercenary_with_a_wage() {
    let fx = world().await;
    recruit(&fx, "shield_soldier", "r1").await.unwrap();
    assert_eq!(gold(&fx).await, 60);
    let army = units(&fx).await;
    assert_eq!(army.len(), 1);
    let unit = &army[0];
    assert_eq!(unit.kind, UnitKind::Mercenary);
    assert_eq!((unit.hp, unit.status), (80, UnitStatus::Ready));
    assert_eq!(unit.upkeep.wage, Some(8));
    assert_eq!(unit.upkeep.morale, Some(70));
    assert!(unit.upkeep.hired_at.is_some());
    let recruited = events(&fx).await.into_iter().find_map(|body| match body {
        EventBody::UnitRecruited { unit, signing_fee } => Some((unit, signing_fee)),
        _ => None,
    });
    let (view, fee) = recruited.expect("unit_recruited");
    assert_eq!((view.unit.id, fee), (unit.id, 60));
    assert!(view.battle_ready);
    // 스냅샷에서는 부대에 보이고, 이제 금화(60)로는 약탈병(80)을 못 산다.
    let after = snap(&fx).await;
    assert_eq!(after.army.units.len(), 1);
    let raider = &after.tavern.unwrap().candidates[1];
    assert_eq!(raider.blocked, Some(RecruitBlock::NotEnoughGold));
    assert!(after.available_actions.contains(&ActionId::DismissUnit));
}

#[tokio::test]
async fn the_same_request_twice_hires_once_and_the_same_preset_can_be_hired_again() {
    let fx = world().await;
    fx.store
        .run(|state| state.character.gold = 500)
        .await
        .unwrap();
    let req = request(
        ActionId::RecruitMercenary,
        Some("shield_soldier"),
        1,
        "same",
    );
    fx.act(req.clone()).await.unwrap();
    fx.act(req).await.unwrap();
    assert_eq!(units(&fx).await.len(), 1, "재전송은 한 번만 적용된다");
    assert_eq!(gold(&fx).await, 440);
    recruit(&fx, "shield_soldier", "again").await.unwrap();
    let army = units(&fx).await;
    assert_eq!(army.len(), 2);
    assert_ne!(army[0].id, army[1].id);
}

#[tokio::test]
async fn rejections_leave_the_state_alone_and_follow_level_slots_gold_order() {
    let fx = world().await;
    assert_eq!(
        code(recruit(&fx, "elite_guard", "a").await),
        ErrorCode::LevelTooLow
    );
    assert_eq!(
        code(recruit(&fx, "nobody", "b").await),
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        code(act(&fx, request(ActionId::RecruitMercenary, None, 0, "c")).await),
        ErrorCode::TargetNotFound
    );
    fx.store
        .run(|state| state.character.gold = 10)
        .await
        .unwrap();
    assert_eq!(
        code(recruit(&fx, "shield_soldier", "d").await),
        ErrorCode::NotEnoughGold
    );
    // 슬롯이 가득 차면 금화·레벨보다 먼저 아니라, 레벨 다음에 슬롯이 걸린다.
    fx.store
        .run(|state| {
            state.character.gold = 1_000;
            state.character.level = 4;
            let cap = state.army.capacity();
            for n in 0..cap {
                state
                    .army
                    .try_add(Unit {
                        id: EntityId(5_000 + n as u64),
                        name: "늑대".into(),
                        kind: UnitKind::CapturedMonster {
                            species: MonsterSpeciesId::new("wolf"),
                        },
                        stats: Attributes::ZERO,
                        hp: 1,
                        status: UnitStatus::Ready,
                        growth: UnitGrowth::fresh(),
                        upkeep: UnitUpkeep::default(),
                        sheet: Default::default(),
                    })
                    .unwrap();
            }
        })
        .await
        .unwrap();
    assert_eq!(
        code(recruit(&fx, "shield_soldier", "e").await),
        ErrorCode::SquadFull
    );
    assert_eq!(
        code(recruit(&fx, "elite_guard", "f").await),
        ErrorCode::LevelTooLow,
        "레벨이 슬롯보다 먼저 걸린다"
    );
    assert_eq!(gold(&fx).await, 1_000);
    let blocked = snap(&fx).await.tavern.unwrap().candidates[0].blocked;
    assert_eq!(blocked, Some(RecruitBlock::SquadFull));
    assert!(
        !snap(&fx)
            .await
            .available_actions
            .contains(&ActionId::RecruitMercenary)
    );
}

#[tokio::test]
async fn recruiting_away_from_a_tavern_is_rejected() {
    let fx = world().await;
    fx.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: LocationId::new("merchant_post"),
            };
        })
        .await
        .unwrap();
    assert_eq!(
        code(recruit(&fx, "shield_soldier", "x").await),
        ErrorCode::NotAtTavern
    );
}

#[tokio::test]
async fn dismissing_frees_the_slot_without_a_refund_and_only_for_mercenaries() {
    let fx = world().await;
    recruit(&fx, "shield_soldier", "r").await.unwrap();
    let id = units(&fx).await[0].id.0.to_string();
    fx.store
        .run(|state| {
            state
                .army
                .try_add(Unit {
                    id: EntityId(900),
                    name: "늑대".into(),
                    kind: UnitKind::CapturedMonster {
                        species: MonsterSpeciesId::new("wolf"),
                    },
                    stats: Attributes::ZERO,
                    hp: 1,
                    status: UnitStatus::Ready,
                    growth: UnitGrowth::fresh(),
                    upkeep: UnitUpkeep::default(),
                    sheet: Default::default(),
                })
                .unwrap();
        })
        .await
        .unwrap();
    assert_eq!(
        code(dismiss(&fx, "900", "m").await),
        ErrorCode::InvalidAction,
        "포획 몬스터는 방생한다"
    );
    assert_eq!(
        code(dismiss(&fx, "12345", "n").await),
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        code(dismiss(&fx, "abc", "o").await),
        ErrorCode::InvalidAction
    );
    let gold_before = gold(&fx).await;
    dismiss(&fx, &id, "d").await.unwrap();
    assert_eq!(gold(&fx).await, gold_before, "계약금은 돌려주지 않는다");
    let rest = units(&fx).await;
    assert_eq!(rest.len(), 1);
    assert_eq!(rest[0].id, EntityId(900));
    assert!(events(&fx).await.iter().any(
        |body| matches!(body, EventBody::UnitDismissed { unit_id } if unit_id.0.to_string() == id)
    ));
    // 해고는 주점 밖에서도 된다.
    recruit(&fx, "shield_soldier", "r2").await.unwrap();
    fx.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: LocationId::new("merchant_post"),
            };
        })
        .await
        .unwrap();
    let hired = units(&fx)
        .await
        .into_iter()
        .find(|u| u.kind == UnitKind::Mercenary)
        .unwrap();
    dismiss(&fx, &hired.id.0.to_string(), "d2").await.unwrap();
    assert!(
        units(&fx)
            .await
            .iter()
            .all(|u| u.kind != UnitKind::Mercenary)
    );
}

#[tokio::test]
async fn a_new_mercenary_is_paid_at_the_next_settlement() {
    let fx = world().await;
    recruit(&fx, "raider", "r").await.unwrap();
    fx.time.advance_seconds(A_DAY_REAL_SECONDS);
    fx.settle().await;
    let paid = events(&fx).await.into_iter().find_map(|body| match body {
        EventBody::UpkeepSettled { wage_paid, .. } => Some(wage_paid),
        _ => None,
    });
    assert_eq!(paid, Some(9));
    assert_eq!(gold(&fx).await, 120 - 80 - 9);
}
