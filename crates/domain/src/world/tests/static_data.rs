use std::collections::HashSet;

use super::*;
use crate::character::{LearnCondition, Skill, SkillKind, SkillTier, StatKind, exp_for_level};
use crate::ids::{EncounterTableId, ItemId, LocationId, RegionId, RouteId, SkillId};
use crate::item::ShopEntry;
use crate::map::MapError;
use crate::time::{CalendarTime, Position};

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
fn the_builtin_world_has_taverns_with_three_presets_each() {
    let world = static_world().unwrap();
    assert_eq!(world.taverns.len(), 2);
    for tavern in &world.taverns {
        let ids: Vec<_> = tavern.candidates.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["shield_soldier", "raider", "scout"]);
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
