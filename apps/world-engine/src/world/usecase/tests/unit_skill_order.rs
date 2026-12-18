//! 용병·병사의 스킬 사용 순서 `set_unit_skill_order` (design/34 H-3, D-159 A, SRV-431).

use living_world_domain::EntityId;
use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitRarity, UnitStatSheet, unit_job};
use living_world_domain::unit::{UnitStatus, slot_cap};
use living_world_protocol::{ActionId, ActionRequest, ErrorCode, UnitView};
use living_world_rules::battle::Ability;

use super::fixture::{Fixture, fixture, request};
use super::monsters::wolf;
use super::outcome::world;
use crate::world::errors::WorldError;
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::snapshot;

const MAGE: u64 = 801;
const WOLF: u64 = 601;

fn mercenary(state: &WorldState, id: u64, job_id: &str) -> Unit {
    let job = unit_job(&state.catalog.unit_jobs, job_id).unwrap().clone();
    let sheet = UnitStatSheet::new(UnitRarity::Rare, job.base, job.growth).with_job(job_id);
    let stats = sheet.derived(1).unwrap();
    Unit {
        id: EntityId(id),
        name: "견습 마법사".into(),
        kind: UnitKind::Mercenary,
        stats,
        hp: stats.max_hp,
        status: UnitStatus::Ready,
        growth: UnitGrowth::fresh(),
        upkeep: Default::default(),
        sheet,
    }
}

async fn with_mage() -> Fixture {
    let fx = fixture();
    fx.store
        .run(|state| {
            let mage = mercenary(state, MAGE, "magic_1");
            let wolf = wolf(state);
            assert!(slot_cap(state.character.level) >= 2);
            state.army.try_add(mage).unwrap();
            state.army.try_add(wolf).unwrap();
        })
        .await
        .unwrap();
    fx
}

fn order(unit: u64, skills: Option<&[&str]>, key: &str) -> ActionRequest {
    let mut req = request(ActionId::SetUnitSkillOrder, Some(&unit.to_string()), 0, key);
    req.skills = skills.map(|ids| ids.iter().map(|id| (*id).to_owned()).collect());
    req
}

async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

async fn view_of(fx: &Fixture, id: u64) -> UnitView {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .army
        .units
        .into_iter()
        .find(|unit| unit.unit.id == EntityId(id))
        .unwrap()
}

#[tokio::test]
async fn a_unit_with_a_job_shows_the_default_order_options_and_slots() {
    let fx = with_mage().await;
    let view = view_of(&fx, MAGE).await;
    assert_eq!(view.skill_order, Some(vec!["fireball".to_owned()]));
    assert_eq!(view.skill_options, ["fireball"]);
    assert_eq!(view.skill_slots, Some(1));
    let monster = view_of(&fx, WOLF).await;
    assert!(monster.skill_order.is_none() && monster.skill_options.is_empty());
}

#[tokio::test]
async fn turning_the_skill_off_and_resetting_to_the_default_are_stored_per_unit() {
    let fx = with_mage().await;
    act(&fx, order(MAGE, Some(&[]), "o-1")).await.unwrap();
    assert_eq!(view_of(&fx, MAGE).await.skill_order, Some(vec![]));
    act(&fx, order(MAGE, Some(&["fireball"]), "o-2"))
        .await
        .unwrap();
    assert_eq!(view_of(&fx, MAGE).await.skill_order.unwrap(), ["fireball"]);
    act(&fx, order(MAGE, Some(&[]), "o-3")).await.unwrap();
    // 생략하면 기본으로 되돌린다.
    act(&fx, order(MAGE, None, "o-4")).await.unwrap();
    assert_eq!(view_of(&fx, MAGE).await.skill_order.unwrap(), ["fireball"]);
}

#[tokio::test]
async fn skills_outside_the_line_duplicates_and_unknown_units_are_rejected() {
    let fx = with_mage().await;
    let rejected = |skills: &[&str], key: &str| order(MAGE, Some(skills), key);
    assert_eq!(
        code(act(&fx, rejected(&["power_strike"], "r-1")).await),
        ErrorCode::InvalidAction
    );
    assert_eq!(
        code(act(&fx, rejected(&["fireball", "fireball"], "r-2")).await),
        ErrorCode::InvalidAction
    );
    assert_eq!(
        code(act(&fx, order(999, Some(&[]), "r-3")).await),
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        code(act(&fx, order(WOLF, Some(&[]), "r-4")).await),
        ErrorCode::InvalidAction,
        "직업이 없는 포획 몬스터는 순서가 없다"
    );
    assert_eq!(view_of(&fx, MAGE).await.skill_order.unwrap(), ["fireball"]);
}

#[tokio::test]
async fn the_battle_setup_carries_the_stored_order_and_skips_units_with_everything_off() {
    let mut state = world("orc_scout");
    let mage = mercenary(&state, MAGE, "magic_1");
    state.army.try_add(mage).unwrap();
    let setup = prepare(&mut state).unwrap().setup;
    assert_eq!(
        setup.unit_skill_orders,
        vec![(EntityId(MAGE), vec![Ability::Fireball])]
    );
    state
        .army
        .get_mut(EntityId(MAGE))
        .unwrap()
        .sheet
        .skill_order = Some(vec![]);
    let setup = prepare(&mut state).unwrap().setup;
    assert!(setup.unit_skill_orders.is_empty());
}
