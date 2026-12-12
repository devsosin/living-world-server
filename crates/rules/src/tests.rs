//! 규칙 테스트가 같이 쓰는 작은 지도·캐릭터 (a - b - c 일직선, b-c 는 차단 가능).

use living_world_domain::EntityId;
use living_world_domain::character::{Character, Job};
use living_world_domain::ids::{EncounterTableId, LocationId, RegionId, RouteId};
use living_world_domain::item::Inventory;
use living_world_domain::map::{
    GameMap, Location, LocationKind, MapPoint, Region, Route, TerrainGrid,
};
use living_world_domain::stats::Stats;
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

fn route(id: &str, a: &str, b: &str, minutes: u32, blocked: bool) -> Route {
    Route {
        id: RouteId::new(id),
        a: loc(a),
        b: loc(b),
        distance_km: 1,
        duration_minutes: minutes,
        danger: 3,
        blocked,
    }
}

/// a(0) -30분- b(10, 위험 3) -30분(차단)- c(20).
pub fn line_map() -> GameMap {
    GameMap {
        regions: vec![Region {
            id: RegionId::new("r"),
            name: "r".to_string(),
            danger: 1,
            contested: false,
            area: vec![],
        }],
        locations: vec![
            location("a", 0.0, 1, None),
            location("b", 10.0, 3, Some("woods")),
            location("c", 20.0, 2, None),
        ],
        routes: vec![
            route("ab", "a", "b", 30, false),
            route("bc", "b", "c", 30, true),
        ],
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
        stats: Stats {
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
    }
}
