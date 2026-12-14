//! 세력·영토·사건의 가변 상태. 월드 액터(`WorldState`)만 가진다.

use living_world_domain::event::WorldEvent;
use living_world_domain::faction::{Diplomacy, DiplomacyEntry, Faction};
use living_world_domain::ids::{EventId, FactionId, RegionId};
use living_world_domain::territory::Territory;
use living_world_rules::random::SeededRandom;

use super::constants::POLITICS_SEED_MIX;
use crate::world::war::ActiveWar;

/// 세력·영토·사건과 세력용 난수. 바꾸는 길은 틱·기여·종결 usecase 뿐이다.
#[derive(Debug)]
pub struct Politics {
    pub factions: Vec<Faction>,
    pub territories: Vec<Territory>,
    /// 진행 중인 사건과 최근 끝난 사건 (생성 순).
    pub events: Vec<WorldEvent>,
    /// 마지막으로 발급한 사건 번호.
    pub last_event: u64,
    pub rng: SeededRandom,
    /// 진행 중인 국경전 (SRV-41). 사건이 끝나면 거둔다.
    pub wars: Vec<ActiveWar>,
}

impl Politics {
    /// 정적 월드의 시작 상태. 사건은 없다.
    pub fn new(factions: Vec<Faction>, territories: Vec<Territory>, seed: u64) -> Politics {
        Politics {
            factions,
            territories,
            events: Vec::new(),
            last_event: 0,
            rng: SeededRandom::new(seed ^ POLITICS_SEED_MIX),
            wars: Vec::new(),
        }
    }

    /// 세력 난수를 월드 시드로 다시 맞춘다.
    pub fn reseed(&mut self, seed: u64) {
        self.rng = SeededRandom::new(seed ^ POLITICS_SEED_MIX);
    }

    /// 다음 사건 ID.
    pub fn next_event_id(&mut self) -> EventId {
        self.last_event += 1;
        EventId::new(format!("evt_{}", self.last_event))
    }

    pub fn faction(&self, id: &FactionId) -> Option<&Faction> {
        self.factions.iter().find(|faction| &faction.id == id)
    }

    pub fn faction_mut(&mut self, id: &FactionId) -> Option<&mut Faction> {
        self.factions.iter_mut().find(|faction| &faction.id == id)
    }

    pub fn territory(&self, region: &RegionId) -> Option<&Territory> {
        self.territories.iter().find(|t| &t.region == region)
    }

    pub fn territory_mut(&mut self, region: &RegionId) -> Option<&mut Territory> {
        self.territories.iter_mut().find(|t| &t.region == region)
    }

    pub fn event_mut(&mut self, id: &EventId) -> Option<&mut WorldEvent> {
        self.events.iter_mut().find(|event| &event.id == id)
    }

    pub fn event(&self, id: &EventId) -> Option<&WorldEvent> {
        self.events.iter().find(|event| &event.id == id)
    }

    /// 두 세력의 외교 상태를 양쪽에 같게 적는다 (기록이 없으면 새로 만든다).
    pub fn set_diplomacy(&mut self, a: &FactionId, b: &FactionId, state: Diplomacy) {
        for (from, with) in [(a, b), (b, a)] {
            let Some(faction) = self.faction_mut(from) else {
                continue;
            };
            match faction
                .diplomacy
                .iter_mut()
                .find(|entry| &entry.with == with)
            {
                Some(entry) => entry.state = state,
                None => faction.diplomacy.push(DiplomacyEntry {
                    with: with.clone(),
                    state,
                }),
            }
        }
    }
}
