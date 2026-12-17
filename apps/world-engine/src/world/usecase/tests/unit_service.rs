//! 유닛 복무 기록 (design/34 D, D-147): 전투 승리·근속 정산이 승급 조건 카운터를 올린다.

use living_world_domain::EntityId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Tactic, Unit, UnitGrowth, UnitKind, UnitRarity, UnitStatSheet};
use living_world_domain::unit::{UnitService, UnitStatus, unit_job};

use super::outcome::{fight, world};
use crate::world::types::WorldState;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::upkeep;

const MERC: u64 = 701;

/// 검 라인 1단계 용병이 부대에 하나 있는 월드.
fn with_swordsman() -> WorldState {
    let mut state = world("orc_scout");
    state.character.level = 1;
    let job = unit_job(&state.catalog.unit_jobs, "sword_1")
        .unwrap()
        .clone();
    let sheet = UnitStatSheet::new(UnitRarity::Rare, job.base, job.growth).with_job("sword_1");
    let stats = sheet.derived(1).unwrap();
    let unit = Unit {
        id: EntityId(MERC),
        name: "검사".into(),
        kind: UnitKind::Mercenary,
        stats,
        hp: stats.max_hp,
        status: UnitStatus::Ready,
        growth: UnitGrowth::fresh(),
        upkeep: Default::default(),
        sheet,
    };
    state.army.try_add(unit).unwrap();
    state.tactic = Tactic::Attack;
    state
}

fn service(state: &WorldState) -> UnitService {
    state.army.get(EntityId(MERC)).unwrap().sheet.service
}

#[test]
fn a_won_battle_counts_once_for_a_standing_unit_even_if_the_report_is_applied_again() {
    let mut state = with_swordsman();
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let first = service(&state);
    assert_eq!((first.battles_won, first.boss_fights), (1, 0));
    // 같은 전투 ID 의 보상은 장부가 한 번만 낸다: 다시 처리해도 승전 횟수는 그대로다.
    apply(&mut state, &report);
    assert_eq!(service(&state).battles_won, 1);
}

#[test]
fn captured_monsters_and_jobless_units_keep_an_empty_record() {
    let mut state = super::monsters::with_wolf(100);
    let report = fight(&mut state, &[]);
    apply(&mut state, &report);
    let wolf = state.army.get(EntityId(601)).unwrap();
    assert_eq!(wolf.sheet.service, Default::default());
}

#[test]
fn the_daily_settlement_counts_service_days_and_remembers_the_last_lapse() {
    let mut state = with_swordsman();
    state.character.gold = 1_000;
    state.character.food = 100;
    // 정상 지급: 근속 +1.
    upkeep::run(&mut state, GameTime(86_400));
    assert_eq!(service(&state).service_days, 1);
    assert_eq!(service(&state).last_lapse_day, None);
    // 식량이 바닥나 굶은 날은 세지 않고 이력이 남는다.
    state.character.food = 0;
    upkeep::run(&mut state, GameTime(2 * 86_400));
    let record = service(&state);
    assert_eq!((record.service_days, record.last_lapse_day), (1, Some(2)));
}
