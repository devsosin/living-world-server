use living_world_domain::EntityId;
use living_world_domain::unit::{
    Army, MercenaryPreset, Unit, UnitJobDef, UnitRarity, UnitService, unit_job,
};
use living_world_domain::world::static_world;

use super::fixtures::stats;
use crate::army::{Hire, PromoteError, check_promote, promote_unit, promotion_plan, recruit};

fn jobs() -> Vec<UnitJobDef> {
    static_world().unwrap().unit_jobs
}

fn preset(job: &str) -> MercenaryPreset {
    MercenaryPreset {
        id: "raider".into(),
        name: "약탈병".into(),
        stats: stats(60),
        wage: 9,
        signing_fee: 80,
        required_level: 1,
        job: Some(job.into()),
        rolled_job: false,
    }
}

/// 희귀도가 `rarity` 이고 직업이 `job`(1단계) 인 용병을 실제 고용 경로로 만든다.
fn mercenary(job: &str, rarity: UnitRarity, level: u32) -> Unit {
    let hire = Hire {
        unit_id: EntityId(1),
        hired_at: 0,
        rarity,
        job_roll: 0,
    };
    let mut unit = recruit(&Army::empty(), 1, 100_000, &preset(job), &jobs(), hire)
        .unwrap()
        .unit;
    unit.growth.level = Some(level);
    unit.sheet.service = full_service();
    unit
}

#[test]
fn the_level_gates_are_100_and_400() {
    let jobs = jobs();
    let unit = mercenary("sword_1", UnitRarity::Legendary, 99);
    assert_eq!(
        check_promote(&unit, &jobs, 100).unwrap_err(),
        PromoteError::LevelTooLow {
            required: 100,
            level: 99
        }
    );
    let unit = mercenary("sword_1", UnitRarity::Legendary, 100);
    let hundred = promote_unit(&unit, &jobs, 100, &[]).unwrap();
    assert_eq!(hundred.unit.sheet.job.as_deref(), Some("sword_2"));

    let mut tier2 = hundred.unit;
    tier2.growth.level = Some(399);
    assert_eq!(
        promote_unit(&tier2, &jobs, 100, &[]).unwrap_err(),
        PromoteError::LevelTooLow {
            required: 400,
            level: 399
        }
    );
    tier2.growth.level = Some(400);
    let top = promote_unit(&tier2, &jobs, 100, &[]).unwrap();
    assert_eq!(top.to_job, "sword_3");
    assert_eq!(
        promotion_plan(&top.unit, &jobs).unwrap_err(),
        PromoteError::AtLineEnd
    );
}

/// 모든 복무 조건을 채운 기록 (승전·근속·주특기·보스 동행, 체불 이력 없음).
fn full_service() -> UnitService {
    UnitService {
        battles_won: 100_000,
        service_days: 10_000,
        last_lapse_day: None,
        line_count: 100_000,
        boss_fights: 1,
    }
}

#[test]
fn rarity_does_not_change_the_conditions_and_no_gold_is_involved() {
    let jobs = jobs();
    for rarity in UnitRarity::ALL {
        let mut unit = mercenary("shield_1", rarity, 100);
        let plan = promotion_plan(&unit, &jobs).unwrap();
        assert_eq!(
            (plan.min_wins, plan.min_service_days, plan.line_count),
            (150, 20, 1_000),
            "{rarity:?}"
        );
        unit.sheet.service.battles_won = 149;
        assert_eq!(
            check_promote(&unit, &jobs, 100).unwrap_err(),
            PromoteError::NotEnoughWins {
                required: 150,
                current: 149
            }
        );
        unit.sheet.service.battles_won = 150;
        assert!(promote_unit(&unit, &jobs, 100, &[]).is_ok(), "{rarity:?}");
    }
}

#[test]
fn every_condition_blocks_in_the_documented_order_and_the_line_counters_differ() {
    let jobs = jobs();
    let mut unit = mercenary("sword_1", UnitRarity::Epic, 100);
    let day = 50;
    // 레벨 → 승전 → 근속 → 주특기 → 사기 → 체불 이력 순으로 걸린다.
    unit.sheet.service = UnitService::default();
    let expect = |unit: &Unit| check_promote(unit, &jobs, day).unwrap_err();
    assert!(matches!(expect(&unit), PromoteError::NotEnoughWins { .. }));
    unit.sheet.service.battles_won = 150;
    assert!(matches!(
        expect(&unit),
        PromoteError::NotEnoughService { .. }
    ));
    unit.sheet.service.service_days = 20;
    assert_eq!(
        expect(&unit),
        PromoteError::LineCountTooLow {
            required: 1_500,
            current: 0
        }
    );
    unit.sheet.service.line_count = 1_500;
    unit.upkeep.morale = Some(59);
    assert_eq!(
        expect(&unit),
        PromoteError::MoraleTooLow {
            required: 60,
            current: 59
        }
    );
    unit.upkeep.morale = Some(60);
    unit.sheet.service.last_lapse_day = Some(day - 6);
    assert_eq!(expect(&unit), PromoteError::RecentLapse { days: 7 });
    // 7 게임일이 지나면 풀린다.
    unit.sheet.service.last_lapse_day = Some(day - 7);
    assert!(check_promote(&unit, &jobs, day).is_ok());
    // 주특기 횟수는 라인마다 다르다.
    for (line, first, second) in [
        ("sword", 1_500, 8_000),
        ("shield", 1_000, 6_000),
        ("scout", 1_000, 6_000),
        ("magic", 800, 5_000),
    ] {
        let t1 = unit_job(&jobs, &format!("{line}_1")).unwrap();
        let t2 = unit_job(&jobs, &format!("{line}_2")).unwrap();
        assert_eq!((t1.line_count, t2.line_count), (first, second), "{line}");
    }
}

#[test]
fn the_final_tier_needs_a_boss_fight_but_the_first_does_not() {
    let jobs = jobs();
    let mut unit = mercenary("scout_1", UnitRarity::Rare, 400);
    unit.sheet.service.boss_fights = 0;
    // 1→2 는 보스가 필요 없다.
    let mut tier2 = promote_unit(&unit, &jobs, 100, &[]).unwrap().unit;
    // 2→3 은 보스 동행이 있어야 한다.
    assert_eq!(
        check_promote(&tier2, &jobs, 100).unwrap_err(),
        PromoteError::NeedsBossFight
    );
    tier2.sheet.service.boss_fights = 1;
    assert!(check_promote(&tier2, &jobs, 100).is_ok());
}

#[test]
fn promotion_keeps_the_service_record() {
    let jobs = jobs();
    let unit = mercenary("shield_1", UnitRarity::Rare, 100);
    let promoted = promote_unit(&unit, &jobs, 100, &[]).unwrap().unit;
    assert_eq!(promoted.sheet.service, unit.sheet.service);
}

#[test]
fn common_ends_at_tier_2_and_the_others_reach_tier_3() {
    let jobs = jobs();
    for (rarity, reaches_three) in [
        (UnitRarity::Common, false),
        (UnitRarity::Rare, true),
        (UnitRarity::Epic, true),
        (UnitRarity::Legendary, true),
    ] {
        let first = mercenary("magic_1", rarity, 400);
        let mut unit = promote_unit(&first, &jobs, 100, &[]).unwrap().unit;
        unit.growth.level = Some(999);
        let second = promote_unit(&unit, &jobs, 100, &[]);
        assert_eq!(second.is_ok(), reaches_three, "{rarity:?}");
        if !reaches_three {
            assert_eq!(second.unwrap_err(), PromoteError::RarityCap { max_tier: 2 });
        }
    }
}

#[test]
fn promotion_adds_the_base_difference_and_switches_the_growth_row() {
    let jobs = jobs();
    let mut unit = mercenary("scout_1", UnitRarity::Rare, 100);
    unit.sheet.allocated.agility = 3;
    let before = unit.clone();
    let result = promote_unit(&unit, &jobs, 100, &[]).unwrap();
    let after = &result.unit;
    let (old, new) = (
        unit_job(&jobs, "scout_1").unwrap(),
        unit_job(&jobs, "scout_2").unwrap(),
    );
    let (b0, b1) = (
        before.sheet.base_stats.unwrap(),
        after.sheet.base_stats.unwrap(),
    );
    assert_eq!(b1.agility, b0.agility + new.base.agility - old.base.agility);
    assert_eq!(b1.intellect, b0.intellect + 1);
    assert_eq!(after.sheet.growth_milli, Some(new.growth));
    // 배분·레벨·경험치·희귀도는 그대로다.
    assert_eq!(after.sheet.allocated, before.sheet.allocated);
    assert_eq!(after.growth, before.growth);
    assert_eq!(after.sheet.rarity, before.sheet.rarity);
    // 능력치 캐시는 시트에서 다시 계산되고 최대 HP 가 는 만큼 현재 HP 도 는다.
    assert_eq!(after.sheet.derived(100), Some(after.stats));
    let gain = after.stats.max_hp - before.stats.max_hp;
    assert!(gain > 0);
    assert_eq!(after.hp, before.hp + gain);
    assert!(
        result
            .changes
            .iter()
            .any(|change| change.after > change.before)
    );
}

#[test]
fn units_without_a_job_cannot_be_promoted_and_the_input_is_untouched() {
    let jobs = jobs();
    let mut unit = mercenary("sword_1", UnitRarity::Common, 100);
    unit.sheet.service = UnitService::default();
    let snapshot = unit.clone();
    assert!(promote_unit(&unit, &jobs, 0, &[]).is_err());
    assert_eq!(unit, snapshot);
    unit.sheet.job = None;
    assert_eq!(
        check_promote(&unit, &jobs, 100).unwrap_err(),
        PromoteError::NoJob
    );
    unit.sheet.job = Some("unknown_job".into());
    assert_eq!(
        promotion_plan(&unit, &jobs).unwrap_err(),
        PromoteError::NoJob
    );
}

#[test]
fn promotion_is_deterministic_and_survives_a_json_round_trip() {
    let jobs = jobs();
    let unit = mercenary("sword_1", UnitRarity::Epic, 150);
    let a = promote_unit(&unit, &jobs, 9_999, &[]).unwrap();
    let b = promote_unit(&unit, &jobs, 9_999, &[]).unwrap();
    assert_eq!(a, b);
    let json = serde_json::to_string(&a.unit).unwrap();
    assert!(json.contains("\"job_id\":\"sword_2\""), "{json}");
    let back: Unit = serde_json::from_str(&json).unwrap();
    assert_eq!(back, a.unit);
    assert_eq!(back.sheet.derived(150), Some(back.stats));
}
