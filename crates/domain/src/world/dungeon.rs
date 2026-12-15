//! 던전·숨은 장소 정적 데이터와 검증 (design/22, D-030 A·D-031 A). 런 상태는 `character::DungeonRun`.

use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

use super::errors::WorldError;
use super::types::StaticWorld;
use super::validate::ensure_unique;
use crate::ids::{DungeonId, ItemId, LocationId, MonsterSpeciesId, RoomId};
use crate::item::DropEntry;
use crate::map::MapPoint;

/// 방 수 범위 (입구 방과 보스 방 포함).
pub const ROOM_COUNT: RangeInclusive<usize> = 5..=8;

/// 분기점(나가는 선택지가 둘 이상인 방) 수 범위.
pub const BRANCH_COUNT: RangeInclusive<usize> = 1..=2;

/// 클리어 쿨다운 기본값: 게임 1일.
pub const DEFAULT_COOLDOWN_SECONDS: u64 = 86_400;

/// 방 서술 길이 상한 (글자 수).
const MAX_ROOM_TEXT_CHARS: usize = 120;

/// 지도에 보이지 않는 장소: 흔적 체인을 따라가 발견한다 (D-031). 발견 기록은 캐릭터별이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HiddenLocation {
    pub id: LocationId,
    pub name: String,
    pub point: MapPoint,
}

/// 방 종류 (design/22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    Combat,
    Treasure,
    Trap,
    Rest,
    Boss,
}

/// 던전 방. 전투·보스 방은 고정 몬스터 구성(`monsters`, 보스 방은 첫 항목이 보스)을 가진다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub id: RoomId,
    pub kind: RoomKind,
    /// 서버 템플릿 서술 (방에 들어설 때).
    pub text: String,
    #[serde(default)]
    pub monsters: Vec<MonsterSpeciesId>,
}

/// 보물·함정 방의 드롭 굴림.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonLoot {
    pub rolls: u32,
    /// 아무것도 나오지 않는 가중치.
    #[serde(default)]
    pub nothing: u32,
    pub entries: Vec<DropEntry>,
}

/// 던전 보상: 보물·함정 방 굴림, 보스 확정 장비와 큰 경험치.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonRewards {
    pub loot: DungeonLoot,
    pub boss_item: ItemId,
    pub boss_exp: u64,
}

/// 던전 정의: 방 5~8개 그래프, 앞으로만 간다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dungeon {
    pub id: DungeonId,
    pub name: String,
    /// 입구가 되는 숨은 장소.
    pub entrance: LocationId,
    pub recommended_level: u32,
    /// 첫 방(입구 방)이 맨 앞이다.
    pub rooms: Vec<Room>,
    /// 방향 있는 선: `(from, to)`.
    pub edges: Vec<(RoomId, RoomId)>,
    pub boss_room: RoomId,
    pub reward_table: DungeonRewards,
    #[serde(default = "default_cooldown")]
    pub cooldown_game_seconds: u64,
}

impl Dungeon {
    pub fn room(&self, id: &RoomId) -> Option<&Room> {
        self.rooms.iter().find(|room| &room.id == id)
    }

    /// 입구 방(첫 방).
    pub fn entrance_room(&self) -> &Room {
        &self.rooms[0]
    }

    /// `from` 에서 갈 수 있는 다음 방들 (선언 순서).
    pub fn next_rooms(&self, from: &RoomId) -> Vec<&Room> {
        self.edges
            .iter()
            .filter(|(a, _)| a == from)
            .filter_map(|(_, b)| self.room(b))
            .collect()
    }

    /// 그래프 검증: 방 수·ID·종류별 구성, 입구 방 하나, 앞으로만(순환 없음), 모든 방이 입구에서 닿고 보스에 닿는다.
    pub(super) fn validate_graph(&self) -> Result<(), String> {
        if !ROOM_COUNT.contains(&self.rooms.len()) {
            return Err("방은 5~8개여야 한다".into());
        }
        let ids: HashSet<&RoomId> = self.rooms.iter().map(|r| &r.id).collect();
        if ids.len() != self.rooms.len() {
            return Err("방 ID 가 겹친다".into());
        }
        for room in &self.rooms {
            let fights = matches!(room.kind, RoomKind::Combat | RoomKind::Boss);
            if fights == room.monsters.is_empty() {
                return Err(format!(
                    "{}: 몬스터 구성이 방 종류와 맞지 않는다",
                    room.id.0
                ));
            }
            if room.text.is_empty() || room.text.chars().count() > MAX_ROOM_TEXT_CHARS {
                return Err(format!("{}: 서술 길이가 올바르지 않다", room.id.0));
            }
        }
        let bosses: Vec<&Room> = self
            .rooms
            .iter()
            .filter(|r| r.kind == RoomKind::Boss)
            .collect();
        if bosses.len() != 1 || bosses[0].id != self.boss_room {
            return Err("보스 방은 boss_room 하나여야 한다".into());
        }
        let mut forward: HashMap<&RoomId, Vec<&RoomId>> = HashMap::new();
        let mut incoming: HashMap<&RoomId, usize> = HashMap::new();
        for (from, to) in &self.edges {
            if !ids.contains(from) || !ids.contains(to) || from == to {
                return Err(format!("선 {} → {} 이 올바르지 않다", from.0, to.0));
            }
            forward.entry(from).or_default().push(to);
            *incoming.entry(to).or_default() += 1;
        }
        let entrance = &self.rooms[0].id;
        let roots: Vec<&&RoomId> = ids
            .iter()
            .filter(|id| !incoming.contains_key(**id))
            .collect();
        if roots.len() != 1 || *roots[0] != entrance {
            return Err("입구 방은 첫 방 하나뿐이어야 한다 (들어오는 선이 없는 방)".into());
        }
        if forward.contains_key(&self.boss_room) {
            return Err("보스 방은 마지막이어야 한다".into());
        }
        let branches = forward.values().filter(|next| next.len() > 1).count();
        if !BRANCH_COUNT.contains(&branches) {
            return Err("분기점은 1~2곳이어야 한다".into());
        }
        // 순환 없음 + 모든 방이 입구에서 닿음: 입구에서 위상순으로 훑는다 (들어오는 선을 하나씩 지운다).
        let mut remaining = incoming.clone();
        let mut queue = vec![entrance];
        let mut visited = 0;
        while let Some(room) = queue.pop() {
            visited += 1;
            for next in forward.get(room).into_iter().flatten() {
                let left = remaining.get_mut(next).expect("들어오는 선이 있다");
                *left -= 1;
                if *left == 0 {
                    queue.push(next);
                }
            }
        }
        if visited != self.rooms.len() {
            return Err("순환이 있거나 입구에서 닿지 않는 방이 있다".into());
        }
        // 모든 방이 보스에 닿는다: 막다른 방(보스가 아닌데 나가는 선이 없음)이 없으면 충분하다.
        if let Some(dead) = self
            .rooms
            .iter()
            .find(|r| r.id != self.boss_room && !forward.contains_key(&r.id))
        {
            return Err(format!("{} 에서 보스 방으로 이어지지 않는다", dead.id.0));
        }
        Ok(())
    }
}

impl StaticWorld {
    /// 숨은 장소·던전·체인 연결: ID 중복 없음, 좌표가 지도 안, 입구는 숨은 장소 하나씩, 참조(몬스터·아이템) 존재,
    /// 흔적 체인의 목적지가 숨은 장소.
    pub(super) fn validate_dungeons(&self) -> Result<(), WorldError> {
        ensure_unique("숨은 장소", self.hidden_locations.iter().map(|h| &h.id.0))?;
        ensure_unique("던전", self.dungeons.iter().map(|d| &d.id.0))?;
        let size = f64::from(self.map.terrain.size());
        for hidden in &self.hidden_locations {
            let inside =
                (0.0..=size).contains(&hidden.point.x) && (0.0..=size).contains(&hidden.point.y);
            if !inside {
                return Err(WorldError::InvalidDungeon(format!(
                    "{}: 좌표가 지도 밖이다",
                    hidden.id.0
                )));
            }
            if self.map.location(&hidden.id).is_some() {
                return Err(WorldError::InvalidDungeon(format!(
                    "{}: 지도 장소와 ID 가 겹친다",
                    hidden.id.0
                )));
            }
        }
        let mut entrances = HashSet::new();
        for dungeon in &self.dungeons {
            let bad = |why: String| WorldError::InvalidDungeon(format!("{}: {why}", dungeon.id.0));
            if !self
                .hidden_locations
                .iter()
                .any(|h| h.id == dungeon.entrance)
            {
                return Err(bad("입구가 숨은 장소에 없다".into()));
            }
            if !entrances.insert(&dungeon.entrance) {
                return Err(bad("입구 숨은 장소가 다른 던전과 겹친다".into()));
            }
            dungeon.validate_graph().map_err(bad)?;
            for species in dungeon.rooms.iter().flat_map(|r| &r.monsters) {
                self.require_species(species)?;
            }
            self.validate_rewards(dungeon).map_err(bad)?;
        }
        for hidden in &self.hidden_locations {
            let owners = self
                .dungeons
                .iter()
                .filter(|d| d.entrance == hidden.id)
                .count();
            let targets = self
                .trails
                .iter()
                .filter(|t| t.hidden_location == hidden.id)
                .count();
            if owners != 1 || targets != 1 {
                return Err(WorldError::InvalidDungeon(format!(
                    "{}: 던전 1개·흔적 체인 1개가 연결돼야 한다",
                    hidden.id.0
                )));
            }
        }
        Ok(())
    }

    fn validate_rewards(&self, dungeon: &Dungeon) -> Result<(), String> {
        let rewards = &dungeon.reward_table;
        let known = |item: &ItemId| self.items.iter().any(|i| &i.id == item);
        if !known(&rewards.boss_item) {
            return Err(format!(
                "보스 보상 {} 이 아이템에 없다",
                rewards.boss_item.0
            ));
        }
        let loot = &rewards.loot;
        if loot.rolls == 0 || loot.entries.is_empty() {
            return Err("보물 굴림이 비어 있다".into());
        }
        for entry in &loot.entries {
            if !known(&entry.item) || entry.weight == 0 || entry.min == 0 || entry.min > entry.max {
                return Err(format!("보물 항목 {} 이 올바르지 않다", entry.item.0));
            }
        }
        Ok(())
    }
}

fn default_cooldown() -> u64 {
    DEFAULT_COOLDOWN_SECONDS
}
