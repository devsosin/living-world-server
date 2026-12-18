//! 규칙 테스트가 같이 쓰는 작은 지도·캐릭터 (a - b - c 일직선, b-c 는 차단 가능).

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::{Character, Job, Leadership};
use living_world_domain::ids::{EncounterTableId, LocationId, RegionId, RouteId};
use living_world_domain::item::{Equipment, Inventory};
use living_world_domain::map::{
    GameMap, Location, LocationKind, MapPoint, Region, Route, TerrainGrid,
};
use living_world_domain::quest::QuestLog;
use living_world_domain::time::Position;

pub fn loc(id: &str) -> LocationId {
    LocationId::new(id)
}

fn location(id: &str, x: f64, danger: u8, table: Option<&str>) -> Location {
    Location {
        id: loc(id),
        name: id.to_string(),
        region: RegionId::new("r"),
        kind: LocationKind::Wilderness,
        danger,
        encounter_table: table.map(EncounterTableId::new),
        point: MapPoint { x, y: 0.0 },
    }
}

fn route(id: &str, a: &str, b: &str, blocked: bool) -> Route {
    Route {
        id: RouteId::new(id),
        a: loc(a),
        b: loc(b),
        danger: 3,
        blocked,
    }
}

/// a(0) -2 km(걸어서 30분)- b(2, 위험 3) -2 km(차단)- c(4). 좌표가 거리의 기준이다.
pub fn line_map() -> GameMap {
    GameMap {
        regions: vec![Region {
            id: RegionId::new("r"),
            name: "r".to_string(),
            danger: 1,
            contested: false,
            kingdom: false,
            area: vec![],
        }],
        locations: vec![
            location("a", 0.0, 1, None),
            location("b", 2.0, 3, Some("woods")),
            location("c", 4.0, 2, None),
        ],
        routes: vec![route("ab", "a", "b", false), route("bc", "b", "c", true)],
        terrain: TerrainGrid::plain(),
    }
}

pub fn character_at(location: &str) -> Character {
    Character {
        id: EntityId(1),
        name: "tester".to_string(),
        job: Job::Adventurer,
        level: 1,
        exp: 0,
        hp: 50,
        mp: 10,
        stats: Attributes {
            max_hp: 70,
            max_mp: 22,
            attack: 8,
            defense: 4,
            accuracy: 5,
            evasion: 3,
        },
        gold: 0,
        food: 0,
        taming: 0,
        position: Position::AtNode {
            location: loc(location),
        },
        skills: Vec::new(),
        inventory: Inventory::default(),
        skill_progress: Vec::new(),
        learn_counters: Vec::new(),
        weapon_proficiency: Vec::new(),
        discovery_counters: Default::default(),
        passives: Default::default(),
        training: Default::default(),
        hidden: Vec::new(),
        leadership: Leadership::default(),
        affinity: Vec::new(),
        trail_progress: Vec::new(),
        exploration: Default::default(),
        special_offers: Vec::new(),
        dungeon_run: None,
        dungeon_cooldowns: Vec::new(),
        boss_kills: Vec::new(),
        discovered_places: Vec::new(),
        equipment: Equipment::default(),
        starting_weapon_chosen: false,
        allocated: Default::default(),
        trained: Default::default(),
        unspent_points: 0,
        class_base: None,
        completed_events: Vec::new(),
        quests: QuestLog::default(),
        stamina: None,
    }
}
