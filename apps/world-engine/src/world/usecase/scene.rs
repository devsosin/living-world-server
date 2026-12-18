//! 장면·주변 항목의 그림 이름 (design/30 1절): 장면 표(시드)에서 상황에 맞는 이름만 골라 보낸다.

use living_world_domain::ids::RoomId;
use living_world_domain::map::{GameMap, MapPoint, Terrain};
use living_world_domain::time::{DayPhase, GameTime, Position};
use living_world_domain::world::{Dungeon, SceneDepth, SceneUse};
use living_world_protocol::{NearbyKind, SceneView};
use living_world_rules::scene::{SceneSituation, pick_art};

use super::nearby::character_point;
use super::upkeep::SECONDS_PER_DAY;
use crate::world::types::WorldState;

/// 던전 런 중일 때 장소 종류 조건에 쓰는 이름.
const DUNGEON_KIND: &str = "dungeon";

/// 주변 항목의 그림 고르기: 캐릭터 둘레 상황(지형·시간대·날)을 한 번만 계산해 항목마다 쓴다.
pub(super) struct NearbyArt<'a> {
    state: &'a WorldState,
    terrain: Terrain,
    period: DayPhase,
    day: u64,
}

impl<'a> NearbyArt<'a> {
    /// `now` 의 캐릭터 둘레 상황 (한 목록에서 한 번만 계산한다).
    pub(super) fn new(state: &'a WorldState, now: GameTime) -> NearbyArt<'a> {
        let terrain = character_point(state, now)
            .map_or(Terrain::Plain, |point| terrain_at(&state.map, point));
        NearbyArt {
            state,
            terrain,
            period: DayPhase::at(now),
            day: now.0 / SECONDS_PER_DAY,
        }
    }

    /// 항목 `id`(종류 `kind`)의 그림. 표에 맞는 행이 없으면 `None`.
    pub(super) fn pick(&self, kind: NearbyKind, id: &str) -> Option<String> {
        let situation = SceneSituation {
            usage: SceneUse::Nearby,
            kind: Some(kind.as_str()),
            terrain: Some(self.terrain),
            region: None,
            period: Some(self.period),
            depth: None,
        };
        pick_art(
            &self.state.catalog.scenes,
            &situation,
            self.state.world_seed,
            id,
            self.day,
        )
        .map(str::to_owned)
    }
}

fn terrain_at(map: &GameMap, point: MapPoint) -> Terrain {
    map.terrain.terrain_at(point).unwrap_or(Terrain::Plain)
}

/// 캐릭터가 선 곳의 장소 조건: 던전 런 중이면 던전과 깊이 단계, 아니면 노드의 종류·지역.
struct Place<'a> {
    kind: Option<&'a str>,
    region: Option<&'a str>,
    depth: Option<SceneDepth>,
    /// 해시 키: 장소 ID (노드 밖이면 빈 문자열).
    key: &'a str,
}

impl<'a> Place<'a> {
    fn of(state: &'a WorldState) -> Place<'a> {
        let node = match &state.character.position {
            Position::AtNode { location } => state.map.location(location),
            _ => None,
        };
        let (region, key) = node.map_or((None, ""), |node| {
            (Some(node.region.0.as_str()), node.id.0.as_str())
        });
        if let Some(dungeon) = running_dungeon(state) {
            let current = state
                .character
                .dungeon_run
                .as_ref()
                .map(|run| &run.current_room);
            return Place {
                kind: Some(DUNGEON_KIND),
                region,
                depth: current.map(|room| depth_of(dungeon, room)),
                key: dungeon.id.0.as_str(),
            };
        }
        Place {
            kind: node.map(|node| node.kind.as_str()),
            region,
            depth: None,
            key,
        }
    }
}

fn running_dungeon(state: &WorldState) -> Option<&Dungeon> {
    let id = &state.character.dungeon_run.as_ref()?.dungeon;
    state
        .catalog
        .dungeons
        .iter()
        .find(|dungeon| &dungeon.id == id)
}

fn depth_of(dungeon: &Dungeon, room: &RoomId) -> SceneDepth {
    if *room == dungeon.boss_room {
        SceneDepth::Boss
    } else if *room == dungeon.entrance_room().id {
        SceneDepth::Entrance
    } else {
        SceneDepth::Inner
    }
}

/// 스냅샷 `scene`: 지금 선 곳에 맞는 배경. 표에 맞는 행이 없거나 위치를 알 수 없으면 `None`.
pub(super) fn view(state: &WorldState, now: GameTime) -> Option<SceneView> {
    let point = character_point(state, now)?;
    let place = Place::of(state);
    let situation = SceneSituation {
        usage: SceneUse::Scene,
        kind: place.kind,
        terrain: Some(terrain_at(&state.map, point)),
        region: place.region,
        period: Some(DayPhase::at(now)),
        depth: place.depth,
    };
    let art = pick_art(
        &state.catalog.scenes,
        &situation,
        state.world_seed,
        place.key,
        now.0 / SECONDS_PER_DAY,
    )?;
    Some(SceneView {
        art: art.to_owned(),
    })
}
