//! 정적 MVP 월드: 지도, 시작 캐릭터·부대, 몬스터 종 표. JSON 에서 읽어 검증한다.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::character::{Character, Skill, level_for_exp};
use crate::ids::{ItemId, LocationId, MonsterSpeciesId, SkillId};
use crate::item::Item;
use crate::map::{GameMap, MapError};
use crate::monster::{EncounterTable, MonsterSpecies};
use crate::time::{GameTime, Position};
use crate::unit::{Army, UnitKind};

/// 내장 정적 월드 데이터 (이름·수치는 모두 가칭이다).
const STATIC_WORLD_JSON: &str = include_str!("../data/static_world.json");

/// 정적 월드 로딩·검증 실패.
#[derive(Debug, Error)]
pub enum WorldError {
    #[error("정적 월드 JSON 을 읽을 수 없다: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("지도 검증 실패: {0}")]
    Map(#[from] MapError),
    #[error("{kind} ID 중복: {id}")]
    Duplicate { kind: &'static str, id: String },
    #[error("존재하지 않는 {kind} 참조: {id}")]
    UnknownReference { kind: &'static str, id: String },
    #[error("시작 캐릭터가 올바르지 않다: {0}")]
    InvalidCharacter(&'static str),
}

/// 새 월드가 시작할 때의 전체 상태.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaticWorld {
    /// 데이터가 가칭·가설임을 밝히는 주석.
    pub note: String,
    pub map: GameMap,
    /// 시작 위치 (성문). 패배 시 후송지이기도 하다.
    pub start_location: LocationId,
    pub start_time: GameTime,
    pub character: Character,
    pub army: Army,
    pub species: Vec<MonsterSpecies>,
    pub encounter_tables: Vec<EncounterTable>,
    pub skills: Vec<Skill>,
    pub items: Vec<Item>,
}

impl StaticWorld {
    /// JSON 에서 읽고 전체를 검증한다.
    ///
    /// # Errors
    /// 파싱 실패나 데이터 불일치를 `WorldError` 로 돌려준다.
    pub fn from_json(json: &str) -> Result<StaticWorld, WorldError> {
        let world: StaticWorld = serde_json::from_str(json)?;
        world.validate()?;
        Ok(world)
    }

    /// 직렬화한 JSON. `from_json` 으로 다시 읽을 수 있다.
    ///
    /// # Errors
    /// 직렬화에 실패하면 `WorldError::Parse`.
    pub fn to_json(&self) -> Result<String, WorldError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// 데이터 일관성을 검사한다: 지도 그래프, ID 중복, 참조, 시작 캐릭터.
    ///
    /// # Errors
    /// 처음 발견한 문제를 돌려준다.
    pub fn validate(&self) -> Result<(), WorldError> {
        self.map.validate(&self.start_location)?;
        self.validate_catalogs()?;
        self.validate_references()?;
        self.validate_character()
    }

    fn validate_catalogs(&self) -> Result<(), WorldError> {
        ensure_unique("몬스터 종", self.species.iter().map(|s| &s.id.0))?;
        ensure_unique("조우 테이블", self.encounter_tables.iter().map(|t| &t.id.0))?;
        ensure_unique("스킬", self.skills.iter().map(|s| &s.id.0))?;
        ensure_unique("아이템", self.items.iter().map(|i| &i.id.0))
    }

    fn validate_references(&self) -> Result<(), WorldError> {
        for location in &self.map.locations {
            let Some(table) = &location.encounter_table else {
                continue;
            };
            if !self.encounter_tables.iter().any(|t| &t.id == table) {
                return Err(unknown("조우 테이블", &table.0));
            }
        }
        for entry in self.encounter_tables.iter().flat_map(|t| &t.entries) {
            self.require_species(&entry.species)?;
        }
        for unit in self.army.units() {
            if let UnitKind::CapturedMonster { species } = &unit.kind {
                self.require_species(species)?;
            }
        }
        for skill in &self.character.skills {
            self.require_skill(skill)?;
        }
        for stack in &self.character.inventory.stacks {
            self.require_item(&stack.item)?;
        }
        Ok(())
    }

    fn validate_character(&self) -> Result<(), WorldError> {
        let character = &self.character;
        match &character.position {
            Position::AtNode { location } if self.map.location(location).is_some() => {}
            Position::AtNode { location } => return Err(unknown("장소", &location.0)),
            Position::OnRoute { .. } => {
                return Err(WorldError::InvalidCharacter("시작은 노드 위여야 한다"));
            }
        }
        if level_for_exp(character.exp) != character.level {
            return Err(WorldError::InvalidCharacter("레벨이 경험치와 맞지 않는다"));
        }
        if character.hp > character.stats.max_hp || character.mp > character.stats.max_mp {
            return Err(WorldError::InvalidCharacter("HP/MP 가 최대치를 넘는다"));
        }
        Ok(())
    }

    fn require_species(&self, id: &MonsterSpeciesId) -> Result<(), WorldError> {
        if self.species.iter().any(|s| &s.id == id) {
            Ok(())
        } else {
            Err(unknown("몬스터 종", &id.0))
        }
    }

    fn require_skill(&self, id: &SkillId) -> Result<(), WorldError> {
        if self.skills.iter().any(|s| &s.id == id) {
            Ok(())
        } else {
            Err(unknown("스킬", &id.0))
        }
    }

    fn require_item(&self, id: &ItemId) -> Result<(), WorldError> {
        if self.items.iter().any(|i| &i.id == id) {
            Ok(())
        } else {
            Err(unknown("아이템", &id.0))
        }
    }
}

/// 내장 정적 MVP 월드를 읽어 검증해 돌려준다.
///
/// # Errors
/// 내장 데이터가 깨졌을 때 (테스트가 막는다) `WorldError`.
pub fn static_world() -> Result<StaticWorld, WorldError> {
    StaticWorld::from_json(STATIC_WORLD_JSON)
}

fn ensure_unique<'a>(
    kind: &'static str,
    ids: impl Iterator<Item = &'a String>,
) -> Result<(), WorldError> {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(WorldError::Duplicate {
                kind,
                id: id.clone(),
            });
        }
    }
    Ok(())
}

fn unknown(kind: &'static str, id: &str) -> WorldError {
    WorldError::UnknownReference {
        kind,
        id: id.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::{SkillKind, exp_for_level};
    use crate::ids::{EncounterTableId, RouteId};
    use crate::time::CalendarTime;

    fn world() -> StaticWorld {
        static_world().unwrap()
    }

    #[test]
    fn starting_state_matches_the_ui_mockup_except_for_the_army() {
        let world = world();
        let hero = &world.character;
        assert_eq!((hero.name.as_str(), hero.level), ("레온", 4));
        assert_eq!((hero.hp, hero.stats.max_hp), (82, 100));
        assert_eq!((hero.mp, hero.stats.max_mp), (30, 40));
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
    fn map_is_phase0_sized_with_gate_to_north_forest_in_30_minutes() {
        let world = world();
        assert!((3..=5).contains(&world.map.regions.len()));
        assert!((5..=6).contains(&world.map.locations.len()));
        let from = LocationId::new("gate");
        let to = LocationId::new("north_forest");
        let (route, _) = world
            .map
            .neighbors(&from)
            .find(|(_, end)| **end == to)
            .unwrap();
        assert_eq!(route.duration_minutes, 30);
        assert!(world.map.regions.iter().any(|r| r.contested), "분쟁 지역");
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
}
