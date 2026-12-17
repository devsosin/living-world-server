use living_world_domain::EntityId;
use living_world_domain::unit::{Army, JobLine, MercenaryPreset, Unit, UnitRarity};
use living_world_domain::world::static_world;

use super::fixtures::stats;
use crate::army::{Hire, UnitBattleLog, line_gain, record_battle, recruit};

fn log() -> UnitBattleLog {
    UnitBattleLog {
        won_standing: true,
        boss: false,
        melee_hits: 40,
        hits_taken: 50,
        evades: 30,
        mp_skill_uses: 20,
    }
}

fn mercenary(job: &str) -> Unit {
    let preset = MercenaryPreset {
        id: "raider".into(),
        name: "약탈병".into(),
        stats: stats(60),
        wage: 9,
        signing_fee: 80,
        required_level: 1,
        job: Some(job.into()),
        rolled_job: false,
    };
    let hire = Hire {
        unit_id: EntityId(1),
        hired_at: 0,
        rarity: UnitRarity::Rare,
        job_roll: 0,
    };
    recruit(
        &Army::empty(),
        1,
        100_000,
        &preset,
        &static_world().unwrap().unit_jobs,
        hire,
    )
    .unwrap()
    .unit
}

#[test]
fn each_line_counts_its_own_event_with_the_per_battle_caps() {
    let log = log();
    // 검은 상한이 없고 방패 30·척후 20·마법 15 가 전투당 상한이다.
    assert_eq!(line_gain(JobLine::Sword, &log), 40);
    assert_eq!(line_gain(JobLine::Shield, &log), 30);
    assert_eq!(line_gain(JobLine::Scout, &log), 20);
    assert_eq!(line_gain(JobLine::Magic, &log), 15);
}

#[test]
fn a_won_battle_adds_the_win_and_the_line_count_and_a_boss_room_adds_the_boss_fight() {
    let jobs = static_world().unwrap().unit_jobs;
    let mut unit = mercenary("shield_1");
    record_battle(&mut unit, &jobs, &log());
    let service = unit.sheet.service;
    assert_eq!(
        (service.battles_won, service.line_count, service.boss_fights),
        (1, 30, 0)
    );
    record_battle(
        &mut unit,
        &jobs,
        &UnitBattleLog {
            boss: true,
            ..log()
        },
    );
    let service = unit.sheet.service;
    assert_eq!(
        (service.battles_won, service.line_count, service.boss_fights),
        (2, 60, 1)
    );
}

#[test]
fn a_fled_or_lost_battle_only_adds_the_line_count() {
    let jobs = static_world().unwrap().unit_jobs;
    let mut unit = mercenary("scout_1");
    let log = UnitBattleLog {
        won_standing: false,
        boss: true,
        ..log()
    };
    record_battle(&mut unit, &jobs, &log);
    let service = unit.sheet.service;
    assert_eq!(
        (service.battles_won, service.line_count, service.boss_fights),
        (0, 20, 0)
    );
}

#[test]
fn units_without_a_sheet_are_left_alone() {
    let jobs = static_world().unwrap().unit_jobs;
    let mut unit = mercenary("sword_1");
    unit.sheet = Default::default();
    record_battle(&mut unit, &jobs, &log());
    assert_eq!(unit.sheet.service, Default::default());
}
