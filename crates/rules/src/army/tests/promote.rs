use living_world_domain::EntityId;
use living_world_domain::unit::{Army, MercenaryPreset, Unit, UnitJobDef, UnitRarity, unit_job};
use living_world_domain::world::static_world;

use super::fixtures::stats;
use crate::army::{
    Hire, PromoteError, check_promote, promote_unit, promotion_plan, recruit, recruit_rarity,
};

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
    }
}

/// 희귀도가 `rarity` 이고 직업이 `job`(1단계) 인 용병을 실제 고용 경로로 만든다.
fn mercenary(job: &str, rarity: UnitRarity, level: u32) -> Unit {
    let id = (1..10_000)
        .find(|id| recruit_rarity(42, *id, "raider", 0) == rarity)
        .unwrap();
    let hire = Hire {
        unit_id: EntityId(id),
        hired_at: 0,
        world_seed: 42,
        slot: 0,
    };
    let mut unit = recruit(&Army::empty(), 1, 100_000, &preset(job), &jobs(), hire)
        .unwrap()
        .unit;
    unit.growth.level = Some(level);
    unit
}

#[test]
fn the_level_gates_are_100_and_400() {
    let jobs = jobs();
    let unit = mercenary("sword_1", UnitRarity::Legendary, 99);
    assert_eq!(
        check_promote(&unit, &jobs, 1_000_000).unwrap_err(),
        PromoteError::LevelTooLow {
            required: 100,
            level: 99
        }
    );
    let unit = mercenary("sword_1", UnitRarity::Legendary, 100);
    let hundred = promote_unit(&unit, &jobs, 1_000_000, &[]).unwrap();
    assert_eq!(hundred.unit.sheet.job.as_deref(), Some("sword_2"));

    let mut tier2 = hundred.unit;
    tier2.growth.level = Some(399);
    assert_eq!(
        promote_unit(&tier2, &jobs, 1_000_000, &[]).unwrap_err(),
        PromoteError::LevelTooLow {
            required: 400,
            level: 399
        }
    );
    tier2.growth.level = Some(400);
    let top = promote_unit(&tier2, &jobs, 1_000_000, &[]).unwrap();
    assert_eq!(top.to_job, "sword_3");
    assert_eq!(
        promotion_plan(&top.unit, &jobs).unwrap_err(),
        PromoteError::AtLineEnd
    );
}

#[test]
fn the_cost_scales_with_the_rarity_and_gold_must_cover_it() {
    let jobs = jobs();
    for (rarity, scaled) in [
        (UnitRarity::Common, 600),
        (UnitRarity::Rare, 960),
        (UnitRarity::Epic, 1500),
        (UnitRarity::Legendary, 2400),
    ] {
        let unit = mercenary("shield_1", rarity, 100);
        assert_eq!(promotion_plan(&unit, &jobs).unwrap().cost, scaled);
        assert_eq!(
            check_promote(&unit, &jobs, scaled - 1).unwrap_err(),
            PromoteError::NotEnoughGold {
                need: scaled,
                have: scaled - 1
            }
        );
        let done = promote_unit(&unit, &jobs, scaled + 7, &[]).unwrap();
        assert_eq!((done.gold_spent, done.gold), (scaled, 7));
    }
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
        let mut unit = promote_unit(&first, &jobs, 1_000_000, &[]).unwrap().unit;
        unit.growth.level = Some(999);
        let second = promote_unit(&unit, &jobs, 1_000_000, &[]);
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
    let result = promote_unit(&unit, &jobs, 10_000, &[]).unwrap();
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
    let snapshot = unit.clone();
    assert!(promote_unit(&unit, &jobs, 0, &[]).is_err());
    assert_eq!(unit, snapshot);
    unit.sheet.job = None;
    assert_eq!(
        check_promote(&unit, &jobs, 10_000).unwrap_err(),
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
