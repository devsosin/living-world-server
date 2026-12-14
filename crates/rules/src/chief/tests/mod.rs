//! Chief 정책: 기질별 선택, 자원 부족 시 선택 불가, 같은 입력 같은 결정, 검증 거절.

mod behavior;
mod validation;

use living_world_domain::faction::Faction;
use living_world_domain::ids::FactionId;
use living_world_domain::world::static_world;

use super::*;

pub(super) fn factions() -> Vec<Faction> {
    static_world().unwrap().factions
}

pub(super) fn id(name: &str) -> FactionId {
    FactionId::new(name)
}

pub(super) fn faction<'a>(all: &'a [Faction], name: &str) -> &'a Faction {
    all.iter().find(|faction| faction.id.0 == name).unwrap()
}

pub(super) fn world(all: &[Faction], risk: u8, trade_blocked: bool) -> ChiefWorld<'_> {
    ChiefWorld {
        factions: all,
        territories: &[],
        risk,
        trade_blocked,
    }
}
