use std::collections::HashSet;

use super::*;
use crate::character::{
    LearnCondition, MAX_LEVEL, Skill, SkillKind, SkillTier, StatKind, exp_for_level,
};
use crate::ids::{EncounterTableId, ItemId, LocationId, RegionId, RouteId, SkillId};
use crate::item::ShopEntry;
use crate::map::{MapError, Terrain};
use crate::stats::StatId;
use crate::time::{CalendarTime, Position};
use crate::unit::{JobLine, UnitJobDef, UnitRarity, unit_job};
use crate::world::SceneUse;

fn world() -> StaticWorld {
    static_world().unwrap()
}

#[test]
fn starting_state_matches_the_ui_mockup_except_for_the_army_and_the_stat_formula() {
    let world = world();
    let hero = &world.character;
    assert_eq!((hero.name.as_str(), hero.level), ("레온", 4));
    assert_eq!(
        (hero.hp, hero.stats.max_hp),
        (82, 98),
        "목업 100 은 스탯 식(체력 13)으로 98"
    );
    assert_eq!((hero.mp, hero.stats.max_mp), (30, 39));
    assert_eq!((hero.gold, hero.food), (120, 24));
    assert_eq!(
        hero.position,
        Position::AtNode {
            location: world.start_location.clone()
        }
    );
    assert_eq!(world.start_location, LocationId::new("gate"));
    assert!(hero.exp >= exp_for_level(4));
    assert_eq!(
        (world.army.used_slots(), world.army.capacity()),
        (0, 8),
        "솔로 시작"
    );
}

#[test]
fn start_time_is_year_3_day_12_morning() {
    let expected = CalendarTime {
        year: 3,
        day: 12,
        hour: 8,
        minute: 40,
        second: 0,
    };
    assert_eq!(world().start_time.to_calendar(), expected);
}

#[test]
fn map_is_phase1_sized_with_every_location_10_to_20_km_from_the_start_except_the_orc_land() {
    let world = world();
    assert!(world.map.regions.len() == 5);
    assert!((9..=11).contains(&world.map.locations.len()));
    let start = world.map.location(&world.start_location).unwrap().point;
    for location in world
        .map
        .locations
        .iter()
        .filter(|l| l.id != world.start_location)
    {
        let km = start.distance(location.point);
        // 오크 영토(`gray_borderlands`)는 정착지에서 멀리 둔다 (D-075): 시작에서 30 km 이상.
        let range = if location.region.0 == "gray_borderlands" {
            30.0..=100.0
        } else {
            10.0..=20.0
        };
        assert!(
            range.contains(&km),
            "{} 는 시작에서 {km:.1} km",
            location.id.0
        );
    }
    assert!(world.map.regions.iter().any(|r| r.contested), "분쟁 지역");
}

#[test]
fn 왕국_지역에만_kingdom_표시가_있다() {
    let world = static_world().unwrap();
    let kingdoms: Vec<_> = world.map.regions.iter().filter(|r| r.kingdom).collect();
    assert_eq!(kingdoms.len(), 1);
    assert_eq!(kingdoms[0].id.0, "arden_kingdom");
    let json = serde_json::to_value(&world.map.regions[0]).unwrap();
    assert_eq!(json["kingdom"], true);
}

#[test]
fn species_table_has_two_capturable_and_one_non_capturable() {
    let world = world();
    let capturable = world.species.iter().filter(|s| s.capturable).count();
    assert_eq!(capturable, 2);
    assert!(world.species.iter().any(|s| !s.capturable));
    assert!(
        world
            .species
            .iter()
            .all(|s| s.capturable || s.base_capture_rate == 0.0),
        "포획 불가 종의 기본률은 0"
    );
}

#[test]
fn character_has_fireball_with_mp_12_and_no_capture_tool() {
    let world = world();
    let fireball = world
        .skills
        .iter()
        .find(|s| s.id == SkillId::new("fireball"))
        .unwrap();
    assert_eq!(fireball.kind, SkillKind::Active { mp_cost: 12 });
    assert!(world.character.skills.contains(&fireball.id));
    assert!(world.items.iter().all(|i| !i.id.0.contains("capture")));
}

/// 정적 데이터·드롭표·시작 소지품이 참조하는 아이템 id 는 모두 카탈로그에 있어야 하고,
/// 이미 저장 월드에 남아 있을 수 있는 PHASE 1 id(`healing_herb`)도 풀려야 한다 (SRV-101).
#[test]
fn every_referenced_item_id_resolves_in_the_catalog() {
    let world = world();
    let known: HashSet<_> = world.items.iter().map(|i| &i.id).collect();
    let referenced = world
        .character
        .inventory
        .stacks
        .iter()
        .map(|s| &s.item)
        .chain(world.character.equipment.worn())
        .chain(
            world
                .drop_tables
                .iter()
                .flat_map(|t| t.entries.iter().map(|e| &e.item)),
        );
    for id in referenced {
        assert!(known.contains(id), "카탈로그에 없는 아이템 id: {}", id.0);
    }
    let herb = world
        .items
        .iter()
        .find(|i| i.id.0 == "healing_herb")
        .unwrap();
    assert!(herb.usable());
}

#[test]
fn json_roundtrip_preserves_the_world() {
    let world = world();
    let json = world.to_json().unwrap();
    assert_eq!(StaticWorld::from_json(&json).unwrap(), world);
}

#[test]
fn invalid_json_is_a_parse_error() {
    assert!(matches!(
        StaticWorld::from_json("{}"),
        Err(WorldError::Parse(_))
    ));
}

#[test]
fn broken_graph_is_rejected_by_the_world_loader() {
    let mut broken = world();
    broken
        .map
        .routes
        .retain(|r| r.id != RouteId::new("gate_east_road"));
    broken
        .map
        .routes
        .retain(|r| r.id != RouteId::new("east_road_gorge"));
    let json = broken.to_json().unwrap();
    assert!(matches!(
        StaticWorld::from_json(&json),
        Err(WorldError::Map(MapError::Unreachable(_)))
    ));
}

#[test]
fn dangling_references_are_rejected() {
    let mut world = world();
    world.map.locations[1].encounter_table = Some(EncounterTableId::new("nope"));
    assert!(matches!(
        world.validate(),
        Err(WorldError::UnknownReference {
            kind: "조우 테이블",
            ..
        })
    ));
    let mut world = self::world();
    world.character.skills.push(SkillId::new("nope"));
    assert!(matches!(
        world.validate(),
        Err(WorldError::UnknownReference { kind: "스킬", .. })
    ));
}

#[test]
fn duplicate_catalog_ids_and_inconsistent_character_are_rejected() {
    let mut world = world();
    world.species.push(world.species[0].clone());
    assert!(matches!(
        world.validate(),
        Err(WorldError::Duplicate { .. })
    ));
    let mut world = self::world();
    world.character.level = 9;
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidCharacter(_))
    ));
    let mut world = self::world();
    world.character.hp = world.character.stats.max_hp + 1;
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidCharacter(_))
    ));
}

#[test]
fn starting_position_must_be_a_node() {
    let mut world = world();
    world.character.position = Position::StoppedOnRoute {
        route: RouteId::new("r"),
        from: LocationId::new("a"),
        to: LocationId::new("b"),
        traveled_seconds: 0,
    };
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidCharacter(_))
    ));
}

#[test]
fn shops_stand_in_at_least_two_settlements_and_never_sell_rare_gear_below_value() {
    let world = world();
    assert!(world.shops.len() >= 2);
    for shop in &world.shops {
        assert!(!shop.stock.is_empty(), "{}", shop.id);
        for entry in &shop.stock {
            let def = world.items.iter().find(|i| i.id == entry.item).unwrap();
            assert!(entry.price >= def.value, "{}", entry.item.0);
        }
    }
}

#[test]
fn bad_shops_are_rejected() {
    let sell_rare = |world: &mut StaticWorld| {
        world.shops[0].stock.push(ShopEntry {
            item: ItemId::new("chieftain_greatsword"),
            price: 999,
        });
    };
    let mut world = self::world();
    sell_rare(&mut world);
    assert!(matches!(world.validate(), Err(WorldError::InvalidShop(_))));

    let mut world = self::world();
    world.shops[0].stock[0].price = 1;
    assert!(matches!(world.validate(), Err(WorldError::InvalidShop(_))));

    let mut world = self::world();
    world.shops[0].location = LocationId::new("north_forest");
    assert!(matches!(world.validate(), Err(WorldError::InvalidShop(_))));

    let mut world = self::world();
    world.shops[1].location = world.shops[0].location.clone();
    assert!(matches!(
        world.validate(),
        Err(WorldError::Duplicate { .. })
    ));
}

#[test]
fn trail_chains_have_three_waypoints_inside_the_map_and_start_near_a_monster_anchor() {
    let world = world();
    assert_eq!(world.trails.len(), 5);

    let mut broken = self::world();
    broken.trails[0].waypoints.pop();
    assert!(matches!(
        broken.validate(),
        Err(WorldError::InvalidTrail(_))
    ));

    let mut outside = self::world();
    outside.trails[1].waypoints[2].x = 150.0;
    assert!(matches!(
        outside.validate(),
        Err(WorldError::InvalidTrail(_))
    ));

    let mut far = self::world();
    far.trails[2].waypoints[0].x = 90.0;
    far.trails[2].waypoints[0].y = 90.0;
    assert!(matches!(far.validate(), Err(WorldError::InvalidTrail(_))));

    let mut twice = self::world();
    twice.trails[1].id = twice.trails[0].id.clone();
    assert!(matches!(
        twice.validate(),
        Err(WorldError::Duplicate { .. })
    ));
}

#[test]
fn the_five_dungeons_are_wired_to_hidden_places_and_trails() {
    let world = world();
    assert_eq!(world.dungeons.len(), 5);
    assert_eq!(world.hidden_locations.len(), 5);
    let mut levels: Vec<u32> = world.dungeons.iter().map(|d| d.recommended_level).collect();
    levels.sort_unstable();
    assert_eq!(levels, [2, 3, 5, 7, 9]);
    for dungeon in &world.dungeons {
        assert!((5..=8).contains(&dungeon.rooms.len()), "{}", dungeon.id.0);
        assert_eq!(dungeon.cooldown_game_seconds, 86_400);
    }
}

#[test]
fn broken_dungeon_graphs_are_rejected() {
    let broken = |edit: fn(&mut StaticWorld)| {
        let mut world = self::world();
        edit(&mut world);
        matches!(world.validate(), Err(WorldError::InvalidDungeon(_)))
    };
    // 방이 모자람
    assert!(broken(|w| {
        w.dungeons[0].rooms.truncate(4);
    }));
    // 막다른 방(보스로 이어지지 않음)
    assert!(broken(|w| {
        w.dungeons[0].edges.retain(|(from, _)| from.0 != "room_5");
    }));
    // 입구가 둘(들어오는 선이 없는 방이 둘)
    assert!(broken(|w| {
        w.dungeons[0].edges.retain(|(_, to)| to.0 != "room_3");
    }));
    // 순환
    assert!(broken(|w| {
        let first = w.dungeons[0].rooms[0].id.clone();
        let last = w.dungeons[0].rooms[4].id.clone();
        w.dungeons[0].edges.push((last, first));
    }));
    // 보스 방에 나가는 선
    assert!(broken(|w| {
        let boss = w.dungeons[0].boss_room.clone();
        let first = w.dungeons[0].rooms[1].id.clone();
        w.dungeons[0].edges.push((boss, first));
    }));
    // 분기점 없음
    assert!(broken(|w| {
        w.dungeons[0].edges.retain(|(_, to)| to.0 != "room_3");
        w.dungeons[0].edges.retain(|(from, _)| from.0 != "room_3");
        w.dungeons[0].rooms.retain(|r| r.id.0 != "room_3");
    }));
    // 숨은 장소 좌표가 지도 밖, 입구가 없는 장소, 몬스터 구성 누락
    assert!(broken(|w| w.hidden_locations[0].point.x = 500.0));
    assert!(broken(
        |w| w.dungeons[1].entrance = LocationId::new("nowhere")
    ));
    assert!(broken(|w| w.dungeons[0].rooms[0].monsters.clear()));
}

#[test]
fn the_builtin_world_has_taverns_with_generic_rolled_job_presets() {
    let world = static_world().unwrap();
    assert_eq!(world.taverns.len(), 2);
    for tavern in &world.taverns {
        let ids: Vec<_> = tavern.candidates.iter().map(|c| c.id.as_str()).collect();
        // 후보 이름·ID 가 직업을 드러내지 않고, 직업은 고용 때 굴린다 (가챠식).
        assert_eq!(ids, ["wanderer", "veteran"]);
        assert!(
            tavern
                .candidates
                .iter()
                .all(|c| c.rolled_job && c.job.is_none())
        );
    }
}

#[test]
fn a_tavern_with_a_zero_wage_or_a_missing_place_is_rejected() {
    let mut world = static_world().unwrap();
    world.taverns[0].candidates[0].wage = 0;
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidTavern(_))
    ));
    let mut world = static_world().unwrap();
    world.taverns[0].location = LocationId::new("nowhere");
    assert!(world.validate().is_err());
}

fn learn_conditions(id: &str) -> Vec<LearnCondition> {
    let world = world();
    let skill = world
        .skills
        .iter()
        .find(|s| s.id == SkillId::new(id))
        .unwrap();
    skill.learn.clone().unwrap().conditions
}

#[test]
fn every_skill_has_a_tier_and_the_basic_ones_are_the_six_starter_skills() {
    let world = world();
    let mut basic: Vec<&str> = world
        .skills
        .iter()
        .filter(|skill| skill.tier == SkillTier::Basic)
        .map(|skill| skill.id.0.as_str())
        .collect();
    basic.sort_unstable();
    assert_eq!(
        basic,
        [
            "aimed_shot",
            "fireball",
            "guard",
            "power_strike",
            "scouting",
            "taming"
        ]
    );
    let mut hidden: Vec<&str> = world
        .skills
        .iter()
        .filter(|skill| skill.tier == SkillTier::Hidden)
        .map(|skill| skill.id.0.as_str())
        .collect();
    hidden.sort_unstable();
    assert_eq!(
        hidden,
        [
            "field_medicine",
            "haggling",
            "iron_skin",
            "leadership",
            "tracking",
            "trade_sense"
        ]
    );
}

#[test]
fn an_unknown_tier_is_rejected_when_the_seed_is_read() {
    let text = r#"{"id":"x","name":"x","tier":"legendary","kind":{"type":"passive"}}"#;
    assert!(serde_json::from_str::<Skill>(text).is_err());
}

#[test]
fn basic_skill_conditions_are_eased_as_designed() {
    use LearnCondition::{
        DefeatUser, InRegion, NearDeath, RelatedMastery, StatAtLeast, SurvivedSkill,
    };
    let stat = |stat, min| StatAtLeast { stat, min };
    assert_eq!(
        learn_conditions("guard"),
        [NearDeath { hp_percent: 40 }, DefeatUser { times: 1 }]
    );
    assert_eq!(
        learn_conditions("power_strike"),
        [
            DefeatUser { times: 1 },
            RelatedMastery {
                skill: SkillId::new("guard"),
                level: 1
            }
        ]
    );
    assert_eq!(
        learn_conditions("fireball"),
        [SurvivedSkill { times: 2 }, stat(StatKind::MaxMp, 34)]
    );
    assert_eq!(
        learn_conditions("aimed_shot"),
        [SurvivedSkill { times: 2 }, stat(StatKind::Accuracy, 8)]
    );
    assert_eq!(
        learn_conditions("scouting"),
        [
            InRegion {
                region: RegionId::new("north_woods")
            },
            stat(StatKind::Accuracy, 7)
        ]
    );
    assert_eq!(
        learn_conditions("taming"),
        [
            InRegion {
                region: RegionId::new("north_woods")
            },
            DefeatUser { times: 1 }
        ]
    );
}

#[test]
fn hidden_skill_conditions_stay_as_they_were() {
    use LearnCondition::{InRegion, NearDeath, RelatedMastery, StatAtLeast};
    let stat = |stat, min| StatAtLeast { stat, min };
    assert_eq!(
        learn_conditions("iron_skin"),
        [NearDeath { hp_percent: 25 }, stat(StatKind::Defense, 10)]
    );
    assert_eq!(
        learn_conditions("field_medicine"),
        [NearDeath { hp_percent: 15 }, stat(StatKind::MaxHp, 90)]
    );
    assert_eq!(
        learn_conditions("tracking"),
        [
            RelatedMastery {
                skill: SkillId::new("scouting"),
                level: 2
            },
            InRegion {
                region: RegionId::new("gray_borderlands")
            }
        ]
    );
    assert_eq!(
        learn_conditions("leadership"),
        [RelatedMastery {
            skill: SkillId::new("taming"),
            level: 2
        }]
    );
    assert_eq!(
        learn_conditions("trade_sense"),
        [
            InRegion {
                region: RegionId::new("east_trade_region")
            },
            stat(StatKind::Evasion, 8)
        ]
    );
    assert_eq!(
        learn_conditions("haggling"),
        [RelatedMastery {
            skill: SkillId::new("trade_sense"),
            level: 2
        }]
    );
}

#[test]
fn every_tavern_preset_job_must_exist_and_be_tier_1() {
    let mut world = static_world().unwrap();
    world.taverns[0].candidates[0].job = Some("nowhere".into());
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidTavern(_))
    ));
    let mut world = static_world().unwrap();
    world.taverns[0].candidates[0].job = Some("sword_2".into());
    assert!(matches!(
        world.validate(),
        Err(WorldError::InvalidTavern(_))
    ));
}

#[test]
fn the_unit_job_table_is_four_complete_lines_of_three_tiers() {
    let world = static_world().unwrap();
    assert_eq!(world.unit_jobs.len(), 12);
    for line in [
        JobLine::Sword,
        JobLine::Shield,
        JobLine::Scout,
        JobLine::Magic,
    ] {
        let mut chain: Vec<&UnitJobDef> =
            world.unit_jobs.iter().filter(|j| j.line == line).collect();
        chain.sort_by_key(|job| job.tier);
        assert_eq!(chain.iter().map(|j| j.tier).collect::<Vec<_>>(), [1, 2, 3]);
        for pair in chain.windows(2) {
            assert_eq!(pair[0].promote_to.as_deref(), Some(pair[1].id.as_str()));
            // 승급하면 모든 스탯의 기본값과 성장이 줄지 않고, 단계 성장 배율은 ×1.15/×1.3 이다.
            assert!(pair[1].base.strength >= pair[0].base.strength);
            assert!(pair[1].base.vitality >= pair[0].base.vitality);
            assert!(pair[1].base.agility >= pair[0].base.agility);
            assert!(pair[1].base.intellect >= pair[0].base.intellect);
        }
        let (t1, t2, t3) = (chain[0], chain[1], chain[2]);
        for stat in [StatId::Str, StatId::Vit, StatId::Agi, StatId::Int] {
            assert_eq!(
                t2.growth.get(stat),
                t1.growth.get(stat) * 115 / 100,
                "{line:?} {stat:?}"
            );
            assert_eq!(
                t3.growth.get(stat),
                t1.growth.get(stat) * 130 / 100,
                "{line:?} {stat:?}"
            );
        }
        assert_eq!((t1.min_level, t2.min_level, t3.min_level), (100, 400, 0));
        // D-147: 승전·근속은 모든 라인이 같고 주특기만 라인마다 다르다. 보스 동행은 최종 단계로 가는 행만 요구한다.
        assert_eq!((t1.min_wins, t2.min_wins, t3.min_wins), (150, 6_000, 0));
        assert_eq!((t1.min_service_days, t2.min_service_days), (20, 200));
        assert_eq!(
            (t1.needs_boss, t2.needs_boss, t3.needs_boss),
            (false, true, false)
        );
        assert_eq!((t1.cost, t2.cost, t3.cost), (0, 0, 0));
        assert!(t3.promote_to.is_none());
    }
}

#[test]
fn rarity_decides_the_final_tier_of_every_line() {
    let world = static_world().unwrap();
    for start in world.unit_jobs.iter().filter(|job| job.tier == 1) {
        for rarity in UnitRarity::ALL {
            let mut job = start;
            while let Some(next) = job
                .promote_to
                .as_deref()
                .and_then(|id| unit_job(&world.unit_jobs, id))
            {
                if job.tier >= rarity.max_tier() {
                    break;
                }
                job = next;
            }
            let expected = if rarity == UnitRarity::Common { 2 } else { 3 };
            assert_eq!(job.tier, expected, "{} {rarity:?}", start.id);
        }
    }
}

#[test]
fn a_broken_unit_job_chain_is_rejected() {
    let broken = |edit: fn(&mut StaticWorld)| {
        let mut world = static_world().unwrap();
        edit(&mut world);
        matches!(
            world.validate(),
            Err(WorldError::InvalidUnitJob(_) | WorldError::Duplicate { .. })
        )
    };
    assert!(broken(|w| w.unit_jobs[1].id = w.unit_jobs[0].id.clone()));
    assert!(broken(
        |w| w.unit_jobs[0].promote_to = Some("nowhere".into())
    ));
    assert!(broken(
        |w| w.unit_jobs[0].promote_to = Some("shield_2".into())
    ));
    assert!(broken(
        |w| w.unit_jobs[0].promote_to = Some("sword_3".into())
    ));
    assert!(broken(|w| w.unit_jobs[0].tier = 4));
    assert!(broken(|w| w.unit_jobs[0].timidity = 101));
    assert!(broken(|w| w.unit_jobs[0].min_level = 0));
    assert!(broken(|w| w.unit_jobs[0].min_level = MAX_LEVEL + 1));
    assert!(broken(|w| w.unit_jobs[0].min_wins = 0));
    assert!(broken(|w| w.unit_jobs[0].min_service_days = 0));
    assert!(broken(|w| w.unit_jobs[0].line_count = 0));
    assert!(broken(|w| w.unit_jobs[0].cost = 600));
    assert!(broken(|w| w.unit_jobs[0].needs_boss = true));
    assert!(broken(|w| w.unit_jobs[1].needs_boss = false));
    assert!(broken(
        |w| w.unit_jobs[2].promote_to = Some("sword_1".into())
    ));
    assert!(broken(|w| w.unit_jobs[2].cost = 10));
    assert!(broken(|w| w.unit_jobs[2].min_wins = 1));
}

#[test]
fn the_training_table_has_one_row_per_source_with_sane_thresholds_and_known_places() {
    use crate::character::{TrainingSource, training_def};
    let mut w = world();
    assert_eq!(w.training.len(), TrainingSource::ALL.len());
    let melee = training_def(&w.training, TrainingSource::DummyMelee).unwrap();
    assert_eq!(
        (melee.stat, melee.threshold, melee.unit()),
        (StatId::Str, 100, 3_600)
    );
    w.validate().unwrap();
    // 출처 행이 빠지면 거절한다.
    let mut missing = w.clone();
    missing.training.pop();
    assert!(matches!(
        missing.validate(),
        Err(WorldError::InvalidTraining(_))
    ));
    // 임계 0·막대 크기 초과, 지도에 없는 장소 제한도 거절한다.
    let mut zero = w.clone();
    zero.training[0].threshold = 0;
    assert!(matches!(
        zero.validate(),
        Err(WorldError::InvalidTraining(_))
    ));
    let mut place = w.clone();
    place.training[0].locations = vec!["nowhere".into()];
    assert!(matches!(
        place.validate(),
        Err(WorldError::InvalidTraining(_))
    ));
    // 장소 제한이 있으면 그 장소에서만 열린다.
    w.training[0].locations = vec![w.start_location.0.clone()];
    w.validate().unwrap();
    assert!(w.training[0].open_at(&w.start_location.0));
    assert!(!w.training[0].open_at("elsewhere"));
}

#[test]
fn the_training_stages_name_settlements_and_a_sane_level_band() {
    let w = world();
    assert_eq!(w.training_stages.len(), 1);
    let kingdom = &w.training_stages[0];
    assert_eq!(
        (kingdom.id.as_str(), kingdom.level_min, kingdom.level_max),
        ("kingdom", 1, 20)
    );
    assert!(kingdom.is_open("gate", 1) && kingdom.is_open("gate", 20));
    assert!(!kingdom.is_open("gate", 21) && !kingdom.is_open("arden_farm", 5));
    let broken = |edit: fn(&mut StaticWorld)| {
        let mut copy = w.clone();
        edit(&mut copy);
        matches!(copy.validate(), Err(WorldError::InvalidTraining(_)))
    };
    assert!(broken(
        |w| w.training_stages[0].locations = vec!["nowhere".into()]
    ));
    assert!(broken(|w| w.training_stages[0].locations.clear()));
    assert!(broken(|w| w.training_stages[0].level_min = 21));
    assert!(broken(|w| w.training_stages[0].level_min = 0));
    assert!(broken(|w| w.training_stages[0].level_max = MAX_LEVEL + 1));
    assert!(broken(|w| w.training_stages[0].point_cap = 0));
    assert!(broken(|w| w.training_stages[0].daily_cap = 0));
    assert!(broken(|w| w.training_stages[0].hits_per_point = 0));
    assert!(broken(
        |w| w.training_stages[0].affinity.npc = "nobody".into()
    ));
    assert!(broken(|w| w.training_stages[0].affinity.hits_per_point = 0));
    assert!(broken(|w| w.training_stages[0].affinity.job_day_cap = 1));
    let mut duplicate = w.clone();
    duplicate.training_stages.push(kingdom.clone());
    assert!(matches!(
        duplicate.validate(),
        Err(WorldError::Duplicate { .. })
    ));
}

#[test]
fn unit_job_timidity_comes_from_the_seed_with_the_values_it_had_as_constants() {
    let world = world();
    for (line, want) in [
        (JobLine::Sword, 30),
        (JobLine::Shield, 20),
        (JobLine::Scout, 50),
        (JobLine::Magic, 60),
    ] {
        let rows: Vec<_> = world.unit_jobs.iter().filter(|j| j.line == line).collect();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|job| job.timidity == want), "{line:?}");
    }
}

#[test]
fn the_scene_table_names_candidates_for_every_terrain_and_validates_rows() {
    let w = world();
    for terrain in Terrain::ALL {
        assert!(
            w.scenes
                .iter()
                .any(|rule| rule.usage == SceneUse::Scene && rule.terrain == Some(terrain)),
            "{terrain:?} 장면 행이 없다"
        );
    }
    let broken = |edit: fn(&mut StaticWorld)| {
        let mut copy = w.clone();
        edit(&mut copy);
        matches!(copy.validate(), Err(WorldError::InvalidScene(_)))
    };
    assert!(broken(|w| w.scenes[0].art.clear()));
    assert!(broken(|w| w.scenes[0].art = vec!["Bad Name".into()]));
    assert!(broken(
        |w| w.scenes[0].art = vec!["a_01".into(), "a_01".into()]
    ));
    assert!(broken(|w| w.scenes[0].region = Some("nowhere".into())));
    let mut duplicate = w.clone();
    duplicate.scenes.push(w.scenes[0].clone());
    assert!(matches!(
        duplicate.validate(),
        Err(WorldError::Duplicate { .. })
    ));
}
