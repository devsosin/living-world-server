use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Army, Unit, UnitGrowth, UnitKind, UnitStatus};
use serde_json::json;

use super::*;

fn unit() -> Unit {
    Unit {
        id: EntityId(7),
        name: "방패병".into(),
        kind: UnitKind::Mercenary,
        stats: Attributes {
            max_hp: 80,
            max_mp: 0,
            attack: 6,
            defense: 8,
            accuracy: 4,
            evasion: 2,
        },
        hp: 80,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

#[test]
fn army_view_from_phase1_army_keeps_unit_fields_flat_and_adds_the_cap() {
    let mut army = Army::empty();
    army.try_add(unit()).unwrap();
    let value = serde_json::to_value(ArmyView::from(&army)).unwrap();
    assert_eq!(value["units"][0]["name"], json!("방패병"));
    assert!(value["units"][0].get("morale").is_none());
    assert_eq!(value["slots_cap"], json!(army.capacity()));
}

#[test]
fn phase1_army_json_reads_without_phase2_fields() {
    let view: ArmyView = serde_json::from_value(json!({ "units": [] })).unwrap();
    assert!(view.slots_cap.is_none() && view.upkeep_preview.is_none());
    assert_eq!(DEFAULT_MORALE, 70);
}

#[test]
fn tamed_growth_fields_stay_off_the_wire_for_non_monsters() {
    let mut army = Army::empty();
    army.try_add(unit()).unwrap();
    let value = serde_json::to_value(ArmyView::from(&army)).unwrap();
    for key in [
        "species",
        "level",
        "xp",
        "xp_to_next",
        "level_cap",
        "bond",
        "skills",
    ] {
        assert!(value["units"][0].get(key).is_none(), "{key}");
    }
    assert_eq!(DEFAULT_BOND, 20);
}

#[test]
fn tamed_unit_view_carries_growth_flat_with_species_and_xp_to_next() {
    let mut tamed = unit();
    tamed.kind = UnitKind::CapturedMonster {
        species: MonsterSpeciesId::new("wolf"),
    };
    tamed.growth = UnitGrowth::fresh();
    tamed.growth.xp = Some(20);
    let value = serde_json::to_value(UnitView::from(&tamed)).unwrap();
    assert_eq!(value["species"], json!("wolf"));
    assert_eq!(
        (
            value["level"].clone(),
            value["xp"].clone(),
            value["xp_to_next"].clone(),
            value["bond"].clone()
        ),
        (json!(1), json!(20), json!(30), json!(20))
    );
    let back: UnitView = serde_json::from_value(value).unwrap();
    assert_eq!(back.unit.growth.xp, Some(20));
}

#[test]
fn army_variants_fixture_carries_every_rarity_and_old_units_read_as_normal() {
    use living_world_domain::monster::Rarity;

    let army: ArmyView =
        serde_json::from_str(include_str!("../../fixtures/phase2/army_variants.json")).unwrap();
    let rarities: Vec<Option<Rarity>> = army
        .units
        .iter()
        .map(|view| view.unit.growth.variant.as_ref().and_then(|v| v.rarity))
        .collect();
    assert_eq!(
        rarities,
        [
            None,
            Some(Rarity::Uncommon),
            Some(Rarity::Rare),
            Some(Rarity::Legendary)
        ]
    );
    // 변이가 없는 기존 fixture 는 그대로 읽히고 다시 쓸 때도 `variant` 가 나오지 않는다.
    let old: ArmyView =
        serde_json::from_str(include_str!("../../fixtures/phase2/army_tamed_units.json")).unwrap();
    assert!(old.units.iter().all(|v| v.unit.growth.variant.is_none()));
    assert!(!serde_json::to_string(&old).unwrap().contains("variant"));
}

#[test]
fn battle_ready_follows_the_roster_rule_and_is_always_on_the_wire() {
    let ready = |unit: &Unit| {
        ArmyView::from(&{
            let mut army = Army::empty();
            army.try_add(unit.clone()).unwrap();
            army
        })
    };
    let mut subject = unit();
    assert!(ready(&subject).units[0].battle_ready);
    let value = serde_json::to_value(ready(&subject)).unwrap();
    assert_eq!(value["units"][0]["battle_ready"], json!(true));

    subject.upkeep.morale = Some(19);
    assert!(
        !ready(&subject).units[0].battle_ready,
        "사기 20 미만은 불참"
    );
    subject.upkeep.morale = Some(20);
    assert!(ready(&subject).units[0].battle_ready);
    subject.status = UnitStatus::Injured;
    assert!(!ready(&subject).units[0].battle_ready, "부상은 불참");
}

#[test]
fn a_unit_json_without_battle_ready_still_reads() {
    let mut value = serde_json::to_value(UnitView::from(&unit())).unwrap();
    value.as_object_mut().unwrap().remove("battle_ready");
    let view: UnitView = serde_json::from_value(value).unwrap();
    assert!(!view.battle_ready);
}

fn sheet_unit() -> Unit {
    use living_world_domain::stats::BaseStats;
    use living_world_domain::unit::{UnitRarity, UnitStatSheet};
    let mut hired = unit();
    hired.growth.level = Some(11);
    hired.growth.xp = Some(5_100);
    hired.sheet = UnitStatSheet::new(
        UnitRarity::Epic,
        BaseStats {
            strength: 5,
            vitality: 11,
            agility: 2,
            intellect: 0,
        },
        BaseStats {
            strength: 500,
            vitality: 900,
            agility: 200,
            intellect: 0,
        },
    );
    hired.sheet.allocated.vitality = 2;
    hired
}

#[test]
fn a_legacy_unit_view_has_none_of_the_sheet_fields() {
    let value = serde_json::to_value(UnitView::from(&unit())).unwrap();
    for key in [
        "rarity",
        "base_stats",
        "growth_milli",
        "allocated",
        "stat_entries",
        "unspent_points",
    ] {
        assert!(value.get(key).is_none(), "{key}");
    }
}

#[test]
fn a_sheet_unit_view_lists_stats_points_and_the_flat_rarity() {
    let view = UnitView::from(&sheet_unit());
    // 레벨 11: 에픽 포인트율 1.0/레벨 → 10개 얻고 2개 배분 → 8개 남는다.
    assert_eq!(view.unspent_points, Some(8));
    assert_eq!(view.stat_entries.len(), 4);
    let vit = view.stat_entries[1];
    assert_eq!((vit.base, vit.allocated), (11, 2));
    assert_eq!(vit.growth, 13); // floor(900 × 1.5 × 10 ÷ 1000)
    assert_eq!(vit.total, vit.base + vit.growth + vit.allocated);
    assert!(
        view.xp_to_next.is_some(),
        "시트가 있는 용병도 다음 레벨 경험치를 본다"
    );
    let value = serde_json::to_value(&view).unwrap();
    assert_eq!(value["rarity"], json!("epic"));
    assert_eq!(value["unspent_points"], json!(8));
    assert_eq!(value["stat_entries"][1]["id"], json!("vit"));
    // 능력치 `stats` 는 그대로 객체다 (스탯 목록과 이름이 겹치지 않는다).
    assert!(value["stats"].is_object());
    let back: UnitView = serde_json::from_value(value).unwrap();
    assert_eq!(back, view);
}
