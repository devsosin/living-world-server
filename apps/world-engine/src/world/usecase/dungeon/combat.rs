//! 던전 전투 방·보스: 전투 연결은 SRV-98.

use living_world_domain::world::{Dungeon, Room};

use crate::world::types::WorldState;

/// 전투·보스 방에 들어섰다 (SRV-98 이 전투를 연다).
pub(super) fn open(_state: &mut WorldState, _dungeon: &Dungeon, _room: &Room) {}
